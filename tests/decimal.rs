//! Bruce Clark's exhaustive decimal-mode test (every ADC and SBC combination
//! of operands and carry, checking A, N, V, Z and C), built for the 65816
//! (`cputype = 2`) by `scripts/fetch_tests.sh` with ca65. It runs the 8-bit
//! (emulation mode) forms of the instructions.

mod common;

use std::path::Path;

use m65c816::{Cpu, RamBus};

#[test]
fn clark_decimal_test_65816() {
    let image = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/testdata/amb5l_ca65/ca65/65816_decimal_test.bin"
    ));
    if !image.exists() {
        assert!(
            !common::require_data(),
            "{image:?} missing: run scripts/fetch_tests.sh (needs ca65)"
        );
        eprintln!("SKIPPED: {image:?} not found (run scripts/fetch_tests.sh; needs ca65)");
        return;
    }
    let bytes = std::fs::read(image).unwrap();
    let mut bus = RamBus::new();
    bus.memory[..bytes.len().min(0x10000)].copy_from_slice(&bytes[..bytes.len().min(0x10000)]);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x0400;
    loop {
        let pc = cpu.regs.pc;
        cpu.step(&mut bus);
        if cpu.regs.pc == pc {
            break; // `jmp *`: the test is done
        }
        assert!(cpu.cycles < 5_000_000_000, "test did not finish");
    }
    assert_eq!(
        bus.memory[0x0B], 0,
        "decimal result differs from Bruce Clark's model"
    );
    eprintln!("decimal test passed after {} cycles", cpu.cycles);
}
