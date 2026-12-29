# Overview {#overview}

InvisOS is an operating system project with one unusual rule: its source code is written
in a programming language you can't see. The language has three characters, all of them
zero-width Unicode characters, so every source file looks empty in an editor.

It is an esoteric project, but a serious one. The goal is a small Unix-like system,
roughly comparable to early Minix, with processes, virtual memory, a file system, drivers,
networking and a multi-user shell. In the end **all** of its code will be invisible,
including the assembler, linker, debugger, compiler and the virtual machine that runs it.

> **Where the project is today.** Phases 0 to 3 are done: the language, the tools, a
> virtual machine, and an invisible kernel that boots from a disk to an invisible shell, with
> files, pipes, signals and the usual small utilities. Phase 4 has begun: there are users, with
> passwords and file permissions, InvisOS can rebuild its own programs from source with its
> own assembler and linker, programs can use threads, shared memory and mailboxes,
> drivers can be loaded while the system runs, and it can use the internet. A
> compiler is still a plan, described in chapter 13.

## Who this manual is for

It is written for three readers: a newcomer who has never seen the project, the developer
coming back after a break, and an AI agent starting a fresh session.

| If you want to | Read |
| --- | --- |
| Understand the idea | This chapter and [How it fits together](#architecture) |
| Build it and run a program | [Getting started](#getting-started) |
| Write invisible programs | [The language](#language), [The machine](#machine) and [Writing programs](#programming) |
| Understand the kernel | [The kernel](#kernel) |
| Use the shell, or write a program for InvisOS | [The shell and programs](#shell) |
| Change the tools | [Inside the tools](#tools), [Testing](#testing) and [Development guide](#development) |
| Know what comes next | [The planned system](#planned) and [Roadmap](#roadmap) |
| Know why something is the way it is | [Decisions and open questions](#decisions) |
| Look something up | The appendices |

## What works and what doesn't

| Part | State |
| --- | --- |
| Instruction set | Final: {{assigned}} opcodes assigned, {{free}} free. Existing ones will not change |
| Assembler and disassembler | Work for every opcode |
| Linker | Works, at any base address |
| Virtual machine | Runs {{running}} of the {{assigned}} opcodes, with page tables, kernel and user modes, traps, a timer, up to four disks, a network card and a deterministic mode |
| Debugger | Works: stepping, breakpoints, registers, memory, listing, reveal |
| Kernel | Boots; preemptive scheduling with priorities, threads, shared memory, mailboxes, copy-on-write, demand paging, pipes and signals; ends faulty programs. See [The kernel](#kernel) |
| System calls | {{syscalls-built}} of {{syscalls-listed}} built; the numbers are final. See [System calls](#syscalls) |
| Terminals | Work: line editing, echo, Ctrl-C, raw mode, for the console and for terminals that programs make |
| Display and mouse | Work: programs draw through `/dev/screen`. See [The display and the pointer](#display) |
| Desktop | Login, terminals, files and a clock. See [The desktop](#desktop) |
| Shell and utilities | Work: quotes, variables, patterns, pipelines, redirection, conditions, loops, background jobs and scripts, with history and Tab completion, and programs such as `ls`, `grep`, `find`, `less`, `tar` and `man`. See [The shell and programs](#shell) |
| Disk, file system | Work: files, directories, links, device nodes, mounting. A sudden stop does no harm. See [The file system](#filesystem) |
| Users | Work: login, passwords, permissions, `su`. See [Users](#users) |
| Assembler and linker inside InvisOS | Work: `rebuild` makes every program again from `/src`. See [Rebuilding InvisOS](#rebuild) |
| Loadable kernel modules | Work: `/dev/zero` is one. See [Loadable modules](#modules) |
| Networking | Works, between machines on one computer and to the internet, which a machine finds by itself: TCP, UDP, ping, names, and web downloads with or without encryption (HTTPS). See [Networking](#networking) |
| Compiler | Works: programs in Veil, a language of our own whose source is invisible. It is written in Veil, and makes itself. See [Writing in Veil](#writing-veil) |
| Floating point | Works in the VM: 64-bit IEEE 754 numbers in the general registers. Veil doesn't use them yet. See [Floating point](#float) |

## Why there is a virtual machine

No processor understands the invisible language, so something has to interpret it. That is
the InvisOS virtual machine (VM), a 64-bit computer made of software. It begins as a Rust
program on Linux. The rest of the toolchain is also Rust, for the same reason: nothing can
run invisible code until these tools exist.

The Rust code is a *temporary seed*. Phase 5 rewrites each tool, and then the VM, in the
invisible language. A translator then turns the invisible VM into x86-64 machine code, so
that a real processor can run it and Rust is no longer needed. That plan explains many
choices in the code: it is kept small, plain and free of dependencies because every line
will have to be written again.

## Is the code hidden for secrecy?

No. The encoding is public and the tools reveal it in one command. It is an esoteric
language, not encryption. For day-to-day work, every invisible file (`.i`) has a readable
assembly file (`.iasm`) beside it, or is made from a `.veil` file, which one command shows in readable form.

## Where the truth lives

This manual explains the project. If it ever disagrees with one of these, they win:

| Source | Decides |
| --- | --- |
| `docs/PLAN.md` | What is being built. The owner's document, printed in [the last appendix](#plan). Sections 15 and 16 win over 1-14 |
| `docs/OPEN_QUESTIONS.md` | Gaps in the plan and how each was settled |
| `docs/ROADMAP.md` | Order of work and the test that ends each phase |
| `opcodes.yaml` | Every opcode number, name and operand |
| `syscalls.yaml` | Every system call, error and signal |
| `docs/LANGUAGE.md` | Veil, the language of the compiler |
| `docs/ISA.md` | Encoding, flags, devices, syntax and file formats |
| `CLAUDE.md` | Rules for working in the repository |

The opcode and system call tables, example programs, roadmap, decisions and plan in this
manual are copied from those files automatically whenever it is built.
