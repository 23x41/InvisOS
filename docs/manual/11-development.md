# Development guide {#development}

## Rules that matter most

1. **The plan belongs to the owner.** Don't edit `docs/PLAN.md` unless asked. The owner also
   decides when a phase starts.
2. **The end goal is that all code is invisible.** Keep the Rust code small, simple and free of
   dependencies, since each line will be rewritten.
3. **Never edit a `.i` file.** Change its `.iasm` or `.veil` and run `make invis`. Commit both.
4. **Opcodes are defined only in `opcodes.yaml`**, and existing ones never change.
5. **Never put the raw characters in a readable file.** Write `<`, `v` and `>` or escapes.
6. **Keep the VM's core free of any operating system.** Host code belongs in `main.rs`.
7. **Work through the roadmap in order**, and settle a phase's open questions before its code.
8. **Update this manual with every major change**, in the same commit.

## A normal change

```sh
# edit .iasm or Rust files
make invis          # if any .iasm, .veil or opcode changed
make manual         # if anything in this manual changed
make check
make test
git add -A && git commit
```

`make hooks`, once per clone, turns on the pre-commit hook. It checks what is *about to be
committed*, not the files on your disk, so forgetting to `git add` the new `.i` is caught
too. It stops the commit if `opcodes.yaml` is invalid, an `.i` doesn't match its `.iasm` or `.veil`, a
readable file holds invisible characters, or the manual is out of date.

## Adding an instruction

1. Pick a free code in the right category. Free now: {{free-codes}}.
2. Add one line to `opcodes.yaml`, in the same form as its neighbours. The destination comes
   first.
3. Add a line using it to `tests/golden/opcodes.iasm`.
4. Add an arm to the `match` in `Vm::step`, in `crates/invis-vm/src/lib.rs`. Until then the VM
   reports it as not implemented.
5. Add checks to `tests/acceptance/cpu.iasm`.
6. If it touches flags or devices, describe that in `docs/ISA.md`.
7. Run `make invis`, `make manual`, `make check` and `make test`.

The assemblers and the disassembler need no changes.

## Changing the assembly language or the linker

