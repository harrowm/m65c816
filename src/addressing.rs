//! Operand addresses, worked out cycle by cycle.
//!
//! [`Cpu::operand`] performs the cycles that find an operand (fetching the
//! instruction's operand bytes, reading pointers, the extra internal cycles)
//! and returns an [`Ea`]: where the data is. [`Cpu::load`], [`Cpu::store`]
//! and [`Cpu::modify`] then do the data cycles. The reason `Ea` is not a plain
//! address is that the second byte of a 16-bit operand wraps differently in
//! each mode: across banks, within a bank, within the direct page...

use super::opcodes::Mode;
use super::{Bus, Cpu, Variant};

/// How an instruction uses its operand; this decides whether an indexed mode
/// spends its optional extra cycle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Access {
    Read,
    Write,
    Modify,
}

/// Where an operand is. The variants differ in how "the next byte" wraps.
#[derive(Clone, Copy, Debug)]
pub(super) enum Ea {
    /// A 24-bit address; the next byte carries into the next bank.
    Long(u32),
    /// A bank and a 16-bit offset; the next byte wraps within the bank.
    Bank(u8, u16),
    /// A direct page offset (bank 0). Wraps within the page in emulation mode
    /// when the low byte of D is zero, otherwise within bank 0.
    Direct(u16),
    /// Bank 0; the next byte wraps within the page of the address given. This
    /// is the `(dp,X)` pointer in emulation mode when DL is not zero, on the Ricoh 5A22
    /// only: its low byte is read at D+dp+X, and its high byte one higher but within the page.
    /// (The `cputest` ROM tests this; the WDC chip and the SingleStepTests data have the high
    /// byte one higher without the wrap.)
    PageWrap(u16),
}

impl<V: Variant> Cpu<V> {
    /// The address of byte `i` of the operand at `ea`.
    #[inline(always)]
    pub(super) fn ea_at(&self, ea: Ea, i: u16) -> u32 {
        match ea {
            Ea::Long(a) => a.wrapping_add(u32::from(i)) & 0xFF_FFFF,
            Ea::Bank(bank, off) => u32::from(bank) << 16 | u32::from(off.wrapping_add(i)),
            Ea::Direct(off) => {
                if self.regs.e && self.regs.d & 0xFF == 0 {
                    u32::from(self.regs.d | (off.wrapping_add(i) & 0xFF))
                } else {
                    u32::from(self.regs.d.wrapping_add(off).wrapping_add(i))
                }
            }
            Ea::PageWrap(base) => u32::from(base & 0xFF00 | (base.wrapping_add(i) & 0xFF)),
        }
    }

    /// Fetch the direct page offset, and spend the extra cycle if DL is not 0.
    #[inline(always)]
    fn direct_offset(&mut self, bus: &mut impl Bus) -> u16 {
        let dp = u16::from(self.fetch(bus));
        if self.regs.d & 0xFF != 0 {
            self.idle_operand(bus);
        }
        dp
    }

    #[inline(always)]
    fn fetch_u16(&mut self, bus: &mut impl Bus) -> u16 {
        let low = self.fetch(bus);
        let high = self.fetch(bus);
        u16::from_le_bytes([low, high])
    }

    #[inline(always)]
    fn fetch_u24(&mut self, bus: &mut impl Bus) -> u32 {
        let low = self.fetch_u16(bus);
        let bank = self.fetch(bus);
        u32::from(bank) << 16 | u32::from(low)
    }

    /// A 16-bit pointer read with two bus cycles.
    #[inline(always)]
    pub(super) fn read_pointer(&mut self, bus: &mut impl Bus, ea: Ea) -> u16 {
        let low = self.read(bus, self.ea_at(ea, 0));
        let high = self.read(bus, self.ea_at(ea, 1));
        u16::from_le_bytes([low, high])
    }

    #[inline(always)]
    fn read_pointer_long(&mut self, bus: &mut impl Bus, ea: Ea) -> u32 {
        let low = self.read_pointer(bus, ea);
        let bank = self.read(bus, self.ea_at(ea, 2));
        u32::from(bank) << 16 | u32::from(low)
    }

    /// The optional cycle of an indexed mode: taken for writes, for
    /// read-modify-write, with 16-bit index registers, and when the index
    /// carries into the next page. The chip puts the address with the old
    /// high byte on the bus.
    #[inline(always)]
    fn index_cycle(&mut self, bus: &mut impl Bus, base: u32, indexed: u32, access: Access) {
        if access != Access::Read || !self.regs.x8() || (base ^ indexed) & 0xFF_FF00 != 0 {
            self.idle(bus, (base & 0xFF_FF00) | (indexed & 0xFF));
        }
    }

