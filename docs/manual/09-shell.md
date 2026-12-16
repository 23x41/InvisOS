# The shell and programs {#shell}

From Phase 2, InvisOS boots to a shell. Everything in this chapter is invisible code: the
shell, init, the utilities and the library they share.

## Booting

```sh
make run
```

This links the kernel, and each program in `userspace/bin` and `userspace/sbin` with the
library, then boots them. `userspace/bin/sh.iasm` becomes `/bin/sh`, and so on. Programs get
their names from the VM's `NAME=FILE` arguments; `scripts/boot.sh NAME=FILE` adds one, and
its other arguments go to the VM. Ctrl-] stops the VM at any time.

`/sbin/init` starts first, with the console as its input and output. It runs `/bin/sh` and
waits for it. Phase 2 has no logins and no way to shut down, so init ends when the shell
does; then no process is left and the kernel stops the machine.

This session is the test `tests/session/tour.input`, typed line by line:

```text
{{file:tests/session/tour.expected}}
```

## Typing

The console driver edits a line until Enter, echoing as you type:

| Key | What it does |
| --- | --- |
| Enter | Passes the line on |
| Backspace | Rubs out the last character |
| Ctrl-U | Rubs out the line |
| Ctrl-C | Throws the line away and sends `SIGINT` to the program in the foreground |
| Ctrl-D | On an empty line, the end of input; otherwise passes on what is typed so far |
| Arrow keys and other escape sequences | Dropped |

## The shell

A line is words with blanks between them. `|` joins commands into a pipeline, where each
one's output goes into the next one's input. A command without a `/` is looked for in
`/bin`.

- `$?`, as a word of its own, becomes the status of the last pipeline: the exit status of its
  last command, or 128 plus the signal that ended it. So 130 means Ctrl-C.
- A missing command gives 127, and one that isn't a program 126.
- `exit [N]` ends the shell with status N, or `$?` if N is left out. Ctrl-D does the same, and
  the shell prints `exit`.

Each pipeline gets a process group of its own, which the shell makes the console's
foreground group while it runs. So Ctrl-C ends the pipeline and not the shell, which ignores
it.

There are no quotes, variables, redirection, background commands or `cd` yet. Redirection and
`cd` need files (Phase 3).

## The programs

| Program | What it does |
| --- | --- |
| `/sbin/init` | The first process: runs the shell |
| `/bin/sh` | The shell |
| `echo [WORD...]` | Writes its words and a newline |
| `cat` | Copies its input to its output. Files come in Phase 3 |
| `wc` | Counts lines, words and bytes |
| `head [-n N]` | Copies the first N lines, 10 if N is left out |
| `yes [WORD]` | Writes WORD, or `y`, until something stops it |
| `true`, `false` | End with status 0 and 1 |
| `sleep SECONDS` | Waits that long |
| `kill [-SIGNAL] PID...` | Sends a signal, by number; `SIGTERM` if left out |
| `uname` | Names the kernel |

## Writing a program {#writing}

A program is a module that includes `userspace/lib/lib.inc` and defines `main`. The library's
`start` calls it with the argument count in `r1`, the list of arguments in `r2` and the
environment in `r3`, and ends the program with what it returns in `r0`. This is `echo`:

```iasm
{{file:userspace/bin/echo.iasm}}
```

The library, in `userspace/lib/`, follows the kernel's calling convention:

| File | What it has |
| --- | --- |
| `lib.inc` | Include this: the numbers, and the library's functions as `.extern` |
| `sys.inc` | Only the numbers: calls, errors, signals, descriptors |
| `calls.iasm` | A function for each system call built so far. Generated from `syscalls.yaml` |
| `start.iasm` | `start`, and `signal`, which sets a handler |
| `string.iasm` | `strlen`, `strcmp`, `decode` (a `.string` into bytes), `parse_number`, `format_number` |
| `io.iasm` | `write_all`, `put_cstr`, `put_string`, `put_char`, `put_number`, `error` |

Text from `.string` is stored as groups, two for each byte, so a program turns it into bytes
with `decode` before passing it to the kernel; `put_string` does that itself.

To add a program, put `NAME.iasm` in `userspace/bin`, run `make invis`, then `make run`.
