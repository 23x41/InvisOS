# The planned system {#planned}

> **Nothing in this chapter is built yet.** It summarises `docs/PLAN.md` as changed by its
> sections 15 and 16 and by the decisions made so far. Details will change when each phase
> begins. Opcode numbers are the exception: those are final. What Phase 1 built is in
> [The kernel](#kernel).

## The division of work

The plan gives the machine opcodes for jobs such as creating processes and mapping memory,
and also gives those jobs to the kernel. The rule that settles it (question 7): **opcodes are
small hardware steps, and every decision is made by the kernel.** `SPAWN`, for example, only
fills in a block of memory describing a program. Choosing what runs, and when, is kernel code.
Phase 1 followed this rule; [The machine](#machine) says what each opcode does.

## Processes (Phases 2-4)

- A process will also have open files and signal handlers. Threads are processes that share an
  address space, made with `CREATE_THREAD`.
- Processes wait for each other, and signals are delivered, from Phase 2.
- The round-robin scheduler becomes a multilevel feedback queue, which favours programs that
  use little time, with optional real-time priorities.
- Processes communicate through pipes, then shared memory and mailboxes.
- With a disk (Phase 3), demand paging can also read a program's pages from its file.

## System calls (Phase 2)

A program puts a call number and arguments in registers and runs `SYSCALL`, as the provisional
calls of Phase 1 already do. About 80 calls in the style of POSIX are planned:

| Group | Calls named in the plan |
| --- | --- |
| Processes | fork, exec, wait, exit, kill |
| Files | open, read, write, close, stat, mkdir, unlink, chdir |
| Memory | brk, mmap, munmap, mprotect |
| Other | time, signals, get_kernel_info, load_module |

Errors use Unix errno values. The exact numbers are still open (question 12).

## Files (Phase 3)

InvisFS is a hierarchical file system on a virtual disk. It has a superblock, a table of inodes,
directories, files stored as *extents* (runs of neighbouring blocks), symlinks and device
nodes. Journaling is optional and comes later.

## Drivers (Phases 2-4)

Drivers are kernel modules in the invisible language: disk, console with ANSI escapes, timer and
interrupt controller, and later a network stub and a simple TCP/IP stack. The disk driver can't
be loaded from the disk it drives, so how that starts is still open (question 9).

## Starting up

Today the VM's loader puts the kernel and its programs in memory, and the kernel runs them
(Phase 1). Later the kernel will mount the root file system and start `/sbin/init`, which
starts a login shell.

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
