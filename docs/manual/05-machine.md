# The machine {#machine}

This is the computer that invisible programs run on, as it behaves today. Every instruction
is listed in [the first appendix](#opcodes).

## Registers

| Register | Size | Starts as |
| --- | --- | --- |
| `r0`-`r31`, general purpose | 64 bits | 0 |
| Stack pointer, `sp` | 64 bits | 268435456, just past the end of memory |
| Program counter, `pc` | 64 bits | 0, or the image's start address |
| Flags | 4 bits | All clear |
| Mode | kernel or user | Kernel |
| Control registers 0-8 | 64 bits | 0 |

`r1` also starts with the address of the boot table described below. No general register is
special to the hardware; `r0` is an ordinary register, not a fixed zero. The stack pointer
isn't an instruction operand. Read it with `GETSP` and write it with `SETSP`. The hardware has
no calling convention. The kernel's is in [its chapter](#kernel).

## Memory

Memory is 256 MiB of bytes, cleared to zero. A program that runs without a kernel, such as
Hello World, has all of it in kernel mode and can overwrite its own instructions. Under the
kernel, each user program sees only its own pages; see [Modes and memory](#modes). Loads and
stores are little-endian and may be unaligned. The address is always a register plus a
number:

```iasm
    LOAD64 r1, r2, 8        ; r1 = the 8 bytes at r2 + 8
    STORE64 r2, 8, r1       ; the 8 bytes at r2 + 8 = r1
```

Loads shorter than 64 bits fill the rest with zeros. Use `SEXT8`, `SEXT16` or `SEXT32`
afterwards for signed values.

## The stack

`PUSH` lowers `sp` by 8 and stores a register; `POP` does the reverse. `CALL` pushes the
address of the next instruction and jumps, and `RET` pops it. A function that calls another
doesn't need to save a return address, but must save any registers it still needs.

## Flags and conditions

Comparing sets the flags, and a later instruction acts on them:

```iasm
    CMP r1, r2              ; works out r1 - r2 and keeps only the flags
    JL smaller              ; signed: jump if r1 < r2
    JC below                ; unsigned: jump if r1 < r2
```

| Meaning after `CMP a, b` | Unsigned | Signed |
| --- | --- | --- |
| a = b | `JZ` | `JZ` |
| a ≠ b | `JNZ` | `JNZ` |
| a < b | `JC` | `JL` |
| a ≥ b | `JNC` | `JGE` |
| a > b | `JA` | `JG` |
| a ≤ b | `JBE` | `JLE` |

The signed tests compare the sign and overflow flags, so they are right even when the
subtraction overflows. `LOOP` counts a register down and jumps without touching the flags.
Exactly which instructions set which flags:

{{section:docs/ISA.md#Flags}}

## Floating point {#float}

Floating-point numbers live in the same registers as everything else, as the 64 bits of an
IEEE 754 double. Assembly has no way of writing 1.5, so it is written as its bits:

```iasm
    LIT r1, 0x3ff8000000000000  ; 1.5
    LIT r2, 0x4000000000000000  ; 2.0
    FMUL r3, r1, r2             ; r3 = 3.0
    FCMP r2, r3                 ; is 2 < 3?
    JC smaller                  ; yes
    F_TO_INT r4, r3             ; r4 = 3, an ordinary integer
```

| Meaning after `FCMP a, b` | Jump |
| --- | --- |
| a = b | `JZ` |
| a ≠ b, or either is NaN | `JNZ` |
| a < b | `JC` |
| a ≤ b | `JBE` |
| a > b, a ≥ b | `FCMP b, a`, then `JC` or `JBE` |
| either is NaN | `JO` |

In detail:

{{section:docs/ISA.md#Floating point}}

## Devices

A device is reached with `IN` and `OUT` and a *device register* number, which is itself held
in a general register. There are the console, the sizes of the disks, the network card, the display, the pointer and the sound card:

{{section:docs/ISA.md#Device registers}}

### Disks

{{section:docs/ISA.md#Disks}}

### The network card

{{section:docs/ISA.md#The network card}}

### The display and the pointer {#display}

{{section:docs/ISA.md#The display and the pointer}}

### Keys that go down and up {#keys}

{{section:docs/ISA.md#Keys that go down and up}}

### Sound {#sound-card}

{{section:docs/ISA.md#Sound}}

### Guests {#guest-blocks}

{{section:docs/ISA.md#Guests}}

## Traps

A trap is the machine refusing to carry out an instruction. If a user program caused it and
the kernel has a handler for it, the kernel takes over, as described below. Otherwise the VM
prints the reason and exits with status 70. `pc` still points at the instruction that caused
it, which is the number in the message.

| Trap | Cause |
| --- | --- |
| `illegal instruction` | Unassigned opcode, register above 31, or a badly formed number |
| `division by zero` | `DIVU`, `DIVS`, `MODU` or `MODS` with a zero divisor |
| `memory fault at address …` | An address that is outside memory, unmapped or forbidden, including by the stack or `pc` |
| `… is privileged` | A privileged opcode in user mode |
| `no device register …` | `IN` or `OUT` with a register that doesn't exist |
| `breakpoint` | The `BREAK` instruction; in the debugger it only pauses |
| `… is not implemented yet` | An assigned opcode that the VM doesn't support so far |
| `SYSCALL with no handler` | `SYSCALL` in kernel mode, or before the kernel set a handler |

`PANIC` stops the machine with the kernel's own message, and `WAIT_IRQ` stops it when no
interrupt could ever come.

## Modes and memory {#modes}

A program on its own runs in kernel mode, which is why Hello World may use `HALT` and `OUT`,
both marked **K** in the appendix. User programs ask the kernel instead, through `SYSCALL`,
which is not privileged.

{{section:docs/ISA.md#Modes and memory}}

### Page tables

{{section:docs/ISA.md#Page tables}}

## Traps and interrupts

{{section:docs/ISA.md#Traps and interrupts}}

### Control registers

{{section:docs/ISA.md#Control registers}}

### Context blocks

{{section:docs/ISA.md#Context blocks}}

### The clock and the timer

{{section:docs/ISA.md#The clock and the timer}}

### What the kernel opcodes do

{{section:docs/ISA.md#Kernel opcodes}}

## Boot

{{section:docs/ISA.md#Boot}}

## Running rules

{{section:docs/ISA.md#Running}}

## VirtualBox, without Linux {#virtualbox}

The VM's core doesn't know what is around it. On Linux, `invis-vm` gives it a terminal, files and
sockets. `crates/invis-box` is the other host: it gives it the hardware of a PC, and nothing lies below it.

{{section:docs/ISA.md#Without Linux}}
