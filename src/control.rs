//! Instructions that change the flow of control or use the stack:
//! branches, jumps, calls, returns, stack operations, block moves,
//! `BRK`/`COP`, `WAI`/`STP`, `REP`/`SEP` and interrupt entry.

use super::addressing::Ea;
use super::opcodes::{Mnemonic, Mode};
use super::{Bus, Cpu, Variant, flags, vectors};

impl<V: Variant> Cpu<V> {
    // ---- The stack ---------------------------------------------------------

    /// Push a byte the way the 6502-style instructions do: in emulation mode
    /// the stack pointer stays in page 1.
    #[inline(always)]
    fn push(&mut self, bus: &mut impl Bus, value: u8) {
        let s = self.regs.s;
        self.write(bus, u32::from(s), value);
        self.regs.s = if self.regs.e {
            (s & 0xFF00) | (s.wrapping_sub(1) & 0xFF)
        } else {
            s.wrapping_sub(1)
        };
    }

    #[inline(always)]
    fn pull(&mut self, bus: &mut impl Bus) -> u8 {
        let s = self.regs.s;
        self.regs.s = if self.regs.e {
            (s & 0xFF00) | (s.wrapping_add(1) & 0xFF)
        } else {
            s.wrapping_add(1)
        };
        self.read(bus, u32::from(self.regs.s))
    }

    /// Push the way the new 65C816 instructions do (`PEA`, `PEI`, `PER`, `PHD`,
    /// `JSL`, `JSR (a,x)`): the stack pointer moves as a full 16-bit register,
    /// and in emulation mode its high byte is put back to 1 afterwards.
    #[inline(always)]
    fn push_new(&mut self, bus: &mut impl Bus, value: u8) {
        let s = self.regs.s;
        self.write(bus, u32::from(s), value);
        self.regs.s = s.wrapping_sub(1);
    }

    #[inline(always)]
    fn pull_new(&mut self, bus: &mut impl Bus) -> u8 {
        self.regs.s = self.regs.s.wrapping_add(1);
        self.read(bus, u32::from(self.regs.s))
    }

    /// In emulation mode the stack is always in page 1.
    #[inline(always)]
    fn fix_stack(&mut self) {
        if self.regs.e {
            self.regs.s = 0x0100 | (self.regs.s & 0xFF);
        }
    }

    /// After P is loaded (by `PLP`, `RTI`, `REP`, `SEP`): emulation mode forces
    /// the width flags to 1, and an 8-bit index register has a zero high byte.
    #[inline(always)]
    fn p_changed(&mut self) {
        if self.regs.e {
            self.regs.p |= flags::MEMORY | flags::INDEX;
        }
        if self.regs.p & flags::INDEX != 0 {
            self.regs.x &= 0xFF;
            self.regs.y &= 0xFF;
        }
    }

