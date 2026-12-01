//! A disassembler. The 65C816's instruction length depends on the M and X
//! flags (an immediate is 1 or 2 bytes), so the caller says what they are;
//! a debugger can track them by watching `REP` and `SEP`.

use alloc::format;
use alloc::string::String;

use crate::opcodes::{Mode, OPCODES, length};

/// Disassemble the instruction at `addr`, reading its bytes with `read`.
/// Returns the text and the instruction's length in bytes. Branch targets
/// are shown as absolute addresses within the bank.
pub fn disassemble(mut read: impl FnMut(u32) -> u8, addr: u32, m8: bool, x8: bool) -> (String, u8) {
    let opcode = read(addr);
    let (mnemonic, mode) = OPCODES[opcode as usize];
    let len = length(opcode, m8, x8);
    let mut byte = |i: u32| u32::from(read((addr & 0xFF_0000) | (addr.wrapping_add(i) & 0xFFFF)));
    let b1 = byte(1);
    let word = b1 | byte(2) << 8;
    let long = word | byte(3) << 16;
    let next = addr.wrapping_add(u32::from(len)) & 0xFFFF;
    let operand = match mode {
        Mode::Implied => String::new(),
        Mode::Accumulator => "A".into(),
        Mode::ImmediateM | Mode::ImmediateX => {
            if len == 3 {
                format!("#${word:04X}")
            } else {
                format!("#${b1:02X}")
            }
        }
        Mode::Immediate8 => format!("#${b1:02X}"),
        Mode::Immediate16 => format!("${word:04X}"),
        Mode::Direct => format!("${b1:02X}"),
        Mode::DirectX => format!("${b1:02X},X"),
        Mode::DirectY => format!("${b1:02X},Y"),
        Mode::DirectIndirect => format!("(${b1:02X})"),
        Mode::DirectXIndirect => format!("(${b1:02X},X)"),
        Mode::DirectIndirectY => format!("(${b1:02X}),Y"),
        Mode::DirectIndirectLong => format!("[${b1:02X}]"),
        Mode::DirectIndirectLongY => format!("[${b1:02X}],Y"),
        Mode::Absolute => format!("${word:04X}"),
        Mode::AbsoluteX => format!("${word:04X},X"),
        Mode::AbsoluteY => format!("${word:04X},Y"),
        Mode::Long => format!("${long:06X}"),
        Mode::LongX => format!("${long:06X},X"),
        Mode::StackRelative => format!("${b1:02X},S"),
        Mode::StackRelativeIndirectY => format!("(${b1:02X},S),Y"),
        Mode::Relative => format!("${:04X}", next.wrapping_add(b1 as u8 as i8 as u32) & 0xFFFF),
        Mode::RelativeLong => format!("${:04X}", next.wrapping_add(word) & 0xFFFF),
        Mode::AbsoluteIndirect => format!("(${word:04X})"),
        Mode::AbsoluteXIndirect => format!("(${word:04X},X)"),
        Mode::AbsoluteIndirectLong => format!("[${word:04X}]"),
        Mode::BlockMove => format!("${:02X},${b1:02X}", byte(2)),
    };
    let text = if operand.is_empty() {
        format!("{mnemonic:?}")
    } else {
        format!("{mnemonic:?} {operand}")
    };
    (text, len)
}
