#!/usr/bin/env python3
"""Compile programs written in Veil: scripts/manifest.py DIRECTORY [FILE.veil...]

The compiler is itself written in Veil (userspace/bin/manifest.veil), so this boots InvisOS,
with the manifest.i that is here, and lets it do the work. FILE.veil becomes
DIRECTORY/FILE.iasm, with the directories it is in. Without files it takes every program of
userspace/, packages/ and tests/. Build the tools first.

No file needs what another one makes, so several machines share the work, each with a disk of its own.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import veil

ROOT = Path(__file__).resolve().parent.parent
MARK = "$ echo @@@ "
MACHINES = max(1, min(6, (os.cpu_count() or 1) // 2))


def is_module(path):
    """Modules of the library and the kernel have a grave, without an address in the kernel; the
    other files there are only summoned."""
    return veil.show(path.read_text(encoding="utf-8")).split(maxsplit=1)[0] == "grave"


def programs():
    """Every .veil with a program or a module; files/ are mistakes."""
    found = [p for d in ("kernel", "drivers", "modules", "userspace", "packages", "tests") for p in (ROOT / d).rglob("*.veil")]
    return sorted(str(p.relative_to(ROOT)) for p in found
                  if p.parent.name != "files" and (p.parent.name not in ("lib", "kernel") or is_module(p)))


def run(*command, **options):
    result = subprocess.run(list(map(str, command)), cwd=ROOT, text=True, capture_output=True, **options)
    if result.returncode:
        sys.exit(f"manifest.py: {command[0]} failed\n{result.stdout}{result.stderr}")
    return result.stdout


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    out, files = Path(sys.argv[1]).resolve(), sys.argv[2:] or programs()
    with tempfile.TemporaryDirectory() as tmp:
        kernel, disk, root = Path(tmp, "kernel.i"), Path(tmp, "disk"), Path(tmp, "root")
        parts = sorted(ROOT.glob("kernel/*.i")) + sorted(ROOT.glob("drivers/*.i"))
        run("target/debug/invis-ld", "--base", "0x8000_0000_0000", *parts, "-o", kernel)
        run("scripts/userspace.sh", root)
        disk.touch()
        with disk.open("r+b") as image:
            image.truncate(128 << 20)
        sources = {*files, *(str(p.relative_to(ROOT)) for d in ("userspace/lib", "kernel", "drivers")
                             for p in (ROOT / d).glob("*.veil"))}
        run("scripts/install.sh", disk, kernel, root, *(f"/src/{f}={ROOT / f}" for f in sorted(sources)))

        def work(number):
            """Every MACHINESth file, the largest first, so that all take about as long."""
            mine = sorted(files, key=lambda f: -(ROOT / f).stat().st_size)[number::MACHINES]
            if not mine:
                return ""
            own = Path(tmp, f"disk{number}")
            shutil.copyfile(disk, own)
            typed = "".join(f"echo @@@ {f}\nmanifest /src/{f} -o /tmp/made\ncat /tmp/made\nrm /tmp/made\n"
                            for f in mine)
            return run("target/debug/invis-vm", "--deterministic", "--disk", own, kernel,
                       "/single=/dev/null", input=typed + "exit\n", timeout=900)

        with ThreadPoolExecutor(MACHINES) as pool:
            screens = list(pool.map(work, range(MACHINES)))
    failed = False
    for part in (part for screen in screens for part in screen.split(MARK)[1:]):
        name, _, rest = part.partition("\n")
        said, _, rest = rest.partition("$ cat /tmp/made\n")
        said = said.split("\n", 2)[-1]  # after the echo and the command
        made, _, _ = rest.partition("$ rm /tmp/made\n")
        if said or not made.startswith(";"):
            print(said.replace("/src/", "").strip() or f"manifest.py: {name} made nothing", file=sys.stderr)
            failed = True
            continue
        target = (out / name).with_suffix(".iasm")
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(made)
    sys.exit(failed)


if __name__ == "__main__":
    main()
