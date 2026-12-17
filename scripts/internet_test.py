#!/usr/bin/env python3
"""Boots InvisOS as make run does, and checks that it is online without any settings: ping, a
name lookup and downloads, with https too, which must be the same as this computer gets. Then come
servers of our own, good and bad ones, which get must trust or refuse. Last, without passt, it must boot too.

Usage: internet_test.py, after make kernel userspace. It needs passt, a connection, and Python's
cryptography, so it isn't part of make test."""
import datetime
import http.server
import ipaddress
import os
import random
import re
import ssl
import subprocess
import sys
import tempfile
import threading
import urllib.request

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec

from net_test import Machine

PAGE = "http://deb.debian.org/debian/dists/stable/Release"
# Files that don't change from one minute to the next. The last one is sent on from http to https.
FILES = ["https://deb.debian.org/debian/dists/stable/Release", "https://www.apache.org/licenses/LICENSE-2.0.txt",
         "https://www.rfc-editor.org/rfc/rfc8446.txt", "https://en.wikipedia.org/robots.txt",
         "https://www.python.org/static/favicon.ico", "http://github.com/robots.txt"]
HERE = "10.0.2.9"  # by which the machine reaches this computer
DAY = datetime.timedelta(days=1)
NOW = datetime.datetime.now(datetime.timezone.utc)
BIG = random.Random(1).randbytes(1_000_000)


def certificate(key, issuer, issuer_key, name=None, start=NOW - DAY, end=NOW + 30 * DAY):
    """name is that of a server; without one it is an authority."""
    def called(text):
        return x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, text)])
    made = (x509.CertificateBuilder().subject_name(called(issuer if name is None else "Server")).issuer_name(called(issuer))
            .public_key(key.public_key()).serial_number(x509.random_serial_number()).not_valid_before(start)
            .not_valid_after(end).add_extension(x509.BasicConstraints(name is None, None), True))
    if name is not None:
        made = made.add_extension(x509.SubjectAlternativeName([name]), False)
    return made.sign(issuer_key, hashes.SHA256())


def pem(one):
    return one.public_bytes(serialization.Encoding.PEM)


class Servers:
    """Web servers on this computer. files is what the plain one has."""
    def __init__(self, directory):
        self.directory, self.files = directory, {"/big": BIG}
        self.key, root_key, other_key = (ec.generate_private_key(ec.SECP256R1()) for _ in range(3))
        root = certificate(root_key, "Test", root_key)
        self.files["/root"] = pem(root)
        with open(f"{directory}/disk.key", "wb") as file:
            file.write(self.key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                              serialization.NoEncryption()))
        here = x509.IPAddress(ipaddress.ip_address(HERE))
        self.plain = self.start(None)
        self.good = self.start(certificate(self.key, "Test", root_key, here))
        self.bad = [(self.start(made, newest), wanted) for made, newest, wanted in [
            (certificate(self.key, "Test", root_key, here, NOW - 9 * DAY, NOW - DAY), None, "was good until"),
            (certificate(self.key, "Test", root_key, here, NOW + DAY), None, "is good from"),
            (certificate(self.key, "Test", root_key, x509.DNSName("other.test")), None, "for another name"),
            (certificate(self.key, "Nobody", self.key, here), None, "no authority"),
            (certificate(self.key, "Test", other_key, here), None, "isn't signed by the one"),
            (certificate(self.key, "Test", root_key, here), ssl.TLSVersion.TLSv1_2, "can't do TLS 1.3")]]

    def start(self, made, newest=None):
        files, plain = self.files, getattr(self, "plain", None)

        class Answer(http.server.BaseHTTPRequestHandler):
            protocol_version = "HTTP/1.1"

            def do_GET(self):
                if self.path == "/away":
                    self.send_response(302)
                    self.send_header("Location", "big")
                elif self.path == "/bare":
                    self.send_response(302)
                    self.send_header("Location", f"http://{HERE}:{plain}/big")
                elif self.path == "/cut":  # no length, and it goes away without a goodbye
                    self.send_response(200)
                    self.end_headers()
                    self.wfile.write(b"half of it")
                    self.close_connection = True
                    return
                else:
                    body = files[self.path]
                    self.send_response(200)
                    self.send_header("Content-Length", str(len(body)))
                    self.end_headers()
                    self.wfile.write(body)
                    return
                self.send_header("Content-Length", "0")
                self.end_headers()

            def log_message(self, *_):
                pass

        class Server(http.server.ThreadingHTTPServer):
            def handle_error(self, *_):
                pass  # those that were refused

        server = Server(("127.0.0.1", 0), Answer)
        if made is not None:
            with open(f"{self.directory}/disk.chain", "wb") as file:
                file.write(pem(made))
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(f"{self.directory}/disk.chain", f"{self.directory}/disk.key")
            if newest:
                context.maximum_version = newest
            server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        return server.server_address[1]


def main():
    os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
    failures = 0
    with tempfile.TemporaryDirectory() as directory:
        env = os.environ | {"INVISOS_DISK": f"{directory}/disk", "TMPDIR": directory, "INVISOS_LOOPBACK": HERE}
        servers = Servers(directory)
        plain, good = f"http://{HERE}:{servers.plain}", f"https://{HERE}:{servers.good}"
        lines = []
        for i, address in enumerate(FILES):
            asked = urllib.request.Request(address, headers={"User-Agent": "InvisOS"})  # as errand.veil does
            try:
                with urllib.request.urlopen(asked, timeout=10) as answer:
                    servers.files[f"/{i}"] = answer.read()
            except OSError as error:
                print(f"SKIPPED, as this computer can't get it either: {address}: {error}")
                continue
            lines += [(f"get {address} /tmp/ours", r"^[^\n]*\n$"), (f"get {plain}/{i} /tmp/theirs", r"^[^\n]*\n$"),
                      ("cmp /tmp/ours /tmp/theirs", r"^[^\n]*\n$")]
        lines += [(f"get {plain}/big /tmp/theirs", r"^[^\n]*\n$"),
                  (f"get {good}/big", "no authority in /etc/trust"),
                  (f"get {plain}/root /tmp/root", r"^[^\n]*\n$"), ("cat /tmp/root >> /etc/trust", r"^[^\n]*\n$")]
        for page in ("big", "away"):
            lines += [(f"get {good}/{page} /tmp/ours", r"^[^\n]*\n$"), ("cmp /tmp/ours /tmp/theirs", r"^[^\n]*\n$")]
        lines += [(f"get {good}/bare", "from https to http"), (f"get {good}/cut /tmp/cut", "ended before the server said so")]
        lines += [(f"get https://{HERE}:{port}/big", wanted) for port, wanted in servers.bad]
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
                                 ("wc </tmp/page", re.escape(size)), *lines]:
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
