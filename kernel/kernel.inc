; Numbers shared by every kernel module. Each module includes this file once.
; The VM's side of these layouts is described in docs/ISA.md.

    .include "../include/syscalls.inc"
    .include "../include/invisfs.inc"

; Memory
.equ KERNEL_BASE, 0x8000_0000_0000     ; kernel address of physical address 0
.equ PAGE_SIZE, 4096
.equ PAGE_SHIFT, 12
.equ PAGE_OFFSET, 0xfff
.equ FRAME_MASK, 0xffff_ffff_f000      ; frame address bits of a page table entry
.equ KERNEL_STACK_SIZE, 0x4000         ; at the top of physical memory
.equ POOL_ORDER, 8                     ; the buddy pool is 2^8 pages
.equ POOL_PAGES, 256
.equ POOL_SIZE, 0x10_0000

; Page table entry bits
.equ PTE_PRESENT, 1
.equ PTE_WRITE, 2
.equ PTE_EXECUTE, 4
.equ PTE_USER, 8
.equ PTE_COW, 0x200                    ; the kernel's own bit: copy on write
.equ PTE_SHARED, 0x800                 ; also its own: shared memory, never copied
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
.equ CR_DISK, 7
.equ CR_DRAWN, 8                       ; bytes of drawing commands done
.equ DISK_BUSY, 1                      ; values of CR_DISK
.equ DISK_DONE, 2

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
.equ DISK_IRQ, 2
.equ DISK_IRQ_BIT, 4
.equ NETWORK_IRQ, 3
.equ NETWORK_IRQ_BIT, 8
.equ POINTER_IRQ, 4
.equ POINTER_IRQ_BIT, 16
.equ ACCESS_READ, 0
.equ ACCESS_WRITE, 1
.equ ACCESS_EXECUTE, 2
.equ ACCESS_WRONG, 3                    ; not an access: a wrong drawing command

; Device registers
.equ CONSOLE, 0                        ; read a byte, or write one
.equ CONSOLE_STATUS, 1                 ; what is waiting:
.equ STATUS_BYTE, 1                    ;   a byte
.equ STATUS_END, 2                     ;   the end of input
.equ CONSOLE_SIZE, 6                   ; read: rows * 65536 + columns, 0 if unknown
.equ REAL_TIME, 2                      ; read: seconds since 1970
.equ RANDOM, 3                         ; read: 64 random bits
.equ NET_ADDRESS, 4                    ; read: the network card's address, 0 if none;
                                       ;   write: 1 turns it on and 0 off
.equ NET_LENGTH, 5                     ; read: length of the next frame, 0 if none
.equ SCREEN, 7                         ; read: height * 65536 + width, 0 if none; write: 1
                                       ;   shows what is drawn, 0 the console's text
.equ POINTER, 8                        ; read: what the pointer did next, 0 if nothing
.equ NET_SEND, 1                       ; for DMA_SETUP
.equ NET_RECEIVE, 2
.equ DRAW, 3                            ; a list of drawing commands, at a user address
.equ DRAW_PICTURES, 4                   ; the same, but the screen is out of reach
.equ DISK_SIZE, 16                     ; DISK_SIZE + N: blocks on disk N, 0 if none
.equ MAX_DISKS, 4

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
.equ CTX_PRIORITY, 304                 ; its level, see schedule.iasm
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
.equ PROC_STACK, 808                   ; its kernel stack, a page
.equ PROC_SP, 816                      ; its kernel stack pointer while it isn't running
.equ PROC_CWD, 824                     ; the inode of its working directory, 0 = the root
.equ PROC_CLOEXEC, 832                 ; descriptors that exec closes, one bit each
.equ PROC_BREAK, 840                   ; the end of its heap, for brk
.equ PROC_USER, 848                    ; its real user, then its effective one
.equ PROC_EUSER, 856
.equ PROC_GROUP, 864                   ; the same for its group
.equ PROC_EGROUP, 872
.equ PROC_UMASK, 880                   ; permissions that new files don't get
.equ PROC_GROUP_COUNT, 888             ; how many more groups it is in
.equ PROC_GROUPS, 896                  ; MAX_GROUPS of them
.equ PROC_NEW_USER, 960                ; during exec: the effective ids that the
.equ PROC_NEW_GROUP, 968               ; program's file gives, or NO_CHANGE
.equ PROC_LEADER, 976                  ; the process it is a thread of, or itself
.equ PROC_THREADS, 984                 ; a leader: how many threads run besides it
.equ PROC_ENDING, 992                  ; 1: it ends before it goes back to its program
.equ PROC_EXIT_STATUS, 1000            ; with this status
.equ PROC_SESSION, 1008
.equ PROC_NICE, 1016                   ; -20 to 19
.equ PROC_LEFT, 1024                   ; nanoseconds left of its share on this level
.equ PROC_STARTED, 1032                ; when it was last charged for its time
.equ PROC_TIME, 1040                   ; how long it has run, and for a leader its threads
.equ PROC_CHILD_TIME, 1048             ; the same for children that it waited for
.equ PROC_ALARM, 1056                  ; the clock time of its SIGALRM, or 0
.equ PROC_MAIL, 1064                   ; its mailbox: the first message and the last
.equ PROC_MAIL_LAST, 1072
.equ PROC_MAIL_COUNT, 1080
.equ PROC_HOLD, 1088                   ; an open file that this call uses, or 0
.equ PROC_SIZE, 1096
.equ MAX_GROUPS, 8
.equ NO_CHANGE, -1
.equ MAY_READ, 4                       ; what `allowed` is asked about
.equ MAY_WRITE, 2
.equ MAY_EXECUTE, 1                    ; or look for a name in a directory
.equ MAY_CHANGE, 3                     ; add or remove a name in a directory
.equ MAX_PROCS, 64                     ; not more: the scheduler has a bit for each in a word
.equ LAST_SLOT, 63
.equ MAX_FILES, 16
.equ FILES_BYTES, 128                  ; MAX_FILES words
.equ RUNNABLE, 1
.equ SLEEPING, 2                       ; a signal wakes it
.equ ZOMBIE, 3
.equ WAITING, 4                        ; in the middle of a system call: a signal doesn't
.equ STACK_GUARD, 0x5afe_57ac          ; at the bottom of every kernel stack
.equ SWITCH_FRAME, 168                 ; r10-r29 and a return address
.equ SYSCALL_LENGTH, 1                 ; groups in a SYSCALL instruction
.equ WOULD_BLOCK, -1000                ; returned by a call that must wait; r1 = channel
.equ PAUSE_CHANNEL, 1                  ; never woken: only a signal ends pause
.equ SLEEP_CHANNEL, 2                  ; woken by the clock, see PROC_WAKE

