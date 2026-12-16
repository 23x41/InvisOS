# userspace

Programs that run under the kernel, all in the invisible language:

- `sbin/init`: the first process; runs the shell
- `bin/`: the shell `sh` and the utilities. `bin/NAME.iasm` becomes `/bin/NAME`
- `lib/`: the library every program is linked with. Programs include `lib/lib.inc` and
  define `main`. `lib/calls.iasm` is generated from `syscalls.yaml`

`make run` links them and boots InvisOS. Chapter 9 of the manual explains how to write one.
See docs/PLAN.md sections 8 and 11.
