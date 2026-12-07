//! The 256-entry opcode table: every opcode is defined on the 65C816.

/// What an instruction does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mnemonic {
    ADC,
    AND,
    ASL,
    BCC,
    BCS,
    BEQ,
    BIT,
    BMI,
    BNE,
    BPL,
    BRA,
    BRK,
    BRL,
    BVC,
    BVS,
    CLC,
    CLD,
    CLI,
    CLV,
    CMP,
    COP,
    CPX,
    CPY,
    DEC,
    DEX,
    DEY,
    EOR,
    INC,
    INX,
    INY,
    JML,
    JMP,
    JSL,
    JSR,
    LDA,
    LDX,
    LDY,
    LSR,
    MVN,
    MVP,
    NOP,
    ORA,
    PEA,
    PEI,
    PER,
    PHA,
    PHB,
    PHD,
    PHK,
    PHP,
    PHX,
    PHY,
    PLA,
    PLB,
    PLD,
    PLP,
    PLX,
    PLY,
    REP,
    ROL,
    ROR,
    RTI,
    RTL,
    RTS,
    SBC,
    SEC,
    SED,
    SEI,
    SEP,
    STA,
    STP,
    STX,
    STY,
    STZ,
    TAX,
    TAY,
    TCD,
    TCS,
    TDC,
    TRB,
    TSB,
    TSC,
    TSX,
    TXA,
    TXS,
    TXY,
    TYA,
    TYX,
    WAI,
    WDM,
    XBA,
    XCE,
}

/// How an instruction finds its operand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// No operand (including the stack instructions).
    Implied,
    Accumulator,
    /// `#imm`, as wide as the accumulator (M flag).
    ImmediateM,
    /// `#imm`, as wide as the index registers (X flag).
    ImmediateX,
    /// A one-byte operand that is not data: `REP`, `SEP`, `COP`, `BRK`, `WDM`.
    Immediate8,
    /// `dp`
    Direct,
    /// `dp,X`
    DirectX,
    /// `dp,Y`
    DirectY,
    /// `(dp)`
    DirectIndirect,
    /// `(dp,X)`
    DirectXIndirect,
    /// `(dp),Y`
    DirectIndirectY,
    /// `[dp]`
    DirectIndirectLong,
    /// `[dp],Y`
    DirectIndirectLongY,
    /// `addr`
    Absolute,
    /// `addr,X`
    AbsoluteX,
    /// `addr,Y`
    AbsoluteY,
    /// `long`
    Long,
    /// `long,X`
    LongX,
    /// `sr,S`
    StackRelative,
    /// `(sr,S),Y`
    StackRelativeIndirectY,
    /// A branch target, 8-bit offset.
    Relative,
    /// A branch target, 16-bit offset (`BRL`, `PER`).
    RelativeLong,
    /// `(addr)` (`JMP`)
    AbsoluteIndirect,
    /// `(addr,X)` (`JMP`, `JSR`)
    AbsoluteXIndirect,
    /// `[addr]` (`JML`)
    AbsoluteIndirectLong,
    /// `src,dst` (`MVN`, `MVP`)
    BlockMove,
    /// `PEA #addr` (a 16-bit immediate that is not sized by a flag)
    Immediate16,
}

use Mnemonic::*;
use Mode::{
    Absolute as Ab, AbsoluteIndirect as Ai, AbsoluteIndirectLong as Ail, AbsoluteX as Abx,
    AbsoluteXIndirect as Abxi, AbsoluteY as Aby, Accumulator as Acc, BlockMove as Blk, Direct as D,
    DirectIndirect as Di, DirectIndirectLong as Dil, DirectIndirectLongY as Dily,
    DirectIndirectY as Diy, DirectX as Dx, DirectXIndirect as Dxi, DirectY as Dy, Immediate8 as I8,
    Immediate16 as I16, ImmediateM as Im, ImmediateX as Ix, Implied as Imp, Long as Lg,
    LongX as Lgx, Relative as Rel, RelativeLong as Rl, StackRelative as Sr,
    StackRelativeIndirectY as Sry,
};

