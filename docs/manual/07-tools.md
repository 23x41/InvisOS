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
calls when it boots. It accepts a plain program or an image, checks the header, moves the code
to its base (an address in the kernel window becomes the physical address under it), clears
the rest, and returns the start address and where the code ends.

## The assembler, `invis-asm`

It makes one pass over the source and then fills in the labels:

1. `read_source()` reads the file and replaces each `.include` line with the lines of the
   file it names, remembering where every line came from for error messages.
2. `fields()` splits a line into operands, minding quotes and dropping the comment.
3. `Assembler::line()` records a label, defines an `.equ` constant, handles a directive, or
   calls `instruction()`. Wherever a number may go, `value()` also accepts a constant.
4. `instruction()` finds the mnemonic, checks the number of operands and emits groups. For a
   label it writes a padded zero and remembers the place in `fixups`.
5. `assemble_lines()` goes through the fixups. A local label gets its address. An `.extern`
   label goes on the list for the linker.
6. Without `.global` or `.extern` the groups are the result. Otherwise they are wrapped as an
   object.

**The disassembler** (`-d`) prints assembly that assembles back to exactly the same file.
Whatever isn't a valid instruction becomes `.group`, and so do headers and link tables. Each
decoded instruction is reassembled on the spot, and if the bytes differ, for example because
a number has unneeded leading zeros, it too becomes `.group`. It can't know what is data, so
text often shows up as odd instructions. The number after each `;` is the address.

## The linker, `invis-ld`

1. Read each object and check its length, checksum and lists.
2. Place the modules one after another in the order given, from the `--base` address (0 if not
   given), and note each one's base address.
3. Collect the global labels. The same name twice is an error.
4. Go through each module's addresses: add the base to its own, and fill in the others by name.
   All missing labels are reported together.
5. Find `start` and write the image, with the base first.

The kernel is linked at `0x8000_0000_0000` and user programs at `0x1_0000`.

After `--library`, modules are linked only if something before needs a label from them. So a
program that uses no passwords doesn't carry the code for them.

## The same tools in the invisible language {#own-tools}

