# m65c816: plan

> **Status:** M0 to M6 are done except the gilyon ROM harness; M7 is the README (done) and a
> first machine (not started). See CLAUDE.md for the current state and README.md for the
> list of unsettled points. The text below is the plan as written; where it disagrees with
> the code (for example: interrupt entry does not clear DBR, and the `Bus` gained
> `idle_write_locked`), the code and README are right.

A cycle-accurate WDC 65C816 (and 65C802) core in Rust, the sequel to `m6502`. This
document scopes the work. It is a proposal: the items under "Decisions for the owner"
were the ones CLAUDE.md says to ask about first; see section 9 for what was decided. Nothing here has been built.

## 1. What I read, and what I did not

Read in full or in part:
- `~/m6502`: CLAUDE.md, README headings, `lib.rs`, `variant.rs`, `bus.rs`, `control.rs`,
  `model.rs`, `Cargo.toml`, `scripts/fetch_tests.sh`, `tests/single_step.rs`, `examples/bench.rs`.
  `~/atom-rs`: CLAUDE.md and Cargo.toml (to see how a machine consumes the crate: `Bus` impl,
  `Cpu::step`, `Registers`, `disasm`, serde snapshots).
- W65C816S datasheet (WDC, 14 June 2004 copy from chipdb.org): contents and section 8
  "Caveats" (pp. 56-60). **Not yet read:** the operation tables (Tables 6-5 and 6-7,
  pp. 36-50), which hold the per-instruction cycle sequences, the addressing-mode pages
  (pp. 20-27) and the AC timing. Reading those is the first task of phase 0.
- The SingleStepTests/65816 README and sample files (`cb`, `db`, `54`, `00`, native).
- ares's `wdc65816` core: file list, `power`, `interrupt`, `instruction` dispatch and the
  `idleIRQ` comment.

Not read, only identified from search results (treat as leads): bsnes/higan history, Thomas
Harte's CLK 65816, Mesen2, the SNES dev wiki timing page, PeterLemon/SNES tests,
`gilyon/snes-tests`, the Apple IIGS and Foenix/Commander X16 machine emulators.

## 2. Design principles carried over from m6502

- `no_std` (+alloc), `#![forbid(unsafe_code)]`, optional `serde`, MIT OR Apache-2.0.
- Each `Bus` read/write is exactly one clock; the machine ticks its devices inside it.
- `Cpu::step` runs one instruction (or one interrupt entry) and returns the cycles used.
- Chip choice by sealed `Variant` marker type, `Cpu<V>`, plus a run-time `Model`/`AnyCpu`.
- Interrupts are polled once per instruction just before the last bus cycle, and the
  result is acted on when the instruction ends.
- Dummy cycles are real bus cycles. A new instruction path must end with a `*_last` cycle so
  an "every opcode polls" sweep test can enforce it.
- Test against external data first, then fill gaps with hand-written tests; coverage floor in
  CI; bench example; README short with a runnable example and an honest list of what is
  unsettled.

## 3. Facts about the chip that shape the design

From the datasheet caveats and the SingleStep README:

- **State:** A is 16-bit (low half "A", high half "B"; XBA swaps; `C` is both). X, Y, S, D
  (direct page) are 16-bit. DBR and PBR are 8-bit. PC is 16-bit; the program counter does
  **not** carry into the bank, so PBR:PC wraps within a bank. P is 8-bit plus the hidden
  emulation flag E (swapped with carry by `XCE`).
- **Width switching:** M (bit 5) sets accumulator/memory width and X (bit 4) sets index width in
  native mode. In emulation mode they read as 1 (bit 4 is B on the stack). Going native to
  emulation sets M, X, S high = $01 and clears the X/Y high bytes. A, B and the low byte of
  S, X, Y survive (datasheet 8.10). Setting X = 1 via `SEP` or `PLP` clears the high bytes of X and Y.
- **Instruction count:** 256 opcodes, none undefined (`WDM` $42 is a 2-byte NOP, `COP` has a
  signature byte). No BBR/BBS/RMB/SMB. `STP` and `WAI` as on the 65C02.
