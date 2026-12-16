# Glossary {#glossary .appendix}

Acceptance test
:   A whole program that proves that a feature works. Each phase ends with some.

Assembler
:   Turns readable assembly (`.iasm`) into invisible code (`.i`).

Bitmap
:   A row of bits, one for each block or frame, that says which are in use.

Block
:   4096 bytes of a disk, the unit in which it is read and written.

Block cache
:   The disk blocks used last, kept in memory.

Boot module
:   A file given to the VM after the kernel. The VM puts its text in memory. With a name, it
    is a file under `/boot`; without one, it is a program that the kernel starts at once.

Buddy allocator
:   Hands out blocks of 2^n pages, splitting bigger blocks and joining freed halves again.

Channel
:   What a sleeping process waits for, such as a pipe or the console. Waking a channel wakes
    everything that sleeps on it.

Context block
:   Memory where a program's registers are kept while it isn't running.

Copy-on-write
:   Two processes share a page until one writes to it; then the writer gets its own copy.

Demand paging
:   A page gets real memory only when it is first used.

Descriptor
:   A small number by which a process names one of its open files. 0, 1 and 2 are input,
    output and errors.

Deterministic mode
:   The VM counts 100 ns per instruction instead of reading a clock, so a run repeats exactly.

Device register
:   A numbered place through which a program talks to a device, using `IN` and `OUT`.

Device node
:   A name in the file system that stands for a device, such as `/dev/null`.

Errno
:   The Unix number of an error. A failing system call returns minus one.

Extent
:   A run of neighbouring blocks that belong to a file: the first block and how many.

Foreground process group
:   The process group that Ctrl-C reaches. The shell sets it for each pipeline.

Frame
:   A 4 KiB piece of real memory. A page is a piece of a program's address space, and page
    tables say which frame each page uses.

Golden file
:   A stored, known-good output that tests compare with.

Group
:   Four invisible characters, worth 0-80. The basic unit of the language, and one byte in
    memory.

Image
:   A linked program with a base address, a start address and a checksum.

Immediate
:   A number written inside an instruction, such as the 5 in `LIT r1, 5`.

Inode
:   The record on the disk that describes one file: its type, size and blocks, but not its
    names. Those are in directories.

InvisFS
:   The file system of InvisOS.

Kernel stack
:   Each process's own stack for when it is in the kernel, so that it can wait there.

Kernel window
:   Addresses from `0x8000_0000_0000` up, through which the kernel reaches all of physical
    memory without a page table.

Label
:   A name for an address in assembly.

Line editing
:   The console driver collecting a line, with Backspace and Ctrl-U, before a program reads it.

Linker
:   Joins object files into one image.

Link
:   A name for a file. A file can have several *hard links*, which are equal. A *symbolic
    link* is a small file that holds the path of another.

Module
:   One source file that shares labels with others. In the plan, also a driver that the kernel
    loads while running.

Mount
:   To attach a disk's file system to a directory.

Object file
:   An assembled module that isn't linked yet.

Opcode
:   The number that says which instruction to run.

Pipe
:   A queue of bytes between programs: what one writes, the next reads.

Pipeline
:   Commands joined by `|` in the shell, each reading what the one before writes.

Privileged
:   Allowed only in kernel mode.

Process
:   A running program with its own memory, open files and id.

Process group
:   Processes that get signals together, such as a pipeline.

Raw mode
:   The console passing bytes on as they come, without line editing or echo.

Restorer
:   Code in the library that a signal handler returns to. It calls `sigreturn`.

Ring
:   A level of privilege. Ring 0 is the kernel and ring 3 is user programs.

Root file system
:   The one that `/` is on: disk 0.

Seed
:   The temporary Rust tools that get the project started.

Self-hosting
:   Able to build itself. The goal of Phase 5.

Signal
:   A message to a process, such as `SIGINT` from Ctrl-C. It ends the process, is ignored, or
    runs a handler in it.

Slab allocator
:   Cuts pages into objects of one size and keeps a list of the free ones.

Superblock
:   Block 0 of a file system, which says how big it is and where its parts are.

System call
:   A request to the kernel, made with `SYSCALL`. Listed in `syscalls.yaml`.

Time slice
:   How long a process runs before the timer lets the next one have a turn.

Trap
:   The machine stopping an instruction because it can't or mustn't be carried out.

Veil
:   The project's own programming language, whose source is invisible. Its compiler is `manifest`.

Veiled
:   Of a value in Veil: secret, so that it can't be shown or decide anything by accident, and is wiped.

Virtual machine (VM)
:   The program that acts as the computer InvisOS runs on.

Zombie
:   A process that has ended, but whose parent has not yet asked for its status.
