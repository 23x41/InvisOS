#!/usr/bin/env python3
"""Tries every command of ouija between two InvisOS machines, joined by the cable of net_test.py.

Usage: ouija_test.py VM KERNEL DISK

DISK is an image with InvisOS installed; each machine gets a copy of it. It says what went wrong
and ends with status 1, or prints nothing."""
import re
import shutil
import sys
import tempfile
import time

import net_test
from net_test import Cable, Machine

# The name server doesn't hear the first question about this name. The answer to the second one comes two seconds
# later, so that of two programs in a pipe the other has started by then.
net_test.NAMES[b"late.test"] = net_test.NAMES[b"two.test"]
late = []
answer_name = net_test.name_server


def router(frame):
    """Answers for a machine behind the name server, 192.0.2.9, which is four hops away. The second of
    those in between says nothing. The way to 192.0.2.10 ends at the third."""
    hops, target = frame[22], frame[30:34]
    far = bytes([198, 51, 100, 7])
    quoted = bytes(4) + frame[14:42]
    if hops == 1:
        source, body = net_test.NAME_SERVER, b"\x0b\0\0\0" + quoted
    elif hops == 2:
        return None
    elif hops == 3 and target[3] == 9:
        source, body = far, b"\x0b\0\0\0" + quoted
    elif target[3] == 9:
        source, body = target, b"\0\0\0\0" + frame[38:14 + int.from_bytes(frame[16:18], "big")]
    else:
        source, body = far, b"\3\1\0\0" + quoted
    body = body[:2] + net_test.checksum(body).to_bytes(2, "big") + body[4:]
    return net_test.packet(frame[6:12], source, frame[26:30], 1, body)


def late_name_server(frame):
    if frame[12:14] == b"\x08\x00" and frame[23] == 1 and frame[30:33] == bytes([192, 0, 2]):
        return router(frame)
    if b"\4late\4test" in frame and not late:
        late.append(frame)
        return None
    return answer_name(frame)


net_test.name_server = late_name_server


class Shell(Machine):
    """A machine that starts with a root shell."""

    def start(self, line, sign=None):
        """Runs something that waits for the other machine, and waits until it says sign."""
        self.type(line)
        if sign:
            self.wait(sign)
        else:
            time.sleep(0.5)

    def finish(self, seconds=60):
        return self.wait(r"(?m)^\$ ", seconds).replace("\r", "")[:-2]

    def stop(self):
        self.process.stdin.write(b"\x03")
        self.process.stdin.flush()
        return self.finish()