`userspace/bin/asm.veil` and `ld.veil` are the assembler and linker again, for use inside InvisOS
([Rebuilding InvisOS](#rebuild)). They accept the same source and write exactly the same bytes, so a
change to one of a pair must be made to the other too. They share `userspace/lib/groups.veil`,
which reads and writes invisible files. `scripts/syscalls.py` makes `userspace/lib/opcodes.veil` for
`asm` from `opcodes.yaml`.

They differ from the Rust tools in a few ways:

- `asm` goes through the source once, and opens an included file when it gets there. So when a source
  has more than one mistake, it may report another one first.
- It keeps labels and constants in one hash table, and instructions and directives in another,
  with the code and the kinds of operands of each.
- It has no `-d`. Only the space, the tab and other control characters count as blanks.
- `ld` doesn't copy the lists out of an object. It checks them once, and then walks through them in
  place each time that it needs them.
- Both write `OUTPUT.new` and then rename it, so there is never half a file. A file that is replaced
  passes its permissions on. `ld` makes new files executable.

They were in assembly before they were in Veil, and the new ones write the same bytes. Assembling the compiler takes 1.5 times as long
as it did (1.6 seconds on the test machine, which counts instructions), and linking it 1.3 times (1.5 seconds). That is what the checks
and the simpler code of Veil cost.

## The compiler, `manifest` {#compiler}

`userspace/bin/manifest.veil` turns Veil into assembly, and is written in Veil. There is no version of it on
Linux, so `make invis` and `make test` boot InvisOS and let it do the work (`scripts/manifest.py`). The committed
`manifest.i` compiles its own source. When that gives another compiler, `make invis` starts again with the new one,
until nothing changes. If the committed one is ever broken, take an older `manifest.i` from git.

It works in this order:

1. **Reading.** `reveal` in `userspace/lib/hidden.veil` makes the groups characters again, and the summoned files are added.
   All of it becomes one list of words. Indentation becomes words too: one where a block begins, one where it ends.
2. **What is outside ghosts:** first the names of shapes and ghosts, then fields and what ghosts take and give, then
   variables and arrays. That is why a ghost can be called above the place where it is written.
3. **Ghosts**, each in one pass: those of the program, then the summoned ones that were used. An expression becomes a small tree
   with a type at each part, which is where mistakes with veiled values are found, and then instructions.
   Values that are known are calculated at once.
4. **Texts** go at the end. A function of `userspace/lib/veil.iasm` unpacks them when the program starts.

Variables are in `r10` to `r28` as long as there is room, so `invis-dbg` shows them directly. To see what a program becomes,
run `manifest` inside InvisOS and read the `.iasm`, which names every ghost.

## The file formats

{{figure:image|The layout shared by images and objects. Everything is in groups.}}

The header begins with group 0 because no working program can: opcode 0 is unassigned. That
is how the tools tell a plain program from an image. The checksum catches damage by editors or
copying; it doesn't protect against someone changing a file on purpose.

{{section:docs/ISA.md#Object and image files}}

## The virtual machine, `invis-vm`

{{figure:step|What Vm::step does for each instruction.}}

`src/lib.rs` is the machine. `Vm` holds the registers, `sp`, `pc`, flags, the mode, the
control registers, the handler addresses, the timer and a borrowed block of memory. `boot()`
loads a program and its modules. `step()` runs one instruction, and `run()` repeats it until
`HALT` or a trap that stops the machine:

1. Advance the clock, by 100 ns in deterministic mode. If the timer has run out, mark its
   interrupt pending. If an interrupt can be delivered now, `enter()` the kernel and stop.
2. Fetch and decode the instruction at `pc`, through the page table if there is one, and trap
   if it is privileged in user mode.
3. Run the matching arm of one large `match`, with `next` the address after the instruction.
   Jumps change `next`.
4. Set `pc` to `next`. If an arm fails, `?` returns the trap before this happens, so `pc` stays
   on the instruction at fault and nothing has changed.
5. `handle()` passes a trap to the kernel's handler if a user program caused it and there is
   one. `enter()` saves the program in its context block and starts the handler.

Every memory access goes through `translate()`, which applies the kernel window, the page
table and the permissions, and returns a physical address or a fault. `span()` does this for
the bytes of one load or store, so an access across two pages is checked on both before
anything is written. All flag setting goes through `set_flags()`. The core tests are in
`src/tests.rs`; they build small programs in place, without the assembler.

Devices, the clock and tracing are behind the `Devices` trait: `read`, `write`, `now`,
`interrupts`, `idle`, `log`, `event`, `read_block`, `write_block`, `screen` and those for network frames. The machine doesn't know what is on the other side.
`interrupts` says which devices want attention, and `idle` waits while the kernel has nothing
to do, until a device does or the timer runs out.

A disk transfer moves its block at once, and the machine remembers when to report it:
`disk_transfer()` starts one, and `expire()` raises the interrupt when its time has come.

`src/draw.rs` is the display. It is in the core, so that a list of commands gives the same pixels on every host; a
host only lends it the memory of its screen. `draw_one()` first looks whether the program may use every page that a command
touches, then mixes a row at a time. `src/triangles.rs` draws triangles with a texture and a depth for each pixel, in
floating point, whose sums `docs/ISA.md` fixes so that they too are the same everywhere.

`src/main.rs` is the Linux side: it reads the files, boots the VM, connects the console to the
terminal and each disk to its image file, writes the trace, and turns the result into an exit status. A thread reads the
keyboard, so that the VM can ask whether a key is waiting without stopping. In deterministic
mode, a line is offered only when the machine is idle with no timer set, so a scripted session
always runs the same way. At a terminal it turns off the terminal's own editing, echo and
Ctrl-C with `stty`, and puts them back at the end.

| Exit status of `invis-vm` | Meaning |
| --- | --- |
| 0-255 | The program's own `HALT` status; larger values become 255 |
| 70 | The program trapped |
| 75 | Stopped by `--stop-after-writes` |
| 130 | Stopped with Ctrl-] |
| 2 | The file couldn't be loaded, or the command was wrong |

A program can also halt with 2 or 70; the message on standard error tells them apart.

**Speed.** The VM runs about 100 million simple instructions a second. It remembers where pages are and
which instructions it has decoded (`cache.rs`). Each 16 bytes of memory have a mark that says whether
something was made from them, so a store forgets exactly what it changes: a program that writes its own
instructions, or a kernel that writes a page table, sees the effect at once, and nothing else is
different. Unless the machine is deterministic, it looks at the clock and the devices only every 64
instructions.

## The debugger, `invis-dbg`

It calls `step()` in a loop and looks at the state between steps. Breakpoints are a list of
addresses kept outside the program, so memory is never altered. `BREAK` arrives as a trap,
which the debugger reports before moving past it.

It boots the same way as `invis-vm`, modules included, and always in deterministic mode, so
a session repeats exactly. Memory and listings go through the VM's view, so kernel addresses
work.

It has no disks, so a kernel that runs in it sees none.

The program's console input can't come from the terminal, since the debugger uses that for
commands. It comes from the file given with `--input`.

`--reveal` works on characters, not on the loaded program. That is why it can show damaged
files that the other tools refuse, including stray characters and an incomplete last group.

The assembler, linker and debugger exit with status 1 when they fail.
