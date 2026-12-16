#!/usr/bin/env python3
"""Stop InvisOS after every possible number of disk writes, and see that it recovers.

  stop_test.py VM KERNEL IMAGE INPUT AFTER [MODULE...]

INPUT is typed at a system booted from a copy of IMAGE, which stops dead after 0 disk
writes, then after 1, and so on until the session ends by itself. Each time the disk
must be safe (check_disk.py --stopped), the system must boot from it again, and after
the fsck at boot the disk must have no errors at all (check_disk.py). AFTER is typed at
that second boot, and must lead to "echo alive". MODULEs are boot modules for the VM.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CUT_OFF = 75  # the VM's exit status for --stop-after-writes
CHECK = Path(__file__).with_name("check_disk.py")


def main():
    vm, kernel, image, session, after, *modules = sys.argv[1:]
    typed = Path(session).read_bytes()
    typed_after = Path(after).read_bytes()

    def boot(disk, keys, *options):
        return subprocess.run([vm, "--deterministic", "--disk", disk, *options, kernel, *modules],
                              input=keys, capture_output=True, timeout=60)

    def check(disk, *options):
        return subprocess.run([sys.executable, CHECK, *options, disk], capture_output=True)

    def stop_after(writes):
        """None if the session ended first, otherwise what went wrong, or ""."""
        disk = os.path.join(folder, f"{writes}.img")
        shutil.copyfile(image, disk)
        try:
            status = boot(disk, typed, "--stop-after-writes", str(writes)).returncode
            if status == 0:
                return None
            if status != CUT_OFF:
                return f"the VM's status was {status}"
            result = check(disk, "--stopped")
            if result.returncode:
                return "the disk was not safe: " + result.stderr.decode()
            result = boot(disk, typed_after)
            if result.returncode or b"alive\n" not in result.stdout:
                return "it did not boot again: " + result.stdout.decode(errors="replace")
            result = check(disk)
            return "fsck left errors: " + result.stderr.decode() if result.returncode else ""
        finally:
            os.remove(disk)

    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(os.cpu_count()) as pool:
        writes = 0
        while True:
            batch = range(writes, writes + 4 * (os.cpu_count() or 1))
            for count, result in zip(batch, pool.map(stop_after, batch)):
                if result is None:
                    print(f"stopped safely at {count} places")
                    return 0 if count else 1
                if result:
                    print(f"stopped after {count} writes: {result}", file=sys.stderr)
                    return 1
            writes = batch.stop


if __name__ == "__main__":
    sys.exit(main())
