//! PCIe via ECAM (from ACPI MCFG). Firmware already assigned BARs.
use crate::arch::{r16, r32, r8, w16};
use alloc::vec::Vec;

#[derive(Clone, Copy)]
pub struct Dev {
    pub cfg: usize,
    pub vendor: u16,
    pub device: u16,
    pub bus: u8,
    pub slot: u8,
}

impl Dev {
    pub fn r8(&self, o: usize) -> u8 { unsafe { r8(self.cfg + o) } }
    pub fn r32(&self, o: usize) -> u32 { unsafe { r32(self.cfg + o) } }
    pub fn bar(&self, i: usize) -> u64 {
        let lo = self.r32(0x10 + i * 4);
        if lo & 1 != 0 {
            return 0; // I/O BAR
        }
        let mut a = (lo & !0xf) as u64;
        if (lo >> 1) & 3 == 2 {
            a |= (self.r32(0x14 + i * 4) as u64) << 32;
        }
        a
    }
    /// Enable memory decoding + bus mastering.
    pub fn enable(&self) {
        unsafe {
            let c = r16(self.cfg + 4);
            w16(self.cfg + 4, c | 0x6);
        }
    }
    /// Iterate capability list: yields config-space offsets.
    pub fn caps(&self) -> Vec<usize> {
        let mut v = Vec::new();
        if unsafe { r16(self.cfg + 6) } & 0x10 == 0 {
            return v;
        }
        let mut p = self.r8(0x34) as usize & !3;
        while p != 0 && v.len() < 48 {
            v.push(p);
            p = self.r8(p + 1) as usize & !3;
        }
        v
    }
}

pub fn scan(ecam: u64, bus_end: u8) -> Vec<Dev> {
    let mut out = Vec::new();
    for bus in 0..=bus_end.min(3) {
        for slot in 0..32u8 {
            for f in 0..8usize {
                let cfg = ecam as usize + ((bus as usize) << 20) + ((slot as usize) << 15) + (f << 12);
                let id = unsafe { r32(cfg) };
                if id & 0xffff == 0xffff {
                    if f == 0 { break } else { continue }
                }
                let d = Dev { cfg, vendor: id as u16, device: (id >> 16) as u16, bus, slot };
                log!("pci: {:02x}:{:02x}.{} {:04x}:{:04x}", bus, slot, f, d.vendor, d.device);
                out.push(d);
                if f == 0 && unsafe { r8(cfg + 0xe) } & 0x80 == 0 {
                    break;
                }
            }
        }
    }
    out
}
