#!/usr/bin/env python3
"""Write the pages that `man` shows inside InvisOS into userspace/man/.

Each program's page is the comment at the top of its source, which says what it does;
each chapter of the manual becomes a page under chapters/, with everything pulled in.
Run by `make invis`; with --check, only say whether the pages are current.
"""
import sys
from pathlib import Path

import build_manual
import veil

ROOT = Path(__file__).resolve().parent.parent
MAN = ROOT / "userspace/man"
HEADER = "Made by scripts/manpages.py. Do not edit: run make invis.\n"


def source(path):
    """The readable text of a program, whether it is Veil or assembly."""
    text = path.read_text(encoding="utf-8")
    return veil.show(text) if path.suffix == ".veil" else text


def heading(path):
    """The comment at the top of a program, without its marks."""
    lines = []
    for line in source(path).split("\n"):
        if path.suffix == ".veil":
            if not line.startswith("vvv"):
                break
            lines.append(line[4:] if line.startswith("vvv ") else line[3:])
        else:
            if not line.startswith(";"):
                break
            lines.append(line[2:] if line.startswith("; ") else line[1:])
    while lines and not lines[-1].strip():
        lines.pop()
    return "\n".join(lines)


def pages():
    """Every page, by the name it is installed under."""
    out = {}
    for folder in "bin", "sbin":
        for path in sorted((ROOT / "userspace" / folder).glob("*.veil")):
            text = heading(path)
            if text:
                out[path.stem] = text + "\n"
    for name, text in build_manual.sources():
        out[f"chapters/{name.split('-', 1)[1]}"] = text.strip() + "\n"
    return out


def main():
    wanted = pages()
    if "--check" in sys.argv:
        there = {str(p.relative_to(MAN)): p.read_text(encoding="utf-8")
                 for p in MAN.rglob("*") if p.is_file()}
        if there != wanted:
            sys.exit("stale: userspace/man (run make invis)")
        print("man: the pages are current")
        return
    for path in sorted(MAN.rglob("*"), reverse=True):
        path.unlink() if path.is_file() else path.rmdir()
    for name, text in wanted.items():
        path = MAN / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    print(f"generated: {len(wanted)} pages in userspace/man")


main()