; Signals (the numbers are in syscalls.inc)
.equ SIGNAL_FRAME, 304                 ; return address, CTX_SAVED bytes, old mask; 16-aligned
.equ UNBLOCKABLE, 0x200                ; SIGKILL's bit
.equ FLAG_BITS, 15                     ; the flags a program may set

; Open files
.equ FILE_KIND, 0
.equ FILE_REFS, 8
.equ FILE_OBJECT, 16                   ; what it is, see the kinds
.equ FILE_FLAGS, 24                    ; from open
.equ FILE_OFFSET, 32                   ; where the next read or write goes
.equ FILE_SIZE, 40
.equ KIND_CONSOLE, 1
.equ KIND_PIPE_READ, 2                 ; a pipe
.equ KIND_PIPE_WRITE, 3
.equ KIND_INODE, 4                     ; an inode: a file or directory on a disk
.equ KIND_DISK, 5                      ; a whole disk, by number
.equ KIND_NULL, 6                      ; reads nothing and swallows writes
.equ KIND_RANDOM, 7                    ; reads random bytes
.equ KIND_BOOT, 8                      ; a named boot module: its entry in boot_files
.equ KIND_BOOT_DIRECTORY, 9            ; the list of them
.equ KIND_DEVICE, 10                   ; a device that a module serves, see modules.iasm
.equ KIND_SOCKET, 11                   ; a socket, see socket.iasm
.equ KIND_SCREEN, 12                   ; the screen, see drivers/screen.iasm
.equ KIND_TERMINAL, 13                 ; the side for programs of a terminal, and the other
.equ KIND_TERMINAL_HOST, 14            ; side, see drivers/console.iasm
.equ DEVICE_OPENS, 40                  ; in such a device: how many open files it has

; Inodes in use: where one comes from, and a copy of what is on the disk
.equ I_FS, 0                           ; its file system
.equ I_NUMBER, 8
.equ I_REFS, 16                        ; open files, working directories, walks
.equ I_MOUNTED, 24                     ; the file system mounted on it, or 0
.equ I_MODE, 32                        ; I_MODE + an offset from invisfs.inc
.equ I_LINKS, 40
.equ I_OWNER, 48
.equ I_GROUP, 52                       ; its upper half
.equ I_SIZE, 56
.equ I_TIME, 64
.equ I_OVERFLOW, 72
.equ I_EXTENTS, 80
.equ INODE_IN_USE_SIZE, 160
.equ INODES_IN_USE, 96
.equ INODES_ORDER, 2                   ; pages for them, from the buddy allocator

; Mounted file systems
.equ FS_DISK, 0
.equ FS_BLOCKS, 8                      ; copied from the superblock
.equ FS_INODES, 16
.equ FS_BITMAP, 24
.equ FS_TABLE, 32
.equ FS_DATA, 40
.equ FS_ROOT, 48                       ; its root directory's inode; 0 = free slot
.equ FS_COVERED, 56                    ; the directory it is mounted on, or 0
.equ FS_HINT, 64                       ; no block below this is free
.equ FS_SIZE, 72
.equ MAX_MOUNTS, 4

; The block cache: pages after the buddy pool
.equ BUFFERS, 64
.equ BUFFERS_SIZE, 0x4_0000

; Walking a path
.equ WALK_FOLLOW, 1                    ; a symbolic link at the end is followed
.equ WALK_PARENT, 2                    ; stop at the directory of the last name
.equ MAX_LINKS_FOLLOWED, 8

; Pipes: a page of buffer used as a ring
.equ PIPE_BUFFER, 0
.equ PIPE_START, 8
.equ PIPE_COUNT, 16
.equ PIPE_READERS, 24
.equ PIPE_WRITERS, 32
.equ PIPE_SIZE, 40
.equ PIPE_CAPACITY, 4096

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
.equ MAX_FILES_BOOT, 256               ; named boot modules
.equ BOOT_FILE_SIZE, 32                ; name, name length, text, text length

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
.equ USER_MAP_START, 0x800_0000        ; where mmap looks for room; brk stays below
.equ USER_MAP_END, 0xe00_0000
.equ PTE_NONE, 0x400                   ; not present, but unmapped: a touch is a fault

; Scheduling
.equ LEVELS, 8
.equ FIRST_SHARED, 4                   ; levels above it are for real-time processes
.equ LAST_LEVEL, 7
.equ TIME_SLICE, 200_000               ; nanoseconds: 2000 instructions when deterministic
.equ BOOST_TIME, 50_000_000
