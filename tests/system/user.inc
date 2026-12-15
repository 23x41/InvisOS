; Shared by the user programs of the system tests: the provisional system calls
; (Q20) and a few routines. Include it first; each program starts at `start`,
; which it makes .global.

.equ SYS_EXIT, 1
.equ SYS_PUTC, 2
.equ SYS_FORK, 3
.equ SYS_GETPID, 4

; Prints the string at r1. Changes r0-r6.
print:
    MOV r6, r1
    CLEAR r2            ; length so far
    LIT r5, 27
print_length:
    LOAD8 r3, r6, 0
    INC r6
    CMPI r3, 80
    JZ print_next
    MUL r2, r2, r5
    ADD r2, r2, r3
    JMP print_length
print_next:
    TEST r2, r2
    JZ print_done
    LOAD8 r3, r6, 0
    LOAD8 r4, r6, 1
    MUL r3, r3, r5
    ADD r1, r3, r4
    LIT r0, SYS_PUTC
    SYSCALL
    ADDI r6, r6, 2
    DEC r2
    JMP print_next
print_done:
    RET

; Prints r1 as one decimal digit. Changes r0 and r1.
print_digit:
    ADDI r1, r1, '0'
    LIT r0, SYS_PUTC
    SYSCALL
    RET

; Ends the program with status r1.
exit:
    LIT r0, SYS_EXIT
    SYSCALL

; Spends about 2 * r1 instructions. Changes r1.
spin:
    DEC r1
    JNZ spin
    RET
