# Veil: the language of the compiler

> **Built.** The owner approved the design on 2026-12-16, as the answer to Q30. The compiler is
> `userspace/bin/manifest.veil`, written in Veil itself.

Veil is a language about what can't be seen. Three ideas make it different from others:

1. **Its only marks are `<`, `v` and `>`**, the three that stand for the invisible characters. Everything
   else is a word. `<` puts a value into something, `v` goes down into something, and `>` gives
   a value back.
2. **Empty space has meaning.** There are no braces or semicolons: what is indented belongs to the line above it.
3. **Secrets are part of the language.** A `veiled` value can't be printed, compared or
   branched on by accident, and is wiped from memory when it fades. HTTPS needs exactly that for its keys.

## How it looks

```text
summon lib

shape Count
    lines
    bytes

vvv counts what a file holds
ghost count file, total as Count
    hollow buffer 4096
    haunt
        got < read file, buffer
        glimpse got under 1
            > got
        drift c through buffer until got
            glimpse c is '\n'
                total v lines < total v lines plus 1
        total v bytes < total v bytes plus got

ghost main
    total < empty Count
    glimpse count STDIN, total under 0
        > 1
    whisper total v lines
    > 0
```

| Veil | Meaning |
| --- | --- |
| `x < 5` | Put 5 into x. The first time makes x |
| `total v lines`, `buffer v 3` | A field; an element |
| `> x` at the start of a line | Return x |
| `vvv` | A comment, to the end of the line |
| `ghost` | A function. It does nothing until it is called by its name |
| `glimpse`, `unseen` | If, else |
| `haunt`, `haunt while x under 9` | Repeat for ever; repeat while |
| `drift c through text` | For each |
| `flee`, `again` | Leave a loop; go to its next round |
| `shape` | A structure |
| `hollow name 4096` | An array, all 0 |
| `carved LIMIT 100` | A constant |
| `carved "text"` | A text in the form that assembly uses (`.string`), for `put_string` and `error` |
| `summon` | Use another file |
| `grave 0x700_0000` | This file is a module of its own, and its variables are from that address on |
| `whisper` | Print. From the library, not the language |
| `is`, `isnt`, `under`, `above`, `plus`, `minus`, `times`, `split`, `rest` | Comparing and calculating |
| `veiled key 32` | 32 secret bytes |
| `unveil x` | Makes a secret ordinary, on purpose and easy to find when reading |

This is all of the language. A value is a 64-bit signed number unless `as` says something else.

## Words, numbers and lines

- A name has letters, digits and `_`, and doesn't start with a digit. The words of the language can't be names.
- Numbers are decimal or `0x`, and `_` may stand between digits: `1_000`, `0xff_00`. `'c'` is the number
  of a character. A text in `"` ends with a byte 0 and is the address of its first byte.
- In both, `\n`, `\t`, `\r`, `\0`, `\\`, `\"`, `\'` and `\x41` stand for what they do in C.
- `1.5` is a real number, with a digit on both sides of the point and at most 15 digits.
- Only printable ASCII characters and newlines exist. Indentation is made of spaces; how many is free, but the
  lines of a block have the same.
- A line goes on below if it ends in a comma, `and`, `or` or `plus`.

## Calculating

| From loosest to tightest | Meaning |
| --- | --- |
| `as TYPE` | Take the whole value before it as another type |
| `or`, then `and`, then `not` | The right side is only looked at when it matters |
| `is`, `isnt`, `under`, `above` | Compare; 1 or 0. `isnt under` is ≥ and `isnt above` is ≤ |
| `plus`, `minus`, `merge`, `clash` | `merge` is a bitwise or, `clash` an exclusive or |
| `times`, `split`, `rest`, `mask`, `raise`, `sink` | `split` divides and `rest` is what remains; `mask` is a bitwise and; `raise` and `sink` shift left and right, and `sink` fills with 0 |
| `minus`, `flip`, `unveil` in front | `flip` turns every bit over |
| A call | See below |
| `v` | Goes down into a field or an element: `p v next v left`, `text v 3` |

`plus`, `minus`, `times`, `split` and the comparisons also work with real numbers, if both sides are real. A whole number that is written out becomes
real by itself; for any other say `as real`. `as number` cuts off what is behind the point. Since `as` is loosest, group it: `<x times 64.0 as number> plus 1`.

There are no parentheses. `<` and `>` around a part group it: `<2 plus 3> times 4`. A `<` that has no `>` on
its line is the one that puts a value into something.

## Ghosts

```text
ghost sum_of numbers as many number, count as length
    total < 0
    drift n through numbers
        total < total plus n
    > total
```

