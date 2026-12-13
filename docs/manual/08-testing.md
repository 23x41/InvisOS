# Testing {#testing}

`make test` runs everything. It needs no network and takes seconds once the tools are built.

## What is tested

| Test | Where | Passes when |
| --- | --- | --- |
| Unit tests | In the Rust files, `#[cfg(test)]` | `cargo test` passes |
| Assembly matches | Every `.iasm` | It produces exactly the committed `.i` |
| Round trip | Every `.i` | Disassembling and reassembling gives the same bytes |
| Hidden characters | Every file | `.i` files hold only the three characters; readable files hold none |
| Acceptance programs | `tests/acceptance/` | Output, or trap message, is exactly as expected |
| Debugger sessions | `tests/debugger/` | Every line of output is exactly as expected |
| Manual | `MANUAL/`, `docs/manual/` | The PDF was built from the current sources |

The golden file `tests/golden/opcodes.iasm` uses every opcode once. It protects the promise
that existing encodings never change: if one does, its `.i` no longer matches.

`tests/acceptance/cpu.iasm` checks the VM's instructions one by one. Before each check it puts
the check's number in `r31`. It exits with 0, or with the number of the first check that
failed, so a failure with status 37 means: look for `; 37` in the source.

## Adding an acceptance program

1. Write `tests/acceptance/NAME.iasm`.
2. Add **one** of these beside it:
    - `NAME.expected`, the exact console output. The program must exit with status 0.
    - `NAME.trap`, the exact message without `invis-vm: `, such as
      `trap at pc 4: division by zero`. The program must trap.
3. Run `make invis` and then `make test`.

For a program in several modules, make a directory `NAME/` with the `.iasm` files and put
`NAME.expected` beside the directory. The modules are linked in alphabetical order.
Acceptance programs get no console input and are stopped after 10 seconds.

## Adding a debugger test

Put the commands in `tests/debugger/NAME.commands`, where `NAME` is an acceptance program, and
the exact output in `NAME.session`. A file `NAME.reveal` holds the expected output of
`--reveal`. Produce it with the tool, then read it carefully before committing, because the
test can only tell you that something changed, not whether it was right to begin with.

## Phase acceptance

Every phase in the [roadmap](#roadmap) ends with a **Done when** test. A box is ticked only
when the work is finished and its test passes.