    /// Perform the cycles that find the operand for `mode`.
    #[inline(always)]
    pub(super) fn operand(&mut self, bus: &mut impl Bus, mode: Mode, access: Access) -> Ea {
        let dbr = u32::from(self.regs.dbr) << 16;
        match mode {
            Mode::Direct => Ea::Direct(self.direct_offset(bus)),
            Mode::DirectX | Mode::DirectY => {
                let dp = self.direct_offset(bus);
                self.idle_operand(bus);
                let index = if mode == Mode::DirectX {
                    self.regs.x
                } else {
                    self.regs.y
                };
                Ea::Direct(dp.wrapping_add(index))
            }
            Mode::DirectIndirect => {
                let dp = self.direct_offset(bus);
                let ptr = self.read_pointer(bus, Ea::Direct(dp));
                Ea::Long(dbr | u32::from(ptr))
            }
            Mode::DirectXIndirect => {
                let dp = self.direct_offset(bus);
                self.idle_operand(bus);
                let off = dp.wrapping_add(self.regs.x);
                let pointer_at =
                    if V::DP_X_INDIRECT_PAGE_WRAP && self.regs.e && self.regs.d & 0xFF != 0 {
                        Ea::PageWrap(self.regs.d.wrapping_add(off))
                    } else {
                        Ea::Direct(off)
                    };
                let ptr = self.read_pointer(bus, pointer_at);
                Ea::Long(dbr | u32::from(ptr))
            }
            Mode::DirectIndirectY => {
                let dp = self.direct_offset(bus);
                let ptr = self.read_pointer(bus, Ea::Direct(dp));
                let base = dbr | u32::from(ptr);
                let indexed = base.wrapping_add(u32::from(self.regs.y)) & 0xFF_FFFF;
                self.index_cycle(bus, base, indexed, access);
                Ea::Long(indexed)
            }
            Mode::DirectIndirectLong | Mode::DirectIndirectLongY => {
                let dp = self.direct_offset(bus);
                let ptr = self.read_pointer_long(bus, Ea::Bank(0, self.regs.d.wrapping_add(dp)));
                if mode == Mode::DirectIndirectLongY {
                    Ea::Long(ptr.wrapping_add(u32::from(self.regs.y)) & 0xFF_FFFF)
                } else {
                    Ea::Long(ptr)
                }
            }
            Mode::Absolute => {
                let addr = self.fetch_u16(bus);
                Ea::Long(dbr | u32::from(addr))
            }
            Mode::AbsoluteX | Mode::AbsoluteY => {
                let addr = self.fetch_u16(bus);
                let index = if mode == Mode::AbsoluteX {
                    self.regs.x
                } else {
                    self.regs.y
                };
                let base = dbr | u32::from(addr);
                let indexed = base.wrapping_add(u32::from(index)) & 0xFF_FFFF;
                self.index_cycle(bus, base, indexed, access);
                Ea::Long(indexed)
            }
            Mode::Long => Ea::Long(self.fetch_u24(bus)),
            Mode::LongX => {
                let addr = self.fetch_u24(bus);
                Ea::Long(addr.wrapping_add(u32::from(self.regs.x)) & 0xFF_FFFF)
            }
            Mode::StackRelative => {
                let offset = u16::from(self.fetch(bus));
                self.idle_operand(bus);
                Ea::Bank(0, self.regs.s.wrapping_add(offset))
            }
            Mode::StackRelativeIndirectY => {
                let offset = u16::from(self.fetch(bus));
                self.idle_operand(bus);
                let pointer_at = Ea::Bank(0, self.regs.s.wrapping_add(offset));
                let ptr = self.read_pointer(bus, pointer_at);
                self.idle(bus, self.ea_at(pointer_at, 1));
                let base = dbr | u32::from(ptr);
                Ea::Long(base.wrapping_add(u32::from(self.regs.y)) & 0xFF_FFFF)
            }
            _ => unreachable!("{mode:?} has no memory operand"),
        }
    }

    /// Read `wide` ? 2 : 1 bytes. The last cycle polls for interrupts.
    #[inline(always)]
    pub(super) fn load(&mut self, bus: &mut impl Bus, ea: Ea, wide: bool) -> u16 {
        let low = if wide {
            self.read(bus, self.ea_at(ea, 0))
        } else {
            self.poll(bus);
            self.read(bus, self.ea_at(ea, 0))
        };
        if !wide {
            return u16::from(low);
        }
        self.poll(bus);
        let high = self.read(bus, self.ea_at(ea, 1));
        u16::from_le_bytes([low, high])
    }

    /// Write 1 or 2 bytes, low byte first. The last cycle polls.
    #[inline(always)]
    pub(super) fn store(&mut self, bus: &mut impl Bus, ea: Ea, value: u16, wide: bool) {
        let [low, high] = value.to_le_bytes();
        if !wide {
            self.poll(bus);
            self.write(bus, self.ea_at(ea, 0), low);
            return;
        }
        self.write(bus, self.ea_at(ea, 0), low);
        self.poll(bus);
        self.write(bus, self.ea_at(ea, 1), high);
    }

    /// A read-modify-write: read (low, high), an internal cycle, then write
    /// back high byte first. `MLB` is low throughout.
    #[inline(always)]
    pub(super) fn modify(
        &mut self,
        bus: &mut impl Bus,
        ea: Ea,
        wide: bool,
        op: impl FnOnce(&mut Self, u16) -> u16,
    ) {
        let low = self.read_locked(bus, self.ea_at(ea, 0));
        let old_low = low;
        let mut value = u16::from(low);
        if wide {
            value |= u16::from(self.read_locked(bus, self.ea_at(ea, 1))) << 8;
        }
        let at = self.ea_at(ea, u16::from(wide));
        if self.regs.e {
            self.idle_write_locked(bus, at, old_low);
        } else {
            self.idle(bus, at);
        }
        let [low, high] = op(self, value).to_le_bytes();
        if wide {
            self.write_locked(bus, self.ea_at(ea, 1), high);
        }
        self.poll(bus);
        self.write_locked(bus, self.ea_at(ea, 0), low);
    }
}
