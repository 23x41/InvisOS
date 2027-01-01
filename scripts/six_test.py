#!/usr/bin/env python3
"""IPv6 between two InvisOS machines on the cable of net_test.py, with a router that is written here. It gives both
machines their addresses, answers questions for names of IPv6, and is a host far away that takes only small packets.

Usage: six_test.py VM KERNEL DISK

DISK is an image with InvisOS installed; each machine gets a copy of it. It says what went wrong and ends with status
1, or prints nothing. It knows the protocols separately from the kernel on purpose."""
import ipaddress
import random
import re
import shutil
import struct
import sys
import tempfile
import time

import net_test
from net_test import NAME_SERVER_CARD, Cable, Machine, checksum


def six(text):
    return ipaddress.IPv6Address(text).packed


ROUTER, EVERYONE, PREFIX = six("fe80::9"), six("ff02::1"), six("2001:db8:1:2::")[:8]
FAR, NAMES_AT = six("2001:db8:ffff::7"), six("2001:db8:1:2::53")
NAMES = {b"far.test": [FAR], b"both.test": [six("2001:db8:ffff::dead"), None], b"two.test": []}
NEXT_MTU = 1300
on, heard, taken, holders, lost, asked_for = [False], [], [], {}, [], []
answer_name = net_test.name_server


def packet(to_card, source, target, protocol, body, hops=255):
    """A frame, whose body gets its checksum."""
    place = {58: 2, 6: 16, 17: 6}[protocol]
    body = body[:place] + b"\0\0" + body[place + 2:]
    total = checksum(source + target + struct.pack(">II", len(body), protocol) + body) or 0xFFFF
    body = body[:place] + struct.pack(">H", total) + body[place + 2:]
    return to_card + NAME_SERVER_CARD + b"\x86\xdd" + struct.pack(">IHBB", 6 << 28, len(body), protocol, hops) + source + target + body


def advert(lifetime=1800, prefix=PREFIX, valid=86400, liked=14400, hops=255, source=ROUTER):
    body = struct.pack(">BBHBBHII", 134, 0, 0, 64, 0, lifetime, 0, 0) + b"\1\1" + NAME_SERVER_CARD
    body += struct.pack(">BBHI", 5, 1, 0, 1500)
    body += struct.pack(">BBBBIII", 3, 4, 64, 0xC0, valid, liked, 0) + prefix + bytes(8)
    body += struct.pack(">BBHI", 25, 3, 0, 1800) + NAMES_AT
    return packet(b"\x33\x33\0\0\0\1", source, EVERYONE, 58, body, hops)


def names(question):
    """The answer of a name server"""
    name, at = [], 12
    while question[at]:
        name.append(question[at + 1:at + 1 + question[at]])
        at += 1 + question[at]
    name, kind, asked = b".".join(name), question[at + 2], question[12:at + 5]
    asked_for.append((name, kind))
    addresses = [a for a in NAMES.get(name, []) if (len(a or bytes(4)) == 16) == (kind == 28)]
    answers = b"".join(b"\xc0\x0c\0" + bytes([kind]) + b"\0\1\0\0\0\x3c" + struct.pack(">H", len(a or bytes(4))) + (a or bytes([10, 0, 0, 1]))
                       for a in addresses)
    return question[:2] + b"\x81\x80\0\1" + struct.pack(">H", len(addresses)) + bytes(4) + asked + answers


