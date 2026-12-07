//! Mnemonic names: text to [`Mnemonic`] and back, and the assembler aliases.

use core::fmt;

use crate::opcodes::{Mnemonic, Mode};

impl Mnemonic {
    /// Every mnemonic, in declaration order (so `ALL[m as usize] == m`).
    pub const ALL: [Mnemonic; 92] = [
        Mnemonic::ADC,
        Mnemonic::AND,
        Mnemonic::ASL,
        Mnemonic::BCC,
        Mnemonic::BCS,
        Mnemonic::BEQ,
        Mnemonic::BIT,
        Mnemonic::BMI,
        Mnemonic::BNE,
        Mnemonic::BPL,
        Mnemonic::BRA,
        Mnemonic::BRK,
        Mnemonic::BRL,
        Mnemonic::BVC,
        Mnemonic::BVS,
        Mnemonic::CLC,
        Mnemonic::CLD,
        Mnemonic::CLI,
        Mnemonic::CLV,
        Mnemonic::CMP,
        Mnemonic::COP,
        Mnemonic::CPX,
        Mnemonic::CPY,
        Mnemonic::DEC,
        Mnemonic::DEX,
        Mnemonic::DEY,
        Mnemonic::EOR,
        Mnemonic::INC,
        Mnemonic::INX,
        Mnemonic::INY,
        Mnemonic::JML,
        Mnemonic::JMP,
        Mnemonic::JSL,
        Mnemonic::JSR,
        Mnemonic::LDA,
        Mnemonic::LDX,
        Mnemonic::LDY,
        Mnemonic::LSR,
        Mnemonic::MVN,
        Mnemonic::MVP,
        Mnemonic::NOP,
        Mnemonic::ORA,
        Mnemonic::PEA,
        Mnemonic::PEI,
        Mnemonic::PER,
        Mnemonic::PHA,
        Mnemonic::PHB,
        Mnemonic::PHD,
        Mnemonic::PHK,
        Mnemonic::PHP,
        Mnemonic::PHX,
        Mnemonic::PHY,
        Mnemonic::PLA,
        Mnemonic::PLB,
        Mnemonic::PLD,
        Mnemonic::PLP,
        Mnemonic::PLX,
        Mnemonic::PLY,
        Mnemonic::REP,
        Mnemonic::ROL,
        Mnemonic::ROR,
        Mnemonic::RTI,
        Mnemonic::RTL,
        Mnemonic::RTS,
        Mnemonic::SBC,
        Mnemonic::SEC,
        Mnemonic::SED,
        Mnemonic::SEI,
        Mnemonic::SEP,
        Mnemonic::STA,
        Mnemonic::STP,
        Mnemonic::STX,
        Mnemonic::STY,
        Mnemonic::STZ,
        Mnemonic::TAX,
        Mnemonic::TAY,
        Mnemonic::TCD,
        Mnemonic::TCS,
        Mnemonic::TDC,
        Mnemonic::TRB,
        Mnemonic::TSB,
        Mnemonic::TSC,
        Mnemonic::TSX,
        Mnemonic::TXA,
        Mnemonic::TXS,
        Mnemonic::TXY,
        Mnemonic::TYA,
        Mnemonic::TYX,
        Mnemonic::WAI,
        Mnemonic::WDM,
        Mnemonic::XBA,
        Mnemonic::XCE,
    ];

