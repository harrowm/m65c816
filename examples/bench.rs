//! How fast is the core? Runs a small program that uses most addressing modes
//! (8-bit and 16-bit), branches, calls and a read-modify-write, for 200
//! million emulated cycles, and says how many times faster than a 1 MHz chip
//! that is.
//!
//! ```text
//! cargo run --release --example bench
//! ```
//!
//! Only the CPU is measured: the bus is plain RAM, so a real machine, which
//! must do its video, sound and timers on every cycle, will be slower.

use std::time::Instant;

use m65c816::{Bus, Cpu, RamBus};

const CYCLES: u64 = 200_000_000;

/// The program, at $0200: native mode, 16-bit accumulator, 8-bit index. It never stops.
const PROGRAM: &[u8] = &[
    0x18, 0xFB, // CLC / XCE: native mode
    0xC2, 0x20, // REP #$20: 16-bit accumulator
    0xA2, 0x00, // LDX #$00
    // loop:
    0xB5, 0x10, // LDA $10,X
    0x69, 0x01, 0x00, // ADC #$0001
    0x9D, 0x00, 0x03, // STA $0300,X
    0x51, 0x20, // EOR ($20),Y
    0xE6, 0x30, // INC $30
    0xE8, // INX
    0xD0, 0xF1, // BNE loop
    0x20, 0x27, 0x02, // JSR sub
    0x4C, 0x06, 0x02, // JMP loop
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // (padding up to sub at $0227)
    0x00, 0x00, 0x00, // sub:
    0x88, // DEY
    0x60, // RTS
];

/// A bus with real interrupt lines, so the polling cannot be optimised away.
struct Lines {
    ram: RamBus,
    irq: bool,
}

impl Bus for Lines {
    fn read(&mut self, addr: u32) -> u8 {
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.ram.write(addr, value)
    }
    fn irq_asserted(&mut self) -> bool {
        self.irq
    }
}

fn main() {
    // `--runs N` (default 3): the fastest run is reported, to leave out the noise of a
    // busy machine; one run with many repeats also makes a good target for a profiler.
    let args: Vec<String> = std::env::args().collect();
    let runs = args
        .iter()
        .position(|a| a == "--runs")
        .map_or(3, |i| args[i + 1].parse().unwrap());
    let mut best = f64::MAX;
    let mut instructions = 0;
    for _ in 0..runs {
        let mut bus = Lines {
            ram: RamBus::new(),
            irq: false,
        };
        bus.ram.memory[0x0200..0x0200 + PROGRAM.len()].copy_from_slice(PROGRAM);
        bus.ram.memory[0xFFFC] = 0x00;
        bus.ram.memory[0xFFFD] = 0x02;
        let mut cpu = Cpu::new();
        cpu.reset(&mut bus);
        let start = Instant::now();
        let mut steps = 0u64;
        while cpu.cycles < CYCLES {
            cpu.step(&mut bus);
            steps += 1;
        }
        let elapsed = start.elapsed().as_secs_f64();
        if elapsed < best {
            best = elapsed;
            instructions = steps;
        }
    }
    let rate = CYCLES as f64 / best / 1e6;
    let mips = instructions as f64 / best / 1e6;
    println!("{rate:.0} M cycles/s ({mips:.0} M instructions/s): {rate:.0}x a 1 MHz 65C816");
}
