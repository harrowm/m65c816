//! The programmer-visible registers of the 65C816.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Bit masks for the processor status register (`P`).
///
/// ```text
///   bit:  7 6 5 4 3 2 1 0
///         N V M X D I Z C      native mode
///         N V 1 B D I Z C      emulation mode (bit 5 reads 1, bit 4 is B)
/// ```
pub mod flags {
    pub const CARRY: u8 = 0x01;
    pub const ZERO: u8 = 0x02;
    pub const IRQ_DISABLE: u8 = 0x04;
    pub const DECIMAL: u8 = 0x08;
    /// Index register width (native mode): 1 = 8 bits.
    pub const INDEX: u8 = 0x10;
    /// The same bit in emulation mode: set in the copy of `P` that `BRK` pushes.
    pub const BREAK: u8 = 0x10;
    /// Accumulator and memory width (native mode): 1 = 8 bits.
    pub const MEMORY: u8 = 0x20;
    pub const OVERFLOW: u8 = 0x40;
    pub const NEGATIVE: u8 = 0x80;
}

/// The registers. `p` holds the eight real flag bits; the emulation flag `e`
/// is separate (it is the hidden bit that `XCE` swaps with carry).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Registers {
    /// The 16-bit accumulator `C`: `B` (the hidden high byte) and `A`.
    pub a: u16,
    pub x: u16,
    pub y: u16,
    /// Stack pointer.
    pub s: u16,
    /// Direct page register.
    pub d: u16,
    /// Data bank register.
    pub dbr: u8,
    /// Program bank register.
    pub pbr: u8,
    pub pc: u16,
    /// Processor status; see [`flags`].
    pub p: u8,
    /// Emulation flag: `true` = 6502-compatible mode.
    pub e: bool,
}

impl Registers {
    pub fn flag(&self, mask: u8) -> bool {
        self.p & mask != 0
    }

    pub fn set_flag(&mut self, mask: u8, on: bool) {
        if on {
            self.p |= mask;
        } else {
            self.p &= !mask;
        }
    }

    /// Is the accumulator (and memory data) 8 bits wide?
    pub fn m8(&self) -> bool {
        self.e || self.p & flags::MEMORY != 0
    }

    /// Are the index registers 8 bits wide?
    pub fn x8(&self) -> bool {
        self.e || self.p & flags::INDEX != 0
    }

    /// The 24-bit address of the next instruction byte.
    pub fn pc24(&self) -> u32 {
        u32::from(self.pbr) << 16 | u32::from(self.pc)
    }
}
