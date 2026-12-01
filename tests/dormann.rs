//! Klaus Dormann's 6502 functional test (every documented NMOS 6502 instruction
//! and flag), run on the 65C816 in emulation mode, where it must behave as a
//! 6502/65C02. (Dormann's 65C02 extended-opcode test is not run: it covers the
//! `RMB`/`SMB`/`BBR`/`BBS` opcodes, which the 65C816 does not have.)

mod common;

use std::path::Path;

use m65c816::{Cpu, RamBus};

#[test]
fn dormann_functional_test_in_emulation_mode() {
    let image = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/6502_65C02_functional_tests/bin_files/6502_functional_test.bin"
    ));
    if !image.exists() {
        assert!(
            !common::require_data(),
            "{image:?} missing: run scripts/fetch_tests.sh"
        );
        eprintln!("SKIPPED: {image:?} not found (run scripts/fetch_tests.sh)");
        return;
    }
    // The success trap address, from 6502_functional_test.lst.
    const SUCCESS: u16 = 0x3469;
    let bytes = std::fs::read(image).unwrap();
    let mut bus = RamBus::new();
    bus.memory[..bytes.len()].copy_from_slice(&bytes);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x0400;
    loop {
        let pc = cpu.regs.pc;
        cpu.step(&mut bus);
        if cpu.regs.pc == pc {
            break; // a trap: a branch or jump to itself
        }
        assert!(cpu.cycles < 1_000_000_000, "test did not finish");
    }
    assert_eq!(
        cpu.regs.pc, SUCCESS,
        "stuck at {:#06x}; look this address up in 6502_functional_test.lst",
        cpu.regs.pc
    );
    eprintln!("functional test passed after {} cycles", cpu.cycles);
}

/// Dormann's interrupt test: it needs a "feedback register" at $BFFC, where the
/// program writes to raise and drop IRQ (bit 0) and NMI (bit 1) and then checks
/// that the CPU services them correctly. It is a 6502 program, so it runs in
/// emulation mode. The image is the 65C02 build (`D_clear = 1`: interrupts clear D,
/// as on the 65C816).
struct Feedback {
    ram: RamBus,
    feedback: u8,
    nmi_edge_seen: bool,
}

impl Feedback {
    const PORT: u32 = 0xBFFC;
    const IRQ_BIT: u8 = 0x01;
    const NMI_BIT: u8 = 0x02;
    /// Bit 7 is "diagnostic stop" for emulators: ignored.
    const FILTER: u8 = 0x7F;
}

impl m65c816::Bus for Feedback {
    fn read(&mut self, addr: u32) -> u8 {
        if addr == Self::PORT {
            self.feedback & Self::FILTER
        } else {
            self.ram.read(addr)
        }
    }

    fn write(&mut self, addr: u32, value: u8) {
        if addr == Self::PORT {
            let new = value & Self::FILTER;
            // NMI is edge-triggered: remember a 0 -> 1 transition.
            if new & Self::NMI_BIT != 0 && self.feedback & Self::NMI_BIT == 0 {
                self.nmi_edge_seen = true;
            }
            self.feedback = new;
        } else {
            self.ram.write(addr, value);
        }
    }

    fn irq_asserted(&mut self) -> bool {
        self.feedback & Self::IRQ_BIT != 0
    }

    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge_seen)
    }
}

#[test]
fn dormann_interrupt_test_in_emulation_mode() {
    let image = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/mre_interrupt/65C02_interrupt_test.bin"
    ));
    if !image.exists() {
        assert!(
            !common::require_data(),
            "{image:?} missing: run scripts/fetch_tests.sh"
        );
        eprintln!("SKIPPED: {image:?} not found (run scripts/fetch_tests.sh; needs ca65)");
        return;
    }
    // The success trap, from the 65C02 build's listing.
    const SUCCESS: u16 = 0x070C;
    let bytes = std::fs::read(image).unwrap();
    let mut bus = Feedback {
        ram: RamBus::new(),
        feedback: 0,
        nmi_edge_seen: false,
    };
    bus.ram.memory[..bytes.len()].copy_from_slice(&bytes);
    // The test's uninitialised data (zero page $0A-$0F, $0200-$0203) must start at zero.
    bus.ram.memory[0x0A..=0x0F].fill(0);
    bus.ram.memory[0x0200..=0x0203].fill(0);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x0400;
    loop {
        let pc = cpu.regs.pc;
        cpu.step(&mut bus);
        if cpu.regs.pc == pc {
            break;
        }
        assert!(cpu.cycles < 1_000_000_000, "test did not finish");
    }
    assert_eq!(cpu.regs.pc, SUCCESS, "stuck at {:#06x}", cpu.regs.pc);
    eprintln!("interrupt test passed after {} cycles", cpu.cycles);
}
