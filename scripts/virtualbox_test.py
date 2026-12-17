#!/usr/bin/env python3
"""Boots InvisOS in a VirtualBox machine of its own, without a window, and types at its keyboard:
the first boot, files, the network, a restart and turning off. Then the disk must be sound.

Usage: virtualbox_test.py. It needs VirtualBox and a connection, so it isn't part of make test. The
machine is called InvisOS-test; it is made here, and removed at the end. No other is touched."""
import glob
import os
import re
import struct
import subprocess
import sys
import tempfile
import time

import picture

NAME = "InvisOS-test"
ENTER = ("1c", "9c")
KEYS = "{}[]<>|~`!@#$%^&*()_+-=;:,./?\"'\\ aZ09"


def manage(*args, check=True):
    return subprocess.run(["VBoxManage", *args], check=check, stdout=subprocess.PIPE,
                          stderr=subprocess.DEVNULL if not check else None, text=True).stdout


def state():
    found = re.search(r'^VMState="(\w+)"', manage("showvminfo", NAME, "--machinereadable", check=False), re.M)
    return found and found[1]


class Box:
    """The machine, seen through its serial port, and typed at through its keyboard."""

    def __init__(self, directory):
        self.directory = directory
        self.serial = f"{directory}/serial"
        self.env = os.environ | {"INVISOS_DISK": f"{directory}/disk", "INVISOS_MACHINE": NAME,
                                 "INVISOS_SERIAL": self.serial, "INVISOS_FOLDER": directory}
        self.seen = 0

    def start(self):
        self.seen = 0
        if os.path.exists(self.serial):
            os.remove(self.serial)  # VirtualBox would add to it
        subprocess.run(["scripts/virtualbox.sh", "--headless"], check=True, env=self.env,
                       stdout=subprocess.DEVNULL)

    def wait(self, wanted, seconds=60):
        """What came since the last wait, up to and with `wanted`, a regular expression."""
        end = time.monotonic() + seconds
        while True:
            try:
                with open(self.serial, "rb") as file:
                    text = file.read().decode(errors="replace")[self.seen:]
            except FileNotFoundError:
                text = ""
            found = re.search(wanted, text)
            if found:
                self.seen += found.end()
                return text[:found.end()]
            if time.monotonic() > end:
                raise TimeoutError(f"{wanted!r} didn't come, only:\n{text}")
            time.sleep(0.05)

    def type(self, line, last=False):
        """Types a line and Enter. After the last one the machine may be off before Enter is let go."""
        for i, part in enumerate(line.split("`")):
            if i:  # VBoxManage types ' instead
                manage("controlvm", NAME, "keyboardputscancode", "29", "a9")
            if part:
                manage("controlvm", NAME, "keyboardputstring", part)
        manage("controlvm", NAME, "keyboardputscancode", *ENTER, check=not last)

    def run(self, line, seconds=60):
        """What a command writes."""
        self.type(line)
        self.wait(re.escape(line) + "\n")
        return self.wait(r"(?:^|\n)[$#] ", seconds)[:-2]

    def text_login(self):
        """Clicks on "text login" in the desktop's login, until it is there to be clicked on."""
        for _ in range(20):
            # To the corner at the lower left, and from there
            self.mouse(*[(-100, 100, 0, 0)] * 17, *[(100, 0, 0, 0)] * 7, (24, -27, 0, 0), (0, 0, 0, 1), (0, 0, 0, 0))
            try:
                return self.wait("login: ", 2)
            except TimeoutError:
                pass
        raise TimeoutError("the text login doesn't come")

    def sign_in(self):
        self.text_login()
        self.type("root")
        self.wait("Password: ")
        self.type("rootpass")
        self.wait(r"\n[$#] ")

    def picture(self):
        """The screen, once it has been drawn: a PNG file."""
        time.sleep(0.5)
        manage("controlvm", NAME, "screenshotpng", f"{self.directory}/screen.png")
        with open(f"{self.directory}/screen.png", "rb") as file:
            return file.read()

    def wheel(self, steps):
        """Turns the mouse's wheel, up if steps is above 0."""
        self.mouse(*[(0, 0, -1 if steps > 0 else 1, 0)] * abs(steps))

    def mouse(self, *events):
        """How far right, down and around the wheel, and the buttons. Only VirtualBox's Python library
        can do that."""
        turn = ("import sys, time, vboxapi\n"
                "manager = vboxapi.VirtualBoxManager(None, None)\n"
                "session = manager.getSessionObject(None)\n"
                f"manager.getVirtualBox().findMachine({NAME!r}).lockMachine(session, 1)\n"
                f"for x, y, wheel, buttons in {events}:\n"
                "    session.console.mouse.putMouseEvent(x, y, wheel, 0, buttons)\n"
                "    time.sleep(0.05)\n"
                "session.unlockMachine()\n")
        done = subprocess.run([sys.executable, "-c", turn], capture_output=True, text=True)
        if done.returncode:
            raise RuntimeError(done.stderr)

    def wait_off(self):
        end = time.monotonic() + 30
        while state() != "poweroff":
            if time.monotonic() > end:
                raise TimeoutError("the machine doesn't turn off")
            time.sleep(0.2)


