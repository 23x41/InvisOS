; Numbers for programs and the library: system calls, errors and signals from
; syscalls.yaml, and a few more.

    .include "../../include/syscalls.inc"

.equ STDIN, 0
.equ STDOUT, 1
.equ STDERR, 2
.equ SIG_DEFAULT, 0
.equ SIG_IGNORE, 1
.equ WAIT_NO_HANG, 1                   ; wait option
.equ GET_FOREGROUND, 1                 ; console requests for ioctl
.equ SET_FOREGROUND, 2
.equ SET_RAW, 3
.equ SECOND, 1_000_000_000             ; nanoseconds
