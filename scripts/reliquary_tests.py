"""The cases of tests/disk/relics and tests/disk/reburial: lists that are right and lists that aren't. Run
by reliquary.py --tests, by hand, only to change them. The key is written here, so it protects nothing."""
import shutil
import zlib

import reliquary as r

SECRET = 0x1057_0FF0_0D1E
SOURCE = "http://127.0.0.1"
BELL = {"/bin/bell": b"echo ding\n", "/lib/bell/tune": b"a b c\n", "/lib/bell/deep/well": b"down\n"}
NEWER = {"/bin/bell": b"echo dong\n", "/lib/bell/tune": b"a b c\n", "/lib/bell/rope": b"pull\n"}


def key(secret):
    from cryptography.hazmat.primitives.asymmetric import ec
    return ec.derive_private_key(secret, ec.SECP256R1())


def main():
    store = {}
    good = key(SECRET)

    def listed(number, *lines, first=r.FIRST, by=good, end="\n"):
        return r.signed(by, ("\n".join([first, f"number {number}", *lines]) + end).encode("latin-1"))

    def entry(name, version, about, files):
        return r.list_lines(name, version, about, files, store)

    def one_file(path="/lib/x", size="2", whole=r.sha(b"x\n"), packed_size="10", packed="0" * 64):
        return f"file {path} {size} {whole} {packed_size} {packed}"

    bell = entry("bell", 1, "rings", BELL)
    tomb = entry("tomb", 3, "is quiet", {"/lib/tomb": b"rest\n"})
    thief = entry("thief", 1, "wants what belongs to others", {"/lib/new": b"new\n", "/bin/ls": b"echo mine\n"})
    greedy = entry("greedy", 1, "wants the bell", {"/bin/bell": b"echo mine\n"})

    def liar(name, *parts):
        """A relic whose second file is described by parts"""
        return [f"relic {name} 1 isn't what it seems", *entry(name, 1, "", {f"/lib/{name}": b"fine\n"})[1:],
                one_file(f"/lib/{name}-too", *parts)]

    def kept(data):
        """A packed file under its hash: its size and that"""
        store[r.sha(data)] = data
        return str(len(data)), r.sha(data)

    x = zlib.compress(b"x\n", 9)
    other = r.sha(b"another name")
    store[other] = x[:-1] + b"?"
    short, long = r.sha(b"short"), r.sha(b"long")
    store[short], store[long] = x[:-3], x + b"more"
    size = str(len(x))
    liars = [liar("gone", "2", r.sha(b"x\n"), size, r.sha(b"nowhere")),
             liar("changed", "2", r.sha(b"x\n"), size, other),
             liar("short", "2", r.sha(b"x\n"), size, short),
             liar("long", "2", r.sha(b"x\n"), size, long),
             liar("other", "2", r.sha(b"y\n"), *kept(x)),
             liar("larger", "1", r.sha(b"x\n"), *kept(x)),
             liar("unpacked", "2", r.sha(b"x\n"), *kept(b"these aren't packed")),
             liar("bursting", "2", r.sha(b"x\n"), *kept(zlib.compress(bytes(0x80_0001), 9)))]
    everything = [line for part in (bell, tomb, thief, greedy, *liars) for line in part]

    one = listed(5, *everything, "haunts of a later kind")
    spoilt = bytearray(one)
    spoilt[-10] ^= 1
    seal = bytearray(one)
    seal[20] = ord("1") if seal[20] != ord("1") else ord("2")
    lists = {
        "one": one,
        "two": listed(6, *entry("bell", 2, "rings another way", NEWER), *thief),
        "old": listed(4, *bell),
        "bad-spoilt": bytes(spoilt), "bad-seal": bytes(seal), "bad-key": listed(9, *bell, by=key(SECRET + 1)),
        "bad-zero": b"seal " + b"0" * 128 + one[133:], "bad-bare": one[134:], "bad-empty": b"",
        "bad-later": listed(9, *bell, first="InvisOS reliquary 2"),
        "bad-first": listed(9, *bell, first="Something else"),
    }
    lines = {
        "etc": [bell[0], one_file("/etc/passwd")], "up": [bell[0], one_file("/lib/../etc/passwd")],
        "dot": [bell[0], one_file("/lib/.hidden")], "double": [bell[0], one_file("/lib//x")],
        "slash": [bell[0], one_file("/lib/x/")], "own": [bell[0], one_file("/lib/relics/list")],
        "module": [bell[0], one_file("/lib/modules/card")], "deep": [bell[0], one_file("/lib/" + "x" * 200)],
        "sign": [bell[0], one_file("/lib/x\x1b[2J")], "first": [one_file()], "name": ["relic Bell 1 rings"],
        "path": ["relic ../bell 1 rings"], "version": ["relic bell 0 rings"], "long": [f"relic {'b' * 32} 1 rings"],
        "size": [bell[0], one_file(size=str(0x80_0001))], "packed": [bell[0], one_file(packed_size=str(0x40_0001))],
        "hash": [bell[0], one_file(whole="0" * 63 + "g")], "cut": [bell[0], "file /lib/x"],
    }
    for name, wrong in lines.items():
        lists[f"wrong-{name}"] = listed(9, *wrong)
    lists["fine"] = listed(9, bell[0], one_file())  # what those are made from is right
    lists["wrong-end"] = listed(9, *bell, end="")
    lists["wrong-number"] = listed("x", *bell)

    source = f"{SOURCE} {r.public_half(good)}\n".encode()
    for test, names in ("relics", lists), ("reburial", ("one", "two")):
        folder = r.ROOT / "tests/disk" / test / "files"
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir(parents=True)
        (folder / "source").write_bytes(source)
        for name in names:
            (folder / name).write_bytes(lists[name])
        used = b"".join(lists[name] for name in names)
        for name, data in store.items():
            if name.encode() in used:
                (folder / name).write_bytes(data)
    print(f"{len(lists)} lists, {len(store)} files")
