//! The disassembler and the instruction lengths. Found by mutation testing: only `LDA #` and
//! `MVN` were checked, so the length of an implied, an X-sized immediate or a long instruction,
//! a long operand, and a branch target were all unchecked.

use m65c816::disasm::disassemble;
use m65c816::opcodes::length;

/// Disassemble `bytes` placed at `addr`.
fn dis(bytes: &[u8], addr: u32, m8: bool, x8: bool) -> (String, u8) {
    let read = |a: u32| {
        bytes
            .get(a.wrapping_sub(addr) as usize)
            .copied()
            .unwrap_or(0)
    };
    disassemble(read, addr, m8, x8)
}

fn text(bytes: &[u8]) -> (String, u8) {
    dis(bytes, 0x1000, true, true)
}

fn is(text: &str, len: u8) -> (String, u8) {
    (text.to_string(), len)
}

#[test]
fn lengths_by_kind_of_instruction() {
    // Implied and accumulator: one byte.
    assert_eq!(length(0xEA, true, true), 1, "NOP");
    assert_eq!(length(0x0A, true, true), 1, "ASL A");
    // An immediate sized by M (LDA) or by X (LDX), one byte longer when the flag is clear.
    assert_eq!(length(0xA9, true, true), 2);
    assert_eq!(length(0xA9, false, true), 3);
    assert_eq!(length(0xA9, true, false), 2, "LDA # does not look at X");
    assert_eq!(length(0xA2, true, true), 2);
    assert_eq!(length(0xA2, true, false), 3);
    assert_eq!(length(0xA2, false, true), 2, "LDX # does not look at M");
    // The rest.
    assert_eq!(length(0xA5, true, true), 2, "LDA dp");
    assert_eq!(length(0x4C, true, true), 3, "JMP abs");
    assert_eq!(length(0x82, true, true), 3, "BRL");
    assert_eq!(length(0x54, true, true), 3, "MVN");
    assert_eq!(length(0xF4, true, true), 3, "PEA");
    assert_eq!(length(0x22, true, true), 4, "JSL");
    assert_eq!(length(0xBF, true, true), 4, "LDA long,X");
}

#[test]
fn implied_and_immediate_text() {
    assert_eq!(text(&[0xEA]), is("NOP", 1));
    assert_eq!(text(&[0x0A]), is("ASL A", 1));
    assert_eq!(dis(&[0xA2, 0x12], 0, true, true), is("LDX #$12", 2));
    assert_eq!(
        dis(&[0xA2, 0x34, 0x12], 0, true, false),
        is("LDX #$1234", 3)
    );
}

#[test]
fn long_operands_show_all_three_bytes() {
    assert_eq!(text(&[0x22, 0x56, 0x34, 0x12]), is("JSL $123456", 4));
    assert_eq!(text(&[0xBF, 0x34, 0x12, 0x7E]), is("LDA $7E1234,X", 4));
}

#[test]
fn branch_targets_are_absolute_within_the_bank() {
    assert_eq!(dis(&[0x80, 0x10], 0x8000, true, true), is("BRA $8012", 2));
    assert_eq!(
        dis(&[0xD0, 0xFE], 0x1000, true, true),
        is("BNE $1000", 2),
        "backwards"
    );
    assert_eq!(
        dis(&[0x82, 0x00, 0x01], 0x2000, true, true),
        is("BRL $2103", 3)
    );
    // The bank is not part of the target.
    assert_eq!(
        dis(&[0x80, 0x10], 0x12_8000, true, true),
        is("BRA $8012", 2)
    );
}

#[test]
fn other_operand_forms() {
    assert_eq!(text(&[0x6C, 0x34, 0x12]), is("JMP ($1234)", 3));
    assert_eq!(text(&[0xF4, 0x34, 0x12]), is("PEA $1234", 3));
    assert_eq!(text(&[0xA5, 0x10]), is("LDA $10", 2));
    assert_eq!(text(&[0xB1, 0x10]), is("LDA ($10),Y", 2));
    assert_eq!(text(&[0xA7, 0x10]), is("LDA [$10]", 2));
}
