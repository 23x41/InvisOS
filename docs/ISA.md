# Instruction set and assembly

How invisible programs are encoded and run today. Opcode numbers and operands are in
`opcodes.yaml`; the decisions behind this are in `PLAN.md` section 16 and
`OPEN_QUESTIONS.md` Q1-Q7, Q9, Q13, Q16-Q20 and Q24-Q26.

## Encoding

- **Group:** four characters, a base-3 number 0-80. The digits 0, 1 and 2 are written
  `<`, `v` and `>` here and in the debugger. A file holds whole groups. Other characters
  are ignored.
- **Opcode:** one group for 0-79, or `>>>>` and then the opcode minus 80.
- **Register:** one group, 0-31.
- **Number:** base-27 digits, one group each (0-26), most significant first, then `>>>>`.
  At most 14 digits and 64 bits. No digits means 0. Negative numbers are stored as
  their 64-bit two's complement.
- **Label:** a number padded to exactly 11 digits, at most 48 bits.
- **String:** its length in bytes as a number, then two groups per byte:
  high × 27 + low.

## Running

- `invis-vm PROGRAM.i [[NAME=]MODULE...]` loads a plain program at address 0, or a linked
  image at its base, and starts it in kernel mode with no page table. Further files are
  boot modules, each with the name before `=` if there is one: see Boot below.
- `--disk IMAGE` attaches a disk, up to four times: disk 0, disk 1 and so on. The image is
  a file of whole 4096-byte blocks, and what the machine writes goes straight into it.
  The VM locks it, so that no second one can use it at the same time.
- `--stop-after-writes N` is for tests: the VM stops dead once N blocks have been written,
  as if the power failed, with exit status 75.
- Memory is 256 MiB. Machines older than 2027 have 64, and the kernel must start there too: it asks how much there is. The stack starts at the top and grows down, 8 bytes per push.
- Loads and stores are little-endian and need no alignment. In memory, program text is
  still groups, so read a string byte as `high * 27 + low`.
- `HALT` ends the VM with the register's value as its exit status (255 if larger).
- A trap that no handler takes, including `BREAK`, stops the VM with a message and exit
  status 70. So do `PANIC`, with its message, and `WAIT_IRQ` when no interrupt can come.
- Unassigned opcodes trap as illegal.
- `--deterministic` makes every instruction take exactly 100 ns of machine time, so a run
  depends only on its input. Without it the clock is the host's. In deterministic mode,
  console input is offered a line at a time, and only while the machine waits in
  `WAIT_IRQ` with no timer set: as if it were typed whenever the system has nothing else
  to do. Without it, input comes as it arrives. `--trace FILE` writes a line, with the
  time, each time a user program enters the kernel and each time one starts or resumes.
  Two deterministic runs of the same files and input give the same trace.
- `--screen WIDTHxHEIGHT` gives the machine a display that nobody sees. With `--deterministic`, `--script FILE` types, moves
  the pointer and takes pictures of the screen at fixed times; `crates/invis-vm/src/script.rs` lists what a script can
  say. The pictures go into `--pictures DIRECTORY`.
- At a terminal the VM turns off the terminal's own line editing, echo and Ctrl-C, so
  that every key reaches the console; it puts them back at the end. Ctrl-] stops the VM.

## Modes and memory

There are two modes: kernel (ring 0) and user (ring 3). Privileged opcodes trap in user
mode. Addresses are 48 bits; the upper 16 bits of a pointer must be zero (Q13).

| Address | Kernel mode | User mode |
| --- | --- | --- |
| `0x8000_0000_0000` + P | Physical address P, always: the kernel window (Q17) | Fault |
| Lower, no page table | Physical address, as in Phase 0 | Fault |
| Lower, with a page table | Through the page table | Through the page table, user pages only |

A fault is a trap with the address and the kind of access: read, write or execute.
Instruction fetch needs execute permission, and an access that crosses into a second page
needs permission on both.

## Page tables

Four levels of 512 eight-byte entries, each table one 4 KiB frame, named by its physical
address. Bits 47-39 of an address pick the top-level entry, then 38-30, 29-21 and 20-12.
An entry holds a physical frame address in bits 12-47 and these bits:

| Bit | Meaning |
| --- | --- |
| 0 | Present |
| 1 | Write |
| 2 | Execute |
| 3 | User |
| 9-11 | The kernel's own; the VM keeps them and ignores them |

Upper levels need only the present bit; permissions are checked on the last level. A
present page can always be read. The VM remembers translations, and decoded instructions too, but
forgets each as soon as the memory it came from changes. So the `FLUSH_TLB` opcodes do nothing, but
a kernel must still use them after changing a mapping.

## Traps and interrupts

When a user program traps and a handler is set for the cause (`SET_TRAP_HANDLER`), or when
an interrupt with a handler (`SET_IRQ_HANDLER`) is pending while a user program runs with
interrupts enabled (`IRQ_ENABLE`), the VM does this (Q16):

1. It saves r0-r31, `sp`, `pc`, flags, the ring and the page table in the context block
   named by control register 0. `pc` is the instruction at fault, or the next one for
   `SYSCALL`, `YIELD` and interrupts.
