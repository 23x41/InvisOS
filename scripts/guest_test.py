#!/usr/bin/env python3
"""Guests: other systems on virtual PCs of their own, beside InvisOS (docs/ISA.md, "Guests").

Usage: guest_test.py [PACKED NAME WANTED]

It boots InvisOS in QEMU without Linux below it, and lets it run two small guests that are written here
in machine code: one that tries what a guest can do, with the test program tests/box/shades.veil,
and one that needs a whole PC, with possess. PACKED is a disk of PWNY's os/pack.py with real systems: the one
called NAME must then write WANTED, a regular expression, to its serial port. This needs QEMU, and KVM on a
PC with an AMD processor; without them it only says so."""
import os
import re
import struct
import subprocess
import sys
import tempfile

import box

# Machine code in hexadecimal, and what it means
TRIES = """
eb05             # jmp start
90               # nop
e464             # loop1: in al, 0x64
ebfc             # jmp loop1
                 # start:
31c0             # xor ax,ax
8ed8             # mov ds,ax
8ec0             # mov es,ax
8ed0             # mov ss,ax
c7068400a27c     # mov word [0x21*4], isr
c70686000000     # mov word [0x21*4+2], 0
fc               # cld
b041             # mov al,'A'
e680             # out 0x80,al
e560             # in ax,0x60
a30005           # mov [0x500],ax
66b8ffffffff     # mov eax,-1
66e544           # in eax,0x44
bea87c           # mov si,text
baf803           # mov dx,0x3f8
b90500           # mov cx,5
f36e             # rep outsb
bf0006           # mov di,0x600
b90300           # mov cx,3
baf001           # mov dx,0x1f0
f36d             # rep insw
be0006           # mov si,0x600
b90600           # mov cx,6
f36e             # rep outsb
0fa2             # cpuid
fb               # sti
0f01d9           # vmmcall
8cc0             # mov ax,es
e784             # out 0x84,ax
803e020501       # waits: cmp byte [0x502],1
75f9             # jne waits
a00205           # mov al,[0x502]
e681             # out 0x81,al
c7061800727c     # ud: mov word [6*4],bad
c7061a000000     # mov word [6*4+2],0
0f01d8           # vmrun
f4               # hlt
b055             # bad: mov al,'U'
e682             # out 0x82,al
0f20c0           # mov eax,cr0
0c01             # or al,1
0f0116c87c       # lgdt [gdtr]
fa               # cli
0f22c0           # mov cr0,eax
ea897c0800       # jmp 8:pm
66b81000         # pm: mov ax,16
8ed8             # mov ds,ax
b977020000       # mov ecx,0x277
0f32             # rdmsr
b806060000       # mov eax,0x0606
e683             # out 0x83,al
a100000050       # mov eax,[0x50000000]
c606020501       # isr: mov byte [0x502],1
cf               # iret
68656c6c6f       # text: db "hello"
909090           # align 8
0000000000000000ffff0000009bcf00ffff00000093cf00 # gdt: dq 0, 0x00cf9b000000ffff, 0x00cf93000000ffff
1700             # gdtr: dw 23
b07c0000         # dd gdt
"""
SPEAKS = """
31c0             # xor ax,ax
8ed8             # mov ds,ax
8ed0             # mov ss,ax
bc007c           # mov sp,0x7c00
be447c           # mov si,text
fc               # cld
ac               # again: lodsb
84c0             # test al,al
740a             # jz read
baf803           # mov dx,0x3f8
ee               # out dx,al
b40e             # mov ah,0x0e
cd10             # int 0x10
ebf1             # jmp again
b800b8           # read: mov ax,0xb800
8ed8             # mov ds,ax
e421             # in al,0x21
0c02             # or al,2
e621             # out 0x21,al
e464             # wait1: in al,0x64
a801             # test al,1
74fa             # jz wait1
e460             # in al,0x60
a880             # test al,0x80
75f4             # jnz wait1
0420             # add al,0x20
baf803           # mov dx,0x3f8
ee               # out dx,al
b00a             # mov al,10
ee               # out dx,al
ba0406           # mov dx,0x604
b80020           # mov ax,0x2000
ef               # out dx,ax
f4               # hlt
6120677565737420737065616b730d0a00 # text: db "a guest speaks",13,10,0
"""

