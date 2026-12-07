//! Sanity tests for the instruction table that need no CPU. (The behaviour behind each entry is
//! checked by the SingleStepTests in the `m65c816` crate.)

use m65c816_isa::flags;
use m65c816_isa::opcodes::{Mnemonic, Mode, OPCODES, length};

#[test]
fn every_opcode_has_a_length_between_one_and_four() {
    for op in 0..=255u8 {
        for (m8, x8) in [(true, true), (true, false), (false, true), (false, false)] {
            assert!((1..=4).contains(&length(op, m8, x8)), "{op:02x}");
        }
    }
}

#[test]
fn immediates_follow_their_flag() {
    assert_eq!(OPCODES[0xA9], (Mnemonic::LDA, Mode::ImmediateM));
    assert_eq!(length(0xA9, true, true), 2);
    assert_eq!(length(0xA9, false, true), 3);
    assert_eq!(OPCODES[0xA2], (Mnemonic::LDX, Mode::ImmediateX));
    assert_eq!(length(0xA2, true, true), 2);
    assert_eq!(length(0xA2, true, false), 3);
}

#[test]
fn fixed_length_special_cases() {
    assert_eq!(OPCODES[0xEA], (Mnemonic::NOP, Mode::Implied));
    assert_eq!(length(0xEA, true, true), 1);
    assert_eq!(OPCODES[0x0A], (Mnemonic::ASL, Mode::Accumulator));
    assert_eq!(length(0x0A, true, true), 1);
    assert_eq!(OPCODES[0x42], (Mnemonic::WDM, Mode::Immediate8));
    assert_eq!(length(0x42, true, true), 2);
    assert_eq!(OPCODES[0x54], (Mnemonic::MVN, Mode::BlockMove));
    assert_eq!(length(0x54, true, true), 3);
    assert_eq!(OPCODES[0x22], (Mnemonic::JSL, Mode::Long));
    assert_eq!(length(0x22, true, true), 4);
}

#[test]
fn flags() {
    assert_eq!(flags::MEMORY | flags::INDEX, 0x30);
}

use m65c816_isa::disasm::disassemble;

/// Disassemble `bytes` placed at `addr`; M and X both 8-bit unless told.
fn dis(addr: u32, bytes: &[u8], m8: bool, x8: bool) -> (String, u8) {
    disassemble(
        |a| {
            bytes
                .get((a.wrapping_sub(addr)) as usize)
                .copied()
                .unwrap_or(0)
        },
        addr,
        m8,
        x8,
    )
}

#[test]
fn disassembler_agrees_with_length_for_every_opcode() {
    for op in 0..=255u8 {
        for (m8, x8) in [(true, true), (true, false), (false, true), (false, false)] {
            let (text, len) = dis(0x1000, &[op, 0x34, 0x12, 0x7F], m8, x8);
            assert_eq!(len, length(op, m8, x8), "{op:02x}");
            let name = format!("{:?}", OPCODES[op as usize].0);
            assert!(text.starts_with(&name), "{op:02x}: {text}");
        }
    }
}

#[test]
fn disassembler_text_for_each_addressing_mode() {
    let t = |b: &[u8]| dis(0x8000, b, true, true).0;
    assert_eq!(t(&[0xE8]), "INX");
    assert_eq!(t(&[0x0A]), "ASL A");
    assert_eq!(t(&[0xA9, 0x12]), "LDA #$12");
    assert_eq!(dis(0, &[0xA9, 0x34, 0x12], false, true).0, "LDA #$1234");
    assert_eq!(t(&[0xC2, 0x30]), "REP #$30");
    assert_eq!(t(&[0xF4, 0x34, 0x12]), "PEA $1234");
    assert_eq!(t(&[0xA5, 0x12]), "LDA $12");
    assert_eq!(t(&[0xB5, 0x12]), "LDA $12,X");
    assert_eq!(t(&[0xB6, 0x12]), "LDX $12,Y");
    assert_eq!(t(&[0xB2, 0x12]), "LDA ($12)");
    assert_eq!(t(&[0xA1, 0x12]), "LDA ($12,X)");
    assert_eq!(t(&[0xB1, 0x12]), "LDA ($12),Y");
    assert_eq!(t(&[0xA7, 0x12]), "LDA [$12]");
    assert_eq!(t(&[0xB7, 0x12]), "LDA [$12],Y");
    assert_eq!(t(&[0xAD, 0x34, 0x12]), "LDA $1234");
    assert_eq!(t(&[0xBD, 0x34, 0x12]), "LDA $1234,X");
    assert_eq!(t(&[0xB9, 0x34, 0x12]), "LDA $1234,Y");
    assert_eq!(t(&[0xAF, 0x56, 0x34, 0x12]), "LDA $123456");
    assert_eq!(t(&[0xBF, 0x56, 0x34, 0x12]), "LDA $123456,X");
    assert_eq!(t(&[0xA3, 0x05]), "LDA $05,S");
    assert_eq!(t(&[0xB3, 0x05]), "LDA ($05,S),Y");
    assert_eq!(t(&[0x6C, 0x34, 0x12]), "JMP ($1234)");
    assert_eq!(t(&[0x7C, 0x34, 0x12]), "JMP ($1234,X)");
    assert_eq!(t(&[0xDC, 0x34, 0x12]), "JML [$1234]");
    assert_eq!(t(&[0x54, 0x12, 0x34]), "MVN $34,$12");
}

#[test]
fn relative_branch_targets() {
    // BRA +2 at $8000: target = $8002 + 2.
    assert_eq!(dis(0x8000, &[0x80, 0x02], true, true).0, "BRA $8004");
    // BRA -2 loops to itself.
    assert_eq!(dis(0x8000, &[0x80, 0xFE], true, true).0, "BRA $8000");
    // BRL +$0100 at $8000: target = $8003 + $100, within the bank.
    assert_eq!(dis(0x8000, &[0x82, 0x00, 0x01], true, true).0, "BRL $8103");
    // The bank is kept for reads but targets are shown within the bank.
    assert_eq!(dis(0x02_8000, &[0xD0, 0x10], true, true).0, "BNE $8012");
}
