//! What the instructions do: the ALU, loads, stores, shifts and transfers.

use super::addressing::Access;
use super::opcodes::{Mnemonic, Mode};
use super::{Bus, Cpu, Variant, flags};

impl<V: Variant> Cpu<V> {
    #[inline(always)]
    fn sign_bit(wide: bool) -> u32 {
        if wide { 0x8000 } else { 0x80 }
    }

    #[inline(always)]
    fn mask(wide: bool) -> u32 {
        if wide { 0xFFFF } else { 0xFF }
    }

    /// Set N and Z from a result of the given width (without branches).
    #[inline(always)]
    pub(super) fn set_nz(&mut self, value: u16, wide: bool) {
        let (zero_mask, sign_shift) = if wide { (0xFFFF, 15) } else { (0xFF, 7) };
        let zero = u8::from(value & zero_mask == 0) * flags::ZERO;
        let negative = ((value >> sign_shift) & 1) as u8 * flags::NEGATIVE;
        self.regs.p = self.regs.p & !(flags::ZERO | flags::NEGATIVE) | zero | negative;
    }

    /// Store into A: with an 8-bit accumulator only the low byte changes.
    #[inline(always)]
    fn set_a(&mut self, value: u16, wide: bool) {
        self.regs.a = if wide {
            value
        } else {
            (self.regs.a & 0xFF00) | (value & 0xFF)
        };
        self.set_nz(value, wide);
    }

    #[inline(always)]
    fn adc(&mut self, data: u16, wide: bool) {
        let a = i32::from(if wide {
            self.regs.a
        } else {
            self.regs.a & 0xFF
        });
        let data = i32::from(data);
        let carry = i32::from(self.regs.flag(flags::CARRY));
        let decimal = self.regs.flag(flags::DECIMAL);
        let nibbles = if wide { 4 } else { 2 };
        let mut r;
        if !decimal {
            r = a + data + carry;
        } else {
            r = (a & 0xF) + (data & 0xF) + carry;
            for k in 0..nibbles - 1 {
                let sh = 4 * k;
                if r > (9 << sh) | ((1 << sh) - 1) {
                    r += 6 << sh;
                }
                let c = i32::from(r > (1 << (sh + 4)) - 1);
                let next = 0xF0 << sh;
                r = (a & next) + (data & next) + (c << (sh + 4)) + (r & ((1 << (sh + 4)) - 1));
            }
        }
        let sign = Self::sign_bit(wide) as i32;
        self.regs
            .set_flag(flags::OVERFLOW, !(a ^ data) & (a ^ r) & sign != 0);
        if decimal {
            let sh = 4 * (nibbles - 1);
            if r > (9 << sh) | ((1 << sh) - 1) {
                r += 6 << sh;
            }
        }
        self.regs
            .set_flag(flags::CARRY, r > Self::mask(wide) as i32);
        self.set_a(r as u16, wide);
    }

    #[inline(always)]
    fn sbc(&mut self, data: u16, wide: bool) {
        let a = i32::from(if wide {
            self.regs.a
        } else {
            self.regs.a & 0xFF
        });
        let data = i32::from(!data & Self::mask(wide) as u16);
        let carry = i32::from(self.regs.flag(flags::CARRY));
        let decimal = self.regs.flag(flags::DECIMAL);
        let nibbles = if wide { 4 } else { 2 };
        let mut r;
        if !decimal {
            r = a + data + carry;
        } else {
            r = (a & 0xF) + (data & 0xF) + carry;
            for k in 0..nibbles - 1 {
                let sh = 4 * k;
                if r < (1 << (sh + 4)) {
                    r -= 6 << sh;
                }
                let c = i32::from(r > (1 << (sh + 4)) - 1);
                let next = 0xF0 << sh;
                r = (a & next) + (data & next) + (c << (sh + 4)) + (r & ((1 << (sh + 4)) - 1));
            }
        }
        let sign = Self::sign_bit(wide) as i32;
        self.regs
            .set_flag(flags::OVERFLOW, !(a ^ data) & (a ^ r) & sign != 0);
        if decimal {
            let sh = 4 * (nibbles - 1);
            if r <= Self::mask(wide) as i32 {
                r -= 0x60 << (sh - 4);
            }
        }
        self.regs
            .set_flag(flags::CARRY, r > Self::mask(wide) as i32);
        self.set_a(r as u16, wide);
    }