/// Mnemonic and addressing mode for each opcode byte.
pub const OPCODES: [(Mnemonic, Mode); 256] = [
    // 0x00
    (BRK, I8),
    (ORA, Dxi),
    (COP, I8),
    (ORA, Sr),
    (TSB, D),
    (ORA, D),
    (ASL, D),
    (ORA, Dil),
    (PHP, Imp),
    (ORA, Im),
    (ASL, Acc),
    (PHD, Imp),
    (TSB, Ab),
    (ORA, Ab),
    (ASL, Ab),
    (ORA, Lg),
    // 0x10
    (BPL, Rel),
    (ORA, Diy),
    (ORA, Di),
    (ORA, Sry),
    (TRB, D),
    (ORA, Dx),
    (ASL, Dx),
    (ORA, Dily),
    (CLC, Imp),
    (ORA, Aby),
    (INC, Acc),
    (TCS, Imp),
    (TRB, Ab),
    (ORA, Abx),
    (ASL, Abx),
    (ORA, Lgx),
    // 0x20
    (JSR, Ab),
    (AND, Dxi),
    (JSL, Lg),
    (AND, Sr),
    (BIT, D),
    (AND, D),
    (ROL, D),
    (AND, Dil),
    (PLP, Imp),
    (AND, Im),
    (ROL, Acc),
    (PLD, Imp),
    (BIT, Ab),
    (AND, Ab),
    (ROL, Ab),
    (AND, Lg),
    // 0x30
    (BMI, Rel),
    (AND, Diy),
    (AND, Di),
    (AND, Sry),
    (BIT, Dx),
    (AND, Dx),
    (ROL, Dx),
    (AND, Dily),
    (SEC, Imp),
    (AND, Aby),
    (DEC, Acc),
    (TSC, Imp),
    (BIT, Abx),
    (AND, Abx),
    (ROL, Abx),
    (AND, Lgx),
    // 0x40
    (RTI, Imp),
    (EOR, Dxi),
    (WDM, I8),
    (EOR, Sr),
    (MVP, Blk),
    (EOR, D),
    (LSR, D),
    (EOR, Dil),
    (PHA, Imp),
    (EOR, Im),
    (LSR, Acc),
    (PHK, Imp),
    (JMP, Ab),
    (EOR, Ab),
    (LSR, Ab),
    (EOR, Lg),
    // 0x50
    (BVC, Rel),
    (EOR, Diy),
    (EOR, Di),
    (EOR, Sry),
    (MVN, Blk),
    (EOR, Dx),
    (LSR, Dx),
    (EOR, Dily),
    (CLI, Imp),
    (EOR, Aby),
    (PHY, Imp),
    (TCD, Imp),
    (JML, Lg),
    (EOR, Abx),
    (LSR, Abx),
    (EOR, Lgx),
    // 0x60
    (RTS, Imp),
    (ADC, Dxi),
    (PER, Rl),
    (ADC, Sr),
    (STZ, D),
    (ADC, D),
    (ROR, D),
    (ADC, Dil),
    (PLA, Imp),
    (ADC, Im),
    (ROR, Acc),
    (RTL, Imp),
    (JMP, Ai),
    (ADC, Ab),
    (ROR, Ab),
    (ADC, Lg),
    // 0x70
    (BVS, Rel),
    (ADC, Diy),
    (ADC, Di),
    (ADC, Sry),
    (STZ, Dx),
    (ADC, Dx),
    (ROR, Dx),
    (ADC, Dily),
    (SEI, Imp),
    (ADC, Aby),
    (PLY, Imp),
    (TDC, Imp),
    (JMP, Abxi),
    (ADC, Abx),
    (ROR, Abx),
    (ADC, Lgx),
    // 0x80
    (BRA, Rel),
    (STA, Dxi),
    (BRL, Rl),
    (STA, Sr),
    (STY, D),
    (STA, D),
    (STX, D),
    (STA, Dil),
    (DEY, Imp),
    (BIT, Im),
    (TXA, Imp),
    (PHB, Imp),
    (STY, Ab),
    (STA, Ab),
    (STX, Ab),
    (STA, Lg),
    // 0x90
    (BCC, Rel),
    (STA, Diy),
    (STA, Di),
    (STA, Sry),
    (STY, Dx),
    (STA, Dx),
    (STX, Dy),
    (STA, Dily),
    (TYA, Imp),
    (STA, Aby),
    (TXS, Imp),
    (TXY, Imp),
    (STZ, Ab),
    (STA, Abx),
    (STZ, Abx),
    (STA, Lgx),
    // 0xA0
    (LDY, Ix),
    (LDA, Dxi),
    (LDX, Ix),
    (LDA, Sr),
    (LDY, D),
    (LDA, D),
    (LDX, D),
    (LDA, Dil),
    (TAY, Imp),
    (LDA, Im),
    (TAX, Imp),
    (PLB, Imp),
    (LDY, Ab),
    (LDA, Ab),
    (LDX, Ab),
    (LDA, Lg),
    // 0xB0
    (BCS, Rel),
    (LDA, Diy),
    (LDA, Di),
    (LDA, Sry),
    (LDY, Dx),
    (LDA, Dx),
    (LDX, Dy),
    (LDA, Dily),
    (CLV, Imp),
    (LDA, Aby),
    (TSX, Imp),
    (TYX, Imp),
    (LDY, Abx),
    (LDA, Abx),
    (LDX, Aby),
    (LDA, Lgx),
    // 0xC0
    (CPY, Ix),
    (CMP, Dxi),
    (REP, I8),
    (CMP, Sr),
    (CPY, D),
    (CMP, D),
    (DEC, D),
    (CMP, Dil),
    (INY, Imp),
    (CMP, Im),
    (DEX, Imp),
    (WAI, Imp),
    (CPY, Ab),
    (CMP, Ab),
    (DEC, Ab),
    (CMP, Lg),
    // 0xD0
    (BNE, Rel),
    (CMP, Diy),
    (CMP, Di),
    (CMP, Sry),
    (PEI, Di),
    (CMP, Dx),
    (DEC, Dx),
    (CMP, Dily),
    (CLD, Imp),
    (CMP, Aby),
    (PHX, Imp),
    (STP, Imp),
    (JML, Ail),
    (CMP, Abx),
    (DEC, Abx),
    (CMP, Lgx),
    // 0xE0
    (CPX, Ix),
    (SBC, Dxi),
    (SEP, I8),
    (SBC, Sr),
    (CPX, D),
    (SBC, D),
    (INC, D),
    (SBC, Dil),
    (INX, Imp),
    (SBC, Im),
    (NOP, Imp),
    (XBA, Imp),
    (CPX, Ab),
    (SBC, Ab),
    (INC, Ab),
    (SBC, Lg),
    // 0xF0
    (BEQ, Rel),
    (SBC, Diy),
    (SBC, Di),
    (SBC, Sry),
    (PEA, I16),
    (SBC, Dx),
    (INC, Dx),
    (SBC, Dily),
    (SED, Imp),
    (SBC, Aby),
    (PLX, Imp),
    (XCE, Imp),
    (JSR, Abxi),
    (SBC, Abx),
    (INC, Abx),
    (SBC, Lgx),
];

