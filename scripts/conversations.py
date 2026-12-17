#!/usr/bin/env python3
"""Makes tests/disk/conversations/files/, which the disk test `conversations` replays inside InvisOS: TLS conversations with
OpenSSL's `s_server`, recorded, and others with a server of our own that breaks one rule each. Both sides of them are
calculated here, apart from shroud.veil. OpenSSL's `s_client` talks to our server too, and the script stops if it thinks
otherwise about a case, unless the case says why. Run by hand, only to add cases: all certificates are new each time.

`authorities` is for the end of /etc/trust. In `cases` a line is one of
  now SECONDS
  hello HOST SECRETS BYTES                         the next cases are with this host; BYTES is what we send first
  case REASON FROM_SERVER FROM_US REQUEST ANSWER ABOUT    in hexadecimal, - for nothing. REASON is shroud.veil's, 0 if good.
                                                   FROM_US is what we send after the hello
  spoil STEP CUT                                   the last case again, with one byte in STEP changed, and cut off at one in CUT
  # TEXT                                           what comes next"""
import datetime
import hashlib
import hmac
import ipaddress
import random
import socket
import subprocess
import tempfile
import threading
import time
from pathlib import Path

from cryptography import x509
from cryptography.exceptions import InvalidTag
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa, x25519
from cryptography.hazmat.primitives.ciphers.aead import ChaCha20Poly1305

TARGET = Path(__file__).resolve().parent.parent / "tests/disk/conversations/files"
(GOOD, CLOSED, LINE, CUT_OFF, NO_RANDOM, NO_NAME, NOT_TLS, ALERT, UNREADABLE, UNEXPECTED, TOO_LONG, OLD, UNASKED, AGAIN,
 CHANGED, WITNESS, NOT_SIGNED, NOT_SAME) = range(18)
CHANGE, WARNING, MESSAGE, DATA = 20, 21, 22, 23
HOST, ADDRESS = "www.example.test", "10.0.0.1"
NOW = datetime.datetime(2026, 12, 17, 12, tzinfo=datetime.timezone.utc)
DAY = datetime.timedelta(days=1)
RETRY = hashlib.sha256(b"HelloRetryRequest").digest()
random.seed(8446)
SECRETS = random.randbytes(96)
METHODS = [0x403, 0x503, 0x804, 0x805, 0x806, 0x401, 0x501, 0x601]
HASHES = {32: hashes.SHA256(), 48: hashes.SHA384(), 64: hashes.SHA512()}
lines, judged = [], 0


# Certificates

def certificate(name, key, issuer, issuer_key, authority=False, start=NOW - 30 * DAY, end=NOW + 60 * DAY):
    def called(text):
        return x509.Name([x509.NameAttribute(x509.NameOID.COMMON_NAME, text)])
    made = (x509.CertificateBuilder().subject_name(called(name)).issuer_name(called(issuer)).public_key(key.public_key())
            .serial_number(random.randrange(1, 2**62)).not_valid_before(start).not_valid_after(end)
            .add_extension(x509.BasicConstraints(authority, None), True))
    if not authority:
        made = made.add_extension(x509.SubjectAlternativeName([
            x509.DNSName(name), x509.IPAddress(ipaddress.ip_address(ADDRESS))]), False)
    return made.sign(issuer_key, hashes.SHA256())


def der(made):
    return made.public_bytes(serialization.Encoding.DER)


def pem(*made):
    return b"".join(one.public_bytes(serialization.Encoding.PEM) for one in made)


root_key = ec.generate_private_key(ec.SECP256R1())
root = certificate("Root", root_key, "Root", root_key, True)
middle_key = ec.generate_private_key(ec.SECP384R1())
middle = certificate("Middle", middle_key, "Root", root_key, True)
KEYS = {"p256": ec.generate_private_key(ec.SECP256R1()), "p384": ec.generate_private_key(ec.SECP384R1()),
        "p521": ec.generate_private_key(ec.SECP521R1()),
        "rsa": rsa.generate_private_key(65537, 2048), "rsa3072": rsa.generate_private_key(65537, 3072)}
CHAINS = {kind: [certificate(HOST, key, "Root", root_key)] for kind, key in KEYS.items()}
CHAINS["p384"] = [certificate(HOST, KEYS["p384"], "Middle", middle_key), middle]


# What both sides calculate

def number(value, size):
    return value.to_bytes(size, "big")


def sized(size, *parts):
    """The parts, after their length in that many bytes"""
    body = b"".join(parts)
    return number(len(body), size) + body


def extension(kind, body):
    return number(kind, 2) + sized(2, body)


def message(kind, *parts):
    return number(kind, 1) + sized(3, *parts)


def record(kind, body, version=0x303):
    return number(kind, 1) + number(version, 2) + sized(2, body)


def code(key, text):
    return hmac.new(key, text, hashlib.sha256).digest()


def expand(secret, label, context=b"", size=32):
    return code(secret, number(size, 2) + sized(1, b"tls13 " + label) + sized(1, context) + b"\1")[:size]


def hashed(text):
    return hashlib.sha256(text).digest()


class Way:
    def __init__(self, secret):
        self.secret, self.count = secret, 0
        self.cipher, self.start = ChaCha20Poly1305(expand(secret, b"key")), expand(secret, b"iv", size=12)

    def nonce(self):
        self.count += 1
        return bytes(a ^ b for a, b in zip(self.start, number(self.count - 1, 12)))

    def hide(self, kind, body, padding=0):
        text = body + number(kind, 1) + bytes(padding)
        head = number(DATA, 1) + b"\3\3" + number(len(text) + 16, 2)
        return head + self.cipher.encrypt(self.nonce(), text, head)

    def lift(self, head, body):
        text = self.cipher.decrypt(self.nonce(), body, head).rstrip(b"\0")
        return text[-1], text[:-1]

    def next(self):
        return Way(expand(self.secret, b"traffic upd"))

    def finish(self, log):
        return message(20, code(expand(self.secret, b"finished"), hashed(log)))


class Stages:
    """The key schedule. shared is what X25519 gives."""
    def __init__(self, shared):
        early = code(bytes(32), bytes(32))
        self.stage = code(expand(early, b"derived", hashed(b"")), shared)

    def ways(self, what, log):
        """Ours and the server's"""
        return [Way(expand(self.stage, b"%c %s traffic" % (side, what), hashed(log))) for side in b"cs"]

    def advance(self):
        self.stage = code(expand(self.stage, b"derived", hashed(b"")), bytes(32))


