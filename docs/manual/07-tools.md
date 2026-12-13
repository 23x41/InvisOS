# Inside the tools {#tools}

Read this before changing the Rust code. Each tool is one or two short files, and the crates
depend on nothing outside the repository.

## The shared crate, `invis-isa`

`build.rs` turns `opcodes.yaml` into Rust at build time. It is not a general YAML reader. It
understands only the one-line `{ key: value }` form used in that file and fails the build on
anything else, which is why each opcode must stay on one line.

`src/lib.rs` holds the encoding:

| Item | Job |
| --- | --- |
| `OPCODES`, `opcode()`, `op::NAME` | The generated table, a lookup by number, and the numbers by name |
| `load()` | Invisible text to groups, one byte each |
| `group_chars()` | A group back to its four characters |
| `encode_opcode()`, `encode_number()`, `encode_string()` | Write values as groups |
| `Reader` | Reads groups, numbers and strings one after another, checking bounds |
| `decode()` | Reads one whole instruction: opcode, up to four operands, length |

The encoders take a small function that receives each group, instead of returning a list. That
lets them work in a crate that has no memory allocation.

`src/container.rs` holds the headers of images and objects. `load_program()` is what the VM
and debugger call. It accepts a plain program or an image, checks the header, moves the code
to address 0, clears what is left behind it, and returns the start address.

## The assembler, `invis-asm`

It makes one pass over the source and then fills in the labels:

1. `fields()` splits a line into operands, minding quotes and dropping the comment.
2. `Assembler::line()` records a label, handles a directive, or calls `instruction()`.
3. `instruction()` finds the mnemonic, checks the number of operands and emits groups. For a
   label it writes a padded zero and remembers the place in `fixups`.
4. `assemble()` goes through the fixups. A local label gets its address. An `.extern` label
   goes on the list for the linker.
5. Without `.global` or `.extern` the groups are the result. Otherwise they are wrapped as an
   object.

**The disassembler** (`-d`) prints assembly that assembles back to exactly the same file.
Whatever isn't a valid instruction becomes `.group`, and so do headers and link tables. Each
decoded instruction is reassembled on the spot, and if the bytes differ, for example because
a number has unneeded leading zeros, it too becomes `.group`. It can't know what is data, so
text often shows up as odd instructions. The number after each `;` is the address.

## The linker, `invis-ld`

1. Read each object and check its length, checksum and lists.
2. Place the modules one after another in the order given, and note each one's base address.
3. Collect the global labels. The same name twice is an error.
4. Go through each module's addresses: add the base to its own, and fill in the others by name.
   All missing labels are reported together.
5. Find `start` and write the image.

It always links for address 0. The Phase 1 kernel belongs in the upper half of memory, so the
linker will have to learn to place code elsewhere.

## The file formats

{{figure:image|The layout shared by images and objects. Everything is in groups.}}

The header begins with group 0 because no working program can: opcode 0 is unassigned. That
is how the tools tell a plain program from an image. The checksum catches damage by editors or
copying; it doesn't protect against someone changing a file on purpose.

{{section:docs/ISA.md#Object and image files}}

## The virtual machine, `invis-vm`

{{figure:step|What Vm::step does for each instruction.}}

`src/lib.rs` is the machine. `Vm` holds the registers, `sp`, `pc`, flags and a borrowed block
of memory. `step()` runs one instruction, and `run()` repeats it until `HALT` or a trap:

1. Decode the instruction at `pc`.
2. Work out `next`, the address after it.
3. Run the matching arm of one large `match`. Jumps change `next`.
4. Set `pc` to `next`. If an arm fails, `?` returns the trap before this happens, so `pc` stays
   on the instruction at fault.

All memory access goes through one function, `slice()`, which checks bounds. Page tables can
be added there. All flag setting goes through `set_flags()`.

Devices are behind the `Devices` trait, which has only `read` and `write`. The machine doesn't
know what is on the other side. `src/main.rs` is the Linux side: it reads the file, gives the
VM its memory, connects the console to the terminal and turns the result into an exit status.

| Exit status of `invis-vm` | Meaning |
| --- | --- |
| 0-255 | The program's own `HALT` status; larger values become 255 |
| 70 | The program trapped |
| 2 | The file couldn't be loaded, or the command was wrong |

A program can also halt with 2 or 70; the message on standard error tells them apart.

**Speed.** The VM decodes every instruction each time it runs and looks opcodes up by searching
the table. That is slow on purpose: correctness and simplicity come first.

## The debugger, `invis-dbg`

It calls `step()` in a loop and looks at the state between steps. Breakpoints are a list of
addresses kept outside the program, so memory is never altered. `BREAK` arrives as a trap,
which the debugger reports before moving past it.

The program's console input can't come from the terminal, since the debugger uses that for
commands. It comes from the optional second file on the command line.

`--reveal` works on characters, not on the loaded program. That is why it can show damaged
files that the other tools refuse, including stray characters and an incomplete last group.

The assembler, linker and debugger exit with status 1 when they fail.
