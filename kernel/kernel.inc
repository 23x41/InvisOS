; Numbers shared by every kernel module. Each module includes this file once.
; The VM's side of these layouts is described in docs/ISA.md.

    .include "../include/syscalls.inc"

; Memory
.equ KERNEL_BASE, 0x8000_0000_0000     ; kernel address of physical address 0
.equ PAGE_SIZE, 4096
.equ PAGE_SHIFT, 12
.equ PAGE_OFFSET, 0xfff
.equ FRAME_MASK, 0xffff_ffff_f000      ; frame address bits of a page table entry
.equ KERNEL_STACK_SIZE, 0x4000         ; at the top of physical memory
.equ POOL_ORDER, 7                     ; the buddy pool is 2^7 pages
.equ POOL_PAGES, 128
.equ POOL_SIZE, 0x8_0000

; Page table entry bits
.equ PTE_PRESENT, 1
.equ PTE_WRITE, 2
.equ PTE_EXECUTE, 4
.equ PTE_USER, 8
.equ PTE_COW, 0x200                    ; the kernel's own bit: copy on write
.equ PTE_PERMISSIONS, 0xe0e            ; the bits MAP_PAGE takes
.equ PTE_NOT_WRITE_OR_COW, 0xffff_ffff_ffff_fdfd   ; clears PTE_WRITE and PTE_COW
.equ PTE_USER_CODE, 0xe                ; user, write, execute: a program's own pages
.equ PTE_USER_DATA, 0xa                ; user, write: zero-filled pages

; Control registers
.equ CR_CONTEXT, 0
.equ CR_KERNEL_STACK, 1
.equ CR_CAUSE, 2
.equ CR_FAULT_ADDRESS, 3
.equ CR_FAULT_ACCESS, 4
.equ CR_PAGE_TABLE, 5
.equ CR_PENDING, 6

; Trap causes and interrupts
.equ CAUSE_ILLEGAL, 0
.equ CAUSE_DIVIDE, 1
.equ CAUSE_BREAKPOINT, 2
.equ CAUSE_MEMORY, 3
.equ CAUSE_PRIVILEGED, 4
.equ CAUSE_DEVICE, 5
.equ CAUSE_UNIMPLEMENTED, 6
.equ CAUSE_SYSCALL, 7
.equ TIMER_IRQ, 0
.equ CONSOLE_IRQ, 1
.equ CONSOLE_IRQ_BIT, 2                ; 1 << CONSOLE_IRQ, in CR_PENDING
.equ ACCESS_READ, 0
.equ ACCESS_WRITE, 1
.equ ACCESS_EXECUTE, 2

; Device registers
.equ CONSOLE, 0                        ; read a byte, or write one
.equ CONSOLE_STATUS, 1                 ; what is waiting:
.equ STATUS_BYTE, 1                    ;   a byte
.equ STATUS_END, 2                     ;   the end of input

; Context block: the VM's part of a process
.equ CTX_R0, 0
.equ CTX_R1, 8
.equ CTX_R2, 16
.equ CTX_R3, 24
.equ CTX_R4, 32
.equ CTX_R5, 40
.equ CTX_R6, 48
.equ CTX_SP, 256
.equ CTX_PC, 264
.equ CTX_FLAGS, 272
.equ CTX_PAGE_TABLE, 288
.equ CTX_ID, 296
.equ CTX_SIGNALS, 312                  ; pending signals, one bit each (SIGNAL sets them)
.equ CTX_ENDED, 320
.equ CTX_STATUS, 328
.equ CTX_SIZE, 336
.equ CTX_SAVED, 280                    ; r0-r31, sp, pc and flags: what a signal saves

