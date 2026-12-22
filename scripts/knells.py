#!/usr/bin/env python3
"""Makes the cases of tests/disk/knells: short WAV files of every kind that dirge reads, and for each the file
that `dirge -o` must make of it, worked out here with fractions; and the sounds of tests/screen/player. Run by hand, only to change them."""
import math
import os
import random
import struct
from fractions import Fraction

FILES = "tests/disk/knells/files"
PLAYED = "tests/screen/player/files"
RATE, CHUNK = 48000, 512


def packed(value, size):
    """A sample of -1 to 1."""
    if size == 1:
        return bytes([min(255, max(0, round(value * 127) + 128))])
    top = (1 << (8 * size - 1)) - 1
    return round(value * top).to_bytes(size, "little", signed=True)


def top_bits(data):
    """What is left of a sample when it has 16 bits."""
    if len(data) == 1:
        return (data[0] - 128) * 256
    return struct.unpack("<h", data[-2:])[0]


def file(rate, ears, size, data, before=b"", kind=1, says=None):
    frame = ears * size
    about = struct.pack("<HHIIHH", kind, ears, rate, rate * frame, frame, size * 8)
    says = len(data) if says is None else says
    parts = b"WAVE" + before + b"fmt " + struct.pack("<I", len(about)) + about + b"data" + struct.pack("<I", says) + data
    return b"RIFF" + struct.pack("<I", len(parts)) + parts


def wanted(rate, frames):
    """Between two frames on the line from one to the other, and silence up to a whole chunk. A frame at the
    end goes on into the silence."""
    step = (rate << 32) // RATE
    out, place, last = [], 0, len(frames)
    get = lambda i: frames[i] if i < last else (0, 0)
    while len(out) % CHUNK or (place >> 32) < last:
        i, part = place >> 32, (place & 0xffff_ffff) >> 16
        out.append([math.floor(Fraction(a * (65536 - part) + b * part, 65536)) for a, b in zip(get(i), get(i + 1))])
        place += step
    return b"".join(struct.pack("<hh", *pair) for pair in out)


def main():
    random.seed(37)
    cases = {
        "same": (48000, 2, 2, 700, {}), "lower": (44100, 1, 2, 1100, {}), "old": (11025, 1, 1, 300, {}),
        "fine": (96000, 2, 3, 2500, {}), "finest": (22050, 2, 4, 400, {"kind": 0xfffe}),
        "many": (32000, 6, 2, 500, {"before": b"LIST\x05\0\0\0abcde\0"}), "cut": (48000, 1, 2, 600, {"says": 1 << 30}),
        "one": (8000, 1, 2, 1, {}), "none": (48000, 2, 2, 0, {}),
    }
    os.makedirs(FILES, exist_ok=True)
    for name, (rate, ears, size, count, more) in cases.items():
        # A tone for each ear, with some noise, and now and then as loud as it can be
        frames = [[packed(random.choice([1, -1]) if random.random() < 0.02 else
                          0.7 * math.sin(i * (0.1 + 0.03 * ear)) + 0.1 * random.uniform(-1, 1), size)
                   for ear in range(ears)] for i in range(count)]
        data = b"".join(b"".join(frame) for frame in frames)
        heard = [(top_bits(frame[0]), top_bits(frame[min(1, ears - 1)])) for frame in frames]
        with open(f"{FILES}/{name}.wav", "wb") as out:
            out.write(file(rate, ears, size, data, **more))
        with open(f"{FILES}/{name}.made", "wb") as out:
            out.write(file(RATE, 2, 2, wanted(rate, heard)))
    # For the screen test: a bell that is struck again and again, and a tone that rises. 8000 samples of a byte a second
    os.makedirs(PLAYED, exist_ok=True)
    bell = [0.9 * math.exp(-(i % 4000) / 900) * math.sin(i * 0.35) for i in range(24000)]
    rise = [0.6 * math.sin(i * (0.05 + i / 120000)) for i in range(32000)]
    for name, sound in {"bell": bell, "rise": rise}.items():
        with open(f"{PLAYED}/{name}.wav", "wb") as out:
            out.write(file(8000, 1, 1, b"".join(packed(value, 1) for value in sound)))
    data = bytes(64)
    for name, bad in {"real.wav": file(48000, 2, 4, data, kind=3), "short.wav": file(48000, 2, 2, data)[:30],
                      "silly.wav": file(0, 2, 2, data)}.items():
        with open(f"{FILES}/{name}", "wb") as out:
            out.write(bad)


if __name__ == "__main__":
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    main()
