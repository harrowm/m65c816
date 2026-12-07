# m65c816-isa

The 65C816 instruction set as data, shared by the [`m65c816`](https://crates.io/crates/m65c816)
cycle-accurate emulator core and the `as65c816` assembler.

* `opcodes`: the 256-entry `(Mnemonic, Mode)` table and instruction `length(opcode, m8, x8)`.
  The table is checked by the 5 million SingleStepTests cases that `m65c816` runs.
* `disasm`: a disassembler.
* `flags`: processor status register masks.

`no_std` (+ `alloc`), no `unsafe`, no dependencies. MIT OR Apache-2.0.
