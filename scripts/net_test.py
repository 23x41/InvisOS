#!/usr/bin/env python3
"""Boots two InvisOS machines and joins their network cards with a cable that checks every
frame, answers as a name server and time server at 10.0.0.9, and loses, repeats and swaps frames. There is a
DHCP server too, which gives the second machine its address; the first has files that say it.

Usage: net_test.py VM KERNEL DISK

DISK is an image with InvisOS installed; each machine gets a copy of it.

It says what went wrong and ends with status 1, or prints nothing. It knows the protocols
separately from the kernel on purpose, so that a mistake there cannot hide here."""
import os
import queue
import random
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import threading
import time

NAME_SERVER = bytes([10, 0, 0, 9])
NAME_SERVER_CARD = bytes([2, 0, 0, 0, 0, 9])
NAMES = {b"two.test": bytes([10, 0, 0, 2]), b"time.google.com": NAME_SERVER, b"time.nist.gov": NAME_SERVER}
TIME = 1_830_000_000  # 2027-12-28, what the time server says


def checksum(data):
    data += b"\0" * (len(data) % 2)
    total = sum(struct.unpack(f">{len(data) // 2}H", data))
    while total >> 16:
        total = (total & 0xFFFF) + (total >> 16)
    return total ^ 0xFFFF


def frame_error(frame):
    """What is wrong with a frame, or None."""
    if not 14 <= len(frame) <= 1514:
        return f"length {len(frame)}"
    kind = frame[12:14]
    if kind == b"\x08\x06":
        return None if len(frame) >= 42 else "short ARP"
    if kind == b"\x86\xdd":
        return error_of_6(frame)
    if kind != b"\x08\x00":
        return f"type {kind.hex()}"
    packet = frame[14:]
    if packet[0] != 0x45 or checksum(packet[:20]):
        return "IP header"
    length = struct.unpack(">H", packet[2:4])[0]
    if not 20 <= length <= len(packet):
        return "IP length"
    body, protocol = packet[20:length], packet[9]
    pseudo = packet[12:20] + struct.pack(">HH", protocol, len(body))
    if protocol == 1 and checksum(body):
        return "ICMP checksum"
    if protocol == 6 and checksum(pseudo + body):
        return "TCP checksum"
    if protocol == 17:
        if struct.unpack(">H", body[4:6])[0] != len(body):
            return "UDP length"
        if body[6:8] != b"\0\0" and checksum(pseudo + body):
            return "UDP checksum"
    return None


def error_of_6(frame):
    """The same for a frame of IPv6."""
    packet, target = frame[14:], frame[38:54]
    if len(packet) < 40 or packet[0] >> 4 != 6:
        return "IPv6 header"
    length, protocol, hops = struct.unpack(">HBB", packet[4:8])
    body = packet[40:40 + length]
    if len(body) != length:
        return "IPv6 length"
    if target[0] == 255 and frame[:6] != b"\x33\x33" + target[12:]:
        return "card for several"
    if protocol not in (6, 17, 58):
        return f"IPv6 protocol {protocol}"
    if checksum(packet[8:40] + struct.pack(">II", length, protocol) + body):
        return "IPv6 checksum"
    if protocol == 17 and (struct.unpack(">H", body[4:6])[0] != length or body[6:8] == b"\0\0"):
        return "IPv6 datagram"
    if protocol == 58 and body[0] in (133, 135, 136):
        if hops != 255 or body[1] or (length - (8 if body[0] == 133 else 24)) not in (0, 8):
            return "note"
        if packet[8:24] == bytes(16) and (body[0] != 135 or length != 24):
            return "note from nobody"
    return None


def packet(to_card, source, target, protocol, body):
    head = struct.pack(">BBHHHBBH4s4s", 0x45, 0, 20 + len(body), 1, 0, 64, protocol, 0, source, target)
    head = head[:10] + struct.pack(">H", checksum(head)) + head[12:]
    return to_card + NAME_SERVER_CARD + b"\x08\x00" + head + body


