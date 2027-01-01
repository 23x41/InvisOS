#!/usr/bin/env python3
"""/sbin/rebirth: whole updates on a machine that starts from a boot disk, good ones and bad ones.

  rebirth_test.py VM KERNEL ROOT TOOLS

ROOT has the linked programs, TOOLS is the directory of invis-asm. The releases are made here,
with a key that is no secret, and are on the machine's own disk. Kernels that don't start, hang or stop, and
systems without a shell, must all end with the old InvisOS and its files. While files are changed and brought
back the machine stops once after every disk write, and while a release is fetched after every 97th; each
time the next start must lead to one InvisOS or the other, whole. scripts/check_disk.py looks at each disk.
"""
import hashlib
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import rebirth
import reliquary as r

CUT_OFF = 75  # the VM's exit status for --stop-after-writes
ROOT = Path(__file__).resolve().parent.parent
SECRET = 0x1057_0FF0_0D1E
# The layout of the boot disk once more, to catch mistakes in the others
BLOCK, STATE, PLACES, SIZE = 4096, 127, (128, 1664), 16 << 20
ACCOUNTS = "rootpass\nrootpass\nann\nannpass\nannpass\n"
LOGIN = "root\nrootpass\n"
HALTS = "start:\n    LIT r0, 0\n    HALT r0\n"
OURS = b"# Somebody's authority\n"


def sign(secret, text):
    """A signature without Python's cryptography; the same number for each text is fine, as nothing is secret."""
    z = int.from_bytes(hashlib.sha256(text).digest(), "big")
    k = int.from_bytes(hashlib.sha256(b"k" + text).digest(), "big") % r.N
    x = r.times(k, r.G)[0] % r.N
    return f"seal {x:064x}{pow(k, -1, r.N) * (z + x * secret) % r.N:064x}\n".encode() + text


def make_release(folder, name, number, changes, gone, kernel, machine=1, secret=SECRET, spoil=lambda text: text,
                 break_files=False):
    """Writes a release, and gives what install.sh needs to put it in /test/NAME"""
    store = {}
    text = spoil(rebirth.body(number, f"release {name}", machine, kernel, changes, gone, store))
    store["list"] = sign(secret, text)
    for file, data in store.items():
        (folder / f"{name}-{file}").write_bytes(data[:-1] + b"?" if break_files and file != "list" else data)
    return [f"/test/{name}/{file}={folder / f'{name}-{file}'}" for file in store]


def public_key(folder):
    """The same for the key, without the 04 at its start"""
    point = r.times(SECRET, r.G)
    (folder / "key").write_text(f"{point[0]:064x}{point[1]:064x}\n")
    return f"/test/key={folder / 'key'}"


def assemble(tools, path, source):
    """A kernel that does something else than it should"""
    Path(f"{path}.iasm").write_text(source)
    subprocess.run([f"{tools}/invis-asm", f"{path}.iasm", "-o", f"{path}.i"], check=True)
    return Path(f"{path}.i").read_bytes()


def use(name):
    """A command: releases come from /test/NAME."""
    return f"echo /test/{name} 04$(cat /test/key) > /etc/rebirth\n"


