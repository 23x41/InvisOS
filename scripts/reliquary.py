#!/usr/bin/env python3
"""Makes the packages that `relic` installs, and the signed list of them, from packages/.

Usage: reliquary.py            makes reliquary/, signed with the owner's key (make reliquary)
       reliquary.py --check    says whether reliquary/ holds together (part of make test)
       reliquary.py --key      makes a new key and shows its public half, which bequest.veil must have
       reliquary.py --tests    makes the cases of tests/disk/relics, with a key that is no secret

Each directory packages/NAME/ is a package: NAME.veil and NAME.i, a file `about` with two lines, its
version and what it is, and a directory root/ with any other files under the paths they get. What is
installed is the program as /bin/NAME, its source, its page for `man`, and those files.

reliquary/list begins with a signature (ECDSA, P-256) of all that follows it. It has the SHA-256 of each
file, which is beside it, packed by zlib, under the name of the packed file's own SHA-256. Who has the
private key decides what people install: it is never in the repository, but in
~/.config/invisos/reliquary.pem, or where INVISOS_RELIQUARY_KEY says.

What is published stays as it is until its version is raised, also when the library changes."""
import hashlib
import os
import re
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import veil

ROOT = Path(__file__).resolve().parent.parent
PACKAGES, TARGET = ROOT / "packages", ROOT / "reliquary"
KEY = Path(os.environ.get("INVISOS_RELIQUARY_KEY", Path.home() / ".config/invisos/reliquary.pem"))
FIRST = "InvisOS reliquary 1"
LIST_MOST, PACKED_MOST, WHOLE_MOST = 0x4_0000 - 1, 0x40_0000, 0x80_0000  # as in relic.veil
NAME = re.compile(r"[a-z][a-z0-9_-]{0,30}")
PLACE = re.compile(r"/(bin|lib|src)(/[A-Za-z0-9_-][A-Za-z0-9._-]*)+")

# The curve P-256 (SP 800-186), so that checking needs nothing but Python
P = 2**256 - 2**224 + 2**192 + 2**96 - 1
N = 0xFFFFFFFF00000000FFFFFFFFFFFFFFFFBCE6FAADA7179E84F3B9CAC2FC632551
G = (0x6B17D1F2E12C4247F8BCE6E563A440F277037D812DEB33A0F4A13945D898C296,
     0x4FE342E2FE1A7F9B8EE7EB4A7C0F9E162BCE33576B315ECECBB6406837BF51F5)


def add(a, b):
    if a is None or b is None:
        return a or b
    if a[0] == b[0]:
        if (a[1] + b[1]) % P == 0:
            return None
        slope = (3 * a[0] * a[0] - 3) * pow(2 * a[1], -1, P)
    else:
        slope = (b[1] - a[1]) * pow(b[0] - a[0], -1, P)
    x = (slope * slope - a[0] - b[0]) % P
    return x, (slope * (a[0] - x) - a[1]) % P


def times(k, point):
    total = None
    while k:
        if k & 1:
            total = add(total, point)
        point = add(point, point)
        k >>= 1
    return total


def is_signed(public, seal, text):
    r, s = int(seal[:64], 16), int(seal[64:], 16)
    if not (0 < r < N and 0 < s < N):
        return False
    z = int.from_bytes(hashlib.sha256(text).digest(), "big")
    key = int(public[2:66], 16), int(public[66:], 16)
    point = add(times(z * pow(s, -1, N) % N, G), times(r * pow(s, -1, N) % N, key))
    return point is not None and point[0] % N == r


def signed(key, text):
    """The list with its signature in front. key is from Python's cryptography."""
    from cryptography.hazmat.primitives import hashes
    from cryptography.hazmat.primitives.asymmetric import ec
    from cryptography.hazmat.primitives.asymmetric.utils import decode_dss_signature
    r, s = decode_dss_signature(key.sign(text, ec.ECDSA(hashes.SHA256(), deterministic_signing=True)))
    return f"seal {r:064x}{s:064x}\n".encode() + text


