# drivers

Device drivers in the invisible language. `console.iasm` is the console: line editing, echo,
Ctrl-C and raw mode. `disk.iasm` is the disk. Drivers are linked into the kernel; Phase 4 can
load them while it runs (question 22), except the disk's (question 9). See docs/PLAN.md section 9 and chapter 8 of the manual.
