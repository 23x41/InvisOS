# InvisOS

An operating system written in a language whose source is only three zero-width
Unicode characters, running on a custom VM. Four characters make
one group: opcodes 0-79 take one group, 80-159 take `>>>>` and then a second group.

**Status: Phases 0-3 are done.** The tools and VM work, and an invisible kernel boots from
a disk to an invisible shell: system calls, pipes, signals, InvisFS and file utilities.
**Phase 4 is in progress** in the order of Q28: users and login, the assembler and
linker that run inside InvisOS, processes (threads, shared memory, mailboxes, the
scheduler), loadable kernel modules, networking (Q29), which is automatic (Q31), and the compiler
for Veil (Q30), written in Veil, are done, and so are booting in VirtualBox without Linux, the display, the mouse and terminals. Old code is in Veil too (part 4 of `docs/GHOST.md`, Q32): programs, library, drivers and kernel. HTTPS (Q33, `docs/HTTPS.md`) is done too, and so is a browser,
`medium` (Q34, `docs/MEDIUM.md`), in six steps: fetching pages, reading HTML, the window, forms with cookies, pictures and some CSS, and so is part 3 of
`docs/GHOST.md`, the desktop `seance`, and the VM's floating point.

## Start here

1. `docs/PLAN.md`: the owner's plan and the source of truth. Sections 1-14 are the
   original, word for word; sections 15 and 16 were added at the owner's request and
   win where they differ. Do not edit it unless the owner asks.
2. `docs/OPEN_QUESTIONS.md`: gaps in the plan. Q1-Q13, Q16-Q37 and Q39 are decided. Other
   recommendations are not approved; settle them before the phase that needs them.
3. `docs/ROADMAP.md`: phases and acceptance tests. Work in order and tick a box
   only when its test passes.
4. `docs/ISA.md`: encoding, modes, paging, traps, context blocks, boot, flags, devices,
   assembly syntax and file formats. Keep it up to date.
5. `docs/LANGUAGE.md`: Veil, the language of the compiler. Keep it up to date.
6. `docs/manual/`: the chapters of `MANUAL/InvisOS_Manual.pdf`, which explains the whole
   project. Chapters 3, 7, 8 (the kernel) and 9 (the shell and programs) are the quickest
   way to understand the code.
7. Run `make check` and `make test`.

## Rules

- **End goal: all code is invisible, including the tools and the VM** (`docs/PLAN.md`
  section 15). The Rust crates are a temporary seed. Keep them small, simple and
  free of dependencies, because each one will be rewritten in the invisible language.
- Kernel, drivers and userspace are written in Veil, whose source is invisible (Q32), and so is everything new,
  where Veil can do it. What it can't say, and most tests, are visible `.iasm` assembly. Both become
  `.i`. Commit source and `.i` side by side.
- **Veil** (`.veil`) has no visible source. Read with `python3 scripts/veil.py show FILE`, write with
  `python3 scripts/veil.py hide READABLE FILE.veil`, then `make invis`, which boots InvisOS and runs its
  compiler, `userspace/bin/manifest.veil` (`scripts/manifest.py`). The committed `manifest.i` is what compiles the
  next one, so never commit one that `make test` doesn't pass; before the compiler uses a new feature, it must have learned
  it in an earlier `manifest.i`. A `.veil` file in a `lib/` that begins with
  `grave ADDRESS` is a module of the library with its variables from there on; the others are only for `summon`.
  In `kernel/`, `drivers/` and `modules/` a module begins with `grave` alone; `kernel.veil` and `packets.veil` are only for `summon`.
  The new kernel is made by the committed one, so never commit a kernel that `make test` doesn't pass either.
- Never edit a `.i` file by hand or open it in a formatter. Regenerate it.
- Keep the VM's core (decode, execute, memory, traps) separate from the code that
  talks to the screen, keyboard, disk and clock. The core must not depend on a host
  operating system (`no_std`), so that InvisOS can later boot without Linux.
- `opcodes.yaml` is the only place opcodes are defined. The assemblers and the VM must
  all derive from it; never copy the table by hand.