def client_hello(host, secrets=SECRETS):
    name = host.removesuffix(".").encode()
    extensions = b"" if host == ADDRESS else extension(0, sized(2, b"\0" + sized(2, name)))
    offer = x25519.X25519PrivateKey.from_private_bytes(secrets[:32]).public_key().public_bytes_raw()
    extensions += extension(10, sized(2, b"\0\x1d"))
    extensions += extension(13, sized(2, b"".join(number(method, 2) for method in METHODS)))
    extensions += extension(43, sized(1, b"\3\4"))
    extensions += extension(51, sized(2, b"\0\x1d" + sized(2, offer)))
    return message(1, b"\3\3", secrets[32:64], sized(1, secrets[64:]), sized(2, b"\x13\3"), sized(1, b"\0"), sized(2, extensions))


# The client, to record conversations with OpenSSL

class Client:
    def __init__(self, stream, host=HOST):
        self.stream, self.came, self.went, self.answer = stream, b"", b"", b""
        self.coming = self.going = None
        self.messages = b""
        self.log = client_hello(host)
        self.send(MESSAGE, self.log)

    def send(self, kind, body):
        sent = self.going.hide(kind, body) if self.going and kind != CHANGE else record(kind, body)
        self.stream.sendall(sent)
        self.went += sent

    def exactly(self, count):
        got = b""
        while len(got) < count:
            part = self.stream.recv(count - len(got))
            if not part:
                raise EOFError
            got += part
        self.came += got
        return got

    def record(self):
        while True:
            head = self.exactly(5)
            kind, body = head[0], self.exactly(int.from_bytes(head[3:], "big"))
            if kind != CHANGE:
                return self.coming.lift(head, body) if self.coming else (kind, body)

    def next(self, *wanted):
        while len(self.messages) < 4 or len(self.messages) < 4 + int.from_bytes(self.messages[1:4], "big"):
            kind, body = self.record()
            if kind != MESSAGE:
                raise ValueError((kind, body))
            self.messages += body
        size = 4 + int.from_bytes(self.messages[1:4], "big")
        out, self.messages = self.messages[:size], self.messages[size:]
        assert out[0] in wanted, out
        return out

    def meet(self, leaf):
        hello = self.next(2)
        self.log += hello
        key = x25519.X25519PrivateKey.from_private_bytes(SECRETS[:32])
        theirs = hello[hello.index(b"\0\x33\0\x24\0\x1d\0\x20") + 8:][:32]
        stages = Stages(key.exchange(x25519.X25519PublicKey.from_public_bytes(theirs)))
        self.going, self.coming = stages.ways(b"hs", self.log)
        self.log += self.next(8)
        asked = self.next(13, 11)
        self.log += asked
        if asked[0] == 13:
            self.log += self.next(11)
        proof = self.next(15)
        check_signature(leaf, int.from_bytes(proof[4:6], "big"), proof[8:], signed_text(self.log))
        self.method = int.from_bytes(proof[4:6], "big")
        self.log += proof
        finish = self.next(20)
        assert finish == self.coming.finish(self.log)
        self.log += finish
        stages.advance()
        ours, self.coming = stages.ways(b"ap", self.log)
        self.send(CHANGE, b"\1")
        if asked[0] == 13:
            none = message(11, b"\0\0\0\0")
            self.send(MESSAGE, none)
            self.log += none
        self.send(MESSAGE, self.going.finish(self.log))
        self.going = ours

    def read(self):
        """Reads up to the server's goodbye, and says ours."""
        self.updates = 0
        while True:
            kind, body = self.record()
            if kind == DATA:
                self.answer += body
            elif kind == WARNING:
                assert body[1] == 0, body
                self.send(WARNING, b"\1\0")
                return
            elif body[0] == 24:
                self.updates += 1
                self.coming = self.coming.next()
                if body[4]:
                    self.send(MESSAGE, message(24, b"\0"))
                    self.going = self.going.next()
            else:
                assert body[0] == 4, body


def signed_text(log, side=b"server"):
    return b" " * 64 + b"TLS 1.3, " + side + b" CertificateVerify\0" + hashed(log)


def check_signature(leaf, method, proof, text):
    sizes = {0x403: 32, 0x503: 48, 0x804: 32, 0x805: 48, 0x806: 64}
    key, algorithm = KEYS[leaf].public_key(), HASHES[sizes[method]]
    if method >> 8 == 8:
        key.verify(proof, text, padding.PSS(padding.MGF1(algorithm), algorithm.digest_size), algorithm)
    else:
        key.verify(proof, text, ec.ECDSA(algorithm))


def port_free():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        return probe.getsockname()[1]


def type_at(server, text):
    time.sleep(0.3)
    server.stdin.write(text)
    server.stdin.flush()


