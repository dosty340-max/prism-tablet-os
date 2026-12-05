//! AArch64: MMIO accessors, generic timer, MMU, exception vectors, GICv3.
use core::arch::{asm, global_asm};
use core::sync::atomic::{AtomicU64, Ordering};

// MMIO goes through explicit single-register ldr/str so every access has a
// valid ISS syndrome (HVF cannot emulate ldp/stp or writeback forms).
#[inline(always)]
pub unsafe fn r32(a: usize) -> u32 {
    let v: u32;
    unsafe { asm!("ldr {0:w}, [{1}]", out(reg) v, in(reg) a, options(nostack, readonly)) };
    v
}
#[inline(always)]
pub unsafe fn w32(a: usize, v: u32) {
    unsafe { asm!("str {0:w}, [{1}]", in(reg) v, in(reg) a, options(nostack)) };
}
#[inline(always)]
pub unsafe fn r16(a: usize) -> u16 {
    let v: u32;
    unsafe { asm!("ldrh {0:w}, [{1}]", out(reg) v, in(reg) a, options(nostack, readonly)) };
    v as u16
}
#[inline(always)]
pub unsafe fn w16(a: usize, v: u16) {
    unsafe { asm!("strh {0:w}, [{1}]", in(reg) v as u32, in(reg) a, options(nostack)) };
}
#[inline(always)]
pub unsafe fn r8(a: usize) -> u8 {
    let v: u32;
    unsafe { asm!("ldrb {0:w}, [{1}]", out(reg) v, in(reg) a, options(nostack, readonly)) };
    v as u8
}
#[inline(always)]
pub unsafe fn w8(a: usize, v: u8) {
    unsafe { asm!("strb {0:w}, [{1}]", in(reg) v as u32, in(reg) a, options(nostack)) };
}
#[inline(always)]
pub fn mb() {
    unsafe { asm!("dmb sy", options(nostack)) };
}

pub fn current_el() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, CurrentEL", out(reg) v) };
    (v >> 2) & 3
}
#[inline(always)]
pub fn wfi() {
    unsafe { asm!("wfi", options(nostack)) };
}
pub fn irq_off() {
    unsafe { asm!("msr daifset, #2", options(nostack)) };
}
pub fn irq_on() {
    unsafe { asm!("msr daifclr, #2", options(nostack)) };
}

// ---------------------------------------------------------------- timer
pub fn cnt_freq() -> u64 {
    let v: u64;
    unsafe { asm!("mrs {}, cntfrq_el0", out(reg) v) };
    v
}
#[inline(always)]
pub fn cnt() -> u64 {
    let v: u64;
    unsafe { asm!("isb", "mrs {}, cntvct_el0", out(reg) v) };
    v
}
pub fn uptime_us() -> u64 {
    let f = cnt_freq().max(1);
    (cnt() as u128 * 1_000_000 / f as u128) as u64
}
pub fn now_s() -> f64 {
    cnt() as f64 / cnt_freq() as f64
}

pub const HZ: u64 = 1000;
pub static TICKS: AtomicU64 = AtomicU64::new(0);

fn timer_rearm() {
    let t = cnt_freq() / HZ;
    unsafe { asm!("msr cntv_tval_el0, {}", "msr cntv_ctl_el0, {}", in(reg) t, in(reg) 1u64) };
}

// ---------------------------------------------------------------- MMU
#[repr(C, align(4096))]
struct Table([u64; 512]);
static mut L0: Table = Table([0; 512]);
static mut L1: [Table; 2] = [Table([0; 512]), Table([0; 512])];

