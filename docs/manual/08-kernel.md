# The kernel {#kernel}

The kernel is the invisible program that runs the others. It boots, keeps each program in
its own memory, shares out the processor, and answers system calls. Phase 1 built the
memory and the scheduler, Phase 2 added system calls, pipes, signals and a console driver,
and Phase 3 a disk and a file system. [The shell and programs](#shell) are built on it.

## Running it

The kernel's source is in `kernel/`, and the drivers' in `drivers/`.
`make kernel` links them into `build/kernel.i`, at the kernel's address `0x8000_0000_0000`.
`make run` also links the programs in `userspace/`, puts them on a disk image and boots from
it to the shell, which [the next chapter](#shell) covers.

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
| `kernel.veil` | What all the files share: shapes such as `Process`, numbers, and the instructions that only a kernel may use |
| `entry.iasm` | The entry point, `start`; what the VM starts on a fault, a system call or an interrupt; and going from one process's stack to another's |
| `boot.veil` | Sets up memory, lists the programs, starts the first |
| `console.veil` | Prints text, hex and decimal numbers |
| `frames.veil` | Physical frames: the bitmap for `ALLOC_PHYS`, and a user count per frame |
| `buddy.veil` | Contiguous kernel memory in blocks of 1-256 pages |
| `slab.veil` | Kernel objects of one size, cut from buddy pages |
| `paging.veil` | Address spaces: page table levels, mapping, freeing, copy-on-write clones |
| `usercopy.veil` | Reading and writing a program's memory safely, and fixing page faults |
| `loader.veil` | Checks a program image and builds an address space for it |
| `modules.veil` | Loadable modules, and the devices they serve |
| `exports.iasm` | The kernel functions that modules may use |
| `exec.veil` | Boot modules known by name, `exec`, a program's arguments, and starting init |
| `process.veil` | The process table, fork, and how a process ends |
| `threads.veil` | Threads, how a process with threads ends, and waiting for a word of memory |
| `schedule.veil` | The scheduler, sleeping and waking, alarms, and the calls about priority and time |
| `shared.veil` | Shared memory |
| `mail.veil` | Mailboxes |
| `net.veil` | Frames, ARP, IP and ping, and what drivers of network cards call |
| `six.veil` | IPv6: the machine's addresses, its router, and notes between neighbours |
| `ward.veil` | The firewall: whether something new may come in or go out |
| `tcp.veil` | TCP: connections, and sending again what was lost |
| `socket.veil` | Sockets, their calls, and UDP |
| `packets.veil` | The shapes of frames, packets and sockets |
| `signal.veil` | Faults, sending signals, running handlers, ending processes |
| `file.veil` | File descriptors, terminals as files, pipes |
| `filecalls.veil` | The calls about files, directories and mounting |
| `path.veil` | Following a path to an inode, and the list of mounted file systems |
| `directory.veil` | The entries of a directory: finding, adding and removing names |
| `inodes.veil` | Blocks and inodes of InvisFS, and reading and writing what is in them |
| `buffer.veil` | The cache of disk blocks, and the file system lock |
| `memory.veil` | `brk`, `mmap`, `munmap` and `mprotect` |
| `syscall_table.inc` | Generated from `syscalls.yaml`: sends each call to its function |
| `calls.veil` | The calls about processes |
| `users.veil` | Who a process is, what it may do, and the calls about users and permissions |
| `machine.veil` | The time of day, and stopping or restarting the machine |
| `veil.iasm`, `kernel.inc` | What Veil needs while it runs, and the few numbers that the assembly needs |
| `drivers/terminals.veil` | Terminals, of which the console is one: line editing, echo, Ctrl-C |
| `drivers/screen.veil` | The screen and the pointer |
| `drivers/sound.veil` | `/dev/sound`: mixes what programs play |
| `drivers/disk.veil` | The disk driver: one transfer at a time |

Except for about 400 lines that no language can say, the kernel is written in [Veil](#veil), and so has no
visible source. Each file begins with `grave`, without an address: its variables are kept in the kernel's image. `summon`
names the files whose functions it uses. Functions take arguments in `r1`-`r6`, return a result in `r0` and keep `r10`-`r29`.
Those that can fail return minus an error, or 0 where an address was asked for.

`sys_NAME` is the function of a system call. Its arguments are the program's, and its result goes back to the program.
`caller` is the process that made the call, and `running` the thread. A call that must wait ends with
`> wait_for channel`, where the channel is any number that says what it waits for; after a `wakeup` of that number, the call
runs again from its start.

## Starting up

1. The VM's loader puts the kernel image at physical address 0, the text and name of each
   module after it, and a table describing them after that. It starts the kernel at `start`,
   with that table's address in `r1`. This loader is the boot loader of the plan (question 19).
2. The kernel moves its stack to the top of memory, seen through its window. This is only for
   starting, and for when no process runs; each process gets a kernel stack of its own.
3. After what the loader placed it puts the frame bitmap, a count of users for each frame, an
   8 MiB pool for the buddy allocator (1 MiB on a machine with less than 128 MiB of memory) and 256 KiB for the block cache. It marks all of that,
   and its stack, as in use.
4. It sets up the slab caches and the trap and interrupt handlers.
5. It goes through the modules. It remembers one with a name as a file in `/boot` (question
   21). One without a name starts at once.
6. If there is a disk 0, or a module named `/sbin/init`, it makes a process for init. That
   process begins in the kernel, because only a process can wait for the disk: it mounts disk
   0 as the root file system, if it holds one, and then becomes `/sbin/init`. A module by that
   name goes before the disk's, which is how InvisOS is installed on an empty disk.
7. It allows interrupts and runs the first process.

## Memory

{{figure:memory|Physical memory, and the address space each user program has.}}

**Frames.** One bit per frame, kept by the kernel and changed by `ALLOC_PHYS` and `FREE_PHYS`.
Beside it is a four-byte count of how many places in address spaces use each frame. A frame is freed
when its count reaches 0, which is what lets copy-on-write pages be shared.

**The buddy allocator** hands out blocks of 2^n pages from its pool. A block splits in halves
to make smaller ones; when a block is freed and its *buddy*, the other half it came from, is
free too, they join again. The loader uses it for the decoded program, pipes for their
buffers, and the slab allocator for its pages.

**The slab allocator** cuts a page into objects of one size and keeps the free ones on a list.
There is one for processes (1144 bytes), messages (1056), open files (40) and pipes (40).

**A user program's memory** has four kinds of place:

| Addresses | What is there |
| --- | --- |
| From `0x1_0000` | The program, readable, writable and executable |
| Up to `0x100_0000` | Nothing: any access ends the program |
| `0x100_0000` to `0x1000_0000` | Cleared pages, each made when first read or written. The stack starts at the top |
| `0x1100_0000` to `0x5000_0000` | Only what `mmap` and `shmat` put there, once their place below is full |
| The rest | Nothing below the kernel, and the kernel's half is out of reach |

So a program's stack and working memory cost nothing until they are used: this is the plan's
*demand paging*. Nothing is ever paged out to the disk.

The calls about memory work in the same area. `brk` moves the end of the heap, which starts at
`0x100_0000`, and takes back the pages above it. `mmap` finds room from `0x800_0000` on, and above the stack when that is full, for
cleared pages or a copy of part of a file; what the program changes there never reaches the
file. After `munmap`, touching the pages is a fault. `mprotect` changes what is allowed.

**Reaching a program's memory.** A fault in kernel mode stops the machine (question 18), so the
kernel never uses a user address directly. `user_address` walks the program's page table and
gives the same byte's address in the kernel's window. On the way it does what the fault handler
does: it makes a first-touched page, and copies a copy-on-write page before writing. A bad
address makes the call fail with `EFAULT`.

## Processes

A process is a context block, which the VM fills in on a trap, followed by the kernel's own
fields: its state, parent, process group, signal state and open files. The table has 256
slots. Each process has an id from 1 up, in the order they start.

| State | Meaning |
| --- | --- |
| Runnable | It can have the processor |
| Sleeping | It waits on a *channel*: a pipe, the console, its children, or the clock. A signal wakes it |
| Waiting | It waits in the middle of a call for the disk or a lock. Signals have to wait too |
| Zombie | It has ended, and its parent has not yet waited for it |

**The scheduler** is a multilevel feedback queue: it favours programs that use little time, such as
a shell waiting for keys, over those that compute. There are eight levels, and the highest one
with a runnable process goes first; those on the same level take turns.

| Level | Who is there | Time slice |
| --- | --- | --- |
| 0-3 | Real-time processes, of priority 4 down to 1. They stay there | 200 µs |
| 4 | Every new process | 200 µs |
| 5, 6, 7 | Those that used up their slice on the level above | 400, 800 and 1600 µs |

A slice can be used in parts: a process that keeps sleeping just before its slice ends goes down
as well. Every 50 ms all processes go back up, so that none waits for ever and one that
has stopped computing is quick again. A process that wakes on a higher level takes the processor
from a lower one at once. The *nice* value, -20 to 19, limits the levels: above 0 a process
can't go all the way up, and below 0 not all the way down. Only root can lower it, or
give a process a real-time priority with `realtime`.
Whoever writes to `/dev/sound` earns time on its highest level: half as long as what it wrote is heard, and at most
20 ms saved up. So music doesn't stop while others draw or compute, and a program that writes little sound gains little. A real-time process that never waits keeps
everything else from running.

The timer interrupt, or `YIELD`, ends a slice. In deterministic mode 200 µs is 2000
instructions. When every process is asleep, the kernel waits for an
interrupt: console input, the disk, or the time the next sleeper asked for. When no process is left, it
prints how many frames are free and halts with status 0.

A process that ends gives up its memory and files at once, and its children lose their parent.
Its status stays in the table, and the parent gets `SIGCHLD`, until the parent calls `wait`. A
process without a parent has nobody to wait for it, so it is freed straight away.

## Threads {#threads}

A thread is an entry in the process table like any other, with its own id, registers, kernel stack,
blocked signals and priority. What the threads of a process share is kept by the first one, the
*leader*: memory, open files, working directory, users, signal handlers, process group and mailbox.
`getpid` gives the leader's id in every thread.

- `thread_create` starts one, and `wait` with its id waits for it and gets its status. `wait` for
  any child doesn't report threads.
- `thread_exit` ends only the caller. `exit` in any thread, a return from `main`, or a signal that
  ends a thread, ends the whole process. The others are not stopped in the middle of a system
  call: each ends when it would go back to its program, and the last one frees the memory.
- `fork` copies only the thread that calls it. `exec` fails with `EBUSY` while there are other threads.
- A signal sent to the process goes to its leader; one sent to a thread's id, or caused by its own
  fault, goes to that thread.

Threads wait for each other with two calls. `wait_word` sleeps while a word in memory has a given
value, and `wake_word` wakes those who wait for that word. The kernel compares and goes to sleep
without a gap in between, so no wake-up gets lost. The library's locks use these only
when a lock is taken, so a free lock costs no system call.

## Shared memory and mailboxes {#sharing}

**Shared memory** is a *segment* of up to 64 MiB, enough for the largest picture that the display draws, named by a key that programs agree on. `shmget` finds
or makes it, `shmat` puts it in the caller's memory, and `shmdt` takes it out. After `fork` parent
and child share it. Only the user that made it, and root, can use it. A segment goes away when
the last process that had it attached has let go, and one that was never attached goes when its
maker ends. `wait_word` and locks work in it between processes.

**A mailbox** belongs to each process. `send` puts a message of up to 1024 bytes in one, and
`receive` takes the oldest from the caller's own. Any process may send to any other, and the
message starts with the sender's id and effective user, which the kernel fills in, so
the receiver can decide whom to trust. A mailbox holds 8 messages; `send` waits while it is full, and
`receive` while it is empty.

## System calls

`syscalls.yaml` lists every call (question 12), and [System calls](#syscalls) shows them
all. `scripts/syscalls.py` makes two files for the kernel from it: the numbers, and the
dispatcher that sends each call to `sys_NAME`.

Each process has a kernel stack, one page with a guard value at its end (question 24). The deepest calls, those that open a
file and have to make room in it, use about a quarter of it. A call
can wait in two ways:

- **In the middle.** The kernel saves its own registers on the process's kernel stack, switches
  to another process, and later goes on where it was. The file system waits for the disk and
  for its lock this way, so a call with many disk transfers is written as plain code.
- **By starting again.** A call that may wait for ever, such as a `read` of an empty pipe, moves
  the process's `pc` back to its `SYSCALL` and goes to sleep. When something wakes it, the whole
  call runs again and may now succeed. A signal can interrupt this kind. `sleep` is the
  exception: the scheduler finishes it when its time comes.

The kernel is never interrupted while it runs: another process gets its turn only when this one
waits or goes back to its program.

## Files and pipes

A process has 16 file descriptors, each 0 or a pointer to an open file: the console, one end of
a pipe, a side of a terminal, the screen, a file or directory, a whole disk, or the null device. An open file has the position of
the next read or write. Descriptors 0, 1 and 2 are the console when a program starts from boot; after that,
`fork` copies them and `exec` keeps them. Open files are counted, and the last close frees them.

A pipe is a page used as a ring buffer. Reading an empty one sleeps until there is something to
read, or returns 0 once no writer is left. Writing a full one sleeps until there is room.
Writing when no reader is left sends `SIGPIPE` and fails with `EPIPE`, which is how
`yes | head` ends.

## The file system {#filesystem}

InvisFS keeps files on a disk. [Its layout](#invisfs) is at the end of this section. The kernel
has it in layers, each using the one below:

| Layer | What it knows |
| --- | --- |
| System calls | Descriptors, flags and the order of steps in each change |
| Paths | `/`, `.`, `..`, symbolic links, the working directory, mounted file systems |
| Directories | Names and the inode numbers they stand for |
| Inodes | A file's size, its extents, and which blocks are free |
| Block cache | The 64 blocks used last, so that most reads don't need the disk |
| Disk driver | One transfer at a time, and the interrupt that ends it |

**One lock** covers the whole file system. A process that finds it taken waits until the holder
is done. That is slower than a lock per file, but it can't deadlock.

**Writes go through.** A changed block is written to the disk at once and stays in the cache. When
a call returns, its changes are on the disk (question 25), so `fsync` has nothing to do. Within
a call, writes go in an order that keeps the disk safe: if the machine stops halfway, the worst
that remains is space that looks used. `fsck` finds it at the next boot.

**A file without a name** stays until the last process closes it. Then its blocks are freed.

**Mounting** attaches the file system of another disk to a directory, up to four in all. Going
down into that directory continues at the other root, and `..` comes back. A hard link or
`rename` between two file systems fails with `EXDEV`; `mv` then copies.

**Device nodes** are names for devices: `/dev/console`, `/dev/null`, and `/dev/disk0` to
`/dev/disk3`. Opening a disk gives all of its bytes, which is what `mkfs` and `fsck` use. They
go through the same cache, so they agree with a file system mounted from that disk. With
`O_EXCLUSIVE` a disk opens only if it isn't mounted.

**Boot modules** with a name appear under `/boot` as files that can only be read. Without a root
file system they are all there is, under their own names, along with the devices.

A damaged disk can make calls fail with `EIO`, but must not stop the machine: the kernel checks
lengths and block numbers that it reads before it uses them.

### The layout on the disk {#invisfs}

{{section:docs/ISA.md#InvisFS, the file system}}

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
the survivor, computes for 4 ms. Kernel addresses, `HALT` and an executable jump into
data all end only the program at fault. A memory fault can also be one the kernel fixes:

- **A write to a copy-on-write page.** After a fork, parent and child share every page and
  neither may write to it. The first to write gets its own copy. If it is the last user, the
  page simply becomes writable again.
- **A first touch** of a page in the zero-filled area. The page is made, cleared, and the
  instruction runs again.

## Programs

`exec` follows the path to a file, which must have an execute permission. It reads
and decodes the text 12 KiB at a time with `LOAD_MODULE`, so that only the decoded program, a twelfth of the size, has to
be in one piece of memory. Then it checks the image, and builds a new address space. It copies the arguments and environment
from the old program to the top of the new stack, then frees the old memory. The process
keeps its id, working directory, open files and blocked signals, but not files marked
`O_CLOEXEC`; handlers go back to the default, but ignored
signals stay ignored.

A program starts with its argument count in `r1`, the address of its argument list in `r2`
and of its environment in `r3`. Each list is an array of string addresses that ends in 0, as
in C.

## Users {#kernel-users}

Every process has a user, a group and up to 8 more groups, all numbers; the names are only in
files that programs read. User 0, root, may do anything. A child gets them from its parent, and
only root can change them. Like Unix, a process has two users: the *real* one is who started it,
and the *effective* one decides what it may do. They differ only in a program whose file has the
mode `MODE_SET_USER`: it runs with the effective user that owns the file. That is how `passwd` can
change a file that only root may write.

`allowed` in `users.veil` makes the decision for files. It takes the three permission bits for
the owner, for the group, or for others, the first of these that fits the process. These are
checked:

| To do this | A process needs |
| --- | --- |
| Follow a path through a directory | Execute on that directory |
| Open a file | Read or write on it, as it asks. After that, nothing is checked again |
| Make, remove or rename a file | Write and execute on the directory, not on the file |
| The same in a *sticky* directory, such as `/tmp` | Also to own the file or the directory |
| Run a program | Execute on it |
| Change a file's mode, or give it another link | To own it |
| Send a signal | The same user as the receiver |
| Change a file's owner, make devices, mount, set the clock, stop the machine | To be root |

A program that others may change doesn't stay special: when anyone but root writes to it, it
loses `MODE_SET_USER`. New files belong to their maker, without the permissions in its *umask*.

## The network {#network}

Two machines can be joined with a virtual cable, as [the shell chapter](#networking) shows. A program uses
a **socket**, which is an open file of one of three types: a *stream* (TCP), which carries bytes in order
and without loss, *datagrams* (UDP), and *echo*, which sends and gets pings. The calls are those of Unix,
but an address of IPv4 is only two 4-byte numbers, the host and the port. A socket of the domain `NETWORK6` has
addresses of three 8-byte numbers: the two halves of the host, and the port. It reaches IPv4 too, as `::ffff:10.0.0.1`, and one that waits for connections hears both, so new programs only need this kind.

| Layer | What it does |
| --- | --- |
| Driver | The module `card` gives the kernel every frame that comes, and sends those it gets |
| ARP, and notes for IPv6 | Find the card that belongs to an address. 32 are remembered, and one packet waits for each answer |
| IP | Sends to the own network, or else to the gateway. Packets with options, or in fragments, are dropped |
| ICMP | Answers pings, and says when nobody has a UDP port. An echo socket with `OPTION_HOPS` also gets what others say about its questions |
| UDP | Up to 8 datagrams of 1472 bytes wait in a socket; more are lost |
| TCP | Up to 8 KiB wait in each direction at each end. What isn't confirmed in time is sent again, after a time that follows how long answers take |

Frames from the card are handled in its interrupt. Packets to the machine itself, at `127.0.0.1` or
its own address, wait in a queue until the scheduler runs, which also looks at the timers: to send
again, to give up, and to end `recvfrom` after the socket's `OPTION_TIMEOUT`. A call that waits starts again when
something happens to its socket, like a `read` of a pipe.

`OPTION_HOPS` is how many machines may pass on a socket's packets, usually 64. A machine that gets one which may go no further
drops it and says so, with a message of kind 11, and one that knows no way says that with kind 3. An echo socket that has set the option receives these
too: the ICMP message as it came, with the start of the question in it, and the address of who sent it. That is how `ouija trace` works.

A socket whose program is done stays until the other side has everything. Only root can take a
port below 1024, or set the machine's address.

**IPv6** needs no settings. As soon as there is a card, the kernel takes an address that is only good on the cable, `fe80::` and 64 random bits, and asks a
router for more. The router says how the addresses there begin, and the kernel adds another 64 random bits, so the address is new at each start and doesn't tell which card the machine has. Before
it uses either, it asks whether somebody has that address already. What the router promises for a time is given up when that is over. `GET_NETWORK6` tells programs what was found.
Inside the kernel every address has 128 bits, and the body of a packet is at the same place for both kinds, so TCP, UDP, ping and the firewall are written once. Only the headers, and the notes that neighbours send each other instead of ARP, are in `six.veil`.
The notes count only if nobody can have passed them on, and the firewall always lets them in. Routers don't cut packets of IPv6 into pieces: if one says that a packet was too big, the connection goes on with smaller ones.

**The firewall** is asked in six places: before a TCP segment that belongs to no connection is handled, before a datagram for a socket that isn't connected, before a ping is answered, and
before a program opens a connection, sends a datagram or sends a ping. So it needs no list of connections of its own, because the sockets are one. Only for datagrams from sockets that aren't
connected it remembers the last 32 that were sent, for two minutes, so that the answers can come in; that is what DHCP needs. Packets to the machine itself are not asked about, and one from the cable that
claims to be from the machine itself is dropped, also without a firewall. Any program can read the rules with `GET_RULES`, and root sets all of them at once with `SET_RULES`.

The address comes from a program, `net`, which asks for it with DHCP: datagrams to everyone, at
`255.255.255.255`. While the machine has no address the kernel lets those go out, from address 0, and takes every
datagram that comes in, because the answer may go to the address that is being given. The kernel
also keeps the name server's address for programs, and doesn't use it itself.

## The drivers

The drivers of terminals, the screen, sound and disks are linked into the kernel, since they are needed before anything can
be loaded (question 9). Others are [modules](#modules): `zero`, `card` for the network card, and `vessel` for guests.

**The console.** The VM
raises interrupt 1 while input is waiting. The driver takes every byte at once and edits a
line, as [the shell chapter](#shell) describes. A process reading the console sleeps until a
line is ready. Output goes to the terminal unchanged, so programs can use ANSI escape
sequences.

Ctrl-C sends `SIGINT` to the console's *foreground process group*, which the shell sets with
`ioctl`. In *raw mode*, also set with `ioctl`, bytes go to the reader as they come; when
512 of them wait, the driver turns its interrupt off and leaves the rest in the device until some are read. Echo can be
turned off, which hides passwords. The shell puts all this back before each prompt.

**Other terminals.** Opening `/dev/terminal` makes a new terminal, with a line editor, raw mode, echo and foreground group of its
own. The descriptor is its *other side*, where the console has a keyboard and a screen: what a program writes there is typed, and
what it reads there is what other programs show. `ioctl` with `TERMINAL_PROGRAM` gives a descriptor of the side for
programs, which works as the console does. Up to 3072 bytes wait to be shown; who writes more sleeps. Typing never
waits: what a program in raw mode has no room for isn't taken, with `EAGAIN` if that is all of it. When
the other side closes, the foreground group gets `SIGHUP`, and the rest read the end. A terminal is one page of memory.
The session test `terminals` uses two at once.

**The screen.** `/dev/screen` is for one program at a time; another gets `EBUSY`. Opened only for writing it isn't the screen,
but lets any program draw on pictures in its own memory. Writing gives
[the display](#display) a list of drawing commands, at most 64 KiB at a time. If the display finds that a page is missing, the kernel
does what it does for the program itself, such as making a cleared page, and lets it go on. Reading gives the messages of the
pointer, 8 bytes each, and waits for the first; 64 can wait, and then the oldest are lost. When the last descriptor closes, also
because the program crashed, the console's text is back.

With the request `SET_KEYS`, reading also tells [when keys go down and up](#keys), until the descriptor closes.

**Sound.** `/dev/sound` is for up to eight programs at once, opened for writing. A program writes pairs of samples of 16 bits, 48,000 a second. Each
open file is a *voice* with room for 32 KiB, 170 ms; who writes more waits. When the card asks for its next block, the interrupt adds up all voices, each with
its volume (`SET_VOLUME`, 0 to 256) and the one for everything (`SET_LOUDNESS`), and cuts off what is too loud. A lone voice at full volume is only copied.
What a program has written is still heard after it ends. `SOUND_WAITING` says how much waits. Without a card, opening it gives `ENXIO`.

**Guests.** `vessel` is the driver of `/dev/vessel`, for [other systems beside InvisOS](#guests). Its request `GUEST_ASK` comes with
a block that says what the host should do with a guest, as [the machine chapter](#guest-blocks) describes. The host checks the block and
reads it through the program's page table, so the driver only brings missing pages, as for the screen. One program at a time
has the guests; others get `EBUSY`. When it ends, for whatever reason, so do its guests. On a machine that can't have
any, loading the module fails with `ENXIO`.

The driver is also the switch between the guests, this machine and the cable. `net_watch` lets it see every frame that comes from the
card and every one that the kernel sends, and it takes out those that are only for a guest. What a guest sends goes to another guest, to
`net_receive`, to the cable with `net_send`, or to all of them, by the address it is for. `possess`, which imitates the guests' cards, gives a guest its
place with `GUEST_PLUG`, hands in frames with `GUEST_SEND`, and fetches them with `GUEST_TAKE`. For each guest 64 pages of memory hold those that wait.

## Loadable modules {#modules}

A module is kernel code that root adds while the system runs, and can remove again. It is one
source file, compiled and assembled but not linked: the object file already says which of its numbers are addresses, and
which names it needs from elsewhere. `load_module` copies the code to a block of kernel memory, moves
its addresses, and fills in the kernel functions from the list in `exports.iasm`. A damaged
file, or one that needs a function the kernel doesn't have, is refused.

This is the whole driver for `/dev/zero`:

```text
{{file:modules/zero.veil}}
```

The kernel calls `module_start`, which gives 0, or minus an error and then the module is
gone again. There `device_register` connects a device number, 4-15 or 32-255, with the functions
for `read`, `write` and `ioctl`. `modules.veil` describes what they get and give. `ghost NAME` is the
address of a function. The one for `ioctl` is also called with the request `DEVICE_LEFT` when the last descriptor of the device closes, and must
not wait then. One that has to wait gives `wait_for channel`, and is called again after a `wakeup` of that channel.

A module can have a `module_stop`, which returns 0 if the module may go. `unload_module` fails
with `EBUSY` if it returns anything else, and always while a program has one of the module's devices
open. At most 16 modules are loaded, with 16 devices together.

A module runs in kernel mode with all the kernel's power, so a mistake in one can stop the machine.
It also uses the shapes and numbers in `kernel.veil`: compile it again when those change.

## Limits for now

- At most 256 processes and threads exist at once, with 128 segments of shared memory. A process has at most 16 open files. 96 inodes are in use at once, and 4 file systems are mounted.
- There are at most 256 sockets, and one network card. On a machine with less than 128 MiB of memory, such as one from an `InvisOS.ova` of before 2027, both limits are 64. There is no encryption in the kernel. Of IPv6, one router and one network at a time are used, DHCPv6 isn't, and neither are groups (MLD), so a switch that watches those may keep notes from the machine.
- The kernel runs with interrupts held back, and a fault in the kernel stops the machine
  (question 18).
- A file has only one time, when its contents last changed, and `ls` doesn't show it.
- A program's whole text is read before it starts, so it must fit in memory beside the rest.
- Every page of a program's image is writable.
