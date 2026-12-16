; Generated from syscalls.yaml by scripts/syscalls.py. Do not edit: run make invis.
; System calls: number in r0, arguments in r1-r6, result in r0.
.equ SYS_EXIT, 1                ; (status) phase 2
.equ SYS_FORK, 2                ; (-) phase 2
.equ SYS_EXEC, 3                ; (path, argv, envp) phase 2
.equ SYS_WAIT, 4                ; (pid, status, options) phase 2
.equ SYS_GETPID, 5              ; (-) phase 2
.equ SYS_GETPPID, 6             ; (-) phase 2
.equ SYS_KILL, 7                ; (pid, signal) phase 2
.equ SYS_SIGACTION, 8           ; (signal, handler, restorer) phase 2
.equ SYS_SIGRETURN, 9           ; (-) phase 2
.equ SYS_SIGPROCMASK, 10        ; (how, set) phase 2
.equ SYS_PAUSE, 11              ; (-) phase 2
.equ SYS_SETPGID, 12            ; (pid, pgid) phase 2
.equ SYS_GETPGID, 13            ; (pid) phase 2
.equ SYS_SETSID, 14             ; (-) phase 4
.equ SYS_YIELD, 15              ; (-) phase 2
.equ SYS_NICE, 16               ; (change) phase 4
.equ SYS_THREAD_CREATE, 17      ; (entry, stack, argument) phase 4
.equ SYS_THREAD_EXIT, 18        ; (status) phase 4
.equ SYS_ALARM, 19              ; (nanoseconds) phase 4
.equ SYS_READ, 20               ; (fd, buffer, length) phase 2
.equ SYS_WRITE, 21              ; (fd, buffer, length) phase 2
.equ SYS_OPEN, 22               ; (path, flags, mode) phase 3
.equ SYS_CLOSE, 23              ; (fd) phase 2
.equ SYS_DUP, 24                ; (fd) phase 2
.equ SYS_DUP2, 25               ; (fd, new) phase 2
.equ SYS_PIPE, 26               ; (fds) phase 2
.equ SYS_SEEK, 27               ; (fd, offset, whence) phase 3
.equ SYS_STAT, 28               ; (path, buffer) phase 3
.equ SYS_FSTAT, 29              ; (fd, buffer) phase 3
.equ SYS_MKDIR, 30              ; (path, mode) phase 3
.equ SYS_RMDIR, 31              ; (path) phase 3
.equ SYS_UNLINK, 32             ; (path) phase 3
.equ SYS_LINK, 33               ; (old, new) phase 3
.equ SYS_SYMLINK, 34            ; (target, path) phase 3
.equ SYS_READLINK, 35           ; (path, buffer, length) phase 3
.equ SYS_RENAME, 36             ; (old, new) phase 3
.equ SYS_CHDIR, 37              ; (path) phase 3
.equ SYS_GETCWD, 38             ; (buffer, length) phase 3
.equ SYS_GETDENTS, 39           ; (fd, buffer, length) phase 3
.equ SYS_CHMOD, 40              ; (path, mode) phase 4
.equ SYS_CHOWN, 41              ; (path, user, group) phase 4
.equ SYS_TRUNCATE, 42           ; (path, length) phase 3
.equ SYS_FSYNC, 43              ; (fd) phase 3
.equ SYS_IOCTL, 44              ; (fd, request, argument) phase 2
.equ SYS_MKNOD, 45              ; (path, mode, device) phase 3
.equ SYS_MOUNT, 46              ; (device, path, type) phase 3
.equ SYS_UMOUNT, 47             ; (path) phase 3
.equ SYS_FCNTL, 48              ; (fd, command, argument) phase 3
.equ SYS_UMASK, 49              ; (mask) phase 4
.equ SYS_BRK, 50                ; (address) phase 3
.equ SYS_MMAP, 51               ; (address, length, protection, flags, fd, offset) phase 3
.equ SYS_MUNMAP, 52             ; (address, length) phase 3
.equ SYS_MPROTECT, 53           ; (address, length, protection) phase 3
.equ SYS_SHMGET, 54             ; (key, length) phase 4
.equ SYS_SHMAT, 55              ; (id, address) phase 4
.equ SYS_SHMDT, 56              ; (address) phase 4
.equ SYS_CLOCK, 57              ; (-) phase 2
.equ SYS_SLEEP, 58              ; (nanoseconds) phase 2
.equ SYS_TIME, 59               ; (-) phase 4
.equ SYS_SETTIME, 60            ; (seconds) phase 4
.equ SYS_TIMES, 61              ; (buffer) phase 4
.equ SYS_GETUID, 62             ; (-) phase 4
.equ SYS_GETEUID, 63            ; (-) phase 4
.equ SYS_GETGID, 64             ; (-) phase 4
.equ SYS_GETEGID, 65            ; (-) phase 4
.equ SYS_SETUID, 66             ; (user) phase 4
.equ SYS_SETGID, 67             ; (group) phase 4
.equ SYS_GETGROUPS, 68          ; (buffer, count) phase 4
.equ SYS_SETGROUPS, 69          ; (buffer, count) phase 4
.equ SYS_KERNEL_INFO, 70        ; (buffer, length) phase 2
.equ SYS_LOAD_MODULE, 71        ; (path) phase 4
.equ SYS_UNLOAD_MODULE, 72      ; (name) phase 4
.equ SYS_REBOOT, 73             ; (how) phase 4
.equ SYS_SEND, 74               ; (pid, buffer, length) phase 4
.equ SYS_RECEIVE, 75            ; (buffer, length) phase 4
.equ SYS_LOG, 76                ; (buffer, length) phase 4
.equ SYS_SOCKET, 80             ; (domain, type, protocol) phase 4
.equ SYS_BIND, 81               ; (fd, address, length) phase 4
.equ SYS_LISTEN, 82             ; (fd, backlog) phase 4
.equ SYS_ACCEPT, 83             ; (fd, address, length) phase 4
.equ SYS_CONNECT, 84            ; (fd, address, length) phase 4
.equ SYS_SENDTO, 85             ; (fd, buffer, length, flags, address, address_length) phase 4
.equ SYS_RECVFROM, 86           ; (fd, buffer, length, flags, address, address_length) phase 4
.equ SYS_SHUTDOWN, 87           ; (fd, how) phase 4
.equ SYS_GETSOCKOPT, 88         ; (fd, level, name, value, length) phase 4
.equ SYS_SETSOCKOPT, 89         ; (fd, level, name, value, length) phase 4

