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
.equ SYS_WAIT_WORD, 77          ; (address, value) phase 4
.equ SYS_WAKE_WORD, 78          ; (address) phase 4
.equ SYS_REALTIME, 79           ; (pid, priority) phase 4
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
.equ SYS_LIST_MODULES, 90       ; (buffer, length) phase 4
.equ SYS_LIST_PROCESSES, 91     ; (buffer, length) phase 4
.equ SYS_STATFS, 92             ; (path, buffer) phase 4

; Errors: a failing call returns minus one of these.
.equ EPERM, 1                   ; Not allowed
.equ ENOENT, 2                  ; No such file
.equ ESRCH, 3                   ; No such process
.equ EINTR, 4                   ; Interrupted by a signal
.equ EIO, 5                     ; Input or output error
.equ ENXIO, 6                   ; No such device
.equ E2BIG, 7                   ; Argument list too long
.equ ENOEXEC, 8                 ; Not a program
.equ EBADF, 9                   ; Bad file descriptor
.equ ECHILD, 10                 ; No child to wait for
.equ EAGAIN, 11                 ; Try again
.equ ENOMEM, 12                 ; Out of memory
.equ EACCES, 13                 ; Permission denied
.equ EFAULT, 14                 ; Bad address
.equ EBUSY, 16                  ; Busy
.equ EEXIST, 17                 ; Already exists
.equ EXDEV, 18                  ; On another file system
.equ ENOTDIR, 20                ; Not a directory
.equ EISDIR, 21                 ; Is a directory
.equ EINVAL, 22                 ; Invalid argument
.equ ENFILE, 23                 ; Too many files in use
.equ EMFILE, 24                 ; Too many open files
.equ ENOTTY, 25                 ; Not a terminal
.equ ENOSPC, 28                 ; No space left
.equ ESPIPE, 29                 ; Cannot seek
.equ EROFS, 30                  ; Read-only file system
.equ EPIPE, 32                  ; Broken pipe
.equ ERANGE, 34                 ; Result too large
.equ ENAMETOOLONG, 36           ; Name too long
.equ ENOSYS, 38                 ; Not implemented yet
.equ ENOTEMPTY, 39              ; Directory not empty
.equ ELOOP, 40                  ; Too many symbolic links
.equ ENOTSOCK, 88               ; Not a socket
.equ EDESTADDRREQ, 89           ; No address given
.equ EMSGSIZE, 90               ; Message too long
.equ EPROTONOSUPPORT, 93        ; No such kind of socket
.equ EOPNOTSUPP, 95             ; Not for this kind of socket
.equ EADDRINUSE, 98             ; Address in use
.equ EADDRNOTAVAIL, 99          ; Not an address of this machine
.equ ENETUNREACH, 101           ; No network goes there
.equ ECONNRESET, 104            ; The other side broke the connection
.equ EISCONN, 106               ; Already connected
.equ ENOTCONN, 107              ; Not connected
.equ ETIMEDOUT, 110             ; No answer
.equ ECONNREFUSED, 111          ; Connection refused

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

; How open opens a file. At least O_READ or O_WRITE
.equ O_READ, 1
.equ O_WRITE, 2
.equ O_CREATE, 4
.equ O_TRUNCATE, 8
.equ O_APPEND, 16
.equ O_EXCLUSIVE, 32
.equ O_DIRECTORY, 64
.equ O_CLOEXEC, 128

; Where seek counts from
.equ SEEK_START, 0
.equ SEEK_CURRENT, 1
.equ SEEK_END, 2

; A file's mode: its type, three special bits, and nine permission bits for the owner, the group and others
.equ MODE_TYPE, 0xf000
.equ MODE_FILE, 0x8000
.equ MODE_DIRECTORY, 0x4000
.equ MODE_LINK, 0xa000
.equ MODE_CHARACTER, 0x2000
.equ MODE_BLOCK, 0x6000
.equ MODE_PERMISSIONS, 0x1ff
.equ MODE_EXECUTE, 73
.equ MODE_CHANGEABLE, 0xfff
.equ MODE_SET_USER, 0x800
.equ MODE_SET_GROUP, 0x400
.equ MODE_STICKY, 0x200

; Device numbers, for mknod. DEVICE_DISK + N is disk N
.equ DEVICE_CONSOLE, 1
.equ DEVICE_NULL, 2
.equ DEVICE_RANDOM, 3
.equ DEVICE_ZERO, 4
.equ DEVICE_SCREEN, 5
.equ DEVICE_TERMINAL, 6
.equ DEVICE_VESSEL, 7
.equ DEVICE_SOUND, 8
.equ DEVICE_DISK, 16

