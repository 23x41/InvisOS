#!/usr/bin/env python3
"""Boots InvisOS as make run does, and checks that it is online without any settings: ping, a
name lookup and a download. Then the same without passt, which must boot too.

Usage: internet_test.py, after make kernel userspace. It needs passt and a connection, so it isn't
part of make test."""
import os
import re
import subprocess
import sys
import tempfile
import urllib.request

from net_test import Machine

PAGE = "http://deb.debian.org/debian/dists/stable/Release"


def main():
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    failures = 0
    with tempfile.TemporaryDirectory() as directory:
        env = os.environ | {"INVISOS_DISK": f"{directory}/disk", "TMPDIR": directory}
        machine = Machine("scripts/boot.sh", env=env)
        try:
            machine.sign_in()
            with urllib.request.urlopen(PAGE) as answer:  # the same, fetched by this computer
                page = answer.read()
            size = f"{page.count(10)} {len(page.split())} {len(page)}"
            for line, wanted in [("net", r"address 10\.0\.2\.15/24, gateway 10\.0\.2\.2, name server \d"),
                                 ("ping -n 2 1.1.1.1", "2 of 2 answered"),
                                 ("lookup deb.debian.org", r"\d+\.\d+\.\d+\.\d+\n"),
                                 ("lookup no-such-name.invalid", "no such host"),
                                 (f"get {PAGE} /tmp/page", r"^[^\n]*\n$"),
                                 ("wc </tmp/page", re.escape(size))]:
                output = machine.run(line)
                good = re.search(wanted, output)
                failures += not good
                print("ok  " if good else "FAIL", output.strip())
            machine.end()
            left = [name for name in os.listdir(directory) if not name.startswith("disk")]
            failures += bool(left)
            print("FAIL left behind:" if left else "ok   nothing is left behind", *left)
        finally:
            machine.process.kill()
        # A PATH with every program but passt.
        os.mkdir(f"{directory}/bin")
        for place in ("/bin", "/usr/bin"):
            for name in os.listdir(place):
                if not name.startswith("passt") and not os.path.lexists(f"{directory}/bin/{name}"):
                    os.symlink(f"{place}/{name}", f"{directory}/bin/{name}")
        machine = Machine("scripts/boot.sh", env=env | {"PATH": f"{directory}/bin"})
        try:
            said = machine.wait("login: ")
            machine.type("root")
            machine.wait("Password: ")
            machine.type("rootpass")
            machine.wait(r"(?m)^\$ ")
            good = "apt install passt" in said and "no network card" in machine.run("net")
            failures += not good
            print("ok   boots without passt" if good else f"FAIL without passt: {said}")
            machine.end()
        finally:
            machine.process.kill()
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
