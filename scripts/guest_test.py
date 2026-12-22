#!/usr/bin/env python3
"""Guests: other systems on virtual PCs of their own, beside InvisOS (docs/ISA.md, "Guests").

It boots InvisOS in QEMU without Linux below it, and lets it run two small guests that are written here
in machine code: one that tries what a guest can do, with the test program tests/box/shades.veil,
and one that needs a whole PC, with possess. systems_test.py does it with real systems. This needs QEMU, and
KVM on a PC with an AMD processor; without them it only says so."""
import os
import re
import socket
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

# Sends five frames, of which the second to fourth can't be right; waits for one, and says what its type ends with;
# gives its card rings that make no sense; and starts the card anew.
CARD = """
                     # start:
fa                   # cli
31c0                 # xor ax,ax
8ed8                 # mov ds,ax
8ed0                 # mov ss,ax
bc0070               # mov sp,0x7000
0f0116687d           # lgdt [gdt_place]
0f20c0               # mov eax,cr0
0c01                 # or al,1
0f22c0               # mov cr0,eax
bb0800               # mov bx,8
8edb                 # mov ds,bx
24fe                 # and al,0xfe
0f22c0               # mov cr0,eax
31c0                 # xor ax,ax
8ed8                 # mov ds,ax
66bb000000f0         # mov ebx,0xf0000000
67668b8300540000     # mov eax,[dword ebx+0x5400]
66a30630             # mov [0x3006],eax
678b8304540000       # mov ax,[dword ebx+0x5404]
a30a30               # mov [0x300a],ax
66c7060030ffffffff   # mov dword [0x3000],0xffffffff
c7060430ffff         # mov word [0x3004],0xffff
c7060c3088b5         # mov word [0x300c],0xb588
be787d               # mov si,entries
bf0020               # mov di,0x2000
1e                   # push ds
07                   # pop es
b92800               # mov cx,40
f3a5                 # rep movsw
6766c7830038000000200000 # mov dword [dword ebx+0x3800],0x2000
6766c7830838000080000000 # mov dword [dword ebx+0x3808],128
6766c7831838000005000000 # mov dword [dword ebx+0x3818],5
6766c7830004000002000000 # mov dword [dword ebx+0x400],2
                     # sent:
676683bb1038000005   # cmp dword [dword ebx+0x3810],5
75f5                 # jne sent
b073                 # mov al,'s'
e8bd00               # call say
66c706002800400000   # mov dword [0x2800],0x4000
6766c7830028000000280000 # mov dword [dword ebx+0x2800],0x2800
6766c7830828000020000000 # mov dword [dword ebx+0x2808],32
6766c7831828000001000000 # mov dword [dword ebx+0x2818],1
6766c7830001000002800004 # mov dword [dword ebx+0x100],0x04008002
                     # got:
f6060c2801           # test byte [0x280c],1
74f9                 # jz got
a00d40               # mov al,[0x400d]
0430                 # add al,'0'
e87500               # call say
6766c78304380000ffffffff # mov dword [dword ebx+0x3804],0xffffffff
6766c7831838000002000000 # mov dword [dword ebx+0x3818],2
6766c78308280000ffffffff # mov dword [dword ebx+0x2808],0xffffffff
6766c7830428000000000080 # mov dword [dword ebx+0x2804],0x80000000
6766c78318280000f0ffffff # mov dword [dword ebx+0x2818],0xfffffff0
668b0e6c04           # mov ecx,[0x46c]
6683c104             # add ecx,4
fb                   # sti
                     # late:
f4                   # hlt
66390e6c04           # cmp [0x46c],ecx
72f8                 # jb late
6766c7830000000000000004 # mov dword [dword ebx],0x04000000
                     # reset:
6766f7830000000000000004 # test dword [dword ebx],0x04000000
75f2                 # jnz reset
b072                 # mov al,'r'
e80800               # call say
b00a                 # mov al,10
e80300               # call say
                     # end:
f4                   # hlt
ebfd                 # jmp end
                     # say:
baf803               # mov dx,0x3f8
ee                   # out dx,al
c3                   # ret
909090               # align 8
                     # gdt_place:
0f00                 # dw 15
687d0000             # dd gdt_place
0000                 # dw 0
ffff00000092cf00     # dq 0x00cf92000000ffff
                     # entries:
00300000000000003c00000b00000000 # dq 0x3000,0x0b00003c
00f0ffffffffffff3c00000b00000000 # dq 0xfffffffffffff000,0x0b00003c
00300000000000000000000b00000000 # dq 0x3000,0x0b000000
0030000000000000ffff000b00000000 # dq 0x3000,0x0b00ffff
00300000000000003c00000b00000000 # dq 0x3000,0x0b00003c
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


def packed(memory, **disks):
    """As PWNY's os/pack.py makes it, with one disk of 1 MiB for each guest"""
    table = b"PWNYDISK" + struct.pack("<Q", len(disks))
    for i, (name, disk) in enumerate(disks.items()):
        table += struct.pack("<16sIIII", name.encode(), 0, memory, 2048 * (i + 1), len(disk) // 512)
    return table.ljust(1 << 20, b"\0") + b"".join(disks.values())


class Cable:
    """The other end of the network cable of a machine."""

    def __init__(self, directory):
        self.ours, self.theirs = f"{directory}/cable-end", f"{directory}/cable"
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.socket.bind(self.ours)
        self.socket.setblocking(False)
        self.network = ["-netdev", f"dgram,id=cable,local.type=unix,local.path={self.theirs},"
                        f"remote.type=unix,remote.path={self.ours}", "-device", "e1000,netdev=cable"]

    def frames(self, kind):
        """Those of this type that have come since the last time"""
        found = []
        while True:
            try:
                frame = self.socket.recv(2048)
            except BlockingIOError:
                return found
            if frame[12:14] == kind:
                found.append(frame)

    def send(self, to, kind):
        self.socket.sendto((to + b"\x02\0\0\0\0\x09" + kind).ljust(60, b"\0"), self.theirs)


def main():
    os.chdir(box.ROOT)
    why = box.missing()
    if why:
        print(f"skipped: {why}")
        return 0
    box.build()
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
        for name, content in [("tries", sector(TRIES)), ("speaks", packed(32, small=sector(SPEAKS), card=sector(CARD)))]:
            with open(f"{directory}/{name}", "wb") as file:
                file.write(content)
            disks.append(f"{directory}/{name}")
        cable = Cable(directory)
        machine = box.Box(directory, disks, "2G", network=cable.network)
        try:
            machine.sign_in()
            machine.run("/sbin/module load vessel")
            output = machine.run("/test/shades")
            said, _, speed = output.partition("nanoseconds for each stop: ")
            check("two guests stop for the right reasons", said == EXPECTED, output)
            print("     one stop takes", speed.strip(), "ns")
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
            cable.frames(b"")
            machine.type("start card")
            machine.wait(r"\[card\] s")
            # The address of QEMU's card, with one other bit for the second guest
            card = bytes.fromhex("525400923456")
            sent = cable.frames(b"\x88\xb5")
            right = (b"\xff" * 6 + card + b"\x88\xb5").ljust(60, b"\0")
            check("a guest sends frames, and those that can't be right are left out", sent == [right] * 2, sent)
            cable.send(bytes.fromhex("525400000001"), b"\x88\x03")
            cable.send(card, b"\x88\x05")
            heard = machine.wait(r"r\n")
            check("it gets a frame that is for it, and rings that make no sense do no harm",
                  re.findall(r"\[card\] (\d)", heard) == ["5"] or "s5r" in heard, heard)
            machine.type("guests")
            listed = machine.wait(r"\npossess> ")
            check("both guests are still on", listed.count(": on, ") == 2, listed)
            machine.type("run id")
            check("a program of InvisOS runs beside them", "root" in machine.wait(r"\npossess> "))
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