; Process: a context block, then the kernel's own fields
.equ PROC_SLOT, 336                    ; index in the process table
.equ PROC_STATE, 344                   ; RUNNABLE, SLEEPING or ZOMBIE
.equ PROC_CHANNEL, 352                 ; what a sleeping process waits for
.equ PROC_WAKE, 360                    ; in SYS_SLEEP: the clock time to wake at
.equ PROC_PARENT, 368                  ; the parent process, or 0
.equ PROC_PGID, 376                    ; process group
.equ PROC_MASK, 384                    ; blocked signals
.equ PROC_RESTORER, 392                ; where signal handlers return to
.equ PROC_BLOCKED, 400                 ; 1: its pc is at a SYSCALL to run again
.equ PROC_FAULT, 408                   ; the cause + 1 of a fault that sent a signal
.equ PROC_FAULT_ADDRESS, 416
.equ PROC_HANDLERS, 424                ; 32 words: 0 default, 1 ignore, or a handler
.equ PROC_FILES, 680                   ; MAX_FILES open files, 0 = none
.equ PROC_SIZE, 1024
.equ MAX_PROCS, 32
.equ LAST_SLOT, 31
.equ MAX_FILES, 16
.equ FILES_BYTES, 128                  ; MAX_FILES words
.equ DEFAULT_PRIORITY, 1
.equ RUNNABLE, 1
.equ SLEEPING, 2
.equ ZOMBIE, 3
.equ SYSCALL_LENGTH, 1                 ; groups in a SYSCALL instruction
.equ WOULD_BLOCK, -1000                ; returned by a call that must wait; r1 = channel
.equ PAUSE_CHANNEL, 1                  ; never woken: only a signal ends pause
.equ SLEEP_CHANNEL, 2                  ; woken by the clock, see PROC_WAKE

; Signals (the numbers are in syscalls.inc)
.equ SIGNAL_FRAME, 304                 ; return address, CTX_SAVED bytes, old mask; 16-aligned
.equ SIG_DEFAULT, 0
.equ SIG_IGNORE, 1
.equ UNBLOCKABLE, 0x200                ; SIGKILL's bit
.equ FLAG_BITS, 15                     ; the flags a program may set

; Open files: KIND, REFS, then a pipe
.equ FILE_KIND, 0
.equ FILE_REFS, 8
.equ FILE_PIPE, 16
.equ FILE_SIZE, 24
.equ KIND_CONSOLE, 1
.equ KIND_PIPE_READ, 2
.equ KIND_PIPE_WRITE, 3

; Pipes: a page of buffer used as a ring
.equ PIPE_BUFFER, 0
.equ PIPE_START, 8
.equ PIPE_COUNT, 16
.equ PIPE_READERS, 24
.equ PIPE_WRITERS, 32
.equ PIPE_SIZE, 40
.equ PIPE_CAPACITY, 4096

; Console requests for SYS_IOCTL
.equ GET_FOREGROUND, 1
.equ SET_FOREGROUND, 2
.equ SET_RAW, 3

; Programs: arguments for exec are gathered in a page laid out like this
.equ ARGS_COUNT, 0                     ; argv strings
.equ ARGS_ENV_COUNT, 8                 ; envp strings
.equ ARGS_BYTES, 16                    ; bytes of strings
.equ ARGS_STRINGS, 24                  ; the strings, each ending in 0
.equ ARGS_MAX_BYTES, 2048
.equ ARGS_MAX_COUNT, 64                ; argv and envp strings together
.equ ARGS_POINTERS, 2560               ; where the pointer arrays are built
.equ ARGS_PATH, 3840                   ; the path, up to PATH_MAX bytes
.equ PATH_MAX, 256
.equ MAX_FILES_BOOT, 32                ; named boot modules
.equ BOOT_FILE_SIZE, 32                ; name, name length, text, text length
.equ WAIT_NO_HANG, 1                   ; SYS_WAIT option

; Boot information from the loader
.equ BOOT_MEMORY_SIZE, 0
.equ BOOT_FREE, 8
.equ BOOT_MODULES, 16
.equ BOOT_LIST, 24
.equ BOOT_ENTRY_SIZE, 32               ; text, length, name, length

; User address space
.equ USER_LOWEST, 0x1000               ; programs may not start below this
.equ USER_DEMAND_START, 0x100_0000     ; pages from here up to the stack top
.equ USER_STACK_TOP, 0x1000_0000       ; are zero-filled when first touched

; Scheduling
.equ TIME_SLICE, 200_000               ; nanoseconds: 2000 instructions when deterministic
