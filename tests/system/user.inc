; Shared by the user programs of the system tests: a few routines on top of the
; system calls. Include it first; each program starts at `start`, which it makes
; .global.

    .include "../../include/syscalls.inc"

; Writes the byte in r1 to the console (descriptor 1). Changes r0-r3.
put_char:
    PUSH r1
    LIT r1, 1
    GETSP r2
    LIT r3, 1
    LIT r0, SYS_WRITE
    SYSCALL
    POP r1
    RET

; Prints the string at r1, of up to 128 bytes, with one write. Changes r0-r7.
print:
    MOV r6, r1
    CLEAR r2            ; length so far
    LIT r5, 27
print_length:
    LOAD8 r3, r6, 0
    INC r6
    CMPI r3, 80
    JZ print_decode
    MUL r2, r2, r5
    ADD r2, r2, r3
    JMP print_length
print_decode:
    GETSP r7
    ADDI r7, r7, -128   ; the bytes go below the stack
    SETSP r7
    CLEAR r1            ; bytes done
print_next:
    CMP r1, r2
    JZ print_write
    LOAD8 r3, r6, 0
    LOAD8 r4, r6, 1
    MUL r3, r3, r5
    ADD r3, r3, r4
    ADD r4, r7, r1
    STORE8 r4, 0, r3
    ADDI r6, r6, 2
    INC r1
    JMP print_next
print_write:
    MOV r3, r2
    MOV r2, r7
    LIT r1, 1
    LIT r0, SYS_WRITE
    SYSCALL
    ADDI r7, r7, 128
    SETSP r7
    RET

; Prints r1 as one decimal digit. Changes r0-r3.
print_digit:
    ADDI r1, r1, '0'
    JMP put_char

; Ends the program with status r1.
exit:
    LIT r0, SYS_EXIT
    SYSCALL

; Spends about 2 * r1 instructions. Changes r1.
spin:
    DEC r1
    JNZ spin
    RET
