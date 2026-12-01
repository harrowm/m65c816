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
