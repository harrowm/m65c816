# m65c816

[![CI](https://github.com/harrowm/m65c816/actions/workflows/ci.yml/badge.svg)](https://github.com/harrowm/m65c816/actions/workflows/ci.yml)
![tests](https://raw.githubusercontent.com/harrowm/m65c816/main/badges/tests.svg)
![coverage](https://raw.githubusercontent.com/harrowm/m65c816/main/badges/coverage.svg)
[![crates.io](https://img.shields.io/crates/v/m65c816.svg)](https://crates.io/crates/m65c816)
[![docs.rs](https://docs.rs/m65c816/badge.svg)](https://docs.rs/m65c816)

A cycle-accurate WDC 65C816 and 65C802 core for emulators, in Rust. The sequel to
[`m6502`](https://github.com/harrowm/m6502).

* **Every bus access, in order.** The core makes the same reads and writes as the real
  chip, including the internal cycles in which the chip uses no bus. Each access is one
  clock, so your machine can advance its video, timers and sound inside `Bus::read`,
  `Bus::write` and `Bus::idle` and stay in step with the processor.
* **Tested against the SingleStepTests 65816 suite**: 5.08 million cases covering all
  256 opcodes in emulation and native mode, checking registers, memory, every cycle's
  address and value, and the VDA, VPA, VPB, RWB and MLB pins. Also Bruce Clark's decimal
  test, the 12 interrupt scenario runs from MesenCE's checklist (`tests/interrupt_scenarios.rs`), Klaus Dormann's 6502 functional and interrupt tests (in emulation mode), krom's (Peter Lemon's) 23 SNES CPU test ROMs (including `WAI`, `STP` and `BRK`), the `gilyon/snes-tests` `cputest` ROM (4,900 tests of every opcode and addressing mode,
  run on a tiny SNES host), and hand-written tests for reset, IRQ, NMI, `BRK`, `WAI`, `STP`, `RDY`, block
  moves and interrupts, and the 65C802.
* **`no_std`**, no `unsafe`, no required dependencies. Optional `serde` saves and restores
  a CPU.
* **Fast**: about 700 million cycles a second on an Apple M-series Mac (CPU only; see
  `examples/bench.rs`).

## Install

```sh
cargo add m65c816
```

## A first program

```rust
use m65c816::{Cpu, RamBus};

let mut bus = RamBus::new(); // 16 MiB of RAM and nothing else

// CLC / XCE (native mode) / REP #$20 (16-bit A) / LDA #$1234 / STA $10
let program = [0x18, 0xFB, 0xC2, 0x20, 0xA9, 0x34, 0x12, 0x85, 0x10];
bus.memory[0x0200..0x0200 + program.len()].copy_from_slice(&program);
bus.memory[0xFFFC] = 0x00; // the reset vector points at $0200
bus.memory[0xFFFD] = 0x02;

let mut cpu = Cpu::new();
cpu.reset(&mut bus);
for _ in 0..5 {
    cpu.step(&mut bus); // one instruction
}

assert_eq!(bus.memory[0x10], 0x34);
assert_eq!(bus.memory[0x11], 0x12);
assert_eq!(cpu.regs.pc, 0x0209);
assert_eq!(cpu.cycles, 7 + 2 + 2 + 3 + 3 + 4); // reset, then each instruction
```

`step` runs one instruction (or one interrupt entry) and returns its cycle count.

## Your machine is the bus

Implement `Bus`: `read` and `write` are required. The chip has pins that say what kind of
cycle it is doing (VDA, VPA, VPB, MLB); they arrive as `read_opcode` (SYNC), `read_program`
(operand bytes), `read_vector`, `read_locked`/`write_locked` (read-modify-write) and
`idle`, all of which default to `read`, `write` or nothing. A machine that ticks its
devices in `read` and `write` **must override `idle`** (and `idle_write_locked`) to tick as
well, or its timing drifts. Addresses are 24-bit.

Interrupts: `irq_asserted` (a level) and `take_nmi_edge` (an edge; clear it when read) are
polled once per instruction, just before its last cycle, as the chip does. `rdy` and
`stalled` model the RDY pin: the 65C816 waits on write cycles as well as reads.

## Choosing the chip

`Cpu<W65C816>` (the default, `Cpu::new()`) is the W65C816S of the Super Nintendo and the
Apple IIGS. `Cpu<W65C802>` is the same core with 16 address pins: addresses are masked to
16 bits before they reach the bus. `AnyCpu::new(Model::Wdc65C802)` chooses at run time.

## Block moves

`MVN` and `MVP` move one byte (7 cycles) per `step` and leave PC on the instruction until
the count in C runs out, so an interrupt can arrive between bytes, as on the chip.

## What is unsettled, and what we chose

The SingleStep data has no interrupt, reset, `RDY`, `WAI` or `STP` cases, so those follow
the WDC datasheet and the ares core, and are marked as such here.

* **ABORT** is not implemented (no known machine uses it).
* **NMI hijacking** of a `BRK` or IRQ in progress is not modelled. An NMI edge that
  arrives during an entry is kept and taken after the handler's first instruction.
* **Interrupt entry** does not clear DBR in emulation mode, though datasheet section 8.11
  says it does; the SingleStep data (`BRK`, both modes) agrees with leaving it.
* **A pending interrupt turns the last cycle of an implied instruction** (`NOP`, `INX`,
  `TAX`, `CLC`, `XCE`...) into a read of the next opcode byte, from ares. Unverified here.
* **Branch polling**: the poll is before the last cycle, in every case (ares). The 6502
  polls earlier for a taken branch within a page; not verified on this chip.
* **`WAI`**: the chip wakes on an interrupt cycle; a masked IRQ resumes the next
  instruction. After `WAI` and `STP` the SingleStep data shows a final cycle with an
  unknown address; we do an idle cycle there.
* **`MX` output** (the M and X pins) and the emulation-flag pin are not exposed on the bus.
  MLB on internal cycles is only exposed for the emulation-mode read-modify-write write
  (`idle_write_locked`).
* The 65C802's differences beyond the address pins (no ABORT, no VPB, ...) are not
  modelled.
* **`(dp,X)` in emulation mode with DL not zero**: the `cputest` ROM (and ares) say the
  pointer's high byte is read one byte above the low byte *within the page*: with
  D=$011A, X=$EE and `lda ($F7,X)` the low byte is read at $02FF and the high byte at $0200.
  The SingleStep data has it at $0300. We follow the ROM, and `tests/single_step.rs` skips
  the data's cases where the two differ (the pointer's low byte at an address ending in $FF):
  264 of the 80,000 emulation-mode `(dp,X)` cases. MesenCE's test harness found the same
  divergence and excludes the same 264.
* **`WDM`**: the SingleStep data has an internal cycle for the second byte; ares and MesenCE
  fetch it as an operand byte. We follow the data. It changes only which cycle kind a slow
  memory sees.
* **`WAI` wake-up latency**: ares spends one more internal cycle between the interrupt line
  and the interrupt entry (or the next instruction); we do not. Nothing in the data or the
  datasheet fixes it.
* The SingleStep README does not say how its data was made. It disagrees with the
  datasheet in one place (the DBR point above) and with the ROM in the one above; where we
  found no disagreement we followed the data.

## Features

`std` (default; without it the crate is `no_std` and needs `alloc`) and `serde`.

## Testing

```sh
./scripts/fetch_tests.sh                       # ~3 GB into ./testdata (git-ignored)
REQUIRE_TEST_DATA=1 cargo test --release --all-features
cargo clippy --all-targets --all-features -- -D warnings
cargo build --no-default-features --target thumbv7em-none-eabi   # no_std check
cargo llvm-cov --all-features --no-report && ./scripts/check_coverage.sh   # needs cargo-llvm-cov
```

The SNES ROMs run on a tiny SNES host in `tests/common/snes.rs` (LoROM, WRAM, a vblank flag and NMI, and the text the ROM writes to VRAM). It models the open-bus bits of `$4210`, which the krom ROMs depend on (`bit $4210` sets V).

`OPCODE=a9 MODE=n LIMIT=200 VERBOSE=1 cargo test --release --test single_step -- --nocapture`
runs part of the SingleStep suite. The decimal test needs `ca65` (`brew install cc65`).

## Licence

MIT OR Apache-2.0.
