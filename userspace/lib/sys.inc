; Numbers for programs and the library: those from syscalls.yaml, the file system's
; layout, and a few more.

    .include "../../include/syscalls.inc"
    .include "../../include/invisfs.inc"

.equ STDIN, 0
.equ STDOUT, 1
.equ STDERR, 2
.equ SECOND, 1_000_000_000             ; nanoseconds
.equ HEAP, 0x100_0000                   ; memory from here to the stack is there when used
