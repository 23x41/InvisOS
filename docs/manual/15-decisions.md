# Decisions and open questions {#decisions}

## How the design got here

The plan began with six invisible characters, three-character opcodes and 216 instructions. On
the day the project was set up the owner changed that twice: first to three characters with
five-character opcodes, and then to today's four-character groups with 160 opcodes in two pages.
Common instructions then take one group and rarer ones two. The original text is kept in the
plan, and its section 16 says what replaced it.

Other choices with lasting effects:

| Choice | Reason |
| --- | --- |
| All code becomes invisible, even the VM | The owner's end goal (plan, section 15) |
| Rust as the seed, without dependencies | Something must run first, and everything in it must be rewritten later |
| One byte of memory per group | Memory stays compact and addressable while files stay invisible |
| The VM's core doesn't need an operating system | InvisOS should boot without Linux |
| Floating point uses the general registers | No separate loads, stores or register set are needed |
| Opcode 0 unassigned | Running into empty memory traps, and headers can be told from programs |
| Veil's source is invisible, with its names and comments | Then no readable file is the real one (questions 14 and 30) |
| `.iasm` and `.i` committed side by side | People can review the first; a test proves that the second matches |

The rest of this chapter is `docs/OPEN_QUESTIONS.md`.

{{doc:docs/OPEN_QUESTIONS.md}}