/// Identity-map the first 1 TiB with 1 GiB blocks: RAM as normal write-back,
/// everything else (MMIO, PCI windows, ECAM) as device nGnRnE.
pub unsafe fn mmu_init(ram_start: u64, ram_end: u64) {
    unsafe {
        let mair: u64;
        asm!("mrs {}, mair_el1", out(reg) mair);
        let find = |want: u8| (0..8).find(|i| ((mair >> (i * 8)) & 0xff) as u8 == want);
        let (Some(dev), Some(wb)) = (find(0x00), find(0xff)) else {
            log!("mmu: firmware MAIR {:#x} lacks device/WB attrs, keeping firmware tables", mair);
            return;
        };
        let l1 = &raw mut L1;
        for i in 0..1024u64 {
            let a = i << 30;
            let ram = a + (1 << 30) > ram_start && a < ram_end;
            let d = if ram {
                a | 1 | (wb << 2) | (3 << 8) | (1 << 10)
            } else {
                a | 1 | (dev << 2) | (1 << 10) | (1 << 53) | (1 << 54)
            };
            (*l1)[(i / 512) as usize].0[(i % 512) as usize] = d;
        }
        let l0 = &raw mut L0;
        (*l0).0[0] = (&raw const (*l1)[0]) as u64 | 3;
        (*l0).0[1] = (&raw const (*l1)[1]) as u64 | 3;
        let mmfr0: u64;
        asm!("mrs {}, id_aa64mmfr0_el1", out(reg) mmfr0);
        let ips = (mmfr0 & 0xf).min(5);
        let tcr: u64 = 16 | (1 << 8) | (1 << 10) | (3 << 12) | (1 << 23) | (ips << 32);
        asm!(
            "dsb ish",
            "msr ttbr0_el1, {0}",
            "msr tcr_el1, {1}",
            "isb",
            "tlbi vmalle1",
            "dsb ish",
            "isb",
            in(reg) l0 as u64, in(reg) tcr
        );
        log!("mmu: identity map 0..1TiB, RAM {:#x}..{:#x} WB (attr {}), rest device (attr {})", ram_start, ram_end, wb, dev);
    }
}