2. It switches to kernel mode and sets `sp` to control register 1.
3. It sets control register 2 to the cause, and for a memory fault sets 3 and 4 to the
   address and the access.
4. It continues at the handler.

A trap in kernel mode, or one with no handler, stops the machine (Q18). Interrupts are never
delivered in kernel mode; they stay pending until a user program runs. The kernel goes
back to a program with `CONTEXT_RESTORE`.

| Cause | Trap |
| --- | --- |
| 0 | Illegal instruction |
| 1 | Division by zero |
| 2 | `BREAK` |
| 3 | Memory fault |
| 4 | Privileged instruction in user mode |
| 5 | No such device register |
| 6 | Not implemented |
| 7 | `SYSCALL` |
| 16 + N | Interrupt N. Interrupt 0 is the timer, and `YIELD` enters as if it had fired. Interrupt 1 is console input, interrupt 2 a disk that is done, interrupt 3 the network card, and interrupt 4 the pointer |

## Control registers

For `GET_CONTROL` and `SET_CONTROL`. Any other number is an illegal instruction.

| Number | Holds |
| --- | --- |
| 0 | Kernel address of the current context block. `CONTEXT_RESTORE` sets it |
| 1 | The kernel's stack pointer after a trap or interrupt |
| 2 | The cause of the last entry into the kernel |
| 3 | The address of the last memory fault |
| 4 | Its access: 0 read, 1 write, 2 execute; 3 for a drawing command that makes no sense |
| 5 | Physical address of the current page table; 0 = none. `SET_PAGE_TABLE` sets it |
| 6 | Pending interrupts, one bit each. `INTERRUPT_ACK` clears one |
| 7 | The disks: 0 nothing done yet, 1 busy, 2 the last transfer is done, 3 it failed |
| 8 | How many bytes of the last list of drawing commands were done |

## Context blocks

A program's state while it isn't running: 336 bytes of 8-byte fields, at a kernel address.

| Offset | Field |
| --- | --- |
| 0 | r0-r31 |
| 256 | `sp` |
| 264 | `pc` |
| 272 | Flags |
| 280 | Ring: 0 or 3 |
| 288 | Physical address of the page table |
| 296 | Id, set by the kernel |
| 304 | Priority |
| 312 | Pending signals, one bit each |
| 320 | 1 once ended |
| 328 | Exit status |

## The clock and the timer

`CLOCK_READ` gives nanoseconds since the start. `TIMER_SET` makes interrupt 0 pending once,
that many nanoseconds later; 0 turns it off. `WAIT_IRQ` waits until an interrupt is
pending: console input, a disk, or the timer.

## Disks

A disk is a row of 4096-byte blocks, numbered from 0. `READ_BLOCK` and `WRITE_BLOCK` name a
disk, a block and a kernel address, and start moving that block; the program goes on at
once. They set the zero flag if the transfer started, and clear it if one is already under
way, on any disk, or there is no such block. When it is done, interrupt 2 becomes pending
and control register 7 says how it went. In deterministic mode that takes exactly 100 µs;
otherwise it is done at once. Don't touch the memory until then. A block written is in the
image file before the interrupt comes.

## The network card

`invis-vm --net SOCKET` gives the machine an Ethernet card. The cable is a Unix socket that
carries each frame after its length, 4 bytes with the highest first, as QEMU does. The VM connects to SOCKET
if something listens there, and otherwise listens itself until another VM connects, so two VMs
with the same SOCKET are joined. If the one that listens ends, restart the other one too. `--net` and `--deterministic` exclude each other.

A frame has 14 to 1514 bytes and no checksum. `DMA_SETUP device, address, length` moves one
at once, between the card and a kernel address, and sets the zero flag if it worked:

| Device | What happens |
| --- | --- |
| 1 | Sends the `length` bytes at `address` |
| 2 | Takes the frame that has waited longest, and puts at most `length` bytes of it at `address`. The rest is lost |

Device register 4 turns the card on and off; it is off at first and after a restart, and frames that come then are
lost. Any number above 1 is one more address whose frames the card takes, up to 15 of them, until it is turned off.
While it is on and a frame waits, interrupt 3 is pending. Device register 5 gives the
length of the frame that is next.

## The display and the pointer

The display shows the console's text, or, after a 1 was written to device register 7, what programs draw; it is black at first.
A pixel is 4 bytes: blue, green, red, and a fourth that says how solid it is, where that counts.

`DMA_SETUP 3, address, length` runs a list of drawing commands. The address is one of the *user program*, and so are
those in the commands: the display reaches all of them through the current page table with the rights of user
mode, so a program can only draw from and to its own memory. A command is 128 bytes, sixteen fields of 8 bytes:

| Offset | Field |
| --- | --- |
| 0 | What to do |
| 8, 16, 24 | The picture that changes: its address, width and height. Address 0 is the screen, whose size the display knows |
| 32, 40, 48, 56 | Where in it: from the left, from the top, width, height. What lies outside the picture is left out |
| 64, 72, 80 | The picture to take from, in the same way |
| 88, 96 | Where in that one to begin, from the left and the top. It repeats in all directions. For 7: the address of the triangles, and how many, 1 to 4096 |
| 104 | A colour, as a pixel |
| 112 | The strength, 0-255 |
| 120 | For 5 and 6: the part's width, plus its height times 2^32, each 1 to 4096. For 7: the address of the depths, or 0. Otherwise 0 |