def name_server(frame):
    """The name server's answer to a frame, or None if the frame isn't for it."""
    card = frame[6:12]
    if frame[12:14] == b"\x08\x06" and frame[20:22] == b"\0\1" and frame[38:42] == NAME_SERVER:
        return (card + NAME_SERVER_CARD + frame[12:20] + b"\0\2" + NAME_SERVER_CARD + NAME_SERVER
                + frame[22:32])
    if frame[12:14] != b"\x08\x00" or frame[30:34] != NAME_SERVER or frame[23] != 17:
        return None
    question = frame[42:]
    if frame[36:38] == b"\0\x7b":  # port 123: what time is it?
        answer = b"\x24\2" + bytes(22) + question[40:48] + struct.pack(">II", TIME + 2_208_988_800, 0) * 2
        return packet(card, NAME_SERVER, frame[26:30], 17,
                      struct.pack(">HHHH", 123, struct.unpack(">H", frame[34:36])[0], 8 + len(answer), 0) + answer)
    name, at = [], 12
    while question[at]:
        name.append(question[at + 1:at + 1 + question[at]])
        at += 1 + question[at]
    asked = question[12:at + 5]
    address = NAMES.get(b".".join(name))
    if address:  # first another name, then its address
        answers = (b"\xc0\x0c\0\5\0\1\0\0\0\x3c\0\4\1a\xc0\x0c"
                   + b"\1a\xc0\x0c\0\1\0\1\0\0\0\x3c\0\4" + address)
        answer = question[:2] + b"\x81\x80\0\1\0\2\0\0\0\0" + asked + answers
    else:
        answer = question[:2] + b"\x81\x83\0\1\0\0\0\0\0\0" + asked
    udp = struct.pack(">HHHH", 53, struct.unpack(">H", frame[34:36])[0], 8 + len(answer), 0)
    return packet(card, NAME_SERVER, frame[26:30], 17, udp + answer)


class AddressServer:
    """A DHCP server for the second machine. It doesn't hear the first message of each kind, so
    that the machine must ask again, and it sends its offer to the new address, as passt does, but
    the confirmation to everyone. More offers come when the machine already waits for that."""
    ADDRESS, EVERYONE = NAMES[b"two.test"], b"\xff" * 4

    def __init__(self):
        self.heard, self.errors = [], []

    def answer(self, side, frame):
        """Its answers to a frame; the second value says whether the frame was for it."""
        if frame[12:14] != b"\x08\x00" or frame[23] != 17 or frame[34:38] != b"\0\x44\0\x43":
            return [], False
        body, card = frame[42:], frame[6:12]
        options, at = {}, 240
        while body[at] != 255:
            options[body[at]] = body[at + 2:at + 2 + body[at + 1]]
            at += 2 + body[at + 1]
        kind = options[53][0]
        wanted = {53: options[53], 55: b"\1\3\6"}
        if kind == 3:
            wanted |= {50: self.ADDRESS, 54: NAME_SERVER}
        if (frame[:6] != b"\xff" * 6 or frame[26:34] != bytes(4) + self.EVERYONE or len(body) != 300
                or body[:4] != b"\1\1\6\0" or body[8:28] != bytes(20) or body[28:44] != card + bytes(10)
                or body[236:240] != b"\x63\x82\x53\x63" or kind not in (1, 3) or options != wanted):
            self.errors.append(f"bad DHCP question: {frame.hex()}")
        if side == 0:
            return [], True  # no addresses for the first machine
        self.heard.append(kind)
        late = kind == 3 and self.heard.count(kind) == 1
        if late:
            kind = 1
        elif self.heard.count(kind) == 1:
            return [], True
        given = (b"\x35\1" + (b"\2" if kind == 1 else b"\5") + b"\x36\4" + NAME_SERVER + b"\0\1\4\xff\xff\xff\0"
                 + b"\x33\4" + b"\xff" * 4 + b"\3\4" + bytes([10, 0, 0, 1]) + b"\6\x08" + NAME_SERVER + bytes(4) + b"\xff")
        answer = b"\2" + body[1:16] + self.ADDRESS + body[20:240] + given
        udp = struct.pack(">HHHH", 67, 68, 8 + len(answer), 0) + answer
        if kind == 1:
            return [packet(card, NAME_SERVER, self.ADDRESS, 17, udp)] * (5 if late else 1), True
        return [packet(b"\xff" * 6, NAME_SERVER, self.EVERYONE, 17, udp)], True


