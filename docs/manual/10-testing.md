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
| System tests | `tests/system/` | The kernel runs the programs with exactly the expected output, the same way twice |
| Session tests | `tests/session/` | Typed at the shell, the keys give exactly the expected screen, the same way twice |
| Generated files | `include/`, `kernel/syscall_table.inc`, `userspace/lib/calls.iasm` | They match `syscalls.yaml` |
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
`NAME.expected` beside the directory. The modules are linked in alphabetical order. A file
`NAME/link` can name more `.i` files to link after them, one path per line; that is how
`tests/acceptance/allocators/` tests the kernel's buddy and slab allocators on their own.
Acceptance programs get no console input and are stopped after 10 seconds.

## Adding a system test

A system test runs user programs under the kernel. Make a directory `tests/system/NAME/` with
one `.iasm` per program, each a module with `.global start`, and put the exact console output
in `tests/system/NAME.expected`. The test script links the kernel from `kernel/*.i` and `drivers/*.i`, links each
program at `0x1_0000`, and boots them in name order, so the first gets id 1. It runs the whole
test twice in deterministic mode with `--trace`: the output must match and end with status 0,
and the two traces must be identical. That last check is Phase 1's test that runs repeat
exactly.

The programs can include `tests/system/user.inc` for the system call numbers and a few
routines. Make the expected file by running the test once, then read it line by line: the
free-frame counts at the start and the end should be equal.

## Adding a session test

A session test boots InvisOS with all of `userspace/` and types `tests/session/NAME.input` at
the console, a line whenever the system waits for one. `NAME.expected` is the whole screen,
echo included, and the machine must end with status 0. Control characters work too: the bytes
3 for Ctrl-C and 4 for Ctrl-D. Programs the session needs go in `tests/session/NAME/`, are
linked with the library, and can be run as `/test/FILE`.

`signals/` has a program that checks signals, pipes and errors one by one. `tour` is the
example session in [The shell and programs](#shell).

## Adding a debugger test

Put the commands in `tests/debugger/NAME.commands`, where `NAME` is an acceptance program, and
the exact output in `NAME.session`. A file `NAME.reveal` holds the expected output of
`--reveal`. Produce it with the tool, then read it carefully before committing, because the
test can only tell you that something changed, not whether it was right to begin with.

## Phase acceptance

Every phase in the [roadmap](#roadmap) ends with a **Done when** test. A box is ticked only
when the work is finished and its test passes.
