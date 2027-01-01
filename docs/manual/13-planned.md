# The planned system {#planned}

> **Nothing in this chapter is built yet.** It summarises `docs/PLAN.md` as changed by its
> sections 15 and 16 and by the decisions made so far. Details will change when each phase
> begins. Opcode and system call numbers are the exception: those are final. What is built so
> far is in [The kernel](#kernel) and [The shell and programs](#shell).

## The division of work

The plan gives the machine opcodes for jobs such as creating processes and mapping memory,
and also gives those jobs to the kernel. The rule that settles it (question 7): **opcodes are
small hardware steps, and every decision is made by the kernel.** `SPAWN`, for example, only
fills in a block of memory describing a program. Choosing what runs, and when, is kernel code.
Phase 1 followed this rule; [The machine](#machine) says what each opcode does.

## Processes (Phase 4)

Threads, the feedback scheduler, shared memory and mailboxes are built. Demand paging could also
read a program's pages from its file, instead of all at once.

## Files (Phase 4)

Journaling is optional: InvisFS is safe without it, because of the order in which it writes.

## Drivers (Phase 4)

[Loadable modules](#modules) and [the network](#network) are built, with a way to the internet.
HTTPS works, with TLS 1.3 and certificate checks (questions 31 and 33).

## A browser (Phase 4)

`medium` shows web pages in a window of the desktop (see [The browser](#browser)), without JavaScript (question 34).
`docs/MEDIUM.md` has the design, in six steps, which are all done: fetching pages, reading HTML, the window, forms with cookies, pictures and some CSS.
Page layout came after them. The [clock](#curfew) goes by the network, and [`tidings`](#news) reads news, [`raven`](#mail) reads mail, and with [`coven`](#chat) one can chat. [`relic`](#relics) fetches more programs, and [`rebirth`](#rebirth) a new InvisOS. The [firewall](#ward) turns away what nobody asked for. [IPv6](#six) works by itself where there is a router for it.

## Everything invisible (Phase 5)

| Stage | What happens |
| --- | --- |
| 1. Seed | The Rust VM and tools bring up InvisOS. These are Phases 0-4 |
| 2. Tools | Assembler, linker, debugger, compiler and test runner are rewritten and run inside InvisOS. The first two and the compiler exist already |
| 3. VM | The VM is rewritten, and first runs on top of the Rust VM |
| 4. Translator | An invisible program turns invisible programs into x86-64 machine code. Applied to the VM, it makes one that a processor runs directly |
| 5. Rust retired | InvisOS rebuilds all of itself without Rust |

The proof is that a machine without Rust rebuilds everything, and that doing it again with the
results gives byte-for-byte the same files. The finished VM is stored as a machine-code binary,
because that is all a processor can run, but it is generated from invisible source.

## A desktop, and more Veil

InvisOS [boots in VirtualBox](#virtualbox) already, and has [a display and a mouse](#display). [The desktop](#desktop)
`seance`, with fog and windows that fade, is done. The programs and their library, the assembler and the linker included, are in Veil now, and so are the drivers and the kernel. `docs/GHOST.md` has the
plan.
