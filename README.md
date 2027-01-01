# InvisOS

InvisOS is a planned operating system written in a programming language you can't
see. Its source code uses only three zero-width Unicode characters, so every source
file looks empty.

> **Status: early development.** The assembler, linker, debugger and VM work, and an
> invisible kernel boots from a disk to an invisible shell, with files, pipes, signals and
> the usual small utilities. Phase 4 has begun: there are users, with passwords and file
> permissions, InvisOS can rebuild its own programs from source with its own assembler
> and linker, programs can use threads, shared memory and mailboxes, drivers can be
> loaded while the system runs, and it is on the internet after `make run`. Programs can be
> written in Veil, a language of its own whose source is invisible too, with a compiler written in Veil. The
> kernel and all the programs are in it.
> This README describes the goal and says where things stand today.

**Full documentation:** [`MANUAL/InvisOS_Manual.pdf`](MANUAL/InvisOS_Manual.pdf) explains the
whole project: the language, the tools, how to develop it, the plans and the decisions behind
them. It is updated with every major change.

## Contents

- [The goal](#the-goal)
- [How the language works](#how-the-language-works)
- [How the system fits together](#how-the-system-fits-together)
- [Getting started](#getting-started)
- [Repository layout](#repository-layout)
- [Roadmap](#roadmap)
- [Working with invisible files](#working-with-invisible-files)
- [Running it in VirtualBox](#running-it-in-virtualbox)
- [Contributing](#contributing)
- [FAQ](#faq)

## The goal

A small Unix-like system, roughly comparable to early Minix, with:

- multitasking, processes and threads
- virtual memory with separate kernel and user modes
- a hierarchical file system (InvisFS)
- device drivers and basic networking
- a multi-user shell and the usual utilities, such as `ls`, `grep`, `find`, `tar` and `man`

In the end **all of its code will be invisible**, including the assembler, linker,
debugger, compiler and the virtual machine itself. Rust is only used to get started.

## How the language works

There are three characters, each standing for a digit from 0 to 2:

| Symbol | Digit | Code point | Unicode name |
| --- | --- | --- | --- |
| `<` | 0 | U+200B | ZERO WIDTH SPACE |
| `v` | 1 | U+200C | ZERO WIDTH NON-JOINER |
| `>` | 2 | U+200D | ZERO WIDTH JOINER |

The symbols are only a readable way to write them down. Code is read in groups of
four characters. A group is a base-3 number from 0 (`<<<<`) to 80 (`>>>>`):

- **Opcodes 0–79** take one group. These are the common instructions.
- **Opcodes 80–159** take two: `>>>>`, which means "look at the next group too", and
  then a group holding the opcode minus 80.

That gives **160 opcodes**. `>>>> >>>>` is reserved, so 80 more can be added later.

For example, opcode 50 is `v>v>`, and opcode 100 is `>>>> <><>`:

```
v>v>:       1 × 27 + 2 × 9 + 1 × 3 + 2 = 50
>>>> <><>:  80 + (0 × 27 + 2 × 9 + 0 × 3 + 2) = 100
```

Each character takes 3 bytes in UTF-8, so a group takes 12 bytes in a file.

The opcodes are grouped by purpose:

| Opcodes | Category |
| --- | --- |
| 0–27 | Data movement and stack |
| 28–59 | Arithmetic and logic |
| 60–79 | Control flow |
| 80–91 | Conditional moves and atomics |
| 92–103 | Memory management and protection |
| 104–115 | Process and scheduling |
| 116–129 | I/O and devices |
| 130–143 | System and privileged |
| 144–159 | Floating point |

[`opcodes.yaml`](opcodes.yaml) has the full table: 145 opcodes are
assigned and 15 are free. [`docs/ISA.md`](docs/ISA.md) covers numbers, strings, registers and the
assembly language.

## How the system fits together

Ordinary processors can't run the language, so InvisOS runs on its own virtual
machine (VM):

```
  Shell, utilities, applications     invisible
  Kernel and drivers                 invisible
  ------------------------------------------------------------
  InvisOS VM                         Rust at first, invisible later
  ------------------------------------------------------------
  Linux, or directly on a PC
```

The VM is a 64-bit machine with 32 general-purpose registers, a 48-bit address space,
4 KiB pages, kernel and user modes, a timer, a console, up to four disks and a network
card. It has a screen that programs can draw on, and a mouse, and a desktop that is new and still being tried out.

Nobody can type invisible code by hand, so development goes through readable assembly:

```
  program.iasm  --assembler-->  program.i  --linker-->  bootable image  -->  VM
   (readable)                    (invisible)
```

## Getting started

You need:

- Rust and Cargo 1.85 or later (setup was tested with 1.95)
- Python 3 with PyYAML
- git, GNU Make and Bash
- `passt`, if InvisOS should have a network; it starts without it too

```sh
git clone https://github.com/23x41/InvisOS.git
cd InvisOS
make check
```

| Command | What it does |
| --- | --- |
| `make check` | Checks the tools, validates `opcodes.yaml` and checks that the crates compile |
| `make test` | Runs the unit tests, golden-file tests, acceptance programs and the manual check |
| `make invis` | Regenerates every `.i` file from its `.iasm` or `.veil` |
| `make kernel` | Links the kernel into `build/kernel.i` |
| `make userspace` | Links the shell and utilities into `build/root` |
| `make run` | Boots InvisOS to the shell, from a disk image it makes the first time. Ctrl-] stops it |
| `make reliquary` | Publishes what is in `packages/`: packs it and signs the list, with the owner's key |
| `make rebirth ABOUT="..."` | Makes a release that InvisOS in VirtualBox can renew itself with, signed with the same key |
| `make trust` | Renews the list of authorities for HTTPS, from Debian's package `ca-certificates` |
| `make manual` | Rebuilds the manual PDF from `docs/manual/` |
| `make hooks` | Turns on the pre-commit hook, once per clone |
| `make build` | Builds the crates |
| `make clean` | Removes build output |

To boot InvisOS and try its shell. The first time, it asks for a password for root and for a
first user:

```sh
make run
```

```text
login: ann
Password:
$ echo one two three > note
$ wc < note
1 3 14
$ ls -l
-rw-r--r-- 1 ann ann 14 note
```

To run the invisible Hello World, without the kernel:

```sh
target/debug/invis-vm tests/acceptance/hello.i
```

## Repository layout

| Path | Contents |
| --- | --- |
| [`MANUAL/InvisOS_Manual.pdf`](MANUAL/InvisOS_Manual.pdf) | The manual, built from `docs/manual/` |
| [`docs/PLAN.md`](docs/PLAN.md) | The full plan and source of truth |
| [`docs/ROADMAP.md`](docs/ROADMAP.md) | Each phase as a checklist, with its acceptance tests |
| [`docs/OPEN_QUESTIONS.md`](docs/OPEN_QUESTIONS.md) | Undecided design points, with recommendations |
| [`CLAUDE.md`](CLAUDE.md) | Instructions and rules for AI coding agents |
| [`opcodes.yaml`](opcodes.yaml) | The alphabet, opcode categories and opcode table |
| [`syscalls.yaml`](syscalls.yaml) | System calls, errors and signals |
| [`docs/GHOST.md`](docs/GHOST.md) | The plan for VirtualBox, the desktop, and more Veil |
| [`docs/HTTPS.md`](docs/HTTPS.md) | The design for HTTPS |
| [`docs/MEDIUM.md`](docs/MEDIUM.md) | The design for a web browser, `medium`, which is being built |
| [`docs/LANGUAGE.md`](docs/LANGUAGE.md) | Veil, the language of the compiler |
| [`docs/ISA.md`](docs/ISA.md) | Encoding, flags, devices, assembly syntax and file formats |
| `crates/invis-isa` | Instruction set shared by the VM and assembler |
| `crates/invis-vm` | Virtual machine, and its Linux host |
| `crates/invis-box` | The same machine without Linux, for VirtualBox |
| `crates/invis-asm` | Assembler and disassembler |
| `crates/invis-ld` | Linker |
| `crates/invis-dbg` | Debugger |
| `kernel/` | Kernel source |
| `drivers/` | Device drivers linked into the kernel: the console and the disk |
| `modules/` | Drivers that InvisOS loads while it runs |
| `userspace/` | Init, the shell, utilities and their library |
| `include/` | `syscalls.inc`, generated from `syscalls.yaml`, and the file system's layout |
| `tests/golden/` | Assembler input with its exact expected output |
| `tests/debugger/` | Debugger sessions with their expected output |
| `tests/acceptance/` | Test programs for each phase |
| `tests/system/` | User programs run under the kernel |
| `tests/session/` | Typed shell sessions with their expected screens |
| `tests/disk/` | Sessions that boot several times from one disk |
| `images/` | Your disk image, not stored in git |
| `scripts/` | Scripts behind the `make` commands |

## Roadmap

| Phase | What gets built | Planned time | Status |
| --- | --- | --- | --- |
| Setup | Repository, documents and stubs | – | Done |
| 0 | Opcode table, VM, assembler, Hello World | 2 weeks | Done |
| 1 | Virtual memory, processes, basic scheduler | 4 weeks | Done |
| 2 | System calls, console, shell | 4 weeks | Done |
| 3 | File system, disk driver, utilities | 6 weeks | Done |
| 4 | Networking, modules, users, compiler | Ongoing | In progress: the desktop is being tried out |
| 5 | Everything rewritten in the invisible language | Not estimated | Not started |

### Phase 5: removing Rust

Nothing can run invisible code until a VM exists, so Rust starts the chain and is
then replaced:

1. The Rust VM and tools bring up InvisOS.
2. The tools are rewritten in the invisible language.
3. The VM is rewritten too, and first runs on top of the Rust VM.
4. An invisible translator turns invisible programs into x86-64 machine code, so the
   new VM can run directly on a processor.
5. InvisOS rebuilds all of itself without Rust, twice, with identical results.

The finished VM is stored as a machine-code binary, because that is all a processor
can run. It is generated from invisible source, never written by hand.

## Working with invisible files

Invisible files are easy to damage without noticing:

- **Don't edit `.i` files by hand.** Change the `.iasm` or `.veil` file and run `make invis`.
- **A `.veil` file is source, and invisible.** `scripts/veil.py show FILE` prints it in readable form, and
  `scripts/veil.py hide READABLE FILE` puts it back.
- **Don't copy and paste invisible code.** Many apps remove or change these characters.
- **Don't run formatters on `.i` files.** The included `.editorconfig` and
  `.gitattributes` tell editors and git to leave them alone.
- **Never put the raw characters in readable files.** Write the symbols `<`, `v` and `>` or
  escapes such as `\u{200B}`, so that reviewers can see them.

To see what is in an invisible file, use `invis-dbg --reveal file.i`, which shows
each group as a number, symbols and escapes. To see its instructions, use
`invis-asm -d file.i`; to run it step by step, use `invis-dbg file.i`.

## Running it in VirtualBox

**Without building anything:** download `InvisOS.ova` from the [releases](https://github.com/23x41/InvisOS/releases), open it in
VirtualBox with File > Import Appliance, and start it. It asks for a root password, and the name and password of a first user.
It needs a PC with an Intel or AMD processor. `make ova` makes this file.

**From source:**

```sh
make virtualbox
```

This makes a VirtualBox machine called `InvisOS`, the first time, and starts it. There is no Linux in
it: the VM itself starts from the boot sector and has its own drivers for the screen, keyboard, disks, clock
and network card. It uses the same disk as `make run`, so your files are there too; only one
of the two can run at a time. Type `halt` as root to turn it off.

There InvisOS can also renew itself: as root, `rebirth begin` fetches a new version and `halt -r` puts it in. If the new one doesn't
start, the old one comes back by itself, and `rebirth undo` brings it back at any time after that.

The screen has 1600 × 900 pixels. `INVISOS_SCREEN=1920x1080x2 make virtualbox` gives another size, here with letters twice as
large. To scroll with the mouse wheel, click in the window first; the right Ctrl key lets the mouse go again. Shift with
Page Up and Page Down scrolls too.

A desktop, `seance`, is being tried out: see [`docs/GHOST.md`](docs/GHOST.md). It has a news reader, `tidings`, a mail reader, `raven`, a chat, `coven`, and a web browser of our own, `medium`, for reading: see [`docs/MEDIUM.md`](docs/MEDIUM.md).

## Contributing

1. Read [`docs/PLAN.md`](docs/PLAN.md), then [`docs/OPEN_QUESTIONS.md`](docs/OPEN_QUESTIONS.md).
2. Work through [`docs/ROADMAP.md`](docs/ROADMAP.md) in order. Tick a box only when the
   work is finished and its test passes.
3. Define opcodes only in `opcodes.yaml`. The VM and assembler both derive from it.
4. Keep the Rust code small and free of dependencies, because it will all be rewritten.
5. Keep the VM's core separate from screen, keyboard, disk and clock code.
6. Run `make hooks` once. The hook stops commits whose `.iasm` or `.veil` and `.i` files don't match,
   and `git diff` shows `.veil` files in readable form.
7. With every major change, update the chapters in `docs/manual/` and run `make manual`. This
   needs the Python packages Markdown and WeasyPrint.
8. Run `make check` and `make test` before committing.

AI agents should start with [`CLAUDE.md`](CLAUDE.md).

## FAQ

**Is the code encrypted or hidden for security?**
No. Anyone can decode it with the table above. It is an esoteric language, not protection.

**Will it be fast?**
Not very. The VM interprets every instruction, about 100 million a second, and correctness comes before speed.

**Why are some files readable?**
Documentation, repository settings and the opcode table will stay readable. The Rust
code is temporary. Programs in Veil have no readable
source at all. What happens to `.iasm` files in the end is open question 14.

**What license is it under?**
MIT. See [`LICENSE`](LICENSE).
