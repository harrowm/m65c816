//! Runs the SingleStepTests 65816 suite (https://github.com/SingleStepTests/65816)
//! against the CPU core.
//!
//! Each test gives the full processor and memory state before and after ONE
//! instruction, plus the exact bus activity of every cycle, including which
//! of the VDA, VPA, VPB, RWB and MLB pins were active. We check all of it
//! (the E, M and X outputs are not compared: they are the CPU's own state).
//!
//! Get the data with `scripts/fetch_tests.sh`. Environment variables:
//!
//! ```text
//! OPCODE=a9    run one opcode            MODE=e|n   emulation or native only
//! LIMIT=200    cases per file            VERBOSE=1  print every failing opcode's first diff
//! ```

mod common;

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use m65c816::{Bus, Cpu, Model, Ricoh5A22, Variant, W65C816};
use serde::Deserialize;

/// How many cases `known_disagreement` skipped (MesenCE's harness excludes 264 of the same).
static SKIPPED: AtomicUsize = AtomicUsize::new(0);

/// The two chips' tests share the `SKIPPED` count, so they take turns.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

fn data_dir() -> std::path::PathBuf {
    common::testdata("65816/v1")
}

#[derive(Deserialize)]
struct State {
    pc: u16,
    s: u16,
    a: u16,
    x: u16,
    y: u16,
    p: u8,
    dbr: u8,
    d: u16,
    pbr: u8,
    e: u8,
    ram: Vec<(u32, u8)>,
}

#[derive(Deserialize)]
struct TestCase {
    name: String,
    initial: State,
    #[serde(rename = "final")]
    expected: State,
    /// `(address, value, pins)` per cycle; `null` address or value when the
    /// bus is not in use.
    cycles: Vec<(Option<u32>, Option<u8>, String)>,
}

/// One cycle as seen on the bus: address, value and the pin letters
/// `VDA VPA VPB RWB MLB`.
type Cycle = (u32, Option<u8>, [u8; 5]);

/// 16 MiB of RAM that records every bus access.
struct RecordingBus {
    memory: Vec<u8>,
    log: Vec<Cycle>,
}

impl RecordingBus {
    fn read_as(&mut self, addr: u32, pins: &[u8; 5]) -> u8 {
        let value = self.memory[addr as usize];
        self.log.push((addr, Some(value), *pins));
        value
    }

    fn write_as(&mut self, addr: u32, value: u8, pins: &[u8; 5]) {
        self.memory[addr as usize] = value;
        self.log.push((addr, Some(value), *pins));
    }
}

impl Bus for RecordingBus {
    fn read(&mut self, addr: u32) -> u8 {
        self.read_as(addr, b"d--r-")
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.write_as(addr, value, b"d--w-")
    }
    fn idle_write_locked(&mut self, addr: u32, value: u8) {
        self.log.push((addr, Some(value), *b"---wl"));
    }
    fn idle(&mut self, addr: u32) {
        self.log.push((addr, None, *b"---r-"));
    }
    fn read_opcode(&mut self, addr: u32) -> u8 {
        self.read_as(addr, b"dp-r-")
    }
    fn read_program(&mut self, addr: u32) -> u8 {
        self.read_as(addr, b"-p-r-")
    }
    fn read_vector(&mut self, addr: u32) -> u8 {
        self.read_as(addr, b"d-vr-")
    }
    fn read_locked(&mut self, addr: u32) -> u8 {
        self.read_as(addr, b"d--rl")
    }
    fn write_locked(&mut self, addr: u32, value: u8) {
        self.write_as(addr, value, b"d--wl")
    }
}

fn is_block_move(opcode: u8) -> bool {
    opcode == 0x44 || opcode == 0x54
}

/// Cases where the SingleStepTests data and the `cputest` ROM (and ares) disagree,
/// and we follow the ROM: `(dp,X)` in emulation mode with DL not zero, when the
/// pointer's low byte is at an address ending in $FF. The ROM says the high byte
/// is read from the same page ($xx00); the data says from the next ($xy00).
fn known_disagreement(opcode: u8, initial: &State) -> bool {
    // WDM: the 5A22 reads the signature byte as an operand (AccuracySNES A5.S17).
    if opcode == 0x42 {
        return true;
    }
    let is_dp_x_indirect = matches!(
        opcode,
        0x01 | 0x21 | 0x41 | 0x61 | 0x81 | 0xA1 | 0xC1 | 0xE1
    );
    if !is_dp_x_indirect || initial.e == 0 || initial.d & 0xFF == 0 {
        return false;
    }
    let operand_address = u32::from(initial.pbr) << 16 | u32::from(initial.pc.wrapping_add(1));
    let dp = initial
        .ram
        .iter()
        .find(|&&(a, _)| a == operand_address)
        .map_or(0, |&(_, v)| u16::from(v));
    initial.d.wrapping_add(dp).wrapping_add(initial.x) & 0xFF == 0xFF
}