    #[inline(always)]
    pub(super) fn stack_op(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        use Mnemonic::*;
        match mnemonic {
            PHA | PHX | PHY => {
                self.idle_pc(bus);
                let (value, wide) = match mnemonic {
                    PHA => (self.regs.a, !self.regs.m8()),
                    PHX => (self.regs.x, !self.regs.x8()),
                    _ => (self.regs.y, !self.regs.x8()),
                };
                if wide {
                    self.push(bus, (value >> 8) as u8);
                }
                self.poll(bus);
                self.push(bus, value as u8);
            }
            PHP | PHB | PHK => {
                self.idle_pc(bus);
                let value = match mnemonic {
                    PHP => self.regs.p,
                    PHB => self.regs.dbr,
                    _ => self.regs.pbr,
                };
                self.poll(bus);
                self.push(bus, value);
            }
            PHD => {
                self.idle_pc(bus);
                self.push_new(bus, (self.regs.d >> 8) as u8);
                self.poll(bus);
                self.push_new(bus, self.regs.d as u8);
                self.fix_stack();
            }
            PLA | PLX | PLY => {
                self.idle_pc(bus);
                self.idle_pc(bus);
                let wide = if mnemonic == PLA {
                    !self.regs.m8()
                } else {
                    !self.regs.x8()
                };
                let value = if wide {
                    let low = self.pull(bus);
                    self.poll(bus);
                    u16::from_le_bytes([low, self.pull(bus)])
                } else {
                    self.poll(bus);
                    u16::from(self.pull(bus))
                };
                match mnemonic {
                    PLA => {
                        self.regs.a = if wide {
                            value
                        } else {
                            (self.regs.a & 0xFF00) | value
                        };
                    }
                    PLX => self.regs.x = value,
                    _ => self.regs.y = value,
                }
                self.set_nz(value, wide);
            }
            PLP => {
                self.idle_pc(bus);
                self.idle_pc(bus);
                self.poll(bus);
                self.regs.p = self.pull(bus);
                self.p_changed();
            }
            PLB => {
                self.idle_pc(bus);
                self.idle_pc(bus);
                self.poll(bus);
                self.regs.dbr = self.pull_new(bus);
                self.set_nz(u16::from(self.regs.dbr), false);
                self.fix_stack();
            }
            PLD => {
                self.idle_pc(bus);
                self.idle_pc(bus);
                let low = self.pull_new(bus);
                self.poll(bus);
                self.regs.d = u16::from_le_bytes([low, self.pull_new(bus)]);
                self.set_nz(self.regs.d, true);
                self.fix_stack();
            }
            PEA => {
                let low = self.fetch(bus);
                let high = self.fetch(bus);
                self.push_new(bus, high);
                self.poll(bus);
                self.push_new(bus, low);
                self.fix_stack();
            }
            PEI => {
                let ea = self.operand_direct_pointer(bus, mode);
                let value = self.read_pointer(bus, ea);
                self.push_new(bus, (value >> 8) as u8);
                self.poll(bus);
                self.push_new(bus, value as u8);
                self.fix_stack();
            }
            PER => {
                let offset = u16::from_le_bytes([self.fetch(bus), self.fetch(bus)]);
                self.idle_operand(bus);
                let value = self.regs.pc.wrapping_add(offset);
                self.push_new(bus, (value >> 8) as u8);
                self.poll(bus);
                self.push_new(bus, value as u8);
                self.fix_stack();
            }
            _ => unreachable!("{mnemonic:?} is not a stack instruction"),
        }
    }

    /// `PEI`'s pointer is at `dp`, found without the emulation-mode page wrap.
    fn operand_direct_pointer(&mut self, bus: &mut impl Bus, _mode: Mode) -> Ea {
        let dp = u16::from(self.fetch(bus));
        if self.regs.d & 0xFF != 0 {
            self.idle_operand(bus);
        }
        Ea::Bank(0, self.regs.d.wrapping_add(dp))
    }

    /// `WDM`: on the WDC chip the second byte is not read (an internal cycle at its
    /// address, as the SingleStepTests data has it); on the Ricoh 5A22 it is read as an
    /// operand byte (`Variant::WDM_READS_OPERAND`).
    #[inline(always)]
    pub(super) fn wdm(&mut self, bus: &mut impl Bus) {
        if V::WDM_READS_OPERAND {
            self.fetch_last(bus);
            return;
        }
        self.poll(bus);
        let addr = self.regs.pc24();
        self.regs.pc = self.regs.pc.wrapping_add(1);
        self.idle(bus, addr);
    }

    #[inline(always)]
    pub(super) fn set_reset_p(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        let mask = self.fetch(bus);
        self.idle_last(bus, self.operand_addr());
        if mnemonic == Mnemonic::REP {
            self.regs.p &= !mask;
        } else {
            self.regs.p |= mask;
        }
        self.p_changed();
    }

    // ---- Branches, jumps and calls -----------------------------------------

    /// Relative branches: 2 cycles not taken, 3 taken, 4 if taken across a page
    /// in emulation mode.
    #[inline(always)]
    pub(super) fn branch(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        use Mnemonic::*;
        let r = &self.regs;
        let taken = match mnemonic {
            BPL => !r.flag(flags::NEGATIVE),
            BMI => r.flag(flags::NEGATIVE),
            BVC => !r.flag(flags::OVERFLOW),
            BVS => r.flag(flags::OVERFLOW),
            BCC => !r.flag(flags::CARRY),
            BCS => r.flag(flags::CARRY),
            BNE => !r.flag(flags::ZERO),
            BEQ => r.flag(flags::ZERO),
            _ => true,
        };
        if !taken {
            self.fetch_last(bus);
            return;
        }
        let offset = self.fetch(bus) as i8;
        let target = self.regs.pc.wrapping_add(offset as u16);
        if self.regs.e && (target ^ self.regs.pc) & 0xFF00 != 0 {
            self.idle_operand(bus);
        }
        self.idle_last(bus, self.operand_addr());
        self.regs.pc = target;
    }

