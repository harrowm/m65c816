# m65c816: notes for Claude

Cycle-accurate WDC 65C816 (and 65C802) CPU core in Rust, `no_std` (+alloc), no `unsafe`,
optional `serde`, MIT OR Apache-2.0. The sequel to `~/m6502` (harrowm/m6502), whose
`Model::Wdc65C816`/`Wdc65C802` say "use the m65c816 crate". Crate and repo name: `m65c816`
(lower case, the owner's choice). **Built; on GitHub (harrowm/m65c816), released as v0.2.0 and published on crates.io (m65c816 0.2.0).** CI commits `badges/*.svg` to main, so `git pull --rebase` before pushing. See `plan.md` for the plan and the
decisions (section 9) and `README.md` for what is unsettled.

## Design

- `Cpu<V: Variant = W65C816>`; sealed `Variant`s `W65C816`, `W65C802` (masks
  addresses to 16 bits via `ADDRESS_MASK`) and `Ricoh5A22`; `Model`/`AnyCpu` for run-time choice.
- `Bus` (24-bit `u32` address): `read`/`write` required; `read_opcode` (SYNC), `read_program`
  (VPA), `read_vector` (VDA+VPB), `read_locked`/`write_locked` (MLB), `idle`,
  `idle_write_locked` (emulation-mode RMW write cycle), `irq_asserted`, `take_nmi_edge`, `rdy`,
  `stalled`. Each call is one clock. Default `idle` does nothing: machines that tick in
  `read`/`write` must override it.
- `Cpu::step` runs one instruction or interrupt entry. `MVN`/`MVP` run one byte per step and
  rewind PC. The poll (`poll()`) happens before each instruction's last bus cycle; a new
  instruction path must call it exactly once (tests/interrupts.rs `every_opcode_polls_once`).
- Speed: `src/dispatch.rs` is GENERATED (scripts/gen_dispatch.py, from the table in opcodes.rs): a
  256-arm match whose arms call `#[inline(always)]` handlers with literal mnemonic/mode, so the
  compiler specialises each opcode (1.65x over the old runtime match). Tried and rejected:
  branchless `m8()`/`x8()` (slower), fat LTO (no change).
- Layout: `lib.rs` (cpu, cycle helpers, step, reset), `addressing.rs` (`Ea` = where an operand
  is; `operand`, `load`, `store`, `modify`), `instructions.rs` (ALU, read/write/modify ops,
  register ops), `control.rs` (stack, branches, jumps, calls, RTI, block move, WAI/STP,
  interrupts), `opcodes.rs` (table), `disasm.rs` (needs M/X to size immediates).
- Quirks the SingleStepTests data taught us: in emulation mode S's high byte is forced to 1 at
  the start of every instruction; interrupt entry does NOT clear DBR (datasheet says it does);
  idle cycles after an operand byte show the operand's address (PC-1, within the bank:
  `idle_operand`), after the opcode show PC; `(d),y`/`a,x` page-fix cycle shows the address
  with the old high byte; `(sr),y`'s second idle shows the last pointer byte; JSL's idle
  shows the previous push address; `WDM` is an idle cycle, not an operand read; the
  `(dp,X)` pointer in emulation mode with DL != 0: the WDC chip reads the high byte at the next
  address (Clark section 5.11, and the SingleStep data: no skips); the Ricoh 5A22 wraps it within
  the page (`Ea::PageWrap`, `Variant::DP_X_INDIRECT_PAGE_WRAP`; the cputest ROM, ares and MesenCE
  need it). That this is a chip difference is our INFERENCE. `Cpu<Ricoh5A22>` is used for the
  SNES ROM tests and skips 264 data cases in `tests/single_step.rs` (`known_disagreement`).
  Do NOT report the data as wrong upstream: it matches Clark (upstream issue #3 is a different
  case, DL = 0, already fixed).