class Cable:
    def __init__(self, paths):
        self.ends = []
        for path in paths:
            end = socket.socket(socket.AF_UNIX)
            for _ in range(200):
                try:
                    end.connect(path)
                    break
                except OSError:
                    time.sleep(0.02)
            self.ends.append(end)
        self.random = random.Random(1)
        self.bad = 0.0  # how often something happens to a frame
        self.errors, self.frames, self.harmed = [], 0, 0
        self.addresses = AddressServer()
        self.locks = [threading.Lock(), threading.Lock()]
        for side in (0, 1):
            threading.Thread(target=self.carry, args=(side,), daemon=True).start()

    def take(self, end, length):
        data = b""
        while len(data) < length:
            more = end.recv(length - len(data))
            if not more:
                raise EOFError
            data += more
        return data

    def give(self, side, frame):
        with self.locks[side]:
            self.ends[side].sendall(struct.pack(">I", len(frame)) + frame)

    def carry(self, side):
        held = None
        try:
            while True:
                frame = self.take(self.ends[side], struct.unpack(">I", self.take(self.ends[side], 4))[0])
                self.frames += 1
                wrong = frame_error(frame)
                if wrong:
                    self.errors.append(f"machine {side + 1} sent a bad frame: {wrong}: {frame.hex()}")
                answers, taken = self.addresses.answer(side, frame)
                answers = answers or [answer for answer in [name_server(frame)] if answer]
                for answer in answers:
                    self.give(side, answer)
                if answers or taken:
                    continue
                frames = [frame]
                if self.random.random() < self.bad:
                    self.harmed += 1
                    what = self.random.randrange(4)
                    if what == 0:
                        frames = []
                    elif what == 1:
                        frames = [frame, frame]
                    elif what == 2:
                        place = self.random.randrange(14, len(frame))
                        frames = [frame[:place] + bytes([frame[place] ^ 0x10]) + frame[place + 1:]]
                    elif held is None:
                        held, frames = frame, []
                for one in frames:
                    self.give(1 - side, one)
                if held and frames:
                    self.give(1 - side, held)
                    held = None
        except (EOFError, OSError):
            pass


class Machine:
    def __init__(self, *command, env=None):
        self.process = subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.STDOUT, env=env)
        self.output, self.text = queue.Queue(), ""
        threading.Thread(target=self.listen, daemon=True).start()

    def listen(self):
        while data := os.read(self.process.stdout.fileno(), 65536):
            self.output.put(data.decode("latin-1"))
        self.output.put(None)

    def log_in(self):
        for question, answer in [("login: ", "root"), ("Password: ", "rootpass")]:
            self.wait(question)
            self.type(answer)
        self.wait(r"(?m)^\$ ")

    def sign_in(self):
        """Answers the questions of the first boot, and logs in as root."""
        for question, answer in [("for root: ", "rootpass"), ("again: ", "rootpass"), ("user: ", "ann"),
                                 ("for ann: ", "annpass"), ("again: ", "annpass")]:
            self.wait(question)
            self.type(answer)
        self.log_in()

    def wait(self, pattern, seconds=60):
        """Waits until the output matches, and returns what came up to there."""
        end = time.monotonic() + seconds
        while not (found := re.search(pattern, self.text)):
            try:
                more = self.output.get(timeout=max(0.01, end - time.monotonic()))
            except queue.Empty:
                more = None
            if more is None:
                raise TimeoutError(f"net: no {pattern!r} in: {self.text[-2000:]!r}")
            self.text += more
        before, self.text = self.text[:found.end()], self.text[found.end():]
        return before

    def type(self, line):
        self.process.stdin.write(line.encode() + b"\n")
        self.process.stdin.flush()

    def run(self, line, seconds=60):
        self.type(line)
        return self.wait(r"(?m)^\$ ", seconds).replace("\r", "")[:-2]

    def status(self, line, seconds=60):
        self.run(line, seconds)
        return self.run("echo $?").split("\n")[1]

    def end(self):
        self.type("halt")
        return self.process.wait(20)


