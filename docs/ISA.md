# Instruction set and assembly

How invisible programs are encoded and run today. Opcode numbers and operands are in
`opcodes.yaml`; the decisions behind this are in `PLAN.md` section 16 and
`OPEN_QUESTIONS.md` Q1-Q7.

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

- The VM loads each group into one byte of memory, from address 0, and starts there in
  kernel mode. Addresses count bytes, so a label is a group's position in the program.
- Memory is 16 MiB. The stack starts at the top and grows down, 8 bytes per push.
- Loads and stores are little-endian and need no alignment. In memory, program text is
  still groups, so read a string byte as `high * 27 + low`.
- `HALT` ends the VM with the register's value as its exit status (255 if larger).
- A trap, including `BREAK`, stops the VM with a message and exit status 70. Trap handlers come in Phase 1.
- Unassigned opcodes trap as illegal. Assigned ones the VM lacks so far trap as
  "not implemented yet": `SYSCALL`, floating point, and most privileged opcodes.

## Kernel opcodes

The VM does not run these yet. Their numbers and operands are final; the block and
table layouts are settled in Phase 1. Each does one small step on memory that the
kernel owns, and the kernel makes every decision (Q7):

- **Context block:** where a program's registers are kept while it is not running, with
  its id, priority, pending signals and exit status. `SPAWN`, `EXIT`, `WAIT`, `SIGNAL`
  and the others in their group only read or write a block. Choosing what runs next is
  the kernel's job, ending in `CONTEXT_RESTORE`.
- **Page table:** named by its address, so the kernel can change any program's memory,
  not only the current one's. The kernel supplies missing table levels.
- **Frame bitmap:** `ALLOC_PHYS` and `FREE_PHYS` work on the kernel's own bitmap, one bit
  per frame. The VM keeps no list of its own.
- **`LOAD_MODULE`:** only turns invisible text into groups, as the VM does at start. The
  kernel checks the header and fills in addresses.

Opcodes that can fail without trapping set the zero flag on success and clear it on
failure.

## Flags

Bits: zero 1, carry 2, sign 4, overflow 8. After a subtraction, carry means borrow.

- `ADD` `ADDI` `SUB` `ADC` `SBB` `NEG` `CMP` `CMPI`: set all four.
- `INC` `DEC`: set all but carry.
- `AND` `OR` `XOR` `TEST`: set zero and sign, clear carry and overflow.
- `ATOMIC_CAS`: as `CMP` of the old value with the expected one, so zero means it
  swapped. The first register holds the expected value, then receives the old value.
- Kernel opcodes whose summary mentions the zero flag: as described there.
- `FCMP`: see `opcodes.yaml`.
- `SETFLAGS`: sets all four from the register. Everything else leaves them alone.

Shifts and rotates use the count modulo 64.

## Device registers

For `IN` and `OUT`. Any other register traps.

| Register | Read | Write |
| --- | --- | --- |
| 0 | Next console byte, or all ones at the end of input | Write the low byte to the console |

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

```sh
invis-asm program.iasm -o program.i
invis-asm -d program.i          # disassemble; data may show up as instructions
invis-vm program.i
```

## Debugging

```sh
invis-dbg program.i [INPUT]        # INPUT is a file the program reads as its console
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

ADDR can be a number, `pc`, `sp` or a register. Breakpoints are kept outside the
program, so they never change its memory. Labels are not stored in `.i` files, so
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
```

The linker places modules in the order given and writes one image. It starts at the
label `start`, which exactly one module must make `.global`. Other labels stay private
to their module. A label operand written as a number is never moved.

## Object and image files

These are invisible text too. Each starts with a header:

1. group 0 (`<<<<`), which no working program starts with, since opcode 0 is unassigned
2. group 1 for an image or 2 for an object
3. number: groups in the body
4. number: checksum, 64-bit FNV-1a over the kind group and then each body group

The tools reject a file whose length or checksum is wrong.

**Image body:** the address to start at, then the code. The VM loads only the code, at
address 0.

**Object body:** four lists, each starting with its length as a number:

1. the code, with addresses counted from the start of the module
2. global labels: name (string), address
3. positions in the code of this module's own addresses, which the linker moves
4. positions of addresses in other modules, each followed by the label's name (string)
