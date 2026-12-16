# How it fits together {#architecture}

## The layers

{{figure:layers|The system as planned. Everything but applications exists today.}}

Everything above the VM is loaded from invisible `.i` files. The VM's core (decoding,
executing, memory and traps) is kept apart from the code that talks to the screen and
keyboard. The core is a Rust `no_std` library: it doesn't use an operating system at all.
This is deliberate, because InvisOS must later boot without Linux underneath.

## From readable text to a running program

{{figure:pipeline|The two ways to make a program: a single file, or modules joined by the linker.}}

There are five kinds of file:

| File | What it is | Can the VM run it? |
| --- | --- | --- |
| `.iasm` | Readable assembly, the form people edit | No, assemble it first |
| `.veil` | Source in [Veil](#veil), which is invisible but is text. The compiler turns it into `.iasm` | No |
| Plain program, `.i` | Only instructions and data, starting at address 0 | Yes |
| Object, `.i` | One module with lists of labels for the linker | No, link it first |
| Image, `.i` | Linked modules, with a base, a start address and a checksum | Yes |

The last four are all invisible text. The assembler makes an object if the source has a
`.global` or `.extern` line, and a plain program otherwise.

## The crates

A crate is Rust's unit of code. There are six, and the shared knowledge is in one place:

| Crate | Kind | Uses | Job |
| --- | --- | --- | --- |
| `invis-isa` | `no_std` library | `opcodes.yaml` | Opcode table, encoding and decoding, file headers |
| `invis-vm` | `no_std` library and a program | `invis-isa` | The machine, and its Linux host |
| `invis-box` | Program without an operating system | `invis-isa`, `invis-vm` | The same machine started by a PC itself, with drivers for VirtualBox |
| `invis-asm` | Program | `invis-isa` | Assembler and disassembler |
| `invis-ld` | Program | `invis-isa` | Linker |
| `invis-dbg` | Program | `invis-isa`, `invis-vm` | Debugger and reveal |

Because the debugger runs the same VM library as `invis-vm`, a program behaves the same in
both. Because the assembler and VM share one decoder, they can't disagree on encoding.

## Why `opcodes.yaml` matters

The opcode table is written down exactly once. When Cargo builds `invis-isa`, its
`build.rs` reads `opcodes.yaml` and generates the Rust table, the alphabet, and a constant
for each opcode such as `op::ADD`. The assembler, disassembler, VM and debugger all use
those. So adding a line to the YAML file is enough for the assembler to know a new
instruction; the VM only needs the code that carries it out.

## Repository layout

| Path | Contents |
| --- | --- |
| `README.md` | Short introduction |
| `CLAUDE.md` | Rules and starting points for AI agents |
| `MANUAL/InvisOS_Manual.pdf` | This manual, generated |
| `opcodes.yaml` | Alphabet, opcode categories and opcode table |
| `syscalls.yaml` | System calls, errors and signals |
| `include/` | `syscalls.inc`, generated from `syscalls.yaml`, and `invisfs.inc`, the file system's layout, for the kernel and programs |
| `crates/` | The Rust tools described above |
| `docs/` | Plan, open questions, roadmap, instruction set reference |
| `docs/manual/` | The chapters this manual is built from |
| `kernel/` | The kernel's invisible source, and `kernel.inc` with its shared numbers |
| `drivers/` | Drivers linked into the kernel: the console and the disk |
| `modules/` | Drivers that InvisOS loads while it runs |
| `userspace/` | Init, the shell, the utilities and the library in `userspace/lib/` |
| `tests/golden/` | Assembler input with exact expected output |
| `tests/acceptance/` | Whole programs with expected output or trap |
| `tests/system/` | User programs run under the kernel, with expected output |
| `tests/session/` | Typed sessions at the shell, with expected output |
| `tests/disk/` | Sessions on a disk that boots more than once, with expected output |
| `tests/debugger/` | Debugger sessions with exact expected output |
| `scripts/` | What the `make` commands and the commit hook run |
| `images/` | Your disk image, `invisos.img`, made by `make run`; ignored by git |
| `build/` | The linked kernel and programs, ignored by git |
