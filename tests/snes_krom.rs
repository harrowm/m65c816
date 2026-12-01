//! krom's (Peter Lemon's) SNES CPU tests, https://github.com/PeterLemon/SNES/tree/master/CPUTest/CPU:
//! one prebuilt ROM per instruction group (ADC, AND, ASL, ... TRN), each running
//! many checks of the result and the processor status and printing "Pass" or
//! "Fail" for each on screen. We run each ROM on the tiny SNES host in
//! `common/snes.rs`, which keeps the text written to VRAM, until the ROM
//! reaches its final `jmp *`, then look for "Fail".
//!
//! No licence is stated for these ROMs: `scripts/fetch_tests.sh` fetches them,
//! and they are never committed.

mod common;

use std::path::Path;

use common::snes::Snes;
use m65c816::{Cpu, Ricoh5A22};

const DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/testdata/krom-snes/CPUTest/CPU"
);

/// What running one ROM came to.
enum Outcome {
    /// Reached the final `jmp *` with no "FAIL" on screen.
    Passed(u64),
    /// Printed "FAIL" (the ROM then loops forever, reprinting it), or never finished.
    Failed(String),
}

/// Run one ROM. Each check prints "PASS" or "FAIL" at the same place on screen; a
/// failing ROM loops printing "FAIL", and a passing one ends in `jmp *`.
fn run_rom(path: &Path) -> Outcome {
    let mut bus = Snes::new(std::fs::read(path).unwrap());
    let mut cpu = Cpu::<Ricoh5A22>::default();
    cpu.reset(&mut bus);
    let mut steps = 0u64;
    let mut resets = 0;
    loop {
        let pc = cpu.regs.pc;
        let cycles = cpu.step(&mut bus);
        bus.advance(cycles);
        if cpu.regs.pc == pc && cycles == 3 {
            break;
        }
        steps += 1;
        // A ROM's `stp` test asks for a reset (WRAM keeps its contents across it).
        if cpu.is_stopped() && resets == 0 {
            resets += 1;
            cpu.reset(&mut bus);
            continue;
        }
        if cpu.is_stopped()
            || cpu.cycles > 200_000_000
            || (steps % 100_000 == 0 && bus.vram_text().contains("FAIL"))
        {
            let why = if cpu.is_stopped() {
                "stopped by STP"
            } else {
                "stuck"
            };
            return Outcome::Failed(format!(
                "{why} at {:02x}:{:04x} after {} cycles. Screen:\n{}",
                cpu.regs.pbr,
                cpu.regs.pc,
                cpu.cycles,
                bus.screen()
            ));
        }
    }
    if bus.vram_text().contains("FAIL") {
        return Outcome::Failed("FAIL on screen".into());
    }
    Outcome::Passed(cpu.cycles)
}

#[test]
fn krom_snes_cpu_tests() {
    let dir = Path::new(DIR);
    if !dir.exists() {
        assert!(
            !common::require_data(),
            "{dir:?} missing: run scripts/fetch_tests.sh"
        );
        eprintln!("SKIPPED: {dir:?} not found (run scripts/fetch_tests.sh)");
        return;
    }
    let mut roms: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|group| {
            let group = group.ok()?.path();
            std::fs::read_dir(&group)
                .ok()?
                .filter_map(|f| f.ok())
                .map(|f| f.path())
                .find(|p| p.extension().is_some_and(|e| e == "sfc"))
        })
        .collect();
    roms.sort();
    assert!(!roms.is_empty(), "no .sfc files under {dir:?}");
    let mut failed = Vec::new();
    for rom in &roms {
        let name = rom.file_stem().unwrap().to_string_lossy().into_owned();
        match run_rom(rom) {
            Outcome::Passed(cycles) => println!("{name:<10} passed ({cycles} cycles)"),
            Outcome::Failed(why) => {
                println!("{name:<10} FAILED: {why}");
                failed.push(name);
            }
        }
    }
    println!("{} ROMs, {} failed", roms.len(), failed.len());
    assert!(failed.is_empty(), "failing ROMs: {failed:?}");
}
