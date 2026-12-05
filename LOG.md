# Build log

Timestamps are local time (CET).

## 2026-12-05

- **10:13** Read the brief. Toolchain present: Rust 1.100, QEMU 11.1.3 (HVF), edk2-stable202408, mtools, Pillow. New project folder `tabletos/` (the existing `lumen os/` folder is an unrelated earlier project and was left untouched).
- **10:22** Downloaded Inter 4.1 (OFL). Embedding Inter Display Thin (clock), Inter Regular/Medium/SemiBold/Bold.
- **10:24** Wrote `DESIGN.md` (tokens for glass, shapes, colour, type, motion, layout).
- **10:25** Decisions:
  - One PE image: `efi_main` is the UEFI boot stage; after ExitBootServices it jumps (on a fresh 4 MiB stack) to `kernel::kmain` in the same binary. No `uefi` crate — ~60 lines of raw table offsets.
  - Display: own virtio-gpu-pci 2D driver. edk2's GOP on virtio-gpu is BltOnly (no linear framebuffer), so a driver was needed anyway; it also lets us push only dirty rectangles.
  - Platform discovery from ACPI (MCFG → ECAM, MADT → GICD/GICR), so nothing but the PL011/PL031 addresses is hard-coded.
  - All MMIO goes through inline-asm single `ldr/str` so every trap has a valid ISS — HVF can't emulate `ldp/stp` or writeback MMIO.
  - Own page tables: identity map of 1 TiB in 1 GiB blocks (RAM = WB, everything else device), reusing the firmware's MAIR indices so the switch is safe with the MMU on.
- **10:27** First build compiled clean.
- **10:28** First boot under HVF: UEFI → ACPI → EBS → heap (1859 MiB) → MMU → GICv3 + vtimer 1 kHz → PCI scan → virtio-gpu 2560×1600 → wallpaper generated in 47 ms → presented. Screendump verified: purple→magenta→orange silk ribbons on deep blue, no banding.
- **10:29** Milestone 1 committed.
