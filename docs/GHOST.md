# VirtualBox, a ghostly desktop, and more Veil

> **Approved 2026-12-16** with the recommended decisions (Q32). Parts 1 and 2 are built. Part 3 is written and being tried out; part 4 is not begun. HTTPS (Q31, part 3)
> comes after them.

## Where we were

**VirtualBox:** 7.2.16 was installed, but InvisOS had no way to start in it: the VM was a Linux program.

**Veil:** no, not everything is written in it.

| Part | Assembly (`.iasm`) | Veil | Rust |
| --- | --- | --- | --- |
| Kernel, drivers, modules | 14,688 lines | 0 | |
| Programs and library | 12,260 lines | about 3,200 lines | |
| VM, assembler, linker, debugger | | | 3,918 lines |

The programs in Veil are `manifest` (the compiler), `conjure`, `rebuild`, `veil`, `unveil`, `wc`, `head` and `cmp`.
The line counts include generated files, except `calls.veil`.

**Measured for this plan:**

- The VM's core, without Linux, links into an 11 KB program with the Rust and `ld` that are
  installed.
- The VM runs about 24 million simple instructions a second. One full screen of 1024 × 768 is 786,432 pixels, so at
  10 instructions a pixel it would take a third of a second. Invisible code therefore can't
  draw every pixel itself: the machine needs a display device that fills, copies and blends.

## Decisions

| | Recommended | Instead |
| --- | --- | --- |
| **A. How does it boot?** | Directly, without Linux: the Rust VM gets a second host that drives VirtualBox's hardware | A minimal Linux that starts the VM. Less work, but what boots is Linux, and the desktop would need a second display path |
| **B. When does old code move to Veil?** | Everything new is in Veil from now on; old code moves after the desktop, a piece at a time | First move everything, then the desktop. That is about 27,000 lines before anything new can be seen |
| **C. Where does the desktop run?** | In VirtualBox. On Linux the VM only saves the screen as a picture, for tests | Also in a window on Linux, which needs an outside Rust library |

Decision A brings part of Phase 5 forward. The boot code and drivers will be replaced when the VM itself is
rewritten (stages 3 and 4), but the disk layout, the display device and everything in InvisOS stay.

## Part 1: boot in VirtualBox (done)

A new crate, `crates/invis-box`: the same VM core with another host beside the Linux one. It has no dependencies.

1. **Boot code.** The BIOS loads a boot sector, which loads the VM and `kernel.i`, switches to 64-bit mode and starts the
   VM. This is the "tiny visible bootstrap loader" of `PLAN.md` section 11.
2. **Screen and keyboard.** The 80 × 25 text screen, with the escape sequences our programs use, and a PS/2 keyboard
   with a US layout. A copy of the console goes to the serial port, for tests.
3. **Disk.** The IDE controller. Each write is flushed before its interrupt, so the promise of Q25 still holds.
4. **Time and chance.** The processor's clock, the battery clock and its random number instruction. Without that
   instruction, reading random numbers fails; it never returns guessable ones.
5. **Network.** VirtualBox's default Intel card. InvisOS already asks for an address by DHCP, which VirtualBox answers.
6. **Idle and off.** The processor sleeps while InvisOS waits, `halt` turns the machine off and `reboot` restarts it.

There are two disks: a small one with the VM and kernel, made again by each build, and `images/invisos.img`, the same
disk that `make run` uses, so accounts and files are kept. VirtualBox uses that file through a small
description file, `invisos.img.vmdk`. The two must never run at once, and the scripts check that.

`make virtualbox` builds the disks, creates a machine called `InvisOS` if there is none, and starts it. It never touches
the other machines in VirtualBox.

**Done when:** `scripts/virtualbox_test.py` boots it without a window, types a login and some commands, gets an address,
restarts, and finds its files again; and `fsck` and `check_disk.py` find no errors.

## Part 2: a faster machine, and a display (done)

1. **Speed.** Remember decoded instructions instead of decoding them each time, and forget them when their memory
   changes. The aim was 100 million a second, and it is about that. Deterministic traces must stay the same.
2. **Memory.** 64 MiB instead of 16, since one full-screen picture takes 3 MiB.
3. **Display device.** `DMA_SETUP` gets a device that takes a list of drawing commands: fill, copy, blend, and
   draw a letter's shape in a colour. They work on the screen or on a window's memory, through the program's own page table, so a
   program can only draw from and to what it may use. No new opcodes are needed.
