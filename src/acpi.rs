//! Just enough ACPI: XSDT → MCFG (PCI ECAM) and MADT (GICv3 addresses).
use crate::arch::{r32, r8};

#[derive(Clone, Copy, Debug)]
pub struct AcpiInfo {
    pub ecam: u64,
    pub bus_end: u8,
    pub gicd: u64,
    pub gicr: u64,
}
impl AcpiInfo {
    pub const EMPTY: AcpiInfo = AcpiInfo { ecam: 0, bus_end: 0, gicd: 0, gicr: 0 };
}

unsafe fn u64_at(a: usize) -> u64 {
    unsafe { r32(a) as u64 | (r32(a + 4) as u64) << 32 }
}

pub unsafe fn parse(rsdp: usize) -> AcpiInfo {
    unsafe {
        let mut info = AcpiInfo::EMPTY;
        let xsdt = u64_at(rsdp + 24) as usize;
        let len = r32(xsdt + 4) as usize;
        let n = (len - 36) / 8;
        for i in 0..n {
            let t = u64_at(xsdt + 36 + i * 8) as usize;
            let sig = r32(t).to_le_bytes();
            let tlen = r32(t + 4) as usize;
            match &sig {
                b"MCFG" => {
                    info.ecam = u64_at(t + 44);
                    info.bus_end = r8(t + 44 + 11);
                }
                b"APIC" => {
                    let mut off = 44;
                    while off + 2 <= tlen {
                        let ty = r8(t + off);
                        let l = r8(t + off + 1) as usize;
                        if l == 0 {
                            break;
                        }
                        match ty {
                            0x0c => info.gicd = u64_at(t + off + 8),
                            0x0e if info.gicr == 0 => info.gicr = u64_at(t + off + 4),
                            0x0b if info.gicr == 0 && l >= 76 => {
                                let g = u64_at(t + off + 68);
                                if g != 0 {
                                    info.gicr = g;
                                }
                            }
                            _ => {}
                        }
                        off += l;
                    }
                }
                _ => {}
            }
        }
        log!("acpi: ECAM {:#x} (buses 0..={}), GICD {:#x}, GICR {:#x}", info.ecam, info.bus_end, info.gicd, info.gicr);
        info
    }
}
