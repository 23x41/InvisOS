# The language {#language}

This chapter explains how invisible characters become instructions and data. All of it is
handled by the tools, so you can write programs without knowing it, but you will need it to
debug, to read data from memory, or to work on the tools.

## Three characters

| Symbol | Digit | Code point | Unicode name | UTF-8 bytes |
| --- | --- | --- | --- | --- |
| `<` | 0 | U+200B | ZERO WIDTH SPACE | `e2 80 8b` |
| `v` | 1 | U+200C | ZERO WIDTH NON-JOINER | `e2 80 8c` |
| `>` | 2 | U+200D | ZERO WIDTH JOINER | `e2 80 8d` |

The symbols `<`, `v` and `>` are only how people write the characters down. They are not
part of the language. Readable files always use the symbols or escapes such as `\u{200B}`,
never the raw characters, because a reviewer couldn't see them.

Any other character in an `.i` file is ignored when it is loaded.

## Groups

Code is read in **groups of exactly four characters**. A group is a number in base 3, most
significant digit first, so it ranges from 0 (`<<<<`) to 80 (`>>>>`).

{{figure:group|The group v>v> has the value 27 + 18 + 3 + 2 = 50, which is the opcode ROL.}}

When a program is loaded, each group becomes **one byte of memory** holding 0-80. That is
the form the VM executes, so every address counts groups, not characters or file bytes. A
program of 174 groups takes 2088 bytes on disk and 174 bytes in memory.

If one character gets lost, every later group shifts and the program turns into nonsense.
For that reason the tools refuse any file whose number of invisible characters isn't a
multiple of four.

## Opcodes

- Opcodes **0-79** take one group. These are the common instructions.
- Opcodes **80-159** take two groups: `>>>>`, meaning "look at the next group too", and
  then the opcode minus 80.
- `>>>> >>>>` is reserved. It can start a third page of 80 opcodes one day without changing
  any existing program.

`HALT` is opcode 130, so it is `>>>>` followed by 50: `>>>> v>v>`.

Opcode 0 is never assigned. Cleared memory is all zeros, so a program that runs off its end
traps at once instead of doing something random.

## Operands

| Operand | Encoding | Example |
| --- | --- | --- |
| Register | One group, 0-31 | `r3` is `<<v<` |
| Number | Base-27 digits, then `>>>>` | 1000 is `<<<v <v<v <<<v >>>>` |
| Label | A number padded to exactly 11 digits, then `>>>>` | 12 groups in total |

**Why base 27?** A digit takes one group. If digits could use all 81 values, no value would
be left to mark the end of the number. So digits use 0-26 and `>>>>` (80) marks the end.

Working through 1000: it is 1 × 729 + 10 × 27 + 1, so its digits are 1, 10 and 1. Written as
groups these are `<<<v`, `<v<v` and `<<<v`, and then comes the end marker.

A number has at most 14 digits and must fit in 64 bits. Zero has no digits at all, only
`>>>>`. Negative numbers are stored as their 64-bit two's complement, so `-1` is as long as
the largest number.

**Why are labels padded?** The address of a label may not be known until the linker runs. If
its length could change, filling it in would move everything after it. Eleven digits are
enough for the machine's 48-bit addresses.

## Strings

A string is its length in bytes, as a number, followed by two groups per byte. A byte goes up
to 255, too much for one group, so it is split: high × 27 + low.

`"Hi"` is length 2; `H` is 72 = 2 × 27 + 18; `i` is 105 = 3 × 27 + 24:

```text
<<<> >>>>   <<<> <><<   <<v< <>><
 2   end      2   18      3   24
```

This has a consequence that surprises people: **text in program memory is not plain bytes**.
A program that prints a string must read two groups and combine them, as the `print` function
in [Writing programs](#programming) does.

## Reference

The exact rules, from `docs/ISA.md`:

{{section:docs/ISA.md#Encoding}}