/// Run one test case; `Err` describes the first difference found.
fn run_case<V: Variant>(bus: &mut RecordingBus, opcode: u8, case: &TestCase) -> Result<(), String> {
    let initial = &case.initial;
    // The Ricoh 5A22 differs from the data in exactly these cases, by design.
    if V::MODEL == Model::Ricoh5A22 && known_disagreement(opcode, initial) {
        SKIPPED.fetch_add(1, Ordering::Relaxed);
        return Ok(());
    }
    for &(addr, value) in &initial.ram {
        bus.memory[addr as usize] = value;
    }
    bus.log.clear();

    let mut cpu = Cpu::<V>::default();
    let r = &mut cpu.regs;
    (r.pc, r.s, r.a, r.x, r.y, r.p) = (
        initial.pc, initial.s, initial.a, initial.x, initial.y, initial.p,
    );
    (r.dbr, r.d, r.pbr, r.e) = (initial.dbr, initial.d, initial.pbr, initial.e != 0);
    cpu.step(bus);
    // A block move does one byte per step; the test is the whole move.
    while is_block_move(opcode) && cpu.regs.pc == initial.pc {
        cpu.step(bus);
    }

    let result = compare(&cpu, bus, case);

    // Put memory back to all zeroes for the next case.
    for &(addr, _) in initial.ram.iter().chain(&case.expected.ram) {
        bus.memory[addr as usize] = 0;
    }
    for &(addr, _, _) in &bus.log {
        bus.memory[addr as usize] = 0;
    }
    result
}

fn pins(p: &[u8; 5]) -> String {
    String::from_utf8_lossy(p).into_owned()
}

fn compare<V: Variant>(cpu: &Cpu<V>, bus: &RecordingBus, case: &TestCase) -> Result<(), String> {
    let r = &cpu.regs;
    let e = &case.expected;
    let actual = (
        r.pc,
        r.s,
        r.a,
        r.x,
        r.y,
        r.p,
        r.dbr,
        r.d,
        r.pbr,
        u8::from(r.e),
    );
    let wanted = (e.pc, e.s, e.a, e.x, e.y, e.p, e.dbr, e.d, e.pbr, e.e);
    if actual != wanted {
        return Err(format!(
            "registers (pc,s,a,x,y,p,dbr,d,pbr,e):\n    got  {actual:x?}\n    want {wanted:x?}"
        ));
    }
    for &(addr, value) in &e.ram {
        if bus.memory[addr as usize] != value {
            return Err(format!(
                "memory[{addr:#08x}]: got {:#04x}, want {value:#04x}",
                bus.memory[addr as usize]
            ));
        }
    }
    // The cycle counter must agree with the number of bus cycles (the CPU starts at zero).
    if cpu.cycles != bus.log.len() as u64 {
        return Err(format!(
            "cycle counter {} but {} bus cycles",
            cpu.cycles,
            bus.log.len()
        ));
    }
    let mut mismatch = bus.log.len() != case.cycles.len();
    for (got, want) in bus.log.iter().zip(&case.cycles) {
        let want_pins = want.2.as_bytes();
        // Compare VDA, VPA, VPB and RWB always; MLB on every cycle that uses the bus.
        let mlb_matters = got.2[0] == b'd' || got.2[1] == b'p';
        let pins_ok = want.0.is_none()
            || got.2[..4] == want_pins[..4] && (!mlb_matters || got.2[4] == want_pins[7]);
        let addr_ok = want.0.is_none_or(|a| a == got.0);
        let value_ok = want.1.is_none() || want.1 == got.1;
        if !(pins_ok && addr_ok && value_ok) {
            mismatch = true;
        }
    }
    if mismatch {
        let got: Vec<String> = bus
            .log
            .iter()
            .map(|(a, v, p)| {
                format!(
                    "{a:06x}:{}:{}",
                    v.map_or("--".into(), |v| format!("{v:02x}")),
                    pins(p)
                )
            })
            .collect();
        let want: Vec<String> = case
            .cycles
            .iter()
            .map(|(a, v, p)| {
                format!(
                    "{}:{}:{}{}",
                    a.map_or("------".into(), |a| format!("{a:06x}")),
                    v.map_or("--".into(), |v| format!("{v:02x}")),
                    &p[..4],
                    &p[7..]
                )
            })
            .collect();
        return Err(format!("bus cycles:\n    got  {got:?}\n    want {want:?}"));
    }
    Ok(())
}