def public_half(key):
    numbers = key.public_key().public_numbers()
    return f"04{numbers.x:064x}{numbers.y:064x}"


def built_in_key():
    """The public key that relic and rebirth have in them"""
    found = re.search(r'"(04[0-9a-f]{128})"', veil.show((ROOT / "userspace/lib/bequest.veil").read_text("utf-8")))
    return found[1] if found else sys.exit("reliquary: bequest.veil has no key")


def sha(data):
    return hashlib.sha256(data).hexdigest()


class Package:
    def __init__(self, folder):
        self.name = folder.name
        lines = (folder / "about").read_text("ascii").splitlines()
        if len(lines) != 2 or not lines[0].isdigit() or int(lines[0]) < 1 or not 0 < len(lines[1]) <= 60:
            sys.exit(f"reliquary: {folder}/about should have a version and a line of at most 60 characters")
        if not NAME.fullmatch(self.name):
            sys.exit(f"reliquary: {self.name} can't be the name of a package")
        self.version, self.about, self.program = int(lines[0]), lines[1], folder / f"{self.name}.i"
        source = (folder / f"{self.name}.veil").read_bytes()
        page = []
        for line in veil.show(source.decode()).split("\n"):
            if not line.startswith("vvv"):
                break
            page.append(line[4:])
        self.files = {f"/src/packages/{self.name}/{self.name}.veil": source,
                      f"/lib/man/{self.name}": ("\n".join(page) + "\n").encode()}
        for path in sorted((folder / "root").rglob("*")):
            if path.is_file():
                self.files["/" + str(path.relative_to(folder / "root"))] = path.read_bytes()
        modules = folder / "library"
        self.library = modules.read_text("ascii").split() if modules.exists() else []
        self.linked = {f"/bin/{self.name}", *(f"/lib/{self.name}/library/{m}.i" for m in self.library)}

    def link(self):
        """All its files, with the program as the library is now"""
        with tempfile.NamedTemporaryFile(suffix=".i") as image:
            subprocess.run([ROOT / "target/debug/invis-ld", "--base", "0x1_0000", self.program, "--library",
                            *sorted((ROOT / "userspace/lib").glob("*.i")), "-o", image.name], check=True)
            library = {f"/lib/{self.name}/library/{m}.i": (ROOT / f"userspace/lib/{m}.i").read_bytes()
                       for m in self.library}
            return {f"/bin/{self.name}": Path(image.name).read_bytes(), **self.files, **library}


def list_lines(name, version, about, files, store):
    """Its part of the list. store gets what the packed files hold, by name."""
    lines = [f"relic {name} {version} {about}"]
    for path, data in files.items():
        packed = zlib.compress(data, 9)
        if not PLACE.fullmatch(path) or len(path) > 200 or path.startswith(("/lib/relics/", "/lib/modules/")):
            sys.exit(f"reliquary: {path} can't be a path of a package")
        if not data or len(data) > WHOLE_MOST or len(packed) > PACKED_MOST:
            sys.exit(f"reliquary: {path} is empty or too large")
        store[sha(packed)] = packed
        lines.append(f"file {path} {len(data)} {sha(data)} {len(packed)} {sha(packed)}")
    return lines


def published():
    """The number of the list in reliquary/, and its packages by name: version, about, lines"""
    if not (TARGET / "list").exists():
        return 0, {}
    lines = (TARGET / "list").read_text("ascii").splitlines()
    found = {}
    for line in lines[3:]:
        word, name, rest = line.split(" ", 2)
        if word == "relic":
            version, about = rest.split(" ", 1)
            now = found[name] = (int(version), about, [line])
        else:
            now[2].append(line)
    return int(lines[2].split()[1]), found


def packages():
    return [Package(p) for p in sorted(PACKAGES.iterdir()) if p.is_dir()]


def stale(package, old):
    """Whether what is published under this version is something else than what is here"""
    version, about, lines = old
    there = {line.split()[1]: line.split()[3] for line in lines[1:]}
    here = {path: sha(data) for path, data in package.files.items()}
    made = {path for path in there if path in package.linked}
    return about != package.about or made != package.linked or {p: there[p] for p in there.keys() - made} != here