- There are two assemblers and two linkers: `crates/invis-asm` and `invis-ld`, and
  `userspace/bin/asm.veil` and `ld.veil`, which run inside InvisOS. They must accept the same
  source and write the same bytes (`tests/disk/rebuild`). Change both together.
- `syscalls.yaml` is the only place system calls, errors and signals are defined.
  `scripts/syscalls.py` (run by `make invis`) generates `include/syscalls.inc`,
  `kernel/syscall_table.inc`, `userspace/lib/calls.iasm`, `calls.veil`, `numbers.veil` and `errors.veil`, from
  `opcodes.yaml` `userspace/lib/opcodes.veil`, and from `include/invisfs.inc` `userspace/lib/invisfs.veil`; never edit those.
  `syscalls.yaml` also has the constants that calls use. Numbers
  never change. A call's `phase` says when it is built, `built` the last built phase, and
  `early` the calls of the next one that are built already.
- The machine may stop between any two disk writes (Q25). Keep the order of writes in
  `docs/ISA.md`; `tests/disk/stop` checks it. The layout is in `include/invisfs.inc`, and on
  purpose also, separately, in `scripts/check_disk.py`.
- **Keep the manual current.** Every major change (behaviour, commands, formats, layout,
  decisions, phase progress) updates the affected chapters in `docs/manual/` in the same
  commit, followed by `make manual`. Chapter 11 says which chapter covers what. Never edit
  the PDF itself, and describe only what works as working.
- In visible files, write the three characters as `<`, `v` and `>` or as `\u{200B}`
  escapes, never as the raw characters. Nobody can see them in review.
- Read invisible bytes with `invis-dbg --reveal FILE`, or `xxd`; Veil with `scripts/veil.py show`.

## Layout

