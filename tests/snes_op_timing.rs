//! SourMesen's `op_timing_test` (https://github.com/SourMesen/SnesTests): 27 groups of tests
//! (one per addressing mode), each running one instruction 100 times, for every combination of
//! the M and X flags, between two reads of the PPU's H/V counters. The ROM prints the dots that
//! took; it is run twice, the second time with FastROM on. The ROM has no expected values.
//!
//! Two checks. `tests/snes_op_timing.expected` holds the clocks each test should take from the
//! datasheet's cycle tables (`scripts/gen_op_timing_expected.py`: which cycles are bus cycles and
//! which are internal, never our CPU's own numbers); the ROM's results must agree within a
//! refresh stop. And `tests/snes_op_timing.golden` holds the exact results, to catch any change.
//!
//! The ROM runs on `TimedSnes`
//! (`common/snes_timing.rs`), where a bus cycle costs 6, 8 or 12 master clocks by address, an
//! internal cycle 6, and DRAM refresh stops the CPU for 40 clocks on each line. `UPDATE_GOLDEN=1`
//! rewrites the golden file. The ROM's `DEX XM` test runs `ldy #0`, so it is not 14 clocks like
//! its neighbours; the expected file follows what the ROM runs. BRK and COP are not checked.
//!
//! The ROM is fetched by `scripts/fetch_tests.sh`, never committed: no licence is stated.

mod common;

use common::snes_timing::TimedSnes;
use m65c816::{Cpu, Ricoh5A22};

/// How many tests each of the 27 groups has (`testCount` in the ROM's sources).
const COUNTS: [usize; 27] = [
    48, 44, 24, 36, 32, 16, 32, 32, 24, 27, 48, 48, 32, 24, 8, 32, 32, 32, 32, 32, 16, 50, 38, 8,
    28, 32, 32,
];
/// Where the ROM keeps `testResult` (a word per test, from test 1) in WRAM.
const RESULTS: usize = 0xA08;

#[test]
fn snes_op_timing_rom() {
    let rom_path = common::testdata("snes-timing/op_timing_test_v2.sfc");
    if !rom_path.exists() {
        assert!(
            !common::require_data(),
            "{rom_path:?} missing: run scripts/fetch_tests.sh"
        );
        eprintln!("SKIPPED: {rom_path:?} not found (run scripts/fetch_tests.sh)");
        return;
    }
    let mut bus = TimedSnes::new(std::fs::read(rom_path).unwrap());
    let mut cpu = Cpu::<Ricoh5A22>::default();
    cpu.reset(&mut bus);
    loop {
        let pc = cpu.regs.pc;
        let cycles = cpu.step(&mut bus);
        // The ROM ends in `jmp *`.
        if cpu.regs.pc == pc && cycles == 3 {
            break;
        }
        assert!(
            !cpu.is_stopped() && cpu.cycles < 3_000_000_000,
            "the ROM did not finish: pc {:02x}:{:04x}",
            cpu.regs.pbr,
            cpu.regs.pc
        );
    }
    // One screen per group, twice over (slow ROM, then FastROM): the ROM turns the display on
    // after each, and TimedSnes took a copy of VRAM and WRAM then.
    assert_eq!(bus.screens.len(), 54);

    let mut out = String::new();
    let mut total = 0;
    // (pass, group, test) -> dots
    let mut dots_of = std::collections::HashMap::new();
    for (n, (vram, wram)) in bus.screens.iter().zip(&bus.wrams).enumerate() {
        let text = |row: usize, col: usize, len: usize| -> String {
            vram[0x6000 + row * 32 + col..][..len]
                .iter()
                .map(|&b| if b == 0 { ' ' } else { char::from(b) })
                .collect::<String>()
        };
        out += &format!(
            "{} {} {}\n",
            n / 27,
            n % 27,
            text(1, 2, 28)
                .trim_end()
                .trim_end_matches("TEST")
                .trim_end()
        );
        for t in 1..=COUNTS[n % 27] {
            // Tests 1-25 are listed down the left, the rest down the right.
            let (row, col) = if t > 25 { (t - 24, 18) } else { (t + 1, 2) };
            let at = RESULTS + 2 * t;
            let dots = u16::from_le_bytes([wram[at], wram[at + 1]]);
            out += &format!("  {t} {} {dots}\n", text(row, col, 6).trim());
            dots_of.insert((n / 27, n % 27, t), dots);
            total += 1;
        }
    }

    check_against_datasheet(&dots_of);

    let golden_path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snes_op_timing.golden");
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden_path, &out).unwrap();
        return;
    }
    let golden = std::fs::read_to_string(&golden_path).expect("tests/snes_op_timing.golden");
    let changed: Vec<String> = golden
        .lines()
        .zip(out.lines())
        .filter(|(a, b)| a != b)
        .take(20)
        .map(|(a, b)| format!("expected {a:?}, got {b:?}"))
        .collect();
    assert!(
        changed.is_empty() && golden.lines().count() == out.lines().count(),
        "op_timing_test results changed:\n{}",
        changed.join("\n")
    );
    common::record_cases(total);
    eprintln!("op_timing_test: {total} timings match");
}

