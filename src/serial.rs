//! PL011 UART log (QEMU virt: 0x0900_0000). Every line is also kept in a
//! 32 KiB ring so the Terminal's `dmesg` can show it.
use crate::arch::{r32, w32};
use core::fmt::Write;

const UART: usize = 0x0900_0000;
const RING: usize = 32 * 1024;
static mut LOG: [u8; RING] = [0; RING];
static mut LOG_LEN: usize = 0; // total bytes ever written

pub fn init() {}

fn putb(b: u8) {
    unsafe {
        while r32(UART + 0x18) & (1 << 5) != 0 {}
        w32(UART, b as u32);
        let l = &raw mut LOG;
        (*l)[LOG_LEN % RING] = b;
        LOG_LEN += 1;
    }
}

pub struct Uart;
impl Write for Uart {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        for b in s.bytes() {
            if b == b'\n' {
                unsafe { w32_wait_cr() }
            }
            putb(b);
        }
        Ok(())
    }
}

unsafe fn w32_wait_cr() {
    unsafe {
        while r32(UART + 0x18) & (1 << 5) != 0 {}
        w32(UART, b'\r' as u32);
    }
}

pub fn _log(args: core::fmt::Arguments) {
    let t = crate::arch::uptime_us();
    let _ = write!(Uart, "[{:5}.{:03}] ", t / 1_000_000, (t / 1000) % 1000);
    let _ = Uart.write_fmt(args);
    let _ = Uart.write_str("\n");
}

/// Copy of the most recent log text (up to 32 KiB).
pub fn history() -> alloc::string::String {
    unsafe {
        let l = &raw const LOG;
        let n = LOG_LEN.min(RING);
        let start = LOG_LEN - n;
        let mut v = alloc::vec::Vec::with_capacity(n);
        for i in start..LOG_LEN {
            v.push((*l)[i % RING]);
        }
        alloc::string::String::from_utf8_lossy(&v).into_owned()
    }
}

#[macro_export]
macro_rules! log {
    ($($t:tt)*) => { $crate::serial::_log(format_args!($($t)*)) };
}
