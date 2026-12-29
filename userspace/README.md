# userspace

Programs that run under the kernel, all in the invisible language:

- `sbin/`: `init`, the first process, and `mkfs`, `fsck`, `enlarge` and `install`
- `bin/`: the shell `sh` and the utilities. `bin/NAME.iasm` becomes `/bin/NAME`
- `lib/`: the library every program is linked with. Programs include `lib/lib.inc` and
  define `main`. `lib/calls.iasm` and `lib/errors.iasm` are generated from `syscalls.yaml`
- `etc/`: `trust`, the authorities for HTTPS, which `make trust` makes

`make run` links them, puts them on the disk image and boots InvisOS. Chapter 9 of the manual explains how to write one.
See docs/PLAN.md sections 8 and 11.
