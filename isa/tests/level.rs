use m65c816_isa::level::CpuLevel;
use m65c816_isa::opcodes::{Mnemonic, OPCODES};

#[test]
fn opcode_counts_match_the_datasheets() {
    assert_eq!(CpuLevel::Nmos6502.opcode_count(), 151);
    assert_eq!(CpuLevel::Cmos65C02.opcode_count(), 178);
    assert_eq!(CpuLevel::W65C816.opcode_count(), 256);
}

#[test]
fn levels_are_ordered() {
    assert!(CpuLevel::Nmos6502 < CpuLevel::Cmos65C02);
    assert!(CpuLevel::Cmos65C02 < CpuLevel::W65C816);
}

#[test]
fn well_known_opcodes_are_at_the_right_level() {
    use CpuLevel::*;
    let cases: [(u8, CpuLevel); 22] = [
        (0x00, Nmos6502),  // BRK
        (0xEA, Nmos6502),  // NOP
        (0xA9, Nmos6502),  // LDA #
        (0x20, Nmos6502),  // JSR abs
        (0x6C, Nmos6502),  // JMP (abs)
        (0x96, Nmos6502),  // STX dp,Y
        (0xBE, Nmos6502),  // LDX abs,Y
        (0x80, Cmos65C02), // BRA
        (0x1A, Cmos65C02), // INC A
        (0x3A, Cmos65C02), // DEC A
        (0x89, Cmos65C02), // BIT #
        (0x04, Cmos65C02), // TSB dp
        (0x1C, Cmos65C02), // TRB abs
        (0x64, Cmos65C02), // STZ dp
        (0x9E, Cmos65C02), // STZ abs,X
        (0x7C, Cmos65C02), // JMP (abs,X)
        (0xB2, Cmos65C02), // LDA (dp)
        (0xDA, Cmos65C02), // PHX
        (0xCB, W65C816),   // WAI
        (0xDB, W65C816),   // STP
        (0x5C, W65C816),   // JML long
        (0x42, W65C816),   // WDM
    ];
    for (opcode, level) in cases {
        assert_eq!(CpuLevel::of(opcode), level, "{opcode:02x}");
    }
}

/// On the 6502 and the core 65C02 every opcode whose low two bits are 11 is unused (the
/// `RMB`/`SMB`/`BBR`/`BBS` and `WAI`/`STP` extensions, which we do not model, live there).
#[test]
fn the_x3_x7_xb_xf_columns_are_65c816_only() {
    for opcode in (0..=255u8).filter(|op| op & 3 == 3) {
        assert_eq!(CpuLevel::of(opcode), CpuLevel::W65C816, "{opcode:02x}");
    }
}

#[test]
fn has_follows_the_ladder() {
    assert!(CpuLevel::Nmos6502.has(0xEA));
    assert!(!CpuLevel::Nmos6502.has(0x80));
    assert!(CpuLevel::Cmos65C02.has(0x80));
    assert!(!CpuLevel::Cmos65C02.has(0xCB));
    assert!(CpuLevel::W65C816.has(0xCB));
    assert_eq!(OPCODES[0x80].0, Mnemonic::BRA);
}