def check():
    text = (TARGET / "list").read_bytes()
    wrong = []
    if not is_signed(built_in_key(), text[5:133].decode(), text[134:]):
        wrong.append("the list isn't signed with the key that relic has")
    _, old = published()
    named = {"list"}
    for version, about, lines in old.values():
        for line in lines[1:]:
            _, path, size, whole, packed_size, packed = line.split()
            named.add(packed)
            file = TARGET / packed
            data = file.read_bytes() if file.exists() else b""
            if len(data) != int(packed_size) or sha(data) != packed:
                wrong.append(f"{path}: {packed} isn't what the list says")
            elif sha(zlib.decompress(data)) != whole or len(zlib.decompress(data)) != int(size):
                wrong.append(f"{path} unpacks to something else")
    wrong += [f"{p.name} isn't in the list" for p in TARGET.iterdir() if p.name not in named]
    here = {p.name: p for p in packages()}
    wrong += [f"{name} is published, but isn't in packages/" for name in old if name not in here]
    for name, package in here.items():
        if name not in old or old[name][0] != package.version:
            wrong.append(f"{name} {package.version} isn't published: run make reliquary")
        elif stale(package, old[name]):
            wrong.append(f"{name} has changed: raise its version in packages/{name}/about")
    if wrong:
        sys.exit("reliquary: " + "\nreliquary: ".join(wrong))
    print(f"reliquary: {len(old)} packages, signed")


def publish():
    from cryptography.hazmat.primitives.serialization import load_pem_private_key
    if not KEY.exists():
        sys.exit(f"reliquary: there is no key in {KEY}. Only who has the one that relic trusts can sign")
    key = load_pem_private_key(KEY.read_bytes(), None)
    if public_half(key) != built_in_key():
        sys.exit("reliquary: this isn't the key that relic trusts")
    number, old = published()
    store, lines = {}, []
    for package in packages():
        name = package.name
        if name in old and package.version < old[name][0]:
            sys.exit(f"reliquary: {name} {old[name][0]} is published already")
        if name in old and old[name][0] == package.version:
            if stale(package, old[name]):
                sys.exit(f"reliquary: {name} has changed: raise its version in packages/{name}/about")
            lines += old[name][2]
            for line in old[name][2][1:]:
                packed = line.split()[5]
                store[packed] = (TARGET / packed).read_bytes()
        else:
            lines += list_lines(name, package.version, package.about, package.link(), store)
            print(f"{name} {package.version}")
    if lines == [line for entry in old.values() for line in entry[2]]:
        print("reliquary: nothing has changed")
        return
    text = signed(key, "\n".join([FIRST, f"number {number + 1}", *lines, ""]).encode("ascii"))
    if len(text) > LIST_MOST:
        sys.exit("reliquary: the list is too long")
    TARGET.mkdir(exist_ok=True)
    for name, data in store.items():
        (TARGET / name).write_bytes(data)
    (TARGET / "list").write_bytes(text)
    for path in TARGET.iterdir():
        if path.name != "list" and path.name not in store:
            path.unlink()
    print(f"reliquary: list {number + 1}, {len(store)} files")


def new_key():
    from cryptography.hazmat.primitives import serialization
    from cryptography.hazmat.primitives.asymmetric import ec
    if KEY.exists():
        sys.exit(f"reliquary: {KEY} exists already")
    key = ec.generate_private_key(ec.SECP256R1())
    KEY.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    with os.fdopen(os.open(KEY, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600), "wb") as file:
        file.write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8,
                                     serialization.NoEncryption()))
    print(public_half(key))


if __name__ == "__main__":
    what = {(): publish, ("--check",): check, ("--key",): new_key}.get(tuple(sys.argv[1:]))
    if sys.argv[1:] == ["--tests"]:
        import reliquary_tests as tests
        what = tests.main
    what() if what else sys.exit(__doc__)
