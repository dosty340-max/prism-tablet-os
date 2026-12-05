//! Prism — a tablet OS. Boot stage is this UEFI application; after
//! ExitBootServices the same image becomes the kernel (`kmain`).
#![no_std]
#![no_main]

extern crate alloc;

#[macro_use]
mod serial;
mod acpi;
mod arch;
mod mem;
mod pci;
mod virtio;
mod gfx;
mod wallpaper;
mod kernel;
mod global;
mod text;
mod time;
mod input;
mod compositor;
mod shell;
mod anim;
mod theme;
mod icons;
mod apps;
mod ui;
mod home;
mod data;
mod sched;

use core::ffi::c_void;
use core::ptr::null;

type Handle = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MemDesc {
    pub ty: u32,
    _pad: u32,
    pub phys: u64,
    pub virt: u64,
    pub pages: u64,
    pub attr: u64,
}

pub struct BootInfo {
    pub mmap: *const u8,
    pub mmap_size: usize,
    pub desc_size: usize,
    pub acpi: acpi::AcpiInfo,
}

pub static mut BOOT: BootInfo = BootInfo { mmap: null(), mmap_size: 0, desc_size: 0, acpi: acpi::AcpiInfo::EMPTY };

static mut MMAP: [u8; 64 * 1024] = [0; 64 * 1024];

#[repr(C, align(16))]
struct Stack([u8; 4 << 20]);
static mut KSTACK: Stack = Stack([0; 4 << 20]);

unsafe fn rd<T: Copy>(base: *const u8, off: usize) -> T {
    unsafe { core::ptr::read_unaligned(base.add(off) as *const T) }
}

const ACPI2_GUID: [u8; 16] = [0x71, 0xe8, 0x68, 0x88, 0xf1, 0xe4, 0xd3, 0x11, 0xbc, 0x22, 0x00, 0x80, 0xc7, 0x3c, 0x88, 0x81];

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: Handle, st: *const u8) -> usize {
    unsafe {
        serial::init();
        log!("prism: UEFI boot stage, EL{}", arch::current_el());
        let bs: *const u8 = rd(st, 96);
        // Disable the 5 minute boot watchdog.
        let set_wd: extern "efiapi" fn(usize, u64, usize, *const u16) -> usize = core::mem::transmute(rd::<usize>(bs, 24 + 29 * 8));
        set_wd(0, 0, 0, null());

        let n: usize = rd(st, 104);
        let ct: *const u8 = rd(st, 112);
        let mut rsdp = 0usize;
        for i in 0..n {
            let e = ct.add(i * 24);
            if core::slice::from_raw_parts(e, 16) == ACPI2_GUID {
                rsdp = rd(e, 16);
            }
        }
        if rsdp == 0 {
            log!("FATAL: no ACPI 2.0 table from firmware");
            loop { arch::wfi() }
        }
        let acpi = acpi::parse(rsdp);

        type GetMm = extern "efiapi" fn(*mut usize, *mut u8, *mut usize, *mut usize, *mut u32) -> usize;
        type Ebs = extern "efiapi" fn(Handle, usize) -> usize;
        let get_mm: GetMm = core::mem::transmute(rd::<usize>(bs, 24 + 4 * 8));
        let ebs: Ebs = core::mem::transmute(rd::<usize>(bs, 24 + 26 * 8));
        let mm = &raw mut MMAP;
        let (mut size, mut key, mut dsz, mut ver) = (0usize, 0usize, 0usize, 0u32);
        for attempt in 0..8 {
            size = (*mm).len();
            let s = get_mm(&mut size, (*mm).as_mut_ptr(), &mut key, &mut dsz, &mut ver);
            if s != 0 {
                log!("GetMemoryMap failed: {:#x}", s);
                continue;
            }
            if ebs(image, key) == 0 {
                break;
            }
            if attempt == 7 {
                log!("FATAL: ExitBootServices keeps failing");
                loop { arch::wfi() }
            }
        }
        BOOT = BootInfo { mmap: (*mm).as_ptr(), mmap_size: size, desc_size: dsz, acpi };
        log!("prism: ExitBootServices ok, switching to kernel stack");
        let top = (&raw mut KSTACK as usize) + core::mem::size_of::<Stack>();
        core::arch::asm!("mov sp, {0}", "mov x29, xzr", "b {1}", in(reg) top, sym kernel::kmain, options(noreturn));
    }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    arch::irq_off();
    log!("KERNEL PANIC: {}", info);
    loop {
        arch::wfi();
    }
}
