#!/usr/bin/env python3
"""Boots InvisOS with a way to the internet, and checks ping, a name lookup and a download.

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
        disk, cable = f"{directory}/disk", f"{directory}/cable"
        with open(disk, "wb") as image:
            image.truncate(16 << 20)
        subprocess.run(["scripts/install.sh", disk, "build/kernel.i", "build/root"], check=True)
        subprocess.run(["scripts/passt.sh", cable], check=True)
        machine = Machine("target/debug/invis-vm", disk, "--net", cable, "build/kernel.i", "/single=/dev/null")
        try:
            machine.wait(r"(?m)^\$ ")
            machine.run("module load card")
            machine.run("echo 10.0.2.15/24 10.0.2.2 10.0.2.3 >/etc/network")
            machine.run("net boot")
            with urllib.request.urlopen(PAGE) as answer:  # the same, fetched by this computer
                page = answer.read()
            size = f"{page.count(10)} {len(page.split())} {len(page)}"
            for line, wanted in [("ping -n 2 1.1.1.1", "2 of 2 answered"),
                                 ("lookup deb.debian.org", r"\d+\.\d+\.\d+\.\d+\n"),
                                 ("lookup no-such-name.invalid", "no such host"),
                                 (f"get {PAGE} /tmp/page", r"^[^\n]*\n$"),
                                 ("wc </tmp/page", re.escape(size))]:
                output = machine.run(line)
                good = re.search(wanted, output)
                failures += not good
                print("ok  " if good else "FAIL", output.strip())
            machine.end()
        finally:
            machine.process.kill()
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
