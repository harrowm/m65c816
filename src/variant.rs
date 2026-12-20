//! The chips this core can be: the [`W65C816`], the [`W65C802`] and the [`Ricoh5A22`].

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
    /// In emulation mode with the low byte of D not zero, does the high byte of a
    /// `(dp,X)` pointer wrap within the page (the Ricoh 5A22, per the SNES test ROMs,
    /// ares and MesenCE) or come from the next address (Bruce Clark's description of the
    /// WDC chip, and the SingleStepTests data)?
    #[doc(hidden)]
    const DP_X_INDIRECT_PAGE_WRAP: bool = false;
    /// Is `WDM`'s signature byte read as an operand byte (VPA; the Ricoh 5A22, per
    /// AccuracySNES and ares) or is the cycle internal (the SingleStepTests data)? It
    /// changes only the cycle kind a slow memory sees.
    #[doc(hidden)]
    const WDM_READS_OPERAND: bool = false;
}

/// The WDC W65C816S: 24 address lines (16 MiB).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W65C816;

/// The WDC W65C802: the same core in a 65C02-compatible 40-pin package, so only
/// 16 address lines are wired out. Its bank byte is not output, and this
/// crate masks addresses to 16 bits before they reach the [`Bus`](crate::Bus).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W65C802;

/// The Ricoh 5A22 of the Super Nintendo: a 65C816 core with DMA, timers, a multiplier and
/// refresh beside it (those belong to your machine). The core differs from the WDC chip in
/// one place we know of: in emulation mode with the low byte of D not zero, the high byte of
/// a `(dp,X)` pointer is read one byte above the low byte *within the page*, where the WDC
/// chip reads the next address. The SNES test ROMs (`cputest`, built for the real console)
/// expect the former; Bruce Clark's description and the SingleStepTests data have the latter.
///
/// `WDM` also differs: the 5A22 reads its signature byte as an operand byte (AccuracySNES
/// `A5.S17` measures it against the manufacturer's tables), where the SingleStepTests data
/// has an internal cycle, which the WDC chip follows here.
///
/// That the two are different *chips*, and not one source being wrong, is our inference.
/// Use this for a SNES (and its SA-1, which has the same core).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ricoh5A22;

impl sealed::Sealed for W65C816 {}
impl sealed::Sealed for Ricoh5A22 {}
impl sealed::Sealed for W65C802 {}

impl Variant for W65C816 {
    const MODEL: Model = Model::Wdc65C816;
    const ADDRESS_MASK: u32 = 0xFF_FFFF;
}

impl Variant for W65C802 {
    const MODEL: Model = Model::Wdc65C802;
    const ADDRESS_MASK: u32 = 0xFFFF;
}

impl Variant for Ricoh5A22 {
    const MODEL: Model = Model::Ricoh5A22;
    const ADDRESS_MASK: u32 = 0xFF_FFFF;
    const DP_X_INDIRECT_PAGE_WRAP: bool = true;
    const WDM_READS_OPERAND: bool = true;
}
