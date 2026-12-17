#!/usr/bin/env python3
"""Makes tests/disk/certificates/files/, which the disk test `certificates` reads inside InvisOS: an authority for tests
and its certificates, right ones and others that break one rule each, and the real certificates of some web sites.
OpenSSL's `openssl verify` judges every case too, and the script stops if it says something else, unless the
case says why. Run by hand, only to add cases: it needs a connection, and all keys and dates are new each time.

`authorities` is for the end of /etc/trust. In `cases` a line is one of
  certificate NUMBER BYTES                      in hexadecimal
  case REASON HOST SECONDS NUMBERS ABOUT        what the server HOST sends at that time; REASON is witness.veil's, 0 if good
  raw REASON HOST SECONDS BYTES ABOUT           the same, with the list as it is sent in TLS
  spoil HOST SECONDS NUMBERS                    a good case: no changed or shorter one may pass
  # TEXT                                        what comes next"""
import base64
import datetime
import random
import re
import ssl
import subprocess
import tempfile
import textwrap
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import hashes
from cryptography.hazmat.primitives.asymmetric import ec, padding, rsa

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "tests/disk/certificates/files"
SITES = ["en.wikipedia.org", "example.com", "www.debian.org", "github.com", "www.google.com", "www.microsoft.com",
         "www.apple.com", "www.amazon.com", "crates.io", "www.cloudflare.com"]
(GOOD, UNREADABLE, EMPTY, LONG, NO_TRUST, STRANGER, EARLY, LATE, NO_AUTHORITY, TOO_DEEP, NO_SERVER, OTHER_NAME, CRITICAL,
 OLD_HASH, SHORT_KEY, UNKNOWN_KIND, FORGED) = range(17)
random.seed(5280)
HOST = "www.example.test"
NOW = datetime.datetime(2026, 12, 17, 12, tzinfo=datetime.timezone.utc)
DAY = datetime.timedelta(days=1)
SECOND = datetime.timedelta(seconds=1)
lines, numbers, trusted, judged = [], {}, [], 0


# DER, by hand, so that it can also be wrong

