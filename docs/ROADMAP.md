# Roadmap

Phases 0-4 come from `PLAN.md` section 12 and Phase 5 from section 15. The acceptance tests (**Done when**) were
drafted during setup, because the plan requires tests but does not define them.
Tick a box only when the work is finished and its test passes.

## Phase 0: language and VM core (2 weeks)

- [x] Settle Q1-Q8 in `OPEN_QUESTIONS.md` with the owner and record the answers there
- [x] Assign opcodes in `opcodes.yaml`
- [x] Assembler: `.iasm` to `.i`
- [x] Reference VM: load, decode, execute, halt; illegal-opcode and divide-by-zero traps
- [x] Minimal linker
- [x] Debugger with reveal mode
- [x] Golden-file test harness and `make test`
- [x] Pre-commit hook that verifies each `.iasm` still produces its committed `.i`

**Done when:** an invisible Hello World prints its text and exits 0; its `.i`
contains only the three characters; and disassembling then reassembling it gives
identical bytes.

## Phase 1: memory and processes (4 weeks)

- [x] VM: page tables, page faults, kernel/user rings, timer interrupt, deterministic mode
- [x] Settle Q13 and Q16 in `OPEN_QUESTIONS.md` with the owner
- [x] Settle Q17-Q20, which came up while building it
- [x] Boot loader and kernel entry point
- [x] Physical frame allocator (bitmap and buddy), slab allocator
- [x] Process creation, context switch, minimal scheduler
- [x] Copy-on-write and demand paging

**Done when:** two user processes that never yield both make progress; a bad
access kills only the process that made it; a privileged opcode in user mode
traps; and two deterministic runs produce identical traces.
These are the system tests `preempt`, `faults` (which includes the privileged opcode),
and the trace comparison that every system test makes.

## Phase 2: system calls, console and shell (4 weeks)

- [x] Settle Q12 and Q21-Q23 in `OPEN_QUESTIONS.md` with the owner
- [x] System call layer and errno values
- [x] fork, exec, wait, exit, kill, and signals
- [x] Console driver with ANSI escapes
- [x] Pipes
- [x] `/sbin/init` and a shell

**Done when:** a scripted console session boots to the shell, runs a command,
pipes one command into another, and reports a failing command's exit status.
These are the session tests `tour` and `shell`; `signals` covers signals and errors.

## Phase 3: file system (6 weeks)

- [x] Settle Q9 and Q24-Q26 in `OPEN_QUESTIONS.md` with the owner
- [x] A kernel stack per process
- [x] Disk driver
- [x] InvisFS: superblock, inodes, directories, extents, symlinks, device nodes
- [x] File system calls
- [x] `ls`, `cat`, `cp`, `mkdir`
- [x] `mkfs` and `fsck`
- [x] `enlarge`, for a disk that has become larger: `scripts/enlarge_test.py`

**Done when:** files created in the shell survive a reboot with the same contents,
a full disk returns `ENOSPC`, and a consistency check of the image finds no errors.
These are the disk tests `reboot` and `full`, with `scripts/check_disk.py` after every boot.
`stop` adds that the machine can stop after any disk write without harm.

## Phase 4: growth (ongoing)

- [x] Settle Q10, Q27 and Q28 in `OPEN_QUESTIONS.md` with the owner; Q28 gives the order
- [x] Loadable kernel modules: the disk test `drivers` (loading, unloading, at boot, a device
      whose users wait, and modules that must be refused)
- [x] Network stub driver, then a simple TCP/IP stack: the session test `sockets` (pings,
      datagrams and streams within one machine), and `scripts/net_test.py` (two machines, with a name
      lookup and files sent both ways while every tenth frame is lost or damaged)
- [x] The real network, through the helper program `passt` (Q29): `scripts/internet_test.py`, run by
      hand since it needs a connection (ping, a name lookup and a download)
- [x] Shared memory, mailboxes, threads: the session test `processes`, and the disk test
      `threads` (files used by several threads at once, and by threads that are ended)
- [x] Multilevel feedback queue with real-time priorities: the session test `processes`
      (sleepers wake on time while others compute, `nice`, and real time)
- [x] Users and login (Q10): the disk tests `users` (who may do what), `accounts` (login,
      `su`, `passwd`, `adduser`) and `setup` (the first boot, stopped after every write)
- [x] Automatic networking (Q31): online after `make run`, with an address from DHCP:
      `scripts/net_test.py` (with a DHCP server that ignores the first questions), and by hand
      `scripts/internet_test.py` (no settings, and a boot without `passt`)