# Two guests that do the same, one after the other. The numbers of `why` are in docs/ISA.md.
ONE = """N: why 4 port 128 size 1 times 0 value 65
N: why 3 port 96 size 2 times 0
N: why 3 port 68 size 4 times 0
N: why 4 port 1016 size 1 times 5 bytes hello
N: why 3 port 496 size 2 times 3
N: why 4 port 496 size 1 times 6 bytes abcdef
N: why 5 place 31823
N: why 2
N: why 4 port 132 size 2 times 0 value 61440
N: why 4 port 129 size 1 times 0 value 1
N: why 4 port 130 size 1 times 0 value 85
N: why 4 port 131 size 1 times 0 value 6
N: why 7 place 1342177280
"""
EXPECTED = "outside refused\n" + ONE.replace("N", "0") + ONE.replace("N", "1") + "in ax read 68 67\n"


def sector(code):
    """A disk that a BIOS starts: the code, and the mark at the end of the first sector."""
    code = bytes.fromhex("".join(line.split("#")[0] for line in code.splitlines()))
    return (code.ljust(510, b"\0") + b"\x55\xaa").ljust(1 << 20, b"\0")


def packed(name, memory, disk):
    """As PWNY's os/pack.py makes it"""
    table = b"PWNYDISK" + struct.pack("<Q16sIIII", 1, name, 0, memory, 2048, len(disk) // 512)
    return table.ljust(1 << 20, b"\0") + disk


def main():
    os.chdir(box.ROOT)
    why = box.missing()
    if why:
        print(f"skipped: {why}")
        return 0
    subprocess.run(["make", "--quiet", "kernel", "userspace"], check=True, stderr=subprocess.DEVNULL)
    subprocess.run(["cargo", "build", "--quiet", "--release", "--locked", "--offline"], check=True,
                   cwd="crates/invis-box")
    failures = 0

    def check(name, good=True, output=""):
        nonlocal failures
        failures += not good
        print("ok  " if good else "FAIL", name, "" if good else output, flush=True)

    with tempfile.TemporaryDirectory() as directory:
        program = f"{directory}/shades.i"
        libraries = sorted(f"userspace/lib/{file}" for file in os.listdir("userspace/lib") if file.endswith(".i"))
        subprocess.run(["target/debug/invis-ld", "--base", "0x1_0000", "tests/box/shades.i", "--library",
                        *libraries, "-o", program], check=True)
        disks = [box.disk_with_accounts(directory, f"/test/shades={program}")]
        for name, content in [("tries", sector(TRIES)), ("speaks", packed(b"small", 32, sector(SPEAKS)))]:
            with open(f"{directory}/{name}", "wb") as file:
                file.write(content)
            disks.append(f"{directory}/{name}")
        machine = box.Box(directory, disks[:2] + (sys.argv[1:2] or disks[2:]), "2G")
        try:
            machine.sign_in()
            machine.run("/sbin/module load vessel")
            output = machine.run("/test/shades")
            said, _, speed = output.partition("nanoseconds for each stop: ")
            check("two guests stop for the right reasons", said == EXPECTED, output)
            print("     one stop takes", speed.strip(), "ns")
            if sys.argv[1:]:
                machine.type(f"possess {sys.argv[2]}")
                machine.wait(sys.argv[3], 40)
                check(f"{sys.argv[2]} starts")
                return failures > 0
            machine.type("possess small")
            machine.wait(r"\[small\] a guest speaks\n")
            check("a guest starts from its disk, and its serial port is heard")
            machine.type("show small")
            machine.wait(r"\[1;1H\S*a guest speaks")
            check("its screen is shown")
            machine.type("a", end="")
            machine.wait(r"\[small\] >\n")
            machine.wait(r"small turned itself off, at \w+\npossess> ")
            check("it gets the keys, and can turn itself off")
            machine.type("start small")
            machine.wait(r"\[small\] a guest speaks\n")
            machine.type("show small")
            machine.wait(r"\[1;1H\S*a guest speaks")
            machine.tell("sendkey alt-f1")
            machine.wait("possess> ")
            check("Alt+F1 leads back")
            machine.tell("sendkey ctrl-c")
            machine.wait(r"\n[$#] ")
            check("the console has the keyboard again after possess is killed", machine.run("echo here") == "here\n")
            machine.type("possess small")
            machine.wait(r"\[small\] a guest speaks\n")
            machine.type("leave")
            machine.wait(r"\n[$#] ")
            check("and nothing stays of its guests")
        except TimeoutError as error:
            check("the rest", False, error)
        finally:
            machine.close()
    return failures > 0


if __name__ == "__main__":
    sys.exit(main())
