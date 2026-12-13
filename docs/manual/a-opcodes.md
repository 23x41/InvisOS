# Opcodes {#opcodes .appendix}

All {{assigned}} assigned opcodes, from `opcodes.yaml`.

- **Groups**: how the opcode itself is written. Operands follow it.
- **Instruction**: the name and its operands in order. `reg` is a register, `num` a number and
  `label` an address. The destination comes first.
- **K**: privileged, for kernel mode only.
- **Runs**: whether today's VM supports it. The others trap as "not implemented yet".

{{opcode-table}}

## Free codes

{{free-codes}}. Code 0 is never assigned.
