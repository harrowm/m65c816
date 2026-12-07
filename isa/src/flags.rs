//! Bit masks for the processor status register (`P`).
//!
//! ```text
//!   bit:  7 6 5 4 3 2 1 0
//!         N V M X D I Z C      native mode
//!         N V 1 B D I Z C      emulation mode (bit 5 reads 1, bit 4 is B)
//! ```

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