def main():
    vm, kernel, disk = sys.argv[1:]
    failures = []

    def expect(what, got, wanted):
        if not re.search(wanted, got):
            failures.append(f"net: {what}: expected {wanted!r}, got {got!r}")

    with tempfile.TemporaryDirectory() as directory:
        paths = [f"{directory}/{n}" for n in (1, 2)]
        disks = [f"{directory}/disk{n}" for n in (1, 2)]
        settings = ["10.0.0.1/24 10.0.0.2 10.0.0.9", None]
        machines = []
        try:
            for path, setting in zip(disks, settings):  # what the next boot finds
                shutil.copy(disk, path)
                machines = [Machine(vm, "--disk", path, kernel, "/single=/dev/null")]
                machines[0].wait(r"(?m)^\$ ")
                expect("net without card", machines[0].run("net"), "no network card\n")
                expect("module without card", machines[0].run("module load card"), "no such device")
                expect("no card to ask", machines[0].run("net auto"), "no such device")
                expect("boot without card", machines[0].run("module boot"), r"^module boot\n$")
                expect("boot without card", machines[0].run("net boot"), r"^net boot\n$")
                machines[0].run("mkdir /etc")
                machines[0].run("mkdir /tmp")
                if setting:
                    machines[0].run("echo card >/etc/modules")
                    machines[0].run(f"echo {setting} >/etc/network")
                machines[0].end()
            one, two = machines = [Machine(vm, "--disk", d, "--net", p, kernel) for d, p in zip(disks, paths)]
            cable = Cable(paths)
            for machine in machines:
                machine.sign_in()
            expect("net", one.run("net"), r"network card, address 10\.0\.0\.1/24, gateway 10\.0\.0\.2, name server 10\.0\.0\.9\n")
            expect("net", two.run("net"),
                   r"network card, address 10\.0\.0\.2/24, gateway 10\.0\.0\.1, name server 10\.0\.0\.9\n")
            for machine in machines:  # init has started curfew, which asks both servers whose names there are
                machine.run("sleep 2")
                expect("time from the network", machine.run("date"), "Tue Dec 28 .* 2027\n")
            expect("nobody gives an address", one.run("net auto"), "net: no DHCP server answered\n")
            expect("the old address", one.run("net"), r"address 10\.0\.0\.1/24, gateway 10\.0\.0\.2, name server")
            two.run("net 10.0.0.77/8")
            expect("net set", two.run("net"), r"network card, address 10\.0\.0\.77/8\n")
            expect("no name server", two.run("lookup two.test"), "no such host")
            expect("net auto", two.run("net auto"), r"address 10\.0\.0\.2/24, gateway 10\.0\.0\.1, name server")
            expect("lookup there", two.run("lookup two.test"), r"10\.0\.0\.2\n")
            two.run("su ann")
            expect("only root", two.run("net auto"), "net: permission denied\n")
            two.type("exit")
            two.wait(r"(?m)^\$ ")
            expect("ping", one.run("ping -n 2 10.0.0.2"), "2 of 2 answered")
            expect("ping back", two.run("ping -n 1 10.0.0.1"), "1 of 1 answered")
            expect("nobody there", one.run("ping -n 1 10.0.0.77"), "0 of 1 answered")
            expect("lookup", one.run("lookup two.test"), r"10\.0\.0\.2\n")
            expect("no such name", one.run("lookup three.test"), "no such host: three.test")
            expect("ping by name", one.run("ping -n 1 two.test"), "1 of 1 answered")
            expect("refused", one.run("get two.test/x"), "refused")

            # A web server that knows one answer, with a file of all kinds of bytes.
            two.run("echo HTTP/1.0 200 OK >/tmp/page")
            two.run("echo >>/tmp/page")
            two.run("cat /bin/sh /bin/asm /bin/ld >/tmp/body")
            two.run("cat /tmp/body >>/tmp/page")
            size = two.run("wc </tmp/body").split("\n")[1]
            for bad in (0.0, 0.1):
                cable.bad = bad
                two.type("nc -l 80 </tmp/page >/tmp/asked")
                time.sleep(0.3)
                expect("get", one.status("get http://two.test/some/page /tmp/body", 240), "^0$")
                two.wait(r"(?m)^\$ ", 120)
                expect(f"downloaded with {bad}", one.run("wc </tmp/body"), re.escape(size))
                expect("question", two.run("cat /tmp/asked"), "GET /some/page HTTP/1.1\n(.*\n)*Host: two.test\n")
                # And back, to compare it where it came from.
                two.type("nc -l 81 </dev/null >/tmp/back")
                time.sleep(0.3)
                expect("nc", one.status("nc 10.0.0.2 81 </tmp/body", 240), "^0$")
                two.wait(r"(?m)^\$ ", 120)
                expect(f"sent back with {bad}", two.status("cmp /tmp/body /tmp/back"), "^0$")
            cable.bad = 0.0
            if cable.harmed < 20:
                failures.append(f"net: only {cable.harmed} of {cable.frames} frames were harmed")
            # Frames come while the first machine restarts, before it has its driver.
            two.run("ping -n 1 10.0.0.1")
            one.type("halt -r")
            two.run("ping -n 2 10.0.0.1")
            one.log_in()
            expect("ping after a restart", two.run("ping -n 1 10.0.0.1"), "1 of 1 answered")
            for machine in machines:
                expect("unload", machine.status("module unload card"), "^0$")
                if machine.end():
                    failures.append(f"net: the VM ended with {machine.process.returncode}")
            failures += (cable.errors + cable.addresses.errors)[:5]
            if os.environ.get("NET_VERBOSE"):
                print(f"{cable.frames} frames, {cable.harmed} harmed")
        except TimeoutError as error:
            failures.append(str(error))
        finally:
            for machine in machines:
                machine.process.kill()
    print("\n".join(failures), end="\n" if failures else "")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
