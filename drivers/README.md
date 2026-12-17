# drivers

Device drivers in Veil, linked into the kernel. `terminals.veil` is the console and the other terminals: line
editing, echo, Ctrl-C and raw mode. `screen.veil` is the screen and the pointer. `disk.veil` is the disk. Drivers that are
loaded while the kernel runs are in `modules/`. See docs/PLAN.md section 9 and chapter 8 of the manual.
