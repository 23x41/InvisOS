#!/usr/bin/env python3
"""Makes the disk that VirtualBox boots from: the program of crates/invis-box, then the kernel.

Usage: box_disk.py PROGRAM KERNEL IMAGE

PROGRAM is the ELF file that cargo makes. Its first sector is the boot sector, which has three
numbers at offset 432: how many more sectors the program has, where the kernel starts, and the
kernel's length in bytes."""
import os
import struct
import subprocess
import sys
import tempfile

SECTOR = 512
NUMBERS = 432
SIZE = 16 << 20  # of the disk: always the same, as VirtualBox remembers it


def padded(data):
    return data + bytes(-len(data) % SECTOR)


def main():
    program, kernel, image = sys.argv[1:]
    with tempfile.NamedTemporaryFile() as flat:
        subprocess.run(["objcopy", "-O", "binary", program, flat.name], check=True)
        code = bytearray(padded(flat.read()))
    with open(kernel, "rb") as file:
        text = file.read()
    if code[510:512] != b"\x55\xaa":
        sys.exit(f"box_disk: {program} doesn't start with a boot sector")
    sectors = len(code) // SECTOR
    code[NUMBERS:NUMBERS + 12] = struct.pack("<III", sectors - 1, sectors, len(text))
    disk = bytes(code) + padded(text)
    if len(disk) > SIZE:
        sys.exit("box_disk: the kernel is too large for the disk")
    disk += bytes(SIZE - len(disk))
    with open(image + ".new", "wb") as file:
        file.write(disk)
    os.replace(image + ".new", image)


if __name__ == "__main__":
    main()
