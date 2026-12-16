; Generated from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.
; Included by kernel/syscall.iasm: jumps to sys_NAME for each call built so
; far, with the call's number in r9, or to sys_none for any other.

    .extern sys_exit, sys_fork, sys_exec, sys_wait, sys_getpid, sys_getppid
    .extern sys_kill, sys_sigaction, sys_sigreturn, sys_sigprocmask, sys_pause, sys_setpgid
    .extern sys_getpgid, sys_yield, sys_read, sys_write, sys_open, sys_close
    .extern sys_dup, sys_dup2, sys_pipe, sys_seek, sys_stat, sys_fstat
    .extern sys_mkdir, sys_rmdir, sys_unlink, sys_link, sys_symlink, sys_readlink
    .extern sys_rename, sys_chdir, sys_getcwd, sys_getdents, sys_chmod, sys_chown
    .extern sys_truncate, sys_fsync, sys_ioctl, sys_mknod, sys_mount, sys_umount
    .extern sys_fcntl, sys_umask, sys_brk, sys_mmap, sys_munmap, sys_mprotect
    .extern sys_clock, sys_sleep, sys_time, sys_settime, sys_getuid, sys_geteuid
    .extern sys_getgid, sys_getegid, sys_setuid, sys_setgid, sys_getgroups, sys_setgroups
    .extern sys_kernel_info, sys_reboot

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
    CMPI r9, SYS_OPEN
    JZ sys_open
    CMPI r9, SYS_CLOSE
    JZ sys_close
    CMPI r9, SYS_DUP
    JZ sys_dup
    CMPI r9, SYS_DUP2
    JZ sys_dup2
    CMPI r9, SYS_PIPE
    JZ sys_pipe
    CMPI r9, SYS_SEEK
    JZ sys_seek
    CMPI r9, SYS_STAT
    JZ sys_stat
    CMPI r9, SYS_FSTAT
    JZ sys_fstat
    CMPI r9, SYS_MKDIR
    JZ sys_mkdir
    CMPI r9, SYS_RMDIR
    JZ sys_rmdir
    CMPI r9, SYS_UNLINK
    JZ sys_unlink
    CMPI r9, SYS_LINK
    JZ sys_link
    CMPI r9, SYS_SYMLINK
    JZ sys_symlink
    CMPI r9, SYS_READLINK
    JZ sys_readlink
    CMPI r9, SYS_RENAME
    JZ sys_rename
    CMPI r9, SYS_CHDIR
    JZ sys_chdir
    CMPI r9, SYS_GETCWD
    JZ sys_getcwd
    CMPI r9, SYS_GETDENTS
    JZ sys_getdents
    CMPI r9, SYS_CHMOD
    JZ sys_chmod
    CMPI r9, SYS_CHOWN
    JZ sys_chown
    CMPI r9, SYS_TRUNCATE
    JZ sys_truncate
    CMPI r9, SYS_FSYNC
    JZ sys_fsync
    CMPI r9, SYS_IOCTL
    JZ sys_ioctl
    CMPI r9, SYS_MKNOD
    JZ sys_mknod
    CMPI r9, SYS_MOUNT
    JZ sys_mount
    CMPI r9, SYS_UMOUNT
    JZ sys_umount
    CMPI r9, SYS_FCNTL
    JZ sys_fcntl
    CMPI r9, SYS_UMASK
    JZ sys_umask
    CMPI r9, SYS_BRK
    JZ sys_brk
    CMPI r9, SYS_MMAP
    JZ sys_mmap
    CMPI r9, SYS_MUNMAP
    JZ sys_munmap
    CMPI r9, SYS_MPROTECT
    JZ sys_mprotect
    CMPI r9, SYS_CLOCK
    JZ sys_clock
    CMPI r9, SYS_SLEEP
    JZ sys_sleep
    CMPI r9, SYS_TIME
    JZ sys_time
    CMPI r9, SYS_SETTIME
    JZ sys_settime
    CMPI r9, SYS_GETUID
    JZ sys_getuid
    CMPI r9, SYS_GETEUID
    JZ sys_geteuid
    CMPI r9, SYS_GETGID
    JZ sys_getgid
    CMPI r9, SYS_GETEGID
    JZ sys_getegid
    CMPI r9, SYS_SETUID
    JZ sys_setuid
    CMPI r9, SYS_SETGID
    JZ sys_setgid
    CMPI r9, SYS_GETGROUPS
    JZ sys_getgroups
    CMPI r9, SYS_SETGROUPS
    JZ sys_setgroups
    CMPI r9, SYS_KERNEL_INFO
    JZ sys_kernel_info
    CMPI r9, SYS_REBOOT
    JZ sys_reboot
    JMP sys_none