def same_pictures(box, check):
    """The program of the test tests/screen/draw shows here what it shows on Linux, as large."""
    directory, size = box.directory, (1600, 900)
    program = f"{directory}/draw.i"
    subprocess.run(["target/debug/invis-ld", "--base", "0x1_0000", "tests/screen/draw/draw.i", "--library",
                    *glob.glob("userspace/lib/*.i"), "-o", program], check=True)
    subprocess.run(["scripts/install.sh", f"{directory}/disk", "build/kernel.i", "build/root",
                    f"/test/draw={program}"], check=True)
    modules = [f"/{path.removeprefix('build/root/').removesuffix('.i')}={path}"
               for path in glob.glob("build/root/**/*.i", recursive=True)]
    subprocess.run(["target/debug/invis-vm", "--deterministic", "--screen", "{}x{}".format(*size),
                    "--script", "tests/screen/draw.script", "--pictures", directory, "build/kernel.i",
                    *modules, f"/test/draw={program}"], check=True, stdin=subprocess.DEVNULL,
                   stdout=subprocess.DEVNULL)

    def look(name):
        with open(f"{directory}/{name}.ppm", "rb") as file:
            wrong = picture.difference(picture.read_png(box.picture()), picture.read_ppm(file.read()))
        check(f"shows the same picture as on Linux: {name}", not wrong, wrong)

    box.start()
    box.sign_in()
    text = box.picture()
    box.type("/test/draw")
    box.wait("half a drawing: 22")
    look("drawn")
    box.mouse((10, 5, 0, 0), (0, 0, 0, 1), (20, 10, 0, 1), (-100, -20, 0, 1), (-100, 20, 0, 1),
              (0, 0, 0, 0), (100, 100, 0, 0), (0, 0, 3, 0))
    look("painted")
    box.mouse((0, 0, 0, 2), (0, 0, 0, 0))
    box.wait(r"\n[$#] ")
    check("the text comes back", picture.read_png(box.picture())[2] != picture.read_png(text)[2])
    box.type("halt", last=True)
    box.wait_off()


def main():
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    if state():
        sys.exit(f"virtualbox_test: there is a machine called {NAME} already; remove it first")
    failures = 0

    def check(name, good, output=""):
        nonlocal failures
        failures += not good
        print("ok  " if good else "FAIL", name, "" if good else output)

    with tempfile.TemporaryDirectory() as directory:
        box = Box(directory)
        try:
            box.start()
            booted = box.wait("root: ")
            check("gets an address while booting", "no DHCP" not in booted, booted)
            for answer, then in [("rootpass", "gain: "), ("rootpass", "user: "), ("ann", "ann: "),
                                 ("annpass", "gain: "), ("annpass", "")]:
                box.type(answer)
                box.wait(then)
            box.sign_in()
            for line, wanted in [
                    ("cp /bin/sh /copy", r"^$"),
                    ("cmp /bin/sh /copy", r"^$"),
                    ("time sleep 2", r"took 2\d\d\d ms"),
                    ("net", r"address 10\.0\.\d+\.15/24"),
                    ("ping -n 2 10.0.2.2", "2 of 2 answered"),
                    ("ping -n 2 1.1.1.1", "2 of 2 answered"),
                    ("lookup deb.debian.org", r"\d+\.\d+\.\d+\.\d+"),
                    ("get http://deb.debian.org/debian/dists/stable/Release /page", r"^\S*$"),
                    ("head -n 1 </page", "^Origin: Debian$")]:
                output = box.run(line)
                check(line, re.search(wanted, output.strip("\n")), output)
            time.sleep(20)  # a clock that stands still meanwhile ends every wait at once
            for line, wanted in [("ping -n 2 1.1.1.1", "2 of 2 answered"),
                                 ("lookup deb.debian.org", r"\d+\.\d+\.\d+\.\d+")]:
                output = box.run(line)
                check(f"{line}, after doing nothing for a while", re.search(wanted, output), output)
            # Nobody has this address, so each question waits its whole second.
            begun = time.monotonic()
            output = box.run("ping -n 3 10.0.2.77")
            took = time.monotonic() - begun
            check("waits a real second for an answer", "0 of 3" in output and 2.5 < took < 6,
                  f"{took:.1f} s: {output}")
            box.type("cat")
            box.type(KEYS)
            box.wait(re.escape(f"{KEYS}\n{KEYS}\n"))  # what was typed, then what cat says
            manage("controlvm", NAME, "keyboardputscancode", "1d", "20", "a0", "9d")  # Ctrl-D
            box.wait(r"[$#] ")
            print("ok   types every sign")
            box.run("ls -l /bin")
            box.run("ls -l /bin")
            now = box.picture()
            size = struct.unpack(">II", now[16:24])
            check("the screen has 1600 x 900 pixels", size == (1600, 900), size)
            box.wheel(5)
            back = box.picture()
            check("the wheel goes back", back != now)
            box.wheel(-5)
            check("and forward again", box.picture() == now)
            manage("controlvm", NAME, "keyboardputscancode",
                   "2a", "e0", "49", "e0", "c9", "aa")  # Shift and Page Up
            check("so does Shift with Page Up", box.picture() not in (now, back))
            box.type("halt -r")
            box.sign_in()
            check("restarts, and the files are still there", box.run("cmp /bin/sh /copy").strip() == "")
            box.type("halt", last=True)
            box.wait_off()
            print("ok   turns off")
            sound = subprocess.run([sys.executable, "scripts/check_disk.py", f"{directory}/disk"],
                                   capture_output=True, text=True)
            check("the disk is sound", sound.returncode == 0, sound.stdout + sound.stderr)
            same_pictures(box, check)
        except TimeoutError as error:
            failures += 1
            print("FAIL", error)
        finally:
            if state() not in (None, "poweroff"):
                manage("controlvm", NAME, "poweroff", check=False)
                time.sleep(2)
            manage("unregistervm", NAME, "--delete", check=False)
            for disk in ("disk", "disk.boot"):  # what VirtualBox remembers of them
                manage("closemedium", "disk", f"{directory}/{disk}.vmdk", check=False)
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
