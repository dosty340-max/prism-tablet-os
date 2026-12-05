//! Kernel main: runs after ExitBootServices on our own stack.
use crate::{arch, mem, pci, virtio, wallpaper, BOOT};

pub const W: usize = 2560;
pub const H: usize = 1600;

pub extern "C" fn kmain() -> ! {
    unsafe {
        let b = &raw const BOOT;
        let (lo, hi) = mem::init((*b).mmap, (*b).mmap_size, (*b).desc_size);
        arch::mmu_init(lo, hi);
        let acpi = (*b).acpi;
        arch::irq_init(acpi.gicd, acpi.gicr);
        let devs = pci::scan(acpi.ecam, acpi.bus_end);
        let Some(gd) = devs.iter().find(|d| d.vendor == 0x1af4 && d.device == 0x1050) else {
            log!("FATAL: no virtio-gpu-pci device. Run QEMU with -device virtio-gpu-pci");
            loop { arch::wfi() }
        };
        let Some(mut gpu) = virtio::Gpu::new(gd, W, H) else {
            log!("FATAL: virtio-gpu init failed");
            loop { arch::wfi() }
        };
        let t0 = arch::uptime_us();
        let wp = wallpaper::generate(0, true, W, H);
        log!("wallpaper: generated {}x{} in {} ms", W, H, (arch::uptime_us() - t0) / 1000);
        core::ptr::copy_nonoverlapping(wp.as_ptr(), gpu.fb, W * H);
        gpu.flush(0, 0, W, H);
        log!("frame: wallpaper presented");
        loop { arch::wfi() }
    }
}
