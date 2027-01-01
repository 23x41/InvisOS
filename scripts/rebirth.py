#!/usr/bin/env python3
"""Makes a release that `rebirth` puts in the place of an older InvisOS, in rebirth/.

Usage: rebirth.py "WHAT IS NEW"   makes the next release, signed with the owner's key (make rebirth)
       rebirth.py --check         says whether rebirth/ holds together (part of make test)
       rebirth.py --here          prints the line for /lib/rebirth/here, if what is built is the last release

A release is the kernel, the programs, their source and all else that install.sh puts on a disk. Run
make kernel userspace first. rebirth/list begins with the signature that reliquary/list has too, and names
every file, with the SHA-256 of what it holds and of its packed form, whose name that is. A file of nothing
but the three characters is kept as its groups, a byte for each. Files that an older release had and this one
doesn't are named as gone. Pushing it to main is what publishes it."""
import hashlib
import re
import subprocess
import sys
import tempfile
import zlib
from pathlib import Path

import reliquary

ROOT = Path(__file__).resolve().parent.parent
TARGET = ROOT / "rebirth"
FIRST = "InvisOS rebirth 1"
MASTERS = {"/bin/su", "/bin/passwd"}  # programs that run as their owner, as in install.veil
LIST_MOST, STORED_MOST, WHOLE_MOST, ITEMS_MOST = 0x8_0000 - 1, 0x10_0000, 0xC0_0000 - 4096, 2048  # as in rebirth.veil
PLACE = re.compile(r"/(bin|sbin|lib|src)(/[A-Za-z0-9_-][A-Za-z0-9._-]*)+|/etc/trust")
DIGITS = bytes.maketrans(b"\x8b\x8c\x8d", b"\0\1\2")


def machine():
    """What a PC must be able to do for this kernel: the newest that invis-box knows"""
    source = (ROOT / "crates/invis-vm/src/starter.rs").read_text("utf-8")
    return int(re.search(r"const MACHINE: u64 = (\d+);", source)[1])


def groups_of(data):
    """The groups that it consists of, or None if it holds anything else"""
    if not data or len(data) % 12 or data.count(b"\xe2\x80") * 3 != len(data) or data[::3].strip(b"\xe2"):
        return None
    digits = data[2::3].translate(DIGITS)
    if max(digits) > 2 or data[1::3].strip(b"\x80"):
        return None
    return bytes(a * 27 + b * 9 + c * 3 + d for a, b, c, d in zip(*(digits[i::4] for i in range(4))))


def system(root):
    """Every path of InvisOS with its kind and contents"""
    lines = subprocess.run([ROOT / "scripts/system.sh", root], check=True, capture_output=True, text=True).stdout
    lines += subprocess.run([ROOT / "scripts/sources.sh"], check=True, capture_output=True, text=True, cwd=ROOT).stdout
    files = {}
    for line in lines.splitlines():
        path, file = line.split("=", 1)
        plain = path.startswith("/src/") or path == "/etc/trust"  # as install.veil has it
        files[path] = ("master" if path in MASTERS else "plain" if plain else "program", (ROOT / file).read_bytes())
    return files


def sums(name, data, store):
    """Its form, sizes and hashes. store gets what the packed files hold, by name."""
    groups = groups_of(data)
    kept = data if groups is None else groups
    packed = zlib.compress(kept, 9)
    if not data or max(len(kept), len(packed)) > STORED_MOST or len(data) > WHOLE_MOST:
        sys.exit(f"rebirth: {name} is empty or too large")
    sha = reliquary.sha
    store[sha(packed)] = packed
    return "bytes" if groups is None else "groups", f"{len(kept)} {sha(kept)} {len(packed)} {sha(packed)}"


