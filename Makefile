EFI      := target/aarch64-unknown-uefi/release/tabletos.efi
IMG      := dist/tabletos.img
FW       := $(shell ls /opt/homebrew/share/qemu/edk2-aarch64-code.fd 2>/dev/null || ls /usr/local/share/qemu/edk2-aarch64-code.fd)
ACCEL    ?= hvf
CPU      ?= $(if $(filter hvf,$(ACCEL)),host,max)
QEMU     := qemu-system-aarch64 -machine virt,gic-version=3 -accel $(ACCEL) -cpu $(CPU) -smp 1 -m 2G \
            -bios $(FW) -rtc base=localtime \
            -drive if=none,format=raw,file=$(IMG),id=hd0 -device virtio-blk-pci,drive=hd0 \
            -device virtio-gpu-pci,xres=2560,yres=1600 \
            -device virtio-tablet-pci -device virtio-keyboard-pci \
            -nic none

.PHONY: all build image run run-tcg shots clean
all: image

build:
	cargo build --release

image: build
	@mkdir -p dist
	python3 tools/mkimg.py $(EFI) $(IMG)

run: image
	$(QEMU) -serial stdio -display cocoa,zoom-to-fit=on

run-tcg:
	$(MAKE) run ACCEL=tcg

shots: image
	python3 tools/shots.py

clean:
	cargo clean; rm -rf dist shots/*.png
