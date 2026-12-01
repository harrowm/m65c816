//! The 12 interrupt scenarios from MesenCE's `tools/snes-irq-scenarios/scenarios.cpp`
//! (github.com/bgyss/MesenCE, pull request 12), rewritten for this crate, with the same
//! set-up, expected values and sources: the WDC W65C816S datasheet (the interrupt
//! sequence, `WAI`, `MVN`/`MVP`) and ares' `interrupt()`. The SingleStepTests data never
//! takes an interrupt, so these are what checks the entry sequence.
//!
//! | # | Scenario | Modes |
//! |---|----------|-------|
//! | 1 | IRQ entry | native, emulation |
//! | 2 | NMI entry with I = 1 | native, emulation |
//! | 3 | IRQ masked by I | native, emulation |
//! | 4 | `WAI` with I = 1 | native, emulation |
//! | 5 | `WAI` with I = 0 | native, emulation |
//! | 6 | `MVN` is interruptible | native |
//! | 7 | `BRK` in emulation mode pushes B = 1 | emulation |
//!
//! (7 scenarios, 12 runs.) Where this crate's design differs, the difference is noted
//! next to the check: here an interrupt entry is a separate `step`, where MesenCE's
//! `Exec` runs the instruction and the entry together.

use m65c816::{Bus, Cpu, RamBus, flags, vectors};

const NATIVE_IRQ: u16 = 0x9000;
const NATIVE_NMI: u16 = 0x9100;
const NATIVE_BRK: u16 = 0x9200;
const EMU_IRQ_BRK: u16 = 0x9300;
const EMU_NMI: u16 = 0x9400;
const PROG: u32 = 0x008000;

const NOP: u8 = 0xEA;
const WAI: u8 = 0xCB;
const RTI: u8 = 0x40;
const MVN: u8 = 0x54;
const BRK: u8 = 0x00;
const LDA_IMM: u8 = 0xA9;

/// Flat RAM, the interrupt lines, and a record of the vector reads.
struct Machine {
    ram: RamBus,
    irq: bool,
    nmi_edge: bool,
    vector_reads: Vec<u32>,
}

impl Bus for Machine {
    fn read(&mut self, addr: u32) -> u8 {
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.ram.write(addr, value)
    }
    fn read_vector(&mut self, addr: u32) -> u8 {
        self.vector_reads.push(addr);
        self.ram.read(addr)
    }
    fn irq_asserted(&mut self) -> bool {
        self.irq
    }
    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }
}

impl Machine {
    fn peek(&self, addr: u32) -> u8 {
        self.ram.memory[(addr & 0xFF_FFFF) as usize]
    }
    fn load(&mut self, addr: u32, bytes: &[u8]) {
        self.ram.memory[addr as usize..addr as usize + bytes.len()].copy_from_slice(bytes);
    }
}

/// MesenCE's `Reset(emulation, ps)`: native mode has S = $1FFF, emulation mode S = $01FF with
/// M and X set; PC = $008000; the vectors point at the handlers.
fn reset(emulation: bool, ps: u8) -> (Cpu, Machine) {
    let mut bus = Machine {
        ram: RamBus::new(),
        irq: false,
        nmi_edge: false,
        vector_reads: Vec::new(),
    };
    for (vector, handler) in [
        (vectors::IRQ_NATIVE, NATIVE_IRQ),
        (vectors::NMI_NATIVE, NATIVE_NMI),
        (vectors::BRK_NATIVE, NATIVE_BRK),
        (vectors::IRQ_EMULATION, EMU_IRQ_BRK),
        (vectors::NMI_EMULATION, EMU_NMI),
    ] {
        bus.load(vector, &handler.to_le_bytes());
    }
    let mut cpu = Cpu::new();
    cpu.regs.pc = PROG as u16;
    cpu.regs.pbr = (PROG >> 16) as u8;
    cpu.regs.e = emulation;
    cpu.regs.s = if emulation { 0x01FF } else { 0x1FFF };
    cpu.regs.p = if emulation { ps | 0x30 } else { ps };
    (cpu, bus)
}

