# The planned system {#planned}

> **Nothing in this chapter is built yet.** It summarises `docs/PLAN.md` as changed by its
> sections 15 and 16 and by the decisions made so far. Details will change when each phase
> begins. Opcode and system call numbers are the exception: those are final. What Phases 1
> and 2 built is in [The kernel](#kernel) and [The shell and programs](#shell).

## The division of work

The plan gives the machine opcodes for jobs such as creating processes and mapping memory,
and also gives those jobs to the kernel. The rule that settles it (question 7): **opcodes are
small hardware steps, and every decision is made by the kernel.** `SPAWN`, for example, only
fills in a block of memory describing a program. Choosing what runs, and when, is kernel code.
Phase 1 followed this rule; [The machine](#machine) says what each opcode does.

## Processes (Phase 4)

- Threads are processes that share an address space, made with `CREATE_THREAD`.
- The round-robin scheduler becomes a multilevel feedback queue, which favours programs that
  use little time, with optional real-time priorities.
- Besides pipes, processes communicate through shared memory and mailboxes.
- With a disk (Phase 3), demand paging can also read a program's pages from its file.

## System calls (Phases 3-4)

Every call has its number already ([System calls](#syscalls)). Those not built yet fail with
`ENOSYS`: the file calls come with the file system in Phase 3, and users, threads, shared
memory, modules and networking in Phase 4.

## Files (Phase 3)

InvisFS is a hierarchical file system on a virtual disk. It has a superblock, a table of inodes,
directories, files stored as *extents* (runs of neighbouring blocks), symlinks and device
nodes. Journaling is optional and comes later.

## Drivers (Phases 3-4)

Drivers are kernel modules in the invisible language: disk, timer and interrupt controller, and
later a network stub and a simple TCP/IP stack. The console driver is built, but linked into
the kernel until modules can be loaded in Phase 4 (question 22). The disk driver can't be
loaded from the disk it drives, so how that starts is still open (question 9).

## Starting up

Today the VM's loader puts the kernel and its programs in memory, and the kernel starts
`/sbin/init` from them (Phase 2). From Phase 3 the kernel mounts the root file system and
finds `/sbin/init` there, and from Phase 4 init starts a login shell.

## Everything invisible (Phase 5)

| Stage | What happens |
| --- | --- |
| 1. Seed | The Rust VM and tools bring up InvisOS. These are Phases 0-4 |
| 2. Tools | Assembler, linker, debugger, compiler and test runner are rewritten and run inside InvisOS |
| 3. VM | The VM is rewritten, and first runs on top of the Rust VM |
| 4. Translator | An invisible program turns invisible programs into x86-64 machine code. Applied to the VM, it makes one that a processor runs directly |
| 5. Rust retired | InvisOS rebuilds all of itself without Rust |

The proof is that a machine without Rust rebuilds everything, and that doing it again with the
results gives byte-for-byte the same files. The finished VM is stored as a machine-code binary,
because that is all a processor can run, but it is generated from invisible source.

## VirtualBox

There are two steps. After Phase 2, an image can hold a minimal Linux that opens the VM full
screen. Booting directly, without Linux, comes with the translated VM in Phase 5.