def main():
    vm, kernel_file, root, tools = sys.argv[1:]
    kernel = Path(kernel_file).read_bytes()
    files = rebirth.system(root)

    with tempfile.TemporaryDirectory() as folder, ThreadPoolExecutor(os.cpu_count()) as pool:
        folder = Path(folder)
        extra = []

        def release(name, number, changes, gone=(), kernel=kernel, **options):
            extra.extend(make_release(folder, name, number, changes, gone, kernel, **options))

        trust = files["/etc/trust"][1]
        # What differs in the new InvisOS: a program, one more, text, one that runs as root; one is gone.
        changes = {"/bin/true": files["/bin/false"], "/bin/new": files["/bin/echo"],
                   "/bin/su": ("master", files["/bin/echo"][1]), "/src/new/deep.veil": ("plain", files["/bin/true"][1]),
                   "/lib/songs/new": ("program", b"a new song\n"), "/etc/trust": ("plain", b"# New\n" + trust),
                   "/bin/echo": files["/bin/echo"]}  # the last one is the same
        gone = ["/bin/cmp", "/bin/neverwas"]
        release("good", 2, changes, gone)
        # For stopping after every write: one of each kind, all small, since one block of a file is like the next
        small = {"/bin/false": files["/sbin/mknod"], "/lib/songs/new": ("program", b"a new song\n"),
                 "/lib/songs/waltz": ("program", b"another song\n")}
        release("small", 2, small, ["/lib/man/cmp"])
        release("better", 3, {"/bin/new": files["/bin/true"]})
        release("same", 4, {path: file for path, file in files.items() if not path.startswith("/src/")})
        release("damaged", 5, changes, kernel=kernel[:len(kernel) // 24 * 12])
        release("hangs", 5, changes, kernel=assemble(tools, folder / "hangs", "start:\n    JMP start\n"))
        release("halts", 5, changes, kernel=assemble(tools, folder / "halts", HALTS))
        release("shellless", 5, {**changes, "/bin/sh": files["/bin/false"]}, gone)
        release("ends", 5, {**changes, "/sbin/init": files["/bin/true"]}, gone)
        release("none", 1, changes)
        release("forged", 5, changes, secret=SECRET + 1)
        release("needy", 5, changes, machine=99)
        release("broken", 5, {"/bin/new": files["/bin/echo"]}, break_files=True)
        for name, old, new in (("later", b"rebirth 1\n", b"rebirth 2\n"), ("passwd", b"/etc/trust", b"/etc/passwd"),
                               ("dots", b"/lib/songs/new", b"/lib/../etc/shadow"), ("headless", b"\nkernel ", b"\nkennel "),
                               ("kinds", b"file master", b"file mister"), ("short", b"file program groups /bin/new", b"file")):
            release(name, 5, changes, spoil=lambda text, old=old, new=new: text.replace(old, new))
        extra.append(public_key(folder))

        def check(disk, *options):
            result = subprocess.run([sys.executable, ROOT / "scripts/check_disk.py", *options, disk],
                                    capture_output=True, text=True)
            if result.returncode:
                sys.exit(f"{disk}: {result.stdout}{result.stderr}")
            return result.stdout

        def listing(disk):
            """The files on a disk, but for those of rebirth itself and the directories, which have other inodes"""
            return [line for line in check(disk, "--list").splitlines()
                    if " directory " not in line and not line.startswith(("/lib/rebirth/", "/etc/rebirth "))]

        def state(disk):
            with open(f"{disk}.boot", "rb") as file:
                file.seek(STATE * BLOCK)
                return dict(zip(("magic", "machine", "place", "job", "zero", "one", "rescue", "undo"),
                                struct.unpack("<8s7Q", file.read(64))))

        def copy(disk, name):
            for end in "", ".boot":
                subprocess.run(["cp", "--sparse=always", f"{disk}{end}", folder / f"{name}{end}"], check=True)
            return folder / name

        def boot(disk, keys, *options):
            result = subprocess.run([vm, "--deterministic", "--disk", disk, "--boot", f"{disk}.boot", *options],
                                    input=keys.encode(), capture_output=True, timeout=600)
            return result.returncode, (result.stdout + result.stderr).decode(errors="replace")

        def expect(what, said, *wanted):
            for text in wanted:
                if text not in said:
                    sys.exit(f"{what}: no {text!r} in\n{said[-6000:]}")

        system = folder / "system"
        system.touch()
        os.truncate(system, 96 << 20)
        subprocess.run([ROOT / "scripts/install.sh", system, kernel_file, root, *extra], check=True)
        text = struct.pack("<8s7Q", b"InvisBt1", 0, 0, 0, len(kernel), 0, 0, 0)
        image = b"the program that boots".ljust(STATE * BLOCK, b"\0") + text.ljust(BLOCK, b"\0") + kernel
        (folder / "system.boot").write_bytes(image.ljust(SIZE, b"\0"))
        _, said = boot(system, ACCOUNTS + LOGIN + f"echo \"{OURS.decode().strip()}\" >> /etc/trust\nhalt\n")
        expect("the first start", said, "login: ")
        old = listing(system)

        def whole(what, disk, new):
            """Says which InvisOS is on a disk: all of it must be"""
            now = listing(disk)
            if now == old:
                return "old"
            if now != new:
                sys.exit(f"{what}: this is neither the old nor the new InvisOS:\n" + "\n".join(sorted(set(now) ^ set(old)))[:3000])
            return "new"

        # A good one, as somebody would do it
        ready = copy(system, "ready")
        _, said = boot(ready, LOGIN + use("good") + "rebirth\nrebirth gather\nrebirth begin\nrebirth begin\nrebirth\nhalt\n")
        expect("getting ready", said, "nobody wrote down", "InvisOS 2, release good\nis newer", "is ready: 7 files",
               "one is ready already", "The new one is ready")
        if listing(ready) != old or state(ready)["job"] != 1:
            sys.exit(f"rebirth begin has changed files, or got nothing ready: {state(ready)}, {set(listing(ready)) ^ set(old)}")
        done = copy(ready, "done")
        _, said = boot(done, LOGIN + "rebirth\ntrue || echo otherwise\nnew one\nstat /bin/su\nls /lib/rebirth/new\nhalt\n")
        expect("a good release", said, "Putting the new InvisOS in", "rebirth: it works", "This is InvisOS 2, release good",
               "otherwise\n", "one\n", "rebirth undo brings")
        new = listing(done)
        for line, here in (("/bin/new ", True), ("/bin/cmp ", False), ("/src/new/deep.veil", True)):
            if any(line in f"{other} " for other in new) != here:
                sys.exit(f"a good release: {line} is wrong")
        now = state(done)
        if (now["place"], now["job"], now["undo"]) != (1, 0, 1):
            sys.exit(f"a good release: the state is {now}")
        with open(f"{done}.boot", "rb") as file:
            file.seek(PLACES[1] * BLOCK)
            if file.read(len(kernel)) != kernel:
                sys.exit("a good release: the kernel isn't in the second place")
        back = copy(done, "back")
        expect("undo", boot(back, LOGIN + "cat /etc/trust | tail -n 1\nrebirth undo\nhalt\n")[1], "authority\n", "halt -r brings")
        undone = copy(back, "undone")
        expect("undo", boot(undone, LOGIN + "rebirth undo\nhalt\n")[1], "Bringing the old", "this is the old InvisOS again",
               "there is no old InvisOS")
        if whole("undo", undone, new) != "old" or state(undone)["place"] != 0:
            sys.exit("undo didn't bring the old InvisOS back")

        # The small one: ready, done, and when the old one is to come back
        small_ready = copy(system, "small-ready")
        boot(small_ready, LOGIN + use("small") + "rebirth begin\nhalt\n")
        small_back = copy(small_ready, "small-back")
        expect("the small release", boot(small_back, LOGIN + "rebirth undo\nhalt\n")[1], "halt -r brings")
        small_new = listing(small_back)
        if len(set(small_new) ^ set(old)) != 6:
            sys.exit(f"the small release: {set(small_new) ^ set(old)}")

        tried = []

        def stop_at(kind, disk, keys, results):
            def one(writes):
                part = copy(disk, f"{kind}-{writes}")
                try:
                    status, said = boot(part, keys, "--stop-after-writes", str(writes))
                    if status == 0:
                        return None
                    if status != CUT_OFF:
                        sys.exit(f"{kind}, {writes} writes: status {status}\n{said[-3000:]}")
                    check(part, "--stopped")
                    if state(part)["job"] == 2:
                        tried.append(True)
                        in_trial(part)
                    status, said = boot(part, "")  # the input ends at the login, and so does the machine
                    if status != 0:
                        sys.exit(f"{kind}, {writes} writes: then status {status}\n{said[-3000:]}")
                    found = whole(f"{kind}, {writes} writes", part, small_new)
                    if found not in results or state(part)["job"] != 0:
                        sys.exit(f"{kind}, {writes} writes: {found}, {state(part)}\n{said[-3000:]}")
                    return found
                finally:
                    for end in "", ".boot", ".new":
                        (folder / f"{kind}-{writes}{end}").unlink(missing_ok=True)
            step = 97 if kind == "fetching" else 1
            count, found = 1, []
            while True:
                batch = list(pool.map(one, range(count, count + step * 48, step)))
                found += [result for result in batch if result]
                if None in batch:
                    return found
                count += step * 48

        def in_trial(disk):
            """The power goes while the new InvisOS is on trial, which writes nothing before it works."""
            disk = copy(disk, f"{disk.name}-tried")
            with open(f"{disk}.boot", "r+b") as file:
                file.seek(STATE * BLOCK + 24)
                file.write(struct.pack("<Q", 3))
            _, said = boot(disk, "")
            expect("a stop during the trial", said, "Bringing the old InvisOS back", "didn't work")
            if whole("a stop during the trial", disk, None) != "old":
                sys.exit("a stop during the trial didn't bring the old InvisOS back")

        def fails(name, *wanted, system=system):
            disk = copy(system, name)
            _, said = boot(disk, LOGIN + use(name) + "rebirth begin\nhalt -r\n" + LOGIN + "rebirth\nhalt\n")
            expect(name, said, "is ready: ", "the old one comes back", "Bringing the old InvisOS back",
                   "the new InvisOS didn't work", *wanted)
            if whole(name, disk, None) != "old" or state(disk)["place"] != 0:
                sys.exit(f"{name}: the old InvisOS didn't come back")

        def refusals():
            disk = copy(done, "refusals")
            cases = {"none": "older than the one", "good": "InvisOS 2 is the newest", "forged": "isn't signed",
                     "needy": "machine is too old", "broken": "not what the list says", "later": "for a newer InvisOS",
                     "nowhere": "no such file", **dict.fromkeys(("passwd", "dots", "headless", "kinds", "short"), "not a list")}
            keys = "".join(f"{use(name)}rebirth begin\necho end of {name}\n" for name in cases)
            _, said = boot(disk, LOGIN + "su -c 'rebirth undo' ann\n" + keys + "echo x > /etc/rebirth\nrebirth begin\nhalt\n")
            for name, wanted in cases.items():
                part = said.split(f"> /etc/rebirth\n", 1)[-1].split(f"\nend of {name}\n")[0].split("$ rebirth begin")[-1]
                part = said[:said.index(f"\nend of {name}\n")].split("rebirth begin\n")[-1]
                expect(name, part, wanted)
            expect("settings", said, "there should be an address in it")
            if whole("refusals", disk, new) != "new" or state(disk)["job"] != 0:
                sys.exit("a release that was refused has changed something")

        def others():
            """All of the same InvisOS, one after another one, calling one off, and a disk that is full"""
            disk = copy(done, "others")
            _, said = boot(disk, LOGIN + use("better") + "rebirth begin\nrebirth undo\nrebirth begin\nhalt -r\n" + LOGIN +
                           "new one || echo never\nrebirth\nhalt\n")
            expect("a second release", said, "is ready: 1 files", "It is called off", "This is InvisOS 3, release better")
            if state(disk)["place"] != 0:
                sys.exit("a second release: the kernel isn't in the first place")
            disk = copy(system, "same")
            _, said = boot(disk, LOGIN + use("same") + "rebirth begin\nhalt -r\n" + LOGIN + "rebirth\nhalt\n")
            expect("the same InvisOS", said, "is ready: 0 files", "This is InvisOS 4")
            for name, room, wanted in (("full", "", "no space"), ("fuller", "rm /root/room\n", "disk is too full: ")):
                disk = copy(system, name)
                _, said = boot(disk, LOGIN + use("good") + "cat /bin/sh /bin/sh > /root/room\nfor i in 1 2 3 4 5 6 7 8 9 10 11 12; do cat /bin/medium >> /root/fill; done\n" +
                               room + "rebirth begin\necho new: $(ls /lib/rebirth/new)\nrm /root/fill /root/room\nhalt\n")
                expect(f"a {name} disk", said, wanted, "\nnew:\n")
                if whole(f"a {name} disk", disk, None) != "old" or state(disk)["job"] != 0:
                    sys.exit(f"a {name} disk: something has changed")

        with ThreadPoolExecutor() as side:
            jobs = [side.submit(fails, *case) for case in (
                ("damaged",), ("hangs", "it took too long"), ("halts", "it stopped: Ok(0)"), ("shellless", "it has no shell"),
                ("ends",))]
            jobs += [side.submit(refusals), side.submit(others)]
            counts = {}
            for kind, disk, keys, results in (
                    ("changing", small_ready, "", ("old", "new")),
                    ("undoing", small_back, "", ("old",)),
                    ("fetching", system, LOGIN + use("small") + "rebirth begin\nhalt\n", ("old", "new"))):
                counts[kind] = side.submit(stop_at, kind, disk, keys, results)
            for job in jobs:
                job.result()
            counts = {kind: job.result() for kind, job in counts.items()}
        if not tried:
            sys.exit("no stop was just before the trial")
        print("five broken releases and 13 refused ones; stopped at "
              + ", ".join(f"{len(found)} places while {kind}" for kind, found in counts.items()))


if __name__ == "__main__":
    main()
