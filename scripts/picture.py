#!/usr/bin/env python3
"""Compares a picture that invis-vm took (PPM) with the expected one (PNG), pixel for pixel:

  scripts/picture.py TAKEN.ppm EXPECTED.png          says where they differ, with status 1
  scripts/picture.py --save TAKEN.ppm EXPECTED.png   makes TAKEN the expected one: look at it first
"""
import struct
import sys
import zlib
from pathlib import Path


def read_ppm(data):
    kind, size, most, pixels = data.split(b"\n", 3)
    if kind != b"P6" or most != b"255":
        raise ValueError("not a PPM file as invis-vm writes it")
    width, height = map(int, size.split())
    return width, height, pixels


def read_png(data):
    """8 bits for each of red, green and blue, with or without transparency, which is left out."""
    at, packed = 8, b""
    while at < len(data):
        length, kind = struct.unpack(">I4s", data[at:at + 8])
        part = data[at + 8:at + 8 + length]
        if kind == b"IHDR":
            width, height, depth, colours, _, _, interlaced = struct.unpack(">IIBBBBB", part)
            if depth != 8 or colours not in (2, 6) or interlaced:
                raise ValueError("a PNG file of another kind")
        elif kind == b"IDAT":
            packed += part
        at += length + 12
    each = 3 if colours == 2 else 4
    step = width * each
    raw, above, rows = zlib.decompress(packed), bytearray(step), []
    for y in range(height):
        start = y * (step + 1)
        how, row = raw[start], bytearray(raw[start + 1:start + 1 + step])
        for i in range(step) if how else ():
            left = row[i - each] if i >= each else 0
            corner = above[i - each] if i >= each else 0
            if how == 1:
                guess = left
            elif how == 2:
                guess = above[i]
            elif how == 3:
                guess = (left + above[i]) // 2
            else:
                far = [abs(above[i] - corner), abs(left - corner), abs(left + above[i] - 2 * corner)]
                guess = (left, above[i], corner)[far.index(min(far))]
            row[i] = (row[i] + guess) & 255
        above = row
        if each == 4:
            row = bytearray(b for i in range(0, step, 4) for b in row[i:i + 3])
        rows.append(bytes(row))
    return width, height, b"".join(rows)


def write_png(width, height, pixels):
    def part(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = b"".join(b"\0" + pixels[y * width * 3:(y + 1) * width * 3] for y in range(height))
    return (b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
            + part(b"IDAT", zlib.compress(rows, 9)) + part(b"IEND", b""))


def difference(one, other):
    """What is different, in words, or None."""
    if one[:2] != other[:2]:
        return f"{one[0]} x {one[1]} pixels, not {other[0]} x {other[1]}"
    if one[2] == other[2]:
        return None
    width = one[0]
    wrong = [i // 3 for i in range(0, len(one[2]), 3) if one[2][i:i + 3] != other[2][i:i + 3]]
    (y, x), first = divmod(wrong[0], width), 3 * wrong[0]
    columns = [i % width for i in wrong]
    return (f"{len(wrong)} pixels differ, in columns {min(columns)}-{max(columns)} and rows "
            f"{y}-{wrong[-1] // width}; the one at {x}, {y} is {one[2][first:first + 3].hex()}, "
            f"not {other[2][first:first + 3].hex()}")


def main():
    save = sys.argv[1:2] == ["--save"]
    names = sys.argv[1 + save:]
    if len(names) != 2:
        sys.exit(__doc__)
    taken = read_ppm(Path(names[0]).read_bytes())
    if save:
        Path(names[1]).write_bytes(write_png(*taken))
        return
    wrong = difference(taken, read_png(Path(names[1]).read_bytes()))
    if wrong:
        sys.exit(f"{names[1]}: {wrong}")


if __name__ == "__main__":
    main()
