# Getting started {#getting-started}

## Without building it

`InvisOS.ova`, at <https://github.com/23x41/InvisOS/releases>, is a ready-made machine for VirtualBox on a PC with an Intel or AMD
processor. Choose File > Import Appliance, then start it. It has no accounts yet, so it asks for a root password and a first
user. The rest of this chapter builds InvisOS from source.

## What you need

- Linux with Bash, git and GNU Make
- Rust and Cargo 1.85 or later. The project uses no outside crates, so it builds offline
- Python 3 with PyYAML, for the check scripts
- Only to rebuild this manual: the Python packages Markdown and WeasyPrint

## Get it and check it

```sh
git clone https://github.com/23x41/InvisOS.git
cd InvisOS
make check      # tools present, opcode table valid, everything compiles
make test       # every test
make hooks      # once per clone: check each commit automatically
```

`make test` ends with a line such as `test: 244 passed, 0 failed`. If it doesn't, see
[Troubleshooting](#troubleshooting).

## Run the first program

`tests/acceptance/hello.i` is an invisible Hello World. Build the tools and run it:

```sh
make build
target/debug/invis-vm tests/acceptance/hello.i
```

```text
Hello, World!
```

Now try to read the source:

```sh
cat tests/acceptance/hello.i        # prints 2088 bytes, and you see nothing
```

The file isn't empty. `--reveal` lists every group of four characters with its position,
number, visible symbols and Unicode escapes:

```sh
target/debug/invis-dbg --reveal tests/acceptance/hello.i
```

```text
     0   3  <<v<  \u{200b}\u{200b}\u{200c}\u{200b}
     1   1  <<<v  \u{200b}\u{200b}\u{200b}\u{200c}
     2   0  <<<<  \u{200b}\u{200b}\u{200b}\u{200b}
     ...
```

The first group is 3, the opcode `LEA`. The second is 1, register `r1`.

## Write your own

Nobody types invisible characters. You write assembly in an `.iasm` file and the assembler
produces the `.i` file. Save this as `/tmp/add.iasm`:

```iasm
; Adds two numbers and returns the sum as the exit status.
    LIT r1, 40
    LIT r2, 2
    ADD r0, r1, r2
    HALT r0
```

```sh
target/debug/invis-asm /tmp/add.iasm -o /tmp/add.i
target/debug/invis-vm /tmp/add.i
echo $?
```

```text
42
```

Step through it with the debugger. `s` runs one instruction, `r` shows the registers and
`q` quits:

```sh
target/debug/invis-dbg /tmp/add.i
```

To keep a program in the repository, put it where it belongs, run `make invis` to produce
its `.i`, and commit both files. [Development guide](#development) covers that.

## Boot InvisOS

```sh
make run
```

The first time, this makes a disk image, `images/invisos.img`, and installs InvisOS on it. Then
the kernel starts and asks for a password for root, the user who may do anything, and for the
name and password of a first user. Passwords don't show as you type. Then you can log in, and
type commands:

```text
login: ann
Password:
$ echo hello > note
$ cat note | wc
1 1 6
$ exit
```

The file is still there the next time. If the program `passt` is installed, InvisOS is on the internet too: try
`get http://example.com/`, and see [Networking](#networking).

`exit` or Ctrl-D ends the shell, and you can log in again. Ctrl-] stops the VM at any time,
which is safe; root can also type `halt`.
[The shell and programs](#shell) lists the commands, and [The kernel](#kernel) explains what
runs them.

## Boot it in VirtualBox

```sh
make virtualbox
```

This needs VirtualBox, and the program `objcopy` from binutils. It makes a machine called `InvisOS`, the first time, and starts it
in a window, from the same disk as `make run`. There is no Linux in it. [VirtualBox](#virtualbox) explains how that works.

- **Scrolling:** click in the window, then use the mouse wheel. The right Ctrl key lets the mouse go again. Shift with Page Up or Page Down
  works too. Typing goes back to the newest line. In `conjure` the wheel moves through the file.
- **Another size:** `INVISOS_SCREEN=1920x1080x2 make virtualbox`. The last number, which can be left out, makes the letters larger. Without
  `INVISOS_SCREEN` it is 1600x900, which has 56 rows of 200 characters. A machine that is running keeps its size until it starts again.
- **Sound:** *music* in the strip at the bottom starts [the music player](#player). `make virtualbox` gives the machine 384 MiB of memory if it has less, and a sound card once, also a machine made before InvisOS
  had sound. If you then change it in VirtualBox's settings, it stays as you left it.
- **Turning it off:** type `halt` as root. If you close the window, choose "Power off the machine".

## The make commands

| Command | What it does |
| --- | --- |
| `make check` | Checks that tools are present, validates `opcodes.yaml`, compiles the workspace |
| `make test` | Runs unit tests, golden files, acceptance programs, debugger sessions and the manual check |
| `make build` | Builds the tools into `target/debug/` |
| `make invis` | Regenerates every `.i` from its `.iasm` or `.veil` |
| `make kernel` | Links the kernel into `build/kernel.i` |
| `make userspace` | Links the programs into `build/root` |
| `make run` | Boots InvisOS from its disk image to the shell, and makes the image if there is none |
| `make virtualbox` | Boots InvisOS in VirtualBox from the same disk |
| `make enlarge SIZE=512M` | Makes that disk larger, and keeps every file: [A larger disk](#larger) |
| `make rebirth ABOUT="..."` | Makes a [release](#publishing) that other machines can renew themselves with. Needs the owner's key |
| `make ova` | Makes `build/InvisOS.ova`, a machine for VirtualBox with a new, empty disk |
| `make reliquary` | Publishes what is in `packages/`: packs it and signs the list, with the owner's key |
| `make trust` | Renews the list of authorities for HTTPS, from Debian's package `ca-certificates` |
| `make manual` | Rebuilds this PDF |
| `make hooks` | Turns on the pre-commit hook |
| `make clean` | Removes build output |