4. **Pointer.** Device registers for a PS/2 mouse, with an interrupt of its own.
5. **Kernel.** `/dev/screen`, for one program at a time. If that program ends or crashes, the text screen comes back.
6. **Terminals.** The console driver has one line editor, with one set of variables. It becomes one for each
   terminal, so that every terminal window has its own echo, editing and Ctrl-C. Opening `/dev/terminal` makes one.

**Done when:** every old test still passes, a test program's screen is the expected picture, pixel for pixel, and the same
program shows it in VirtualBox.

## Part 3: the desktop, `seance`

It is written in Veil, in user space. Programs draw into shared memory and talk to it through a mailbox, both of which
exist. Its look comes from the language: what matters is what can't be seen.

- **Fog.** A nearly black blue-violet background, with pale fog that drifts slowly.
- **Windows are apparitions.** They are translucent, fade in when opened and dissolve when closed. The one in
  use is nearly solid; the others fade until only a glowing outline and a title are left, and come back when the pointer nears them.
- **Dragging leaves an afterimage** that fades behind the window.
- **The pointer is a wisp** with a short tail.
- **The veil key.** One key makes every window vanish, and again brings them back.
- **Invisible files look invisible.** `.i` and `.veil` files are empty outlines, and the pointer reveals their name and text.
- **A calm mode** turns off the fog, tails and fading, for slow computers and for people whom motion bothers.

Only what changed is drawn again, and the fog moves about ten times a second.

It is built in this order, each step something to look at:

1. Background, pointer, and one window that can be moved
2. Our own 8 × 16 font, and window titles, focus, fading and closing
3. A terminal window with a shell
4. A login screen, and a strip at the bottom to start programs
5. Files, a clock, and `conjure` in a window
6. The effects that are left, then tuning

**Done when:** in VirtualBox one can log in with the mouse and keyboard, have two terminals and the file window open
at once, edit a Veil program, compile it and run it; and scripted input gives the expected pictures in `make test`.

## Part 4: the rest in Veil

| Step | What | What it needs |
| --- | --- | --- |
| 1 | Small programs: `cat`, `ls`, `cp`, `echo`... | Nothing new |
| 2 | `login`, `su`, `passwd` and the password code | `veiled` values, which were made for this |
| 3 | The shell, `fsck`, `net`, `get`, and the library | Nothing new that is known |
| 4 | `asm` and `ld` | A comparison of their speed, as they build everything |
| 5 | Drivers, then the kernel | Veil must learn to use kernel opcodes, to place its data for the kernel, to stop with a panic, and to make object files for modules |

Each piece must pass its present tests unchanged before its `.iasm` is removed. A few hundred lines
stay in assembly, since no language can say them: program start, entering the kernel, switching between programs, and the
system call itself. They are invisible too, as `.i`.

**Steps 1 to 4 are done.** For the library, Veil learned `grave`, which makes a file a module (`docs/LANGUAGE.md`). The new `asm` takes
1.5 times as long as the one in assembly, and `ld` 1.3 times, for the same bytes.

**Step 5 is done.** A `grave` without an address is for the kernel, whose data is in its image, and `beyond NAME is "..."` is an
instruction that Veil has no word for. About 400 lines of assembly are left in `kernel/`. The kernel has 8,700 lines where it had
15,700, its image is 1.4 times as big, and it compiles itself. The same work takes about as long as before: copying and comparing
files 6% longer, and `ping` to the machine itself 1.5 times as long.

The VM stays in Rust until stages 3 and 4 of Phase 5, where it is rewritten in Veil and translated to machine code. Only then is
everything invisible.

## Order and risks

Part 1, part 2, part 3, part 4, then HTTPS. Each part is committed with its tests and manual chapters.

| Risk | What we do |
| --- | --- |
| Boot code fails without a message | The serial port is the first thing that works, and each step writes a letter to it |
| The faster VM behaves differently | Compare its traces with the old one's on all system tests |
| Blending is too slow | Measure it at the start of part 2, before the desktop depends on it; a smaller screen is the way out |
| The desktop is only tried in VirtualBox | The picture tests run on Linux, and the drawing code is in the shared core |
| It only works in VirtualBox | That is the aim for now. Real computers differ in disk, keyboard and network hardware |
