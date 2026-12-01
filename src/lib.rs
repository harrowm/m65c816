#![doc = include_str!("../README.md")]
//!
//! A cycle-accurate 65C816 / 65C802 core.
//!
//! # How the core is built
//!
//! [`Cpu::step`] runs one whole instruction. Inside, the code performs the
//! same bus accesses, in the same order, as the real chip, *including the
//! internal cycles* in which the chip uses no bus. Every access goes through
//! [`Bus`], and each access is one clock cycle.
//!
//! * [`bus`]: the `Bus` trait the CPU uses to reach memory and devices
//! * [`registers`]: A, X, Y, S, D, DBR, PBR, PC, P and the emulation flag
//! * [`opcodes`]: the 256-entry table of instruction and addressing mode
//! * `addressing`: works out the operand address, cycle by cycle
//! * `instructions`: the ALU, loads, stores, shifts and transfers
//! * `control`: branches, jumps, calls, the stack, block moves and interrupts

#![cfg_attr(not(any(feature = "std", test)), no_std)]
#![forbid(unsafe_code)]

extern crate alloc;

use core::marker::PhantomData;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

mod addressing;
pub mod bus;
mod control;
pub mod disasm;
mod instructions;
pub mod model;
pub mod opcodes;
pub mod registers;
pub mod variant;

pub use bus::{Bus, RamBus};
pub use model::{AnyCpu, Model};
pub use registers::{Registers, flags};
pub use variant::{Variant, W65C802, W65C816};

use opcodes::{Mnemonic, Mode, OPCODES};

/// The interrupt vectors, all in bank 0.
pub mod vectors {
    pub const COP_NATIVE: u32 = 0xFFE4;
    pub const BRK_NATIVE: u32 = 0xFFE6;
    pub const ABORT_NATIVE: u32 = 0xFFE8;
    pub const NMI_NATIVE: u32 = 0xFFEA;
    pub const IRQ_NATIVE: u32 = 0xFFEE;
    pub const COP_EMULATION: u32 = 0xFFF4;
    pub const ABORT_EMULATION: u32 = 0xFFF8;
    pub const NMI_EMULATION: u32 = 0xFFFA;
    pub const RESET: u32 = 0xFFFC;
    /// IRQ and `BRK` share this vector in emulation mode.
    pub const IRQ_EMULATION: u32 = 0xFFFE;
}

/// A 65C816-family processor. The type parameter is the chip (see
/// [`Variant`]); it defaults to the W65C816S.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct Cpu<V: Variant = W65C816> {
    pub regs: Registers,
    /// Total clock cycles executed since this `Cpu` was created.
    pub cycles: u64,
    /// The I flag as the interrupt logic sees it when it next polls. It
    /// differs from the real flag right after `CLI`, `SEI`, `PLP`, `REP` and
    /// `SEP`: the poll comes before their last cycle.
    irq_disable_at_poll: bool,
    /// An NMI edge has been seen and not yet serviced.
    #[cfg_attr(feature = "serde", serde(default))]
    nmi_latch: bool,
    /// What the last interrupt poll found: bit 0 an NMI, bit 1 an IRQ.
    #[cfg_attr(feature = "serde", serde(default))]
    pending: u8,
    /// Set by `WAI`: the chip is waiting for an interrupt.
    #[cfg_attr(feature = "serde", serde(default))]
    waiting: bool,
    /// Set by `STP`: the clock is stopped until reset.
    #[cfg_attr(feature = "serde", serde(default))]
    stopped: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    interrupt_taken: bool,
    #[cfg_attr(feature = "serde", serde(skip))]
    variant: PhantomData<V>,
}

impl Cpu<W65C816> {
    /// A W65C816S that has just been powered on. For another chip use
    /// `Cpu::<W65C802>::default()`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl<V: Variant> Default for Cpu<V> {
    fn default() -> Self {
        Self::power_on()
    }
}

impl<V: Variant> Cpu<V> {
    /// Which chip this is.
    pub fn model(&self) -> Model {
        V::MODEL
    }