| Path | Contents |
| --- | --- |
| `opcodes.yaml` | Alphabet, category ranges, opcode table (final; only add to it) |
| `syscalls.yaml` | System calls, errors and signals (numbers final; only add) |
| `include/` | For the kernel and programs: generated `syscalls.inc`, and `invisfs.inc`, the disk layout |
| `crates/invis-isa` | Opcode table generated from `opcodes.yaml`, encoding (`no_std`) |
| `crates/invis-vm` | Virtual machine: `lib.rs` is the `no_std` core, `main.rs` the Linux host |
| `crates/invis-box` | The VM's other host: boot code and drivers for VirtualBox and QEMU, without Linux, and guests (AMD-V). A workspace of its own; run cargo in its directory |
| `crates/invis-asm` | Assembler |
| `crates/invis-ld` | Linker |
| `crates/invis-dbg` | Debugger |
| `kernel/` | The kernel; `kernel.veil` holds the shapes and numbers its modules share. About 400 lines stay assembly: `entry.iasm`, `exports.iasm`, `veil.iasm` |
| `drivers/` | Drivers of terminals, the screen, sound and disks, linked into the kernel |
| `modules/` | Drivers loaded at run time: object files, installed as `/lib/modules/NAME` |
| `userspace/` | `sbin/` (init, login, setup, mkfs, fsck, enlarge and more), `bin/` programs and `lib/`, the library each links with |
| `userspace/man` | The pages that `man` shows, made by `scripts/manpages.py` from the first comment of each program and from the manual; never edit those. Installed in `/lib/man` |
| `userspace/songs` | Songs for `elegy` and `dirge`, installed in `/lib/songs` |
| `tests/debugger/` | Debugger sessions with their expected output |
| `tests/golden/`, `tests/acceptance/` | Golden-file tests, per-phase acceptance programs |
| `tests/system/` | User programs booted under the kernel, with expected output |
| `tests/screen/` | Scripts for the keyboard and pointer, with the expected pictures of the screen |
| `tests/session/` | Keys typed at the booted shell, with the expected screen |
| `tests/box/` | The test program of `scripts/guest_test.py` |
| `tests/tether/` | The test program of `scripts/tether_test.py` |
| `scripts/net_test.py` | Two VMs joined by a cable that damages frames, with a DHCP server; part of `make test` |
| `scripts/ward_test.py` | The firewall, with packets made by hand, between two VMs with that cable; part of `make test` |
| `scripts/six_test.py` | IPv6 between two VMs with that cable, with a router and a far server of its own; part of `make test` |
| `scripts/ouija_test.py` | Every command of `ouija`, between two VMs with that cable; part of `make test` |
| `scripts/tether_test.py` | `userspace/lib/tether.veil`, which games for two use, between two VMs with that cable; part of `make test` |
| `scripts/enlarge_test.py` | `/sbin/enlarge`, stopped after every disk write; part of `make test` |
| `scripts/rebirth_test.py`, `scripts/rebirth_box_test.py` | `/sbin/rebirth` with good and bad releases, stopped after disk writes, and once in QEMU on `crates/invis-box`; part of `make test` |
| `scripts/guest_test.py` | Guests, in QEMU on `crates/invis-box`; part of `make test`, skipped without KVM on an AMD processor |
| `scripts/sound_test.py` | The AC'97 card of `crates/invis-box`, in QEMU, sample by sample; part of `make test`, skipped without KVM |
| `scripts/systems_test.py` | CATG64 and PwnSlopSy as guests; part of `make test`, skipped without `images/guests.img` or `INVISOS_GUESTS` |
| `scripts/internet_test.py` | Boots like `make run`, with and without `passt`, and downloads; has `https` servers of its own that `get` must trust or refuse; run by hand, it needs a connection |
| `scripts/signatures.py` | Makes the cases of `tests/disk/signatures` with OpenSSL (Python's `cryptography`); run by hand, only to add some |
| `scripts/certificates.py` | Makes the cases of `tests/disk/certificates`, with real chains and OpenSSL's opinion; run by hand, it needs a connection |
| `scripts/conversations.py` | Makes the cases of `tests/disk/conversations`: TLS recorded with OpenSSL, and a server that breaks rules; run by hand, only to add some |
| `scripts/crumbs.py` | Makes the cases of `tests/disk/crumbs`: which cookies Chromium sends on made-up visits; run by hand, only to add some |
| `scripts/caskets.py` | Makes the archives of `tests/disk/caskets`, and damaged ones to look for crashes with; run by hand, only to change them |
| `scripts/likeness.py` | Makes the cases of `tests/disk/likenesses`: PNG and JPEG pictures, with Pillow's pixels; run by hand, only to change them |
| `scripts/palls.py` | Makes the cases of `tests/disk/palls`: random pages with style sheets, and how Chromium shows each element; run by hand, only to change them |
| `scripts/hems.py` | Makes the cases of `tests/disk/hems`: random pages of boxes, and where Chromium puts each picture; run by hand, only to change them |
| `scripts/missives.py` | Makes the letters of `tests/disk/missives`, with what Python's `email` package reads in them; run by hand, only to change them |
| `scripts/knells.py` | Makes the cases of `tests/disk/knells`: WAV files, and what `dirge -o` must make of each; run by hand, only to change them |
| `scripts/pages.py` | Makes the trees of `tests/disk/skeletons` with `html5lib`, and the tables of `signs.veil`; run by hand |
| `packages/` | Programs that aren't part of InvisOS: `NAME/` has `NAME.veil`, `NAME.i`, `about` (version, then one line), `root/`, other files by their paths, and maybe `library`, modules of `userspace/lib` to bring along |
| `reliquary/` | What `relic` downloads from GitHub's `main`: packed files and the signed list, made by `make reliquary`; never edit those |
| `rebirth/` | The last release of InvisOS, which `/sbin/rebirth` downloads the same way, made by `make rebirth`; never edit it. It is a release, so it may be older than the source |
| `userspace/etc/trust` | The authorities for HTTPS, made by `make trust` from Debian's `ca-certificates`; installed as `/etc/trust` |
| `scripts/virtualbox_test.py` | Boots a temporary VirtualBox machine and types at it; run by hand, it needs a connection |
| `scripts/virtualbox_sound_test.py` | Records what the sound card of a temporary VirtualBox machine plays, and looks for gaps; run by hand |
| `tests/disk/` | Sessions that boot several times from one disk, checked after each |
| `docs/manual/` | Manual chapters, figures and style (Markdown) |
| `MANUAL/` | The generated manual, committed |
| `images/` | `invisos.img`, the disk of `make run` (ignored by git) |
| `build/` | `make kernel` and `make userspace` output (ignored by git) |
| `scripts/` | Check, test and assemble scripts |

The `.iasm` and `.i` extensions were chosen during setup; the plan names none.
If you change them, update `.gitattributes` and `.editorconfig` too.

## Commands

- `make check`: tools present, `opcodes.yaml` valid, workspace compiles
- `make test`: unit tests, golden files and acceptance programs
- `make invis`: regenerate every `.i` from its `.iasm` or `.veil`, and the pages of `man`; run it after changing the manual too
- `make kernel`: link the kernel into `build/kernel.i`
- `make userspace`: link each program with the library into `build/root`
- `make run`: boot InvisOS from `images/invisos.img` to `login`, installing it there if
  need be, with a network through `passt` if that is installed; Ctrl-] stops the VM. `scripts/boot.sh single=/dev/null` gives a root shell;
  `--offline` leaves the network out