def recording(about, leaf="p256", options=(), request=b"", typed=(), cipher="TLS_CHACHA20_POLY1305_SHA256",
              reason=GOOD, ends=GOOD, look=lambda client: True):
    """A conversation with s_server: request is what we send, and typed is what is typed at the server."""
    with tempfile.TemporaryDirectory() as place:
        Path(place, "chain").write_bytes(pem(*CHAINS[leaf]))
        Path(place, "key").write_bytes(KEYS[leaf].private_bytes(
            serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
        Path(place, "page").write_bytes(PAGE)
        port = port_free()
        command = ["openssl", "s_server", "-accept", f"127.0.0.1:{port}", "-naccept", "1", "-cert", "chain", "-cert_chain",
                   "chain", "-key", "key", *options]
        if cipher:
            command += ["-ciphersuites", cipher]
        server = subprocess.Popen(command, cwd=place, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        try:
            for _ in range(100):
                try:
                    stream = socket.create_connection(("127.0.0.1", port))
                    break
                except ConnectionRefusedError:
                    time.sleep(0.05)
            stream.settimeout(10)
            client = Client(stream)
            hello = len(client.went)
            if reason == GOOD:
                client.meet(leaf)
                if request:
                    client.send(DATA, request)
                typist = threading.Thread(target=lambda: [type_at(server, text) for text in typed])
                typist.start()
                try:
                    client.read()
                except EOFError:
                    reason = CUT_OFF
                typist.join()
            else:
                client.record()
            assert look(client) and reason == ends, about
        finally:
            server.kill()
            server.wait()
    add(reason, client.came, client.went[hello:], request, client.answer, f"OpenSSL: {about}")


# The server

class Talk:
    """What our server says to somebody's hello. The steps are separate, so that each can go wrong."""
    def __init__(self, hello):
        self.log, self.out, self.going, self.ours, self.later = hello, b"", None, None, None
        self.session = hello[39:39 + hello[38]]
        at = hello.index(b"\0\x1d\0\x20", hello.index(b"\0\x33\0\x26")) + 4
        self.theirs = hello[at:at + 32]
        self.key = x25519.X25519PrivateKey.from_private_bytes(hashed(b"server"))

    def send(self, kind, body, padding=0):
        self.out += self.going.hide(kind, body, padding) if self.going else record(kind, body)

    def add(self, *messages):
        """Sends messages, each in a record of its own."""
        for one in messages:
            self.log += one
            self.send(MESSAGE, one)

    def hello(self, version=b"\3\3", chance=hashed(b"chance"), session=None, cipher=b"\x13\3", compression=b"\0", extensions=None):
        session = self.session if session is None else session
        if extensions is None:
            extensions = [self.version(), self.share()]
        return message(2, version, chance, sized(1, session), cipher, compression, sized(2, *extensions))

    @staticmethod
    def version(value=b"\3\4"):
        return extension(43, value)

    def share(self, group=0x1d, key=None):
        key = self.key.public_key().public_bytes_raw() if key is None else key
        return extension(51, number(group, 2) + sized(2, key))

    def agree(self, shared=None):
        """After the hellos: from here on it is hidden."""
        self.stages = Stages(shared or self.key.exchange(x25519.X25519PublicKey.from_public_bytes(self.theirs)))
        self.ours, self.going = self.stages.ways(b"hs", self.log)

    def certificates(self, chain=None, leaf="p256", extensions=b"", context=b""):
        chain = CHAINS[leaf] if chain is None else chain
        return message(11, sized(1, context), sized(3, *(sized(3, der(one)) + sized(2, extensions) for one in chain)))

    def proof(self, leaf="p256", method=0x403, text=None, size=32, plain=False):
        key, text = KEYS[leaf], text or signed_text(self.log)
        if isinstance(key, rsa.RSAPrivateKey):
            pad = padding.PKCS1v15() if plain else padding.PSS(padding.MGF1(HASHES[size]), size)
            made = key.sign(text, pad, HASHES[size])
        else:
            made = key.sign(text, ec.ECDSA(HASHES[size]))
        return message(15, number(method, 2), sized(2, made))

    def start(self):
        self.add(self.hello())
        self.agree()

    def prove(self, leaf="p256", method=0x403, size=32):
        self.start()
        self.add(message(8, b"\0\0"))
        self.add(self.certificates(leaf=leaf))
        self.add(self.proof(leaf, method, size=size))

    def switch(self):
        """After the server's Finished: the keys for data."""
        self.stages.advance()
        self.later, self.going = self.stages.ways(b"ap", self.log)

    def meet(self, **how):
        self.prove(**how)
        self.add(self.going.finish(self.log))
        self.switch()

    def bye(self):
        self.send(WARNING, b"\1\0")


def from_us(talk, reason, alert, request, updates, asked):
    """What we should send after the hello. An alert is told with the keys that we have then."""
    out, log, way = b"", talk.log, talk.ours
    if talk.met:
        log = talk.met
        out += record(CHANGE, b"\1")
        if asked:
            none = message(11, b"\0\0\0\0")
            out += way.hide(MESSAGE, none)
            log += none
        out += way.hide(MESSAGE, way.finish(log))
        way = talk.later
        for at in range(0, len(request), 4096):
            out += way.hide(DATA, request[at:at + 4096])
        for _ in range(updates):
            out += way.hide(MESSAGE, message(24, b"\0"))
            way = way.next()
    if alert is not None:
        body = bytes([1 if alert == 0 else 2, alert])
        out += way.hide(WARNING, body) if way and not talk.early else record(WARNING, body)
    return out


def case(reason, alert, about, play, request=b"", answer=b"", updates=0, asked=False, early=False, open=False, host=HOST,
         other=None):
    """alert is what we tell the server, or None. open: the handshake is over before it goes wrong. early: it goes wrong in
    the first message, so we have no keys yet. other: why OpenSSL thinks otherwise."""
    if reason == GOOD:
        open, alert = True, 0
    talk = Talk(client_hello(host))
    play(talk)
    talk.early, talk.met = early, b""
    if open:
        talk.met = up_to_finish(talk.log)
    judge(reason, about, play, host, other)
    add(reason, talk.out, from_us(talk, reason, alert, request, updates, asked), request, answer, about)


def up_to_finish(log):
    at = 0
    while log[at] != 20:
        at += 4 + int.from_bytes(log[at + 1:at + 4], "big")
    return log[:at + 36]


def judge(reason, about, play, host, other):
    """Does OpenSSL's client think the same?"""
    global judged
    told = []

    def serve(listener):
        with listener.accept()[0] as stream:
            stream.settimeout(10)
            head = stream.recv(5, socket.MSG_WAITALL)
            talk = Talk(stream.recv(int.from_bytes(head[3:], "big"), socket.MSG_WAITALL))
            play(talk)
            try:
                stream.sendall(talk.out)
                stream.shutdown(socket.SHUT_WR)
                came = b""
                while part := stream.recv(65536):
                    came += part
            except ConnectionError:
                came = b""
            at, ways = 0, [talk.ours, talk.later]
            while at < len(came):
                size = int.from_bytes(came[at + 3:at + 5], "big")
                head, body, at = came[at:at + 5], came[at + 5:at + 5 + size], at + 5 + size
                kind = head[0]
                if kind == DATA:
                    while ways:
                        try:
                            kind, body = ways[0].lift(head, body)
                            break
                        except (InvalidTag, AttributeError):
                            ways.pop(0)
                if kind == WARNING:
                    told.append(body[1])

    with socket.create_server(("127.0.0.1", 0)) as listener, tempfile.NamedTemporaryFile() as trusted:
        trusted.write(pem(root))
        trusted.flush()
        server = threading.Thread(target=serve, args=(listener,))
        server.start()
        command = ["openssl", "s_client", "-connect", "127.0.0.1:%d" % listener.getsockname()[1], "-tls1_3", "-ciphersuites",
                   "TLS_CHACHA20_POLY1305_SHA256", "-groups", "X25519", "-sigalgs",
                   ":".join(["ECDSA+SHA256", "ECDSA+SHA384", "RSA-PSS+SHA256", "RSA-PSS+SHA384", "RSA-PSS+SHA512",
                             "RSA+SHA256", "RSA+SHA384", "RSA+SHA512"]),
                   "-CAfile", trusted.name, "-attime", str(int(NOW.timestamp())), "-verify_return_error", "-quiet"]
        command += ["-noservername", "-verify_ip", host] if host == ADDRESS else [
            "-servername", host.removesuffix("."), "-verify_hostname", host.removesuffix(".")]
        result = subprocess.run(command, stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
        server.join()
    good = result.returncode == 0 and not [alert for alert in told if alert != 0] and b"error" not in result.stderr
    # Most of our conversations stop where they are wrong. That it ends there isn't what OpenSSL should notice.
    if b"unexpected eof" in result.stderr and reason != CUT_OFF:
        good = True
    judged += 1
    if good != (reason == GOOD) and not other or good == (reason == GOOD) and other:
        print(f"OpenSSL {'accepts' if good else 'refuses'}: {about}\n{told} {result.stderr.decode()}")
        judge.wrong = True


judge.wrong = False


def add(reason, came, went, request, answer, about):
    lines.append(f"case {reason} {came.hex() or '-'} {went.hex() or '-'} {request.hex() or '-'} {answer.hex() or '-'} {about}")


def title(text):
    lines.append(f"# {text}")


def speak_to(host):
    lines.append(f"hello {host} {SECRETS.hex()} {record(MESSAGE, client_hello(host)).hex()}")


PAGE = "".join(f"line {i} of a page that is longer than a record\n" for i in range(400)).encode()
GET = b"GET /page HTTP/1.0\r\n\r\n"


def recordings():
    title("recorded with OpenSSL")
    recording("ECDSA on P-256", options=["-WWW"], request=GET.replace(b"page", b"none"))
    recording("a page in two records", options=["-WWW"], request=GET, look=lambda c: c.answer.endswith(PAGE))
    recording("ECDSA on P-384, with a certificate between", "p384", ["-WWW"], GET.replace(b"page", b"none"))
    for size, method in (("256", 0x804), ("384", 0x805), ("512", 0x806)):
        recording(f"RSA with 2048 bits and SHA-{size}", "rsa", ["-WWW", "-sigalgs", f"rsa_pss_rsae_sha{size}"],
                  GET.replace(b"page", b"none"), look=lambda c, m=method: c.method == m)
    recording("RSA with 3072 bits", "rsa3072", ["-WWW"], GET.replace(b"page", b"none"))
    recording("it asks for our certificate", options=["-WWW", "-verify", "1"], request=GET.replace(b"page", b"none"))
    recording("every record is filled up to 512 bytes", options=["-WWW", "-record_padding", "512"],
              request=GET.replace(b"page", b"none"))
    recording("records of at most 512 bytes", "p384", ["-WWW", "-max_send_frag", "512"], GET.replace(b"page", b"none"))
    recording("no tickets", options=["-WWW", "-num_tickets", "0"], request=GET.replace(b"page", b"none"))
    recording("new keys, ours too, and again; then it just goes away", request=b"hello\n",
              typed=[b"one\n", b"k\n", b"two\n", b"K\n", b"three\n", b"K\n", b"four\n", b"Q\n"],
              ends=CUT_OFF, look=lambda c: c.updates == 3 and c.answer == b"one\ntwo\nthree\nfour\n")
    recording("it only has TLS 1.2", options=["-tls1_2"], cipher=None, reason=ALERT, ends=ALERT)
    recording("it only has AES", cipher="TLS_AES_128_GCM_SHA256", reason=ALERT, ends=ALERT)
    recording("it only has the group P-256", options=["-groups", "P-256"], reason=ALERT, ends=ALERT)


def hellos():
    title("before there is a key")

    def first(reason, alert, about, *sent, **how):
        """sent is what the server sends, as bytes"""
        def play(talk):
            talk.out += b"".join(sent)
        case(reason, alert, about, play, early=True, **how)

    first(NOT_TLS, 10, "a web server without encryption", b"HTTP/1.1 400 Bad Request\r\n\r\n")
    first(NOT_TLS, 10, "a kind of record that doesn't exist", record(24, b"\1"))
    first(NOT_TLS, 10, "one below those", record(19, b"\1"))
    first(CUT_OFF, None, "nothing")
    first(CUT_OFF, None, "a part of a head", b"\x16\3\3")
    first(CUT_OFF, None, "a head", b"\x16\3\3\0\x80")
    first(CUT_OFF, None, "it says that there is no more", record(WARNING, b"\1\0"), other="it ends too, but doesn't call that an error")
    first(ALERT, None, "it doesn't know the name", record(WARNING, b"\2\x70"))
    first(ALERT, None, "an alert of TLS 1.0", record(WARNING, b"\2\x46", 0x301))
    first(ALERT, None, "an alert that has no words", record(WARNING, b"\2\x50"))
    first(UNREADABLE, 50, "an alert of one byte", record(WARNING, b"\2"))
    first(UNREADABLE, 50, "an alert of three bytes", record(WARNING, b"\2\x50\0"))
    first(UNEXPECTED, 10, "data", record(DATA, b"hello"))
    first(UNEXPECTED, 10, "an empty record", record(MESSAGE, b""), other="it lets some pass, which the standard forbids")
    first(UNEXPECTED, 10, "another message", record(MESSAGE, message(8, b"\0\0")))
    first(UNEXPECTED, 10, "a change that isn't 1", record(CHANGE, b"\2"))
    first(UNEXPECTED, 10, "a change of two bytes", record(CHANGE, b"\1\1"))
    first(UNEXPECTED, 10, "an empty change", record(CHANGE, b""), other="the same")
    first(TOO_LONG, 22, "a record that is too long", record(MESSAGE, message(2, bytes(16381))))
    first(UNREADABLE, 50, "one of 16384 bytes", record(MESSAGE, message(2, bytes(16380))))
    first(TOO_LONG, 47, "a message that is too long", record(MESSAGE, b"\2\0\xff\xfd" + bytes(100)),
          other="the limit is our own")
    first(CUT_OFF, None, "the longest message, but it ends", record(MESSAGE, b"\2\0\xff\xfc" + bytes(100)))
    first(UNEXPECTED, 10, "data inside a message", record(MESSAGE, b"\2\0"), record(DATA, b"\0\x50"))

    def hello(reason, alert, about, cut=None, after=b"", record_version=0x303, other=None, **how):
        def play(talk):
            made = talk.hello(**{name: value(talk) if callable(value) else value for name, value in how.items()})
            if cut is not None:
                made = message(2, made[4:][:cut])
            talk.out += record(MESSAGE, made + after, record_version)
        case(reason, alert, about, play, early=True, other=other)

    hello(NOT_TLS, 10, "a ServerHello in a record of TLS 1.0", record_version=0x301,
          other="the version of a record means nothing, the standard says. We are strict")
    hello(NOT_TLS, 10, "a ServerHello in a record of version 2.3", record_version=0x203)
    hello(UNREADABLE, 50, "a ServerHello of 34 bytes", cut=34)
    hello(UNREADABLE, 50, "one that ends in the session", cut=66)
    hello(UNREADABLE, 50, "one without a cipher", cut=67)
    hello(UNREADABLE, 50, "one with half of it", cut=68)
    hello(UNREADABLE, 50, "one without compression", cut=69)
    hello(OLD, 70, "one without extensions", cut=70)
    hello(UNREADABLE, 50, "one with half the length of extensions", cut=71)
    hello(UNREADABLE, 50, "one that ends in them", cut=100)
    hello(OLD, 70, "no version of TLS 1.3", extensions=lambda t: [t.share()])
    hello(OLD, 70, "TLS 1.2", extensions=lambda t: [t.version(b"\3\3"), t.share()])
    hello(OLD, 70, "TLS 1.4", extensions=lambda t: [t.version(b"\3\5"), t.share()])
    hello(UNREADABLE, 50, "a version of one byte", extensions=lambda t: [t.version(b"\3"), t.share()])
    hello(UNREADABLE, 50, "a version of three bytes", extensions=lambda t: [t.version(b"\3\4\4"), t.share()])
    hello(UNASKED, 47, "another old version", version=b"\3\4", other="it doesn't look at that")
    hello(UNASKED, 47, "an old version below 3", version=b"\2\3", other="the same")
    hello(UNASKED, 47, "another session", session=bytes(32))
    hello(UNASKED, 47, "no session", session=b"")
    hello(UNASKED, 47, "a session whose last byte is another", session=lambda t: t.session[:-1] + bytes([t.session[-1] ^ 1]))
    hello(UNASKED, 47, "a session that goes on", session=lambda t: t.session + b"\0")
    hello(UNASKED, 47, "AES", cipher=b"\x13\1")
    hello(UNASKED, 47, "compression", compression=b"\1")
    hello(UNASKED, 47, "no key", extensions=lambda t: [t.version()])
    hello(UNASKED, 47, "a key for P-256", extensions=lambda t: [t.version(), t.share(0x17)])
    hello(UNREADABLE, 50, "a key of 31 bytes", extensions=lambda t: [t.version(), t.share(key=bytes(31))])
    hello(UNREADABLE, 50, "a key of 33 bytes", extensions=lambda t: [t.version(), t.share(key=bytes(33))])
    hello(UNREADABLE, 50, "something after the key", extensions=lambda t: [
        t.version(), extension(51, b"\0\x1d" + sized(2, b"k" * 32) + b"\0")])
    hello(UNREADABLE, 50, "a key whose length isn't its own", extensions=lambda t: [
        t.version(), extension(51, b"\0\x1d\0\x21" + b"k" * 32)])
    hello(UNASKED, 110, "two versions", extensions=lambda t: [t.version(), t.version(), t.share()])
    hello(UNASKED, 110, "two keys", extensions=lambda t: [t.version(), t.share(), t.share()])
    hello(UNASKED, 110, "a key from before", extensions=lambda t: [t.version(), t.share(), extension(41, b"\0\0")])
    hello(UNREADABLE, 50, "an extension that is too long", extensions=lambda t: [t.version(), t.share(), b"\0\x2b\0\1"])
    hello(UNREADABLE, 50, "half an extension", extensions=lambda t: [t.version(), t.share(), b"\0"])
    hello(AGAIN, 47, "begin again", chance=RETRY, extensions=lambda t: [t.version(), extension(44, sized(2, b"cookie"))],
          other="begin again, with what the server gave us, is what we can't")

    def after_extensions(talk):
        made = talk.hello()
        talk.out += record(MESSAGE, message(2, made[4:] + b"\0"))
    case(UNREADABLE, 50, "something after the extensions", after_extensions, early=True)

    def together(talk):
        talk.out += record(MESSAGE, talk.hello() + message(8, b"\0\0"))
    case(UNEXPECTED, 10, "the next message in the same record", together, early=True)

    def zero_key(talk):
        talk.out += record(MESSAGE, talk.hello(extensions=[talk.version(), talk.share(key=bytes(32))]))
    case(UNREADABLE, 47, "a key that gives 0", zero_key, early=True)


def between():
    title("once it is hidden")

    def step(reason, alert, about, play, **how):
        def whole(talk):
            talk.start()
            play(talk)
        case(reason, alert, about, whole, **how)

    def finish(talk):
        talk.add(talk.certificates())
        talk.add(talk.proof())
        talk.add(talk.going.finish(talk.log))
        talk.switch()
        talk.send(DATA, b"hello")
        talk.bye()

    def hello_parts(talk):
        made = talk.hello()
        talk.log += made
        talk.out += record(CHANGE, b"\1") * 2 + record(MESSAGE, made[:3]) + record(CHANGE, b"\1") + record(MESSAGE, made[3:])
        talk.agree()
        talk.out += record(CHANGE, b"\1")
        talk.add(message(8, b"\0\0"))
        finish(talk)
    case(GOOD, 0, "a ServerHello in parts, with changes that mean nothing", hello_parts, answer=b"hello",
         other="it doesn't allow more than one change")

    def one_record(talk):
        out = message(8, b"\0\0")
        talk.log += out
        for make in (talk.certificates, talk.proof, lambda: talk.going.finish(talk.log)):
            made = make()
            talk.log += made
            out += made
        talk.send(MESSAGE, out)
        talk.switch()
        talk.bye()
    step(GOOD, 0, "all messages in one record", one_record)

    def bits(talk):
        out = talk.certificates()
        talk.add(message(8, b"\0\0"))
        talk.log += out
        for at in range(0, len(out), 7):
            talk.send(MESSAGE, out[at:at + 7], at % 3)
        talk.add(talk.proof())
        talk.add(talk.going.finish(talk.log))
        talk.switch()
        talk.bye()
    step(GOOD, 0, "certificates in records of 7 bytes", bits)

    def plain(talk):
        talk.out += record(MESSAGE, message(8, b"\0\0"))
    step(UNEXPECTED, 10, "a message that isn't hidden", plain)

    def plain_alert(talk):
        talk.out += record(WARNING, b"\2\x50")
    step(UNEXPECTED, 10, "an alert that isn't hidden", plain_alert)

    def spoilt(at):
        def play(talk):
            talk.send(MESSAGE, message(8, b"\0\0"))
            out = bytearray(talk.out)
            out[at] ^= 4
            talk.out = bytes(out)
        return play
    step(CHANGED, 20, "a changed tag", spoilt(-1))
    step(CHANGED, 20, "a changed text", spoilt(-20))
    for size in (0, 15, 16):
        def short(talk, size=size):
            talk.out += record(DATA, bytes(size))
        step(CHANGED, 20, f"a record of {size} bytes", short)

    def says(kind, body, padding=0):
        return lambda talk: talk.send(kind, body, padding)
    step(UNEXPECTED, 10, "only zeros", says(0, b"", 10))
    step(UNEXPECTED, 10, "only zeros, as many as make the length look like a kind", says(0, b"", 5))
    step(UNEXPECTED, 10, "a hidden change", says(CHANGE, b"\1"))
    step(UNEXPECTED, 10, "a hidden kind that doesn't exist", says(24, b"\1"))
    step(UNEXPECTED, 10, "a hidden record with nothing in it", says(MESSAGE, b"", 10))
    step(UNEXPECTED, 10, "data too early", says(DATA, b"hello"))
    step(UNREADABLE, 50, "a hidden alert of three bytes", says(WARNING, b"\2\x50\0"))
    step(ALERT, None, "a hidden alert", says(WARNING, b"\2\x28"))
    step(CUT_OFF, None, "a hidden goodbye", says(WARNING, b"\1\0"), other="as above")
    step(CUT_OFF, None, "nothing after the ServerHello", lambda talk: None)
    step(TOO_LONG, 22, "a hidden record that is too long", says(MESSAGE, message(8, b"\0\0"), 16380),
         other="it counts only what isn't filling")

    def longest(talk):
        out = message(8, b"\0\0")
        talk.log += out
        talk.send(MESSAGE, out, 16384 - len(out))
        finish(talk)
    step(GOOD, 0, "the longest one", longest, answer=b"hello")

    def about_us(*extensions, after=b""):
        return lambda talk: talk.add(message(8, sized(2, *extensions) + after))

    def answered(talk):
        talk.add(message(8, sized(2, extension(0, b""), extension(10, sized(2, b"\0\x17\0\x1d")))))
        finish(talk)
    step(GOOD, 0, "it knows the name, and says which groups it likes", answered, answer=b"hello")
    step(UNEXPECTED, 10, "no EncryptedExtensions", lambda talk: talk.add(talk.certificates()))
    step(UNASKED, 110, "a protocol that we didn't ask for", about_us(extension(16, sized(2, sized(1, b"h2")))))
    step(UNASKED, 110, "an extension that nobody knows", about_us(extension(0xfafa, b"")),
         other="it passes over those, which the standard forbids")
    step(UNREADABLE, 50, "a name with something in it", about_us(extension(0, b"\0")))
    step(UNREADABLE, 50, "the name twice", about_us(extension(0, b""), extension(0, b"")))
    step(UNREADABLE, 50, "groups twice", about_us(*[extension(10, sized(2, b"\0\x1d"))] * 2))
    step(UNREADABLE, 50, "something after the extensions", about_us(after=b"\0"))
    step(UNREADABLE, 50, "an extension that is too long", about_us(b"\0\x0a\0\1"))
    step(UNREADABLE, 50, "no length of the extensions", lambda talk: talk.add(message(8)))

    title("certificates")

    def later(play):
        def whole(talk):
            talk.add(message(8, b"\0\0"))
            play(talk)
        return whole

    def ask(body):
        return lambda talk: talk.add(message(13, body))
    wish = extension(13, sized(2, b"\4\3"))

    def asks(talk):
        ask(b"\0" + sized(2, wish))(talk)
        finish(talk)
    step(GOOD, 0, "it asks for ours", later(asks), answer=b"hello", asked=True)

    def asks_twice(talk):
        ask(b"\0" + sized(2, wish))(talk)
        ask(b"\0" + sized(2, wish))(talk)
    step(UNEXPECTED, 10, "it asks twice", later(asks_twice))
    step(UNREADABLE, 50, "it asks with a context", later(ask(b"\1x" + sized(2, wish))),
         other="it doesn't look at that")
    step(UNREADABLE, 50, "it asks for too much", later(ask(b"\0\0\x20" + wish)))
    step(UNREADABLE, 50, "something after that", later(ask(b"\0" + sized(2, wish) + b"\0")))

    def shows(**how):
        """All that follows is right, and must not help."""
        def play(talk):
            talk.add(talk.certificates(**how))
            talk.add(talk.proof())
            talk.add(talk.going.finish(talk.log))
            talk.switch()
            talk.bye()
        return later(play)

    def raw(body):
        return later(lambda talk: talk.add(message(11, body)))
    one = sized(3, der(CHAINS["p256"][0]))
    step(UNEXPECTED, 10, "no certificates", later(lambda talk: talk.add(talk.proof())))
    step(WITNESS, 42, "an empty list", shows(chain=[]))
    step(UNREADABLE, 50, "a context", shows(context=b"x"))
    step(UNREADABLE, 50, "nothing at all", raw(b""))
    step(UNREADABLE, 50, "something after the list", raw(b"\0" + sized(3, one + b"\0\0") + b"\0"))
    step(UNREADABLE, 50, "a list that is too long", raw(b"\0" + number(len(one) + 3, 3) + one + b"\0\0"))
    step(UNREADABLE, 50, "a certificate that is too long", raw(b"\0" + sized(3, b"\0\x10\0" + one + b"\0\0")))
    step(UNREADABLE, 50, "a certificate without extensions", raw(b"\0" + sized(3, one)))
    step(UNREADABLE, 50, "extensions that are too long", raw(b"\0" + sized(3, one + b"\0\1")))
    step(UNASKED, 110, "a certificate with more than we asked for", shows(extensions=extension(5, b"\1\0\0\1x")))
    step(WITNESS, 42, "a certificate that isn't one", raw(b"\0" + sized(3, b"\0\0\3abc\0\0")))
    key = KEYS["p256"]
    step(WITNESS, 42, "for another name", shows(chain=[certificate("www.example.net", key, "Root", root_key)]))
    step(WITNESS, 45, "not yet good", shows(chain=[certificate(HOST, key, "Root", root_key, start=NOW + DAY)]))
    step(WITNESS, 45, "no longer good", shows(chain=[certificate(HOST, key, "Root", root_key, end=NOW - DAY)]))
    step(WITNESS, 48, "by a stranger", shows(chain=[certificate(HOST, key, "Stranger", middle_key)]))
    step(WITNESS, 42, "by somebody else than it says", shows(chain=[certificate(HOST, key, "Root", middle_key)]))

    title("the proof")

    def proves(leaf="p256", make=None, **how):
        def play(talk):
            talk.add(talk.certificates(leaf=leaf))
            talk.add(make(talk) if make else talk.proof(leaf, **how))
            talk.add(talk.going.finish(talk.log))
            talk.switch()
            talk.bye()
        return later(play)
    for leaf, method, size in (("p256", 0x403, 32), ("p384", 0x503, 48), ("rsa", 0x804, 32), ("rsa", 0x805, 48),
                               ("rsa3072", 0x806, 64)):
        step(GOOD, 0, f"{leaf}, method {method:x}", proves(leaf, method=method, size=size))
    for leaf, method, size, how in (("p256", 0x503, 48, {}), ("p256", 0x503, 32, {}), ("p256", 0x603, 64, {}), ("p384", 0x403, 32, {}),
                                    ("p384", 0x503, 32, {}), ("rsa", 0x403, 32, {}), ("rsa", 0x805, 32, {}), ("rsa", 0x803, 32, {}),
                                    ("rsa", 0x807, 64, {}), ("rsa", 0x809, 32, {}), ("rsa", 0x401, 32, {"plain": True}),
                                    ("rsa", 0x804, 32, {"plain": True}), ("p256", 0x804, 32, {})):
        step(NOT_SIGNED, 51, f"{leaf}, method {method:x}, SHA-{size * 8}" + ", as in certificates" * bool(how),
             proves(leaf, method=method, size=size, **how))
    step(NOT_SIGNED, 51, "by another key", proves(make=lambda t: t.proof("p384", 0x403)))
    step(NOT_SIGNED, 51, "by another RSA key", proves("rsa", lambda t: t.proof("rsa3072", 0x804)))
    step(NOT_SIGNED, 51, "of other messages", proves(make=lambda t: t.proof(text=signed_text(t.log + b"x"))))
    step(NOT_SIGNED, 51, "as a client", proves(make=lambda t: t.proof(text=signed_text(t.log, b"client"))))
    step(NOT_SIGNED, 51, "of the hash alone", proves(make=lambda t: t.proof(text=hashed(t.log))))
    def ending(talk, inside):
        """A good signature, with something more in or after its list of two numbers"""
        made = talk.proof()[8:]
        made = b"\x30" + number(made[1] + 2, 1) + made[2:] + b"\5\0" if inside else made + b"\5\0"
        return message(15, b"\4\3", sized(2, made))
    step(NOT_SIGNED, 51, "three things in a signature", proves(make=lambda t: ending(t, True)))
    step(NOT_SIGNED, 51, "something after a signature", proves(make=lambda t: ending(t, False)))
    step(NOT_SIGNED, 51, "no signature", proves(make=lambda t: message(15, b"\4\3\0\0")))
    step(UNREADABLE, 50, "only a method", proves(make=lambda t: message(15, b"\4\3")))
    step(UNREADABLE, 50, "half a method", proves(make=lambda t: message(15, b"\4")))
    step(UNREADABLE, 50, "something after it", proves(make=lambda t: message(15, t.proof()[4:] + b"\0")))
    step(UNREADABLE, 50, "a signature that is too long", proves(make=lambda t: message(15, b"\4\3\0\x50" + bytes(70))))

    def unproven(talk):
        talk.add(talk.certificates())
        talk.add(talk.going.finish(talk.log))
    step(UNEXPECTED, 10, "no proof", later(unproven))

    title("the end of the beginning")

    def finishes(make, after=b""):
        def play(talk):
            talk.add(talk.certificates())
            talk.add(talk.proof())
            made = make(talk)
            if made:
                talk.log += made
                talk.send(MESSAGE, made + after)
            talk.switch()
            talk.bye()
        return later(play)

    def changed(at):
        def make(talk):
            made = bytearray(talk.going.finish(talk.log))
            made[at] ^= 1
            return bytes(made)
        return make
    step(NOT_SAME, 51, "the first byte of its code is wrong", finishes(changed(4)))
    step(NOT_SAME, 51, "the last one is", finishes(changed(35)))
    step(NOT_SAME, 51, "our own code", finishes(lambda t: t.ours.finish(t.log)))
    step(NOT_SAME, 51, "a code of other messages", finishes(lambda t: t.going.finish(t.log + b"x")))
    step(UNREADABLE, 50, "a code of 31 bytes", finishes(lambda t: message(20, t.going.finish(t.log)[4:35])))
    step(UNREADABLE, 50, "a code of 33 bytes", finishes(lambda t: message(20, t.going.finish(t.log)[4:] + b"\0")))
    step(UNEXPECTED, 10, "a ticket in the same record", finishes(lambda t: t.going.finish(t.log), message(4, b"ticket")))
    step(CHANGED, 20, "no code", finishes(lambda t: None))


def afterwards():
    title("afterwards")

    def then(reason, alert, about, play, **how):
        def whole(talk):
            talk.meet()
            play(talk)
        case(reason, alert, about, whole, open=True, **how)

    def says(*what):
        """Pairs of a kind and a text"""
        def play(talk):
            for kind, body in what:
                talk.send(kind, body)
        return play
    hello, bye = (DATA, b"hello"), (WARNING, b"\1\0")
    ticket = message(4, bytes(8), sized(1, b"1"), sized(2, b"ticket"), sized(2))

    then(GOOD, 0, "nothing but goodbye", says(bye))
    then(GOOD, 0, "a long request", says(hello, bye), request=bytes(range(256)) * 40, answer=b"hello")
    then(GOOD, 0, "4096 bytes", says(hello, bye), request=b"4" * 4096, answer=b"hello")
    then(GOOD, 0, "empty records, and filled ones", lambda t: (t.send(DATA, b""), t.send(*hello, 9), t.send(DATA, b"", 9),
                                                              t.send(DATA, b"\0\0", 5), t.bye()), answer=b"hello\0\0")
    then(GOOD, 0, "a ticket in two records", says((MESSAGE, ticket[:9]), (MESSAGE, ticket[9:]), hello, bye), answer=b"hello")
    then(GOOD, 0, "two tickets in one", says((MESSAGE, ticket * 2), hello, bye), answer=b"hello")
    then(GOOD, 0, "more after goodbye, which nobody reads", says(hello, bye, hello), answer=b"hello")
    then(CUT_OFF, None, "cut off", says(hello), answer=b"hello")

    def cut(talk):
        says(hello, hello)(talk)
        talk.out = talk.out[:-1]
    then(CUT_OFF, None, "cut off in a record", cut, answer=b"hello")
    then(ALERT, None, "an alert", says(hello, (WARNING, b"\2\x50")), answer=b"hello")
    then(UNEXPECTED, 10, "a message in which data comes", says((MESSAGE, ticket[:9]), hello))
    then(CUT_OFF, None, "a message in which goodbye comes", says((MESSAGE, ticket[:9]), bye), other="it doesn't mind")
    then(UNEXPECTED, 10, "it asks for our certificate", says((MESSAGE, message(13, b"\0" + sized(2, extension(13, sized(2, b"\4\3")))))))
    then(UNEXPECTED, 10, "it wants to begin again, as in TLS 1.2", says((MESSAGE, message(0))))
    then(UNEXPECTED, 10, "a second Finished", says((MESSAGE, message(20, bytes(32)))))

    def plain(kind, body):
        def play(talk):
            talk.out += record(kind, body)
        return play
    then(UNEXPECTED, 10, "a change, which is too late", plain(CHANGE, b"\1"),
         other="it lets one pass, which the standard forbids")
    then(UNEXPECTED, 10, "an alert that isn't hidden", plain(WARNING, b"\1\0"))
    then(CHANGED, 20, "data that isn't hidden", plain(DATA, b"hello, this is the server speaking"))

    for kind in (CHANGE, 24, 0xff):
        then(UNEXPECTED, 10, f"hidden, of kind {kind}", says(hello, (kind, b"\1")), answer=b"hello")
    then(UNEXPECTED, 10, "only zeros", lambda t: (t.send(*hello), t.send(0, b"", 6)), answer=b"hello")

    def twice(talk):
        before = len(talk.out)
        talk.send(*hello)
        talk.out += talk.out[before:]
    then(CHANGED, 20, "a record twice", twice, answer=b"hello")

    def swapped(talk):
        before = talk.out
        talk.send(DATA, b"one")
        first, talk.out = talk.out[len(before):], b""
        talk.send(DATA, b"two")
        talk.out = before + talk.out + first
    then(CHANGED, 20, "two records in the wrong order", swapped)

    def old_key(talk):
        talk.going = talk.stages.ways(b"hs", talk.log)[1]
        talk.send(*hello)
    then(CHANGED, 20, "with another key", old_key)

    title("new keys")

    def renews(body, *after, new=True):
        def play(talk):
            talk.send(*hello)
            talk.send(MESSAGE, message(24, body))
            if new:
                talk.going = talk.going.next()
            says(*after)(talk)
        return play
    then(GOOD, 0, "the server's", renews(b"\0", hello, bye), answer=b"hellohello")
    then(GOOD, 0, "both", renews(b"\1", hello, bye), answer=b"hellohello", updates=1)

    def three(talk):
        for body in (b"\1", b"\0", b"\1"):
            renews(body)(talk)
        talk.bye()
    then(GOOD, 0, "three times", three, answer=b"hello" * 3, updates=2)
    then(CHANGED, 20, "it goes on with the old one", renews(b"\0", hello, new=False), answer=b"hello")
    then(UNREADABLE, 50, "neither 0 nor 1", renews(b"\2"), answer=b"hello")
    then(UNREADABLE, 50, "nothing", renews(b""), answer=b"hello")
    then(UNREADABLE, 50, "two bytes", renews(b"\0\0"), answer=b"hello")
    then(UNEXPECTED, 10, "and more in the same record", says(hello, (MESSAGE, message(24, b"\0") * 2)), answer=b"hello")


def names():
    title("names")

    def play(talk):
        talk.meet()
        talk.bye()

    def named(talk):
        talk.start()
        talk.add(message(8, sized(2, extension(0, b""))))
    for host in (HOST + ".", "www.EXAMPLE.test"):
        speak_to(host)
        case(GOOD, 0, host, play, host=host)
    speak_to(ADDRESS)
    case(GOOD, 0, "an address, of which the server isn't told", play, host=ADDRESS)
    case(UNASKED, 110, "but it answers", named, host=ADDRESS)
    long = ".".join(["a" * 63] * 3 + ["b" * 61])
    speak_to(long)
    case(WITNESS, 42, "the longest name", play, host=long)
    speak_to("10.0.0.1.example.test")
    case(WITNESS, 42, "a name that begins like an address", play, host="10.0.0.1.example.test")
    for host, about in ((long + "b", "a name that is too long"), (".", "only a point")):
        lines.append(f"hello {host} {SECRETS.hex()} -")
        lines.append(f"case {NO_NAME} - - - - {about}")


def main():
    lines.append(f"now {int(NOW.timestamp())}")
    speak_to(HOST)
    recordings()
    hellos()
    between()
    afterwards()
    names()
    title("every part of a conversation changed, or cut off")
    speak_to(HOST)

    def play(talk):
        talk.meet()
        talk.send(DATA, b"hello")
        talk.bye()
    case(GOOD, 0, "this one", play, answer=b"hello")
    lines.append("spoil 11 97")
    if judge.wrong:
        raise SystemExit("conversations.py: OpenSSL thinks otherwise")
    TARGET.mkdir(parents=True, exist_ok=True)
    (TARGET / "cases").write_text("\n".join(lines) + "\n", encoding="ascii")
    (TARGET / "authorities").write_bytes(b"An authority for tests\n" + pem(root))
    print(f"{TARGET}: {sum(line.startswith('case') for line in lines)} cases, {judged} judged by OpenSSL too")


if __name__ == "__main__":
    main()
