#!/usr/bin/env python3
"""/sbin/enlarge, on disks made for it: every file must stay, wherever the machine stops.

  enlarge_test.py VM KERNEL ROOT SYSTEM

ROOT has the linked programs, and SYSTEM is a disk with InvisOS, which fills the disks. The disk to
enlarge is the second one, and the first is then empty, so that init starts a shell. After every number of disk writes the machine stops once; then enlarge
runs again and must finish. scripts/check_disk.py looks at the disk each time.
"""

import os
import shutil
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

CUT_OFF = 75  # the VM's exit status for --stop-after-writes
CHECK = Path(__file__).with_name("check_disk.py")
MIB = 1 << 20
PROGRAMS = "sbin/init", "bin/sh", "bin/echo", "sbin/fsck", "sbin/enlarge"
# Two files that grow in turn have many extents each, and then lists of them. What is removed
# leaves holes.
FILL = """mkfs /dev/disk1
mount /dev/disk1 /mnt
mkdir /mnt/d
mkdir /mnt/d/e
echo first > /mnt/d/first
cat /boot/large /boot/large > /mnt/hole
for i in 1 2 3 4 5 6 7 8 9 10 11 12; do cat /boot/small >> /mnt/d/a; cat /boot/small >> /mnt/d/b; done
ln /mnt/d/a /mnt/d/e/same
ln -s d/first /mnt/link
mknod /mnt/null 1
chmod 600 /mnt/d/b
chown 1000:1000 /mnt/d/b
rm /mnt/hole
cat /boot/large > /mnt/last
umount /mnt
fsck /dev/disk1 && echo good
"""


def main():
    vm, kernel, root, system = sys.argv[1:]

    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(os.cpu_count()) as pool:
        modules = [f"/{name}={root}/{name}.i" for name in PROGRAMS]
        single = ["/single=/dev/null"]
        for name, size in ("small", 5000), ("large", 300_000):
            Path(folder, "data-" + name).write_bytes(bytes(at * at // 7 % 251 for at in range(size)))
            single.append(f"/{name}={folder}/data-{name}")

        def boot(disk, keys, *options, installed=False):
            # The VM locks its disks, so each machine has a first one of its own.
            first = disk + ".first"
            if installed:
                shutil.copyfile(system, first)
            else:
                Path(first).write_bytes(bytes(4096))
            result = subprocess.run([vm, "--deterministic", "--disk", first, "--disk", disk, *options, kernel,
                                     *(single if installed else modules)],
                                    input=keys.encode(), capture_output=True, timeout=300)
            return result.returncode, (result.stdout + result.stderr).decode(errors="replace")

        def files(disk, *options):
            result = subprocess.run([sys.executable, CHECK, *options, "--list", disk], capture_output=True, text=True)
            if result.returncode:
                sys.exit(f"{disk}: {result.stderr}")
            return result.stdout

        def make(name, size):
            disk = os.path.join(folder, name)
            Path(disk).touch()
            os.truncate(disk, size)
            _, said = boot(disk, FILL, installed=True)
            if "\ngood\n" not in said:
                sys.exit(f"the disk {name} was not made: {said}")
            if len(files(disk).splitlines()) != 10:
                sys.exit(f"the disk {name} has the wrong files: {said}")
            return disk

        def superblock(disk):
            with open(disk, "rb") as file:
                return struct.unpack("<8s5Q", file.read(48))

        def enlarge(disk):
            return boot(disk, "enlarge /dev/disk1 && echo done\nfsck /dev/disk1 && echo good\n")[1]

        small = make("small", 4 * MIB)
        before = files(small)
        with open(small, "rb") as file:
            table = file.read(32 * 4096)[superblock(small)[4] * 4096:]
        lists = sum(struct.unpack_from("<Q", table, at + 40)[0] != 0 for at in range(0, 64 * 128, 128))
        if lists < 2:
            sys.exit("the files have no lists of extents, so this tests too little")

        # Sizes: the table grows; the bitmap as well; the old disk is smaller than the new table
        for old, new in (4, 16), (4, 5), (100, 200), (4, 1024):
            disk = make(f"from{old}to{new}", old * MIB)
            listed = files(disk)
            os.truncate(disk, new * MIB)
            said = enlarge(disk)
            blocks = new * MIB // 4096
            if f"to {blocks} blocks\n" not in said or "\ndone\n" not in said or "\ngood\n" not in said:
                sys.exit(f"from {old} to {new} MiB: {said}")
            if files(disk) != listed or superblock(disk)[1:3] != (blocks, blocks // 4):
                sys.exit(f"from {old} to {new} MiB: the disk is not what it should be")
            os.remove(disk)

        # What it must refuse, without a change
        def refuse(text, change, keys="enlarge /dev/disk1 || echo refused\n", installed=False):
            disk = os.path.join(folder, "refused")
            shutil.copyfile(small, disk)
            change(disk)
            was = Path(disk).read_bytes()
            said = boot(disk, keys, installed=installed)[1]
            if text not in said or "\nrefused\n" not in said or Path(disk).read_bytes() != was:
                sys.exit(f"it should have said {text!r}: {said}")

        def poke(at, value):
            def change(disk):
                os.truncate(disk, 16 * MIB)
                with open(disk, "r+b") as file:
                    file.seek(at)
                    file.write(struct.pack("<Q", value))
            return change

        refuse("must become larger", lambda disk: os.truncate(disk, 4 * MIB + 8192))
        refuse("there is no InvisFS", poke(0, 5))
        refuse("superblock does not make sense", poke(24, 5))
        # The root directory's first extent goes past the end.
        refuse("has errors", poke(superblock(small)[4] * 4096 + 56, 99999))
        refuse("enlarge: /dev/disk1: ", lambda disk: os.truncate(disk, 16 * MIB),
               "mount /dev/disk1 /mnt\nenlarge /dev/disk1 || echo refused\n", installed=True)
        if "as large as its disk already" not in enlarge(small) or files(small) != before:
            sys.exit("a disk that is full already should stay as it is")

        def stop_after(writes):
            """None if it ended first, otherwise what went wrong, or "", and whether it was begun."""
            disk = os.path.join(folder, f"{writes}.img")
            shutil.copyfile(small, disk)
            os.truncate(disk, 16 * MIB)
            try:
                status, said = boot(disk, "enlarge /dev/disk1\n", "--stop-after-writes", str(writes))
                if status == 0:
                    return None
                if status != CUT_OFF:
                    return f"the VM's status was {status}: {said}", 0
                magic = superblock(disk)[0]
                if magic == b"InvisFS1" and files(disk, "--stopped") != before:
                    return "the files changed before the end", 0
                said = enlarge(disk)
                if "\ndone\n" not in said or "\ngood\n" not in said:
                    return f"it did not finish: {said}", 0
                if files(disk) != before or superblock(disk)[1] != 4096:
                    return "the disk is not what it should be", 0
                return "", magic == b"InvisFSm"
            finally:
                os.remove(disk)

        writes = finished = 0
        while True:
            batch = range(writes, writes + 4 * (os.cpu_count() or 1))
            for count, result in zip(batch, pool.map(stop_after, batch)):
                if result is None:
                    if not finished:
                        sys.exit("it was never stopped while moving the copy")
                    print(f"enlarged, and stopped safely at {count} places, {finished} of them halfway")
                    return
                if result[0]:
                    sys.exit(f"stopped after {count} writes: {result[0]}")
                finished += result[1]
            writes = batch.stop


if __name__ == "__main__":
    main()
