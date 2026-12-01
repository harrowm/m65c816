//! Runs `gilyon/snes-tests` `cputest`: a Super Nintendo ROM that tests every
//! 65C816 opcode in every addressing mode (4,900 tests, with the wrapping
//! behaviour of each mode, in emulation and native mode). It does not test
//! timing or interrupts.
//!
//! The host is a tiny SNES: LoROM, 128 KiB of WRAM, a `$4210` that reports
//! vblank, and just enough of the PPU to catch the text the ROM writes to
//! VRAM (the word at `$0032` says "Success" or "Failed", and the register
//! dump follows). `scripts/fetch_tests.sh` builds the ROM with ca65.

mod common;

use std::path::Path;

use common::snes::Snes;
use m65c816::{Cpu, Ricoh5A22};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/snes-tests/cputest");

/// The description of test `number` from the generated `tests-full.txt`.
fn describe(number: u16) -> String {
    let text = std::fs::read_to_string(Path::new(DIR).join("tests-full.txt")).unwrap_or_default();
    let header = format!("Test {number:04x}:");
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&header));
    let mut out: Vec<&str> = lines.next().into_iter().collect();
    out.extend(lines.take_while(|l| l.starts_with(' ')));
    out.join("\n")
}

#[test]
fn snes_cputest_rom() {
    let rom_path = Path::new(DIR).join("cputest-full.sfc");
    if !rom_path.exists() {
        assert!(
            !common::require_data(),
            "{rom_path:?} missing: run scripts/fetch_tests.sh (needs ca65 and python3)"
        );
        eprintln!("SKIPPED: {rom_path:?} not found (run scripts/fetch_tests.sh; needs ca65)");
        return;
    }
    let mut bus = Snes::new(std::fs::read(rom_path).unwrap());
    let mut cpu = Cpu::<Ricoh5A22>::default();
    cpu.reset(&mut bus);
    loop {
        let pc = cpu.regs.pc;
        let cycles = cpu.step(&mut bus);
        // The ROM ends in `jmp *` (3 cycles; a block move also leaves PC where
        // it was, but takes 7), or runs into an `stp` after a stray jump.
        if (cpu.regs.pc == pc && cycles == 3) || cpu.is_stopped() {
            break;
        }
        if cpu.cycles > 4_000_000_000 {
            let n = u16::from_le_bytes([bus.wram[0x10], bus.wram[0x11]]);
            panic!(
                "the ROM did not finish: pc {:02x}:{:04x}, test {n:04X}\n{}",
                cpu.regs.pbr,
                cpu.regs.pc,
                describe(n)
            );
        }
    }
    let verdict = bus.text_at(0x32);
    // test_num is the first zero-page variable after the 16 reserved bytes.
    let test_num = u16::from_le_bytes([bus.wram[0x10], bus.wram[0x11]]);
    if verdict != "Success" {
        let dump: Vec<String> = [0xA1, 0xC1, 0xE1, 0x101, 0x121, 0x141, 0x161]
            .iter()
            .map(|&a| bus.text_at(a))
            .collect();
        panic!(
            "cputest says {verdict:?} at test {test_num:04X} (pc {:#06x}, stopped {})\n{}\nreported: {}",
            cpu.regs.pc,
            cpu.is_stopped(),
            describe(test_num),
            dump.join(" | ")
        );
    }
    eprintln!("cputest passed all tests ({} cycles)", cpu.cycles);
}