    #[inline(always)]
    fn compare(&mut self, register: u16, data: u16, wide: bool) {
        let mask = Self::mask(wide);
        let register = u32::from(register) & mask;
        let data = u32::from(data) & mask;
        self.regs.set_flag(flags::CARRY, register >= data);
        self.set_nz(register.wrapping_sub(data) as u16, wide);
    }

    /// The shifts, increments, decrements and bit tests that work on a value.
    #[inline(always)]
    pub(super) fn alu_modify(&mut self, mnemonic: Mnemonic, value: u16, wide: bool) -> u16 {
        use Mnemonic::*;
        let mask = Self::mask(wide) as u16;
        let top = Self::sign_bit(wide) as u16;
        let value = value & mask;
        let result = match mnemonic {
            ASL => {
                self.regs.set_flag(flags::CARRY, value & top != 0);
                value << 1
            }
            LSR => {
                self.regs.set_flag(flags::CARRY, value & 1 != 0);
                value >> 1
            }
            ROL => {
                let carry = u16::from(self.regs.flag(flags::CARRY));
                self.regs.set_flag(flags::CARRY, value & top != 0);
                value << 1 | carry
            }
            ROR => {
                let carry = if self.regs.flag(flags::CARRY) { top } else { 0 };
                self.regs.set_flag(flags::CARRY, value & 1 != 0);
                value >> 1 | carry
            }
            INC => value.wrapping_add(1),
            DEC => value.wrapping_sub(1),
            TSB | TRB => {
                let a = if wide {
                    self.regs.a
                } else {
                    self.regs.a & 0xFF
                };
                self.regs.set_flag(flags::ZERO, value & a == 0);
                return if mnemonic == TSB {
                    value | a
                } else {
                    value & !a
                } & mask;
            }
            _ => unreachable!("{mnemonic:?} is not a read-modify-write"),
        } & mask;
        self.set_nz(result, wide);
        result
    }

    /// Instructions that read an operand: loads, ALU and compares.
    #[inline(always)]
    pub(super) fn read_op(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        use Mnemonic::*;
        let wide = match mnemonic {
            CPX | CPY | LDX | LDY => !self.regs.x8(),
            _ => !self.regs.m8(),
        };
        let value = if matches!(mode, Mode::ImmediateM | Mode::ImmediateX) {
            if wide {
                let low = self.fetch(bus);
                self.poll(bus);
                let high = self.fetch(bus);
                u16::from_le_bytes([low, high])
            } else {
                u16::from(self.fetch_last(bus))
            }
        } else {
            let ea = self.operand(bus, mode, Access::Read);
            self.load(bus, ea, wide)
        };
        match mnemonic {
            ADC => self.adc(value, wide),
            SBC => self.sbc(value, wide),
            AND => self.set_a(self.regs.a & value, wide),
            ORA => self.set_a(self.regs.a | value, wide),
            EOR => self.set_a(self.regs.a ^ value, wide),
            CMP => self.compare(self.regs.a, value, wide),
            CPX => self.compare(self.regs.x, value, wide),
            CPY => self.compare(self.regs.y, value, wide),
            LDA => self.set_a(value, wide),
            LDX => {
                self.regs.x = value;
                self.set_nz(value, wide);
            }
            LDY => {
                self.regs.y = value;
                self.set_nz(value, wide);
            }
            BIT => {
                let a = if wide {
                    self.regs.a
                } else {
                    self.regs.a & 0xFF
                };
                self.regs.set_flag(flags::ZERO, value & a == 0);
                if !matches!(mode, Mode::ImmediateM) {
                    let sign = Self::sign_bit(wide) as u16;
                    self.regs.set_flag(flags::NEGATIVE, value & sign != 0);
                    self.regs
                        .set_flag(flags::OVERFLOW, value & (sign >> 1) != 0);
                }
            }
            _ => unreachable!("{mnemonic:?} is not a read instruction"),
        }
    }

    /// `STA`, `STX`, `STY`, `STZ`.
    #[inline(always)]
    pub(super) fn write_op(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        let (value, wide) = match mnemonic {
            Mnemonic::STA => (self.regs.a, !self.regs.m8()),
            Mnemonic::STX => (self.regs.x, !self.regs.x8()),
            Mnemonic::STY => (self.regs.y, !self.regs.x8()),
            _ => (0, !self.regs.m8()),
        };
        let ea = self.operand(bus, mode, Access::Write);
        self.store(bus, ea, value, wide);
    }