    #[inline(always)]
    pub(super) fn branch_long(&mut self, bus: &mut impl Bus) {
        let offset = u16::from_le_bytes([self.fetch(bus), self.fetch(bus)]);
        self.idle_last(bus, self.operand_addr());
        self.regs.pc = self.regs.pc.wrapping_add(offset);
    }

    #[inline(always)]
    pub(super) fn jump(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        let low = self.fetch(bus);
        match mode {
            Mode::Absolute => {
                let high = self.fetch_last(bus);
                self.regs.pc = u16::from_le_bytes([low, high]);
            }
            Mode::Long => {
                let high = self.fetch(bus);
                let bank = self.fetch_last(bus);
                self.regs.pc = u16::from_le_bytes([low, high]);
                self.regs.pbr = bank;
            }
            Mode::AbsoluteIndirect | Mode::AbsoluteIndirectLong => {
                let pointer = u16::from_le_bytes([low, self.fetch(bus)]);
                let ea = Ea::Bank(0, pointer);
                let lo = self.read(bus, self.ea_at(ea, 0));
                if mode == Mode::AbsoluteIndirectLong {
                    let hi = self.read(bus, self.ea_at(ea, 1));
                    self.poll(bus);
                    let bank = self.read(bus, self.ea_at(ea, 2));
                    self.regs.pc = u16::from_le_bytes([lo, hi]);
                    self.regs.pbr = bank;
                } else {
                    self.poll(bus);
                    let hi = self.read(bus, self.ea_at(ea, 1));
                    self.regs.pc = u16::from_le_bytes([lo, hi]);
                }
            }
            Mode::AbsoluteXIndirect => {
                let pointer = u16::from_le_bytes([low, self.fetch(bus)]);
                self.idle_operand(bus);
                let ea = Ea::Bank(self.regs.pbr, pointer.wrapping_add(self.regs.x));
                let lo = self.read(bus, self.ea_at(ea, 0));
                self.poll(bus);
                let hi = self.read(bus, self.ea_at(ea, 1));
                self.regs.pc = u16::from_le_bytes([lo, hi]);
            }
            _ => unreachable!("{mnemonic:?} {mode:?}"),
        }
    }

    #[inline(always)]
    pub(super) fn call(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        let low = self.fetch(bus);
        match (mnemonic, mode) {
            (Mnemonic::JSR, Mode::Absolute) => {
                let high = self.fetch(bus);
                self.idle_operand(bus);
                let ret = self.regs.pc.wrapping_sub(1);
                self.push(bus, (ret >> 8) as u8);
                self.poll(bus);
                self.push(bus, ret as u8);
                self.regs.pc = u16::from_le_bytes([low, high]);
            }
            (Mnemonic::JSL, _) => {
                let high = self.fetch(bus);
                self.push_new(bus, self.regs.pbr);
                self.idle(bus, u32::from(self.regs.s.wrapping_add(1)));
                let bank = self.fetch(bus);
                let ret = self.regs.pc.wrapping_sub(1);
                self.push_new(bus, (ret >> 8) as u8);
                self.poll(bus);
                self.push_new(bus, ret as u8);
                self.fix_stack();
                self.regs.pc = u16::from_le_bytes([low, high]);
                self.regs.pbr = bank;
            }
            _ => {
                // JSR (a,X)
                self.push_new(bus, (self.regs.pc >> 8) as u8);
                self.push_new(bus, self.regs.pc as u8);
                let high = self.fetch(bus);
                self.idle_operand(bus);
                let pointer = u16::from_le_bytes([low, high]);
                let ea = Ea::Bank(self.regs.pbr, pointer.wrapping_add(self.regs.x));
                let lo = self.read(bus, self.ea_at(ea, 0));
                self.poll(bus);
                let hi = self.read(bus, self.ea_at(ea, 1));
                self.fix_stack();
                self.regs.pc = u16::from_le_bytes([lo, hi]);
            }
        }
    }

    #[inline(always)]
    pub(super) fn rts(&mut self, bus: &mut impl Bus) {
        self.idle_pc(bus);
        self.idle_pc(bus);
        let low = self.pull(bus);
        let high = self.pull(bus);
        self.idle_last(bus, u32::from(self.regs.s));
        self.regs.pc = u16::from_le_bytes([low, high]).wrapping_add(1);
    }

    #[inline(always)]
    pub(super) fn rtl(&mut self, bus: &mut impl Bus) {
        self.idle_pc(bus);
        self.idle_pc(bus);
        let low = self.pull_new(bus);
        let high = self.pull_new(bus);
        self.poll(bus);
        let bank = self.pull_new(bus);
        self.regs.pc = u16::from_le_bytes([low, high]).wrapping_add(1);
        self.regs.pbr = bank;
        self.fix_stack();
    }