    fn power_on() -> Self {
        Cpu {
            regs: Registers {
                s: 0x01FF,
                p: flags::MEMORY | flags::INDEX | flags::IRQ_DISABLE,
                e: true,
                ..Registers::default()
            },
            cycles: 0,
            irq_disable_at_poll: true,
            nmi_latch: false,
            pending: 0,
            waiting: false,
            stopped: false,
            interrupt_taken: false,
            variant: PhantomData,
        }
    }

    /// The 7-cycle reset sequence: like an interrupt, but nothing is written
    /// (the stack pointer drops by 3 and the pushes are done as reads). The
    /// chip comes up in emulation mode with 8-bit registers.
    pub fn reset(&mut self, bus: &mut impl Bus) {
        self.stopped = false;
        self.waiting = false;
        let r = &mut self.regs;
        r.e = true;
        r.p |= flags::MEMORY | flags::INDEX | flags::IRQ_DISABLE;
        r.p &= !flags::DECIMAL;
        r.x &= 0xFF;
        r.y &= 0xFF;
        r.s = 0x0100 | (r.s & 0xFF);
        r.d = 0;
        r.dbr = 0;
        r.pbr = 0;
        // RDY has no effect while the chip is being reset.
        let pc = self.regs.pc24();
        self.cycles += 2;
        bus.idle(pc & V::ADDRESS_MASK);
        bus.idle(pc & V::ADDRESS_MASK);
        for _ in 0..3 {
            self.cycles += 1;
            let s = u32::from(self.regs.s);
            bus.read(s & V::ADDRESS_MASK);
            self.regs.s = 0x0100 | (self.regs.s.wrapping_sub(1) & 0xFF);
        }
        self.irq_disable_at_poll = true;
        self.nmi_latch = false;
        self.pending = 0;
        self.cycles += 2;
        let low = bus.read_vector(vectors::RESET & V::ADDRESS_MASK);
        let high = bus.read_vector((vectors::RESET + 1) & V::ADDRESS_MASK);
        self.regs.pc = u16::from_le_bytes([low, high]);
    }

    /// Run one instruction, or one interrupt-entry sequence if an interrupt
    /// is pending. Returns how many cycles it took.
    ///
    /// A block move (`MVN`, `MVP`) moves one byte per call and leaves PC on
    /// the instruction until the count runs out, as the chip does, so an
    /// interrupt can arrive between bytes.
    pub fn step(&mut self, bus: &mut impl Bus) -> u64 {
        let start = self.cycles;
        self.interrupt_taken = false;
        // In emulation mode the stack is always in page 1. (A machine that
        // pokes S directly cannot break that.)
        if self.regs.e {
            self.regs.s = 0x0100 | (self.regs.s & 0xFF);
        }
        if self.stopped {
            self.idle(bus, self.regs.pc24());
        } else if self.waiting {
            self.step_while_waiting(bus);
        } else {
            let pending = core::mem::take(&mut self.pending);
            let (nmi, irq) = (pending & 1 != 0, pending & 2 != 0);
            if nmi {
                self.nmi_latch = false;
                self.take_interrupt(bus, vectors::NMI_EMULATION, vectors::NMI_NATIVE);
            } else if irq && !self.irq_disable_at_poll {
                self.take_interrupt(bus, vectors::IRQ_EMULATION, vectors::IRQ_NATIVE);
            } else {
                self.execute_next_instruction(bus);
            }
        }
        self.cycles - start
    }

    /// Was the last [`Cpu::step`] an interrupt being taken, not an instruction?
    pub fn took_interrupt(&self) -> bool {
        self.interrupt_taken
    }

    /// Is the chip waiting for an interrupt (after `WAI`)?
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Is the clock stopped (after `STP`)? Only reset restarts it.
    pub fn is_stopped(&self) -> bool {
        self.stopped
    }

    fn take_interrupt(&mut self, bus: &mut impl Bus, emulation_vector: u32, native_vector: u32) {
        self.interrupt_taken = true;
        let vector = if self.regs.e {
            emulation_vector
        } else {
            native_vector
        };
        self.interrupt_sequence(bus, vector, false);
        self.irq_disable_at_poll = true;
    }

