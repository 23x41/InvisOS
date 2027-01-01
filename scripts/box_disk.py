#!/usr/bin/env python3
"""Makes the disk that VirtualBox boots from: the program of crates/invis-box, which kernel to start, and the kernel.

Usage: box_disk.py PROGRAM KERNEL IMAGE WIDTHxHEIGHT[xSCALE]

PROGRAM is the ELF file that cargo makes. Its first sector is the boot sector, which has numbers
at offset 432: how many more sectors the program has; then, in 2 bytes each, the screen's width and
height, and how many times larger than 8 x 16 its letters are. The rest is as docs/ISA.md has it under
"Updates": the state in block 127, then two places for kernels, of which this fills the first, and one for
the rescue program."""
import os
import struct
import subprocess
import sys
import tempfile

SECTOR = 512
NUMBERS = 432
BLOCK = 4096
STATE, PLACE, PLACE_BLOCKS = 127, 128, 1536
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
    code[NUMBERS:NUMBERS + 10] = struct.pack("<IHHH", sectors - 1, *size)
    if len(code) > STATE * BLOCK or len(text) > PLACE_BLOCKS * BLOCK:
        sys.exit("box_disk: the program or the kernel is too large for its place")
    state = struct.pack("<8s7Q", b"InvisBt1", 0, 0, 0, len(text), 0, 0, 0)
    disk = bytes(code).ljust(STATE * BLOCK, b"\0") + state.ljust(BLOCK, b"\0") + text
    disk += bytes(SIZE - len(disk))
    with open(image + ".new", "wb") as file:
        file.write(disk)
    os.replace(image + ".new", image)


if __name__ == "__main__":
    main()
