#!/usr/bin/env python3
"""Check that .i files hold only the three characters and have their source beside them,
that .veil files hold Veil, and that every other text file holds no invisible characters at
all. PDFs, pictures and packed files (reliquary/ and rebirth/) are not text."""
import os
import sys
from pathlib import Path

import veil

SKIP = {".git", "target", "build", "images", "reliquary", "rebirth", "__pycache__"}
ALPHABET = set(map(chr, (0x200B, 0x200C, 0x200D)))
# Also the characters of the first alphabet, which are just as hard to see.
HIDDEN = ALPHABET | set(map(chr, (0x2060, 0xFEFF, 0x180E)))


def problems(path):
    data = path.read_bytes()
    if path.suffix == ".veil":
        try:
            veil.show(data.decode("utf-8"))
        except (UnicodeDecodeError, SystemExit):
            yield "isn't Veil"
        return
    if path.suffix == ".i":
        if not path.with_suffix(".iasm").exists() and not path.with_suffix(".veil").exists():
            yield "has no .iasm or .veil beside it"
        try:
            if set(data.decode("utf-8")) - ALPHABET:
                yield "contains characters outside the alphabet"
        except UnicodeDecodeError:
            yield "is not valid UTF-8"
        return
    for number, line in enumerate(data.decode("utf-8", "replace").split("\n"), 1):
        for c in sorted(HIDDEN & set(line)):
            yield f"line {number}: invisible character U+{ord(c):04X}; write it as an escape"


def main():
    failed = False
    for folder, folders, files in os.walk(Path(__file__).resolve().parent.parent):
        folders[:] = sorted(set(folders) - SKIP)
        for name in sorted(files):
            path = Path(folder, name)
            if not path.is_file() or path.suffix in (".pdf", ".png"):
                continue
            for problem in problems(path):
                print(f"{path}: {problem}", file=sys.stderr)
                failed = True
    return failed


if __name__ == "__main__":
    sys.exit(main())