    #[inline(always)]
    pub(super) fn rti(&mut self, bus: &mut impl Bus) {
        self.idle_pc(bus);
        self.idle_pc(bus);
        self.regs.p = self.pull(bus);
        self.p_changed();
        let low = self.pull(bus);
        self.poll(bus);
        if self.regs.e {
            let high = self.pull(bus);
            self.regs.pc = u16::from_le_bytes([low, high]);
        } else {
            let high = self.pull(bus);
            let bank = self.pull(bus);
            self.regs.pc = u16::from_le_bytes([low, high]);
            self.regs.pbr = bank;
        }
    }

    // ---- Block moves, wait and stop ----------------------------------------

    /// One byte of `MVN`/`MVP` (7 cycles). While the count in C has not run
    /// out, PC is put back on the instruction, so the next step does another.
    pub(super) fn block_move(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        let dest = self.fetch(bus);
        let source = self.fetch(bus);
        self.regs.dbr = dest;
        let from = u32::from(source) << 16 | u32::from(self.regs.x);
        let to = u32::from(dest) << 16 | u32::from(self.regs.y);
        let value = self.read(bus, from);
        self.write(bus, to, value);
        self.idle(bus, to);
        let step: u16 = if mnemonic == Mnemonic::MVN { 1 } else { 0xFFFF };
        let wide = !self.regs.x8();
        self.regs.x = self.regs.x.wrapping_add(step);
        self.regs.y = self.regs.y.wrapping_add(step);
        if !wide {
            self.regs.x &= 0xFF;
            self.regs.y &= 0xFF;
        }
        self.idle_last(bus, to);
        let remaining = self.regs.a;
        self.regs.a = remaining.wrapping_sub(1);
        if remaining != 0 {
            self.regs.pc = self.regs.pc.wrapping_sub(3);
        }
    }

    pub(super) fn wait_or_stop(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        self.idle_pc(bus);
        self.idle_pc(bus);
        if mnemonic == Mnemonic::WAI {
            self.waiting = true;
        } else {
            self.stopped = true;
        }
        self.idle_pc(bus);
    }

    // ---- Interrupts ---------------------------------------------------------

    /// `BRK` and `COP`: software interrupts. Each has a signature byte after
    /// the opcode, which is skipped over.
    pub(super) fn software_interrupt(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic) {
        self.fetch(bus);
        let vector = match (mnemonic, self.regs.e) {
            (Mnemonic::BRK, true) => vectors::IRQ_EMULATION,
            (Mnemonic::BRK, false) => vectors::BRK_NATIVE,
            (_, true) => vectors::COP_EMULATION,
            (_, false) => vectors::COP_NATIVE,
        };
        self.interrupt_sequence(bus, vector, true);
    }

    /// The part common to every interrupt: push PBR (native only), PC and P,
    /// mask IRQs, clear D, bank 0, load PC from the vector. 8 cycles in native
    /// mode, 7 in emulation (plus the 2 of a hardware interrupt that stand in
    /// for the opcode and signature fetches).
    pub(super) fn interrupt_sequence(&mut self, bus: &mut impl Bus, vector: u32, software: bool) {
        if !software {
            let addr = self.regs.pc24();
            self.wait_while_not_ready(bus, addr, false);
            self.cycles += 1;
            bus.read_program(addr & V::ADDRESS_MASK);
            self.idle_pc(bus);
        }
        if !self.regs.e {
            self.push(bus, self.regs.pbr);
        }
        self.push(bus, (self.regs.pc >> 8) as u8);
        self.push(bus, self.regs.pc as u8);
        let pushed = if !self.regs.e {
            self.regs.p
        } else if software {
            self.regs.p | flags::BREAK | flags::MEMORY
        } else {
            (self.regs.p | flags::MEMORY) & !flags::BREAK
        };
        self.push(bus, pushed);
        self.regs.set_flag(flags::IRQ_DISABLE, true);
        self.regs.set_flag(flags::DECIMAL, false);
        self.regs.pbr = 0;
        let low = self.read_vector(bus, vector);
        self.poll(bus);
        let high = self.read_vector(bus, vector + 1);
        self.regs.pc = u16::from_le_bytes([low, high]);
        // The first instruction of the handler always runs before another
        // interrupt is taken.
        self.pending = 0;
    }
}
