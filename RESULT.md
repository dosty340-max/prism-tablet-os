# Current status

Prism is an experimental, `no_std` ARM64 operating system that boots as a UEFI application in QEMU’s `virt` virtual machine. The current build is designed for emulation, using QEMU virtio display and input devices. It is not a build for Samsung Galaxy Tab hardware and is not suitable for flashing to a physical tablet.

## Demonstrated in QEMU

- UEFI boot and a 2560×1600 software-rendered desktop
- Touch-style pointer input and keyboard input through virtio devices
- Home screen, widgets, dock, Control Center, notifications, app switcher and split view
- Thirteen built-in app interfaces
- Automated UI-tour screenshots and serial logging

## Limitations

- No Wi-Fi, Bluetooth, audio, or network stack
- Files, notes and settings are held in memory and do not persist across reboot
- No physical Samsung tablet support; its boot chain and hardware drivers are different from QEMU `virt`
- The documented UTM import procedure has not yet been verified; QEMU is the primary run path

The emulator build and UI tour are the scope of this project. A successful QEMU boot does not imply compatibility with a physical tablet.