- A call takes as many values as the ghost has names, at most six: `six 1, 2, 3, 4, 5, 6`. There are no brackets around them.
- Inside a longer line each value is one tight thing, so group what is longer: `factorial <n minus 1>`. When the call is
  the whole line, or the whole of what is put somewhere, the values can be anything.
  The compiler refuses a line like `x < f 1, 2 minus 1`, which could be read in two ways.
- If the last name is `as length`, it can be left out of a call. It is then the length of the array that was given before it.
  Inside the ghost it is the limit for that array's checks. Neither of the two can be put to something else.
- `ghost find left > Pair` says that the result is a Pair. Without that it is a number. A ghost that reaches its end gives 0.
- `ghost double` as a value is the ghost's address, for `signal` and `thread_start`.
- `ghost main` is the program. It may have names for the number of arguments, the arguments
  (`as many many byte`) and the environment. What it returns is the exit status.

## Types

| Type | What it is |
| --- | --- |
| `number` | 64 bits, signed |
| `real` | 64 bits, floating point. Not for `rest`, bits, indexes or conditions, and never veiled |
| `byte`, `pair`, `quad` | 1, 2 and 4 bytes in memory, read without a sign |
| `Pair`, a shape | The address of one |
| `many T` | The address of any number of T, one after another |
| `veiled T` | A secret one |
| `length` | The length of the array before it, only for the last name of a ghost |

- A shape has a field on each line: `left`, `small as pair`, `next as Pair`, or an array,
  `hollow tag 5` or `veiled key 32`.
- `hollow name N` makes N bytes, and `hollow name N as T` N of T. The elements of an array of shapes are the shapes themselves.
  `empty Pair` is a new one, all 0. In a ghost both last until the block ends, so an address of one mustn't be returned.
- A name lasts until the end of the block where it was made. Names outside all ghosts last as long as the program, and are known
  from there on down; ghosts are known everywhere. Outside ghosts there are only `<` and what makes things.
- A number can be put where an address is expected, and an address where a number is. A shape can't be put where another
  shape is expected, unless `as` says so.

## Checks

An index out of range, or a division by 0, stops the program with status 70:

```text
/src/userspace/bin/wc.veil:21: there is no such element
```

The compiler reports what it can see itself. Only arrays whose length is known are checked: those made by `hollow` and
`veiled`, and those that came with a `length`. An address `as many byte` alone has none. `unguarded` switches the checks
off for its block.

## Veiled values

`veiled key 32` makes 32 secret bytes, and what is calculated from a veiled value is veiled too. Such a value

- can't be compared, decide anything, choose an element, or be divided, since the time these take tells something;
- can't be put, given or returned where a value isn't `veiled`.

`unveil x` makes it ordinary. Secrets are wiped when the ghost that holds them ends: its veiled arrays, every shape with something veiled in it, and the
registers for passing values. Those outside ghosts are wiped when `main` ends.

**What this doesn't do.** A ghost in assembly may leave copies on the stack. Calling `exit` skips the wiping, and so does a signal that
ends the program; the kernel clears memory before another program gets it. The VM promises nothing about the time an instruction takes.

## Veil and assembly

Ghosts follow the calling convention of the library: values in `r1`, `r2` and so on, the result in `r0`, and `r10` and up are kept. `beyond` names a function
that is written in assembly:

```text
beyond strlen text as many byte
beyond append place as many byte, text as many byte > many byte
beyond is_directory path as many byte > sign
```

An instruction that Veil has no word for can stand in the place of a function. Its arguments are in `r1`, `r2` and so on, and its result must
be in `r0`; more than one are separated by `\n`:

```text
beyond swapped value is "BSWAP r0, r1"
```

`sign` is for functions that answer with the zero flag: 1 if it is set. Through `calls`, `summon lib` has every system call
except `times`, whose name is a word of the language; `beyond time_spent place as many number` is the same one.
`umask` calls its argument `bits` for that reason too.

`summon NAME` looks for `NAME.veil` beside the file, then in `../lib`, then in `/src/userspace/lib`. Of a summoned file only the
ghosts that are used end up in the program. A ghost of the program itself replaces one of the same name from a summoned `beyond`.

## Graves: modules that are compiled once

The library (`userspace/lib/`) is in Veil too. A file whose first line is `grave ADDRESS` is a module, not a program: it has no
`main`, the compiler makes an object file of it, and the linker puts it in every program that uses one of its ghosts.

```text
grave 0x700_0000
vvv Strings, which end in a 0, and numbers.

ghost strlen text as many byte
    end < text
    haunt while end v 0 isnt 0
        end < end plus 1
    > end minus text
```