/// Run steps until `done`, at most 32 of them.
fn run_until(cpu: &mut Cpu, bus: &mut Machine, done: impl Fn(&Cpu) -> bool) {
    for _ in 0..32 {
        if done(cpu) {
            return;
        }
        cpu.step(bus);
    }
    panic!(
        "did not get there: pc {:02x}:{:04x}",
        cpu.regs.pbr, cpu.regs.pc
    );
}

/// MesenCE's `CheckEntry` and `CheckVectorReads`, for the interrupt that follows a NOP at
/// `PROG`: 2 + 7 cycles in emulation mode, 2 + 8 native; PC, I and D; PBR (native), PC and
/// P pushed (in emulation mode with B = 0 for IRQ and NMI); S; and the two vector reads.
fn check_entry(cpu: &Cpu, bus: &Machine, cycles: u64, vector: u32, handler: u16, p_before: u8) {
    let emulation = cpu.regs.e;
    assert_eq!(
        cycles,
        2 + if emulation { 7 } else { 8 },
        "NOP plus the interrupt sequence"
    );
    assert_eq!(
        (cpu.regs.pbr, cpu.regs.pc),
        (0, handler),
        "PBR is 0, PC is the vector's"
    );
    assert!(
        cpu.regs.flag(flags::IRQ_DISABLE) && !cpu.regs.flag(flags::DECIMAL),
        "I = 1, D = 0"
    );
    let sp_before: u16 = if emulation { 0x01FF } else { 0x1FFF };
    let mut sp = sp_before;
    if !emulation {
        assert_eq!(
            bus.peek(u32::from(sp)),
            (PROG >> 16) as u8,
            "PBR pushed first"
        );
        sp -= 1;
    }
    let pushed_pc =
        u16::from(bus.peek(u32::from(sp))) << 8 | u16::from(bus.peek(u32::from(sp - 1)));
    assert_eq!(
        pushed_pc,
        PROG as u16 + 1,
        "the address of the next instruction"
    );
    let expected_p = if emulation {
        (p_before | 0x20) & !0x10
    } else {
        p_before
    };
    assert_eq!(
        bus.peek(u32::from(sp - 2)),
        expected_p,
        "P pushed (B = 0 in emulation mode)"
    );
    let expected_s = if emulation {
        0x0100 | u16::from((sp_before as u8).wrapping_sub(3))
    } else {
        sp_before - 4
    };
    assert_eq!(cpu.regs.s, expected_s);
    assert_eq!(
        &bus.vector_reads[bus.vector_reads.len() - 2..],
        &[vector, vector + 1],
        "the vector reads"
    );
}

#[test]
fn scenario_1_irq_entry() {
    for emulation in [false, true] {
        let (vector, handler) = if emulation {
            (vectors::IRQ_EMULATION, EMU_IRQ_BRK)
        } else {
            (vectors::IRQ_NATIVE, NATIVE_IRQ)
        };
        let ps = flags::DECIMAL | flags::CARRY;
        let (mut cpu, mut bus) = reset(emulation, ps);
        bus.load(PROG, &[NOP, NOP]);
        bus.irq = true;
        let p_before = cpu.regs.p;
        let cycles = cpu.step(&mut bus) + cpu.step(&mut bus); // the NOP, then the entry
        check_entry(&cpu, &bus, cycles, vector, handler, p_before);
        assert!(cpu.took_interrupt());
    }
}

#[test]
fn scenario_2_nmi_entry_with_i_set() {
    for emulation in [false, true] {
        let (vector, handler) = if emulation {
            (vectors::NMI_EMULATION, EMU_NMI)
        } else {
            (vectors::NMI_NATIVE, NATIVE_NMI)
        };
        let (mut cpu, mut bus) = reset(emulation, flags::IRQ_DISABLE);
        bus.load(PROG, &[NOP, NOP]);
        bus.nmi_edge = true;
        let p_before = cpu.regs.p;
        let cycles = cpu.step(&mut bus) + cpu.step(&mut bus);
        check_entry(&cpu, &bus, cycles, vector, handler, p_before);
    }
}

#[test]
fn scenario_3_irq_masked_by_i() {
    for emulation in [false, true] {
        let (mut cpu, mut bus) = reset(emulation, flags::IRQ_DISABLE);
        bus.load(PROG, &[NOP, NOP]);
        bus.irq = true;
        cpu.step(&mut bus);
        cpu.step(&mut bus);
        assert_eq!(
            (cpu.regs.pbr, cpu.regs.pc),
            (0, PROG as u16 + 2),
            "both NOPs ran"
        );
        assert!(!cpu.took_interrupt());
    }
}