    /// One cycle after `WAI`. An NMI wakes the chip and is taken. An IRQ
    /// wakes it too: it is taken if interrupts are enabled; if they are
    /// masked the chip carries on with the next instruction.
    fn step_while_waiting(&mut self, bus: &mut impl Bus) {
        if bus.take_nmi_edge() {
            self.nmi_latch = true;
        }
        let irq = bus.irq_asserted();
        if self.nmi_latch {
            self.nmi_latch = false;
            self.waiting = false;
            self.take_interrupt(bus, vectors::NMI_EMULATION, vectors::NMI_NATIVE);
        } else if irq {
            self.waiting = false;
            if self.regs.flag(flags::IRQ_DISABLE) {
                self.execute_next_instruction(bus);
            } else {
                self.take_interrupt(bus, vectors::IRQ_EMULATION, vectors::IRQ_NATIVE);
            }
        } else {
            self.idle(bus, self.regs.pc24());
        }
    }

    fn execute_next_instruction(&mut self, bus: &mut impl Bus) {
        let opcode = self.fetch_opcode(bus);
        let (mnemonic, mode) = OPCODES[opcode as usize];
        // These change I after the poll, so the poll saw the old value.
        let changes_i_late = matches!(
            mnemonic,
            Mnemonic::CLI | Mnemonic::SEI | Mnemonic::PLP | Mnemonic::REP | Mnemonic::SEP
        );
        let irq_disable_before = self.regs.flag(flags::IRQ_DISABLE);

        self.execute(bus, mnemonic, mode);

        self.irq_disable_at_poll = if changes_i_late {
            irq_disable_before
        } else {
            self.regs.flag(flags::IRQ_DISABLE)
        };
    }

    fn execute(&mut self, bus: &mut impl Bus, mnemonic: Mnemonic, mode: Mode) {
        use Mnemonic::*;
        match mnemonic {
            BPL | BMI | BVC | BVS | BCC | BCS | BNE | BEQ | BRA => self.branch(bus, mnemonic),
            BRL => self.branch_long(bus),
            JMP | JML => self.jump(bus, mnemonic, mode),
            JSR | JSL => self.call(bus, mnemonic, mode),
            RTS => self.rts(bus),
            RTL => self.rtl(bus),
            RTI => self.rti(bus),
            BRK | COP => self.software_interrupt(bus, mnemonic),
            MVN | MVP => self.block_move(bus, mnemonic),
            WAI | STP => self.wait_or_stop(bus, mnemonic),
            WDM => {
                // The second byte is not read: an internal cycle at its address.
                self.poll(bus);
                let addr = self.regs.pc24();
                self.regs.pc = self.regs.pc.wrapping_add(1);
                self.idle(bus, addr);
            }
            PHA | PHX | PHY | PHP | PHB | PHD | PHK | PLA | PLX | PLY | PLP | PLB | PLD | PEA
            | PEI | PER => self.stack_op(bus, mnemonic, mode),
            REP | SEP => self.set_reset_p(bus, mnemonic),
            ADC | AND | BIT | CMP | CPX | CPY | EOR | LDA | LDX | LDY | ORA | SBC => {
                self.read_op(bus, mnemonic, mode)
            }
            STA | STX | STY | STZ => self.write_op(bus, mnemonic, mode),
            ASL | LSR | ROL | ROR | INC | DEC | TSB | TRB if mode != Mode::Accumulator => {
                self.modify_op(bus, mnemonic, mode)
            }
            _ => self.register_op(bus, mnemonic),
        }
    }

    // ---- Bus helpers: each one is exactly one clock cycle -----------------

    /// While RDY is low, spend clock cycles waiting. (The 65C816 waits before
    /// writes as well as reads.)
    fn wait_while_not_ready(&mut self, bus: &mut impl Bus, addr: u32, write: bool) {
        while !bus.rdy() {
            self.cycles += 1;
            bus.stalled(addr & V::ADDRESS_MASK, write);
        }
    }

    fn read(&mut self, bus: &mut impl Bus, addr: u32) -> u8 {
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        bus.read(addr & V::ADDRESS_MASK)
    }

    fn read_locked(&mut self, bus: &mut impl Bus, addr: u32) -> u8 {
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        bus.read_locked(addr & V::ADDRESS_MASK)
    }

    fn read_vector(&mut self, bus: &mut impl Bus, addr: u32) -> u8 {
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        bus.read_vector(addr & V::ADDRESS_MASK)
    }

