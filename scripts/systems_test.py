#!/usr/bin/env python3
"""CATG64 and PwnSlopSy as guests of InvisOS, unchanged: each alone, and both together.

Usage: systems_test.py [PACKED]

PACKED is a disk with both, made by PWNY's os/pack.py, as catg64 and pwnslopsy. Without it, it is what
INVISOS_GUESTS names, or images/guests.img. They are projects of their own, so it isn't in this one: if there is none,
this only says so. Each machine gets a copy, so nothing on PACKED changes. Like guest_test.py it needs QEMU, and KVM
on a PC with an AMD processor."""
import os
import re
import struct
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor

import box

SYSTEMS = {"catg64", "pwnslopsy"}
CATG64, PWNSLOPSY = "catg", "pwny> "  # their prompts


def names(packed):
    with open(packed, "rb") as file:
        table = file.read(512)
    if table[:8] != b"PWNYDISK":
        return set()
    return {name.rstrip(b"\0").decode() for name, *_ in struct.iter_unpack("<16sIIII", table[16:496])}


class Host:
    """A machine whose console is at possess."""

    def __init__(self, directory, disk, packed):
        os.mkdir(directory)
        for source, copy in [(disk, "disk"), (packed, "guests")]:
            subprocess.run(["cp", "--sparse=always", source, f"{directory}/{copy}"], check=True)
        self.machine = box.Box(directory, [f"{directory}/disk", f"{directory}/guests"], "2G",
                               network=("-nic", "user,model=e1000"))
        self.mark = 0

    def open(self):
        self.machine.sign_in()
        self.machine.run("/sbin/module load vessel")
        self.machine.type("possess")
        self.machine.wait("possess> ")

    def order(self, line, wanted=r"\npossess> "):
        self.machine.type(line)
        return self.machine.wait(wanted)

    def heard(self, name):
        """What a guest wrote to its serial port since the last question. possess may cut a line in two, so
        the lines are joined again; and the console may have begun a line before it."""
        start = f"[{name}] "
        return "".join(line.partition(start)[2] for line in self.machine.text()[self.mark:].split("\n"))

    def hear(self, name, wanted, seconds=40):
        end = time.monotonic() + seconds
        while wanted not in self.heard(name):
            if time.monotonic() > end or self.machine.process.poll() is not None:
                raise TimeoutError(f"{name} didn't say {wanted!r}, only:\n{self.machine.text()[self.mark:][-3000:]}")
            time.sleep(0.02)

    def ask(self, name, line, wanted):
        """Types at the guest that has the screen."""
        self.mark = len(self.machine.text())
        self.machine.type(line)
        self.hear(name, wanted)

    def show(self, name):
        self.machine.type(f"show {name}")
        time.sleep(0.5)

    def key(self, name):
        self.machine.tell(f"sendkey {name}")
        time.sleep(0.5)

    def back(self):
        self.machine.seen = len(self.machine.text())
        self.machine.tell("sendkey alt-f1")
        self.machine.wait("possess> ")


def catg64(host, check):
    host.order("start catg64")
    host.hear("catg64", CATG64)
    check("CATG64 reaches its prompt")
    host.show("catg64")
    host.ask("catg64", "cat readme.txt", "Type a program's name to run it")
    check("CATG64 reads a file from its disk")
    host.back()
    host.order("end catg64")
    check("CATG64 can be ended", "catg64, 512 MiB: off" in host.order("guests"))


def pwnslopsy(host, check):
    host.order("start pwnslopsy")
    host.hear("pwnslopsy", PWNSLOPSY)
    check("PwnSlopSy reaches its shell")
    host.show("pwnslopsy")
    host.ask("pwnslopsy", "time", "seconds since the start")
    check("PwnSlopSy answers")
    host.back()
    host.order("end pwnslopsy")
    check("PwnSlopSy can be ended", "pwnslopsy, 128 MiB: off" in host.order("guests"))


def both(host, check):
    host.order("start catg64")
    host.hear("catg64", CATG64)
    host.order("start pwnslopsy")
    host.hear("pwnslopsy", PWNSLOPSY)
    check("both reach their prompts at once")
    host.show("pwnslopsy")
    host.ask("pwnslopsy", "time", "seconds since the start")
    host.key("alt-f2")
    host.ask("catg64", "cat readme.txt", "Type a program's name to run it")
    check("each answers while the other is on, and Alt+F2 and Alt+F3 switch")
    host.back()
    host.show("pwnslopsy")
    host.ask("pwnslopsy", "net", "gateway")
    address = re.search(r"address (\d+\.\d+\.\d+\.\d+)", host.heard("pwnslopsy"))[1]
    host.ask("pwnslopsy", "ping 10.0.2.2", "10.0.2.2 answers after")
    host.key("alt-f2")
    host.ask("catg64", f"ping {address} 2", "2 received")
    check("both are online, and CATG64 pings PwnSlopSy")
    host.back()
    pinged = host.order(f"run ping -n 2 {address}")
    check("so does InvisOS, while they go on", "2 of 2 answered" in pinged, pinged)
    host.show("catg64")
    host.ask("catg64", "gui", "gui: ")
    host.key("alt-f3")
    host.ask("pwnslopsy", "time", "seconds since the start")
    check("PwnSlopSy answers while CATG64 shows its desktop")
    host.key("alt-f2")
    host.key("esc")
    host.ask("catg64", "cat readme.txt", "Type a program's name to run it")
    host.back()
    listed = host.order("guests")
    check("both are still on", len(re.findall("MiB: on, Alt", listed)) == 2, listed)
    host.order("end catg64")
    host.show("pwnslopsy")
    host.ask("pwnslopsy", "time", "seconds since the start")
    check("PwnSlopSy goes on when CATG64 is ended")
    host.back()
    host.order("leave", r"\n[$#] ")
    check("and the shell is there again", host.machine.run("echo here") == "here\n")


def main():
    os.chdir(box.ROOT)
    packed = (sys.argv[1:] or [os.environ.get("INVISOS_GUESTS") or "images/guests.img"])[0]
    why = box.missing()
    if not why and not os.path.exists(packed):
        why = f"there is no {packed} with CATG64 and PwnSlopSy"
    if why:
        print(f"skipped: {why}")
        return 0
    if not SYSTEMS <= names(packed):
        print(f"FAIL {packed} doesn't have {' and '.join(sorted(SYSTEMS))}")
        return 1
    box.build()
    failures = []

    def run(work):
        def check(name, good=True, output=""):
            if not good:
                failures.append(name)
            print("ok  " if good else "FAIL", name, "" if good else output, flush=True)

        host = None
        try:
            host = Host(f"{directory}/{work.__name__}", disk, packed)
            host.open()
            work(host, check)
        except TimeoutError as error:
            check(f"the rest of {work.__name__}", False, error)
        finally:
            if host:
                host.machine.close()

    with tempfile.TemporaryDirectory() as directory, ThreadPoolExecutor() as pool:
        disk = box.disk_with_accounts(directory)
        list(pool.map(run, [catg64, pwnslopsy, both]))
    if not failures:
        print("CATG64 and PwnSlopSy run, alone and together")
    return len(failures) > 0


if __name__ == "__main__":
    sys.exit(main())