| What | Each pixel is mixed with | By the amount |
| --- | --- | --- |
| 1 | The colour | The strength |
| 2 | The other picture's pixel | The strength |
| 3 | The other picture's pixel, with 255 as its fourth byte | Its fourth byte times the strength |
| 4 | The colour. The other picture is a *shape*, one byte for each pixel, and isn't the screen | The shape's byte times the strength |
| 5 | A pixel of a part of the other picture, made larger or smaller | The strength |
| 6 | The same, with 255 as its fourth byte | Its fourth byte times the strength |
| 7 | What [triangles](#triangles) show there | The strength |

For 5 and 6 the part begins at 88 and 96 and has the size at 120. It fills the place given by 32 to 56: pixel number *i* there, from the
left or the top, is taken from *begin* + ⌊(2*i* + 1) × *part* / (2 × *whole*)⌋. The part also repeats at the picture's edges. A picture can't be
stretched onto itself.

To mix is (old × (255 − amount) + new × amount) / 255 for each of the four bytes, and an amount of two factors
is their product / 255, all rounded to the nearest. Rows are done from the top, or from the bottom if
a picture is drawn over itself and what is taken lies above. Pictures are at most 4096 pixels wide and high.

### Triangles

Command 7 draws the triangles of a list, one after another, inside the place given by 32 to 56. The picture to take from is their texture, and
0 as its address means none; it can't be the picture that changes. The *depths* are 4 bytes for each pixel of the picture that changes, row by row: larger is nearer,
so fill them with 0 before a new view. The list, the texture, the depths and the picture that changes must not overlap.

A triangle is 152 bytes: three corners of six floating-point numbers, then a number for its colour.

| Offset in a corner | Field |
| --- | --- |
| 0, 8 | *x* and *y*, in pixels of the picture, −2^24 to 2^24 |
| 16 | *near*: 1 divided by how far away it is, with the nearest distance that a program uses as 1. Above 0, at most 1 |
| 24, 32 | *u* and *v*, the place in the texture, in its pixels, −2^24 to 2^24. It repeats in all directions |
| 40 | *Light*, 0 to 1 |

The colour counts if there is no texture. Its bit 32 says that the triangle only shows if its corners go round like a clock on the screen; the bits above must be 0. If a
number of any triangle is not in its range, the command makes no sense, and nothing of it is drawn.

These are the exact sums. *x* and *y* are cut down to sixteenths of a pixel: ⌊16*x*⌋. If the corners don't go round like a clock, the second and the third change places. A triangle
without an area shows nothing. A pixel belongs to it if its middle is inside, or exactly on a side that goes up, or on one that goes level to the right, so triangles that share a side never both
draw a pixel there. For *near*, *u* × *near*, *v* × *near* and *light*, with the values *a*, *b*, *c* at the corners, and *B* and *C* the way from the first corner to the others in
sixteenths, and *P* the way to the pixel's middle:

- right = ((*b* − *a*) × *C*y − (*c* − *a*) × *B*y) / (*B*x *C*y − *B*y *C*x), and down = ((*c* − *a*) × *B*x − (*b* − *a*) × *C*x) / the same
- the value is (*a* + *P*y × down) + *P*x × right, all in 64-bit floating point

The pixel's depth is ⌊value of *near* × 2^32⌋, at most 2^32 − 1. It is drawn if that is above 0 and above the depth that is there. Its place in the texture is ⌊(*u near*) × (1 / *near*)⌋ and
the same for *v*; if the texture's fourth byte is 0 there, nothing is drawn. Then the command's colour is mixed with the texture's pixel or the triangle's colour, by the amount
⌊*light* × 255 + 0.5⌋: so light 0 gives the command's colour, which is darkness or fog. The fourth byte becomes 255. The picture's pixel is mixed with that by the strength, and the depth replaces the old one.

The zero flag is set if all was done. If not, nothing of the command at fault was drawn, control register 8 says how many
bytes came before it, and registers 3 and 4 say what was wrong, as for a memory fault. So the kernel can put a
page there and go on.

`DMA_SETUP 4` does the same without the screen: a command that names address 0 is wrong. So the kernel can let any program draw
on its own pictures.

The **pointer** is a mouse. While it has something to say, interrupt 4 is pending, and each reading of device register 8 gives
one message: the buttons that are down in bits 0-2 (left, right, middle), bit 8 always 1, then how far it went to the right
(bits 16-31) and down (bits 32-47), and the steps of its wheel, down above 0 (bits 48-55), all with a sign.

## Keys that go down and up

The console gives typed characters. After a 1 was written to device register 8, register 8 also tells of keys, among what the pointer did:
bit 9 is set, bits 16-23 are the key's number, and bit 0 is 1 if it went down and 0 if it came up. The number is that of
the key's place on the keyboard, scan code set 1, plus 128 for keys that send `0xe0` first. A key that is held is told once. Its characters still
come from the console. Writing 0 to register 8, or anything to register 7, ends it.

## Sound

`DMA_SETUP 6, address, 4096` hands the sound card a block of 1024 pairs of samples, for the left ear and then the right one, signed
and 16 bits each. It plays 48,000 pairs a second, so a block lasts 21.3 ms. Up to 3 blocks wait; the zero flag is set if the card took this one.

Device register 10 is 0 if there is no card, and otherwise 1 plus the number of blocks it has room for. Writing 1 turns it on, 0 off, which forgets
what waits. While it is on and has room, interrupt 5 is pending. If nothing waits, it is silent.

`invis-vm` has a card with `--sound FILE`, and writes what it plays to that WAV file. `crates/invis-box` uses an AC'97 card.

## Guests

A *guest* is another operating system on a virtual PC of its own, beside InvisOS. Device register 9 says how many the host
can run at the same time, 0 if none; writing 0 to it ends them all. `DMA_SETUP 5, address, length` hands the host a
*block* of 64 numbers, 512 bytes, about one guest. As for drawing, the address is one of the *user program*, and so is the
buffer that the block names. The zero flag is set if it was done. If not, control registers 3 and 4 say why, as for a
memory fault or, with 3 as the access, a block that makes no sense.

The host has the processor and the memory of a guest, and nothing else: its timer, disks, keyboard, screen and BIOS are
made by the program that runs it. So `RUN` comes back whenever the guest wants something from outside.

| Offset | Field | |
| --- | --- | --- |
| 0 | What to do | See below |
| 8 | Guest | Its number, from 0 |
| 16, 24 | Buffer, count | Where bytes that belong to the block are, and how many: those that go to the host, and afterwards those that came back. The buffer always has 4096 bytes |
| 32 | Place | An address of the guest's memory |
| 40, 48, 56 | Width, height, row | For `SHOW` |
| 64-136 | What `RUN` says and is told | See below |
| 192-312 | Registers | `rax`, `rcx`, `rdx`, `rbx`, `rsp`, `rbp`, `rsi`, `rdi`, `r8` to `r15` |
| 320, 328 | `rip`, flags | |
| 336-360 | Where `es`, `cs`, `ss` and `ds` start | Whoever changes one also changes the register, as 16-bit mode has it |
| 368 | `cr0` | It can only be read |

| What | |
| --- | --- |
| 1 `MAKE` | A new guest with *place* bytes of memory, a multiple of 2 MiB from 32 MiB to 3 GiB, all zero, 16 MiB more for pixels at `0xe000_0000`, and 2 MiB at `0xf000_0000` for the registers of a device. Its processor is as a BIOS leaves it: 16-bit mode, at `0x7c00`, disk `0x80` in `dl`. The block gets its registers. For a guest that is there already only the processor starts anew. It fails if there is no memory for it |
| 2 `RUN` | Runs the guest with the registers in the block until something stops it, at most about a millisecond |
| 3 `READ`, 4 `WRITE` | *Count* bytes from or to *place*. They must all be there |
| 5 `END` | Ends the guest and frees its memory |
| 6 `SHOW` | Puts the picture at *place* in the middle of the screen, as a program with the screen could draw it: *width* times *height* pixels, and *row* bytes from one row to the next |
| 7 `KEYS` | *Value* 1: from now on the keyboard and the pointer are for guests, not for the console. 0: they are the console's again. 2: gives the codes that keys have sent since the last time, as the PC's keyboard sends them (set 1), in the buffer, and in *value* what the pointer did, as device register 8 |
| 8 `SAY` | Sends *count* bytes to the PC's first serial port, and only there |
| 9 `LETTERS` | The letters of the PC's font, 16 bytes each, the first at the top |

After `RUN`, field 64 says why it came back:

| Why | | More |
| --- | --- | --- |
| 1 | A millisecond is over | |
| 2 | The guest can take an interrupt now, which was *wanted* | |
| 3 | It reads a port | *Port*, *size* in bytes. The next `RUN` gives it *value* |
| 4 | It writes to a port | *Value* |
| 5 | It ran `vmmcall` in 16-bit mode, as the BIOS that the program puts there does | *Place*: where |
| 6 | It ran `hlt`, and sleeps until an interrupt comes | |
| 7 | It reached for memory that it doesn't have | *Place*: where |
| 8 | It crashed so badly that a PC would restart | |
| 9 | Something else, which can't be continued | *Value*: AMD's number for it |

| Offset | Field | |
| --- | --- | --- |
| 72, 80, 88 | Port, size, value | |
| 96 | Times | 0, or for `ins` and `outs` how many times *size* bytes. They are in the buffer then: after 4, and before the next `RUN` after 3 |
| 104 | Interrupt | Given: 256 plus the number of the interrupt that the guest gets now, or 0. Only if it is *open* |
| 112 | Wanted | Given: 1 to stop as soon as it can take an interrupt |
| 120 | Open | 1 if it can take an interrupt now |
| 128 | Now | Nanoseconds since the machine started, as `CLOCK_READ` |
| 136 | Stops | How often the guest has been stopped, also when the host dealt with it by itself |

The host deals with what belongs to the processor: `cpuid`, which doesn't mention what a guest can't have (virtual machines,
`xsave`, the local interrupt controller), the special registers, and instructions that aren't allowed. A guest can't reach
the memory of the host or of another guest, whatever the block says.

Only the host without Linux has guests, on a PC with an AMD processor. On Linux and in the debugger register 9 is 0.

## Boot

The loader places each boot module's bytes, unchanged, at a page boundary after the
program, followed by its name. Before them, at the next page boundary after the program, it
writes this table and puts its physical address in `r1`. Each field is 8 bytes:

| Offset | Field |
| --- | --- |
| 0 | Bytes of memory |
| 8 | First physical address after everything loaded, page aligned |
| 16 | Number of modules |
| 24 | For each module, 32 bytes: physical address and length of its text, then of its name. A module without a name has length 0 |

## Without Linux

`crates/invis-box` runs the same core on a PC as VirtualBox imitates it, started by its BIOS. The first IDE
disk is for that only, and `scripts/box_disk.py` makes it: the boot sector, the rest of the program, then
which kernel to start, and `kernel.i`. The boot sector has numbers at offset 432: in 4 bytes how many more sectors the program
has, then, in 2 bytes each, the screen's width and height, and how many times larger its letters are. The other three IDE disks are
InvisOS's disks 0, 1 and 2, and this one is disk 3.

### Updates

The boot disk has 16 MiB. `crates/invis-vm/src/starter.rs` decides what to start, for `invis-box` and for `invis-vm --boot IMAGE`,
which starts from such a disk on Linux, for tests. `/sbin/rebirth` is the other side.

| Block | Contents |
| --- | --- |
| 0 | The boot sector and its program, up to 508 KiB |
| 127 | The state: 8-byte fields, all in the first sector, so that a write changes all of them or none |
| 128, 1664 | Two places for kernels, 1536 blocks each |
| 3200 | The rescue program, up to 768 blocks: the `/sbin/rebirth` that got the update ready |

| Offset in block 127 | Field |
| --- | --- |
| 0 | `InvisBt1` |
| 8 | What the machine can do, 1 so far. `invis-box` writes it at each start. A release says what it needs |
| 16 | Which kernel to start: 0 or 1 |
| 24 | The job, see below |
| 32, 40 | The bytes of each kernel, 0 if there is none |
| 48 | The bytes of the rescue program |
| 56 | 1 if the other kernel and its files can come back |

| Job | At the start | Next |
| --- | --- | --- |
| 0 none | Starts the kernel. If the other one can come back, the key `u` within 1.5 seconds changes to it with job 4 | |
| 1 change | Starts the kernel with the rescue program as the boot module `/sbin/init`, which puts the new files in | 2 with the other kernel; 4 if a file can't be written |
| 2 trial | Writes job 3, then starts the kernel | |
| 3 trying | The trial began and never ended: takes the other kernel, with job 4 | `rebirth boot`, which init runs, writes 0 during the trial |
| 4 undo | Starts the kernel with the rescue program, which puts the old files back | 0 |

A trial also ends if the kernel traps, panics or halts, or after 5 minutes; then the machine restarts. Jobs 1 and 4 can be stopped
anywhere and begin again. InvisOS can read all of this disk, but writing fails for what lies before block 127 and for the place of the kernel that runs.

`rebirth begin` gets everything ready before it writes job 1. In `/lib/rebirth`, `list` is the last list, `here` the number of this release and what it is,
`plan` a line for each file that changes: its path, then for the new and the old one its mode plus 1 in decimal and its form. `new/N` and `old/N` are
those of line N, from 0. Forms: `b` its bytes, `g` its groups, a byte each, `z` and `y` those packed by zlib, and `-` no file.

The list of a release is text. Its first line is `seal` and the signature of the rest, as in `reliquary/list` (ECDSA on P-256 with SHA-256, 128 digits). Then come `InvisOS rebirth 1`,
`number N`, `machine N`, `about TEXT`, `kernel SUMS`, and for each file `file KIND FORM PATH SUMS`, where KIND is `program`, `plain` or `master` (runs as its owner) and FORM
is `groups` or `bytes`. `gone PATH` names a file that older releases had. SUMS are the size and SHA-256 in that form, then those of the packed file, whose name that hash is.
Lines with another first word are skipped.

| Physical address | Contents |
| --- | --- |
| `0x1000` | Page tables: the first 4 GiB, each address at itself |
| `0x7c00` | The program and its variables, below the BIOS's memory at `0x9f000` |
| `0x20_0000` | The stack, down from `0x30_0000` |
| `0x30_0000` | What the screen shows, then its lines |
| `0x40_0000` | The text of the kernel |
| `0x100_0000` | The machine's 256 MiB |
| `0x1100_0000` | What the virtual machine remembers to be fast: translations and decoded instructions |
| After it, from the next multiple of 2 MiB | The memory of guests, up to where the PC's ends below 4 GiB |

| Part | Hardware |
| --- | --- |
| Console output | VirtualBox's display, or the like one of QEMU, with the letters of the PC's font, 8 × 16 pixels; without that display, the text screen, 80 × 25. It knows the escape sequences `A B C D H J K m`, and keeps the lines that scroll off; characters without a width stay invisible, and others that aren't ASCII show as `?`. The first serial port, if there is one, gets a copy |
| Console input | A PS/2 keyboard with a US layout. It gives the bytes a terminal would. The wheel of a PS/2 mouse, and Shift with Page Up or Down, look back at older lines; InvisOS doesn't see that. A program that turned on `ESC [ ? 2004 h`, as `conjure` does, gets arrow and page keys instead |
| The display | The same one, in the same size. Without such a display there is none |
| The pointer | The PS/2 mouse, while a program draws |
| Disks | IDE. A write is flushed before its interrupt |
| Clock | The processor's cycle counter, measured against the PC's timer at the start |
| Device register 2 | The battery clock, which must hold UTC |
| Device register 3 | The processor's `RDRAND`. Without that, reading the register traps |
| Network card | Intel 82540EM. It takes every frame for several machines, as IPv6 needs them. Turning it on waits up to 6 seconds for the cable, as VirtualBox puts it in late |
| Guests | The virtual machines of AMD's processors (SVM), with nested page tables. Two at a time, if there is memory for them; each needs 20 MiB more than it is given. Without all that, device register 9 is 0 |

`HALT` with status 0 turns the PC off, and `REBOOT` restarts it. Any other end stays on the screen with its message. The
processor sleeps in `WAIT_IRQ`, and wakes a thousand times a second to look at its hardware. `--deterministic` and
traces exist on Linux only. `scripts/virtualbox.sh` has the settings of the machine.

## System calls

`syscalls.yaml` lists every system call, error and signal (Q12), and `make invis` turns it
into `include/syscalls.inc` for the kernel and programs. A program puts the number in `r0`
and the arguments in `r1`-`r6`, then runs `SYSCALL`. The result comes back in `r0`: 0 or
more on success, or minus a Unix errno value. Every other register is kept.

## Kernel opcodes

Each does one small step on memory that the kernel owns, and the kernel makes every
decision (Q7). Opcodes that can fail without trapping set the zero flag on success and
clear it on failure; only that flag changes.

- **Page tables** (`MAP_PAGE`, `UNMAP_PAGE`, `SET_PERMISSIONS`): the table is named by its
  physical address, so the kernel can change any program's memory. They take only user
  addresses. `MAP_PAGE` fails if an upper level is missing; the kernel adds it and tries
  again. Permissions are bits 1-3 and 9-11 of an entry; the present bit is set for you.
- **Frames** (`ALLOC_PHYS`, `FREE_PHYS frame, bitmap`): a bitmap at a kernel address, one bit
  per frame, 1 meaning in use. `ALLOC_PHYS` claims the lowest free frame below the count and
  returns its physical address. The VM keeps no list of its own.
- **`COPY_PAGE`, `ZERO_PAGE`**: 4096 bytes at kernel addresses, which need not be aligned.
- **Context blocks** (`SPAWN`, `CREATE_THREAD`, `EXIT`, `WAIT`, `SIGNAL`, `SET_PRIORITY`,
  `GET_PID`, `CONTEXT_SAVE`): only read or write a block. `SPAWN` clears the registers and
  sets `sp`, `pc`, ring 3 and the page table, with no signals, end or status; the kernel
  sets the id and priority. Choosing what runs next is the kernel's job, ending in
  `CONTEXT_RESTORE`, which loads a block, makes it the current one (control register 0)
  and continues there.
- **`SYSRET`**: returns to the program in the current block, at its saved `pc`, `sp`, flags
  and page table, keeping the registers as they are now.
- **`JMP_RING address, ring`**: jumps and changes ring, keeping everything else.
- **`LOAD_MODULE count, to, text, length`**: decodes invisible text to groups, as the
  loader does, and fails if a group is incomplete. It writes at most a twelfth of the
  length. The kernel checks the header and fills in addresses.
- **`CHECK_CAPABILITY result, set, n`**: bit n of the bitmap at `set`.
- **`LOG address, length`**: passes up to 256 bytes to the host, which prints them.
- **`PANIC address, length`**: stops the machine with that message.
- **`REBOOT`**: clears memory and boots the same kernel and modules again. The host does
  this, since it has the files; the debugger just stops.

## Flags

Bits: zero 1, carry 2, sign 4, overflow 8. After a subtraction, carry means borrow.

- `ADD` `ADDI` `SUB` `ADC` `SBB` `NEG` `CMP` `CMPI`: set all four.
- `INC` `DEC`: set all but carry.
- `AND` `OR` `XOR` `TEST`: set zero and sign, clear carry and overflow.
- `ATOMIC_CAS`: as `CMP` of the old value with the expected one, so zero means it
  swapped. The first register holds the expected value, then receives the old value.
- Kernel opcodes whose summary mentions the zero flag: as described there.
- `FCMP`: sets zero if equal, carry if less, and only overflow if either is not a number;
  sign is cleared. See Floating point.
- `SETFLAGS`: sets all four from the register. Everything else leaves them alone.

Shifts and rotates use the count modulo 64.

## Floating point

Codes 144-156. Numbers are IEEE 754 binary64, in the general registers, so they are loaded,
stored, pushed and moved like any other 64 bits; a float is written in assembly as its bits,
`LIT r1, 0x3ff8000000000000` for 1.5.

- Every result is rounded to the nearest, ties to even. There is no other rounding mode, no
  exception flags and no traps: dividing by zero gives an infinity, and what has no answer
  gives NaN. Tiny numbers are kept (subnormal), never flushed to zero.
- Every NaN that arithmetic makes is the same one, `0x7ff8000000000000`, so a program gives
  the same bits on every host. `FNEG` and `FABS` only change the sign bit, of a NaN too.
- `FMA r1, r2, r3, r4` is r2 × r3 + r4, rounded once. `FSQRT` of -0 is -0, of anything
  below zero NaN.
- `FCMP r1, r2` sets zero for equal and carry for r1 < r2 (-0 equals 0). If either is NaN only
  overflow is set, so `JZ`, `JC` and `JBE` don't jump, as `==`, `<` and `<=` are false then;
  `JNZ` does, as `!=` is true. For `>` and `>=`, compare the other way round and use `JC` or
  `JBE`; `JO` jumps if it was NaN. No other float instruction changes the flags.
- `INT_TO_F` takes a signed integer and rounds it. `F_TO_INT` drops the fraction; numbers
  beyond the range of a signed integer become its nearest end, and NaN becomes 0.
- `F32_TO_F` reads the low 32 bits as an IEEE 754 binary32 and ignores the rest; it is
  exact. `F_TO_F32` rounds to binary32 and leaves it in the low 32 bits, the others clear.
  A NaN becomes `0x7fc00000` or `0x7ff8000000000000`.
- Codes 157-159 are free.

The VM adds, subtracts, multiplies, divides and converts with the host's IEEE arithmetic
and does `FSQRT` and `FMA` with integers (`crates/invis-vm/src/float.rs`). Its tests compare
millions of cases with the host's own; `tests/acceptance/float` checks each instruction.

## Device registers

For `IN` and `OUT`. Any other register traps.

| Register | Read | Write |
| --- | --- | --- |
| 0 | Next console byte, waiting for one if need be; all ones at the end of input | Write the low byte to the console |
| 1 | Console status: 0 nothing waiting, 1 a byte, 2 the end of input | – |
| 2 | Seconds since 1970, from the host's clock | – |
| 3 | 64 random bits from the host | – |
| 4 | The network card's address as a number, 0 if there is no card | 1 turns the card on, 0 off, and a larger number is one more address for it |
| 5 | Length of the next frame that waits, 0 if none | – |
| 6 | The console's rows times 65536, plus its columns; 0 if unknown, as in deterministic mode | – |
| 7 | The screen's height times 65536, plus its width, in pixels; 0 if there is none | 1 shows what is drawn, 0 the console's text |
| 8 | What the pointer or a key did next, 0 if nothing | 1 tells of keys that go down and up, 0 doesn't |
| 9 | How many guests can run at the same time; 0 if none | 0 ends them all and gives the keyboard back to the console |
| 10 | The sound card: 1 plus how many blocks it has room for; 0 if there is none | 1 turns it on, 0 off |
| 16 + N | Number of blocks on disk N, 0-3; 0 if there is no such disk | – |

Interrupt 1 is raised while the console status is not 0, and stays pending until
`INTERRUPT_ACK`. Reading the end of input from register 0 takes it: the status goes back
to 0, and register 0 gives all ones from then on. In deterministic mode register 2 always
gives 2026-01-01, 00:00 UTC, and register 3 the same row of numbers in every run.

## InvisFS, the file system

`include/invisfs.inc` has these numbers for the kernel, `mkfs` and `fsck`. Every field is 8
bytes unless it says otherwise, and blocks have 4096 bytes.

| Blocks | Contents |
| --- | --- |
| 0 | The superblock |
| From 1 | The bitmap: a bit for each block, 1 if it is in use. Bits past the end of the disk are 1 |
| Next | The inode table, 32 inodes to a block |
| The rest | Files, directories and lists of extents |

The superblock holds, from offset 0: `InvisFS1` in ASCII, the number of blocks, the number of
inodes, and the first block of the bitmap, of the inode table and of the rest.

An inode is 128 bytes and describes one file. Inodes count from 1, and 1 is the root
directory.

| Offset | Field |
| --- | --- |
| 0 | Mode: the type, special bits and permissions, as on Unix; 0 if the inode is free |
| 8 | Links: how many directory entries name it, `.` and `..` included |
| 16 | User id, then group id, 4 bytes each |
| 24 | Size in bytes |
| 32 | Time its contents last changed, in seconds since 1970 |
| 40 | A block with more extents, or 0 |
| 48 | Five extents. A device node has its device's number here instead |

An *extent* is a run of neighbouring blocks: the first one, then how many, 8 bytes each. An
extent of 0 blocks ends the list. A block with more extents holds 255 of them, and the number
of the next such block, or 0, at offset 4080. A file may have blocks past its end, and their
contents mean nothing. A symbolic link is a file that holds the path it points to.

A directory is a file of whole blocks, each filled exactly by entries. An entry is the inode's
number (0 for an unused entry), the length of the entry and the length of the name, 4 bytes
each, then the name and a 0. Its length is a multiple of 8 and at least 24. `.` and `..` are
the first two entries of every directory. `getdents` gives programs the same form.

**The order of writes** (question 25). Every change is on the disk before the call returns. A
block is marked used before anything points to it, contents are written before the size that
covers them, a link is counted before its name exists, and nothing is freed while something
points to it. So a sudden stop can leave only: blocks marked used that aren't, inodes without
a name, link counts that are too high, and a directory that was being renamed with both its
names. `fsck -r` puts all of these right.

**A larger disk.** `enlarge` moves files to the new part of the disk, to make room for a larger
bitmap and inode table, and first makes a copy of the new blocks 0 to the last of the table, in blocks that the old
file system doesn't have. Then it writes a block 0 that holds, from offset 0: `InvisFSm`, the first block of that
copy, and how many blocks it has. Only then does it put the copy in its place, block 0 last. A disk with
`InvisFSm` can't be mounted; running `enlarge` again finishes it.

## Assembly (`.iasm`)

```
label:  LOAD8 r1, r2, 0     ; comment
```

Instructions are not case-sensitive; labels are. Operands follow the order in
`opcodes.yaml`. Numbers are decimal, `0x` hex or a character such as `'A'`, and may be
negative or contain `_`.

| Directive | Output |
| --- | --- |
| `.string "text"` | A string. Escapes: `\n \t \r \0 \\ \" \' \xNN \u{NNNN}` |
| `.num N` | A number |
| `.group N, ...` | Raw groups, 0-80 |
| `.zero N` | N groups of 0 |
| `.equ NAME, N` | Nothing; NAME stands for N wherever a number or address may go, from here on. `-NAME` is minus N |
| `.include "FILE"` | The lines of FILE, relative to this file. By convention FILE ends in `.inc` |

```sh
invis-asm program.iasm -o program.i
invis-asm -d program.i          # disassemble; data may show up as instructions
invis-vm program.i
```

Inside InvisOS, `asm program.iasm -o program.i` does the same, and `ld` is the linker
(`userspace/bin/asm.veil` and `ld.veil`). Both pairs must write the same bytes.

Programs can also be written in Veil (`docs/LANGUAGE.md`). `manifest program.veil -o program.iasm`, inside
InvisOS, turns that into this assembly. `.veil` files hold the three characters too, but text instead
of instructions; `LANGUAGE.md` has the encoding.

Constants and included files leave no trace in the `.i` file, so the disassembler shows
plain numbers.

## Debugging

```sh
invis-dbg [--input FILE] program.i [[NAME=]MODULE...]   # FILE is what the program reads
invis-dbg --reveal file.i          # every group as a number, symbols and escapes
```

| Command | Action |
| --- | --- |
| `s [N]` | Step one instruction, or N |
| `c` | Continue to a breakpoint, `BREAK`, trap or the end |
| `b [ADDR]`, `d ADDR` | Set or list breakpoints, delete one |
| `r` | Registers and flags |
| `m ADDR [N]` | N bytes of memory |
| `l [ADDR [N]]` | List N instructions, with their groups as symbols |
| `restart`, `h`, `q` | Start again, help, quit |

ADDR can be a number, `pc`, `sp` or a register. Memory is shown as the kernel sees it now,
so kernel addresses work. The debugger always runs in deterministic mode, and all of the
input file is waiting from the start. Breakpoints are
kept outside the program, so they never change its memory. Labels are not stored in `.i` files, so
the debugger shows addresses only. `--reveal` also works on damaged files and points
out characters that do not belong.

## Modules and linking

A file without `.global` or `.extern` is a plain program: it runs directly and cannot be
linked. A file with either one is a module, and assembles to an object file.

| Directive | Meaning |
| --- | --- |
| `.global NAME, ...` | Other modules may use these labels, which are defined here |
| `.extern NAME, ...` | These labels are defined in another module |

```sh
invis-ld main.i console.i -o program.i
invis-vm program.i
invis-ld --base 0x8000_0000_0000 kernel/*.i -o kernel.i   # the kernel
invis-ld --base 0x1_0000 program.i -o user.i              # a user program
invis-ld --base 0x1_0000 main.i --library lib/*.i -o main.i   # only what it needs of lib
```

The linker places modules in the order given from the base, which is 0 if not given,
and writes one image. It starts at the
label `start`, which exactly one module must make `.global`. Other labels stay private
to their module. A label operand written as a number is never moved.

## Object and image files

These are invisible text too. Each starts with a header:

1. group 0 (`<<<<`), which no working program starts with, since opcode 0 is unassigned
2. group 1 for an image or 2 for an object
3. number: groups in the body
4. number: checksum, 64-bit FNV-1a over the kind group and then each body group

The tools reject a file whose length or checksum is wrong.

**Image body:** the base, the address to start at, then the code. The VM loads only the
code, at its base. A base at or above `0x8000_0000_0000` is loaded through the kernel
window, so the kernel, linked there, lands at physical address 0.

**Object body:** four lists, each starting with its length as a number:

1. the code, with addresses counted from the start of the module
2. global labels: name (string), address
3. positions in the code of this module's own addresses, which the linker moves
4. positions of addresses in other modules, each followed by the label's name (string)

**Kernel modules** are object files that the kernel links itself when they are loaded
(`kernel/modules.veil`). It calls the global label `module_start`, and `module_stop`, if there
is one, before the module goes. The labels that a module can name with `.extern` are those in
`kernel/exports.iasm`.