- Interrupt behaviour not covered by data (reset, IRQ/NMI, WAI/STP, RDY, branch polling,
  implied-instruction read when an interrupt is pending) follows the datasheet and ares
  (ISC licence; read, not copied). Listed in the README.

## Commands

cargo is not on PATH: `export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"`.

```sh
./scripts/fetch_tests.sh                       # ~3 GB into ./testdata (git-ignored; present on the owner's Mac)
REQUIRE_TEST_DATA=1 cargo test --release --all-features   # 5.08M SingleStep cases + decimal + cputest ROM + interrupts, ~2 s
# tests/snes_cputest.rs (gilyon cputest ROM) and tests/snes_krom.rs (krom's 23 ROMs from
# PeterLemon/SNES, fetched not committed: no licence) run on tests/common/snes.rs: a tiny SNES
# (LoROM, WRAM, $4210 with open-bus bits, NMI each frame once $4200 bit 7 is set, VRAM text
# capture). krom ROMs print PASS/FAIL on screen: a fail loops printing FAIL, a pass ends in jmp *;
# the STP test needs a reset, done by the harness. tests/dormann.rs: Dormann's functional and
# interrupt tests in emulation mode (feedback register at $BFFC).
OPCODE=a9 MODE=n LIMIT=200 VERBOSE=1 cargo test --release --test single_step -- --nocapture
cargo clippy --all-targets --all-features -- -D warnings
cargo build --no-default-features --target thumbv7em-none-eabi
cargo run --release --example bench -- --runs 20   # ~1,200 M cycles/s, ~270 M instr/s (CPU only; best of N, noisy on a busy Mac)
scripts/profile.sh --runs 12                   # samply profile by source line (samply in ~/.cargo/bin; needs `samply setup`)
python3 -I scripts/gen_dispatch.py             # regenerate src/dispatch.rs after changing the opcode table
cargo llvm-cov --all-features --no-report && ./scripts/check_coverage.sh   # floor in coverage-floors.txt
```

## Not done yet

- ABORT, NMI hijacking, 65C802 pin differences (see README). A change to the README or CLAUDE.md reaches crates.io only with the next version.
- Mutation testing (cargo-mutants), unfinished. `src/control.rs` is DONE (145 mutants): one real gap
  (the address of a hardware interrupt's first cycle), now tested. The other misses are equivalent:
  `|` vs `^` on non-overlapping bits (`push`, `pull`, `fix_stack`, `p_changed`, `stack_op`,
  `block_move`, `ea_at`), and `p | BREAK & MEMORY` in `interrupt_sequence` (precedence makes it
  `p`, and P already has bits 4 and 5 in emulation mode). `src/lib.rs` is DONE (156 mutants; first pass 71 missed, full-suite recheck 15
  missed): two real gaps, now tested (reset from an S whose low byte is not $FF; the last cycle of an
  implied instruction), the rest equivalent (`|` vs `^` again, and `p`'s bits in `poll`). To do:
  `instructions.rs` (357 mutants; first pass started), `addressing.rs` (3 equivalent misses in
  `ea_at` so far, 18 of ~130 done), `registers.rs`, then the other files.
  Speed: ~1 min per mutant, each rebuilds (~100 s build). Run with `LIMIT=500` (1/20 of SingleStep)
  and `-- --release --all-features --test single_step`, then re-run the survivors with the whole
  suite (no LIMIT, no `--test`), because the data has no WAI/STP/interrupt cases and the other
  test files cover those. Use `--re 'file\.rs:(line|line):'` to pick mutants, `--shard k/n` to split.
- Ideas: a first machine (CPU-only SNES harness, F256-like flat machine).

## Working agreements with the owner

- Commit/push/publish only when asked (the owner has asked for
  the GitHub repo, CI, v0.1.0 and the crates.io publish, one by one). Publishing to crates.io cannot be undone. Never send the owner's email to
  external services.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; use
  `git commit -F file`. They/them for people with unstated pronouns. Document decisions made
  while the owner is away.
- Don't run heavy benchmarks without a heads-up; keep README text short and plain.
