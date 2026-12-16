#!/usr/bin/env python3
"""Show Veil source in readable form, or hide it, as the programs unveil and veil do inside
InvisOS (docs/LANGUAGE.md):

  scripts/veil.py show FILE.veil              to standard output
  scripts/veil.py hide READABLE FILE.veil     - as READABLE is standard input
"""
import sys
from pathlib import Path

MARKS = [chr(0x200B), chr(0x200C), chr(0x200D)]
GROUPS = ["".join(MARKS[n // d % 3] for d in (27, 9, 3, 1)) for n in range(81)]


def hide(text):
    """Newline is 0, a space is 1, and other characters are 128 minus their ASCII code.
    Like opcodes, 0-79 take one group, and 80 and up the group 80 and another."""
    out = []
    for c in text:
        value = {"\n": 0, " ": 1}.get(c, 128 - ord(c))
        if not 0 <= value <= 95 or c in "\0\x7f":
            sys.exit(f"veil: {c!r} can't be hidden: only printable ASCII can")
        out.append(GROUPS[value] if value < 80 else GROUPS[80] + GROUPS[value - 80])
    return "".join(out)


def show(hidden):
    if set(hidden) - set(MARKS) or len(hidden) % 4:
        sys.exit("unveil: this isn't Veil")
    out, long = [], False
    for at in range(0, len(hidden), 4):
        value = GROUPS.index(hidden[at:at + 4])
        if value == 80 and not long:
            long = True
            continue
        value += 80 * long
        long = False
        if value > 95:
            sys.exit("unveil: this isn't Veil")
        out.append("\n" if value == 0 else " " if value == 1 else chr(128 - value))
    if long:
        sys.exit("unveil: this isn't Veil")
    return "".join(out)


if __name__ == "__main__":
    if len(sys.argv) == 3 and sys.argv[1] == "show":
        sys.stdout.write(show(Path(sys.argv[2]).read_text(encoding="utf-8")))
    elif len(sys.argv) == 4 and sys.argv[1] == "hide":
        source = sys.stdin.read() if sys.argv[2] == "-" else Path(sys.argv[2]).read_text(encoding="utf-8")
        Path(sys.argv[3]).write_text(hide(source), encoding="utf-8")
    else:
        sys.exit(__doc__)