/// Run every case in one file. Returns (cases run, failures, first failure).
fn run_file<V: Variant>(path: &Path, opcode: u8, limit: usize) -> (usize, usize, Option<String>) {
    let data = std::fs::read(path).unwrap();
    let cases: Vec<TestCase> = serde_json::from_slice(&data).unwrap();
    let mut bus = RecordingBus {
        memory: vec![0; 1 << 24],
        log: Vec::new(),
    };
    let mut failures = 0;
    let mut first = None;
    for case in cases.iter().take(limit) {
        if let Err(message) = run_case::<V>(&mut bus, opcode, case) {
            failures += 1;
            first.get_or_insert_with(|| format!("{}: {message}", case.name));
        }
    }
    (cases.len().min(limit), failures, first)
}

fn run_suite<V: Variant>() {
    if !data_dir().exists() {
        assert!(
            !common::require_data(),
            "SingleStepTests/65816 data missing: run scripts/fetch_tests.sh"
        );
        eprintln!("SKIPPED: run scripts/fetch_tests.sh to get the SingleStepTests data");
        return;
    }
    let only_opcode = std::env::var("OPCODE")
        .ok()
        .map(|s| u8::from_str_radix(&s, 16).unwrap());
    let only_mode = std::env::var("MODE").ok();
    let limit = std::env::var("LIMIT")
        .ok()
        .map_or(usize::MAX, |s| s.parse().unwrap());
    let verbose = std::env::var_os("VERBOSE").is_some();

    let mut jobs = Vec::new();
    for opcode in 0..=255u8 {
        for mode in ["e", "n"] {
            if only_opcode.is_some_and(|o| o != opcode)
                || only_mode.as_deref().is_some_and(|m| m != mode)
            {
                continue;
            }
            jobs.push((opcode, mode));
        }
    }
    let next = AtomicUsize::new(0);
    let report = Mutex::new((0usize, Vec::<(u8, &str, usize, usize, String)>::new()));
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(opcode, mode)) = jobs.get(i) else {
                        break;
                    };
                    let path = data_dir().join(format!("{opcode:02x}.{mode}.json"));
                    let (n, failures, first) = run_file::<V>(&path, opcode, limit);
                    let mut report = report.lock().unwrap();
                    report.0 += n;
                    if failures > 0 {
                        report.1.push((opcode, mode, n, failures, first.unwrap()));
                    }
                }
            });
        }
    });
    let (total, mut failed) = report.into_inner().unwrap();
    common::record_cases(total);
    failed.sort();
    for (opcode, mode, n, failures, first) in &failed {
        if verbose {
            println!("{opcode:02x}.{mode}: {failures}/{n} failed. First: {first}\n");
        } else {
            println!("{opcode:02x}.{mode}: {failures}/{n} failed");
        }
    }
    println!(
        "{total} cases ({} skipped: known disagreement), {} files failed",
        SKIPPED.load(Ordering::Relaxed),
        failed.len()
    );
    assert!(failed.is_empty(), "{} opcode files failed", failed.len());
}

/// The WDC W65C816S: every case in the data passes, none skipped.
#[test]
fn single_step_65816() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    SKIPPED.store(0, Ordering::Relaxed);
    run_suite::<W65C816>();
    assert_eq!(
        SKIPPED.load(Ordering::Relaxed),
        0,
        "the WDC chip skips nothing"
    );
}

/// The Ricoh 5A22 differs from the data in the 264 `(dp,X)` cases and all 20,000 `WDM` cases (see `known_disagreement`)
/// and passes all the rest.
#[test]
fn single_step_ricoh_5a22() {
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    SKIPPED.store(0, Ordering::Relaxed);
    run_suite::<Ricoh5A22>();
    let skipped = SKIPPED.load(Ordering::Relaxed);
    let limited = std::env::var_os("LIMIT").is_some() || std::env::var_os("OPCODE").is_some();
    assert!(
        limited || skipped == 264 + 20_000,
        "{skipped} cases skipped: 264 (dp,X) (MesenCE excludes the same) and 20,000 WDM"
    );
}
