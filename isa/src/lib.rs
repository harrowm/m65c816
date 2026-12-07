//! The 65C816 instruction set as data, shared by the
//! [`m65c816`](https://crates.io/crates/m65c816) emulator core and the `as65c816` assembler.
//!
//! * [`opcodes`]: the 256-entry table of `(Mnemonic, Mode)`, and instruction [`length`](opcodes::length).
//!   Every opcode is defined on the 65C816; there are no illegal ones.
//! * [`disasm`]: a disassembler (the caller supplies the M and X flags, which size immediates).
//! * [`names`]: mnemonic text (`Mnemonic::parse`, `as_str`) and the alias spellings (`INA`, `BLT`...).
//! * [`level`]: which opcodes the NMOS 6502 and the 65C02 have, as steps on the way to the 65C816.
//! * [`opcodes::opcode_for`]: the inverse of the table, for assemblers.
//! * [`flags`]: the bit masks of the processor status register.
//!
//! `no_std` (it needs `alloc` for the disassembler), no `unsafe`, no dependencies.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod disasm;
pub mod flags;
pub mod level;
pub mod names;
pub mod opcodes;