; What stat fills in: offsets of 8-byte fields
.equ STAT_INODE, 0
.equ STAT_MODE, 8
.equ STAT_LINKS, 16
.equ STAT_USER, 24
.equ STAT_GROUP, 32
.equ STAT_SIZE, 40
.equ STAT_TIME, 48
.equ STAT_BLOCKS, 56
.equ STAT_DEVICE, 64
.equ STAT_BYTES, 72

; fcntl commands
.equ GET_FLAGS, 1
.equ SET_FLAGS, 2
.equ GET_CLOEXEC, 3
.equ SET_CLOEXEC, 4

; mmap and mprotect. Mappings are private; an address of 0 lets the kernel choose
.equ PROT_READ, 1
.equ PROT_WRITE, 2
.equ PROT_EXECUTE, 4
.equ MAP_ANONYMOUS, 1

; Signal handlers that are not functions
.equ SIG_DEFAULT, 0
.equ SIG_IGNORE, 1

; Option for wait: return 0 if no child has ended
.equ WAIT_NO_HANG, 1

; What receive stores: the sender's id and effective user, then the text. Most bytes of text, and of a log line
.equ MESSAGE_SENDER, 0
.equ MESSAGE_USER, 8
.equ MESSAGE_TEXT, 16
.equ MESSAGE_MOST, 0x400
.equ LOG_MOST, 0x100

; What list_modules stores for each module: the bytes its code takes, and its name, which ends in 0
.equ MODULE_BYTES, 0
.equ MODULE_NAME, 8
.equ MODULE_NAME_ROOM, 32
.equ MODULE_ENTRY, 40

; Console requests for ioctl, which other terminals have too. GET_SIZE is also for the screen, in pixels
.equ GET_FOREGROUND, 1
.equ SET_FOREGROUND, 2
.equ SET_RAW, 3
.equ SET_ECHO, 4
.equ INPUT_ENDED, 5
.equ GET_SIZE, 6

; ioctl of what opening /dev/terminal gives: a descriptor of the new terminal for programs, and its size, rows * 65536 + columns
.equ TERMINAL_PROGRAM, 7
.equ SET_SIZE, 8

; A drawing command for /dev/screen, DRAW_BYTES long: offsets of 8-byte fields, and what it can be. A picture at address 0 is the screen. Strength is 0-255
.equ DRAW_WHAT, 0
.equ DRAW_TO, 8
.equ DRAW_TO_WIDTH, 16
.equ DRAW_TO_HEIGHT, 24
.equ DRAW_X, 32
.equ DRAW_Y, 40
.equ DRAW_WIDTH, 48
.equ DRAW_HEIGHT, 56
.equ DRAW_FROM, 64
.equ DRAW_FROM_WIDTH, 72
.equ DRAW_FROM_HEIGHT, 80
.equ DRAW_FROM_X, 88
.equ DRAW_FROM_Y, 96
.equ DRAW_COLOUR, 104
.equ DRAW_STRENGTH, 112
.equ DRAW_PART, 120
.equ DRAW_BYTES, 128
.equ DRAW_FILL, 1
.equ DRAW_COPY, 2
.equ DRAW_BLEND, 3
.equ DRAW_SHAPE, 4
.equ DRAW_STRETCH, 5
.equ DRAW_STRETCH_BLEND, 6
.equ DRAW_TRIANGLES, 7

; DRAW_TRIANGLES: DRAW_FROM_X is the address of the list, DRAW_FROM_Y how many follow, DRAW_PART the address of the depths or 0. A triangle has three corners of six reals each, x, y, near, u, v and light, and its colour
.equ TRIANGLES_MOST, 0x1000
.equ TRIANGLE_BYTES, 152
.equ TRIANGLE_COLOUR, 144
.equ TRIANGLE_ONE_SIDED, 0x100000000

; What /dev/screen gives to read, 8 bytes for each thing the pointer did: the buttons that are down in the lowest byte, then from bit 16 on 2 bytes right, 2 bytes down and a byte of the wheel, all with a sign
.equ POINTER_BYTES, 8
.equ POINTER_LEFT, 1
.equ POINTER_RIGHT, 2
.equ POINTER_MIDDLE, 4
.equ POINTER_X_SHIFT, 16
.equ POINTER_Y_SHIFT, 32
.equ POINTER_WHEEL_SHIFT, 48

