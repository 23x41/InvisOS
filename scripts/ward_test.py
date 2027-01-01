#!/usr/bin/env python3
"""The firewall, /sbin/ward, between two InvisOS machines on the cable of net_test.py. A stranger there knocks with
packets made by hand, among them some that pretend to come from the machine itself, and sees what comes back.

Usage: ward_test.py VM KERNEL DISK

DISK is an image with InvisOS installed; each machine gets a copy of it. It says what went wrong and ends with status
1, or prints nothing."""
import re
import shutil
import struct
import sys
import tempfile
import time

import net_test
from net_test import NAME_SERVER_CARD, Cable, Machine, checksum, packet

STRANGER, FIRST, SECOND = (bytes([10, 0, 0, n]) for n in (8, 1, 2))
seen, cards = [], {}
answer_name = net_test.name_server


def remember(frame):
    """Notes each packet to the stranger, and which card has which address."""
    if frame[12:14] == b"\x08\x06":
        cards[frame[28:32]] = frame[6:12]
        if frame[20:22] == b"\0\1" and frame[38:42] == STRANGER:
            return frame[6:12] + NAME_SERVER_CARD + frame[12:20] + b"\0\2" + NAME_SERVER_CARD + STRANGER + frame[22:32]
    elif frame[12:14] == b"\x08\x00" and frame[30:34] == STRANGER:
        seen.append(frame[14:])
        return None
    return answer_name(frame)


net_test.name_server = remember


def tcp(source, port, bits, acknowledged=0):
    body = struct.pack(">HHIIBBHHH", 4000, port, 1, acknowledged, 0x50, bits, 8000, 0, 0)
    total = checksum(source + SECOND + struct.pack(">HH", 6, len(body)) + body)
    return packet(cards[SECOND], source, SECOND, 6, body[:16] + struct.pack(">H", total) + body[18:])


def udp(source, port, from_port=4000):
    return packet(cards[SECOND], source, SECOND, 17, struct.pack(">HHHH", from_port, port, 12, 0) + b"boo\n")


def ping(source):
    body = b"\x08\0\0\0\0\1\0\1bones"
    return packet(cards[SECOND], source, SECOND, 1, body[:2] + struct.pack(">H", checksum(body)) + body[4:])


