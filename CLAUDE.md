# m65c816: notes for Claude

Cycle-accurate WDC 65C816 (and 65C802) CPU core in Rust, `no_std` (+alloc), no `unsafe`,
optional `serde`, MIT OR Apache-2.0. The sequel to `~/m6502` (harrowm/m6502), whose
`Model::Wdc65C816`/`Wdc65C802` say "use the m65c816 crate". Crate and repo name: `m65c816`
(lower case, the owner's choice). **Built; on GitHub (harrowm/m65c816), released as v0.2.6 and published on crates.io (m65c816 0.2.6).** CI commits `badges/*.svg` to main, so `git pull --rebase` before pushing. See `plan.md` for the plan and the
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
- Workspace: `isa/` is the `m65c816-isa` crate (opcode table, `disasm`, `flags`; no_std, zero deps), shared with the `as65c816` assembler (`~/as65c816`). `m65c816` re-exports `opcodes`, `disasm` and `flags`, so public paths are unchanged. `Model` stays here (`#[non_exhaustive]` is per-crate). `scripts/gen_dispatch.py` reads `isa/src/opcodes.rs`. Publish `m65c816-isa` before `m65c816` (`cargo publish --workspace` does it in order).
- Layout: `lib.rs` (cpu, cycle helpers, step, reset), `addressing.rs` (`Ea` = where an operand
  is; `operand`, `load`, `store`, `modify`), `instructions.rs` (ALU, read/write/modify ops,
  register ops), `control.rs` (stack, branches, jumps, calls, RTI, block move, WAI/STP,
  interrupts), `opcodes.rs` (table), `disasm.rs` (needs M/X to size immediates).
- Quirks the SingleStepTests data taught us: in emulation mode S's high byte is forced to 1 at
  the start of every instruction; interrupt entry does NOT clear DBR (datasheet says it does);
  idle cycles after an operand byte show the operand's address (PC-1, within the bank:
  `idle_operand`), after the opcode show PC; `(d),y`/`a,x` page-fix cycle shows the address
  with the old high byte; `(sr),y`'s second idle shows the last pointer byte; JSL's idle
  shows the previous push address; `WDM` is an idle cycle on the WDC chips (an operand read on the 5A22); the
  `(dp,X)` pointer in emulation mode with DL != 0: the WDC chip reads the high byte at the next
  address (Clark section 5.11, and the SingleStep data: no skips); the Ricoh 5A22 wraps it within
  the page (`Ea::PageWrap`, `Variant::DP_X_INDIRECT_PAGE_WRAP`; the cputest ROM, ares and MesenCE
  need it). That this is a chip difference is our INFERENCE. `Cpu<Ricoh5A22>` is used for the
  SNES ROM tests and skips 264 data cases plus all 20,000 WDM cases (the 5A22 reads WDM's signature byte as an operand, `Variant::WDM_READS_OPERAND`; issue #3, AccuracySNES A5.S17) in `tests/single_step.rs` (`known_disagreement`).
  Do NOT report the data as wrong upstream: it matches Clark (SingleStepTests' issue #3 is a different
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
# the STP test needs a reset, done by the harness.
# tests/snes_op_timing.rs: SourMesen's op_timing_test ROM (prebuilt, fetched) on tests/common/snes_timing.rs, a
# SNES host with a master clock (6/8/12 clocks a bus cycle by address, 6 internal, 40-clock refresh per line, H/V
# counters). Checked against tests/snes_op_timing.expected (clocks worked out from the datasheet's cycle tables by
# scripts/gen_op_timing_expected.py, NOT from our CPU; +-50 clocks) and tests/snes_op_timing.golden (exact
# results; UPDATE_GOLDEN=1 rewrites). BRK/COP not modelled. The model assumes the 16-bit dirPtr holds $8000.
# tests/dormann.rs: Dormann's functional and
# interrupt tests in emulation mode (feedback register at $BFFC).
OPCODE=a9 MODE=n LIMIT=200 VERBOSE=1 cargo test --release --test single_step -- --nocapture
cargo clippy --all-targets --all-features -- -D warnings
cargo build --no-default-features --target thumbv7em-none-eabi
cargo run --release --example bench -- --runs 20   # ~1,200 M cycles/s, ~270 M instr/s (CPU only; best of N, noisy on a busy Mac)
scripts/profile.sh --runs 12                   # samply profile by source line (samply in ~/.cargo/bin; needs `samply setup`)
python3 -I scripts/gen_dispatch.py             # regenerate src/dispatch.rs after changing the opcode table
cargo llvm-cov --all-features --no-report && ./scripts/check_coverage.sh   # floor in coverage-floors.txt
```

## Mutation testing: done

Every source file but the generated `dispatch.rs` has been mutation-tested (`cargo-mutants`). Run 2
(47111440956, 3 Dec 2026, after the new tests): 0 missed, 800 caught, 3 timed out (counted as caught),
5 unviable, in 102 min on 20 GitHub runners. Run 1 (`-j 1`, 134 min) found 31 misses: 14 equivalent,
17 real gaps, all now tested; local passes found 3 more earlier. The README says so (Testing).

- Run it: `gh workflow run mutants.yml` (`.github/workflows/mutants.yml`, copied from m6502's; 20 shards,
  round-robin, the whole suite in release mode, SingleStep data from the CI cache via a `prepare` job).
  Inputs: `files` (default: all but dispatch.rs) and `jobs` (mutants per 4-core runner, default 3;
  `-j 1` 134 min, `-j 3` 102 min, `-j 4` not tried). Before a release, or with `files` after editing one.
- Results: `gh run download <id> --dir <new empty dir>`, then `*/missed.txt`. Last good run: actions/runs/47111440956.
- A clean run reports 0 missed and the Report job is green. A new miss is a real gap (write a test, and
  check it fails against the mutant) or an equivalent mutant (add its exact name to
  `.cargo/mutants.toml`, 50 entries with reasons; refresh line:col if code above one moves).
- The tests read the data from `M65C816_TESTDATA` if set (default `testdata/`).
- `[progress]` lines are in the live log in the browser every 5 min (not via the API: a finished
  job's log only). A caught mutant prints nothing.
- Locally it is slow (~1 min a mutant, each rebuilds): `LIMIT=500` and `-- --release --all-features
  --test single_step` for a fast pass, then the whole suite on the survivors (the data has no
  WAI/STP/interrupt cases). Prefer GitHub.

## Not done yet

- ABORT, NMI hijacking, 65C802 pin differences (see README).
- First machines exist as separate repos on the published crate: `apple2gs-rs` (published) and `snes-rs` (close to
  publishing; main CPU and SA-1 both `Cpu<Ricoh5A22>`). Nothing left to do here.
- A change to the README or CLAUDE.md reaches crates.io only with the next version (0.2.6 is current).

## Working agreements with the owner

- Commit/push/publish only when asked (the owner has asked for
  the GitHub repo, CI, v0.1.0 and the crates.io publish, one by one). Publishing to crates.io cannot be undone. Never send the owner's email to
  external services.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; use
  `git commit -F file`. They/them for people with unstated pronouns. Document decisions made
  while the owner is away.
- Don't run heavy benchmarks without a heads-up; keep README text short and plain, with a runnable example; show unsettled facts as a small table (options, what we chose). Say when a source could not be read (e.g. a site that refuses automated fetches) instead of working around it.
- The owner's Mac runs other jobs overnight (the disk once filled to 100%): put heavy runs on GitHub
  Actions, and never stop or kill a process that is not yours (the m6502 session runs its own
  cargo-mutants here). To pause your own run, `kill -STOP` its process tree, not everything named rustc. When a run stalls, check `df -h /System/Volumes/Data` and `uptime`; do not delete their files, wait or ask.
- When asked for progress every N minutes, use a Monitor (it expires after 30 minutes: re-arm it); keep each update to one or two lines with real numbers, and say plainly when nothing has changed.
- m6502 already has generated opcode dispatch (its 0.4.1, 1.3x to 1.6x faster): nothing to do there.