- **Bus signals** (SingleStep records all of them per cycle): VDA, VPA, VPB, RWB, E, M, X,
  MLB. MLB is low during the read and write halves of read-modify-write instructions (the
  datasheet's table says "during Read, Modify and Write"). VPB is low during vector pulls.
- **Internal cycles:** many cycles use no bus (VDA = VPA = 0, address invalid). SingleStep
  records the address and a `null` value for these, and for the last cycle of `WAI`/`STP`
  records a `null` address too.
- **Direct page:** if DL != 0 there is an extra cycle. In emulation mode with DL == 0, direct
  indexing wraps in the page and `(d),y` and `(d,x)` wrap there; otherwise they carry into
  the 64K bank 0. `PEI` and `[d]`/`[d],y` have their own cross-page rules (datasheet 8.2).
- **Stack:** in emulation mode S is confined to page 1, except `JSL`, `JSR (a,x)`, `PEA`,
  `PEI`, `PER`, `PHD`, `PLD` and `RTL`, which may leave it (datasheet 8.1; to be settled
  against the data). In native mode S is 16 bits in bank 0 and wraps there.
- **Indexing:** `a,x`/`a,y`/`(d),y` add into the full 24-bit address (carry goes into the
  bank, wrapping at $FFFFFF). The extra "page-cross" cycle is **always** taken for stores,
  RMW and when X = 0 (16-bit index), otherwise only on a page cross.
- **Decimal mode:** N, V, Z valid; the 65816 does not spend an extra cycle (65C02 does).
  Bruce Clark's test has `cputype = 2` for the 65816.
- **Interrupts and vectors:**

  | | emulation ($00:) | native ($00:) |
  |---|---|---|
  | COP | FFF4 | FFE4 |
  | BRK | FFFE | FFE6 |
  | ABORT | FFF8 | FFE8 |
  | NMI | FFFA | FFEA |
  | RESET | FFFC | (always emulation) |
  | IRQ | FFFE | FFEE |

  Native entry is 8 cycles and pushes PBR first; emulation entry is 7 cycles and does not
  push PBR. Entry clears D, sets I, loads PBR = 0 (and in emulation also DBR = 0 per datasheet 8.11.2; **verify**: it
  contradicts ares/SNES practice, which leaves DBR alone). Priority RESET > ABORT > NMI > IRQ.
- **Block moves:** `MVN`/`MVP` move one byte per 7 cycles and re-fetch the opcode each
  iteration, with C counting down from the length minus one; DBR becomes the destination bank.
  The data restricts them to 200 tests each and at most 1000 bytes.
- **ares quirk to follow if the data confirms it:** when an IRQ is pending at the end of a
  two-cycle implied opcode (`CLC`, `INX`, `TAX`, `XCE`, `NOP`...), the internal cycle becomes a
  read of PC (no PC increment). It is the 6502's dummy read made visible only when the
  interrupt will be taken.

## 4. Proposed architecture

```
Cargo.toml  README.md  CLAUDE.md  plan.md  coverage-floors.txt  rustfmt.toml
src/lib.rs          Cpu<V>, step, reset, power-on state, interrupt sequencing
src/bus.rs          Bus trait + RamBus (16 MiB flat RAM for tests; behind a feature or boxed)
src/registers.rs    Registers { a, x, y, s, d, dbr, pbr, pc, p, e }, flags
src/variant.rs      sealed Variant: W65C816, W65C802
src/model.rs        Model, AnyCpu (mirrors m6502's)
src/opcodes.rs      256-entry table: mnemonic, addressing mode, operand-size rule (M, X, or fixed)
src/addressing.rs   operand address by mode, cycle by cycle, with the width rules
src/instructions.rs ALU, shifts, loads/stores, transfers, flag ops, decimal
src/control.rs      branches, JMP/JML/JSR/JSL/RTS/RTL/RTI, stack ops, BRK/COP, interrupts, MVN/MVP, WAI/STP
src/disasm.rs       disassembler that needs M/X to size immediates (see 4.3)
tests/ examples/bench.rs scripts/{fetch_tests,check_coverage,profile,make_badge}.sh
```

### 4.1 Bus

A 24-bit address bus is the main departure from m6502:

```rust
pub trait Bus {
    fn read(&mut self, addr: u32) -> u8;
    fn write(&mut self, addr: u32, value: u8);
    /// A cycle with no valid bus access (VDA = VPA = 0). Must advance time.
    fn idle(&mut self, addr: u32) {}   // default: does nothing (see decision D3)
    fn irq_asserted(&mut self) -> bool { false }
    fn take_nmi_edge(&mut self) -> bool { false }
    fn read_opcode(&mut self, addr: u32) -> u8 { self.read(addr) }   // SYNC
    fn rdy(&mut self) -> bool { true }
    fn stalled(&mut self, addr: u32, write: bool) { ... }
    // optional, default no-op: abort (see D5)
}
```

The machines that matter use more than the address: the Apple IIGS's FPI picks slow or fast
speed from the access kind, and a SNES decides the speed of a cycle from the address and
whether it is a data or program (VDA/VPA) access. Hence D2: how much of VDA/VPA/VPB/MLB the
Bus sees. My recommendation is small defaulted methods rather than one big status
parameter, so a plain machine pays for nothing, as with `read_opcode` in m6502:
`read_opcode` (VPA+VDA, SYNC), `read_program` (VPA, operand bytes), `read_vector` (VPB),
`read`/`write` (VDA, and an `rmw` hint for MLB), and `idle`. All default to `read`.

### 4.2 CPU core

- One `Cpu<V>` with `regs: Registers`, `cycles: u64`, interrupt latches (`nmi_latch`,
  `pending`, `irq_disable_at_poll`), `waiting` (WAI), `stopped` (STP), and a `V` marker.
- Width as a runtime test on `regs.p` rather than four generated tables like ares's macro
  scheme. Rust gives two cheap options: a `const generic` `<const M16: bool, const X16: bool>`
  on the instruction function (four monomorphisations, no branches in the hot path, but 4x
  code) or a plain `if`. Start with the plain `if`, measure with `examples/bench.rs`, and move
  to the const generic only if profiling says so.
- The effective address is built as a `u32` with explicit bank/offset helpers (`bank_wrap`,
  `page_wrap`, `dp_addr`) so each wrap rule from section 3 has one named home.
- 16-bit data accesses are two bus cycles low-then-high; for RMW the order is
  read-low, read-high, modify, write-high, write-low (opposite of the 6502's pair). The data
  will confirm this.
- `step` polls interrupts like m6502: a `*_last` helper on the final bus cycle. New wrinkles:
  `REP`/`SEP`/`PLP` change I late (like `CLI`/`SEI`/`PLP` on the 6502); `WAI` waits and a masked
  IRQ just resumes; `STP` locks until reset; `MVN`/`MVP` poll per iteration; `RTI` and `BRK`/`COP`
  have their own rules. The `$FFxx` read at the end of a native vs emulation entry is where
  most of the bugs will be.
- `MVN`/`MVP`: `step` runs **one byte** (7 cycles) and rewinds PC while C != $FFFF, so an
  interrupt can land mid-block as on hardware. The SingleStep harness loops `step` until PC
  moves on. This is decision D6.

### 4.3 Things the m6502 design cannot do

- The disassembler cannot know an immediate's size without the M/X state. API: `disassemble(bytes, m, x)`,
  plus a tracker for REP/SEP that debuggers can use.
- Snapshots: `Registers` and `Cpu` derive serde; E, the hidden flag, is part of the state.
- `Registers` public fields: keep them plain (A as u16, `b()`/`a()` helpers), since a machine's
  debugger sets them directly.

### 4.4 65C802

Same core and opcode table as the 65C816; only the pins differ. Decision (verify with the
65C802 datasheet): the bank byte is not output, so the variant masks addresses to 16 bits
before they reach the `Bus`, and offers no ABORT/VPB-like extras. `Model::Wdc65C816`/`Wdc65C802`
already exist in `m6502::Model`; once this crate ships, m6502's panic text points here.

## 5. Test plan

| Layer | Source | Checks | Notes |
|---|---|---|---|
| 1 | SingleStepTests/65816 (MIT), `v1/*.e.json`, `*.n.json` | registers, memory, every bus cycle and the VDA/VPA/VPB/RWB/E/M/X/MLB pins | 512 files, 20k per opcode except MVN/MVP; **2.7 GB**; sparse-clone only `v1`. `null` values and addresses for internal cycles. |
| 2 | Bruce Clark decimal test, `cputype = 2` | decimal ADC/SBC | the ca65 source is already in `~/m6502/testdata/amb5l_ca65`; `ca65` is installed |
| 3 | `gilyon/snes-tests` cputest (MIT) | instruction semantics, generated `tests.txt` with in/out register and memory | needs a tiny LoROM harness with a fake register dump; the format is in `make_cpu_tests.py` |
| 4 | Hand-written interrupt tests | polling, NMI hijack, entry cycles, WAI/STP, vectors, native vs emulation, RDY | SingleStep has none of these; written from the datasheet and ares |
| 5 | "every opcode polls" sweep | each of the 256 opcodes polls exactly once, before its last bus cycle | ported from m6502's sweep |
| 6 | Machine-level (later) | a CPU-only SNES harness, or a Foenix/IIGS-like flat machine running real code | see section 7 |

Open problem: SingleStep's README does not say how the data was generated (hardware,
an emulator, or a netlist), so "the data is the oracle" may carry the generator's own
errors. m6502's README handles this by listing disagreements between sources and what we
follow; do the same. Cross-check the data against ares's core on whatever disagrees.

Also noted: the data assumes a flat 16 MiB of RAM and one address space, so no test checks
bank-boundary behaviour of a machine's map, and no test covers reset, IRQ, NMI, ABORT, RDY,
WAI wake-up or STP. All of those fall under layer 4.

## 6. Milestones

**M0: read and decide (no code).**
Read datasheet pp. 20-27 and 32-50 (modes and cycle tables), compare with ares's
`instructions-*.cpp` (ISC licence; read, do not copy: it is C++ and licence-compatible, but the
owner's rule is to design from reading). D1-D8 are decided in section 9; revisit them. Write `CLAUDE.md`
design section.

**M1: scaffold.**
`cargo init --lib`, license files, `rustfmt.toml`, CI workflow, `fetch_tests.sh` (sparse
`65816/v1`), `check_coverage.sh`, `no_std` thumbv7em check, a 16 MiB `RamBus`, the
SingleStep harness (loads JSON, runs, compares the cycles including pins) with `OPCODE=xx`
and `MODE=e|n` filters. At this point every test fails, which is the baseline.

**M2: registers, table and the 8-bit subset.**
Opcode table; emulation mode first, because it is closest to 65C02: loads, stores, ALU,
shifts, branches, jumps, stack. Run all `*.e.json`. Expect ~120 opcodes to pass.

**M3: native mode and 16-bit widths.**
M/X switching, 16-bit data, `REP/SEP/XCE/XBA`, `PHD/PLD/PHB/PLB/PHK`, `PEA/PEI/PER`, long
and stack-relative modes, `JSL/RTL/JML`, `TCD/TDC/TCS/TSC`, bank and page wrap rules. Run
all `*.n.json` except MVN/MVP/BRK/COP/RTI/WAI/STP.

**M4: control and interrupts.**
`MVN/MVP`, `BRK/COP/RTI` for both modes, `WAI/STP`, reset sequence, the poll helpers, IRQ/NMI entry,
NMI hijack, the I-flag delay, RDY handling (stalls on writes too), then the polling sweep.

**M5: variants, models and pins.** `W65C802` masking, `Model`/`AnyCpu`, the `Bus` pin methods,
ABORT (if D5 says yes), disassembler, serde, `step` doc examples.

**M6: validation beyond the data.** Clark decimal, gilyon ROMs, hand interrupt tests,
coverage floor to 95, `bench` and `profile.sh`.

**M7: README and a first consumer.** Short README with a runnable example, the "what is
unsettled and what we chose" list, a speed number. Then a first machine (see section 7). Do
not publish to crates.io until the owner asks.

## 7. Machines that use the chip (for validation and for a demo)

Candidates (not yet researched beyond a search result; check before relying on them):
- **SNES** (5A22 = 65C816 with the PPU and DMA outside the CPU): the largest user base and
  the best-documented timing (the SNES dev wiki timing page; ares/bsnes source). The
  speed of a cycle depends on the address and the access kind.
- **Apple IIGS** (65C816 at 2.8 MHz with the FPI/Mega II slowing it to 1 MHz): heavy;
  tells us what `Bus` needs for speed switching.
- **SuperCPU (C64 accelerator), Foenix C256/F256, Commander X16 (65C816 option),
  Acorn Communicator**: smaller flat machines, easier first demos than a whole SNES.
- **atom-rs / a future Electron/BBC emulator**: nothing here yet, but a 65C816 second processor
  or an "Atom with a 65C816" is a possible stretch goal. m6502 stays the CPU for those.

My suggestion for the first demo: a CPU-only harness that runs `gilyon/snes-tests` ROMs, then
a small flat 65C816 machine (F256-like). A full SNES is a different project.

## 8. Risks

1. **Wrap rules at bank, page and direct-page edges** are the most likely source of
   data mismatches. Mitigation: one helper per rule, each with a doc comment citing the
   datasheet section or the data case that proved it.
2. **Unverified interrupt timing.** The data has no interrupt cases; the 6502 rules are
   a starting point, not a proof. Document each rule as "datasheet", "ares", or "guess".
3. **Data provenance** (above).
4. **Data size.** 2.7 GB; `cargo test` must stay usable (m6502 runs ~17.9M cases). Run the
   suite in release-optimised test profile, and allow `PERCENT=` or `OPCODE=` subsets.
5. **MX output is invalid in the cycle after REP/SEP/PLP**: the data records some value; check
   what, and whether the harness must be lenient.
6. **Performance.** More state and wider ops than the 6502; target is the same order of
   magnitude (hundreds of M cycles/s). Measure only with a heads-up; the owner's Mac is
   often busy.

## 9. Decisions

The owner answered D1 and left the rest to me ("i dont know .. please decode and
document"). Each item says what the question means, what I chose and why. They are
defaults, cheap to change before M1, and each should be revisited if the owner disagrees.

**D1. Crate and repo name: `m65c816` (lower case). Decided by the owner.**
The directory was renamed to `~/m65c816` too; the crate, repo and docs say `m65c816`. m6502's
panic text says `m65c816`; update it when this ships.

**D2. Stand alone, or depend on `m6502` for the `Bus` trait? Chosen: stand alone.**
Meaning: sharing the trait would let one machine drive both CPUs through one interface.
But this chip's bus differs (24-bit address, idle cycles, extra pins), so the shared part
would be a single method pair, and a dependency would tie the two crates' release cycles.
A machine that wants both writes a small adapter.

**D2b. How much of the chip's bus signals does the `Bus` see? Chosen: small defaulted methods.**
Meaning: the chip has pins (VDA, VPA, VPB, MLB) saying what kind of access a cycle is. Some
machines need them (the SNES and Apple IIGS pick the cycle's speed from it); most do not.
So `read_opcode`, `read_program`, `read_vector`, and `idle` exist, all defaulting to
`read` or doing nothing, and a plain machine implements only `read` and `write`. The same
trick m6502 used for `read_opcode`. MLB is a hint on RMW accesses, added only if a machine
needs it.

**D3. What does the default `idle` do? Chosen: nothing.**
Meaning: on an idle cycle the chip's address is not valid and nothing is read. m6502's
equivalent does a dummy read, which could hit a device. The default here is a no-op, and the
docs say a machine that ticks its devices in `read`/`write` **must** override `idle` to tick
too, or its timing drifts.

**D4. Design note before code? Chosen: this plan is the note.**
M0 adds a design section to `CLAUDE.md` rather than a separate `docs/design.md`. Add the
file if the owner wants a review gate.

**D5. ABORT input (virtual memory support)? Chosen: leave it out of 0.1.**
Meaning: a pin that cancels the running instruction so an OS can fix a page fault. No known
machine uses it. The README will say it is not implemented, and the `Bus` has no abort
method until needed.

**D6. Block moves (`MVN`/`MVP`): one byte per `step`, or the whole move? Chosen: one byte per `step`.**
Meaning: a move of up to 64 KiB is 7 cycles a byte; running it whole would delay an
interrupt by up to ~450,000 cycles, while the real chip takes the interrupt between bytes.
The SingleStep harness loops `step` until PC moves on, so the tests are unaffected.
Cost: a caller who counts instructions sees one per byte.

**D7. Test data and licences. Chosen: fetch, never commit.**
SingleStepTests/65816 (MIT), `gilyon/snes-tests` (MIT) and ares (ISC) are used as test
data or reading material and kept out of the repo, as in m6502.

**D8. Scope for the first session. Chosen: M0 to M2, then stop for review.**
That is reading the cycle tables, the scaffold with a failing harness, and emulation mode.
Nothing is committed, pushed or published until asked.