def main():
    vm, kernel, disk = sys.argv[1:]
    failures, machines = [], []

    def expect(what, got, wanted):
        if not re.search(wanted, got):
            failures.append(f"ward: {what}: expected {wanted!r}, got {got!r}")

    with tempfile.TemporaryDirectory() as directory:
        paths = [f"{directory}/{n}" for n in (1, 2)]
        try:
            for path in paths:
                shutil.copy(disk, path + ".disk")
                machines.append(Machine(vm, "--disk", path + ".disk", "--net", path, kernel, "/single=/dev/null"))
            cable = Cable(paths)
            one, two = machines
            for number, machine in enumerate(machines, 1):
                machine.wait(r"(?m)^\$ ")
                machine.run("mkdir /etc; module load card")
                machine.run(f"net 10.0.0.{number}/24 10.0.0.9 10.0.0.9")
            two.run("ping -n 1 10.0.0.1")
            one.run("ping -n 1 10.0.0.2")

            def knock(*frames):
                """What the second machine answers to frames of the stranger: the protocols and, of TCP, the bits"""
                seen.clear()
                for frame in frames:
                    cable.give(1, frame)
                time.sleep(0.3)
                return " ".join(f"tcp{p[33]}" if p[9] == 6 else {1: "icmp%d" % p[20], 17: "udp"}[p[9]] for p in seen)

            def refused():
                return int(re.search(r"(\d+) turned away", two.run("ward"))[1])

            # Without it a machine is polite to everybody.
            expect("off at first", two.run("ward"), r"^ward\noff\n$")
            expect("knocking", knock(tcp(STRANGER, 99, 2)), "^tcp20$")
            expect("knocking", knock(udp(STRANGER, 99)), "^icmp3$")
            expect("knocking", knock(ping(STRANGER)), "^icmp0$")

            # With it nobody notices that there is one.
            expect("on", two.run("ward on"), r"\non, 0 turned away\n$")
            expect("silence", knock(tcp(STRANGER, 99, 2), tcp(STRANGER, 99, 16, 7), udp(STRANGER, 99), ping(STRANGER)), "^$")
            expect("counted", str(refused()), "^4$")
            # Its own address, from the cable
            two.type("nc -l 70 >/heard &")
            two.wait(r"(?m)^\$ ")
            expect("silence", knock(tcp(SECOND, 70, 2), tcp(bytes([127, 0, 0, 1]), 70, 2), ping(SECOND), tcp(STRANGER, 70, 2)), "^$")
            expect("counted", str(refused()), "^5$")
            expect("no ping", one.run("ping -n 1 10.0.0.2"), "0 of 1 answered")

            # What it asks for is answered.
            expect("ping", two.run("ping -n 1 10.0.0.1"), "1 of 1 answered")
            expect("itself", two.run("ping -n 1 127.0.0.1; ping -n 1 10.0.0.2"), "1 of 1 answered(.|\n)*1 of 1 answered")
            expect("a name", two.run("lookup two.test"), r"10\.0\.0\.2\n")
            one.type("echo bones >/b; nc -l 80 </b")
            time.sleep(0.3)
            expect("a connection", two.run("nc 10.0.0.1 80 </dev/null"), "\nbones\n")
            one.wait(r"(?m)^\$ ")
            expect("DHCP", two.run("net auto"), r"address 10\.0\.0\.2/24")
            expect("the stranger's guess", knock(udp(STRANGER, 68, 99)), "^$")

            # Rules
            expect("a rule", two.run("ward allow in tcp 60-70 from 10.0.0.0/29"), r"\n1  allow in tcp 60-70 from 10\.0\.0\.0/29, used 0\n$")
            expect("outside of it", knock(tcp(STRANGER, 70, 2)), "^$")
            one.run("nc 10.0.0.2 70 </b")
            two.run("sleep 1")
            expect("let in", two.run("cat /heard; ward"), r"\nbones\n(.|\n)*/29, used 1\n")
            expect("a rule", two.run("ward allow in ping"), r"\n2  allow in ping, used 0\n$")
            expect("ping", knock(ping(STRANGER), udp(STRANGER, 70)), "^icmp0$")
            expect("a rule", two.run("ward deny out to 10.0.0.9"), r"\n3  deny out to 10\.0\.0\.9, used 0\n$")
            expect("not out", two.run("lookup two.test"), "permission denied")
            expect("not out", two.run("ping -n 1 10.0.0.9"), "permission denied")
            expect("a rule", two.run("ward deny out tcp 80"), r"\n4  deny out tcp 80, used 0\n$")
            expect("not out", two.run("nc 10.0.0.1 80 </dev/null"), "permission denied")
            expect("still out", two.run("ping -n 1 10.0.0.1"), "1 of 1 answered")
            expect("one less", two.run("ward drop 3"), r"ping, used 1\n3  deny out tcp 80, used 1\n$")
            expect("out again", two.run("lookup two.test"), r"10\.0\.0\.2\n")

            # The file
            wanted = "on\nallow in tcp 60-70 from 10.0.0.0/29\nallow in ping\ndeny out tcp 80\n"
            expect("the file", two.run("cat /etc/ward"), re.escape(wanted) + "$")
            expect("off", two.run("ward off"), r"\noff\n1  allow")
            expect("polite again", knock(tcp(STRANGER, 99, 2)), "^tcp20$")
            two.run("echo '# mine' >/etc/ward; echo on >>/etc/ward; echo >>/etc/ward; echo ' deny  in' >>/etc/ward")
            expect("from the file", two.run("ward boot; ward"), r"\non, \d+ turned away\n1  deny in, used 0\n$")
            two.run("echo allow everybody >>/etc/ward")
            expect("a bad file", two.run("ward boot; ward"), r"ward: /etc/ward: line 5 makes no sense.*\non, \d+ turned away\n$")
            for bad in ("allow", "allow in tcp 70000", "allow in 9-3", "allow in ping 3", "allow in to 10.0.0.1", "deny in from 10.0.0",
                        "deny out to 10.0.0.1/33", "deny in tcp 4x", "deny in tcp 4 5", "drop", "on now"):
                expect(bad, two.run(f"ward {bad}"), "usage: ward")
            expect("no rule", two.run("ward drop 1"), "there is no such rule")
            for _ in range(32):
                two.run("ward deny in")
            expect("too many", two.run("ward deny in"), "no room for another rule")
            failures += cable.errors[:5]
            for machine in machines:
                if machine.end():
                    failures.append(f"ward: the VM ended with {machine.process.returncode}")
        except (TimeoutError, KeyError) as error:
            failures.append(f"ward: {error!r}")
        finally:
            for machine in machines:
                machine.process.kill()
    print("\n".join(failures), end="\n" if failures else "")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
