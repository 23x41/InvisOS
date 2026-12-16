# kernel

InvisOS kernel source, linked with `drivers/` by `make kernel` at `0x8000_0000_0000`. Each module
includes `kernel.inc`. Chapter 8 of the manual explains the kernel; `docs/ISA.md` gives
the machine's side of every layout.
