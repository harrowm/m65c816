# m65C816: notes for Claude

A cycle-accurate WDC 65C816 (and 65C802) CPU core in Rust. **Not started yet**: this
directory only holds this hand-off. It is the sequel to `~/m6502` (GitHub harrowm/m6502,
crates.io `m6502`, 0.4.0), which deliberately leaves these two chips out: its
`Model::Wdc65C816` / `Wdc65C802` panic (or `try_new` errors) saying "use the m65c816 crate".

## Decisions already made
- Separate crate and repo, not a variant of `m6502`'s `Cpu<V>`: the 65C816 has a 24-bit bus,
  16-bit registers switched by the M/X flags, an emulation flag E, direct page, bank
  registers. Do not copy code from `m6502` early; read it, then design. (Owner's wish.)
- Same goals and licence as m6502: `no_std` (+alloc), no `unsafe`, optional `serde`,
  MIT OR Apache-2.0, cycle accurate (each bus read/write = one clock cycle).
- The 65C802 is the same core with a 16-bit address pins package; support it as a model.

## Still to decide with the owner (ask first)
Crate/repo name (`m65c816` is what m6502's messages say), whether to depend on `m6502` (for
its `Bus` ideas) or stand alone, whether to start with a design note before code.

## What to reuse from ~/m6502 (read, don't paste)
- Its `CLAUDE.md` and README: design, pins (RDY, SO, IRQ, NMI), interrupt polling rules
  (poll once per instruction just before the last bus cycle; branches poll before the operand
  fetch; one handler instruction after an entry; NMI hijack; edge lost during NMI entry).
- Its test approach (`tests/`): SingleStepTests JSON suites loaded from `testdata/` (git-ignored,
  fetched by `scripts/fetch_tests.sh`), Dormann-style programs, a "every opcode polls for
  interrupts" sweep, coverage floor in CI (`scripts/check_coverage.sh`), `examples/bench.rs`
  and `scripts/profile.sh` (samply) for speed.
- Where the data is the only oracle (no public datasheet for some chips), the README lists
  disagreements between sources and what we follow. Do the same.

## Test data to look for (verify it exists first)
SingleStepTests `65816` (per-opcode JSON with bus cycles; check its notes on emulation vs
native mode and on any unsupported cases); WDC W65C816S datasheet (public); Bruce Clark's
65816 decimal tests; community 65816 test ROMs (e.g. from SNES emulator projects: bsnes/higan
test suites, "krom" tests) for interrupts and timing.

## Working agreements (same as m6502)
- Commit, push and publish only when the owner asks. Publishing to crates.io cannot be undone.
- Never send the owner's email to external services.
- Commit messages end with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`; use
  `git commit -F file` (backticks in `-m` get executed by the shell).
- They/them for people with unstated pronouns. Document decisions made while the owner is away.
- cargo is not on PATH: `export PATH="$HOME/.rustup/toolchains/stable-aarch64-apple-darwin/bin:$PATH"`.
- Don't run heavy benchmarks without a heads-up; the owner's Mac is often busy.
- Keep README text short and plain, with a runnable example; say what is unsettled and what we chose.
