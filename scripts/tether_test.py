#!/usr/bin/env python3
"""Ties two InvisOS machines together with userspace/lib/tether.veil, as games for two do, over the cable of
net_test.py, which harms three frames of ten. Strangers send packets too, which must change nothing.

Usage: tether_test.py VM KERNEL DISK KNOTS

DISK is an image with InvisOS installed; each machine gets a copy of it. KNOTS is tests/tether/knots, linked. It says
what went wrong and ends with status 1, or prints nothing."""
import re
import shutil
import struct
import sys
import tempfile
import threading

import net_test
from net_test import Cable, Machine, packet

PORT, SIGN = 2666, 0x0072_6568_7465_7400 + 200
STRANGER = bytes([10, 0, 0, 8])
cards = {}
answer_name = net_test.name_server


def remember(frame):
    cards.setdefault(frame[6:12], None)
    return answer_name(frame)


net_test.name_server = remember


def strange_packets():
    """Too short, for another game, from nobody, and one that is mostly right but claims far too much"""
    yield b"boo"
    yield struct.pack("<5Q", SIGN + 1, 77, 0, 0, 0)
    yield struct.pack("<5Q", SIGN, 0, 0, 0, 0)
    yield struct.pack("<5q", SIGN, 0, -1, -1, 1 << 40)


def main():
    vm, kernel, disk, knots = sys.argv[1:]
    failures, done = [], threading.Event()
    with tempfile.TemporaryDirectory() as directory:
        machines, paths = [], [f"{directory}/{n}" for n in (1, 2)]
        try:
            for path in paths:
                shutil.copy(disk, path + ".disk")
                machines.append(Machine(vm, "--disk", path + ".disk", "--net", path, kernel, "/single=/dev/null",
                                        f"/knots={knots}"))
            cable = Cable(paths)
            for number, machine in enumerate(machines, 1):
                machine.wait(r"(?m)^\$ ")
                machine.run("module load card")
                machine.run(f"net 10.0.0.{number}/24 10.0.0.9 10.0.0.9")
            one, two = machines
            two.run("ping -n 1 10.0.0.1")
            two.run("lookup two.test")
            one.run("lookup two.test")

            def strangers():
                while not done.wait(0.02):
                    for body in strange_packets():
                        udp = struct.pack(">HHHH", 9, PORT, 8 + len(body), 0) + body
                        for card in list(cards):
                            for number, _ in enumerate(machines, 1):
                                # A machine drops what is for another card or address.
                                cable.give(number - 1, packet(card, STRANGER, bytes([10, 0, 0, number]), 17, udp))

            cable.bad = 0.3
            harmed = cable.harmed
            threading.Thread(target=strangers, daemon=True).start()
            one.type("/boot/knots wait")
            two.type("/boot/knots 10.0.0.1")
            for name, machine in (("who waited", one), ("who came", two)):
                said = machine.wait(r"(?m)^\$ ", 90)
                if not re.search(r"\nall in order\r?\n", said):
                    failures.append(f"tether: {name} said {said!r}")
            done.set()
            if cable.harmed - harmed < 20:
                failures.append(f"tether: only {cable.harmed - harmed} frames were harmed")
            cable.bad = 0.0
            failures += cable.errors[:5]
            for machine in machines:
                if machine.end():
                    failures.append(f"tether: the VM ended with {machine.process.returncode}")
        except TimeoutError as error:
            failures.append(str(error))
        finally:
            done.set()
            for machine in machines:
                machine.process.kill()
    print("\n".join(failures), end="\n" if failures else "")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
