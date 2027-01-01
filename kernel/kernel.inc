; The numbers that the kernel's assembly needs: entry.iasm, exports.iasm and veil.iasm. The rest of the
; kernel is written in Veil and has them, with all the others, from kernel.veil.

    .include "../include/syscalls.inc"

.equ KERNEL_BASE, 0x8000_0000_0000     ; kernel address of physical address 0
.equ PAGE_SIZE, 4096
.equ PAGE_OFFSET, 0xfff
.equ POOL_ORDER, 8                     ; for the test of the allocators: a pool of 2^8 pages
.equ BOOT_MEMORY_SIZE, 0               ; in the boot information

; Control registers, causes of traps and interrupts
.equ CR_CONTEXT, 0
.equ CR_KERNEL_STACK, 1
.equ CR_CAUSE, 2
.equ CAUSE_SYSCALL, 7
.equ TIMER_IRQ, 0
.equ CONSOLE_IRQ, 1
.equ DISK_IRQ, 2
.equ NETWORK_IRQ, 3
.equ POINTER_IRQ, 4
.equ SOUND_IRQ, 5

; In a process: the context block that the VM fills, and then the kernel's own
.equ CTX_R0, 0
.equ CTX_R1, 8
.equ CTX_R2, 16
.equ CTX_R3, 24
.equ CTX_R4, 32
.equ CTX_R5, 40
.equ CTX_R6, 48
.equ CTX_PAGE_TABLE, 288
.equ PROC_BLOCKED, 400                 ; 1: its pc is at a SYSCALL to run again
.equ PROC_STACK, 808                   ; its kernel stack, a page
.equ PROC_SP, 816                      ; its kernel stack pointer while it isn't running
.equ STACK_GUARD, 0x5afe_57ac          ; at the bottom of every kernel stack