- `make enlarge SIZE=512M`: make that disk larger (256M if not given) and keep every file; the old one stays as `images/invisos.img.before`
- `make virtualbox`: boot in VirtualBox from the same disk, in a machine called `InvisOS`, made if there is none
- `make ova`: make `build/InvisOS.ova`, a VirtualBox machine with a new disk and no accounts, for GitHub's releases
- `make reliquary`: publish `packages/`; raise the version in `about` first. It needs the owner's key, `~/.config/invisos/reliquary.pem`, which never goes into the repository
- `make rebirth ABOUT="what is new"`: publish the kernel, programs and source as they are, for `/sbin/rebirth`; only after `make test`. It needs the same key. If the kernel needs more of the VM than the last `.ova` has, raise `MACHINE` in `starter.rs`
- `make trust`: renew `userspace/etc/trust`, when Debian's `ca-certificates` is newer
- `make manual`: rebuild `MANUAL/InvisOS_Manual.pdf`; needs Python-Markdown and WeasyPrint
- `make hooks`: turn on the pre-commit hook, once per clone
- `make build`: build the crates
- `make clean`: remove build output

An acceptance program `NAME.iasm` needs `NAME.expected` (exact output, exit status 0)
or `NAME.trap` (expected trap message) beside it.
A directory `NAME/` of modules is linked first, with any files `NAME/link` lists.
A system test `tests/system/NAME/` holds user programs (linked at `0x1_0000`, booted in
name order) and `tests/system/NAME.expected`; it runs twice and the traces must match.
A session test `tests/session/NAME.input` is typed at the shell, a line whenever the
machine is idle; `NAME.expected` is the screen, and programs in `NAME/` become `/test/FILE`. With `NAME.sound` it has a sound card, and what it played must have that checksum.
A screen test `tests/screen/NAME.script` types, points and takes pictures at fixed times; `NAME/` has its programs and the
expected pictures (`scripts/picture.py --save` makes one; look at it first), and `NAME.expected` is the console's output. Lines `# disk` and `# accounts` in the script
boot it from a disk and to the login, `# packages` installs those of `packages/`, and `# sound` gives it a sound card. Use `seance calm`: without it the fog is in the picture.
A disk test `tests/disk/NAME/` has `1.input`, `2.input`...: a boot each, from one disk.
Optional: programs (installed as `/test/FILE`), `files/` (as they are, as `/test/files/FILE`), `modules/` (kernel modules, as `/test/modules/FILE`), `blocks` (disk size), `accounts` (boot to
`login`; otherwise the boot module `single` gives a root shell), `sources` (the programs'
source is in `/src`), `packages` (those of `packages/` are installed), `again` (installed again before each later boot) and `everywhere` (also stop
the first boot after every disk write, then type this file). `NAME.expected` is all the output.
Shared assembly goes in `.inc` files, never `.iasm`, so it isn't assembled on its own.

## Environment

Checked 2026-12-13: Rust/Cargo 1.95.0 (Debian packages, no rustup), Python 3.14.7
with PyYAML 6.0.3, git 2.53.0, GNU Make 4.4.1. `cargo fmt` and `cargo clippy` are
not installed; ask the owner before installing system packages.
The crates have no outside dependencies, and `make check` runs offline.
The git remote is `origin`, the public GitHub repo `23x41/InvisOS`, branch `main`.