; ioctl of /dev/screen, with 1 or 0: whether it also gives which keys go down and up. Such a message has KEY_GIVEN in it, KEY_IS_DOWN if the key is down now, and from KEY_NUMBER_SHIFT on its number, a byte
.equ SET_KEYS, 9
.equ KEY_GIVEN, 0x200
.equ KEY_IS_DOWN, 1
.equ KEY_NUMBER_SHIFT, 16

; Numbers of keys: the codes of a PC's keyboard, plus 128 for those that came later
.equ HOLD_ESCAPE, 1
.equ HOLD_TAB, 15
.equ HOLD_ENTER, 28
.equ HOLD_CONTROL, 29
.equ HOLD_W, 17
.equ HOLD_A, 30
.equ HOLD_S, 31
.equ HOLD_D, 32
.equ HOLD_Q, 16
.equ HOLD_E, 18
.equ HOLD_SHIFT_LEFT, 42
.equ HOLD_SHIFT_RIGHT, 54
.equ HOLD_ALT, 56
.equ HOLD_SPACE, 57
.equ HOLD_UP, 200
.equ HOLD_LEFT, 203
.equ HOLD_RIGHT, 205
.equ HOLD_DOWN, 208

; /dev/sound: pairs of samples a second, and bytes of a pair. Its ioctls: the volume of this voice and of everything, 0 to VOLUME_FULL, and how many bytes of this voice still wait
.equ SOUND_RATE, 0xbb80
.equ SOUND_PAIR, 4
.equ VOLUME_FULL, 0x100
.equ SET_VOLUME, 1
.equ SET_LOUDNESS, 2
.equ GET_LOUDNESS, 3
.equ SOUND_WAITING, 4

; What list_processes stores for each process: offsets of 8-byte fields, then its name, which ends in 0. state is one of the next four, and time is in nanoseconds
.equ WRAITH_ID, 0
.equ WRAITH_PARENT, 8
.equ WRAITH_GROUP, 16
.equ WRAITH_SESSION, 24
.equ WRAITH_USER, 32
.equ WRAITH_STATE, 40
.equ WRAITH_NICE, 48
.equ WRAITH_TIME, 56
.equ WRAITH_MEMORY, 64
.equ WRAITH_THREADS, 72
.equ WRAITH_NAME, 80
.equ WRAITH_NAME_ROOM, 24
.equ WRAITH_ENTRY, 104

; What WRAITH_STATE says: running or waiting for its turn, asleep until something happens, ended and waiting to be waited for, or in the middle of a system call
.equ WRAITH_RUNNABLE, 1
.equ WRAITH_SLEEPING, 2
.equ WRAITH_ENDED, 3
.equ WRAITH_WAITING, 4

; What statfs fills in: offsets of 8-byte fields. The blocks are of block_bytes each, and the files are inodes
.equ FS_BLOCKS, 0
.equ FS_FREE, 8
.equ FS_BLOCK_BYTES, 16
.equ FS_FILES, 24
.equ FS_FREE_FILES, 32
.equ FS_NAME_MOST, 40
.equ FS_BYTES, 48

; What a device of a module gets as its request when the last program has closed it
.equ DEVICE_LEFT, 255

; ioctl of /dev/vessel: a block of GUEST_BYTES about a guest, which docs/ISA.md describes; the bytes of its buffer; and what the block can ask for
.equ GUEST_ASK, 1
.equ GUEST_BYTES, 0x200
.equ GUEST_BUFFER, 0x1000
.equ GUEST_MAKE, 1
.equ GUEST_RUN, 2
.equ GUEST_READ, 3
.equ GUEST_WRITE, 4
.equ GUEST_END, 5
.equ GUEST_SHOW, 6
.equ GUEST_KEYS, 7
.equ GUEST_SAY, 8
.equ GUEST_LETTERS, 9

; More ioctls of /dev/vessel, with such a block too: gives a guest a place in the network, with the value as its card's address, first byte lowest, or takes it away with 0; sends count bytes of the buffer as a frame from its card; and puts the frame that has waited longest for it in the buffer, or makes count 0
.equ GUEST_PLUG, 2
.equ GUEST_SEND, 3
.equ GUEST_TAKE, 4