There are two of each: the Rust ones and [the ones inside InvisOS](#own-tools). Change both, and see
that `tests/disk/rebuild` still passes. A directive also needs an entry in
`make_operations` and `directive` in `userspace/bin/asm.veil`.

## Changing Veil or a program in it

```sh
python3 scripts/veil.py show userspace/bin/wc.veil > /tmp/wc      # edit /tmp/wc, then
python3 scripts/veil.py hide /tmp/wc userspace/bin/wc.veil
make invis
```

After `make hooks`, `git diff` shows `.veil` files in readable form. A change of the language itself takes two steps: first teach
the compiler the new thing without using it in `manifest.veil`, and run `make invis`; only then may the compiler use it.
Add a case to `tests/session/veil/words.veil`, and each new mistake to `tests/disk/veil/`.

## Publishing a package {#packages}

A package is a program that people add with [`relic`](#relics). To make one:

1. Make a directory `packages/NAME/` with `NAME.veil`, and `about` with two lines: the version, a whole number, and at most 60 characters about it.
   A file `library` names modules of `userspace/lib` that the package brings along as `/lib/NAME/library/MODULE.i`. Other files go below `root/` under the paths they get, such as `root/lib/menu/NAME` with the line `gNAME|what it is` for the desktop's menu (`t` instead
   of `g` if it needs a terminal).
2. Run `make invis`, then `make reliquary`, which links it, packs every file into `reliquary/` and signs the list. Commit both directories.
3. Once that is on GitHub's branch `main`, everybody gets it.

To change one, raise its version first; `make test` notices if you forget. A published program stays as it is when the library changes, until its version is raised.

Signing needs the private key, which is only on the owner's computer, in `~/.config/invisos/reliquary.pem`. **If it is lost, `relic` needs a new public key, and every InvisOS an
update; if it is stolen, somebody else decides what people install.** Keep a copy somewhere safe, never in the repository. For a reliquary of your own, set `INVISOS_RELIQUARY_KEY`,
run `reliquary.py --key`, put the public key it shows into `userspace/lib/bequest.veil`, and change the addresses in `relic.veil` and `rebirth.veil`.

## Publishing a new InvisOS {#publishing}

`make rebirth ABOUT="a better kernel"` makes a release of what the repository has now, for [`rebirth`](#rebirth): it builds everything, packs the kernel, the programs, their source, the songs and the pages of `man` into `rebirth/`,
and signs the list. Run `make test` before, and commit the directory. Once it is on GitHub's branch `main`, everybody gets it. Files that stay the same aren't stored again; a change of the library changes every program, about 2 MB.

- If the kernel needs something of the machine that older ones don't have, raise `MACHINE` in `crates/invis-vm/src/starter.rs`, and publish a new `InvisOS.ova` too.
- A release can't change accounts or what is in `/etc`, except `/etc/trust`.
- `make ova` writes the number of the release on the disk if the repository is exactly that release, so make the release first.

## Adding a system call

1. In `syscalls.yaml`, find the call, or add it with a free number in its group. Set its
   `phase` to the one being built. Add its name to `early` when it is built before the rest of
   its phase; when all are done, raise `built` and empty `early`.
2. Write the ghost `sys_NAME` in the file of the kernel where it belongs. It has the call's arguments, and
   gives its result, or minus an error. To wait, give `wait_for channel`.
   A call that uses the file system takes the lock and gives it back, as the others in `filecalls.veil` do.
3. Run `make invis`. It regenerates the numbers, the dispatcher and the library's wrapper, for Veil too.
   An argument that isn't a number needs a line in `TYPES` in `scripts/syscalls.py`.
4. Test it from a program in `tests/session/`, or in `tests/disk/` if it needs files.

## Changing the file system

Think first about a sudden stop between any two disk writes; `docs/ISA.md` gives the rules. The
layout is written down in `include/invisfs.inc`, in `docs/ISA.md` and in `scripts/check_disk.py`.
Change all three, then `mkfs` and `fsck`. Disk images made before then no longer work, so the
name in the superblock should change too.

## Adding a device

Give it a free device register number, add it to the table in `docs/ISA.md`, and handle it in
`read` and `write` of the `Devices` trait, both in `invis-vm/src/main.rs` and in the debugger's
`Console`, and in `invis-box/src/main.rs`. If it raises an interrupt, report that in `interrupts`. The core doesn't change.

## Working with invisible files safely

- Editors, chat apps, web forms and formatters may remove or change these characters. Copy
  files, not text.
- `.gitattributes` tells git not to convert, compare or merge `.i` files. After a merge
  conflict, resolve the `.iasm` and run `make invis`.
- `.editorconfig` tells editors to leave `.i` files alone, but not every editor obeys.
- To see what a file holds, use `invis-dbg --reveal` or `xxd`.

## Keeping this manual current

The PDF is generated. Its text is in `docs/manual/`, one Markdown file per chapter, in the
order of the file names. To change it, edit a chapter and run `make manual`, then commit the
chapter and the PDF together.

Some content is pulled in from other files when the manual is built: the opcode table, example
programs, parts of `docs/ISA.md`, the roadmap, the decisions and the plan. The start of
`scripts/build_manual.py` lists how to do that. Prefer it to copying.

| If you change | Then |
| --- | --- |
| `opcodes.yaml`, `syscalls.yaml`, the roadmap, questions, plan or ISA document | Run `make manual` |
| What a tool or the VM does | Update chapters 5-7, then run `make manual` |
| The kernel, a driver or a program | Update chapter 8 or 9, then run `make manual` |
| Commands, scripts or tests | Update chapters 2, 10 and 12, then run `make manual` |
| What works, such as finishing part of a phase | Update chapters 1, 8, 9 and 13, then run `make manual` |

The PDF carries a fingerprint of its sources. `make test` and the commit hook fail if it
doesn't match. A script can't tell whether the words are still *true*, so the hook also prints
a reminder when tool code changes and no chapter does. That reminder never stops a commit.

## Troubleshooting {#troubleshooting}

| What you see | What to do |
| --- | --- |
| `tool: … MISSING` or `PyYAML MISSING` | Install it, then run `make check` again |
| `does not match … (run make invis …)` | Run `make invis`. If the change surprises you, find out why first |
| `manual: … is older than its sources` | Run `make manual` and commit the PDF |
| `invisible character U+200B; write it as an escape` | A readable file holds a raw character at that line. Replace it |
| `has no .iasm or .veil beside it` | Every `.i` in the repository needs its source |
| `invisible characters are missing or extra` | The `.i` file is damaged. Regenerate it |
| `this is an object file; link it …` | The source uses `.global` or `.extern`. Run `invis-ld` first |
| `not an object file; …` | The linker got a plain program. Add a `.global` line |
| `no module has a .global start` | One module must define `start` and make it global |
| `bad header` | The file starts with a 0 group but isn't a valid image or object |
| `illegal instruction` just past the last one | The program ran off its end. Add `HALT` or `RET` |
| `memory fault` in `RET` or `POP` | More was popped than pushed |
| You want a fresh disk | Delete `images/invisos.img`; `make run` makes a new one |
| `no space left`, or `df` says the disk is nearly full | Type `halt`, then `make enlarge`: [A larger disk](#larger) |
| `InvisOS is running already` | `make run` or the VirtualBox machine is using the disk. Type `halt` there first |
| `InvisOS is saved, not turned off` | Its window was closed with "Save the machine state". Do what the message says; next time type `halt`, or choose "Power off the machine" |
| No sound in VirtualBox on Linux | In the machine's settings choose *PulseAudio* as the host audio driver: *Default* may take ALSA when the sound server is PipeWire |
| VirtualBox can't start `InvisOS` after its disk was moved | Remove the machine in VirtualBox, but keep the files; `make virtualbox` makes a new one |
| A register changed after a call | The function uses it. `PUSH` it before and `POP` it after |