#[test]
fn scenario_4_wai_with_i_set_resumes_without_the_interrupt_sequence() {
    for emulation in [false, true] {
        // 8-bit A for LDA #$42.
        let (mut cpu, mut bus) = reset(emulation, flags::IRQ_DISABLE | flags::MEMORY);
        bus.load(PROG, &[WAI, LDA_IMM, 0x42, NOP]);
        let s = cpu.regs.s;
        cpu.step(&mut bus); // WAI
        for _ in 0..4 {
            cpu.step(&mut bus); // waiting
            assert!(cpu.is_waiting());
        }
        bus.irq = true;
        run_until(&mut cpu, &mut bus, |c| !c.is_waiting());
        bus.irq = false;
        // Here the step that wakes the chip also runs the next instruction.
        run_until(&mut cpu, &mut bus, |c| c.regs.pc == PROG as u16 + 3);
        assert_eq!(cpu.regs.a as u8, 0x42, "the LDA after WAI ran");
        assert_eq!(cpu.regs.s, s, "nothing was pushed");
        assert!(!cpu.took_interrupt());
    }
}

#[test]
fn scenario_5_wai_with_i_clear_takes_the_irq_with_the_address_after_wai_pushed() {
    for emulation in [false, true] {
        let handler = if emulation { EMU_IRQ_BRK } else { NATIVE_IRQ };
        let (mut cpu, mut bus) = reset(emulation, 0);
        bus.load(PROG, &[WAI, NOP]);
        cpu.step(&mut bus); // WAI
        cpu.step(&mut bus);
        bus.irq = true;
        run_until(&mut cpu, &mut bus, |c| c.regs.pc == handler);
        assert!(cpu.took_interrupt());
        let mut sp: u16 = if emulation { 0x01FF } else { 0x1FFF };
        if !emulation {
            sp -= 1; // PBR is pushed first
        }
        let pushed_pc =
            u16::from(bus.peek(u32::from(sp))) << 8 | u16::from(bus.peek(u32::from(sp - 1)));
        assert_eq!(pushed_pc, PROG as u16 + 1, "the instruction after WAI");
    }
}

#[test]
fn scenario_6_mvn_is_interruptible() {
    let (mut cpu, mut bus) = reset(false, 0); // 16-bit index registers
    cpu.regs.a = 3; // move 4 bytes
    cpu.regs.x = 0x2000;
    cpu.regs.y = 0x3000;
    bus.load(PROG, &[MVN, 0x00, 0x00, NOP]);
    bus.load(u32::from(NATIVE_IRQ), &[RTI]);
    bus.load(0x2000, &[0x11, 0x22, 0x33, 0x44]);
    bus.irq = true;
    cpu.step(&mut bus); // one byte moved; the poll sees the IRQ
    cpu.step(&mut bus); // the interrupt
    assert_eq!(
        cpu.regs.pc, NATIVE_IRQ,
        "the IRQ is taken after the first byte"
    );
    let pushed_pc = u16::from(bus.peek(0x1FFE)) << 8 | u16::from(bus.peek(0x1FFD));
    assert_eq!(pushed_pc, PROG as u16, "the MVN's own address is pushed");
    bus.irq = false;
    run_until(&mut cpu, &mut bus, |c| {
        c.regs.pc == PROG as u16 + 3 && c.regs.pbr == 0
    });
    for i in 0..4u32 {
        assert_eq!(bus.peek(0x3000 + i), 0x11 * (i as u8 + 1), "byte {i} moved");
    }
    assert_eq!(cpu.regs.a, 0xFFFF);
}

#[test]
fn scenario_7_brk_in_emulation_mode_pushes_b_set() {
    let (mut cpu, mut bus) = reset(true, 0);
    bus.load(PROG, &[BRK, 0x00]);
    cpu.step(&mut bus);
    assert_ne!(
        bus.peek(0x01FD) & 0x10,
        0,
        "B (bit 4) is set in the pushed P"
    );
    assert_eq!(cpu.regs.pc, EMU_IRQ_BRK);
}
