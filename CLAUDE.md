# InvisOS

An operating system written in a language whose source is only three zero-width
Unicode characters, running on a custom VM. Four characters make
one group: opcodes 0-79 take one group, 80-159 take `CCCC` and then a second group.

**Status: environment set up, nothing implemented.** The four Rust crates are
stubs that print "not implemented" and exit 1. Next step: Phase 0.

## Start here

1. `docs/PLAN.md`: the owner's plan and the source of truth. Sections 1-14 are the
   original, word for word; sections 15 and 16 were added at the owner's request and
   win where they differ. Do not edit it unless the owner asks.
2. `docs/OPEN_QUESTIONS.md`: gaps in the plan. Settle Q1-Q8 with the owner before
   writing the assembler or VM. The recommendations there are not yet approved.
3. `docs/ROADMAP.md`: phases and acceptance tests. Work in order and tick a box
   only when its test passes.
4. Run `make check`.

## Rules

- **End goal: all code is invisible, including the tools and the VM** (`docs/PLAN.md`
  section 15). The Rust crates are a temporary seed. Keep them small, simple and
  free of dependencies, because each one will be rewritten in the invisible language.
- Kernel, drivers, userspace and acceptance tests are written in the invisible
  language. Development happens in visible `.iasm` assembly, which the assembler
  turns into `.invis`. Commit both, side by side.
- Never edit a `.invis` file by hand or open it in a formatter. Regenerate it.
- Keep the VM's core (decode, execute, memory, traps) separate from the code that
  talks to the screen, keyboard, disk and clock. The core must not depend on a host
  operating system (`no_std`), so that InvisOS can later boot without Linux.
- `opcodes.yaml` is the only place opcodes are defined. The assembler and VM must
  both derive from it; never copy the table by hand.
- In visible files, write the three characters as letters `A`-`C` or as `\u{200B}`
  escapes, never as the raw characters. Nobody can see them in review.
- Read invisible bytes with `xxd`, or the debugger's reveal mode once it exists.

## Layout

| Path | Contents |
| --- | --- |
| `opcodes.yaml` | Alphabet, category ranges, draft opcode table (not yet approved) |
| `crates/invis-vm` | Virtual machine |
| `crates/invis-asm` | Assembler |
| `crates/invis-ld` | Linker |
| `crates/invis-dbg` | Debugger |
| `kernel/`, `drivers/`, `userspace/` | Invisible-language source |
| `tests/golden/`, `tests/acceptance/` | Golden-file tests, per-phase acceptance programs |
| `images/` | Generated disk images (ignored by git) |
| `scripts/` | Check scripts |

The `.iasm` and `.invis` extensions were chosen during setup; the plan names none.
If you change them, update `.gitattributes` and `.editorconfig` too.

## Commands

- `make check`: tools present, `opcodes.yaml` valid, workspace compiles
- `make build`: build the crates
- `make clean`: remove build output

There is no `make test` yet because there are no tests. Add it in Phase 0.

## Environment

Checked 2026-12-13: Rust/Cargo 1.95.0 (Debian packages, no rustup), Python 3.14.7
with PyYAML 6.0.3, git 2.53.0, GNU Make 4.4.1. `cargo fmt` and `cargo clippy` are
not installed; ask the owner before installing system packages.
The crates have no dependencies, and `make check` runs offline.
The git remote is `origin`, the private GitHub repo `23x41/InvisOS`, branch `main`.