def element(tag, *parts):
    body = b"".join(parts)
    size = len(body)
    if size < 0x80:
        return bytes([tag, size]) + body
    length = size.to_bytes((size.bit_length() + 7) // 8, "big")
    return bytes([tag, 0x80 | len(length)]) + length + body


def sequence(*parts):
    return element(0x30, *parts)


def integer(value):
    return element(2, value.to_bytes(value.bit_length() // 8 + 1, "big"))


def bits(body, unused=0):
    return element(3, bytes([unused]), body)


def object_id(text):
    first, second, *rest = map(int, text.split("."))
    out = bytearray([first * 40 + second])
    for value in rest:
        part = [value & 0x7f]
        while value := value >> 7:
            part.append(0x80 | value & 0x7f)
        out += bytes(reversed(part))
    return element(6, bytes(out))


NULL = element(5)
TRUE = element(1, b"\xff")


def name(text):
    return sequence(element(0x31, sequence(object_id("2.5.4.3"), element(12, text.encode()))))


def short_time(when):
    return element(0x17, when.strftime("%y%m%d%H%M%SZ").encode())


def long_time(when):
    return element(0x18, when.strftime("%Y%m%d%H%M%SZ").encode())


def method(text, *about):
    return sequence(object_id(text), *about)


METHODS = {"rsa1": method("1.2.840.113549.1.1.5", NULL), "rsa5": method("1.2.840.113549.1.1.4", NULL),
           "rsa256": method("1.2.840.113549.1.1.11", NULL), "rsa384": method("1.2.840.113549.1.1.12", NULL),
           "rsa512": method("1.2.840.113549.1.1.13", NULL), "ec1": method("1.2.840.10045.4.1"),
           "ec256": method("1.2.840.10045.4.3.2"), "ec384": method("1.2.840.10045.4.3.3"),
           "ec512": method("1.2.840.10045.4.3.4")}
HASHES = {"1": hashes.SHA1(), "5": hashes.MD5(), "256": hashes.SHA256(), "384": hashes.SHA384(), "512": hashes.SHA512()}


class Key:
    def __init__(self, kind, secret=None):
        self.kind = kind
        if kind.startswith("p"):
            curve = {"p256": ec.SECP256R1, "p384": ec.SECP384R1, "p521": ec.SECP521R1}[kind]()
            self.private = ec.derive_private_key(secret or random.randrange(2, 2**250), curve)
            q = self.private.public_key().public_numbers()
            size = (curve.key_size + 7) // 8
            self.point = b"\4" + q.x.to_bytes(size, "big") + q.y.to_bytes(size, "big")
            self.public = self.with_point(self.point)
            self.default = {"p256": "ec256", "p384": "ec384", "p521": "ec512"}[kind]
        else:
            self.private = rsa.generate_private_key(65537, int(kind[3:]))
            self.n = self.private.public_key().public_numbers().n
            self.public = self.with_numbers(integer(self.n), integer(65537))
            self.default = "rsa256"

    def with_point(self, point):
        curve = {"p256": "1.2.840.10045.3.1.7", "p384": "1.3.132.0.34", "p521": "1.3.132.0.35"}[self.kind]
        return sequence(method("1.2.840.10045.2.1", object_id(curve)), bits(point))

    @staticmethod
    def with_numbers(*parts, about=NULL):
        return sequence(method("1.2.840.113549.1.1.1", about), bits(sequence(*parts)))

    def sign(self, text, how):
        algorithm = HASHES[re.sub("^[a-z]*", "", how)]
        if self.kind.startswith("p"):
            return self.private.sign(text, ec.ECDSA(algorithm, deterministic_signing=True))
        return self.private.sign(text, padding.PKCS1v15(), algorithm)


# Extensions

def extension(number, body, critical=None):
    return sequence(object_id(number if "." in str(number) else f"2.5.29.{number}"),
                    *([] if critical is None else [critical if isinstance(critical, bytes) else TRUE]), element(4, body))


def uses(first, critical=True, unused=0):
    return extension(15, bits(bytes([first]), unused), critical or None)


def authority(depth=None, critical=True):
    return extension(19, sequence(TRUE, *([] if depth is None else [integer(depth)])), critical or None)


def purposes(*ids, critical=None):
    return extension(37, sequence(*map(object_id, ids)), critical)


SERVER, CLIENT, ANY = "1.3.6.1.5.5.7.3.1", "1.3.6.1.5.5.7.3.2", "2.5.29.37.0"


def names(*hosts, critical=None):
    """Names, or with bytes what is there instead."""
    return extension(17, sequence(*(h if isinstance(h, bytes) else element(0x82, h.encode()) for h in hosts)), critical)


SERVERS_OWN = [uses(0x80), purposes(SERVER), names(HOST)]
AUTHORITYS = [authority(), uses(0x06)]


def certificate(subject, key, issuer, signer, extensions, how=None, start=None, end=None, version=element(0xa0, integer(2)),
                inner=None, outer=None, public=None, serial=None, after=b"", ids=b"", spoil=None, seal=None, dates=None, outside=None):
    how = how or signer.default
    start, end = start or short_time(NOW - 30 * DAY), end or short_time(NOW + 60 * DAY)
    signed = sequence(
        version, serial or integer(random.randrange(1, 2**120)), inner or METHODS[how], name(issuer),
        dates or sequence(start, end), name(subject) if isinstance(subject, str) else subject, public or key.public, ids,
        element(0xa3, sequence(*extensions)) if extensions else b"")
    made = signer.sign(signed, how)
    if spoil:
        signed = spoil(signed)
    return sequence(signed, outer or METHODS[how], *(outside or [bits(seal(made) if seal else made)])) + after


def pem(der):
    return ("-----BEGIN CERTIFICATE-----\n" + "\n".join(textwrap.wrap(base64.b64encode(der).decode(), 64))
            + "\n-----END CERTIFICATE-----\n")


def number_of(der):
    if der not in numbers:
        numbers[der] = len(numbers) + 1
        lines.append(f"certificate {numbers[der]} {der.hex()}")
    return str(numbers[der])


def title(text):
    lines.append("# " + text)
    print(text)


def openssl(chain, host, when):
    """Does OpenSSL accept it, with the same authorities?"""
    is_address = re.fullmatch(r"[0-9.]+", host)
    with tempfile.TemporaryDirectory() as tmp:
        files = {"trust": "".join(map(pem, trusted)), "leaf": pem(chain[0]), "others": "".join(map(pem, chain[1:]))}
        for file, text in files.items():
            Path(tmp, file).write_text(text)
        result = subprocess.run(
            ["openssl", "verify", "-trusted", "trust", *(["-untrusted", "others"] if chain[1:] else []), "-purpose", "sslserver",
             "-auth_level", "2", "-attime", str(int(when.timestamp())),
             "-verify_ip" if is_address else "-verify_hostname", host, "leaf"], cwd=tmp, capture_output=True, text=True)
    return result.returncode == 0, result.stdout + result.stderr


def case(reason, about, chain, host=HOST, when=NOW, differs=None):
    """differs says why OpenSSL has another opinion."""
    global judged
    chain = chain if isinstance(chain, list) else [chain]
    accepted, said = openssl(chain, host, when)
    if (accepted == (reason == GOOD)) == bool(differs):
        raise SystemExit(f"{about}: OpenSSL {'accepts' if accepted else 'refuses'} it\n{said}")
    judged += 1
    listed = ",".join(map(number_of, chain))
    lines.append(f"case {reason} {host} {int(when.timestamp())} {listed} {about}")


def raw(reason, about, data, host=HOST):
    lines.append(f"raw {reason} {host} {int(NOW.timestamp())} {data.hex() or '-'} {about}")


def sent(*chain, extensions=b""):
    return b"".join(len(c).to_bytes(3, "big") + c + len(extensions).to_bytes(2, "big") + extensions for c in chain)


root, middle, leaf = Key("p384"), Key("p256"), Key("p256")
big_root, big_middle, big_leaf, small = Key("rsa4096"), Key("rsa2048"), Key("rsa2048"), Key("rsa1024")


def make_root(subject, key, extensions=AUTHORITYS, **more):
    more.setdefault("start", short_time(NOW - 3000 * DAY))
    more.setdefault("end", short_time(NOW + 3000 * DAY))
    made = certificate(subject, key, subject, key, extensions, **more)
    trusted.append(made)
    return made


def make_middle(extensions=AUTHORITYS, subject="Middle", issuer="Root", key=middle, signer=root, **more):
    return certificate(subject, key, issuer, signer, extensions, **more)


def own(extensions=SERVERS_OWN, issuer="Middle", signer=middle, key=leaf, **more):
    return certificate("Server", key, issuer, signer, extensions, **more)


def changed(old, new):
    """Replaces something in what is signed, after it was signed."""
    def change(text):
        assert text.count(old) == 1 and len(old) == len(new)
        return text.replace(old, new)
    return change


def chains():
    title("good ones")
    case(GOOD, "three certificates, with the authority's own left out", [own(), good_middle])
    case(GOOD, "directly below the authority", own(issuer="Root", signer=root))
    case(GOOD, "the authority's own is sent too", [own(), good_middle, good_root])
    case(GOOD, "in another order, with one that nobody needs", [own(), make_middle(subject="Nobody"), good_root, good_middle])
    other = Key("p256")
    case(GOOD, "two with the same name, of which the second has the right key", [own(), make_middle(key=other), good_middle],
         differs="it chooses by the name alone")
    case(GOOD, "two authorities with the same name, of which the second has the right key", own(issuer="Twin", signer=twin),
         differs="it chooses by the name alone")
    case(GOOD, "RSA everywhere", [own(issuer="Big middle", signer=big_middle, key=big_leaf),
                                  make_middle(subject="Big middle", issuer="Big root", key=big_middle, signer=big_root)])
    case(GOOD, "RSA with SHA-384 and SHA-512",
         [own(issuer="Big middle", signer=big_middle, how="rsa384"),
          make_middle(subject="Big middle", issuer="Big root", key=big_middle, signer=big_root, how="rsa512")])
    case(GOOD, "ECDSA with hashes of other lengths than the key",
         [own(how="ec512"), make_middle(how="ec256")])
    case(GOOD, "an authority that signed itself with SHA-1, which nobody relies on", own(issuer="Old root", signer=old_root))
    case(GOOD, "the authority was added with other ends of lines", own(issuer="Windows root", signer=windows_root))
    case(GOOD, "a long chain", deep_chain(8))
    case(GOOD, "no use and no purpose is said", [own([names(HOST)]), make_middle([authority()])])
    case(GOOD, "what is said isn't critical",
         [own([uses(0xa0, False), purposes(CLIENT, SERVER), names(HOST, critical=True)]), make_middle([authority(critical=False), uses(6, False)])])
    case(GOOD, "an unknown extension that isn't critical", [own(SERVERS_OWN + [extension("1.2.3.4", b"what")]), good_middle])
    case(GOOD, "an extension says that it isn't critical, which is needless",
         [own(SERVERS_OWN + [extension("1.2.3.4", b"what", element(1, b"\0"))]), good_middle])
    case(GOOD, "the server's own says that it is no authority", [own(SERVERS_OWN + [extension(19, sequence())]), good_middle])


def deep_chain(count):
    """The server's own, and so many others below Root."""
    keys = [root] + [Key("p256") for _ in range(count)]
    between = [make_middle(subject=f"Level {i}", issuer=f"Level {i - 1}" if i > 1 else "Root", key=keys[i],
                           signer=keys[i - 1]) for i in range(1, count + 1)]
    return [own(issuer=f"Level {count}", signer=keys[-1])] + between[::-1]


def signatures():
    title("who signed it")
    stranger = Key("p384")
    case(STRANGER, "an authority that isn't in /etc/trust",
         [own(issuer="Stranger", signer=stranger), certificate("Stranger", stranger, "Stranger", stranger, AUTHORITYS)])
    case(STRANGER, "the certificate between is missing", own())
    case(STRANGER, "signed by itself", own(issuer="Server", signer=leaf))
    case(FORGED, "a stranger with the name of an authority",
         [own(issuer="Root", signer=stranger), certificate("Root", stranger, "Root", stranger, AUTHORITYS)])
    case(FORGED, "the server's own is signed with another key", [own(signer=Key("p256")), good_middle])
    case(FORGED, "the one between is signed with another key", [own(), make_middle(signer=Key("p384"))])
    case(FORGED, "a name was changed after signing", [own(SERVERS_OWN[:2] + [names("www.another.test")], spoil=changed(
        b"www.another.test", HOST.encode())), good_middle])
    case(FORGED, "a key was changed after signing",
         [own(spoil=changed(leaf.point, Key("p256").point)), good_middle])
    case(FORGED, "the same with RSA", own(issuer="Big root", signer=big_root, spoil=changed(leaf.point, Key("p256").point)))
    case(FORGED, "says RSA, but the authority's key is for ECDSA", own(issuer="Root", signer=big_root))
    case(FORGED, "says ECDSA, but the authority's key is for RSA", own(issuer="Big root", signer=root))
    for about, seal in (("a 0 more in front of its first number", lambda s: pair(s, lambda r, t: (element(2, b"\0" + r), element(2, t)))),
                        ("something after its two numbers", lambda s: pair(s, lambda r, t: (element(2, r), element(2, t), NULL))),
                        ("something after the pair", lambda s: s + NULL),
                        ("only one number", lambda s: pair(s, lambda r, t: (element(2, r),))),
                        ("a number that is too long", lambda s: pair(s, lambda r, t: (element(2, b"\1" * 34), element(2, t)))),
                        ("an empty number", lambda s: pair(s, lambda r, t: (element(2), element(2, t))))):
        case(FORGED, "the signature has " + about, [own(seal=seal), good_middle])
    while True:
        with_zero = [own(inner=METHODS["ec256"], serial=integer(i), seal=lambda s: pair(s, lambda r, t: (
            element(2, r[1:] if r[0] == 0 else b""), element(2, t)))) for i in range(1, 9)]
        found = [c for c in with_zero if b"\x02\x00\x02" not in c[-80:]]
        if found:
            break
    case(FORGED, "the signature has a number that is negative, as the 0 in front is missing", [found[0], good_middle])
    case(FORGED, "the RSA signature has a 0 more in front", own(issuer="Big root", signer=big_root, seal=lambda s: b"\0" + s))


def pair(seal, change):
    """Takes the two numbers of an ECDSA signature apart."""
    size = seal[3]
    first, second = seal[4:4 + size], seal[6 + size:]
    return sequence(*change(first, second))


def methods():
    title("methods and keys")
    case(OLD_HASH, "the server's own is signed with SHA-1, by RSA", own(issuer="Big root", signer=big_root, how="rsa1"))
    case(OLD_HASH, "the same with MD5", own(issuer="Big root", signer=big_root, how="rsa5"))
    case(OLD_HASH, "the same by ECDSA", own(issuer="Root", signer=root, how="ec1"))
    case(OLD_HASH, "the one between is signed with SHA-1",
         [own(), make_middle(issuer="Big root", signer=big_root, how="rsa1")])
    case(SHORT_KEY, "the server's key has 1024 bits", [own(key=small), good_middle])
    case(SHORT_KEY, "the key between has 1024 bits",
         [own(issuer="Small middle", signer=small), make_middle(subject="Small middle", key=small)])
    case(SHORT_KEY, "an authority's key has 1024 bits", own(issuer="Small root", signer=small))
    ruler = 2**2047 - 1
    case(SHORT_KEY, "the server's key has 2047 bits", [own(public=Key.with_numbers(integer(ruler), integer(65537))), good_middle],
         differs="it allows that")
    case(UNKNOWN_KIND, "the server's key is for P-521", [own(key=Key("p521")), good_middle], differs="it knows P-521")
    case(UNKNOWN_KIND, "an authority's key is for P-521", own(issuer="Long root", signer=long_root), differs="it knows P-521")
    case(UNKNOWN_KIND, "the server's key is for Ed25519", [own(public=sequence(method("1.3.101.112"), bits(bytes(range(32))))), good_middle],
         differs="it knows Ed25519")
    case(UNKNOWN_KIND, "the server's key is a point in short form", [own(public=leaf.with_point(
        bytes([2 + leaf.point[-1] % 2]) + leaf.point[1:33])), good_middle], differs="it knows that form")
    case(UNKNOWN_KIND, "the server's key has the exponent 1", [own(public=Key.with_numbers(integer(big_leaf.n), integer(1))), good_middle],
         differs="it looks at the exponent only when the key is used")
    case(GOOD, "the server's key has the exponent 43147, as one of Mozilla's has", [own(public=Key.with_numbers(integer(big_leaf.n), integer(43147))), good_middle])
    for exponent in 2**32 + 1, 2**40 + 1:
        case(UNKNOWN_KIND, f"the server's key has the exponent {exponent}", [own(public=Key.with_numbers(integer(big_leaf.n), integer(exponent))), good_middle],
             differs="it looks at the exponent only when the key is used")
    case(UNKNOWN_KIND, "the server's key has an exponent with a 0 more in front", [own(public=Key.with_numbers(integer(big_leaf.n), element(2, b"\0\1\0\1"))), good_middle],
         differs="it allows that")
    case(UNKNOWN_KIND, "a method that nobody knows", [own(inner=method("1.2.3.4"), outer=method("1.2.3.4")), good_middle])
    pss = method("1.2.840.113549.1.1.10", sequence())
    case(UNKNOWN_KIND, "RSA of the other kind, PSS", own(issuer="Big root", signer=big_root, inner=pss, outer=pss))
    case(UNREADABLE, "the method is another one outside than inside", [own(outer=METHODS["ec384"]), good_middle])
    case(UNREADABLE, "the method of RSA without its NULL", own(issuer="Big root", signer=big_root,
         inner=method("1.2.840.113549.1.1.11"), outer=method("1.2.840.113549.1.1.11")), differs="it allows that")
    case(UNREADABLE, "the method of ECDSA with a NULL", [own(inner=method("1.2.840.10045.4.3.2", NULL),
         outer=method("1.2.840.10045.4.3.2", NULL)), good_middle], differs="it allows that")


def dates():
    title("dates")
    until = "it refuses the last second, which RFC 5280 (4.1.2.5) includes"
    first, last = NOW - 30 * DAY, NOW + 60 * DAY
    chain = [own(), make_middle(start=short_time(NOW - 300 * DAY), end=short_time(NOW + 300 * DAY))]
    case(GOOD, "its first second", chain, when=first)
    case(EARLY, "a second before that", chain, when=first - SECOND)
    case(GOOD, "its last second", chain, when=last, differs=until)
    case(LATE, "a second after that", chain, when=last + SECOND)
    case(LATE, "the one between is too old", [own(), make_middle(end=short_time(NOW - DAY))])
    case(EARLY, "the one between isn't good yet", [own(), make_middle(start=short_time(NOW + DAY))])
    case(LATE, "the authority is too old", own(issuer="Late root", signer=root))
    case(EARLY, "the authority isn't good yet", own(issuer="Early root", signer=root))
    case(GOOD, "one between is too old, but there is another", [own(), make_middle(end=short_time(NOW - DAY)), good_middle])
    when = lambda y, m, d, *t: datetime.datetime(y, m, d, *t, tzinfo=datetime.timezone.utc)
    forever = own(issuer="Forever", signer=root, start=short_time(when(1950, 1, 1)), end=long_time(when(9999, 12, 31, 23, 59, 59)))
    case(GOOD, "from 1950 to 9999, in 2100", forever, when=when(2100, 3, 1))
    case(GOOD, "from 1950 to 9999, in 1970", forever, when=when(1970, 1, 1))
    for end in when(2028, 2, 29), when(2027, 2, 28), when(2049, 12, 31, 23, 59, 59), when(2050, 1, 1), when(2000, 2, 29), when(1999, 12, 31), \
            when(2100, 2, 28), when(2400, 2, 29, 1, 2, 3):
        write = short_time if end.year < 2050 else long_time
        one = own(issuer="Forever", signer=root, start=short_time(when(1960, 5, 6)), end=write(end))
        case(GOOD, f"until {end:%Y-%m-%d}, then", one, when=end, differs=until)
        case(LATE, f"until {end:%Y-%m-%d}, a second later", one, when=end + SECOND)
    one = own(issuer="Forever", signer=root, start=short_time(when(1969, 12, 30)), end=short_time(when(1969, 12, 31)))
    case(LATE, "until 1969", one)
    for text, about in ((b"270231000000Z", "a 31 February"), (b"270229000000Z", "a 29 February in a year without one"),
                        (b"270631000000Z", "a 31 June"), (b"270931000000Z", "a 31 September"), (b"271131000000Z", "a 31 November"),
                        (b"27010100000:Z", "a sign that comes after 9"), (b"270101000000Zx", "something after it"), (b"2701010000000", "a digit for its Z"),
                        (b"271301000000Z", "a month 13"), (b"270001000000Z", "a month 0"), (b"270100000000Z", "a day 0"),
                        (b"270431000000Z", "a 31 April"), (b"270101240000Z", "an hour 24"), (b"270101006000Z", "a minute 60"),
                        (b"270101000060Z", "a second 60"), (b"2701010000Z", "no seconds"), (b"270101000000", "no Z"),
                        (b"270101000000+0100", "another time zone"), (b"27010100000xZ", "a letter"),
                        (b"2701010000 0Z", "a space"), (b"", "nothing in it")):
        case(UNREADABLE, "a date with " + about, [own(end=element(0x17, text)), good_middle])
    case(UNREADABLE, "a date with a fraction of a second", [own(end=element(0x18, b"20270101000000.5Z")), good_middle])
    case(UNREADABLE, "a date of another kind", [own(end=element(0x13, b"270101000000Z")), good_middle])
    case(UNREADABLE, "a year 0", [own(start=element(0x18, b"00000101000000Z")), good_middle], differs="it allows that")
    case(UNREADABLE, "the first date is wrong", [own(start=element(0x17, b"260231000000Z")), good_middle])
    case(UNREADABLE, "a date is missing", [own(dates=sequence(short_time(NOW - DAY))), good_middle])
    case(UNREADABLE, "a third date", [own(dates=sequence(*[short_time(NOW + n * DAY) for n in (-1, 1, 2)])), good_middle])


def roles():
    title("what each may do")
    case(NO_AUTHORITY, "the one between is no authority", [own(), make_middle([extension(19, sequence(), True), uses(6)])])
    case(NO_AUTHORITY, "it says so needlessly", [own(), make_middle([extension(19, sequence(element(1, b"\0")), True), uses(6)])])
    case(NO_AUTHORITY, "it doesn't say whether", [own(), make_middle([uses(6)])])
    case(NO_AUTHORITY, "its key isn't for signing certificates", [own(), make_middle([authority(), uses(0x82)])])
    case(NO_AUTHORITY, "its key is for nothing", [own(), make_middle([authority(), extension(15, bits(b""), True)])])
    server = own(issuer="Root", signer=root)
    case(NO_AUTHORITY, "another server's certificate signed it", [certificate("Thief", leaf, "Server", leaf, SERVERS_OWN), server])
    case(NO_AUTHORITY, "the one in /etc/trust is no authority", own(issuer="Humble root", signer=root),
         differs="for an authority it has that the key is for signing certificates is enough")
    title("how deep")
    case(GOOD, "an authority that allows one below it, and one", deep_below("One root", 1))
    case(TOO_DEEP, "an authority that allows one below it, and two", deep_below("One root", 2))
    case(GOOD, "an authority that allows none, and none", own(issuer="None root", signer=root))
    case(TOO_DEEP, "an authority that allows none, and one", deep_below("None root", 1))
    case(TOO_DEEP, "one between allows none, and one",
         [own(), make_middle(issuer="Upper", signer=leaf), make_middle([authority(0), uses(6)], subject="Upper", key=leaf)])
    case(GOOD, "one between allows none, and none", [own(), make_middle([authority(0), uses(6)])])
    renewed = Key("p256")
    case(GOOD, "one that an authority signed for itself doesn't count",
         [own(issuer="Same", signer=renewed), make_middle(subject="Same", issuer="Same", key=renewed, signer=middle),
          make_middle(subject="Same", issuer="One root")],
         differs="it thinks that one with the same name twice is signed by itself")
    title("what for")
    case(NO_SERVER, "for clients", [own([uses(0x80), purposes(CLIENT), names(HOST)]), good_middle])
    case(NO_SERVER, "for anything, which a server's own may not be", [own([uses(0x80), purposes(ANY), names(HOST)]), good_middle])
    case(NO_SERVER, "its key isn't for signing", [own([uses(0x20), purposes(SERVER), names(HOST)]), good_middle],
         differs="TLS before 1.3 can do with that")
    case(NO_SERVER, "the one between is for clients", [own(), make_middle(AUTHORITYS + [purposes(CLIENT)])])
    case(NO_SERVER, "the one between is for anything", [own(), make_middle(AUTHORITYS + [purposes(ANY)])])
    case(NO_SERVER, "for something else with a number that looks alike", [own([uses(0x80), purposes("1.3.6.1.5.5.8.3.1"), names(HOST)]), good_middle])
    case(GOOD, "the one between is for clients and servers", [own(), make_middle(AUTHORITYS + [purposes(CLIENT, SERVER)])])
    title("conditions")
    case(CRITICAL, "an unknown one for the server's own", [own(SERVERS_OWN + [extension("1.2.3.4", b"what", True)]), good_middle])
    case(CRITICAL, "an unknown one for the one between", [own(), make_middle(AUTHORITYS + [extension("1.2.3.4", b"what", True)])])
    case(CRITICAL, "an unknown one for the authority", own(issuer="Strict root", signer=root))
    for number in "2.5.30.15", "2.5.29.15.1":
        case(CRITICAL, f"{number}, which looks like 2.5.29.15", [own(SERVERS_OWN[1:] + [extension(number, bits(b"\x80"), True)]), good_middle])
    limits = sequence(element(0xa0, sequence(element(0x82, b"example.test"))))
    case(CRITICAL, "names are limited, which we can't check", [own(), make_middle(AUTHORITYS + [extension(30, limits, True)])],
         differs="it can check them")
    case(CRITICAL, "the same, but not critical", [own(), make_middle(AUTHORITYS + [extension(30, limits)])], differs="it can check them")


def deep_below(top, count):
    keys = [root] + [Key("p256") for _ in range(count)]
    between = [make_middle(subject=f"{top} {i}", issuer=f"{top} {i - 1}" if i > 1 else top, key=keys[i], signer=keys[i - 1])
               for i in range(1, count + 1)]
    return [own(issuer=f"{top} {count}", signer=keys[-1])] + between[::-1]


def hosts():
    title("names")
    address = lambda *parts: element(0x87, bytes(parts))
    one = own(SERVERS_OWN[:2] + [names("example.test", "*.example.test", "Mixed.Example.ORG", "*.com", "w*.part.test", "a.*.middle.test",
                                       "*", "*.*.double.test", "under_score.test", "*.9.9.9", address(10, 0, 0, 7), element(0x86, b"https://uri.test"),
                                       element(0x81, b"mail@mail.test"), "nul.test\0.example.test", ".dot.test", address(*range(16)),
                                       address(1, 2, 3, 4, 255, 255, 255, 0))], issuer="Root", signer=root)
    for reason, host, about in (
            (GOOD, "example.test", "the same"), (GOOD, "EXAMPLE.Test", "with other capitals"), (GOOD, "example.test.", "with a point at the end"),
            (GOOD, "mixed.example.org", "with other capitals in the certificate"),
            (GOOD, "www.example.test", "a * for the first part"), (GOOD, "WWW.example.test", "the same with capitals"),
            (OTHER_NAME, "a.b.example.test", "a * isn't for two parts"), (OTHER_NAME, "xexample.test", "nor for half a part"),
            (OTHER_NAME, ".example.test", "nor for nothing"), (OTHER_NAME, "example.org", "another name"),
            (OTHER_NAME, "ample.test", "the end of a name"), (OTHER_NAME, "example.tes", "the start of a name"),
            (OTHER_NAME, "example.com", "a * for all of a top-level domain"), (OTHER_NAME, "test", "a * alone"),
            (OTHER_NAME, "www.part.test", "a * in the middle of a part"), (OTHER_NAME, "a.b.middle.test", "a * in the second part"),
            (OTHER_NAME, "a.b.double.test", "two of them"), (GOOD, "under_score.test", "a _"),
            (OTHER_NAME, "*.example.test", "a * in the host's name"), (OTHER_NAME, "*", "nothing but that"),
            (OTHER_NAME, "nul.test", "only up to a 0 in the name"), (OTHER_NAME, "mail.test", "a mail address isn't a host"),
            (OTHER_NAME, "uri.test", "nor is another kind of name"), (OTHER_NAME, "x.dot.test", "a name that begins with a point"),
            (GOOD, "10.0.0.7", "an address"), (OTHER_NAME, "10.0.0.8", "another address"),
            (OTHER_NAME, "1.2.3.4", "an address with a mask isn't one"), (OTHER_NAME, "0.1.2.3", "nor the start of a longer one"),
            (OTHER_NAME, "7.9.9.9", "a * isn't for addresses")):
        differs = {"*": "it looks for exactly that", "*.example.test": "it looks for exactly that", ".example.test": "to it that means all below it",
                   "example.test.": "programs take the point away before they ask it", "www.part.test": "it allows that"}.get(host)
        case(reason, f"{about}, {host}", one, host=host, differs=differs)
    case(OTHER_NAME, "no names but the subject's", [certificate(HOST, leaf, "Middle", middle, SERVERS_OWN[:2]), good_middle],
         differs="it then looks at the subject")
    case(OTHER_NAME, "only an address in words", [own(SERVERS_OWN[:2] + [names("10.0.0.7")]), good_middle], host="10.0.0.7")


def shapes():
    title("written wrongly")
    n, e = integer(big_leaf.n), integer(65537)
    long_length = lambda body: b"\x30\x81" + bytes([len(body)]) + body
    unknown = extension("1.2.3.4", b"x")
    for about, more, differs in (
            ("version 1", {"version": b"", "extensions": None}, None),
            ("version 1 with extensions", {"version": b""}, "it ignores that"),
            ("version 2", {"version": element(0xa0, integer(1))}, "it ignores that"),
            ("version 4", {"version": element(0xa0, integer(3))}, "it ignores that"),
            ("no number", {"serial": NULL}, None),
            ("something after it", {"after": b"\0"}, "in our file OpenSSL doesn't see that"),
            ("the same extension twice", {"extensions": SERVERS_OWN + [names(HOST)]}, None),
            ("no list of extensions", {"ids": element(0xa3), "extensions": None}, None),
            ("an empty list of extensions", {"ids": element(0xa3, sequence()), "extensions": None}, None),
            ("extensions before the two numbers nobody uses", {"ids": element(0xa3, sequence(*SERVERS_OWN)) + element(0x81, b"\0\1"), "extensions": None}, None),
            ("an extension without its content", {"extensions": SERVERS_OWN + [sequence(object_id("1.2.3.4"))]}, None),
            ("an extension with more than that", {"extensions": SERVERS_OWN + [sequence(object_id("1.2.3.4"), element(4, b"x"), NULL)]}, None),
            ("a long yes or no", {"extensions": SERVERS_OWN + [extension("1.2.3.4", b"x", element(1, b"\0\0"))]}, None),
            ("a length that is longer than it needs to be", {"extensions": SERVERS_OWN + [long_length(unknown[2:])]}, "it allows that"),
            ("a length of two bytes that begins with 0", {"extensions": SERVERS_OWN + [b"\x30\x82\0\xce" + object_id("1.2.3.4") + b"\4\x81\xc6" + bytes(198)]}, "it allows that"),
            ("a length without an end", {"extensions": SERVERS_OWN + [b"\x30\x80" + unknown[2:] + b"\0\0"]}, "it allows that"),
            ("a length beyond the end", {"extensions": SERVERS_OWN + [b"\x30\x7f" + unknown[2:]]}, None),
            ("a huge length", {"extensions": SERVERS_OWN + [b"\x30\x84\xff\xff\xff\xff" + unknown[2:]]}, None),
            ("no names in the list of names", {"extensions": SERVERS_OWN[:2] + [names()]}, None),
            ("a list of names that ends inside a name", {"extensions": SERVERS_OWN[:2] + [extension(17, b"\x30\x04\x82\x09ab")]}, None),
            ("a name of an unknown kind", {"extensions": SERVERS_OWN[:2] + [names(HOST, element(0x89, b"x"))]}, None),
            ("no purpose in the list of purposes", {"extensions": [purposes(), names(HOST)]}, None),
            ("uses without bits", {"extensions": [extension(15, element(3)), names(HOST)]}, None),
            ("something after the uses", {"extensions": [extension(15, bits(b"\x80") + NULL), names(HOST)]}, "it ignores that"),
            ("a depth, though it is no authority", {"extensions": SERVERS_OWN + [extension(19, sequence(integer(1)))]}, "it ignores that"),
            ("a negative depth", {"extensions": SERVERS_OWN + [extension(19, sequence(TRUE, element(2, b"\xff")))]}, None),
            ("a depth without a number", {"extensions": SERVERS_OWN + [extension(19, sequence(TRUE, element(2)))]}, None),
            ("a long yes or no about being an authority", {"extensions": SERVERS_OWN + [extension(19, sequence(element(1, b"\0\0")))]}, None),
            ("something after the names", {"extensions": SERVERS_OWN[:2] + [extension(17, sequence(element(0x82, HOST.encode())) + NULL)]}, "it ignores that"),
            ("uses with too many bits", {"extensions": [extension(15, bits(b"\x80\0\1")), names(HOST)]}, "it allows that"),
            ("a name with the kind of a number", {"extensions": SERVERS_OWN[:2] + [names(HOST, integer(5))]}, None),
            ("something after the list of extensions", {"ids": element(0xa3, sequence(*SERVERS_OWN), NULL), "extensions": None}, None),
            ("a second version", {"version": element(0xa0, integer(2), integer(2))}, None),
            ("a signature with bits left over", {"outside": (bits(b"x" * 70, 1),)}, None),
            ("a signature without bits", {"outside": (element(3),)}, None),
            ("something after the signature", {"outside": (bits(b"x" * 70), NULL)}, None),
            ("a key without bits", {"public": sequence(method("1.2.840.10045.2.1", object_id("1.2.840.10045.3.1.7")), element(3))}, None),
            ("something after the key", {"public": sequence(method("1.2.840.10045.2.1", object_id("1.2.840.10045.3.1.7")), bits(leaf.point), NULL)}, None),
            ("an RSA key of one byte", {"public": Key.with_numbers(integer(5), e)}, None),
            ("a key without its curve", {"public": sequence(method("1.2.840.10045.2.1"), bits(leaf.point))}, None),
            ("a key with bits left over", {"public": sequence(method("1.2.840.10045.2.1", object_id("1.2.840.10045.3.1.7")), bits(leaf.point, 1))},
             "it ignores that"),
            ("an RSA key without its NULL", {"public": Key.with_numbers(n, e, about=b"")}, "it allows that"),
            ("an RSA key that is negative", {"public": Key.with_numbers(element(2, b"\x80" + n[6:]), e)}, "it looks at the key only when it is used"),
            ("an RSA key with a 0 more in front", {"public": Key.with_numbers(element(2, b"\0" + n[4:]), e)}, "it allows that"),
            ("an RSA key with a third number", {"public": Key.with_numbers(n, e, e)}, None),
            ("an RSA key with something after it", {"public": sequence(method("1.2.840.113549.1.1.1", NULL), bits(sequence(n, e) + NULL))}, "it ignores that")):
        case(UNKNOWN_KIND if about == "a key without its curve" else UNREADABLE, about, [own(**more), good_middle], differs=differs)
    spoilt = good_middle[:-1]
    raw(UNREADABLE, "the one between is cut off", sent(own(), spoilt))
    raw(GOOD, "one that nobody needs is cut off", sent(own(), spoilt, good_middle))
    title("the list")
    raw(EMPTY, "nothing", b"")
    raw(UNREADABLE, "an empty certificate", sent(b""))
    raw(GOOD, "with extensions, which are passed over", sent(own(), good_middle, extensions=b"\0\5\0\1x"))
    raw(UNREADABLE, "something after the last one", sent(own(), good_middle) + b"\0")
    raw(UNREADABLE, "extensions beyond the end", sent(own(), good_middle)[:-2] + b"\0\1")
    raw(GOOD, "ten certificates", sent(own(), *[good_root] * 8, good_middle))
    raw(LONG, "eleven", sent(own(), *[good_root] * 9, good_middle))


def real():
    title("real web sites")
    roots = [ssl.PEM_cert_to_DER_cert(t) for t in re.findall(
        "-----BEGIN CERT.*?-----END CERTIFICATE-----", (ROOT / "userspace/etc/trust").read_text(), re.S)]
    now = datetime.datetime.now(datetime.timezone.utc).replace(microsecond=0)
    by_name = {}
    for der in roots:
        by_name.setdefault(x509.load_der_x509_certificate(der).subject.public_bytes(), []).append(der)
    for site in SITES:
        out = subprocess.run(["openssl", "s_client", "-connect", site + ":443", "-servername", site, "-tls1_3", "-showcerts"],
                             input="", capture_output=True, text=True, timeout=30).stdout
        chain = [ssl.PEM_cert_to_DER_cert(t) for t in
                 re.findall("-----BEGIN CERT.*?-----END CERTIFICATE-----", out.split("Server certificate")[0], re.S)]
        if not chain:
            raise SystemExit(f"{site}: no certificates")
        # The test must still pass when a newer list leaves one of them out.
        for der in chain:
            for found in by_name.get(x509.load_der_x509_certificate(der).issuer.public_bytes(), []):
                if found not in trusted:
                    trusted.append(found)
        case(GOOD, site, chain, host=site, when=now)
        case(OTHER_NAME, site + " says that it is www.example.net", chain, host="www.example.net", when=now)
        case(LATE, site + " in 2080", chain, host=site, when=now.replace(year=2080, day=1))


def main():
    global good_root, good_middle, twin, old_root, windows_root, long_root
    twin, old_root, windows_root, long_root = Key("p256"), Key("rsa2048"), Key("p256"), Key("p521")
    good_root = make_root("Root", root)
    make_root("Big root", big_root)
    make_root("Twin", Key("p256"))
    make_root("Twin", twin)
    make_root("Old root", old_root, how="rsa1")
    make_root("Small root", small)
    make_root("Long root", long_root)
    make_root("Late root", root, end=short_time(NOW - DAY))
    make_root("Early root", root, start=short_time(NOW + DAY))
    make_root("Forever", root, start=long_time(datetime.datetime(1900, 1, 1)), end=long_time(datetime.datetime(9999, 12, 31)))
    make_root("Humble root", root, [uses(6)])
    make_root("One root", root, [authority(1), uses(6)])
    make_root("None root", root, [authority(0), uses(6)])
    make_root("Strict root", root, AUTHORITYS + [extension("1.2.3.4", b"what", True)])
    windows = make_root("Windows root", windows_root)
    good_middle = make_middle()
    chains()
    signatures()
    methods()
    dates()
    roles()
    hosts()
    shapes()
    real()
    title("every certificate that is changed a little, or cut off")
    chain = [own(), good_middle]
    lines.append(f"spoil {HOST} {int(NOW.timestamp())} {','.join(map(number_of, chain))}")
    TARGET.mkdir(parents=True, exist_ok=True)
    (TARGET / "cases").write_text("\n".join(lines) + "\n", encoding="ascii")
    damaged = pem(good_root).splitlines()
    damaged[3] = damaged[3][:20] + "!" + damaged[3][21:]
    longer = pem(good_root).splitlines()
    longer[3] = longer[3][:20] + "*" + longer[3][20:]
    # One whose text ends in a group of three letters and a =, which is the only place for a =
    end = next(der for der in (certificate("Padded", root, "Padded", root, AUTHORITYS) for _ in range(100)) if len(der) % 3 == 2)
    assert pem(end).count("=\n-----END") == 1
    parts = ["Authorities for tests. Five of those that follow can't be read.\n", "\n".join(damaged) + "\n",
             "\n".join(longer) + "\n", pem(end).replace("=\n-----END", "!\n-----END"),
             pem(good_root[:-1]), "-----BEGIN CERTIFICATE-----\n-----END CERTIFICATE-----\n"]
    for der in trusted:
        parts.append("\n" + (pem(der).replace("\n", "\r\n") if der == windows else pem(der)))
    (TARGET / "authorities").write_bytes("".join(parts).encode())
    (TARGET / "without").write_text("\n".join(lines[:lines.index("# who signed it")][:5]).replace("case 0", f"case {NO_TRUST}") + "\n")
    print(f"{TARGET}: {sum(l.startswith(('case', 'raw')) for l in lines)} cases, {judged} judged by OpenSSL too; "
          f"{len(trusted)} authorities")


if __name__ == "__main__":
    main()