def body(number, about, needs, kernel, files, gone, store):
    """The list without its signature"""
    if not 0 < len(about) <= 200 or not about.isascii() or not about.isprintable():
        sys.exit("rebirth: say what is new in at most 200 plain characters")
    form, kernel_sums = sums("the kernel", kernel, store)
    assert form == "groups"
    lines = [FIRST, f"number {number}", f"machine {needs}", f"about {about}", f"kernel {kernel_sums}"]
    for path, (kind, data) in files.items():
        if not PLACE.fullmatch(path) or len(path) > 200 or path.startswith(("/lib/relics/", "/lib/rebirth/")):
            sys.exit(f"rebirth: {path} can't be a path of InvisOS")
        form, file_sums = sums(path, data, store)
        lines.append(f"file {kind} {form} {path} {file_sums}")
    lines += [f"gone {path}" for path in sorted(gone)]
    text = "\n".join([*lines, ""]).encode("ascii")
    if len(text) > LIST_MOST - 200 or len(lines) > ITEMS_MOST:
        sys.exit("rebirth: the list is too long")
    return text


def last():
    """The lines of the last release after its signature"""
    return (TARGET / "list").read_text("ascii").splitlines()[1:] if (TARGET / "list").exists() else []


def built():
    kernel, root = ROOT / "build/kernel.i", ROOT / "build/root"
    if not kernel.exists() or not root.exists():
        sys.exit("rebirth: run make kernel userspace first")
    return kernel.read_bytes(), system(root)


def check():
    text = (TARGET / "list").read_bytes()
    wrong = []
    if not reliquary.is_signed(reliquary.built_in_key(), text[5:133].decode(), text[134:]):
        wrong.append("the list isn't signed with the key that rebirth has")
    named = {"list"}
    for line in last()[4:]:
        words = line.split()
        if words[0] == "gone":
            continue
        size, whole, packed_size, packed = words[-4:]
        named.add(packed)
        data = (TARGET / packed).read_bytes() if (TARGET / packed).exists() else b""
        if len(data) != int(packed_size) or reliquary.sha(data) != packed:
            wrong.append(f"{packed} isn't what the list says")
        elif reliquary.sha(zlib.decompress(data)) != whole or len(zlib.decompress(data)) != int(size):
            wrong.append(f"{packed} unpacks to something else")
    wrong += [f"{p.name} isn't in the list" for p in TARGET.iterdir() if p.name not in named]
    if wrong:
        sys.exit("rebirth: " + "\nrebirth: ".join(wrong))
    print(f"rebirth: release {last()[1].split()[1]}, signed")


def here():
    old = last()
    if old:
        number, about = old[1].split()[1], old[3].split(" ", 1)[1]
        gone = {line.split()[1] for line in old if line.startswith("gone ")}
        if body(number, about, int(old[2].split()[1]), *built(), gone, {}).decode().splitlines() == old:
            print(number, about)


def publish(about):
    from cryptography.hazmat.primitives.serialization import load_pem_private_key
    if not reliquary.KEY.exists():
        sys.exit(f"rebirth: there is no key in {reliquary.KEY}. Only who has the one that rebirth trusts can sign")
    key = load_pem_private_key(reliquary.KEY.read_bytes(), None)
    if reliquary.public_half(key) != reliquary.built_in_key():
        sys.exit("rebirth: this isn't the key that rebirth trusts")
    old = last()
    number = int(old[1].split()[1]) + 1 if old else 1
    kernel, files = built()
    gone = {line.split()[3] for line in old if line.startswith("file ")}
    gone |= {line.split()[1] for line in old if line.startswith("gone ")}
    store = {}
    text = body(number, about, machine(), kernel, files, gone - files.keys(), store)
    TARGET.mkdir(exist_ok=True)
    fresh = [name for name in store if not (TARGET / name).exists()]
    for name in fresh:
        (TARGET / name).write_bytes(store[name])
    (TARGET / "list").write_bytes(reliquary.signed(key, text))
    for path in TARGET.iterdir():
        if path.name != "list" and path.name not in store:
            path.unlink()
    print(f"rebirth: release {number}, {len(files)} files, {sum(len(store[n]) for n in fresh) >> 10} KiB of them new")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["--check"]:
            check()
        case ["--here"]:
            here()
        case [text] if not text.startswith("-"):
            publish(text)
        case _:
            sys.exit(__doc__)
