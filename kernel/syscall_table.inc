; Generated from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.
; Included by kernel/entry.iasm: jumps to sys_NAME for each call built so
; far, with the call's number in r9, or to sys_none for any other. Changes r7 and r8.

    .extern sys_exit, sys_fork, sys_exec, sys_wait, sys_getpid, sys_getppid
    .extern sys_kill, sys_sigaction, sys_sigreturn, sys_sigprocmask, sys_pause, sys_setpgid
    .extern sys_getpgid, sys_setsid, sys_yield, sys_nice, sys_thread_create, sys_thread_exit
    .extern sys_alarm, sys_read, sys_write, sys_open, sys_close, sys_dup
    .extern sys_dup2, sys_pipe, sys_seek, sys_stat, sys_fstat, sys_mkdir
    .extern sys_rmdir, sys_unlink, sys_link, sys_symlink, sys_readlink, sys_rename
    .extern sys_chdir, sys_getcwd, sys_getdents, sys_chmod, sys_chown, sys_truncate
    .extern sys_fsync, sys_ioctl, sys_mknod, sys_mount, sys_umount, sys_fcntl
    .extern sys_umask, sys_brk, sys_mmap, sys_munmap, sys_mprotect, sys_shmget
    .extern sys_shmat, sys_shmdt, sys_clock, sys_sleep, sys_time, sys_settime
    .extern sys_times, sys_getuid, sys_geteuid, sys_getgid, sys_getegid, sys_setuid
    .extern sys_setgid, sys_getgroups, sys_setgroups, sys_kernel_info, sys_load_module, sys_unload_module
    .extern sys_reboot, sys_send, sys_receive, sys_log, sys_wait_word, sys_wake_word
    .extern sys_realtime, sys_socket, sys_bind, sys_listen, sys_accept, sys_connect
    .extern sys_sendto, sys_recvfrom, sys_shutdown, sys_getsockopt, sys_setsockopt, sys_list_modules
    .extern sys_list_processes, sys_statfs

syscall_dispatch:
    CMPI r9, 92
    JA sys_none
    LEA r7, call_0              ; every jump takes as much room as the first
    LEA r8, call_1
    SUB r8, r8, r7
    MUL r8, r8, r9
    ADD r8, r8, r7
    JMPR r8
call_0:
    JMP sys_none
call_1:
    JMP sys_exit
    JMP sys_fork
    JMP sys_exec
    JMP sys_wait
    JMP sys_getpid
    JMP sys_getppid
    JMP sys_kill
    JMP sys_sigaction
    JMP sys_sigreturn
    JMP sys_sigprocmask
    JMP sys_pause
    JMP sys_setpgid
    JMP sys_getpgid
    JMP sys_setsid
    JMP sys_yield
    JMP sys_nice
    JMP sys_thread_create
    JMP sys_thread_exit
    JMP sys_alarm
    JMP sys_read
    JMP sys_write
    JMP sys_open
    JMP sys_close
    JMP sys_dup
    JMP sys_dup2
    JMP sys_pipe
    JMP sys_seek
    JMP sys_stat
    JMP sys_fstat
    JMP sys_mkdir
    JMP sys_rmdir
    JMP sys_unlink
    JMP sys_link
    JMP sys_symlink
    JMP sys_readlink
    JMP sys_rename
    JMP sys_chdir
    JMP sys_getcwd
    JMP sys_getdents
    JMP sys_chmod
    JMP sys_chown
    JMP sys_truncate
    JMP sys_fsync
    JMP sys_ioctl
    JMP sys_mknod
    JMP sys_mount
    JMP sys_umount
    JMP sys_fcntl
    JMP sys_umask
    JMP sys_brk
    JMP sys_mmap
    JMP sys_munmap
    JMP sys_mprotect
    JMP sys_shmget
    JMP sys_shmat
    JMP sys_shmdt
    JMP sys_clock
    JMP sys_sleep
    JMP sys_time
    JMP sys_settime
    JMP sys_times
    JMP sys_getuid
    JMP sys_geteuid
    JMP sys_getgid
    JMP sys_getegid
    JMP sys_setuid
    JMP sys_setgid
    JMP sys_getgroups
    JMP sys_setgroups
    JMP sys_kernel_info
    JMP sys_load_module
    JMP sys_unload_module
    JMP sys_reboot
    JMP sys_send
    JMP sys_receive
    JMP sys_log
    JMP sys_wait_word
    JMP sys_wake_word
    JMP sys_realtime
    JMP sys_socket
    JMP sys_bind
    JMP sys_listen
    JMP sys_accept
    JMP sys_connect
    JMP sys_sendto
    JMP sys_recvfrom
    JMP sys_shutdown
    JMP sys_getsockopt
    JMP sys_setsockopt
    JMP sys_list_modules
    JMP sys_list_processes
    JMP sys_statfs