// ---------------------------------------------------------------- exceptions
global_asm!(
    r#"
.section .text
.balign 2048
.global prism_vectors
prism_vectors:
.rept 4
    .balign 0x80
    b prism_exc_sync
    .balign 0x80
    b prism_exc_irq
    .balign 0x80
    b prism_exc_sync
    .balign 0x80
    b prism_exc_sync
.endr

.macro SAVE_GPR
    sub sp, sp, #800
    stp x0, x1, [sp, #0]
    stp x2, x3, [sp, #16]
    stp x4, x5, [sp, #32]
    stp x6, x7, [sp, #48]
    stp x8, x9, [sp, #64]
    stp x10, x11, [sp, #80]
    stp x12, x13, [sp, #96]
    stp x14, x15, [sp, #112]
    stp x16, x17, [sp, #128]
    stp x18, x19, [sp, #144]
    stp x20, x21, [sp, #160]
    stp x22, x23, [sp, #176]
    stp x24, x25, [sp, #192]
    stp x26, x27, [sp, #208]
    stp x28, x29, [sp, #224]
    str x30, [sp, #240]
    mrs x0, elr_el1
    str x0, [sp, #248]
    mrs x0, spsr_el1
    str x0, [sp, #256]
.endm

prism_exc_sync:
    SAVE_GPR
    mov x0, sp
    bl prism_sync_handler
1:  wfi
    b 1b

prism_exc_irq:
    SAVE_GPR
    add x0, sp, #272
    stp q0, q1, [x0, #0]
    stp q2, q3, [x0, #32]
    stp q4, q5, [x0, #64]
    stp q6, q7, [x0, #96]
    stp q8, q9, [x0, #128]
    stp q10, q11, [x0, #160]
    stp q12, q13, [x0, #192]
    stp q14, q15, [x0, #224]
    stp q16, q17, [x0, #256]
    stp q18, q19, [x0, #288]
    stp q20, q21, [x0, #320]
    stp q22, q23, [x0, #352]
    stp q24, q25, [x0, #384]
    stp q26, q27, [x0, #416]
    stp q28, q29, [x0, #448]
    stp q30, q31, [x0, #480]
    mrs x1, fpsr
    str x1, [sp, #784]
    mrs x1, fpcr
    str x1, [sp, #792]
    bl prism_irq_handler
    add x0, sp, #272
    ldp q0, q1, [x0, #0]
    ldp q2, q3, [x0, #32]
    ldp q4, q5, [x0, #64]
    ldp q6, q7, [x0, #96]
    ldp q8, q9, [x0, #128]
    ldp q10, q11, [x0, #160]
    ldp q12, q13, [x0, #192]
    ldp q14, q15, [x0, #224]
    ldp q16, q17, [x0, #256]
    ldp q18, q19, [x0, #288]
    ldp q20, q21, [x0, #320]
    ldp q22, q23, [x0, #352]
    ldp q24, q25, [x0, #384]
    ldp q26, q27, [x0, #416]
    ldp q28, q29, [x0, #448]
    ldp q30, q31, [x0, #480]
    ldr x1, [sp, #784]
    msr fpsr, x1
    ldr x1, [sp, #792]
    msr fpcr, x1
    ldr x0, [sp, #248]
    msr elr_el1, x0
    ldr x0, [sp, #256]
    msr spsr_el1, x0
    ldp x0, x1, [sp, #0]
    ldp x2, x3, [sp, #16]
    ldp x4, x5, [sp, #32]
    ldp x6, x7, [sp, #48]
    ldp x8, x9, [sp, #64]
    ldp x10, x11, [sp, #80]
    ldp x12, x13, [sp, #96]
    ldp x14, x15, [sp, #112]
    ldp x16, x17, [sp, #128]
    ldp x18, x19, [sp, #144]
    ldp x20, x21, [sp, #160]
    ldp x22, x23, [sp, #176]
    ldp x24, x25, [sp, #192]
    ldp x26, x27, [sp, #208]
    ldp x28, x29, [sp, #224]
    ldr x30, [sp, #240]
    add sp, sp, #800
    eret
"#
);

#[unsafe(no_mangle)]
extern "C" fn prism_sync_handler(frame: *const u64) {
    let (esr, far): (u64, u64);
    unsafe { asm!("mrs {}, esr_el1", "mrs {}, far_el1", out(reg) esr, out(reg) far) };
    let elr = unsafe { *frame.add(31) };
    let lr = unsafe { *frame.add(30) };
    log!("EXCEPTION (sync): ESR={:#x} (EC={:#x}) ELR={:#x} FAR={:#x} LR={:#x}", esr, esr >> 26, elr, far, lr);
    log!("system halted");
}

static GICR_SGI: AtomicU64 = AtomicU64::new(0);

#[unsafe(no_mangle)]
extern "C" fn prism_irq_handler() {
    let iar: u64;
    unsafe { asm!("mrs {}, S3_0_C12_C12_0", out(reg) iar) };
    let id = iar & 0xffffff;
    if id == 27 {
        timer_rearm();
        TICKS.fetch_add(1, Ordering::Relaxed);
    }
    if id < 1020 {
        unsafe { asm!("msr S3_0_C12_C12_1, {}", in(reg) iar) };
    }
}

/// GICv3 + virtual timer at `HZ`.
pub unsafe fn irq_init(gicd: u64, gicr: u64) {
    unsafe {
        unsafe extern "C" {
            static prism_vectors: u8;
        }
        asm!("msr vbar_el1, {}", "isb", in(reg) &prism_vectors as *const u8 as u64);
        // System-register interface.
        let sre: u64;
        asm!("mrs {}, S3_0_C12_C12_5", out(reg) sre);
        asm!("msr S3_0_C12_C12_5, {}", "isb", in(reg) sre | 1);
        let d = gicd as usize;
        w32(d, r32(d) | 0x13);
        while r32(d) & (1 << 31) != 0 {}
        // Find this CPU's redistributor.
        let mpidr: u64;
        asm!("mrs {}, mpidr_el1", out(reg) mpidr);
        let aff = (mpidr & 0xff_ffff) | ((mpidr >> 8) & 0xff00_0000);
        let mut rd = gicr as usize;
        loop {
            let typer = r32(rd + 8) as u64 | (r32(rd + 12) as u64) << 32;
            if typer >> 32 == aff {
                break;
            }
            if typer & (1 << 4) != 0 {
                log!("gic: no redistributor for aff {:#x}, using first", aff);
                rd = gicr as usize;
                break;
            }
            rd += if typer & 2 != 0 { 0x40000 } else { 0x20000 };
        }
        w32(rd + 0x14, r32(rd + 0x14) & !2);
        while r32(rd + 0x14) & 4 != 0 {}
        let sgi = rd + 0x10000;
        GICR_SGI.store(sgi as u64, Ordering::Relaxed);
        w32(sgi + 0x80, r32(sgi + 0x80) | 1 << 27);
        w8(sgi + 0x400 + 27, 0xa0);
        w32(sgi + 0x100, 1 << 27);
        asm!("msr S3_0_C4_C6_0, {}", in(reg) 0xffu64); // PMR
        asm!("msr S3_0_C12_C12_3, {}", in(reg) 0u64); // BPR1
        asm!("msr S3_0_C12_C12_7, {}", "isb", in(reg) 1u64); // IGRPEN1
        timer_rearm();
        irq_on();
        log!("gic: v3 GICD {:#x} GICR {:#x}, vtimer PPI 27 @ {} Hz (cntfrq {} Hz)", gicd, rd, HZ, cnt_freq());
    }
}
