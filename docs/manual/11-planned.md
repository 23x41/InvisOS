# The planned system {#planned}

> **Nothing in this chapter is built yet.** It summarises `docs/PLAN.md` as changed by its
> sections 15 and 16 and by the decisions made so far. Details will change when each phase
> begins. Opcode numbers are the exception: those are final.

## The division of work

The plan gives the machine opcodes for jobs such as creating processes and mapping memory,
and also gives those jobs to the kernel. The rule that settles it (question 7): **opcodes are
small hardware steps, and every decision is made by the kernel.** `SPAWN`, for example, only
fills in a block of memory describing a program. Choosing what runs, and when, is kernel code.

{{section:docs/ISA.md#Kernel opcodes}}

## Memory (Phase 1)

- Each process has its own 48-bit address space of 4 KiB pages. Addresses from
  `0x8000_0000_0000` up belong to the kernel, and the upper 16 bits of a pointer must be zero
  (question 13).
- Multilevel page tables, with a page fault for missing or forbidden access.
- *Copy-on-write*: after a fork, two processes share pages until one of them writes.
- *Demand paging*: a page gets real memory only when it is first used.
- The kernel keeps a bitmap of free frames, a buddy allocator for larger blocks and a slab
  allocator for its own objects.

## Processes (Phases 1-4)

- A process has its own page tables, open files, signal handlers and priority. Threads are
  processes that share an address space.
- A timer interrupt lets the kernel switch programs even if one never gives up the processor.
- When a trap or interrupt arrives, the VM itself saves all registers to the *context block*
  named by a control register and switches to the kernel's stack (question 16). Otherwise the
  kernel would need a free register to say where to save them, and none is free.
- The scheduler starts out minimal and later becomes a multilevel feedback queue, which favours
  programs that use little time, with optional real-time priorities.
- Processes communicate through pipes, then shared memory and mailboxes.

## System calls (Phase 2)

A program puts a call number and arguments in registers and runs `SYSCALL`. The kernel does the
work and returns with `SYSRET`. About 80 calls in the style of POSIX are planned:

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

A boot loader puts the kernel image in memory, sets up the first page tables and jumps to the
kernel. The kernel prepares memory, the scheduler and the root file system, then starts
`/sbin/init`, which starts a login shell.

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
