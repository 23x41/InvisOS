# The kernel {#kernel}

The kernel is the invisible program that runs the others. It boots, keeps each program in
its own memory, shares out the processor, and answers system calls. Phase 1 built the
memory and the scheduler; Phase 2 added system calls, pipes, signals and a console driver,
enough for [the shell and programs](#shell). There are no files yet: those are Phase 3.

## Running it

The kernel's source is `kernel/*.iasm` and the console driver `drivers/console.iasm`.
`make kernel` links them into `build/kernel.i`, at the kernel's address `0x8000_0000_0000`.
`make run` also links the programs in `userspace/` and boots them to the shell, which
[the next chapter](#shell) covers.

The kernel can also run programs on their own, which is how the system tests work. A
program given to the VM without a name starts at once:

```sh
make kernel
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
| `kernel.inc` | Every number the modules share: addresses, layouts, causes. Includes `include/syscalls.inc` |
| `boot.iasm` | The entry point, `start`: sets up memory, lists the programs, starts the first |
| `console.iasm` | Prints text, hex and decimal numbers |
| `frames.iasm` | Physical frames: the bitmap for `ALLOC_PHYS`, and a user count per frame |
| `buddy.iasm` | Contiguous kernel memory in blocks of 1-128 pages |
| `slab.iasm` | Kernel objects of one size, cut from buddy pages |
| `paging.iasm` | Address spaces: page table levels, mapping, freeing, copy-on-write clones |
| `usercopy.iasm` | Reading and writing a program's memory safely, and fixing page faults |
| `loader.iasm` | Checks a program image and builds an address space for it |
| `exec.iasm` | The programs known by name, `exec`, and a program's arguments |
| `process.iasm` | The process table, fork, exit, sleeping and waking, the scheduler |
| `signal.iasm` | Sending signals, running handlers, ending processes |
| `file.iasm` | File descriptors, the console as a file, pipes |
| `syscall.iasm` | Entry from `SYSCALL`, and the return |
| `syscall_table.inc` | Generated from `syscalls.yaml`: sends each call to its function |
| `calls.iasm` | The calls about processes and time |
| `traps.iasm` | What happens on a fault, a system call, the timer or console input |
| `drivers/console.iasm` | The console driver: line editing, echo, Ctrl-C |

Each module includes `kernel.inc` with `.include`, and names its shared labels with
`.global` and `.extern`. Kernel functions take arguments in `r1`-`r6` and return a result in
`r0`. They may change `r0`-`r9` and keep `r10`-`r29`. Those that can fail set the zero flag
on success, like the kernel opcodes. A system call's function starts with the calling
process in `r10` and its arguments in `r1`-`r6`, and ends with a jump to `syscall_return`.

## Starting up

1. The VM's loader puts the kernel image at physical address 0, the text and name of each
   module after it, and a table describing them after that. It starts the kernel at `start`,
   with that table's address in `r1`. This loader is the boot loader of the plan (question 19).
2. The kernel moves its stack to the top of memory, seen through its window, and tells the VM
   to use it after every trap.
3. After what the loader placed it puts the frame bitmap, a count of users for each frame and a
   512 KiB pool for the buddy allocator. It marks all of that, and its stack, as in use.
4. It sets up the slab caches and the trap and interrupt handlers.
5. It goes through the modules. One with a name is a program `exec` can run by that name
   (question 21). One without a name starts at once.
6. If there is a program named `/sbin/init`, it starts as a process of its own.
7. It allows interrupts and runs the first process.

## Memory

{{figure:memory|Physical memory, and the address space each user program has.}}

**Frames.** One bit per frame, kept by the kernel and changed by `ALLOC_PHYS` and `FREE_PHYS`.
Beside it is a one-byte count of how many address spaces use each frame. A frame is freed
when its count reaches 0, which is what lets copy-on-write pages be shared.

**The buddy allocator** hands out blocks of 2^n pages from its pool. A block splits in halves
to make smaller ones; when a block is freed and its *buddy*, the other half it came from, is
free too, they join again. The loader uses it for the decoded program, pipes for their
buffers, and the slab allocator for its pages.

**The slab allocator** cuts a page into objects of one size and keeps the free ones on a list.
There is one for processes (1024 bytes), open files (24) and pipes (40).

**A user program's memory** has four kinds of place:

| Addresses | What is there |
| --- | --- |
| From `0x1_0000` | The program, readable, writable and executable |
| Up to `0x100_0000` | Nothing: any access ends the program |
| `0x100_0000` to `0x1000_0000` | Cleared pages, each made when first read or written. The stack starts at the top |
| From `0x1000_0000` | Nothing below the kernel, and the kernel's half is out of reach |

So a program's stack and working memory cost nothing until they are used: this is the plan's
*demand paging*. There is no disk yet, so nothing is ever paged out.

**Reaching a program's memory.** A fault in kernel mode stops the machine (question 18), so the
kernel never uses a user address directly. `user_address` walks the program's page table and
gives the same byte's address in the kernel's window. On the way it does what the fault handler
does: it makes a first-touched page, and copies a copy-on-write page before writing. A bad
address makes the call fail with `EFAULT`.

## Processes

A process is a context block, which the VM fills in on a trap, followed by the kernel's own
fields: its state, parent, process group, signal state and open files. The table has 32
slots. Each process has an id from 1 up, in the order they start.

| State | Meaning |
| --- | --- |
| Runnable | It can have the processor |
| Sleeping | It waits on a *channel*: a pipe, the console, its children, or the clock |
| Zombie | It has ended, and its parent has not yet waited for it |

The scheduler is round robin: it runs the next runnable process after the current one, for a
fresh time slice of 200 µs. That is 2000 instructions in deterministic mode. The timer
interrupt, or `YIELD`, ends a slice. When every process is asleep, the kernel waits for an
interrupt: console input, or the time the next sleeper asked for. When no process is left, it
prints how many frames are free and halts with status 0.

A process that ends gives up its memory and files at once, and its children lose their parent.
Its status stays in the table, and the parent gets `SIGCHLD`, until the parent calls `wait`. A
process without a parent has nobody to wait for it, so it is freed straight away.

## System calls

`syscalls.yaml` lists every call (question 12), and [System calls](#syscalls) shows them
all. `scripts/syscalls.py` makes two files for the kernel from it: the numbers, and the
dispatcher that sends each call to `sys_NAME`.

Kernel code can't sleep in the middle of a call, because all processes share one kernel stack.
Instead, a call that must wait moves the process's `pc` back to its `SYSCALL` and puts it to
sleep. When something wakes it, it runs the whole call again, which now may succeed. So a
`read` of an empty pipe is simply tried again when a writer has added bytes. `sleep` is the
exception: the scheduler finishes it when its time comes.

## Files and pipes

A process has 16 file descriptors, each 0 or a pointer to an open file: the console, or one end
of a pipe. Descriptors 0, 1 and 2 are the console when a program starts from boot; after that,
`fork` copies them and `exec` keeps them. Open files are counted, and the last close frees them.

A pipe is a page used as a ring buffer. Reading an empty one sleeps until there is something to
read, or returns 0 once no writer is left. Writing a full one sleeps until there is room.
Writing when no reader is left sends `SIGPIPE` and fails with `EPIPE`, which is how
`yes | head` ends.

## Signals

A signal is pending while its bit is set in the context block, which the `SIGNAL` opcode does.
Before a process goes back to its program, the kernel handles each pending signal it doesn't
block. Without a handler, the signal ends the process, or is ignored if that is its default or
the process asked for it. With a handler, the kernel saves the program's registers in a frame
on its stack and starts the handler. The handler returns to the *restorer*, code that the
library provides, which calls `sigreturn`, and the kernel puts everything back.

A sleeping process is woken to handle a signal. If a handler ran, the call it was sleeping in
fails with `EINTR` instead of being tried again.

Faults become signals too. A memory fault sends `SIGSEGV`, a division by zero `SIGFPE`, an
illegal or privileged instruction `SIGILL`. A process without a handler ends, and the kernel
says why:

```text
{{file:tests/system/faults.expected}}
```

That is the test `tests/system/faults/`, where seven programs each break a rule while an eighth,
the survivor, runs for twenty time slices. Kernel addresses, `HALT` and an executable jump into
data all end only the program at fault. A memory fault can also be one the kernel fixes:

- **A write to a copy-on-write page.** After a fork, parent and child share every page and
  neither may write to it. The first to write gets its own copy. If it is the last user, the
  page simply becomes writable again.
- **A first touch** of a page in the zero-filled area. The page is made, cleared, and the
  instruction runs again.

## Programs

`exec` finds a program among the named boot modules, decodes its text with `LOAD_MODULE`,
checks the image, and builds a new address space. It copies the arguments and environment
from the old program to the top of the new stack, then frees the old memory. The process
keeps its id, open files and blocked signals; handlers go back to the default, but ignored
signals stay ignored.

A program starts with its argument count in `r1`, the address of its argument list in `r2`
and of its environment in `r3`. Each list is an array of string addresses that ends in 0, as
in C.

## The console driver

The driver is linked into the kernel until Phase 4 can load drivers (question 22). The VM
raises interrupt 1 while input is waiting. The driver takes every byte at once and edits a
line, as [the shell chapter](#shell) describes. A process reading the console sleeps until a
line is ready. Output goes to the terminal unchanged, so programs can use ANSI escape
sequences.

Ctrl-C sends `SIGINT` to the console's *foreground process group*, which the shell sets with
`ioctl`. In *raw mode*, also set with `ioctl`, bytes go to the reader as they come.

## Limits for now

- Programs come only from boot modules, and at most 32 run at once.
- The kernel runs with interrupts held back, on one stack, so it can't be interrupted, and a
  fault in the kernel stops the machine (question 18).
- Every page of a program's image is writable.