- All its ghosts can be used from outside. Who summons the file sees them as `beyond`, whatever they give back, and shares its
  shapes and constants.
- Its variables and arrays lie from the address on, one after another, and nobody else may have that memory. They start as 0, since
  nothing runs before `main` to fill them in. Others can't see what is in a grave, so a module has ghosts that
  give what they need: `account_home`, for example.
- A file in `lib/` without a grave is only for `summon`: its ghosts become part of each program. `lib.veil` summons what nearly every
  program needs: `calls`, `string`, `io`, `files`, `command` and `groups`. `accounts`, `records`, `password`, `hosts` and
  those for encryption, such as `digest`, are for those that need them.

**In the kernel** a file begins with `grave` alone. Its variables and arrays are then in the module itself, so that the kernel's image has them. They
start as 0 too. Nothing in it can be `veiled`, and a text must be `carved`. A module for `load_module` is such a file too.

`ghost NAME`, as a value, is the address of a ghost, for a table or for `thread_start`.
Veil can't call a ghost by its address. What differs between programs is a ghost with a fixed name instead: `arguments.veil` has
`beyond each path as many byte`, and each program that summons it has its own `each`, which `each_argument` calls.

| Addresses | What is there |
| --- | --- |
| `0x100_0000` | The program's own arrays and variables |
| `0x6f0_0000` | Its texts |
| `0x700_0000` | `string`, and every `0x1000` `io`, `errors` and `files`; `command` at `0x700_8000`, `hosts` at `0x700_a000` |
| `0x701_0000`, `0x702_0000`, `0x703_0000` | `accounts`, `password`, `groups` |
| `0x704_0000`, and every `0x1000` | `digest`, `mist` and `sums`; `pact` at `0x704_4000`, `curves` at `0x704_5000`, `seals` at `0x704_c000` |
| `0x705_0000` | `threads`, which is in assembly |
| `0x706_0000` | `witness`, up to `0x70f_0000` |
| `0x710_0000` | `records` |
| `0x730_0000`, `0x734_0000` | `shroud`, `errand` |
| `0x738_0000`, `0x73c_0000`, `0x740_0000` | `crumbs`; `signs`; `bones`, up to `0x800_0000` |

What stays in assembly is what Veil can't say: `start` (the first instructions, `decode` and what runs when a signal comes), `calls` (one
`SYSCALL` each, made from `syscalls.yaml`), `threads` (a stack of its own for each), `rows` (carrying from word to word in long numbers) and `veil` (the checks, and what
unpacks texts).

## Invisible from the first day

A `.veil` file holds only the three invisible characters: the compiler accepts nothing else. Names and
comments are in it too, so nothing is lost. A newline is the number 0, a space is 1, and any other character is 128 minus its
ASCII code, so 2 to 95. As with opcodes, 0-79 take one group, and 80-95 take the group `>>>>` and then a
group with the number minus 80. Small programs go between that and the form above:

- `unveil FILE` shows it in readable form, and `veil FILE` hides it again.
- `conjure FILE` opens it in an editor in readable form and saves it invisibly. Text that can be seen it only shows, but not a `.veil` file, which should be hidden.
- On Linux, `scripts/veil.py show FILE` and `scripts/veil.py hide READABLE FILE` do the same as the first two.

So there is no visible source that is the "real" one, which also settles Q14 for code in Veil.

## The compiler

`manifest PROGRAM.veil -o PROGRAM.iasm` writes assembly; `asm` and `ld`, which are in Veil as well, do the rest. `rebuild` does all three for
the library and the programs in `/src`. The first mistake stops it, with the file and line.

- Variables are in `r10` to `r28` and, when those run out, on the stack; `r29` is the stack frame, at most 64 KiB, and `r1` to `r9` are for calculating.
- Arrays outside ghosts start at `0x100_0000`, and texts at `0x6f0_0000`. `userspace/lib/veil.iasm` has what every program needs
  while it runs.
- A program, with all it summons, can be 1 MiB long in readable form and 131,072 words and signs, and one file 340,000 characters.

The first compiler was a small Rust crate, `invis-veil`. It is in the git history, in the commit "Add Veil, a language of our own".
Since the compiler in Veil makes itself, byte for byte as the Rust one made it, that crate is gone. Like the source, the
compiler's own `manifest.i` is in the repository, and it is what makes the next one (`scripts/assemble.sh`).

**Done when:** the compiler, inside InvisOS, compiles itself to the same bytes, from source
that is invisible, and some of today's programs, rewritten in Veil, pass their present tests.
The disk test `rebuild` shows the first, and `wc`, `head`, `cmp` and `rebuild` are the programs.
