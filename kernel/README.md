# kernel

InvisOS kernel source, linked with `drivers/` by `make kernel` at `0x8000_0000_0000`. It is in Veil: read a file with
`python3 scripts/veil.py show kernel/NAME.veil`. What no language can say is in `entry.iasm`, `exports.iasm` and
`veil.iasm`. `kernel.veil` has the shapes and numbers that all share, and `packets.veil` those of the network. Chapter 8 of the manual explains the
kernel; `docs/ISA.md` gives the machine's side of every layout.
