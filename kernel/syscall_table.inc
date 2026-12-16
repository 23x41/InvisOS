; Generated from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.
; Included by kernel/syscall.iasm: jumps to sys_NAME for each call built by
; Phase 2, with the call's number in r9, or to sys_none for any other.

    .extern sys_exit, sys_fork, sys_exec, sys_wait, sys_getpid, sys_getppid
    .extern sys_kill, sys_sigaction, sys_sigreturn, sys_sigprocmask, sys_pause, sys_setpgid
    .extern sys_getpgid, sys_yield, sys_read, sys_write, sys_close, sys_dup
    .extern sys_dup2, sys_pipe, sys_ioctl, sys_clock, sys_sleep, sys_kernel_info

syscall_dispatch:
    CMPI r9, SYS_EXIT
    JZ sys_exit
    CMPI r9, SYS_FORK
    JZ sys_fork
    CMPI r9, SYS_EXEC
    JZ sys_exec
    CMPI r9, SYS_WAIT
    JZ sys_wait
    CMPI r9, SYS_GETPID
    JZ sys_getpid
    CMPI r9, SYS_GETPPID
    JZ sys_getppid
    CMPI r9, SYS_KILL
    JZ sys_kill
    CMPI r9, SYS_SIGACTION
    JZ sys_sigaction
    CMPI r9, SYS_SIGRETURN
    JZ sys_sigreturn
    CMPI r9, SYS_SIGPROCMASK
    JZ sys_sigprocmask
    CMPI r9, SYS_PAUSE
    JZ sys_pause
    CMPI r9, SYS_SETPGID
    JZ sys_setpgid
    CMPI r9, SYS_GETPGID
    JZ sys_getpgid
    CMPI r9, SYS_YIELD
    JZ sys_yield
    CMPI r9, SYS_READ
    JZ sys_read
    CMPI r9, SYS_WRITE
    JZ sys_write
    CMPI r9, SYS_CLOSE
    JZ sys_close
    CMPI r9, SYS_DUP
    JZ sys_dup
    CMPI r9, SYS_DUP2
    JZ sys_dup2
    CMPI r9, SYS_PIPE
    JZ sys_pipe
    CMPI r9, SYS_IOCTL
    JZ sys_ioctl
    CMPI r9, SYS_CLOCK
    JZ sys_clock
    CMPI r9, SYS_SLEEP
    JZ sys_sleep
    CMPI r9, SYS_KERNEL_INFO
    JZ sys_kernel_info
    JMP sys_none
