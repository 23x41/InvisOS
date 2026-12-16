#!/usr/bin/env python3
"""Boots InvisOS in a VirtualBox machine of its own, without a window, and types at its keyboard:
the first boot, files, the network, a restart and turning off. Then the disk must be sound.

Usage: virtualbox_test.py. It needs VirtualBox and a connection, so it isn't part of make test. The
machine is called InvisOS-test; it is made here, and removed at the end. No other is touched."""
import os
import re
import struct
import subprocess
import sys
import tempfile
import time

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

    def type(self, line):
        for i, part in enumerate(line.split("`")):
            if i:  # VBoxManage types ' instead
                manage("controlvm", NAME, "keyboardputscancode", "29", "a9")
            if part:
                manage("controlvm", NAME, "keyboardputstring", part)
        manage("controlvm", NAME, "keyboardputscancode", *ENTER)

    def run(self, line, seconds=60):
        """What a command writes."""
        self.type(line)
        self.wait(re.escape(line) + "\n")
        return self.wait(r"(?:^|\n)[$#] ", seconds)[:-2]

    def sign_in(self):
        self.wait("login: ")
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
        """Turns the mouse's wheel, up if steps is above 0. Only VirtualBox's Python library can."""
        turn = ("import sys, time, vboxapi\n"
                "manager = vboxapi.VirtualBoxManager(None, None)\n"
                "session = manager.getSessionObject(None)\n"
                f"manager.getVirtualBox().findMachine({NAME!r}).lockMachine(session, 1)\n"
                f"for _ in range({abs(steps)}):\n"
                f"    session.console.mouse.putMouseEvent(0, 0, {-1 if steps > 0 else 1}, 0, 0)\n"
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
            box.type("halt")
            box.wait_off()
            print("ok   turns off")
            sound = subprocess.run([sys.executable, "scripts/check_disk.py", f"{directory}/disk"],
                                   capture_output=True, text=True)
            check("the disk is sound", sound.returncode == 0, sound.stdout + sound.stderr)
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
