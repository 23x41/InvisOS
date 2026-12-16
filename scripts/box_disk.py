#!/usr/bin/env python3
"""Makes the disk that VirtualBox boots from: the program of crates/invis-box, then the kernel.

Usage: box_disk.py PROGRAM KERNEL IMAGE WIDTHxHEIGHT[xSCALE]

PROGRAM is the ELF file that cargo makes. Its first sector is the boot sector, which has numbers
at offset 432: how many more sectors the program has, where the kernel starts, and the kernel's
length in bytes; then, in 2 bytes each, the screen's width and height, and how many times larger
than 8 x 16 its letters are."""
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
    program, kernel, image, screen = sys.argv[1:]
    size = [int(n) if n.isdigit() else 0 for n in screen.split("x")]
    size += [1] * (3 - len(size))
    if len(size) != 3 or not (640 <= size[0] <= 2560 and 400 <= size[1] <= 1600 and 1 <= size[2] <= 4):
        sys.exit(f"box_disk: {screen} isn't a size such as 1600x900, at most 2560x1600, or with larger letters 1920x1080x2")
    with tempfile.NamedTemporaryFile() as flat:
        subprocess.run(["objcopy", "-O", "binary", program, flat.name], check=True)
        code = bytearray(padded(flat.read()))
    with open(kernel, "rb") as file:
        text = file.read()
    if code[510:512] != b"\x55\xaa":
        sys.exit(f"box_disk: {program} doesn't start with a boot sector")
    sectors = len(code) // SECTOR
    code[NUMBERS:NUMBERS + 18] = struct.pack("<IIIHHH", sectors - 1, sectors, len(text), *size)
    disk = bytes(code) + padded(text)
    if len(disk) > SIZE:
        sys.exit("box_disk: the kernel is too large for the disk")
    disk += bytes(SIZE - len(disk))
    with open(image + ".new", "wb") as file:
        file.write(disk)
    os.replace(image + ".new", image)


if __name__ == "__main__":
    main()
