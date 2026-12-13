# The machine {#machine}

This is the computer that invisible programs run on, as it behaves today. Every instruction
is listed in [the first appendix](#opcodes).

## Registers

| Register | Size | Starts as |
| --- | --- | --- |
| `r0`-`r31`, general purpose | 64 bits | 0 |
| Stack pointer, `sp` | 64 bits | 16777216, just past the end of memory |
| Program counter, `pc` | 64 bits | 0, or the image's start address |
| Flags | 4 bits | All clear |

No general register is special to the hardware; `r0` is an ordinary register, not a fixed
zero. The stack pointer isn't an instruction operand. Read it with `GETSP` and write it with
`SETSP`. There is no calling convention yet. The example programs pass the first argument in
`r1` and say in a comment which registers a function changes.

## Memory

{{figure:memory|Memory today, and the address space planned for Phase 1.}}

Memory is 16 MiB of bytes, cleared to zero, shared by the program, its data and its stack.
Nothing is protected yet, so a program can overwrite its own instructions. Loads and stores
are little-endian and may be unaligned. The address is always a register plus a number:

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

## Devices

A device is reached with `IN` and `OUT` and a *device register* number, which is itself held
in a general register. So far there is one, the console:

{{section:docs/ISA.md#Device registers}}

## Traps

A trap is the machine stopping because an instruction can't be carried out. Today every trap
ends the program: the VM prints the reason and exits with status 70. `pc` still points at the
instruction that caused it, which is the number in the message.

| Trap | Cause |
| --- | --- |
| `illegal instruction` | Unassigned opcode, register above 31, or a badly formed number |
| `division by zero` | `DIVU`, `DIVS`, `MODU` or `MODS` with a zero divisor |
| `memory fault at address …` | Access outside the 16 MiB, including by the stack or `pc` |
| `no device register …` | `IN` or `OUT` with a register that doesn't exist |
| `breakpoint` | The `BREAK` instruction; in the debugger it only pauses |
| `… is not implemented yet` | An assigned opcode that the VM doesn't support so far |

In Phase 1 the kernel will handle traps itself, so that a fault ends only the program that
caused it. Page faults and privilege violations will be added then.

## Kernel mode

Opcodes marked **K** in the appendix are *privileged*: they will trap outside kernel mode.
The VM always runs in kernel mode today, so this has no effect yet. Programs use this now,
since `HALT` and `OUT` are privileged. From Phase 2 on, user programs will ask the kernel
through `SYSCALL`, which is not privileged.

## Running rules

{{section:docs/ISA.md#Running}}