; Errors: a failing call returns minus one of these.
.equ EPERM, 1                   ; Not allowed
.equ ENOENT, 2                  ; No such file
.equ ESRCH, 3                   ; No such process
.equ EINTR, 4                   ; Interrupted by a signal
.equ EIO, 5                     ; Input or output error
.equ E2BIG, 7                   ; Argument list too long
.equ ENOEXEC, 8                 ; Not a program
.equ EBADF, 9                   ; Bad file descriptor
.equ ECHILD, 10                 ; No child to wait for
.equ EAGAIN, 11                 ; Try again
.equ ENOMEM, 12                 ; Out of memory
.equ EFAULT, 14                 ; Bad address
.equ EBUSY, 16                  ; Busy
.equ EEXIST, 17                 ; Already exists
.equ ENOTDIR, 20                ; Not a directory
.equ EISDIR, 21                 ; Is a directory
.equ EINVAL, 22                 ; Invalid argument
.equ EMFILE, 24                 ; Too many open files
.equ ENOTTY, 25                 ; Not a terminal
.equ ENOSPC, 28                 ; No space left
.equ ESPIPE, 29                 ; Cannot seek
.equ EROFS, 30                  ; Read-only file system
.equ EPIPE, 32                  ; Broken pipe
.equ ERANGE, 34                 ; Result too large
.equ ENAMETOOLONG, 36           ; Name too long
.equ ENOSYS, 38                 ; Not implemented yet

; Signals
.equ SIGHUP, 1                  ; The terminal went away; default: end
.equ SIGINT, 2                  ; Ctrl-C; default: end
.equ SIGQUIT, 3                 ; Quit; default: end
.equ SIGILL, 4                  ; Illegal or privileged instruction; default: end
.equ SIGTRAP, 5                 ; Breakpoint; default: end
.equ SIGFPE, 8                  ; Division by zero; default: end
.equ SIGKILL, 9                 ; End now; default: end
.equ SIGSEGV, 11                ; Memory fault; default: end
.equ SIGPIPE, 13                ; Write to a pipe nobody reads; default: end
.equ SIGALRM, 14                ; Alarm; default: end
.equ SIGTERM, 15                ; Please end; default: end
.equ SIGCHLD, 17                ; A child ended; default: ignore
.equ SIGNALS_KNOWN, 0x2eb3e     ; one bit per signal number
.equ SIGNALS_IGNORED, 0x20000   ; ignored by default
