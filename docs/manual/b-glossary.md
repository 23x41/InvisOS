# Glossary {#glossary .appendix}

Acceptance test
:   A whole program that proves that a feature works. Each phase ends with some.

Assembler
:   Turns readable assembly (`.iasm`) into invisible code (`.i`).

Boot module
:   A file given to the VM after the kernel. The VM puts its text in memory and the kernel
    loads it as a program.

Buddy allocator
:   Hands out blocks of 2^n pages, splitting bigger blocks and joining freed halves again.

Context block
:   Memory where a program's registers are kept while it isn't running.

Copy-on-write
:   Two processes share a page until one writes to it; then the writer gets its own copy.

Demand paging
:   A page gets real memory only when it is first used.

Deterministic mode
:   The VM counts 100 ns per instruction instead of reading a clock, so a run repeats exactly.

Device register
:   A numbered place through which a program talks to a device, using `IN` and `OUT`.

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

Kernel window
:   Addresses from `0x8000_0000_0000` up, through which the kernel reaches all of physical
    memory without a page table.

Immediate
:   A number written inside an instruction, such as the 5 in `LIT r1, 5`.

Label
:   A name for an address in assembly.

Linker
:   Joins object files into one image.

Module
:   One source file that shares labels with others. In the plan, also a driver that the kernel
    loads while running.

Object file
:   An assembled module that isn't linked yet.

Opcode
:   The number that says which instruction to run.

Privileged
:   Allowed only in kernel mode.

Ring
:   A level of privilege. Ring 0 is the kernel and ring 3 is user programs.

Seed
:   The temporary Rust tools that get the project started.

Self-hosting
:   Able to build itself. The goal of Phase 5.

Slab allocator
:   Cuts pages into objects of one size and keeps a list of the free ones.

Time slice
:   How long a process runs before the timer lets the next one have a turn.

Trap
:   The machine stopping an instruction because it can't or mustn't be carried out.

Virtual machine (VM)
:   The program that acts as the computer InvisOS runs on.
