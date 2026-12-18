# The whole subject on one page {#short}

`userspace/lib/threads.iasm` is 118 lines long and gives InvisOS programs four functions. Two start and
collect threads. The other two, `lock_take` and `lock_free`, are ten instructions on the usual path, and
they contain one of the best ideas in operating systems: the **futex**.

> **A futex is a word of ordinary memory that threads change by themselves, plus two kernel calls used only
> when somebody must sleep: "sleep, but only if the word still has this value" and "wake who sleeps on this word".**

{{figure:paths|The idea in one picture. The word lives in the program. The kernel is the slow path.}}

| Question | Short answer | More |
| --- | --- | --- |
| Is `threads.iasm` a futex? | The futex is the pair `wait_word` / `wake_word` with a word. `lock_take` / `lock_free` are a **mutex built on it** | [What a futex is](#futex) |
| What do 0, 1 and 2 mean? | Free; taken; taken and others may be waiting | [The lock](#lock) |
| Why compare in the kernel? | Otherwise a wake-up can come just before the sleep and be lost for ever | [The lost wake-up](#lost) |
| What does a free lock cost? | No system call. About 16 instructions, against about 365 for one `wait_word` | [Measured](#measured) |
| Who uses it? | `seance`, `phantom` and `medium` use the two calls directly; the lock is used by tests so far | [In the project](#project) |
| Is the lock right? | No failure in any of 127,903 states of 4 threads with 3 rounds each | [Checked](#checked) |

**How to read this.** Chapters 2 to 5 teach the idea from nothing. Chapter 6 follows it through the
real code, from the library into the kernel, and 7 compares it with Linux. Chapters 8 and 9 are about using it,
10 is the thread half of the file, 11 and 12 are evidence, and 13 and 14 are pitfalls and exercises. The appendices have the code and a reference.

**Reading the assembly.** `r0` is the result, `r1`, `r2`... the arguments, and the first operand of an instruction is where
its result goes. `CLEAR r` is r = 0, `LIT r, n` is r = n. The kernel's code is shown in readable Veil: `<` is assignment, `glimpse` is *if*,
`haunt` is *loop*, `ghost` is *function*, `v` picks a field and `> x` returns x.

# Why locks exist {#why}

## Two threads, one number {#race}

Threads of a process share its memory. This adds one to a counter:

```iasm
    LOAD64  r11, r1, 0      ; read
    INC     r11             ; change
    STORE64 r1, 0, r11      ; write
```

Between any two of those instructions the timer can end the thread's turn. Then this can happen:

| Step | Thread A | Thread B | Counter |
| --- | --- | --- | --- |
| 1 | reads 5 | | 5 |
| 2 | *its turn ends* | reads 5 | 5 |
| 3 | | writes 6 | 6 |
| 4 | writes 6 | | **6, not 7** |

That is a **race**: the result depends on who runs when. It needs no second processor. InvisOS has one, and its threads
race all the same, because they are **preempted**. The part that must not be interleaved is a **critical section**,
and what keeps others out of it is a **lock**, or **mutex** (*mutual exclusion*).

## Attempt 1: an ordinary variable

"If `taken` is 0, set it to 1." That is a read and then a write, so it has the very race it should prevent: two threads both read 0,
and both go in. A lock needs an instruction that reads and writes as **one** step.

## Atomic instructions {#atomics}

| Instruction | In one indivisible step | Used here for |
| --- | --- | --- |
| `ATOMIC_CAS r0, r1, r2` | old = [r1]; if old = r0 then [r1] = r2; r0 = old. Zero flag: it swapped | "take it, if it is free" |
| `ATOMIC_XCHG r0, r1, r2` | r0 = [r1]; [r1] = r2, always | "whatever it was, make it this, and tell me" |
| `ATOMIC_ADD r0, r1, r2` | r0 = [r1]; [r1] = r0 + r2 | counters, semaphores |

All work on 8 aligned bytes in these programs. In the VM (`crates/invis-vm/src/lib.rs:1135`) each is one arm of the interpreter. Interrupts
are taken between instructions, so nothing can come between its load and its store. For the same reason `FENCE` does nothing there.
Real multi-core processors need much more: the instruction owns the cache line while it works, and it
also orders the memory accesses around it.

## Attempt 2: spin

```iasm
spin_take:
    CLEAR r0
    LIT r2, 1
    ATOMIC_CAS r0, r1, r2
    JNZ spin_take           ; not free: try again, and again
    RET
```

This is correct, and fine when the owner is on *another* processor and will be done in nanoseconds. With one
processor it is absurd: while you spin, the owner **can't run**, so the lock can't become free until your turn is over.

## Attempt 3: let the kernel do it

Before futexes, a lock that sleeps was usually a kernel object: a file lock or a System V semaphore. Waiting is then cheap, but *every*
take and free is a system call, even when nobody else wants the lock, which is nearly always.

| | Nobody else wants it | Somebody has it |
| --- | --- | --- |
| Spin lock | fast | burns the processor |
| Kernel lock | a system call each time | sleeps |
| **Futex lock** | **fast, no kernel** | **sleeps** |

The futex takes the good half of each row. Its inventors, Hubertus Franke, Rusty Russell and Matthew Kirkwood, put it this way in 2002:
"Kernel involvement is only necessary when there is contention on a lock".

# What a futex is {#futex}

## The definition

The name is short for *fast userspace mutex*, which is misleading, since a futex is not itself a mutex. It has three parts:

1. **A word** in the program's memory. It means whatever the program decides. The kernel gives it no meaning.
2. **Wait(address, expected)**: the kernel reads the word. If it is *not* `expected`, the call returns at once. If it is, the caller sleeps. The check
   and going to sleep are one step as far as wakers can tell.
3. **Wake(address)**: the kernel wakes threads that sleep on that address.

Nothing is created or destroyed. There is no handle and no table entry while nobody waits: *the address is the name*. A million free locks
cost eight million bytes in InvisOS and nothing in the kernel.

| | InvisOS | Linux |
| --- | --- | --- |
| Wait | `wait_word(address, value)`, call 77 | `futex(addr, FUTEX_WAIT, value, timeout)`, call 202 on x86-64 |
| Wake | `wake_word(address)`, call 78 | `futex(addr, FUTEX_WAKE, how_many)` |
| The word | 8 bytes, aligned | 4 bytes, aligned |

## The contract

The kernel promises little, and the rest is up to you. Both sides matter:

| The kernel promises | You must |
| --- | --- |
| It doesn't sleep if the word already differs | Change the word **before** you wake |
| No wake falls between its check and the sleep | Always wake after a change that a sleeper waits for |
| A wake reaches those asleep at that moment | Look at the word again after waiting: a return is a **hint**, not a fact |
| It never changes your word (the plain calls) | Use atomic instructions wherever threads can collide |

So every correct use has the same shape, in any language:

```c
while (!what_i_need(word))           // 1. decide in user memory
    wait(&word, the_value_i_saw);    // 2. sleep only if that is still the value

change(&word);                       // 1. first the change
wake(&word);                         // 2. then the wake
```

> **If you remember one thing:** `wait` doesn't mean "sleep". It means "sleep *if I am still right about the world*".

# The lock with three states {#lock}

## Why two states are not enough

With only 0 (free) and 1 (taken), whoever frees the lock can't know whether anybody sleeps, so it has to call the kernel every
time. The third state carries that one bit of news, in the same word, so that it can be read and cleared in one atomic step.

| Word | Meaning | Freeing it costs |
| --- | --- | --- |
| **0** | free | – |
| **1** | taken, and nobody has said that they wait | one `ATOMIC_XCHG` |
| **2** | taken, and others *may* be waiting | the same, and one `wake_word` |

{{figure:states|The life of the word. Solid: no system call. Dashed: the kernel is needed.}}

Read "2" as **"call the kernel when you are done"**. "May" is important. A 2 with nobody asleep wastes one system call. A 1 with somebody
asleep can make them sleep for ever. The design always errs in the first direction.

## The whole thing

```iasm
lock_take:                          ; r1 = address of the lock
    CLEAR r0
    LIT r2, 1
    ATOMIC_CAS r0, r1, r2           ; FAST PATH: 0 -> 1
    JZ lock_done                    ; it was free. Not one system call
    LIT r2, 2
lock_more:
    ATOMIC_XCHG r0, r1, r2          ; SLOW PATH: "somebody waits"
    TEST r0, r0
    JZ lock_done                    ; it had just become free: it is ours, as 2
    CALL wait_word                  ; sleep while it is 2
    JMP lock_more
lock_done:
    RET

lock_free:
    CLEAR r2
    ATOMIC_XCHG r0, r1, r2          ; free it, and see what it was
    CMPI r0, 2
    JZ wake_word                    ; only if others may be waiting
    RET
```

## The clever instruction {#clever}

`ATOMIC_XCHG` with 2 does two jobs at once, and which one it did is in `r0`:

- **It was 1 or 2:** somebody has it. Now the word certainly says 2, so whoever frees it will wake us. We may sleep.
- **It was 0:** it was freed in the meantime, and by writing 2 we have just *taken* it. Nobody can have taken it as well, because the swap is atomic.

In the second case we own the lock with a 2 in it, even if nobody else waits. The cost is at most one useless `wake_word`
later. It looks careless but is deliberate: we can't know whether others sleep, so we say that they may.

## A contended round, step by step {#trace}

| Step | A | B | Word | Kernel? |
| --- | --- | --- | --- | --- |
| 1 | `CAS` 0→1: has it | | 1 | no |
| 2 | in the critical section | `CAS` fails: it is 1 | 1 | no |
| 3 | | `XCHG` 2, was 1 | 2 | no |
| 4 | | `wait_word(lock, 2)`: still 2, sleeps | 2 | **yes** |
| 5 | `XCHG` 0, was 2 | *asleep* | 0 | no |
| 6 | `wake_word(lock)` | can run again | 0 | **yes** |
| 7 | | the kernel looks again: not 2, returns | 0 | **yes** |
| 8 | | `XCHG` 2, was 0: **has it** | 2 | no |

Between 6 and 8 a third thread, C, may `CAS` 0→1 and get in first. That is called **barging**. B's `XCHG` then finds 1, leaves a 2 and sleeps again.
Nothing is wrong, only unfair: the lock isn't a queue.

# The lost wake-up {#lost}

This is the bug that futexes exist to prevent. If you understand this chapter, you understand futexes.

## A naive kernel

Suppose the kernel had only `sleep()` and `wake()`, without the expected value. A thread would have to decide in user memory, and then go to sleep:

{{figure:lost|The same unlucky moment, twice. Left: a sleep without a comparison. Right: wait_word.}}

The fatal moment is the gap between "I saw that it is taken" and "I am asleep". If the owner frees the lock in that gap, its wake finds nobody. Then B sleeps, waiting
for something that has already happened. If nobody touches the lock again, B sleeps for ever.

You can't close the gap in user memory. Whatever you check, the timer can end your turn between the check and the call. The check has to
be where nothing can come in between: **in the kernel**.

## Why the comparison closes the gap

With `wait_word(lock, 2)`, there are only two orders, because the kernel does the comparison and the going to sleep in one piece:

- **The change comes first.** The kernel finds 0, not 2, and returns at once. B tries again and gets the lock.
- **The sleep comes first.** Then B is on the list when the owner, *after* its change, calls `wake_word`, so B is woken.

There is no third order. That is the whole proof, and it needs both halves of the contract: the kernel's atomic check, and the rule *change first, then wake*.

## Who makes it atomic {#atomic}

| | How checking and sleeping become one step |
| --- | --- |
| InvisOS | One processor, and a kernel that is never interrupted. Between the comparison and the sleep no other program can run. No lock is needed |
| Linux | Many processors. The waiter takes the spin lock of a hash bucket, compares the word, and is on the bucket's list before it lets go. The waker changes the word first, then looks in the bucket |

> If InvisOS ever runs on two processors, this is the first place that breaks: `sys_wait_word` is correct *because* the kernel isn't interrupted.

# From the library into the kernel {#kernel}

## The layers

| Layer | File | Job |
| --- | --- | --- |
| Policy: what 0, 1, 2 mean | `userspace/lib/threads.iasm:99` | the lock |
| Stubs | `userspace/lib/calls.iasm:476` | puts the number in `r0`, then `SYSCALL` |
| Numbers | `syscalls.yaml` | 77 and 78, final |
| Dispatch | `kernel/entry.iasm`, `syscall_table.inc` | saves the registers, finds `sys_wait_word` |
| Mechanism | `kernel/threads.veil` | finds the word, compares, names the channel |
| Sleeping and waking | `kernel/schedule.veil` | `call_ended`, `wakeup` |

The kernel contains no "lock". It has never heard of 0, 1 and 2. That division, **mechanism in the kernel and policy in the program**, is why the same two calls
also serve the desktop and the browser.

## The kernel's half, in full

```veil
ghost sys_wait_word user, value
    word < word_at user             vvv where the word is, and word_channel
    glimpse word under 0
        > word                      vvv -EINVAL or -EFAULT
    glimpse word v 0 isnt value
        > 0                         vvv it has changed already: don't sleep
    > wait_for word_channel

ghost sys_wake_word user
    word < word_at user
    glimpse word under 0
        > word
    wakeup word_channel             vvv everyone who sleeps on it
    > 0
```

`word_at` first checks that the address is a multiple of 8 (otherwise `-EINVAL`) and that the program may *write* there (otherwise `-EFAULT`).
If the page was never touched, or is shared copy-on-write after a `fork`, it makes it real first, exactly as a write would.

## What a sleeper is called {#channel}

A sleeping process in InvisOS sleeps on a **channel**, which is just a number; waking goes through the sleepers and looks for that number. So which number stands for a word?

{{figure:channel|Two kinds of memory need two kinds of name.}}

- **Shared memory** has the same frame in every process but possibly at *different addresses*. So the name must be the physical place, here its kernel address. That's why
  `lock_take` works between processes.
- **Private memory** must not use the physical place. After a `fork`, pages are copy-on-write: if the process writes while its thread sleeps, the address
  moves to another frame, and a wake-up under the new name would miss the sleeper. So the name is the page table together with the user address.

If two names were ever equal by accident, a thread would be woken for nothing and look again. *Extra wake-ups are harmless; missing ones are fatal.* The same rule as with the 2.

Linux solves the same problem in the same two ways. For private futexes the key is the address space and the address; for shared ones it is the page's identity in its file.

## Sleeping by going back {#restart}

How does a sleeping call *continue*? In InvisOS it doesn't. It starts again:

{{figure:restart|A woken wait_word runs its SYSCALL instruction again, so the kernel compares again.}}

`wait_for` gives the result `WOULD_BLOCK`. `call_ended` then moves the program counter **back by one `SYSCALL`** and puts the process to sleep. When it is woken and
runs again, it executes the same instruction, and `sys_wait_word` compares once more. This has three consequences:

1. **Wake-ups are filtered.** A woken thread returns to its program only if the word really is different. On Linux a wake-up ends the wait whatever the word says.
2. **A wake without a change does nothing.** Comments in `seance.veil` and `phantom.veil` both warn of it: "Who waits for a word sleeps on until it is another."
3. **A change that is undone isn't seen.** If the word goes 0→1→0 before the sleeper looks, it finds 0 and sleeps on. See [the ABA problem](#aba).

The registers survive, because the kernel changes only `r0`. `lock_more` relies on it: after `CALL wait_word`, `r1` is still the lock and `r2` still 2.

## Waking

```veil
ghost wakeup channel
    left < asleep                           vvv a bit for each sleeping process
    haunt while left isnt 0
        process < process_at <lowest_bit left>
        left < left mask <left minus 1>     vvv drops that bit
        glimpse process v channel is channel
            runnable process
```

With at most 64 processes and threads, one 64-bit word holds all sleepers, so there is no need for hash tables. `wakeup` wakes **all** who sleep on the channel.
For the lock only one of them can win, and the rest go back to sleep. That is a **thundering herd**, small here, and [measured](#measured) below.

`runnable` only marks them. The waker runs on, unless a woken thread is at a higher scheduler level. Then that one goes first, before `wake_word` has even returned.
So never assume that you get to run "a little more" after a wake.

## Signals

A thread that sleeps in `wait_word` can get a signal. If it has a handler, the call ends with `-EINTR` and the handler runs. `lock_take` never looks at the result of `wait_word`,
and needs no case for this: whatever the reason for returning, it goes back to `lock_more` and the `XCHG` tells the truth. A loop that checks the *word* instead of the *result* is correct for signals for free.

# InvisOS and Linux, side by side {#linux}

## The same lock in C {#drepper}

Ulrich Drepper's paper *Futexes Are Tricky* builds three mutexes, each better than the one before. The first has a bug. The third, `mutex3`, is the one to compare:

```c
void lock() {                                  void unlock() {
    int c;                                         if (atomic_dec(val) != 1) {
    if ((c = cmpxchg(val, 0, 1)) != 0) {               val = 0;
        if (c != 2)                                    futex_wake(&val, 1);
            c = xchg(val, 2);                      }
        while (c != 0) {                       }
            futex_wait(&val, 2);
            c = xchg(val, 2);
        }
    }
}
```

| | Drepper's `mutex3` | `threads.iasm` |
| --- | --- | --- |
| States | 0, 1, 2 | the same |
| Fast path | compare-and-swap 0→1 | the same |
| If the `CAS` saw 2 | goes straight to sleep | swaps once more, then sleeps. Simpler, and one atomic instruction more |
| Free | decrement; if it wasn't 1, store 0 and wake | one swap with 0; if it was 2, wake |
| Wakes | one | all |

## What Linux's version has that this one doesn't

| Linux | What it is for | In InvisOS |
| --- | --- | --- |
| A timeout | `pthread_mutex_timedlock`, sleeping with a limit | none; `alarm` can interrupt a wait |
| Wake *n* | one for a mutex, all for a broadcast | always all |
| `FUTEX_PRIVATE_FLAG` | says that the word isn't shared, so its key is cheaper to make | the kernel sees it in the page table |
| `FUTEX_CMP_REQUEUE` | moves sleepers from a condition to its mutex without waking them all | none |
| `FUTEX_WAIT_BITSET` | an absolute timeout, and waking by a mask | none |
| `FUTEX_WAKE_OP` | changes one futex and wakes on two, in one call | none |
| `FUTEX_LOCK_PI` | **priority inheritance**: the owner runs at the priority of its most urgent waiter | none |
| Robust list | if an owner dies, the kernel marks its locks and wakes somebody | none |
| `futex_waitv` | waits for any of up to 128 futexes | none; a shared counter does it, as `stirred` |

**Priority inheritance** changes the contract: there the kernel does give the word a meaning. It holds the owner's thread id in the low 30 bits, with `FUTEX_WAITERS` (bit 31) and
`FUTEX_OWNER_DIED` (bit 30) above it, because the kernel has to know *whom* to speed up.

## A short history

| When | What |
| --- | --- |
| 2002 | First in Linux 2.5.7, with other semantics; the present form in 2.5.40. The paper *Fuss, Futexes and Furwocks* at the Ottawa Linux Symposium |
| 2003 | In the stable Linux 2.6.0 |
| 2003 on | Drepper's *Futexes Are Tricky*, revised for years (version 1.6 is quoted here) |
| 2.6.22, 2.6.28 | `FUTEX_PRIVATE_FLAG`; `FUTEX_CLOCK_REALTIME` |
| 2014 | CVE-2014-3153, a bug in requeueing priority-inheriting futexes, let ordinary programs become root. "Tricky" also holds for kernels |
| 5.16 | `futex_waitv` |
| 6.7, January 2024 | `futex_wait`, `futex_wake` and `futex_requeue` as calls of their own, to end the overloaded one |

## The same idea everywhere

| System | Wait / wake |
| --- | --- |
| Windows 8 and later | `WaitOnAddress` / `WakeByAddressSingle`, `WakeByAddressAll` |
| OpenBSD, FreeBSD | `futex`; `_umtx_op` |
| C++20 | `std::atomic::wait` / `notify_one`, `notify_all` |
| WebAssembly threads | `memory.atomic.wait32`, `wait64` / `memory.atomic.notify` |
| JavaScript | `Atomics.wait` / `Atomics.notify` |
| Rust's standard library on Linux | `Mutex` is a futex with the states 0, 1 and 2 |
| **InvisOS** | `wait_word` / `wake_word` |

On Linux `pthread_join` is a futex too: the kernel clears a word when a thread ends, and wakes who waits there. InvisOS uses `wait` with the thread's id instead.

# How the project uses it {#project}

A search through the tree gives a surprise: no program calls `lock_take`. Only tests do (`tests/session/processes`). The programs in Veil use `wait_word` and `wake_word` **directly**, and not as locks but to
tell each other that something happened. That shows how general the mechanism is. There are three patterns.

## Pattern 1: a counter that only goes up

The desktop's main thread waits for keys, the mouse, the clock, programs' wishes and terminals. Each has a thread that calls `stir`:

```veil
ghost stir                                  vvv userspace/lib/phantom.veil
    stirred v 0 < stirred v 0 plus 1
    wake_word stirred

haunt while leaving isnt 1                  vvv the main loop of seance, shortened
    seen < stirred v 0                      vvv 1. remember the count FIRST
    take_keys                               vvv 2. then do all there is to do
    take_moves
    take_wishes
    draw_all
    wait_word stirred, seen                 vvv 3. sleep if nothing has come since
```

The order is the whole trick. If a key comes during step 2, the counter isn't `seen` any more, so step 3 returns at once. Reading the counter *after* the work would bring the lost
wake-up back. One word stands for "any of five things", which is what `futex_waitv` does with more machinery.

*A fine point:* `stir` adds with a load and a store, not `ATOMIC_ADD`, and several threads call it. Two can then count as one. Both store a number other than `seen` and both wake,
so the main thread normally wakes all the same. The remaining risk is a thread that is stopped between its load and its store for long enough: it would later write an *older* number back, possibly just the one being waited for.
With `ATOMIC_ADD` there would be nothing to think about.

## Pattern 2: a hand-off

`phantom_listen` reads what a program writes to its terminal, and the main thread puts it in the picture. They share one buffer, and the word says whose turn it is:

| `heard_count` | Whose buffer | Who waits |
| --- | --- | --- |
| 0 | the reader's: it may fill it | the main thread, on `stirred` |
| *n* | the main thread's: *n* bytes to take | the reader: `wait_word heard_count, n` |

`medium` does the same **between two processes**, with `tray v turn` in memory that both have: the process that fetches sets it to 1 and waits until the window's process sets it back to 0.
No lock is needed, since only one side at a time may touch the data.

## Pattern 3: waking to say goodbye

To stop a thread that sleeps on a word, a flag alone isn't enough, and neither is a wake. The word itself must change:

```veil
p v closed < 1                              vvv why
p v heard_count v 0 < 0                     vvv the CHANGE, or it would sleep on
wake_word <p v heard_count>
thread_wait p v reader, 0
```

## In shared memory

The test `processes` puts a lock and a number in a shared segment and lets several processes count. The code is the same `lock_take`. Nothing in the library knows the difference; it is all in how the kernel [names the channel](#channel).

# Building more from two calls {#recipes}

A lock is only the first thing to build. These four were written for this manual and tested on the InvisOS VM with six threads each. They are in `docs/threads/lab/recipes.inc`.

**Semaphore**: a number of places. The word *is* that number, and a thread sleeps while it is 0.

{{recipe:sem}}

**Condition variable**: sleep until another thread changes something that a lock protects. The word is a counter, as in pattern 1, read *while the lock is still held*.

{{recipe:cond}}

Use it in a loop: take the lock, and while there is nothing to do, `cond_wait`. It can return without reason, as every condition variable can.
`cond_wake` wakes all. They then all want the same lock, which is exactly the herd that Linux's `FUTEX_CMP_REQUEUE` was made for.

**Barrier**: nobody goes on until all have come. The second word counts rounds, so that a fast thread in the next round can't be confused with a slow one in this round.

{{recipe:barrier}}

**Once**: the first caller does it, the others wait until it is *done*, not just begun.

{{recipe:once}}

| Test on the VM | Result |
| --- | --- |
| Semaphore of 2, six threads × 20: most inside at once | 2 |
| Condition, two makers and four takers: items taken of 200 | 200 |
| Barrier, six threads, 60 rounds: seen too early | 0 |
| Once, six callers of a function that sleeps: calls; returned too early | 1; 0 |

## Choosing what the word says {#aba}

A futex waits for a *value*, not for an *event*. If the word goes A→B→A while you sleep, you see nothing: the **ABA problem**. On the VM, with a thread asleep in `wait_word(word, 0)`:

| What the other thread does | Noticed? |
| --- | --- |
| stores 1, stores 0, `wake_word` | **no**, it sleeps on |
| stores 1, `wake_word` | yes |

| The word is | ABA | Good for |
| --- | --- | --- |
| a **state** (the lock's 2, a semaphore's 0) | harmless: if it is 2 again, sleeping is right again | "while this is so, I can't go on" |
| a **counter** that only goes up | doesn't occur in practice: 64 bits never wrap. Linux's 32 bits could, in theory | "has anything happened since?" |
| a **flag** that is set and cleared | **a bug**, unless the sleeper itself clears it | a hand-off between exactly two |

# The other half: threads {#threads}

## What a thread needs

To the kernel of InvisOS a thread is an entry in the process table with its own registers, id and kernel stack, whose *leader* owns the memory and files. `thread_create(entry, stack, argument)` makes one,
but it expects somebody else to find a stack. That is the job of `thread_start`.

{{figure:stacks|Where the 48 stacks are, and the table that says who has which.}}

| Constant | Value | Meaning |
| --- | --- | --- |
| `STACKS` | `0xe00_0000` | just after the area of `mmap`, which ends there |
| `STACK_SHIFT` | 18 | 2<sup>18</sup> = 256 KiB each |
| `STACKS_MOST` | 48 | 12 MiB of addresses in all. Pages are only given when touched, so an unused stack costs nothing |
| `TABLE` | `0x705_0000` | 48 words, which begin as 0 because fresh memory is cleared |

## thread_start, in four moves

1. **Claim** (lines 24–34). Goes through the table with `ATOMIC_CAS` 0→-1. It is the lock's fast path again: two threads that start threads at the same time can't get the same stack. If all are taken: `-EAGAIN`.
2. **Prepare** (36–45). The stack's end is `STACKS + (slot + 1) × 256 KiB`. The function goes at end − 16 and the argument at end − 8.
3. **Create** (46). `thread_create(first, end − 16, 0)`.
4. **Record** (47–53). The id replaces -1, or, after an error, 0 gives the stack back.

```iasm
first:                          ; the new thread's first instructions
    POP r2                      ; the function
    POP r1                      ; its argument
    CALLR r2
    MOV r1, r0                  ; what it returned is the status
    CALL thread_exit
```

Why the detour through `first`? A function ends with `RET`, and a new thread has nobody to return to. `first` is the caller that it would otherwise lack.

**Why -1?** The id isn't known until `thread_create` returns, but the stack must be reserved before. -1 means "taken, owner not known yet", and can't be an id.

## thread_wait

It waits with `wait(id)`, again after `-EINTR`, and only *then* clears the table entry. The order matters: until the thread has ended, it is standing on that stack. That's also why a thread can't free its own stack, and why **every thread must be waited for**.
Any thread of the process may do it, but only one gets the status; a second gets `-ECHILD`.

## Life of a thread

| Moment | Table | Kernel |
| --- | --- | --- |
| before | 0 | – |
| claimed | -1 | – |
| running | id | RUNNABLE or SLEEPING |
| function returned | id | ZOMBIE, with its status |
| after `thread_wait` | 0 | gone |

# Measured {#measured}

## On the InvisOS VM

With `--deterministic` the VM's clock counts 100 ns for each instruction, so times can be read as numbers of instructions, kernel and timer interrupts included. `docs/threads/lab/futexlab.iasm`, 1000 times each, less the cost of the empty loop:

| Operation | Time each | Instructions, about |
| --- | --- | --- |
| `lock_take` + `lock_free`, nobody else | 1.6 µs | **16** |
| `wait_word`, refused because the word differs | 36.5 µs | 365 |
| `wake_word`, with nobody asleep | 42.3 µs | 423 |

A kernel lock would need two calls for each pair, some 790 instructions instead of 16: **about 50 times as many**. That is the reason for futexes, in one number.

**How often is the kernel needed?** Threads each take the lock 400 times, with about 50 instructions inside:

| Threads | Pairs | `wait_word` | `wake_word` | Counted |
| --- | --- | --- | --- | --- |
| 1 | 400 | 0 | 0 | 400 |
| 2 | 800 | 0 | 0 | 800 |
| 4 | 1600 | 0 | 0 | 1600 |
| 8 | 3200 | 13 | 10 | 3200 |

With one processor, threads only collide when a turn ends *inside* the critical section. So 99.7% of the frees didn't call the kernel, even with eight threads.

**When the owner sleeps.** Now four threads, 10 rounds each, and the owner sleeps 1 ms while it has the lock, as it would for a disk:

| | Until all are done | Processor time used | `wait_word` | `wake_word` |
| --- | --- | --- | --- | --- |
| The futex lock | 45.8 ms | **10.8 ms** | 121 | 38 |
| A spin lock | 48.7 ms | **35.7 ms** | 0 | 0 |

Both take about as long, since 40 ms of it is sleep. But spinning uses 3.3 times the processor, all of it taken from other programs. The 121 waits for 40 rounds are the herd: each free wakes every waiter, and all but one go back to sleep.

*To be fair:* with short sections and eight threads, the spin lock took 28.3 ms and the futex 26.0 ms, and with fewer threads the spin lock was slightly faster (11.6 against 12.0 ms for four). Simple code wins while nobody collides.

## On Linux {#onlinux}

The same lock in C (see [Appendix B](#clab)), waking one instead of all, on a Ryzen 7 3700X with Linux 7.0. One million rounds for each thread, the middle of three runs:

| Threads | Per round | Waits | Wakes | Frees that called the kernel |
| --- | --- | --- | --- | --- |
| 1 | 8.8 ns | 0 | 0 | 0% |
| 2 | 18.8 ns | 53,609 | 106,786 | 5.3% |
| 4 | 27.9 ns | 179,937 | 293,846 | 7.3% |
| 8 | 28.5 ns | 371,157 | 637,139 | 8.0% |

- One system call that wakes nobody takes 180 ns, about **20 times a whole take and free** without one.
- With one thread, `strace` shows a single `futex` call for a million rounds, and the lock's own count says that it isn't the lock's.
- There are more wakes than waits: the price of "may be waiting". A thread that gets the lock by `XCHG` leaves a 2 behind even if nobody sleeps.

# Checked {#checked}

## An argument

**Only one owner.** A thread gets the lock only by an atomic instruction that found 0 and stored something else. After it the word isn't 0 until the owner stores 0. So no second thread can find 0 in the meantime.

**Nobody sleeps for ever.** A thread falls asleep only when the kernel sees 2. While the word is 2 somebody has the lock, or will pass through `XCHG` again. Only an owner takes the 2 away, with the swap in `lock_free`, and it then always calls `wake_word`, which wakes everybody. Each of them looks again, and either gets the lock or writes 2 again.

## Every possible order {#model}

Tests try a few interleavings. `docs/threads/lab/model.py` tries **all** of them: it follows every order of the atomic steps, and looks for two owners or for a state in which nobody can go on. It then shows the shortest way there. Three rounds for each thread:

| Version | 2 threads | 3 threads | 4 threads |
| --- | --- | --- | --- |
| **`threads.iasm` as it is** | right, 283 states | right, 6,418 | right, 127,903 |
| Wakes one instead of all | right | right | right, 138,667 |
| Wakes all; takes it as 1 after sleeping | right | right | right, 220,873 |
| Wakes **one**; takes it as **1** after sleeping | right | **sleeps for ever** | **sleeps for ever** |
| Sleeps **without comparing** | **sleeps for ever** | **sleeps for ever** | **sleeps for ever** |

The fourth row is the classic mistake. The shortest way to it:

| Step | What happens | Word |
| --- | --- | --- |
| 1 | T1 takes the lock | 1 |
| 2 | T2 writes 2 and sleeps | 2 |
| 3 | T3 writes 2 and sleeps | 2 |
| 4 | T1 frees, and wakes T2 only | 0 |
| 5 | T2 takes it **as 1**, and forgets T3 | 1 |
| 6 | T2 frees. It was 1, so it wakes nobody | 0 |
| 7 | The lock is free, and **T3 sleeps for ever** | 0 |

**What this says about InvisOS.** It is often said that a thread *must* take the lock as 2 after sleeping. That is true where one is woken, as on Linux. The third row shows that with InvisOS's wake-all it isn't strictly needed, since no sleeper is ever left behind. Taking it as 2 is still right: one `XCHG` does it all, and the lock
would stay correct if `wake_word` ever learned to wake only one.

Row 4 also shows that two threads are not enough to test a lock: its bug doesn't exist with two.

The model is small: at most 4 threads, with each system call as one step, as in InvisOS. It checks the algorithm, not the assembly or the VM.

## The project's own tests

`tests/session/processes` checks, among 85 things: four threads that count to 1600 under the lock, that the lock is 0 afterwards, `wait_word` and `wake_word` with good and bad addresses, all 48 stacks and the `-EAGAIN` after them, and the lock between processes. It runs twice, and the traces of both runs must be the same.

# Pitfalls and limits {#limits}

| Mistake | What happens | Instead |
| --- | --- | --- |
| Taking a lock you already have | you wait for yourself, for ever | it isn't recursive: split the function |
| Two locks in different orders | A waits for B, and B for A: **deadlock** | one fixed order for all |
| Taking a lock in a signal handler | if the program had it, it never continues | only set a word there |
| Ending a thread that has a lock | nobody frees it | free it first. There are no robust locks |
| `fork` while another thread has a lock | the child's copy is taken, and its owner isn't there | fork before starting threads, or take the locks first |
| Waking before changing | the sleeper looks, sees the old value and sleeps | change, then wake |
| Waking without changing | in InvisOS nothing happens | let the word count |
| `if` instead of `while` around a wait | a signal or a barging thread breaks it | always check again |
| A lock not on a multiple of 8 | `wait_word` gives `-EINVAL`, which `lock_take` ignores: it spins | align it |
| A lock on the stack of a thread that ends | others sleep on memory that is used again | global or shared memory |

**Limits of this implementation:**

- **Not fair.** Barging is allowed, so in principle a thread can always lose.
- **Priority inversion.** A real-time thread that waits for a lock depends on an ordinary owner, and a real-time thread in between can keep that owner from running. There is no priority inheritance.
- **No timeout**, and no `lock_try`. The second would be just the first `CAS`.
- **Everyone is woken.** With 48 threads on one lock, each contended free wakes up to 47 of them.
- **Stacks have no guard page.** They lie next to each other, so a thread that needs more than 256 KiB writes into the stack below, without a fault.
- **A forked child inherits the table.** `fork` copies the memory, but only the calling thread. The stacks of the parent's other threads stay marked as taken in the child, where nobody can free them: with three threads in the parent, the child could start 45, not 48. After `exec` it is clean again.

# Exercises {#exercises}

1. Write `lock_try(r1)`, which gives 0 if it got the lock and something else if not, without waiting.
2. `lock_free` ends with `JZ wake_word`, not `CALL`. Why does that work, and where does `wake_word` find the address?
3. A colleague "optimizes" `lock_take`: after `wait_word` it jumps to `lock_take` instead of `lock_more`. Is it still correct here? On Linux, waking one?
4. Change `lock_free` so that it stores 0 with `STORE64` after looking at the word with `LOAD64`. Find an order in which a thread sleeps for ever.
5. Why does `wait_word` ask for permission to *write* if it only reads?
6. In the main loop of `seance`, move `seen < stirred v 0` to just before `wait_word`. What breaks, and how would it look to the user?
7. Design `wake_some(address, count)` for InvisOS. Which file changes first, and what must `wakeup` do differently?

**Answers.**

1. `CLEAR r0`, `LIT r2, 1`, `ATOMIC_CAS r0, r1, r2`, `RET`. `r0` is the old value, and 0 means that it was free and is now yours.
2. It is a tail call: `wake_word` returns straight to the caller of `lock_free`. `r1` still has the lock's address, because nothing has changed it.
3. A thread that wakes may then take it as 1. Here that is correct (row 3 of [the table](#model)), because all are woken. On Linux it is row 4: a sleeper can be forgotten.
4. A loads 1. B swaps in 2 and sleeps. A stores 0 and, since it saw 1, wakes nobody. Looking and freeing must be one step, so it has to be `XCHG`.
5. So that a page shared after a `fork` gets its own frame first. Also, a word that you may not write can't be one that you use to coordinate. (Linux is less strict here, and lets you wait on private memory that you can only read.)
6. What comes between the last `take_` and reading the counter is counted as seen. The desktop would show a key only with the next event: a "sticky" keyboard, now and then.
7. `syscalls.yaml`, with a new number, since numbers never change. `wakeup` would stop after *count* matches. But it goes by slot, so low slots would always win; for fairness it would need to know who came first.

# Appendix A: threads.iasm, line by line {#listing .appendix}

The file as it is in the repository, unchanged since the commit "Add threads, a priority scheduler, shared memory and mailboxes". The numbers are those used in this manual.

{{listing}}

# Appendix B: the futex lab for Linux {#clab .appendix}

Try it: `gcc -O2 -pthread futex.c -o futex`, then `./futex 1` and `./futex 8`. Then break it: take it as 1 after waiting, or pass 1 instead of 2 to `FUTEX_WAIT`, and see what happens. It may take several runs, which is the point of [checking every order](#model).

{{clab}}

The plain C operations used here are sequentially consistent, the strongest order. A real library uses *acquire* to take a lock and *release* to free it: what happened before the free is then visible after the take.

# Appendix C: reference {#reference .appendix}

## The calls

| Call | Result |
| --- | --- |
| `thread_start(function, argument)` | the id; `-EAGAIN`: no stack left, or the kernel has no room for another thread |
| `thread_wait(id, status or 0)` | the id; `-ECHILD`: there is no such thread, or it was waited for already. The status is stored × 256 |
| `lock_take(lock)` | returns when it is yours |
| `lock_free(lock)` | only for the owner. Ignore the result |
| `wait_word(address, value)` | 0: the word is different. `-EINTR`, `-EINVAL` (not a multiple of 8), `-EFAULT` |
| `wake_word(address)` | 0, whether anybody slept or not. `-EINVAL`, `-EFAULT` |

## Words

| Word | Meaning |
| --- | --- |
| ABA | a value that changes and changes back, so that nobody notices |
| atomic | in one step, which nothing can come between |
| barging | taking a lock before those who already wait |
| channel | in the InvisOS kernel, the number that a sleeper waits for |
| contention | two threads want the same lock at the same time |
| critical section | code that only one thread at a time may be in |
| fast path, slow path | the usual case without the kernel, and the rare one with it |
| lost wake-up | a wake that comes just before the sleep it was for |
| mutex | a lock: one owner at a time |
| preemption | the timer ends a thread's turn, wherever it is |
| spurious wake-up | returning from a wait although nothing has changed |
| thundering herd | many are woken, and only one can go on |

## Sources

- The code: `userspace/lib/threads.iasm`, `kernel/threads.veil`, `kernel/schedule.veil`, `kernel/entry.iasm`, `kernel/signal.veil`, `crates/invis-vm/src/lib.rs`, and for the users `seance.veil`, `medium.veil` and `phantom.veil`. The project's manual has the overview, in "The kernel".
- Hubertus Franke, Rusty Russell, Matthew Kirkwood: [Fuss, Futexes and Furwocks: Fast Userlevel Locking in Linux](https://www.kernel.org/doc/ols/2002/ols2002-pages-479-495.pdf), Ottawa Linux Symposium 2002.
- Ulrich Drepper: [Futexes Are Tricky](https://www.akkadia.org/drepper/futex.pdf), version 1.6.
- The Linux manual: [futex(2)](https://man7.org/linux/man-pages/man2/futex.2.html) and [futex_waitv(2)](https://man7.org/linux/man-pages/man2/futex_waitv.2.html).
- [Linux 6.7](https://kernelnewbies.org/Linux_6.7) at Kernel Newbies, for the new calls.
- The measurements, the model and the recipes were made for this manual and are in `docs/threads/lab/`.
