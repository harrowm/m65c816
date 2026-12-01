//! The chips this core can be: the [`W65C816`] and the [`W65C802`].

use crate::model::Model;

mod sealed {
    pub trait Sealed {}
}

/// One chip of the family. Sealed: it can grow without breaking anyone.
pub trait Variant: sealed::Sealed + Copy + core::fmt::Debug + Default + 'static {
    /// Which chip in the [`Model`] catalogue this is.
    const MODEL: Model;
    /// Which address bits reach the bus. The 65C802 has 16 address pins.
    #[doc(hidden)]
    const ADDRESS_MASK: u32;
}

/// The WDC W65C816S: 24 address lines (16 MiB).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W65C816;

/// The WDC W65C802: the same core in a 65C02-compatible 40-pin package, so only
/// 16 address lines are wired out. Its bank byte is not output, and this
/// crate masks addresses to 16 bits before they reach the [`Bus`](crate::Bus).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W65C802;

impl sealed::Sealed for W65C816 {}
impl sealed::Sealed for W65C802 {}

impl Variant for W65C816 {
    const MODEL: Model = Model::Wdc65C816;
    const ADDRESS_MASK: u32 = 0xFF_FFFF;
}

impl Variant for W65C802 {
    const MODEL: Model = Model::Wdc65C802;
    const ADDRESS_MASK: u32 = 0xFFFF;
}
