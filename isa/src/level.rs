//! Which opcodes exist on which CPU in the 6502 family.
//!
//! The 65C816 table is a superset of the documented NMOS 6502 and of the core 65C02, and shares
//! their encodings, so an assembler can target the smaller CPUs from the one table by refusing
//! instructions above the target's [`CpuLevel`].
//!
//! Not modelled: the Rockwell/WDC 65C02 bit instructions (`RMB`, `SMB`, `BBR`, `BBS`), which
//! reuse opcodes that are long-addressing instructions on the 65C816; and the undocumented NMOS
//! opcodes. `WAI` and `STP` exist on the W65C02S too, but are counted at the 65C816 level
//! here, because the original 65C02 lacks them.

use crate::opcodes::{Mnemonic as M, Mode, OPCODES};

/// A step on the ladder from the NMOS 6502 to the 65C816. Ordered: each level has everything
/// the one below it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CpuLevel {
    /// The documented NMOS 6502: 151 opcodes.
    Nmos6502,
    /// The core CMOS 65C02: 178 opcodes (no bit instructions, `WAI` or `STP`).
    Cmos65C02,
    /// The WDC 65C816 (and 65C802): all 256.
    W65C816,
}

/// The lowest level that has this instruction.
const fn level_of(mnemonic: M, mode: Mode) -> CpuLevel {
    if nmos(mnemonic, mode) {
        CpuLevel::Nmos6502
    } else if cmos(mnemonic, mode) {
        CpuLevel::Cmos65C02
    } else {
        CpuLevel::W65C816
    }
}

const fn nmos(mnemonic: M, mode: Mode) -> bool {
    use Mode::*;
    let alu = matches!(
        mnemonic,
        M::ADC | M::AND | M::CMP | M::EOR | M::LDA | M::ORA | M::SBC
    );
    let shift = matches!(mnemonic, M::ASL | M::LSR | M::ROL | M::ROR);
    let step = matches!(mnemonic, M::INC | M::DEC);
    match mode {
        Implied => matches!(
            mnemonic,
            M::CLC
                | M::CLD
                | M::CLI
                | M::CLV
                | M::DEX
                | M::DEY
                | M::INX
                | M::INY
                | M::NOP
                | M::PHA
                | M::PHP
                | M::PLA
                | M::PLP
                | M::RTI
                | M::RTS
                | M::SEC
                | M::SED
                | M::SEI
                | M::TAX
                | M::TAY
                | M::TSX
                | M::TXA
                | M::TXS
                | M::TYA
        ),
        // `BRK` is two bytes here (a signature byte) but one opcode on every chip.
        Immediate8 => matches!(mnemonic, M::BRK),
        Accumulator => shift,
        ImmediateM => alu,
        ImmediateX => matches!(mnemonic, M::LDX | M::LDY | M::CPX | M::CPY),
        Direct | Absolute => {
            alu || shift
                || step
                || matches!(
                    mnemonic,
                    M::BIT | M::CPX | M::CPY | M::LDX | M::LDY | M::STA | M::STX | M::STY
                )
                || (matches!(mode, Absolute) && matches!(mnemonic, M::JMP | M::JSR))
        }
        DirectX => alu || shift || step || matches!(mnemonic, M::LDY | M::STA | M::STY),
        DirectY => matches!(mnemonic, M::LDX | M::STX),
        AbsoluteX => alu || shift || step || matches!(mnemonic, M::LDY | M::STA),
        AbsoluteY => alu || matches!(mnemonic, M::LDX | M::STA),
        DirectXIndirect | DirectIndirectY => alu || matches!(mnemonic, M::STA),
        AbsoluteIndirect => matches!(mnemonic, M::JMP),
        Relative => matches!(
            mnemonic,
            M::BCC | M::BCS | M::BEQ | M::BMI | M::BNE | M::BPL | M::BVC | M::BVS
        ),
        _ => false,
    }
}

const fn cmos(mnemonic: M, mode: Mode) -> bool {
    use Mode::*;
    match mode {
        Relative => matches!(mnemonic, M::BRA),
        Implied => matches!(mnemonic, M::PHX | M::PHY | M::PLX | M::PLY),
        Accumulator => matches!(mnemonic, M::INC | M::DEC),
        Direct | Absolute => matches!(mnemonic, M::STZ | M::TRB | M::TSB),
        DirectX | AbsoluteX => matches!(mnemonic, M::STZ | M::BIT),
        ImmediateM => matches!(mnemonic, M::BIT),
        DirectIndirect => matches!(
            mnemonic,
            M::ADC | M::AND | M::CMP | M::EOR | M::LDA | M::ORA | M::SBC | M::STA
        ),
        AbsoluteXIndirect => matches!(mnemonic, M::JMP),
        _ => false,
    }
}

const fn build() -> [CpuLevel; 256] {
    let mut levels = [CpuLevel::W65C816; 256];
    let mut opcode = 0;
    while opcode < 256 {
        let (mnemonic, mode) = OPCODES[opcode];
        levels[opcode] = level_of(mnemonic, mode);
        opcode += 1;
    }
    levels
}

static LEVELS: [CpuLevel; 256] = build();

impl CpuLevel {
    /// The lowest level that has this opcode.
    pub fn of(opcode: u8) -> CpuLevel {
        LEVELS[usize::from(opcode)]
    }

    /// Does a CPU at this level have this opcode?
    pub fn has(self, opcode: u8) -> bool {
        CpuLevel::of(opcode) <= self
    }

    /// How many opcodes a CPU at this level has.
    pub fn opcode_count(self) -> usize {
        LEVELS.iter().filter(|&&level| level <= self).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `build` normally runs only at compile time; run it here too, so the classification is
    /// checked at run time (and coverage tools can see the code).
    #[test]
    fn the_static_table_is_what_build_computes() {
        assert!(build() == LEVELS);
    }
}