    /// Read-modify-write on memory.
    #[inline(always)]
    pub(super) fn modify_op(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        let wide = !self.regs.m8();
        let ea = self.operand(bus, mode, Access::Modify);
        self.modify(bus, ea, wide, |cpu, value| {
            cpu.alu_modify(mnemonic, value, wide)
        });
    }

    /// Update X or Y after a load or transfer: an 8-bit register has a zero
    /// high byte.
    #[inline(always)]
    fn set_index(&mut self, value: u16, wide: bool) -> u16 {
        self.set_nz(value, wide);
        if wide { value } else { value & 0xFF }
    }

    /// Everything with no memory operand: transfers, flag changes,
    /// increments of registers, accumulator shifts, `XBA`, `XCE` and `NOP`.
    #[inline(always)]
    pub(super) fn register_op(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        use Mnemonic::*;
        if mnemonic == XBA {
            self.idle_pc(bus);
            self.idle_last(bus, self.regs.pc24());
            self.regs.a = self.regs.a.swap_bytes();
            self.set_nz(self.regs.a, false);
            return;
        }
        self.idle_irq(bus);
        let m_wide = !self.regs.m8();
        let x_wide = !self.regs.x8();
        let r = &mut self.regs;
        match mnemonic {
            NOP => {}
            CLC => r.set_flag(flags::CARRY, false),
            SEC => r.set_flag(flags::CARRY, true),
            CLI => r.set_flag(flags::IRQ_DISABLE, false),
            SEI => r.set_flag(flags::IRQ_DISABLE, true),
            CLD => r.set_flag(flags::DECIMAL, false),
            SED => r.set_flag(flags::DECIMAL, true),
            CLV => r.set_flag(flags::OVERFLOW, false),
            ASL | LSR | ROL | ROR | INC | DEC => {
                let value = self.regs.a;
                let result = self.alu_modify(mnemonic, value, m_wide);
                self.regs.a = if m_wide {
                    result
                } else {
                    (value & 0xFF00) | result
                };
            }
            INX => {
                let v = self.regs.x.wrapping_add(1);
                self.regs.x = self.set_index(v, x_wide);
            }
            INY => {
                let v = self.regs.y.wrapping_add(1);
                self.regs.y = self.set_index(v, x_wide);
            }
            DEX => {
                let v = self.regs.x.wrapping_sub(1);
                self.regs.x = self.set_index(v, x_wide);
            }
            DEY => {
                let v = self.regs.y.wrapping_sub(1);
                self.regs.y = self.set_index(v, x_wide);
            }
            TAX => {
                let v = self.regs.a;
                self.regs.x = self.set_index(v, x_wide);
            }
            TAY => {
                let v = self.regs.a;
                self.regs.y = self.set_index(v, x_wide);
            }
            TXA => {
                let v = self.regs.x;
                self.set_a(v, m_wide);
            }
            TYA => {
                let v = self.regs.y;
                self.set_a(v, m_wide);
            }
            TXY => {
                let v = self.regs.x;
                self.regs.y = self.set_index(v, x_wide);
            }
            TYX => {
                let v = self.regs.y;
                self.regs.x = self.set_index(v, x_wide);
            }
            TSX => {
                let v = self.regs.s;
                self.regs.x = self.set_index(v, x_wide);
            }
            TXS => {
                r.s = if r.e { 0x0100 | (r.x & 0xFF) } else { r.x };
            }
            TCS => {
                r.s = if r.e { 0x0100 | (r.a & 0xFF) } else { r.a };
            }
            TSC => {
                let v = self.regs.s;
                self.regs.a = v;
                self.set_nz(v, true);
            }
            TCD => {
                let v = self.regs.a;
                self.regs.d = v;
                self.set_nz(v, true);
            }
            TDC => {
                let v = self.regs.d;
                self.regs.a = v;
                self.set_nz(v, true);
            }
            XCE => {
                let carry = r.flag(flags::CARRY);
                r.set_flag(flags::CARRY, r.e);
                r.e = carry;
                if r.e {
                    r.p |= flags::MEMORY | flags::INDEX;
                    r.x &= 0xFF;
                    r.y &= 0xFF;
                    r.s = 0x0100 | (r.s & 0xFF);
                }
            }
            _ => unreachable!("{mnemonic:?} is not a register instruction"),
        }
    }
}
