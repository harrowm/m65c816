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

use m65c816::{Bus, Cpu};

const DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/snes-tests/cputest");

struct Snes {
    rom: Vec<u8>,
    wram: Vec<u8>,
    /// What RDNMI (`$4210`) returns next; it flips on every read so the ROM's
    /// wait for vblank always ends.
    vblank: bool,
    vram_address: u16,
    vram: Vec<u8>,
}

impl Snes {
    /// Is `addr` in WRAM, and where?
    fn wram_index(addr: u32) -> Option<usize> {
        let (bank, offset) = ((addr >> 16) as u8, (addr & 0xFFFF) as usize);
        match bank {
            0x7E | 0x7F => Some(usize::from(bank - 0x7E) << 16 | offset),
            0x00..=0x3F | 0x80..=0xBF if offset < 0x2000 => Some(offset),
            _ => None,
        }
    }

    fn rom_index(&self, addr: u32) -> Option<usize> {
        let (bank, offset) = ((addr >> 16) as usize, (addr & 0xFFFF) as usize);
        let in_rom = matches!(bank, 0x00..=0x3F | 0x80..=0xBF | 0x40..=0x6F | 0xC0..=0xFF)
            && offset >= 0x8000;
        in_rom.then(|| ((bank & 0x3F) * 0x8000 + (offset - 0x8000)) % self.rom.len())
    }

    /// The zero-terminated string written to VRAM word address `address`.
    fn text_at(&self, address: usize) -> String {
        self.vram[address..]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| char::from(b))
            .collect()
    }
}

impl Bus for Snes {
    fn read(&mut self, addr: u32) -> u8 {
        if let Some(i) = Self::wram_index(addr) {
            return self.wram[i];
        }
        if let Some(i) = self.rom_index(addr) {
            return self.rom[i];
        }
        if addr & 0xFFFF == 0x4210 {
            self.vblank = !self.vblank;
            return if self.vblank { 0x82 } else { 0x02 };
        }
        0
    }

    fn write(&mut self, addr: u32, value: u8) {
        if let Some(i) = Self::wram_index(addr) {
            self.wram[i] = value;
            return;
        }
        match addr & 0xFFFF {
            0x2116 => self.vram_address = self.vram_address & 0xFF00 | u16::from(value),
            0x2117 => self.vram_address = self.vram_address & 0x00FF | u16::from(value) << 8,
            0x2118 => self.vram[usize::from(self.vram_address)] = value,
            // VMAIN is set to increment after the high byte.
            0x2119 => self.vram_address = self.vram_address.wrapping_add(1),
            _ => {}
        }
    }
}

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
    let mut bus = Snes {
        rom: std::fs::read(rom_path).unwrap(),
        wram: vec![0; 1 << 17],
        vblank: false,
        vram_address: 0,
        vram: vec![0; 1 << 16],
    };
    let mut cpu = Cpu::new();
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
