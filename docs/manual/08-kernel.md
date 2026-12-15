# The kernel {#kernel}

The kernel is the first invisible program that manages other programs. It is Phase 1's: it
boots, takes the programs it is given, runs them in turn with their memory kept apart, and
ends a program that does something wrong without disturbing the rest. There are no files,
shell or real system calls yet. Those are Phases 2 and 3.

## Running it

The kernel's source is `kernel/*.iasm`. `make kernel` links it into `build/kernel.i`, at the
kernel's address `0x8000_0000_0000`. User programs are linked at `0x1_0000` and given to the
VM after the kernel, as *boot modules*:

```sh
make build kernel
target/debug/invis-ld --base 0x1_0000 tests/system/preempt/a.i -o /tmp/a.i
target/debug/invis-ld --base 0x1_0000 tests/system/preempt/b.i -o /tmp/b.i
target/debug/invis-vm --deterministic build/kernel.i /tmp/a.i /tmp/b.i
```

```text
{{file:tests/system/preempt.expected}}
```

Each program prints its letter five times with a long busy loop between, and never gives up
the processor. The letters alternate because the timer interrupts each one after 200 µs.
Before and after, the kernel counts its free frames: if the two numbers differ, memory
leaked.

## The modules

| File | Job |
| --- | --- |
| `kernel.inc` | Every number the modules share: addresses, layouts, causes, system calls |
| `boot.iasm` | The entry point, `start`: sets up memory, loads the programs, starts the first |
| `console.iasm` | Prints text, hex and decimal numbers |
| `frames.iasm` | Physical frames: the bitmap for `ALLOC_PHYS`, and a user count per frame |
| `buddy.iasm` | Contiguous kernel memory in blocks of 1-128 pages |
| `slab.iasm` | Kernel objects of one size, cut from buddy pages |
| `paging.iasm` | Address spaces: page table levels, mapping, freeing, copy-on-write clones |
| `loader.iasm` | Checks a program image and builds an address space for it |
| `process.iasm` | The process table, creating, forking and ending processes, the scheduler |
| `traps.iasm` | What happens on a fault, a system call or the timer |

Each module includes `kernel.inc` with `.include`, and names its shared labels with
`.global` and `.extern`. Kernel functions take arguments in `r1`-`r6` and return a result in
`r0`. They may change `r0`-`r9` and keep `r10`-`r29`. Those that can fail set the zero flag
on success, like the kernel opcodes.

## Starting up

1. The VM's loader puts the kernel image at physical address 0, the text of each module after
   it, and a table describing them after that. It starts the kernel at `start`, with that
   table's address in `r1`. This loader is the boot loader of the plan (question 19).
2. The kernel moves its stack to the top of memory, seen through its window, and tells the VM
   to use it after every trap.
3. After what the loader placed it puts the frame bitmap, a count of users for each frame and a
   512 KiB pool for the buddy allocator. It marks all of that, and its stack, as in use.
4. It sets up the slab cache for processes and the trap and interrupt handlers.
5. For each module: room for its groups from the buddy allocator, `LOAD_MODULE` to decode the
   text, a check of the image, and a new address space and process. A module that isn't a
   valid program is reported and skipped.
6. It allows interrupts and runs the first process.

## Memory

{{figure:memory|Physical memory, and the address space each user program has.}}

**Frames.** One bit per frame, kept by the kernel and changed by `ALLOC_PHYS` and `FREE_PHYS`.
Beside it is a one-byte count of how many address spaces use each frame. A frame is freed
when its count reaches 0, which is what lets copy-on-write pages be shared.

**The buddy allocator** hands out blocks of 2^n pages from its pool. A block splits in halves
to make smaller ones; when a block is freed and its *buddy*, the other half it came from, is
free too, they join again. The loader uses it for the decoded program and the slab allocator
for its pages.

**The slab allocator** cuts a page into objects of one size and keeps the free ones on a list.
Processes are 512-byte objects.

**A user program's memory** has four kinds of place:

| Addresses | What is there |
| --- | --- |
| From `0x1_0000` | The program, readable, writable and executable |
| Up to `0x100_0000` | Nothing: any access ends the program |
| `0x100_0000` to `0x1000_0000` | Cleared pages, each made when first read or written. The stack starts at the top |
| From `0x1000_0000` | Nothing below the kernel, and the kernel's half is out of reach |

So a program's stack and working memory cost nothing until they are used: this is the plan's
*demand paging*. There is no disk yet, so nothing is ever paged out.

## Processes

A process is a context block, which the VM fills in on a trap, followed by the kernel's own
fields. The table has 16 slots; every process in it can run. Each has an id from 1 up, in the
order the modules were given.

The scheduler is round robin: it runs the next process after the current one, for a fresh time
slice of 200 µs. That is 2000 instructions in deterministic mode. The timer interrupt, or
`YIELD`, ends a slice. When no process is left, the kernel prints how many frames are free and
halts with status 0.

## Faults and system calls

The VM sends every fault from a user program to the kernel. A memory fault can be one of two
things the kernel fixes:

- **A write to a copy-on-write page.** After a fork, parent and child share every page and
  neither may write to it. The first to write gets its own copy. If it is the last user, the
  page simply becomes writable again.
- **A first touch** of a page in the zero-filled area. The page is made, cleared, and the
  instruction runs again.

Anything else ends the process with status 128 plus the cause, and the kernel says why:

```text
{{file:tests/system/faults.expected}}
```

That is the test `tests/system/faults/`, where seven programs each break a rule while an eighth,
the survivor, runs for twenty time slices. Kernel addresses, `HALT` and an executable jump into
data all end only the program at fault.

System calls are provisional (question 20), just enough for the tests:

{{section:docs/ISA.md#Provisional system calls}}

## Writing a user program

A user program is a module with a `.global start`, linked with `--base 0x1_0000`. It can't use
`OUT` or `HALT`, which are privileged; it asks the kernel instead. The system tests share
`tests/system/user.inc`, which defines the call numbers and small routines such as `print` and
`exit`. This program forks, and each copy changes a variable and a stack value:

```iasm
{{file:tests/system/cow/fork.iasm}}
```

```text
{{file:tests/system/cow.expected}}
```

## Limits for now

- Programs come only from boot modules, and at most 16 run at once.
- No process waits for another, and signals are recorded but not delivered.
- The kernel runs with interrupts held back, on one stack, so it can't be interrupted, and a
  fault in the kernel stops the machine (question 18).
- Every page of a program's image is writable.