- [x] The compiler for Veil (Q30, `docs/LANGUAGE.md`), written in Veil: the disk test `rebuild`
      makes it again from its own source, byte for byte the same, and so `wc`, `head`, `cmp` and
      `rebuild`, which are now in Veil; the session test `veil` tries the language, and the disk test `veil`
      its mistakes, hiding, and the editor
- [x] Assembler that runs inside InvisOS (Q11), and a linker: the disk test `rebuild`
      makes every program again from `/src`, byte for byte the same as the Rust tools do
- [x] VirtualBox, without Linux (Q32, `docs/GHOST.md` part 1): `scripts/virtualbox_test.py`, run by hand since it needs
      VirtualBox and a connection (the first boot, files, every sign on the keyboard, the network, a
      restart, turning off, and a sound disk)
- [x] A faster VM, a display device, a mouse, and a line editor for each terminal (`docs/GHOST.md` part 2): the screen test
      `draw` (pictures, pixel for pixel), the session test `terminals` (two shells at once, hanging up), and
      `scripts/virtualbox_test.py`, which must show the same pictures
- [x] The desktop, `seance`, in Veil (`docs/GHOST.md` part 3), with the login, terminals, files and a clock: the screen tests
      `closing`, `scrolling` and `looking`, and the owner tried it in VirtualBox (accepted 2026-12-18)
- [x] The programs and the library in Veil, `asm` and `ld` included (`docs/GHOST.md` part 4, steps 1 to 4): the tests that were there
      before give the same output, but for sizes, times and free memory, and `rebuild` makes the same bytes
- [x] The drivers, the modules and the kernel in Veil (`docs/GHOST.md` part 4, step 5): the tests that were there
      pass, with the modules of `drivers` in Veil too
- [x] HTTPS in Veil (Q31, Q33, `docs/HTTPS.md`): TLS 1.3 with certificate checks, used by `get`
    - [x] Hashes and the cipher: the session test `secrets`
    - [x] Big numbers, key exchange and signatures: the disk test `signatures`
    - [x] Certificates, and `make trust`: the disk test `certificates`
    - [x] TLS itself: the disk test `conversations`
    - [x] `get`: the disk test `errands`, and `scripts/internet_test.py`, run by hand since it needs a connection
- [x] A browser, `medium`, in Veil (Q34, `docs/MEDIUM.md`)
    - [x] Fetching: `errand`, which `get` uses too: the disk test `errands`
    - [x] Reading HTML: the disk test `skeletons`
    - [x] The window, with links and tables: the screen test `reading`
    - [x] Forms and cookies: the screen test `asking`, the disk tests `errands` and `crumbs`
    - [x] Pictures: the screen test `portraits`, the disk test `likenesses`
    - [x] Some CSS: the disk test `palls`, the screen test `styles`
    - [x] Margins, widths and `float`: the disk test `hems`, the screen test `columns`
- [x] Floating-point opcodes in the VM: `tests/acceptance/float`, and the unit tests of `crates/invis-vm/src/float.rs`
- [x] The network tool `ouija` in Veil (Q35)
    - [x] `call`, `listen`, `knock`, `relay` and `serve`: `scripts/ouija_test.py`
    - [x] `trace`, with `OPTION_HOPS` in the kernel: `scripts/ouija_test.py`, with a made-up way of four machines,
      and the session test `sockets`
- [x] Other operating systems as guests (Q36), in PCs with an AMD processor
    - [x] The device, in `docs/ISA.md`, and the VM's side of it: the unit tests of `crates/invis-vm`
    - [x] The guests themselves in `crates/invis-box`: `scripts/guest_test.py`
    - [x] `possess`, with all devices of their PCs in Veil: `scripts/guest_test.py`
    - [x] Stops a second measured: fast enough to leave the timer and the interrupt controllers in Veil
    - [x] CATG64 and PwnSlopSy, alone and together: `scripts/systems_test.py`
    - [x] A network card for each guest, and a switch in the driver: both tests
