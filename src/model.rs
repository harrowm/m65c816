//! The chips this crate implements, and a CPU you can pick at run time.

use core::fmt;

use crate::variant::{Ricoh5A22, Variant, W65C802, W65C816};
use crate::{Bus, Cpu, Registers};

/// A chip in the 65C816 family.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Model {
    /// The WDC W65C816S (Super Nintendo, Apple IIGS...).
    Wdc65C816,
    /// The WDC W65C802: a 65C816 with 16 address pins.
    Wdc65C802,
    /// The Ricoh 5A22 of the Super Nintendo.
    Ricoh5A22,
}

impl Model {
    pub const ALL: &'static [Model] = &[Model::Wdc65C816, Model::Wdc65C802, Model::Ricoh5A22];

    pub fn name(self) -> &'static str {
        match self {
            Model::Wdc65C816 => "WDC 65C816",
            Model::Wdc65C802 => "WDC 65C802",
            Model::Ricoh5A22 => "Ricoh 5A22",
        }
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A CPU whose chip is chosen at run time.
#[derive(Clone, Debug)]
pub enum AnyCpu {
    W65C816(Cpu<W65C816>),
    W65C802(Cpu<W65C802>),
    Ricoh5A22(Cpu<Ricoh5A22>),
}

impl AnyCpu {
    pub fn new(model: Model) -> Self {
        match model {
            Model::Wdc65C816 => AnyCpu::W65C816(Cpu::default()),
            Model::Wdc65C802 => AnyCpu::W65C802(Cpu::default()),
            Model::Ricoh5A22 => AnyCpu::Ricoh5A22(Cpu::default()),
        }
    }

    pub fn model(&self) -> Model {
        match self {
            AnyCpu::W65C816(_) => W65C816::MODEL,
            AnyCpu::W65C802(_) => W65C802::MODEL,
            AnyCpu::Ricoh5A22(_) => Ricoh5A22::MODEL,
        }
    }

    pub fn regs(&self) -> &Registers {
        match self {
            AnyCpu::W65C816(c) => &c.regs,
            AnyCpu::W65C802(c) => &c.regs,
            AnyCpu::Ricoh5A22(c) => &c.regs,
        }
    }

    pub fn regs_mut(&mut self) -> &mut Registers {
        match self {
            AnyCpu::W65C816(c) => &mut c.regs,
            AnyCpu::W65C802(c) => &mut c.regs,
            AnyCpu::Ricoh5A22(c) => &mut c.regs,
        }
    }

    pub fn cycles(&self) -> u64 {
        match self {
            AnyCpu::W65C816(c) => c.cycles,
            AnyCpu::W65C802(c) => c.cycles,
            AnyCpu::Ricoh5A22(c) => c.cycles,
        }
    }

    pub fn reset(&mut self, bus: &mut impl Bus) {
        match self {
            AnyCpu::W65C816(c) => c.reset(bus),
            AnyCpu::W65C802(c) => c.reset(bus),
            AnyCpu::Ricoh5A22(c) => c.reset(bus),
        }
    }

    pub fn step(&mut self, bus: &mut impl Bus) -> u64 {
        match self {
            AnyCpu::W65C816(c) => c.step(bus),
            AnyCpu::W65C802(c) => c.step(bus),
            AnyCpu::Ricoh5A22(c) => c.step(bus),
        }
    }
}