; Why running a guest came back
.equ WHY_TICK, 1
.equ WHY_READY, 2
.equ WHY_IN, 3
.equ WHY_OUT, 4
.equ WHY_BIOS, 5
.equ WHY_HALT, 6
.equ WHY_MEMORY, 7
.equ WHY_CRASH, 8
.equ WHY_UNKNOWN, 9

; Sockets: the domain, and the types. A stream is TCP, datagrams are UDP, and an echo socket sends and gets pings
.equ NETWORK, 2
.equ SOCKET_STREAM, 1
.equ SOCKET_DATAGRAM, 2
.equ SOCKET_ECHO, 3

; The address of a socket, ADDRESS_BYTES long: two 4-byte numbers. 10.0.0.1 is 0x0a000001
.equ ADDRESS_HOST, 0
.equ ADDRESS_PORT, 4
.equ ADDRESS_BYTES, 8

; The domain of sockets for IPv6, and their addresses, ADDRESS6_BYTES long: the upper half, the lower half and the port, 8 bytes each. They can talk to IPv4 too: 10.0.0.1 is 0 and 0xffff0a000001
.equ NETWORK6, 10
.equ ADDRESS6_HIGH, 0
.equ ADDRESS6_LOW, 8
.equ ADDRESS6_PORT, 16
.equ ADDRESS6_BYTES, 24

; Flags for sendto and recvfrom, and what shutdown closes
.equ DONT_WAIT, 1
.equ SHUT_READ, 0
.equ SHUT_WRITE, 1
.equ SHUT_BOTH, 2

; Socket options, at level 0, 8 bytes each: an error that waits, the two addresses, and the nanoseconds that receiving may take (0: for ever), and how many machines may pass on its packets (1 to 255, not for a stream). Only the last two can be set. An echo socket that has set the last also receives what others say about its questions: ICMP messages of kind 3 and 11
.equ OPTION_ERROR, 1
.equ OPTION_LOCAL, 2
.equ OPTION_REMOTE, 3
.equ OPTION_TIMEOUT, 4
.equ OPTION_HOPS, 5

; ioctl of any socket: address, mask, gateway, the network card's address with its first byte lowest, which SET_NETWORK ignores, and the name server, 8 bytes each
.equ GET_NETWORK, 16
.equ SET_NETWORK, 17
.equ NETWORK_ADDRESS, 0
.equ NETWORK_MASK, 8
.equ NETWORK_GATEWAY, 16
.equ NETWORK_CARD, 24
.equ NETWORK_NAMES, 32
.equ NETWORK_BYTES, 40

; ioctl of any socket: what IPv6 has found. Two numbers each for the address that is good on the cable and the one that is good everywhere (0 and 0: none yet), then how many bits of the latter are the network's, two numbers each for the router and the name server, and the largest packet
.equ GET_NETWORK6, 20
.equ NETWORK6_LINK, 0
.equ NETWORK6_ADDRESS, 16
.equ NETWORK6_PREFIX, 32
.equ NETWORK6_ROUTER, 40
.equ NETWORK6_NAMES, 56
.equ NETWORK6_MOST, 72
.equ NETWORK6_BYTES, 80

; ioctl of any socket: the rules of the firewall. First 1 if it is on, how many rules follow, and how many packets it has turned away; then the rules. Only root can set them
.equ GET_RULES, 18
.equ SET_RULES, 19
.equ WARD_ON, 0
.equ WARD_COUNT, 8
.equ WARD_REFUSED, 16
.equ WARD_LIST, 24
.equ WARD_RULES, 32
.equ WARD_BYTES, 0x818

; A rule: bits, a protocol (0: each), the first port and the last, an address of 16 bytes as two numbers, the upper half first, how many of its bits count, and how often the rule was used. 10.0.0.1 is 0 and 0xffff0a000001. The first rule that fits counts
.equ RULE_BITS, 0
.equ RULE_PROTOCOL, 8
.equ RULE_PORT, 16
.equ RULE_PORT_LAST, 24
.equ RULE_HIGH, 32
.equ RULE_LOW, 40
.equ RULE_PREFIX, 48
.equ RULE_USED, 56
.equ RULE_BYTES, 64
.equ RULE_ALLOW, 1
.equ RULE_OUT, 2
.equ RULE_PING, 1
.equ RULE_TCP, 6
.equ RULE_UDP, 17

; How reboot stops the machine
.equ STOP_MACHINE, 0
.equ RESTART_MACHINE, 1