- [ ] Sound, games and more programs (Q37)
    - [x] Stretched pictures: the unit tests of `crates/invis-vm`, the screen test `stretch`
    - [x] Real numbers in Veil: the session test `reals`
    - [x] Keys that go down and up, and a library for games: the screen test `revels`
    - [x] The sound card and the driver that mixes: the session test `chorus`, `scripts/sound_test.py`
    - [x] Sound without gaps while other programs compute: the session test `crowded`
    - [x] A synthesizer, and songs with `dirge`: the session test `hymn`
    - [x] The first games, `serpent` and `crypts`: the screen test `revels`
    - [x] Volume in the desktop, and quiet sounds of its own: the screen test `volume`
    - [x] Playing WAV files and making them, with a list and a picture of the sound: the disk test `knells`, the screen test `player`
    - [x] Sound tried in VirtualBox: `scripts/virtualbox_sound_test.py`, by hand
    - [x] A tracker, `requiem`, and a piano, `ivory`: the screen test `composer`
    - [x] A sound when the machine starts: recorded in VirtualBox, by hand
    - [x] A music player, `elegy`, and fourteen more songs: the screen test `listening`
    - [x] Quiet games, `cairn`, `omens`, `patience` and `regicide`: the screen test `pastimes`, and `crowns` for the rules of chess
    - [x] A level editor, `sexton`: the screen test `digging`
    - [x] Two players over the network, in `serpent` and `regicide`: the screen tests `tied` and `rivals`, and `scripts/tether_test.py`
    - [x] Triangles with textures, depth, light and fog as a command of the display: the unit tests of `crates/invis-vm`
    - [x] Things in space: a race, `hearse`, and a viewer of models, `effigy`: the screen tests `race` and `statues`
    - [x] The shell: quotes, variables, patterns, conditions, loops, jobs, scripts and history: the disk test `sayings`
    - [x] Its tools, from `grep` to `gzip`, and `man` with the manual: the disk test `tools`, the screen test `leafing`
    - [x] Settings, with colours, sizes, keyboards and time zones: the screen test `guises`, the disk test `guises`, and the session test
      `meridians` (when clocks change in each city, compared once with Python's time zones)
    - [x] The desktop: halves and sizes of windows, four places, copying and pasting, a menu, sayings, pictures of the screen, what is
      behind it, and a lock: the screen test `places`
    - [x] Tools for the desktop: a calculator, notes, a calendar with alarms, a sheet of numbers, drawing, pictures, archives and what
      runs: the screen tests `figures`, `scribbles` and `easel`, the session test `reckonings` and the disk test `caskets`
    - [x] Files: search, also in what is invisible, a bin, pulling them into other windows, and what is in them: the screen tests `burying` and `pulling`
    - [x] The browser: history, bookmarks and downloads
    - [x] Tabs in the browser, which load at the same time and keep what is typed into forms: the screen test `tabs`
    - [x] Time from the network, `curfew`: the disk test `hours`, and `scripts/net_test.py`
    - [x] News, RSS and Atom, `tidings`: the disk test `tidings`, the screen test `gossip`
    - [x] A chat (IRC), `coven`: the screen test `coven`
    - [x] Reading mail (IMAP), `raven`: the disk test `missives`, the screen test `raven`
    - [x] A firewall in the kernel, `ward`: `scripts/ward_test.py`
    - [x] IPv6: `scripts/six_test.py`, and the disk test `abodes`
    - [x] More programs, signed, from the repository, `relic`: the disk tests `relics` and `reburial`, the screen test `unearthed`
    - [x] A course in Veil, `apprentice`: the disk test `lessons`
    - [x] System updates that can be undone, `rebirth`: `scripts/rebirth_test.py` and `scripts/rebirth_box_test.py`
    - [x] More processes, sockets, shared memory and memory: the session test `multitude`
    - [ ] The rest of the internet; the rest of the kernel; hardware
- [ ] Optional: file system journaling, VM JIT, capability-based security

**Done when:** the success criteria in `PLAN.md` section 14 are met.

## Phase 5: everything invisible (required)

Stages are defined in `PLAN.md` section 15. Stage 1 is Phases 0-4.

- [ ] Stage 2: assembler and linker, finishing those started in Phase 4 (the disassembler,
      and the kernel built inside InvisOS)
- [ ] Stage 2: debugger and test runner (the compiler exists since Phase 4)
- [ ] Stage 3: VM in the invisible language, running on the Rust VM
- [ ] Stage 4: translator from invisible programs to x86-64 machine code
- [ ] Stage 4: translated VM boots InvisOS without the Rust VM
- [ ] The translated VM takes the place of `crates/invis-box`, which boots in VirtualBox since Phase 4:
      boot code and drivers without Rust (Q15). Test: `scripts/virtualbox_test.py`
- [ ] Stage 5: full rebuild without Rust, then remove the Rust crates

**Done when:** each rewritten tool gives the same output as its Rust version on every
golden-file test; the invisible VM passes the same acceptance tests as the Rust VM;
and, on a machine without Rust, InvisOS rebuilds all of itself twice with
byte-for-byte identical results.