/// The number of bytes an instruction occupies. Immediates sized by the M or X
/// flag are one byte longer when that flag is clear (16-bit).
pub fn length(opcode: u8, m8: bool, x8: bool) -> u8 {
    match OPCODES[opcode as usize].1 {
        Mode::Implied | Mode::Accumulator => 1,
        Mode::ImmediateM => 2 + u8::from(!m8),
        Mode::ImmediateX => 2 + u8::from(!x8),
        Mode::Absolute
        | Mode::AbsoluteX
        | Mode::AbsoluteY
        | Mode::RelativeLong
        | Mode::AbsoluteIndirect
        | Mode::AbsoluteXIndirect
        | Mode::AbsoluteIndirectLong
        | Mode::BlockMove
        | Mode::Immediate16 => 3,
        Mode::Long | Mode::LongX => 4,
        _ => 2,
    }
}

const MNEMONIC_SLOTS: usize = 128;
const MODE_SLOTS: usize = 32;
const NO_OPCODE: u16 = u16::MAX;

const fn build_reverse() -> [[u16; MODE_SLOTS]; MNEMONIC_SLOTS] {
    let mut table = [[NO_OPCODE; MODE_SLOTS]; MNEMONIC_SLOTS];
    let mut opcode = 0;
    while opcode < 256 {
        let (mnemonic, mode) = OPCODES[opcode];
        let (m, d) = (mnemonic as usize, mode as usize);
        assert!(
            m < MNEMONIC_SLOTS && d < MODE_SLOTS,
            "grow the reverse table"
        );
        assert!(
            table[m][d] == NO_OPCODE,
            "two opcodes with the same mnemonic and mode"
        );
        table[m][d] = opcode as u16;
        opcode += 1;
    }
    table
}

/// Built at compile time from [`OPCODES`]; the build fails if two opcodes share a
/// `(mnemonic, mode)` pair.
static REVERSE: [[u16; MODE_SLOTS]; MNEMONIC_SLOTS] = build_reverse();

/// The opcode byte for a mnemonic in an addressing mode, if the CPU has one: the inverse of
/// [`OPCODES`].
pub fn opcode_for(mnemonic: Mnemonic, mode: Mode) -> Option<u8> {
    match REVERSE[mnemonic as usize][mode as usize] {
        NO_OPCODE => None,
        opcode => Some(opcode as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `build_reverse` normally runs only at compile time; run it here too, so the table is
    /// checked at run time (and coverage tools can see the code).
    #[test]
    fn reverse_table_is_the_inverse_of_the_opcode_table() {
        let rebuilt = build_reverse();
        assert!(rebuilt == REVERSE);
        assert_eq!(
            rebuilt
                .iter()
                .flatten()
                .filter(|&&slot| slot != NO_OPCODE)
                .count(),
            256
        );
    }
}