def far_tcp(card, source, segment):
    """A server far away that says what it got. It tells nobody why it can't have large packets; the router does that."""
    port, to_port, number, acknowledged, words, bits = struct.unpack(">HHIIBB", segment[:14])
    data = segment[(words >> 4) * 4:]

    def answer(bits, sequence, ack, body=b"", options=b""):
        head = struct.pack(">HHIIBBHHH", to_port, port, sequence, ack, (5 + len(options) // 4) << 4, bits, 60000, 0, 0)
        return packet(card, FAR, source, 6, head + options + body, 60)
    if bits & 2:
        taken.clear()
        lost.clear()
        taken.append((number + 1, b"", struct.unpack(">H", segment[22:24])[0]))
        return [answer(0x12, 999, number + 1, options=struct.pack(">BBH", 2, 4, 1440))]
    if not taken:
        return []
    expected, text, most = taken[-1]
    if 54 + len(segment) > 14 + NEXT_MTU:
        lost.append(len(segment))
        return [None]
    if number == expected and (data or bits & 1):
        expected += len(data) + (bits & 1)
        text += data
        taken[-1] = expected, text, most
        if bits & 1:
            return [answer(0x11, 1000, expected, b"%d bytes, sum %d\n" % (len(text), sum(text)))]
    return [answer(0x10, 1000, expected)] if data or bits & 1 else []


def router(frame):
    """What this router and those behind it answer. The cable takes one frame, so several go together as a list."""
    if frame[12:14] != b"\x86\xdd":
        return answer_name(frame) if not on[0] else None
    card, source, target, protocol, hops, body = frame[6:12], frame[22:38], frame[38:54], frame[20], frame[21], frame[54:]
    heard.append(frame)
    if protocol == 58 and body[0] == 135:
        wanted = body[8:24]
        if source == bytes(16):
            holders.setdefault(wanted, card)
        elif wanted in (ROUTER, NAMES_AT):
            return packet(card, wanted, source, 58, struct.pack(">BBHI", 136, 0, 0, 0x60000000) + wanted + b"\2\1" + NAME_SERVER_CARD)
        return None
    if not on[0]:
        return None
    if protocol == 58 and body[0] == 133:
        return advert()
    if target == NAMES_AT and protocol == 17:
        answer = names(body[8:])
        return packet(card, target, source, 17, struct.pack(">HHHH", 53, struct.unpack(">H", body[:2])[0], 8 + len(answer), 0) + answer)
    if frame[:6] != NAME_SERVER_CARD or target[:4] != FAR[:4] or target[:8] == PREFIX:
        return None
    if hops == 1:
        return packet(card, NAMES_AT, source, 58, b"\3\0\0\0" + bytes(4) + frame[14:])
    if target != FAR:
        return None  # It is dead, and nobody says so.
    if protocol == 58 and body[0] == 128:
        return packet(card, FAR, source, 58, b"\x81" + body[1:])
    if protocol == 17:
        return packet(card, FAR, source, 58, b"\1\4\0\0" + bytes(4) + frame[14:])
    answers = far_tcp(card, source, body)
    if answers == [None]:
        return packet(card, NAMES_AT, source, 58, b"\2\0\0\0" + struct.pack(">I", NEXT_MTU) + frame[14:14 + 1232])
    return answers[0] if answers else None


net_test.name_server = router


def main():
    vm, kernel, disk = sys.argv[1:]
    failures, machines = [], []

    def expect(what, got, wanted):
        if not re.search(wanted, got):
            failures.append(f"six: {what}: expected {wanted!r}, got {got!r}")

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
                expect("itself without a card", machine.run("ping -n 1 ::1"), "answer from ::1 after (.|\n)*1 of 1 answered")
                machine.run("mkdir /etc; mkdir /tmp; module load card")
                machine.run(f"net 10.0.0.{number}/24")
            time.sleep(2)

            # Without a router there is one address each, good on the cable.
            links = [re.search(r"IPv6 address (fe80::[0-9a-f:]+), only for this cable", m.run("net")) for m in machines]
            links = [link[1] if link else "none" for link in links]
            expect("their own addresses", links[0], "^fe80::")
            if links[0] == links[1]:
                failures.append("six: both have the same address")
            expect("ping on the cable", one.run(f"ping -n 2 {links[1]}"), f"answer from {links[1]} after (.|\n)*2 of 2 answered")
            expect("nobody there", one.run("ping -n 1 fe80::77"), "0 of 1 answered")
            expect("no way there", one.run("ping -n 1 2001:db8::1"), "no network goes there")
            expect("no name server", one.run("lookup far.test"), "no such host")
            expect("refused", one.run(f"nc {links[1]} 99 </dev/null"), "connection refused")
            expect("no datagram", one.run(f"echo x | ouija call -u -w 1 {links[1]} 99"), "connection refused")

            # A router comes: first some that lie.
            cable.give(0, advert(hops=64))
            cable.give(0, advert(source=six("2001:db8::9")))
            cable.give(0, advert()[:-3] + b"xyz")
            time.sleep(1.5)
            expect("believes nobody", one.run("net"), "only for this cable")
            on[0] = True
            for side in (0, 1):
                cable.give(side, advert())
            time.sleep(1.5)
            found = [re.search(r"IPv6 address (2001:db8:1:2:[0-9a-f:]+)/64, router fe80::9, name server 2001:db8:1:2::53\n", m.run("net"))
                     for m in machines]
            wide = [f[1] if f else "none" for f in found]
            expect("an address for everywhere", wide[0], "^2001")
            expect("an address for everywhere", wide[1], "^2001")
            if failures:
                raise TimeoutError("no addresses")
            asked = {six(a) for a in links + wide}
            if not asked <= set(holders):
                failures.append("six: not every address was asked for first")
            expect("ping", one.run(f"ping -n 1 {wide[1]}"), "1 of 1 answered")
            expect("ping far away", one.run("ping -n 1 2001:db8:ffff::7"), "1 of 1 answered")
            expect("trace", one.run("ouija trace 2001:db8:ffff::7"), r" 1  2001:db8:1:2::53  \d+ us\n 2  2001:db8:ffff::7  ")
            expect("names", one.run("lookup far.test"), r"2001:db8:ffff::7\n")
            expect("names", one.run("lookup both.test"), r"2001:db8:ffff::dead\n10\.0\.0\.1\n")
            expect("no address", one.run("lookup two.test"), "no such host")
            expect("no datagram", one.run("echo x | ouija call -u -w 1 far.test 99"), "connection refused")

            # A connection through a place that takes only smaller packets
            size = int(one.run("wc </bin/sh").split()[-1])
            expect("far away", one.run("nc far.test 80 </bin/sh", 120), rf"{size} bytes, sum \d+\n")
            if not lost or not taken or taken[-1][2] != 1440:
                failures.append(f"six: no packet was too big, or the segments were announced wrong: {lost[:3]}, {taken and taken[-1][2]}")

            # Between the two, also with harm
            for bad in (0.0, 0.1):
                cable.bad = bad
                two.type("nc -l 80 </dev/null >/tmp/came")
                time.sleep(0.3)
                expect("nc", one.status(f"nc {wide[1]} 80 </bin/sh", 240), "^0$")
                two.wait(r"(?m)^\$ ", 120)
                expect(f"sent with {bad}", two.status("cmp /bin/sh /tmp/came"), "^0$")
            cable.bad = 0.0
            # A web server, by an address in brackets and by IPv4, which it hears too
            two.run("echo bones >/tmp/bone")
            two.type("ouija serve 80 /tmp")
            time.sleep(0.5)
            expect("get", one.run(f"get http://[{wide[1]}]/bone /tmp/b1; cat /tmp/b1"), "\nbones\n")
            expect("get by IPv4", one.run("get http://10.0.0.2/bone /tmp/b2; cat /tmp/b2"), "\nbones\n")
            two.process.stdin.write(b"\3")
            two.process.stdin.flush()
            two.wait(r"(?m)^\$ ")
            # IPv6 leads nowhere for this name, and after a moment it is IPv4's turn.
            one.type("echo bones >/tmp/b; nc -l 81 </tmp/b >/tmp/came")
            time.sleep(0.3)
            began = time.monotonic()
            expect("the other address", two.run("nc both.test 81 </tmp/bone"), "\nbones\n")
            if not 1 < time.monotonic() - began < 20:
                failures.append("six: the other address took %.1f s" % (time.monotonic() - began))
            one.wait(r"(?m)^\$ ")

            # The firewall
            expect("a rule", two.run(f"ward allow in tcp 80 from {wide[0]}"), rf"allow in tcp 80 from {wide[0]}, used 0")
            expect("a rule", two.run("ward allow in ping from fe80::/10"), r"\n2  allow in ping from fe80::/10, used 0")
            two.run("ward on")
            expect("turned away", one.run(f"ping -n 1 {wide[1]}"), "0 of 1 answered")
            expect("let in", one.run(f"ping -n 1 {links[1]}"), "1 of 1 answered")
            expect("still asks", two.run("lookup far.test"), "2001:db8:ffff::7")
            expect("still asks", two.run(f"ping -n 1 {wide[0]}"), "1 of 1 answered")
            two.type("nc -l 80 </tmp/bone")
            time.sleep(0.3)
            expect("let in", one.run(f"nc {wide[1]} 80 </dev/null"), "\nbones\n")
            two.wait(r"(?m)^\$ ")
            expect("the file", two.run("cat /etc/ward"), rf"from {wide[0]}\nallow in ping from fe80::/10\n")
            two.run("ward off")

            # Somebody else has the address that the first machine wants: it takes another.
            one.run("module unload card")
            one.run("module load card")
            time.sleep(0.1)
            new = [address for address in holders if address[:2] == b"\xfe\x80" and address not in asked]
            if len(new) != 1:
                failures.append(f"six: after a new start it asks for {len(new)} new addresses")
            else:
                cable.give(0, packet(b"\x33\x33\0\0\0\1", new[0], EVERYONE, 58, struct.pack(">BBHI", 136, 0, 0, 0x20000000)
                                     + new[0] + b"\2\1" + NAME_SERVER_CARD))
                time.sleep(3)
                now = re.search(r"IPv6 address (\S+)/64", one.run("net"))
                link = [a for a in holders if a[:2] == b"\xfe\x80" and a not in asked]
                if len(link) != 2 or not now:
                    failures.append("six: it kept an address that somebody else has")
            # Nonsense whose checksums are right doesn't hurt either of them.
            chance = random.Random(1)
            kinds = [lambda a, c: packet(c, ROUTER, a, 58, chance.randbytes(chance.randrange(4, 200))),
                     lambda a, c: packet(c, FAR, a, 58, bytes([chance.choice([1, 2, 3, 128, 129]), 0, 0, 0]) + chance.randbytes(4) + b"\x60\0\0\0\0\x20"
                                         + bytes([chance.choice([6, 17, 58]), 9]) + a + FAR + chance.randbytes(chance.randrange(40))),
                     lambda a, c: packet(c, FAR, a, 6, chance.randbytes(chance.randrange(18, 80))),
                     lambda a, c: packet(c, FAR, a, 17, chance.randbytes(chance.randrange(8, 80)))]
            options = advert()[54:70]
            for _ in range(1500):
                target = six(links[1]), holders[six(links[1])]
                frame = bytearray(chance.choice(kinds)(*target))
                if chance.random() < 0.3:
                    frame = bytearray(packet(b"\x33\x33\0\0\0\1", ROUTER, EVERYONE, 58, options + b"".join(
                        bytes([chance.choice([1, 3, 5, 25]), chance.randrange(5)]) + chance.randbytes(chance.randrange(40)) for _ in range(3))))
                elif chance.random() < 0.3:  # headers between, and wrong sizes
                    frame[20] = chance.choice([0, 43, 44, 60, 59, 6])
                    frame[18:20] = struct.pack(">H", chance.randrange(len(frame)))
                cable.give(1, bytes(frame))
            time.sleep(0.5)
            expect("still there", two.run("ping -n 1 10.0.0.1"), "1 of 1 answered")
            expect("still there", one.run(f"ping -n 1 {links[1]}"), "1 of 1 answered")
            # The router goes, and takes the addresses along.
            cable.give(1, advert(lifetime=0, valid=0))
            time.sleep(0.3)
            expect("without the router", two.run("net"), "only for this cable")
            failures += cable.errors[:5]
            for machine in machines:
                if machine.end():
                    failures.append(f"six: the VM ended with {machine.process.returncode}")
        except (TimeoutError, KeyError) as error:
            failures.append(f"six: {error}")
            failures += cable.errors[:5]
        finally:
            for machine in machines:
                machine.process.kill()
    print("\n".join(failures), end="\n" if failures else "")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