/// Compare the ROM's timings with `tests/snes_op_timing.expected`: the master clocks each test
/// should take according to the datasheet's cycle tables (see `scripts/gen_op_timing_expected.py`).
///
/// The ROM reports dots, from which the time the measuring code itself takes is not removed, and
/// DRAM refresh adds 40 clocks per line (a factor 1364 / 1324 on the CPU's time). So take the
/// first test of the implied group, `CLC`, as the zero point: a test's clocks are the expected
/// clocks of `CLC` plus its extra dots, times 4, less the refresh. The rest is within a dot (4
/// clocks) and one or two refresh stops (40): `TOLERANCE`. A cycle that is 6 clocks instead of 8,
/// or the other way round, in one of the 100 instructions moves the result by more than that.
fn check_against_datasheet(dots_of: &std::collections::HashMap<(usize, usize, usize), u16>) {
    const TOLERANCE: f64 = 50.0;
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/snes_op_timing.expected"),
    )
    .expect("tests/snes_op_timing.expected");
    let expected: Vec<(usize, usize, usize, &str, f64)> = text
        .lines()
        .map(|l| {
            let f: Vec<&str> = l.split(' ').collect();
            let n = f.len();
            (
                f[0].parse().unwrap(),
                f[1].parse().unwrap(),
                f[2].parse().unwrap(),
                f[3..n - 1].join(" ").leak() as &str,
                f[n - 1].parse().unwrap(),
            )
        })
        .collect();
    let zero = |pass: usize| {
        let clc = expected
            .iter()
            .find(|e| (e.0, e.1, e.2) == (pass, 22, 1))
            .expect("CLC in the expected file");
        assert_eq!(clc.3, "CLC");
        (f64::from(dots_of[&(pass, 22, 1)]), clc.4)
    };
    let zeros = [zero(0), zero(1)];
    let mut bad = Vec::new();
    for &(pass, group, test, label, clocks) in &expected {
        let (clc_dots, clc_clocks) = zeros[pass];
        let measured = (f64::from(dots_of[&(pass, group, test)]) - clc_dots) * 4.0 * 1324.0
            / 1364.0
            + clc_clocks;
        if (measured - clocks).abs() > TOLERANCE {
            bad.push(format!(
                "pass {pass} group {group} test {test} {label}: datasheet {clocks}, measured {measured:.0} clocks ({:+.2} per instruction)",
                (measured - clocks) / 100.0
            ));
        }
    }
    assert!(
        bad.is_empty(),
        "{} of {} timings differ from the datasheet:\n{}",
        bad.len(),
        expected.len(),
        bad.iter().take(30).cloned().collect::<Vec<_>>().join("\n")
    );
    eprintln!(
        "op_timing_test: {} timings agree with the datasheet",
        expected.len()
    );
}