    fn write(&mut self, bus: &mut impl Bus, addr: u32, value: u8) {
        self.wait_while_not_ready(bus, addr, true);
        self.cycles += 1;
        bus.write(addr & V::ADDRESS_MASK, value);
    }

    fn write_locked(&mut self, bus: &mut impl Bus, addr: u32, value: u8) {
        self.wait_while_not_ready(bus, addr, true);
        self.cycles += 1;
        bus.write_locked(addr & V::ADDRESS_MASK, value);
    }

    /// A cycle that does not use the bus.
    fn idle(&mut self, bus: &mut impl Bus, addr: u32) {
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        bus.idle(addr & V::ADDRESS_MASK);
    }

    /// An internal cycle at the address of the next instruction byte.
    fn idle_pc(&mut self, bus: &mut impl Bus) {
        self.idle(bus, self.regs.pc24());
    }

    fn idle_write_locked(&mut self, bus: &mut impl Bus, addr: u32, value: u8) {
        self.wait_while_not_ready(bus, addr, true);
        self.cycles += 1;
        bus.idle_write_locked(addr & V::ADDRESS_MASK, value);
    }

    /// The address of the last operand byte read (PC - 1, within the bank).
    fn operand_addr(&self) -> u32 {
        u32::from(self.regs.pbr) << 16 | u32::from(self.regs.pc.wrapping_sub(1))
    }

    /// An internal cycle after an operand byte: the address pins still show
    /// that byte (PC - 1). SingleStep data shows this for direct, indexed
    /// and stack-relative modes.
    fn idle_operand(&mut self, bus: &mut impl Bus) {
        self.idle(bus, self.operand_addr());
    }

    /// The read cycle that fetches an opcode: `SYNC` is high.
    fn fetch_opcode(&mut self, bus: &mut impl Bus) -> u8 {
        let addr = self.regs.pc24();
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        self.regs.pc = self.regs.pc.wrapping_add(1);
        bus.read_opcode(addr & V::ADDRESS_MASK)
    }

    /// Read the byte at PBR:PC and advance PC (operand bytes). PC does not
    /// carry into the bank.
    fn fetch(&mut self, bus: &mut impl Bus) -> u8 {
        let addr = self.regs.pc24();
        self.wait_while_not_ready(bus, addr, false);
        self.cycles += 1;
        self.regs.pc = self.regs.pc.wrapping_add(1);
        bus.read_program(addr & V::ADDRESS_MASK)
    }

    // ---- Interrupt polling --------------------------------------------------

    /// Poll the interrupt lines, as the chip does before the last cycle of
    /// every instruction: a line raised during that cycle waits for the next
    /// instruction. An NMI edge is remembered until it is serviced; IRQ is a
    /// level.
    fn poll(&mut self, bus: &mut impl Bus) {
        if bus.take_nmi_edge() {
            self.nmi_latch = true;
        }
        self.pending = u8::from(self.nmi_latch) | u8::from(bus.irq_asserted()) << 1;
    }

    /// Would an interrupt be taken after this instruction (given what the last
    /// poll found)?
    fn interrupt_pending(&self) -> bool {
        self.pending & 1 != 0 || (self.pending & 2 != 0 && !self.regs.flag(flags::IRQ_DISABLE))
    }

    fn fetch_last(&mut self, bus: &mut impl Bus) -> u8 {
        self.poll(bus);
        self.fetch(bus)
    }

    fn idle_last(&mut self, bus: &mut impl Bus, addr: u32) {
        self.poll(bus);
        self.idle(bus, addr);
    }

    /// The last cycle of a two-cycle implied instruction: an internal cycle,
    /// except that when an interrupt is going to be taken it is a read of
    /// the next opcode byte (the one the interrupt will throw away). This is
    /// what ares does, from bsnes's tests; not verified on a chip here.
    fn idle_irq(&mut self, bus: &mut impl Bus) {
        self.poll(bus);
        if self.interrupt_pending() {
            let addr = self.regs.pc24();
            self.wait_while_not_ready(bus, addr, false);
            self.cycles += 1;
            bus.read_program(addr & V::ADDRESS_MASK);
        } else {
            self.idle_pc(bus);
        }
    }
}
