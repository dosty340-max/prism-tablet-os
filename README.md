# Prism — a tablet OS from scratch

> **Virtual machine only.** Prism currently targets QEMU’s ARM64 `virt` machine. The image is not a Samsung firmware package and must not be flashed to a physical tablet.

A `no_std` Rust kernel for aarch64 that boots from UEFI on QEMU `virt`, then drives its
own virtio-gpu, virtio-tablet and virtio-keyboard drivers. On top of that it renders a
2560×1600 (@2×) "Liquid Glass" tablet UI entirely in software:

- a lock screen
- a home screen with widgets, a dock and pages
- Control Center and Notification Center
- an app switcher and split view
- 13 apps

The only libraries used are `fontdue` (Inter text), `tiny-skia` (vector paths) and
`libm`. The design spec is in [DESIGN.md](DESIGN.md), the build diary in
[LOG.md](LOG.md), and current capabilities and limitations in [RESULT.md](RESULT.md).

![contact sheet](shots/sheet.png)

## Requirements (macOS, Apple silicon)

```bash
brew install qemu mtools
rustup target add aarch64-unknown-uefi
```

- QEMU ≥ 9 includes the edk2 firmware at `/opt/homebrew/share/qemu/edk2-aarch64-code.fd`.
- Python 3 with Pillow (`pip3 install pillow`) is only needed for `make shots`.

## Build and run

```bash
make            # cargo build --release + dist/tabletos.img (GPT disk, FAT32 ESP, EFI/BOOT/BOOTAA64.EFI)
make run        # QEMU with HVF in a Cocoa window, serial log on stdout
make run-tcg    # same, without hardware acceleration (slow, for non-Apple hosts)
make shots      # headless UI tour: shots/*.png + shots/sheet.png + shots/serial.log
python3 tools/shots.py perf   # animation frame-rate report (no screenshots in between)
```

The QEMU command line that `make run` uses:

```bash
qemu-system-aarch64 -machine virt,gic-version=3 -accel hvf -cpu host -smp 1 -m 2G \
  -bios /opt/homebrew/share/qemu/edk2-aarch64-code.fd -rtc base=localtime \
  -drive if=none,format=raw,file=dist/tabletos.img,id=hd0 -device virtio-blk-pci,drive=hd0 \
  -device virtio-gpu-pci,xres=2560,yres=1600 \
  -device virtio-tablet-pci -device virtio-keyboard-pci -nic none \
  -serial stdio -display cocoa,zoom-to-fit=on
```

## Controls

| Input | Action |
|---|---|
| Drag up on the lock screen | Unlock (spring follows your finger) |
| Click an icon, widget or dock item | Open the app (zooms out of the icon) |
| Drag sideways on home | Change page |
| Drag down from the top-right / top-left edge | Control Center / Notification Center |
| Drag up from the bottom edge inside an app | Go home (short drag: show the dock) |
| Drag up from the bottom and hold | App switcher; flick a card up to close it |
| In an app, drag a dock icon to the left or right edge | Split view; drag the divider (snaps 1/3 · 1/2 · 2/3) |
| `Esc` | Close overlay / go home |
| `F2` | Toggle the FPS overlay (also in Control Center) |

## UTM

UTM 4.x, Apple silicon:

1. **Create a New Virtual Machine → Virtualize → Other.** Skip the ISO boot device.
2. **System:** ARM64 (aarch64), machine `virt`, 2048 MB RAM, 1 CPU core. Leave UEFI boot enabled (the default).
3. **QEMU tab:** untick "Use local time for base clock" if you prefer UTC. Then add these arguments:
   ```
   -device virtio-tablet-pci
   -device virtio-keyboard-pci
   -machine virt,gic-version=3
   ```
4. **Display:** emulated display card `virtio-gpu-pci` (not `virtio-ramfb`/`-gl`), resolution 2560×1600 if offered. If no resolution is offered, add `-global virtio-gpu-pci.xres=2560 -global virtio-gpu-pci.yres=1600` under QEMU arguments.
5. **Drives:** delete the default drive and import `dist/tabletos.img` as a VirtIO drive. On first run UTM converts it to qcow2.
6. **Network:** set it to "None".
7. Boot. The kernel logs to UTM's serial console if you add a Serial device (Built-in Terminal).

UTM is QEMU underneath, and the kernel discovers everything (ECAM, GIC, devices) from ACPI and PCI. The only hard requirements are GICv3, a virtio-gpu-pci display and a virtio tablet for the pointer. The UTM import path has not been verified yet; see [RESULT.md](RESULT.md) for the current status.

## Layout

| Path | Contents |
|---|---|
| `src/main.rs` | UEFI entry: memory map, ACPI RSDP, ExitBootServices, stack switch |
| `src/arch.rs` | MMIO, MMU, GICv3, timer, exception vectors |
| `src/mem.rs` | Allocator |
| `src/acpi.rs`, `src/pci.rs`, `src/virtio.rs` | Platform discovery and drivers |
| `src/serial.rs`, `src/time.rs` | PL011 log with history ring; PL031 RTC and calendar |
| `src/gfx.rs` | Canvas, squircles, glass material, blur, shadows, blits |
| `src/text.rs` | Inter via fontdue: glyph cache, kerning, shadows |
| `src/compositor.rs` | Damage tracking, present, frame stats |
| `src/wallpaper.rs` | Procedural wallpapers |
| `src/anim.rs` | Springs |
| `src/shell.rs`, `src/home.rs`, `src/ui.rs` | System UI and widget kit |
| `src/apps/*` | Settings, Notes, Reminders, Tips, Sketch, Photos, Files, Calculator, Converter, Clock, Calendar, System Monitor, Terminal |
| `src/sched.rs`, `src/data.rs` | Cooperative task accounting; in-memory notes, notifications and file system |
| `build.rs` | PNG photos → raw premultiplied BGRA at build time |
| `tools/` | Disk image builder, QMP client, screenshot harness and UI tour |
