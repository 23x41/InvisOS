# The shell and programs {#shell}

InvisOS boots from a disk to a shell. Everything in this chapter is invisible code: the
shell, init, the utilities and the library they share.

## Booting

```sh
make run
```

This links the kernel, and each program in `userspace/bin` and `userspace/sbin` with the
library, then boots from the disk image `images/invisos.img`. `userspace/bin/sh.iasm` becomes
`/bin/sh`, and so on. Ctrl-] stops the VM at any time, which is safe for the disk.

The first time, there is no image. The script makes an empty one of 64 MiB, and InvisOS installs
itself: it boots with the programs as boot modules and `/sbin/install` as its init, which runs
`mkfs`, mounts the disk and copies the programs. When programs have changed, the next `make run`
installs the new ones. **Your own files stay.** To start afresh, delete the image.

`INVISOS_DISK=FILE make run` uses another image. `scripts/boot.sh` takes more: `--disk FILE` for a
second disk, and `NAME=FILE` for a boot module, which appears as `/boot/NAME`.

`/sbin/init` starts first, with the console as its input and output. It runs `fsck -r` on the
root file system, which is silent if nothing is wrong, then `/bin/sh`, and waits for it. There
are no logins and no way to shut down yet, so init ends when the shell does; then no process is
left and the kernel stops the machine.

This session is the test `tests/session/tour.input`, typed line by line. It runs without a disk,
from boot modules only:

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
`/bin` and then in `/sbin`.

- `< FILE` makes a command read the file instead of the console.
- `> FILE` puts its output in the file, which is made, or emptied first if it exists.
- `>> FILE` adds its output to the end of the file.
- `cd [DIRECTORY]` changes the working directory, to `/` if it is left out.

- `$?`, as a word of its own, becomes the status of the last pipeline: the exit status of its
  last command, or 128 plus the signal that ended it. So 130 means Ctrl-C.
- A missing command gives 127, and one that isn't a program 126.
- `exit [N]` ends the shell with status N, or `$?` if N is left out. Ctrl-D does the same, and
  the shell prints `exit`.

Each pipeline gets a process group of its own, which the shell makes the console's
foreground group while it runs. So Ctrl-C ends the pipeline and not the shell, which ignores
it.

There are no quotes, variables, patterns such as `*`, or background commands yet.

## Files

Files written in one session are there in the next. This is the test `tests/disk/reboot/`, which
boots three times from one disk:

```text
{{file:tests/disk/reboot.expected}}
```

A new disk has these directories. `install` makes them.

| Directory | What is in it |
| --- | --- |
| `/bin`, `/sbin` | Programs for everyone, and for running the system |
| `/dev` | Device nodes |
| `/home`, `/tmp`, `/etc` | Nothing yet: your files, temporary files, settings |
| `/mnt` | Nothing: a place to mount a second disk |

To use a second disk, give the VM one of whole 4096-byte blocks, then make a file system and
attach it:

```sh
truncate -s 8M /tmp/second.img
scripts/boot.sh --disk /tmp/second.img
```

```text
$ mkfs /dev/disk1
$ mount /dev/disk1 /mnt
$ cp /bin/sh /mnt
$ umount /mnt
```

## The programs

| Program | What it does |
| --- | --- |
| `/sbin/init` | The first process: checks the disk and runs the shell |
| `/sbin/mkfs DEVICE` | Makes an empty file system. **Erases the disk** |
| `/sbin/fsck [-r] DEVICE` | Checks a file system, and with `-r` repairs it. Status 0: no errors; 1: repaired; 4: errors left; 8: can't check it |
| `/sbin/install` | Puts InvisOS on disk 0. Only for `scripts/install.sh`, which boots it as init |
| `/bin/sh` | The shell |
| `echo [WORD...]` | Writes its words and a newline |
| `cat [FILE...]` | Writes the files, or its input if none is named |
| `ls [-l] [PATH...]` | Lists directories. `-l` adds type and permissions, links, and size or device number |
| `cp OLD NEW`, `cp OLD... DIRECTORY` | Copies files |
| `mv OLD NEW`, `mv OLD... DIRECTORY` | Renames or moves files and directories |
| `ln [-s] OLD NEW` | Gives a file another name; with `-s`, makes a symbolic link |
| `rm FILE...` | Removes files |
| `mkdir DIRECTORY...`, `rmdir DIRECTORY...` | Makes directories; removes empty ones |
| `pwd` | Writes the working directory |
| `mount DEVICE DIRECTORY`, `umount DIRECTORY...` | Attaches and detaches the file system of a disk |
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
| `sys.inc` | Only the numbers: calls, errors, signals, flags, descriptors, the file system's layout |
| `calls.iasm` | A function for each system call built so far. Generated from `syscalls.yaml` |
| `errors.iasm` | `error_text`, the words for each error. Also generated |
| `start.iasm` | `start`, and `signal`, which sets a handler |
| `string.iasm` | `strlen`, `strcmp`, `decode` (a `.string` into bytes), `parse_number`, `format_number` |
| `io.iasm` | `write_all`, `put_cstr`, `put_string`, `put_char`, `put_number`, `error` |
| `files.iasm` | `copy_file`, `join_path`, `base_name`, `is_directory`, `run_program`, and `each_argument` and `transfer`, the main loops of programs like `rm` and `cp` |

Text from `.string` is stored as groups, two for each byte, so a program turns it into bytes
with `decode` before passing it to the kernel; `put_string` does that itself.

To add a program, put `NAME.iasm` in `userspace/bin`, run `make invis`, then `make run`.
