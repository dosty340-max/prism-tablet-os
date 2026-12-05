//! Kernel main: runs after ExitBootServices on our own stack.
use crate::compositor::{self, Compositor};
use crate::input::{Ev, Router};
use crate::{arch, mem, pci, text, time, virtio, BOOT};
use alloc::vec::Vec;

fn halt(msg: &str) -> ! {
    log!("FATAL: {}", msg);
    loop {
        arch::wfi()
    }
}

fn selftest() {
    // heap: mixed sizes, free, reuse, coalesce
    let before = mem::stats().heap_used;
    {
        let mut v: Vec<Vec<u8>> = (0..200).map(|i| alloc::vec![i as u8; 1 + i * 37]).collect();
        for (i, x) in v.iter().enumerate() {
            assert!(x.iter().all(|&b| b == i as u8), "heap corruption");
        }
        v.retain(|x| x.len() % 2 == 0);
        let big = alloc::vec![7u32; 3 << 20];
        assert!(big[(3 << 20) - 1] == 7);
    }
    assert!(mem::stats().heap_used == before, "heap accounting");
    time::selftest();
    crate::data::selftest();
    crate::apps::calc::selftest();
    // timer interrupts must be arriving
    let t0 = arch::TICKS.load(core::sync::atomic::Ordering::Relaxed);
    let c0 = arch::cnt();
    while arch::cnt() - c0 < arch::cnt_freq() / 50 {
        arch::wfi();
    }
    let n = arch::TICKS.load(core::sync::atomic::Ordering::Relaxed) - t0;
    assert!(n >= 10, "timer irq not firing");
    log!("selftest: heap ok, calendar ok, {} timer IRQs in 20 ms", n);
}

pub extern "C" fn kmain() -> ! {
    unsafe {
        let b = &raw const BOOT;
        let (lo, hi) = mem::init((*b).mmap, (*b).mmap_size, (*b).desc_size);
        arch::mmu_init(lo, hi);
        let acpi = (*b).acpi;
        arch::irq_init(acpi.gicd, acpi.gicr);
        time::init();
        selftest();
        let devs = pci::scan(acpi.ecam, acpi.bus_end);
        let Some(gd) = devs.iter().find(|d| d.vendor == 0x1af4 && d.device == 0x1050) else {
            halt("no virtio-gpu-pci device. Run QEMU with -device virtio-gpu-pci");
        };
        let Some(gpu) = virtio::Gpu::new(gd, compositor::W, compositor::H) else { halt("virtio-gpu init failed") };
        let inputs: Vec<_> = devs.iter().filter(|d| d.vendor == 0x1af4 && d.device == 0x1052).filter_map(virtio::Input::new).collect();
        if inputs.is_empty() {
            log!("WARNING: no virtio-input devices (add -device virtio-tablet-pci -device virtio-keyboard-pci)");
        }
        text::init();
        crate::anim::selftest();
        crate::sched::init();
        crate::data::init();
        let mut comp = Compositor::new(gpu);
        compositor::set_wallpaper(0, true);
        let mut router = Router::new(inputs);
        run(&mut comp, &mut router)
    }
}

fn run(comp: &mut Compositor, router: &mut Router) -> ! {
    let mut shell = crate::shell::Shell::new();
    let mut evs = Vec::new();
    let period = 1.0 / 60.0;
    let mut last = arch::now_s();
    let mut next = last;
    let mut was_idle = false;
    let mut idle_us = 0u64;
    let mut win_start = arch::uptime_us();
    // per busy period: (start us, frames, worst frame us) — logged at idle
    let mut burst = (0u64, 0u32, 0u64);
    let mut tick_us = 0u64;
    loop {
        let f0 = arch::uptime_us();
        evs.clear();
        crate::sched::run(crate::sched::KERNEL, || router.poll(&mut evs));
        let now = arch::now_s();
        let dt = ((now - last) as f32).min(0.05);
        last = now;
        for e in &evs {
            if let Ev::Key { code: crate::input::key::F1, down: true, .. } = e {
                log!("debug: frames={} fps={:.1}", comp.stats.frames, comp.stats.fps);
            }
            shell.event(e, router.ctrl);
        }
        let tk = arch::uptime_us();
        let animating = shell.tick(dt, router.pos());
        tick_us += arch::uptime_us() - tk;
        let rendered = comp.pending();
        crate::sched::run(crate::sched::COMPOSITOR, || comp.frame(|c| shell.draw(c)));
        comp.brightness = shell.brightness();
        if comp.tick_stats() {
            let busy = {
                let span = (arch::uptime_us() - win_start).max(1);
                let b = 1.0 - idle_us as f32 / span as f32;
                crate::sched::account(crate::sched::IDLE, idle_us);
                crate::sched::window(span);
                win_start = arch::uptime_us();
                idle_us = 0;
                b
            };
            shell.on_stats(busy.clamp(0.0, 1.0), comp.stats.fps, comp.stats.frame_ms);
        }
        let idle = !animating && !rendered && !comp.pending();
        if !idle {
            if was_idle || burst.1 == 0 {
                burst = (f0, 0, 0);
                tick_us = 0;
                comp.stats.draw_us = 0;
                comp.stats.present_us = 0;
            }
            burst.1 += 1;
            burst.2 = burst.2.max(arch::uptime_us() - f0);
        }
        if idle && !was_idle {
            let span = (arch::uptime_us() - burst.0) as f32 / 1e6;
            let n = burst.1.max(1) as f32 * 1000.0;
            log!("ui: idle (frames={}) burst {} frames {:.0} fps, worst {:.1} ms (avg draw {:.1} present {:.1} tick {:.1})", comp.stats.frames, burst.1, burst.1 as f32 / span.max(0.001), burst.2 as f32 / 1000.0, comp.stats.draw_us as f32 / n, comp.stats.present_us as f32 / n, tick_us as f32 / n);
            tick_us = 0;
            comp.stats.draw_us = 0;
            comp.stats.present_us = 0;
            burst.1 = 0;
        }
        was_idle = idle;
        // pace to 60 Hz; sleep in WFI (timer IRQ wakes us every 1 ms)
        next += period;
        let t = arch::now_s();
        if next < t {
            next = t;
        }
        let i0 = arch::uptime_us();
        while arch::now_s() < next {
            arch::wfi();
        }
        idle_us += arch::uptime_us() - i0;
    }
}
