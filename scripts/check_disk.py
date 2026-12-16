#!/usr/bin/env python3
"""Check an InvisFS disk image, independently of the kernel and of InvisOS's fsck.

  check_disk.py IMAGE            every rule holds; prints what breaks one
  check_disk.py --stopped IMAGE  what a sudden stop may leave is allowed: space
                                 marked used, inodes without a name, links that
                                 were counted too soon, a directory being moved
  check_disk.py --list IMAGE     also print each path with its type, size and hash

The layout is described in docs/ISA.md. This file has its own copy of the numbers on
purpose: it is here to catch mistakes in the others.
"""

import argparse
import hashlib
import struct
import sys
from collections import Counter

BLOCK = 4096
MAGIC = b"InvisFS1"
DIRECTORY, FILE, LINK, CHARACTER, DEVICE = 0x4000, 0x8000, 0xA000, 0x2000, 0x6000
KINDS = {DIRECTORY: "directory", FILE: "file", LINK: "link", CHARACTER: "character",
         DEVICE: "block"}


class Disk:
    def __init__(self, data, stopped):
        self.data = data
        self.stopped = stopped
        self.errors = []
        self.used = {}      # block -> what uses it
        self.names = Counter()  # inode -> entries for it
        self.paths = []
        self.parents = {}

    def error(self, text):
        self.errors.append(text)

    def leftover(self, text):
        """Something that a sudden stop may leave behind."""
        if not self.stopped:
            self.error(text)

    def block(self, number):
        return self.data[number * BLOCK:(number + 1) * BLOCK]

    def claim(self, block, user):
        if not self.first <= block < self.blocks:
            self.error(f"{user} uses block {block}, which is not for files")
            return False
        if block in self.used:
            self.error(f"{user} and {self.used[block]} both use block {block}")
            return False
        self.used[block] = user
        return True

    def inode(self, number):
        at = self.table * BLOCK + (number - 1) * 128
        fields = struct.unpack_from("<16Q", self.data, at)
        return {"mode": fields[0], "links": fields[1], "size": fields[3],
                "overflow": fields[5], "extents": [fields[6 + 2 * n:8 + 2 * n] for n in range(5)]}

    def blocks_of(self, number, inode):
        """The blocks of a file in order, claiming each."""
        user = f"inode {number}"
        result = []
        extents = list(inode["extents"])
        overflow = inode["overflow"]
        while True:
            ended = False
            for start, count in extents:
                if count == 0:
                    ended = True
                    continue
                if ended:
                    self.error(f"{user} has an extent after the last one")
                for block in range(start, start + min(count, self.blocks)):
                    if not self.claim(block, user):
                        return result
                    result.append(block)
            if not overflow:
                return result
            if not self.claim(overflow, f"{user}'s list"):
                return result
            raw = struct.unpack("<512Q", self.block(overflow))
            extents = [raw[2 * n:2 * n + 2] for n in range(255)]
            if ended and any(count for _, count in extents):
                self.error(f"{user} has an extent after the last one")
            overflow = raw[510]

    def superblock(self):
        magic, blocks, inodes, bitmap, table, first = struct.unpack_from("<8s5Q", self.data)
        if magic != MAGIC:
            self.error("there is no InvisFS file system")
            return False
        self.blocks, self.inodes, self.table, self.first = blocks, inodes, table, first
        bitmap_blocks = -(-blocks // (BLOCK * 8))
        if (blocks * BLOCK > len(self.data) or bitmap != 1 or inodes % 32 or not inodes
                or table != 1 + bitmap_blocks or first != table + inodes // 32 or first >= blocks):
            self.error("the superblock does not make sense")
            return False
        return True

    def entries(self, number, blocks, size):
        seen = set()
        for block in blocks[:size // BLOCK]:
            data = self.block(block)
            at = 0
            while at < BLOCK:
                target, length, name_length = struct.unpack_from("<QII", data, at)
                if length < 24 or length % 8 or at + length > BLOCK or name_length + 17 > length:
                    self.error(f"directory {number} has a bad entry in block {block}")
                    break
                name = data[at + 16:at + 16 + name_length]
                if target:
                    if (not 1 <= name_length <= 255 or b"/" in name or b"\0" in name
                            or data[at + 16 + name_length]):
                        self.error(f"directory {number} has a bad name {name!r}")
                    if name in seen:
                        self.error(f"directory {number} has the name {name!r} twice")
                    seen.add(name)
                    yield name, target
                at += length

    def contents(self, inode, blocks):
        return b"".join(self.block(b) for b in blocks)[:inode["size"]]

    def walk(self):
        waiting = [(1, 1, b"")]
        done = {}
        moved = []
        while waiting:
            number, parent, path = waiting.pop()
            inode = self.inode(number)
            kind = inode["mode"] & 0xF000
            if kind not in KINDS or inode["mode"] >> 16:
                self.error(f"{path!r} is inode {number}, which is free or has a bad mode")
                continue
            if number in done:
                if kind == DIRECTORY:
                    self.leftover(f"directory {number} has two names")
                self.paths.append((path, *done[number]))
                continue
            size = inode["size"]
            text = f"{inode['extents'][0][0]}"
            if kind in (DIRECTORY, FILE, LINK):
                blocks = self.blocks_of(number, inode)
                if size > len(blocks) * BLOCK:
                    self.error(f"inode {number} has {size} bytes but {len(blocks)} blocks")
                text = hashlib.sha256(self.contents(inode, blocks)).hexdigest()[:16]
            done[number] = (kind, size, text)
            self.paths.append((path, kind, size, text))
            if kind != DIRECTORY:
                continue
            if size % BLOCK or not size:
                self.error(f"directory {number} has size {size}")
            found = dict(self.entries(number, blocks, size))
            for name, target in found.items():
                if not 1 <= target <= self.inodes:
                    self.error(f"{path + b'/' + name!r} is inode {target}, which does not exist")
                    continue
                self.names[target] += 1
                if name not in (b".", b".."):
                    waiting.append((target, number, path + b"/" + name))
                    if self.inode(target)["mode"] & 0xF000 == DIRECTORY:
                        self.parents.setdefault(target, set()).add(number)
            if found.get(b".") != number:
                self.error(f"directory {number} has a wrong .")
            moved.append((number, found.get(b"..")))
        for number, up in moved:
            right = self.parents.get(number, {1})
            if up not in right:
                self.error(f"directory {number} has a wrong ..")
        return done

    def check(self):
        if not self.superblock():
            return
        done = self.walk()
        for number in range(1, self.inodes + 1):
            inode = self.inode(number)
            if number in done:
                links, names = inode["links"], self.names[number]
                if links > names:
                    self.leftover(f"inode {number} counts {links} links but has {names}")
                elif links < names:
                    self.error(f"inode {number} counts {links} links but has {names}")
            elif inode["mode"]:
                self.leftover(f"inode {number} has no name")
        for block in range(-(-self.blocks // 32768) * 32768):
            marked = self.data[BLOCK + block // 8] >> block % 8 & 1
            needed = block < self.first or block >= self.blocks or block in self.used
            if needed and not marked:
                self.error(f"block {block} is in use but marked free")
            elif marked and not needed:
                self.leftover(f"block {block} is marked used but is not")


def main():
    parser = argparse.ArgumentParser(description="Check an InvisFS disk image.")
    parser.add_argument("--stopped", action="store_true")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("image")
    options = parser.parse_args()
    with open(options.image, "rb") as file:
        disk = Disk(file.read(), options.stopped)
    disk.check()
    if options.list:
        for path, kind, size, text in sorted(disk.paths):
            print((path or b"/").decode(errors="replace"), KINDS[kind], size, text)
    for error in disk.errors[:20]:
        print(f"check_disk: {options.image}: {error}", file=sys.stderr)
    if len(disk.errors) > 20:
        print(f"check_disk: and {len(disk.errors) - 20} more", file=sys.stderr)
    return 1 if disk.errors else 0


if __name__ == "__main__":
    sys.exit(main())
