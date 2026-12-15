; Numbers shared by every kernel module. Each module includes this file once.
; The VM's side of these layouts is described in docs/ISA.md.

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
.equ ACCESS_WRITE, 1
.equ ACCESS_EXECUTE, 2

; Context block: the VM's part of a process
.equ CTX_R0, 0
.equ CTX_R1, 8
.equ CTX_PC, 264
.equ CTX_PAGE_TABLE, 288
.equ CTX_ID, 296
.equ CTX_SIZE, 336

; Process: a context block, then the kernel's own fields
.equ PROC_SLOT, 336                    ; index in the process table
.equ PROC_SIZE, 512
.equ MAX_PROCS, 16
.equ LAST_SLOT, 15
.equ KILLED_STATUS, 128                ; plus the cause
.equ DEFAULT_PRIORITY, 1

; Boot information from the loader
.equ BOOT_MEMORY_SIZE, 0
.equ BOOT_FREE, 8
.equ BOOT_MODULES, 16
.equ BOOT_LIST, 24

; User address space
.equ USER_LOWEST, 0x1000               ; programs may not start below this
.equ USER_DEMAND_START, 0x100_0000     ; pages from here up to the stack top
.equ USER_STACK_TOP, 0x1000_0000       ; are zero-filled when first touched

; Scheduling
.equ TIME_SLICE, 200_000               ; nanoseconds: 2000 instructions when deterministic

; Provisional system calls (Q20). Number in r0, argument in r1, result in r0.
.equ SYS_EXIT, 1
.equ SYS_PUTC, 2
.equ SYS_FORK, 3
.equ SYS_GETPID, 4
