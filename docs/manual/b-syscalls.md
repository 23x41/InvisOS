# System calls {#syscalls .appendix}

Every system call InvisOS has or will have, made from `syscalls.yaml` (question 12).
{{syscalls-built}} of the {{syscalls-listed}} are built; the others fail with `ENOSYS` until
the phase shown.

A program puts the number in `r0` and the arguments in `r1`-`r6`, then runs `SYSCALL`. The
result comes back in `r0`: 0 or more on success, or minus one of the error numbers below.
Every other register is kept. Strings are bytes ending in 0; a buffer is an address and a
length. A status from `wait` is the exit status shifted left 8 bits, or the number of the
signal that ended the process, as on Unix.

{{syscall-table}}

## Errors

{{error-table}}

## Signals

{{signal-table}}

## Constants

{{constant-tables}}