def main():
    vm, kernel, disk = sys.argv[1:]
    failures = []

    def expect(what, got, wanted):
        if not re.search(wanted, got):
            failures.append(f"ouija: {what}: expected {wanted!r}, got {got!r}")

    with tempfile.TemporaryDirectory() as directory:
        machines, paths = [], [f"{directory}/{n}" for n in (1, 2)]
        try:
            for path in paths:
                shutil.copy(disk, path + ".disk")
                machines.append(Shell(vm, "--disk", path + ".disk", "--net", path, kernel, "/single=/dev/null"))
            cable = Cable(paths)
            one, two = machines
            for number, machine in enumerate(machines, 1):
                machine.finish()
                machine.run("mkdir /tmp")
                machine.run("module load card")
                machine.run(f"net 10.0.0.{number}/24 10.0.0.9 10.0.0.9")
                machine.run("echo hi there >/tmp/hi")
            two.run("cat /bin/sh /bin/asm >/tmp/body")

            # Streams, both ways at once.
            for bad in (0.0, 0.1):
                cable.bad = bad
                two.start("ouija listen -v 2000 </tmp/body >/tmp/up", "listening on .*:2000")
                expect("call", one.run("ouija call -v two.test 2000 </bin/ld >/tmp/down", 240),
                       r"connected to 10\.0\.0\.2:2000\nsent \d{5,} bytes, received \d{5,}\n")
                expect("listen", two.finish(120), r"connection from 10\.0\.0\.1:\d+\nsent \d{5,} bytes, received")
                expect("up", two.status("cmp /tmp/up /bin/ld"), "^0$")
                one.run("cat /bin/sh /bin/asm >/tmp/body")
                expect("down", one.status("cmp /tmp/down /tmp/body"), "^0$")
            cable.bad = 0.0
            two.start("ouija listen -k 2000 </tmp/hi")
            for _ in range(3):
                expect("numbers", one.run("echo q | ouija call -x two.test 2000"),
                       # The two bytes may go out one by one.
                       r"(?m)^> 00000000  71 (0a +q\.| +q\n(.*\n)*> 00000001  0a +\.)\n"
                       r"(.*\n)*< 00000000  68 69 20 74 68 65 72 65 0a +hi there\.\n"
                       r"|^< 00000000  68 69 .*\n> 00000000  71 (0a| +q\n> 00000001  0a)")
            expect("listen -k", two.stop(), "q\nq\nq\n")
            expect("refused", one.run("ouija call two.test 2000"), "two.test: connection refused")
            begun = time.monotonic()
            expect("nobody there", one.run("ouija call -w 1 10.0.0.77 2000"), "no answer")
            if not 0.9 < time.monotonic() - begun < 5:
                failures.append(f"ouija: -w 1 took {time.monotonic() - begun} seconds")
            two.start("ouija listen 2000 </dev/null")
            expect("silence", one.run("echo q | ouija call -w 1 two.test 2000"), r"^[^\n]*\n$")
            two.finish()
            two.start("ouija listen 2000")  # both at their keyboards, where nobody types
            expect("silence", one.run("ouija call -w 1 two.test 2000"), "no answer")
            two.finish()
            expect("listen -w", one.run("ouija listen -w 1 2000"), "no answer")

            # Datagrams.
            two.start("ouija listen -uv -w 2 53 </tmp/hi >/tmp/up", r"listening on .*:53")
            expect("datagram", one.run("echo quest | ouija call -u -w 1 two.test 53"), "\nhi there\n")
            expect("listen -u", two.finish(), r"datagram from 10\.0\.0\.1:\d+\n")
            expect("listen -u", two.run("cat /tmp/up"), "\nquest\n")
            expect("no such port", one.run("echo quest | ouija call -u -w 1 two.test 53"), "connection refused")

            # Ports.
            two.start("ouija listen -k 80")
            expect("knock -v", one.run("ouija knock -v two.test 79-81,90"),
                   "\n79 closed\n80 open\n81 closed\n90 closed\n1 open, 3 closed, 0 silent\n")
            expect("knock", one.run("ouija knock two.test 1-1024"), "\n80 open\n1 open, 1023 closed, 0 silent\n")
            expect("knock silent", one.run("ouija knock 10.0.0.77 1-20"), "\n0 open, 0 closed, 20 silent\n")
            two.stop()
            expect("knock here", one.run("ouija knock localhost 1-3000", 120), "\n0 open, 3000 closed, 0 silent\n")
            for words in ("knock two.test 0", "knock two.test 9-3", "knock two.test 1,", "knock two.test 1-2-3",
                          "knock two.test 65536", "call two.test", "call -k two.test 1", "call -w two.test 1",
                          "call two.test 0", "listen 1 2", "dance", "serve 80"):
                expect(words, one.run("ouija " + words), "usage: ouija")

            # Files for web browsers.
            for line in ("mkdir /tmp/web", "mkdir /tmp/web/d", "cp /bin/asm /tmp/web/asm", "cp /tmp/hi '/tmp/web/d/a%41&b.txt'",
                         "mkdir /tmp/web/e", "cp /tmp/hi /tmp/web/e/index.html", "mknod /tmp/web/zero 4"):
                two.run(line)
            two.start("ouija serve -v 80 /tmp/web", "listening on")
            expect("get", one.status("get http://two.test/asm /tmp/down"), "^0$")
            expect("get", one.status("cmp /tmp/down /bin/asm"), "^0$")
            expect("list", one.run("get http://two.test/"), r'<a href="\./d">d</a>\n')
            expect("list", one.run("get http://two.test/d"),
                   r'<a href="\.\./">\.\.</a>\n<li><a href="\./a%25%41%26b\.txt">a%41&amp;b\.txt</a>'.replace("%41%", "41%"))
            expect("odd name", one.run("get http://two.test/d/a%2541%26b.txt"), "\nhi there\n")
            expect("index", one.run("get http://two.test/e/?x=1"), "\nhi there\n")
            for path, status in (("../hi", 404), ("d/../../hi", 404), ("%2e%2e/hi", 404), ("d/%2e%2e%2f..%2fhi", 404),
                                 ("%00", 404), ("%zz", 404), ("none", 404), ("zero", 403)):
                # get would tidy the path first.
                one.run(f"echo GET /{path} HTTP/1.0 >/tmp/ask")
                one.run("echo >>/tmp/ask")
                expect(path, one.run("ouija call two.test 80 </tmp/ask"), rf"\nHTTP/1\.0 {status} ")
            one.run("echo HEAD /asm HTTP/1.0 >/tmp/ask")
            one.run("echo >>/tmp/ask")
            expect("HEAD", one.run("ouija call two.test 80 </tmp/ask"), r"200 OK(.*\n)+Content-Length: \d+\s+$")
            one.run("echo POST / HTTP/1.0 >/tmp/ask")
            one.run("echo >>/tmp/ask")
            expect("POST", one.run("ouija call two.test 80 </tmp/ask"), "HTTP/1.0 501 ")
            expect("serve -v", two.stop(), r"serve: 10\.0\.0\.1 /asm 200\n")

            # A detour through the second machine, back to the first, both ways at once.
            for bad in (0.0, 0.1):
                cable.bad = bad
                two.start("ouija relay -v 90 10.0.0.1 91", "listening on")
                late.clear()
                one.run("ouija listen 91 </bin/ld >/tmp/up | ouija call late.test 90 </tmp/body >/tmp/down", 240)
                expect("relay there", one.status("cmp /tmp/up /tmp/body"), "^0$")
                expect("relay back", one.status("cmp /tmp/down /bin/ld"), "^0$")
                expect("relay -v", two.stop(), r"connection from 10\.0\.0\.1:")
            cable.bad = 0.0
            two.start("ouija relay 90 10.0.0.1 92")
            expect("relay to nobody", one.run("ouija call two.test 90 </dev/null"), r"^[^\n]*\n$")
            expect("relay", two.stop(), "relay: connection refused")

            # The way to a machine.
            expect("trace", one.run("ouija trace -w 1 192.0.2.9"),
                   r"\n 1  10\.0\.0\.9  \d+ us\n 2  no answer\n 3  198\.51\.100\.7  \d+ us\n 4  192\.0\.2\.9  \d+ us\n$")
            expect("trace status", one.run("echo $?"), "\n0\n")
            expect("trace to nowhere", one.run("ouija trace 192.0.2.10"),
                   r"\n 2  no answer\n 3  198\.51\.100\.7  \d+ us\nouija: that one can't pass it on\n$")
            expect("trace next door", one.run("ouija trace two.test"), r"\n 1  10\.0\.0\.2  \d+ us\n$")
            expect("trace here", one.run("ouija trace localhost"), r"\n 1  127\.0\.0\.1  \d+ us\n$")
            expect("ping still goes far", one.run("ping -n 1 192.0.2.9"), "1 of 1 answered")
            failures += cable.errors[:5]
            for machine in machines:
                if machine.end():
                    failures.append(f"ouija: the VM ended with {machine.process.returncode}")
        except TimeoutError as error:
            failures.append(str(error))
        finally:
            for machine in machines:
                machine.process.kill()
    print("\n".join(failures), end="\n" if failures else "")
    return bool(failures)


if __name__ == "__main__":
    sys.exit(main())
