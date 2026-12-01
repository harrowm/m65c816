//! Saving and restoring a CPU with serde (the `serde` feature). A restored CPU must carry on
//! exactly as the original: registers, cycle count, and the hidden interrupt state (the NMI
//! latch, what the last poll found, `WAI` and `STP`).

#![cfg(feature = "serde")]

use m65c816::{Bus, Cpu, RamBus, Registers, W65C802, W65C816};

/// RAM and an IRQ line that tests can raise.
struct Machine {
    ram: RamBus,
    irq: bool,
    nmi_edge: bool,
}

impl Bus for Machine {
    fn read(&mut self, addr: u32) -> u8 {
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.ram.write(addr, value)
    }
    fn irq_asserted(&mut self) -> bool {
        self.irq
    }
    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }
}

fn machine(program: &[u8]) -> Machine {
    let mut m = Machine {
        ram: RamBus::new(),
        irq: false,
        nmi_edge: false,
    };
    m.ram.memory[0x0200..0x0200 + program.len()].copy_from_slice(program);
    // Reset to $0200; IRQ and NMI handlers (both modes) at $0300 and $0400, each an RTI.
    for (vector, target) in [
        (0xFFFC, 0x0200),
        (0xFFFE, 0x0300),
        (0xFFEE, 0x0300),
        (0xFFFA, 0x0400),
        (0xFFEA, 0x0400),
    ] {
        m.ram.memory[vector] = target as u8;
        m.ram.memory[vector + 1] = (target >> 8) as u8;
    }
    m.ram.memory[0x0300] = 0x40;
    m.ram.memory[0x0400] = 0x40;
    m
}

fn round_trip<V: m65c816::Variant>(cpu: &Cpu<V>) -> Cpu<V> {
    serde_json::from_str(&serde_json::to_string(cpu).unwrap()).unwrap()
}

#[test]
fn registers_round_trip() {
    let regs = Registers {
        a: 0x1234,
        x: 0x5678,
        y: 0x9ABC,
        s: 0x01F0,
        d: 0x2000,
        dbr: 0x7E,
        pbr: 0x12,
        pc: 0xC0DE,
        p: 0xA5,
        e: false,
    };
    let json = serde_json::to_string(&regs).unwrap();
    assert_eq!(serde_json::from_str::<Registers>(&json).unwrap(), regs);
}

#[test]
fn a_restored_cpu_carries_on_exactly_as_the_original() {
    // CLC, XCE (native), REP #$30, then a loop that counts X and stores it.
    let program = [
        0x18, 0xFB, 0xC2, 0x30, 0xA2, 0x00, 0x00, 0xE8, 0x8E, 0x00, 0x10, 0x80, 0xFA,
    ];
    let mut bus = machine(&program);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    for _ in 0..40 {
        cpu.step(&mut bus);
    }
    let mut copy = round_trip(&cpu);
    assert_eq!(copy.regs, cpu.regs);
    assert_eq!(copy.cycles, cpu.cycles);
    let mut bus2 = machine(&program);
    bus2.ram.memory.copy_from_slice(&bus.ram.memory[..]);
    for _ in 0..500 {
        assert_eq!(cpu.step(&mut bus), copy.step(&mut bus2));
        assert_eq!(cpu.regs, copy.regs);
    }
    assert_eq!(
        bus.ram.memory[0x1000..0x1002],
        bus2.ram.memory[0x1000..0x1002]
    );
}

#[test]
fn the_hidden_interrupt_state_survives() {
    // CLI, NOP, NOP: with the IRQ line high the poll in the first NOP leaves an IRQ pending.
    let mut bus = machine(&[0x58, 0xEA, 0xEA, 0xEA]);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    cpu.step(&mut bus); // CLI
    bus.irq = true;
    cpu.step(&mut bus); // NOP: the poll sees the IRQ; it is taken at the next step
    let mut copy = round_trip(&cpu);
    let mut bus2 = machine(&[0x58, 0xEA, 0xEA, 0xEA]);
    bus2.irq = true;
    assert_eq!(copy.step(&mut bus2), 7);
    assert!(copy.took_interrupt());
    assert_eq!(copy.regs.pc, 0x0300);
}

#[test]
fn an_nmi_latch_survives() {
    let mut bus = machine(&[0xEA, 0xEA]);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    bus.nmi_edge = true;
    cpu.step(&mut bus); // the poll latches the edge
    let mut copy = round_trip(&cpu);
    let mut bus2 = machine(&[0xEA, 0xEA]);
    copy.step(&mut bus2);
    assert!(copy.took_interrupt());
    assert_eq!(copy.regs.pc, 0x0400);
}

#[test]
fn wai_and_stp_survive() {
    let mut bus = machine(&[0xCB, 0xEA]);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    cpu.step(&mut bus);
    assert!(round_trip(&cpu).is_waiting());

    let mut bus = machine(&[0xDB]);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    cpu.step(&mut bus);
    assert!(round_trip(&cpu).is_stopped());
}

#[test]
fn the_65c802_round_trips_too() {
    let mut bus = machine(&[0xEA]);
    let mut cpu = Cpu::<W65C802>::default();
    cpu.reset(&mut bus);
    cpu.step(&mut bus);
    let copy = round_trip(&cpu);
    assert_eq!(copy.regs, cpu.regs);
    let _: Cpu<W65C816> = Cpu::new();
}
