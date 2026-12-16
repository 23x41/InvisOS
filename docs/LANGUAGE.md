# Veil: the language of the compiler

> **Approved by the owner on 2026-12-16, not built yet.** This answers Q30.

Veil is a language about what can't be seen. Three ideas make it different from others:

1. **Its only marks are `<`, `v` and `>`**, the three that stand for the invisible characters. Everything
   else is a word. `<` puts a value into something, `v` goes down into something, and `>` gives
   a value back.
2. **Empty space has meaning.** There are no braces or semicolons: what is indented belongs to the line above it.
3. **Secrets are part of the language.** A `veiled` value can't be printed, compared or
   branched on by accident, and is wiped from memory when it fades. HTTPS needs exactly that for its keys.

## How it looks

```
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
| `summon` | Use another file |
| `whisper` | Print. From the library, not the language |
| `is`, `isnt`, `under`, `above`, `plus`, `minus`, `times`, `split`, `rest` | Comparing and calculating |
| `veiled key 32` | 32 secret bytes |
| `unveil x` | Makes a secret ordinary, on purpose and easy to find when reading |

A value is a 64-bit signed number unless `as` says something else. An index out of range or a division by 0
stops the program with the file and line; `unguarded` switches that off for a block.
Functions follow today's calling convention, so Veil and assembly call each other.

## Invisible from the first day

A `.veil` file holds only the three invisible characters: the compiler accepts nothing else. Names and
comments are in it too, so nothing is lost. Two small programs go between that and the form above:

- `unveil FILE` shows it in readable form, and `veil FILE` hides it again.
- `conjure FILE` opens it in an editor in readable form and saves it invisibly.

So there is no visible source that is the "real" one, which also settles Q14 for code in Veil.

## How it is built

1. The compiler writes assembly; the existing assembler and linker do the rest.
2. The first compiler is a small Rust crate.
3. The compiler is written again in Veil. When it compiles itself to the same bytes, the Rust
   crate goes.

**Done when:** the compiler, inside InvisOS, compiles itself to the same bytes, from source
that is invisible, and some of today's programs, rewritten in Veil, pass their present tests.
