; Include this in a program: the numbers in sys.inc, and the library's functions.
; A program defines main(r1 = argc, r2 = argv, r3 = envp) and makes it .global;
; the library's start calls it and exits with what it returns in r0.
;
; Calling convention, as in the kernel: arguments in r1-r6, result in r0; r0-r9
; may change, r10-r29 are kept. Strings are bytes ending in 0 ("C strings"),
; except where a function says it takes a .string.

    .include "sys.inc"
    .extern exit, fork, exec, wait, getpid, getppid, kill, sigaction, sigreturn
    .extern sigprocmask, pause, setpgid, getpgid, yield, read, write, close, dup
    .extern dup2, pipe, ioctl, clock, sleep, kernel_info, open, seek, stat, fstat
    .extern mkdir, rmdir, unlink, link, symlink, readlink, rename, chdir, getcwd
    .extern getdents, truncate, fsync, mknod, mount, umount, fcntl, brk, mmap, munmap
    .extern mprotect
    .extern signal, strlen, strcmp, decode, parse_number, format_number
    .extern write_all, put_cstr, put_string, put_char, put_number, error, error_text
    .extern base_name, join_path, is_directory, copy_fd, copy_file, each_argument, run_program
    .extern transfer