    /// The standard upper-case spelling, e.g. `"LDA"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Mnemonic::ADC => "ADC",
            Mnemonic::AND => "AND",
            Mnemonic::ASL => "ASL",
            Mnemonic::BCC => "BCC",
            Mnemonic::BCS => "BCS",
            Mnemonic::BEQ => "BEQ",
            Mnemonic::BIT => "BIT",
            Mnemonic::BMI => "BMI",
            Mnemonic::BNE => "BNE",
            Mnemonic::BPL => "BPL",
            Mnemonic::BRA => "BRA",
            Mnemonic::BRK => "BRK",
            Mnemonic::BRL => "BRL",
            Mnemonic::BVC => "BVC",
            Mnemonic::BVS => "BVS",
            Mnemonic::CLC => "CLC",
            Mnemonic::CLD => "CLD",
            Mnemonic::CLI => "CLI",
            Mnemonic::CLV => "CLV",
            Mnemonic::CMP => "CMP",
            Mnemonic::COP => "COP",
            Mnemonic::CPX => "CPX",
            Mnemonic::CPY => "CPY",
            Mnemonic::DEC => "DEC",
            Mnemonic::DEX => "DEX",
            Mnemonic::DEY => "DEY",
            Mnemonic::EOR => "EOR",
            Mnemonic::INC => "INC",
            Mnemonic::INX => "INX",
            Mnemonic::INY => "INY",
            Mnemonic::JML => "JML",
            Mnemonic::JMP => "JMP",
            Mnemonic::JSL => "JSL",
            Mnemonic::JSR => "JSR",
            Mnemonic::LDA => "LDA",
            Mnemonic::LDX => "LDX",
            Mnemonic::LDY => "LDY",
            Mnemonic::LSR => "LSR",
            Mnemonic::MVN => "MVN",
            Mnemonic::MVP => "MVP",
            Mnemonic::NOP => "NOP",
            Mnemonic::ORA => "ORA",
            Mnemonic::PEA => "PEA",
            Mnemonic::PEI => "PEI",
            Mnemonic::PER => "PER",
            Mnemonic::PHA => "PHA",
            Mnemonic::PHB => "PHB",
            Mnemonic::PHD => "PHD",
            Mnemonic::PHK => "PHK",
            Mnemonic::PHP => "PHP",
            Mnemonic::PHX => "PHX",
            Mnemonic::PHY => "PHY",
            Mnemonic::PLA => "PLA",
            Mnemonic::PLB => "PLB",
            Mnemonic::PLD => "PLD",
            Mnemonic::PLP => "PLP",
            Mnemonic::PLX => "PLX",
            Mnemonic::PLY => "PLY",
            Mnemonic::REP => "REP",
            Mnemonic::ROL => "ROL",
            Mnemonic::ROR => "ROR",
            Mnemonic::RTI => "RTI",
            Mnemonic::RTL => "RTL",
            Mnemonic::RTS => "RTS",
            Mnemonic::SBC => "SBC",
            Mnemonic::SEC => "SEC",
            Mnemonic::SED => "SED",
            Mnemonic::SEI => "SEI",
            Mnemonic::SEP => "SEP",
            Mnemonic::STA => "STA",
            Mnemonic::STP => "STP",
            Mnemonic::STX => "STX",
            Mnemonic::STY => "STY",
            Mnemonic::STZ => "STZ",
            Mnemonic::TAX => "TAX",
            Mnemonic::TAY => "TAY",
            Mnemonic::TCD => "TCD",
            Mnemonic::TCS => "TCS",
            Mnemonic::TDC => "TDC",
            Mnemonic::TRB => "TRB",
            Mnemonic::TSB => "TSB",
            Mnemonic::TSC => "TSC",
            Mnemonic::TSX => "TSX",
            Mnemonic::TXA => "TXA",
            Mnemonic::TXS => "TXS",
            Mnemonic::TXY => "TXY",
            Mnemonic::TYA => "TYA",
            Mnemonic::TYX => "TYX",
            Mnemonic::WAI => "WAI",
            Mnemonic::WDM => "WDM",
            Mnemonic::XBA => "XBA",
            Mnemonic::XCE => "XCE",
        }
    }

    /// Parse a mnemonic, ignoring case. Real mnemonics only; see [`lookup`] for aliases.
    pub fn parse(text: &str) -> Option<Mnemonic> {
        Mnemonic::ALL
            .into_iter()
            .find(|m| m.as_str().eq_ignore_ascii_case(text))
    }
}

impl fmt::Display for Mnemonic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What a name written in source means: a mnemonic, and for some aliases the addressing mode
/// the alias implies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    pub mnemonic: Mnemonic,
    /// `Some` when the spelling fixes the mode (`INA` is `INC A`); `None` when the operand decides.
    pub mode: Option<Mode>,
}

/// The alias spellings that assemblers commonly accept (WDC, ORCA/M, ca65, 64tass, asar),
/// as `(alias, mnemonic, implied mode)`.
pub const ALIASES: [(&str, Mnemonic, Option<Mode>); 12] = [
    ("BLT", Mnemonic::BCC, None),
    ("BGE", Mnemonic::BCS, None),
    ("INA", Mnemonic::INC, Some(Mode::Accumulator)),
    ("DEA", Mnemonic::DEC, Some(Mode::Accumulator)),
    ("TAD", Mnemonic::TCD, None),
    ("TDA", Mnemonic::TDC, None),
    ("TAS", Mnemonic::TCS, None),
    ("TSA", Mnemonic::TSC, None),
    ("SWA", Mnemonic::XBA, None),
    ("CPA", Mnemonic::CMP, None),
    ("JMPL", Mnemonic::JML, None),
    ("JSRL", Mnemonic::JSL, None),
];

/// Look up a name as written in source (any case): a real mnemonic or an alias.
pub fn lookup(text: &str) -> Option<Resolved> {
    if let Some(mnemonic) = Mnemonic::parse(text) {
        return Some(Resolved {
            mnemonic,
            mode: None,
        });
    }
    ALIASES
        .iter()
        .find(|(alias, _, _)| alias.eq_ignore_ascii_case(text))
        .map(|&(_, mnemonic, mode)| Resolved { mnemonic, mode })
}
