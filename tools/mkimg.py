#!/usr/bin/env python3
"""Build dist/tabletos.img: GPT disk with one EFI System Partition (FAT32)
holding EFI/BOOT/BOOTAA64.EFI. Needs mtools (mformat/mmd/mcopy)."""
import os, struct, subprocess, sys, uuid, zlib

efi, out = sys.argv[1], sys.argv[2]
SECT, PART_START = 512, 2048
part_mb = 96
part_sectors = part_mb * 1024 * 1024 // SECT
total = PART_START + part_sectors + 34
fat = out + ".fat"
with open(fat, "wb") as f:
    f.truncate(part_sectors * SECT)
subprocess.check_call(["mformat", "-i", fat, "-F", "-v", "PRISM", "::"])
subprocess.check_call(["mmd", "-i", fat, "::/EFI", "::/EFI/BOOT"])
subprocess.check_call(["mcopy", "-i", fat, efi, "::/EFI/BOOT/BOOTAA64.EFI"])

ESP = uuid.UUID("C12A7328-F81F-11D2-BA4B-00A0C93EC93B").bytes_le
entry = struct.pack("<16s16sQQQ72s", ESP, uuid.UUID(int=0x5052_4953_4d00_0000_0000_0000_0000_0001).bytes_le,
                    PART_START, PART_START + part_sectors - 1, 0, "PRISM ESP".encode("utf-16le"))
entries = entry.ljust(128 * 128, b"\0")
ecrc = zlib.crc32(entries)
disk_guid = uuid.UUID(int=0x5052_4953_4d00_0000_0000_0000_0000_0002).bytes_le

def header(cur, backup, entries_lba):
    h = struct.pack("<8sIIIIQQQQ16sQIII", b"EFI PART", 0x10000, 92, 0, 0, cur, backup,
                    34, total - 34, disk_guid, entries_lba, 128, 128, ecrc)
    h = h[:16] + struct.pack("<I", zlib.crc32(h)) + h[20:]
    return h.ljust(SECT, b"\0")

mbr = bytearray(SECT)
mbr[446:462] = struct.pack("<BBBBBBBBII", 0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, min(total - 1, 0xFFFFFFFF))
mbr[510:512] = b"\x55\xaa"
with open(out, "wb") as f:
    f.write(mbr)
    f.write(header(1, total - 1, 2))
    f.write(entries)
    f.seek(PART_START * SECT)
    with open(fat, "rb") as src:
        f.write(src.read())
    f.seek((total - 33) * SECT)
    f.write(entries)
    f.write(header(total - 1, 1, total - 33))
os.remove(fat)
print(f"{out}: {total * SECT // (1024*1024)} MiB GPT disk, ESP {part_mb} MiB")
