# Roadmap

Phases come from `PLAN.md` section 12. The acceptance tests (**Done when**) were
drafted during setup, because the plan requires tests but does not define them.
Tick a box only when the work is finished and its test passes.

## Phase 0: language and VM core (2 weeks)

- [ ] Settle Q1-Q8 in `OPEN_QUESTIONS.md` with the owner and record the answers there
- [ ] Assign opcodes in `opcodes.yaml`
- [ ] Assembler: `.iasm` to `.invis`
- [ ] Reference VM: load, decode, execute, halt; illegal-opcode and divide-by-zero traps
- [ ] Minimal linker and debugger with reveal mode
- [ ] Golden-file test harness and `make test`
- [ ] Pre-commit hook that verifies each `.iasm` still produces its committed `.invis`

**Done when:** an invisible Hello World prints its text and exits 0; its `.invis`
contains only the six characters; and disassembling then reassembling it gives
identical bytes.

## Phase 1: memory and processes (4 weeks)

- [ ] VM: page tables, page faults, kernel/user rings, timer interrupt, deterministic mode
- [ ] Boot loader and kernel entry point
- [ ] Physical frame allocator (bitmap and buddy), slab allocator
- [ ] Process creation, context switch, minimal scheduler
- [ ] Copy-on-write and demand paging

**Done when:** two user processes that never yield both make progress; a bad
access kills only the process that made it; a privileged opcode in user mode
traps; and two deterministic runs produce identical traces.

## Phase 2: system calls, console and shell (4 weeks)

- [ ] System call layer and errno values
- [ ] fork, exec, wait, exit, kill, and signals
- [ ] Console driver with ANSI escapes
- [ ] Pipes
- [ ] `/sbin/init` and a shell

**Done when:** a scripted console session boots to the shell, runs a command,
pipes one command into another, and reports a failing command's exit status.

## Phase 3: file system (6 weeks)

- [ ] Disk driver
- [ ] InvisFS: superblock, inodes, directories, extents, symlinks, device nodes
- [ ] File system calls
- [ ] `ls`, `cat`, `cp`, `mkdir`

**Done when:** files created in the shell survive a reboot with the same contents,
a full disk returns `ENOSPC`, and a consistency check of the image finds no errors.

## Phase 4: growth (ongoing)

- [ ] Loadable kernel modules
- [ ] Network stub driver, then a simple TCP/IP stack
- [ ] Shared memory, mailboxes, threads
- [ ] Multilevel feedback queue with real-time priorities
- [ ] Users and login (Q10)
- [ ] Compiler for a C subset or custom language
- [ ] Assembler that runs inside InvisOS (Q11)
- [ ] Optional: file system journaling, VM JIT, capability-based security

**Done when:** the success criteria in `PLAN.md` section 14 are met.
