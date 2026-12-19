#![allow(dead_code)]

// Helpers shared by the test suites.

pub mod snes;
pub mod snes_timing;

/// A path under the downloaded test data: `testdata/` in the crate, or under the directory named
/// by `M65C816_TESTDATA`. The override lets the scratch copies `cargo mutants` makes share one
/// copy of the data (about 3 GB) instead of each having its own.
pub fn testdata(rel: &str) -> std::path::PathBuf {
    let root = std::env::var_os("M65C816_TESTDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata"));
    root.join(rel)
}

/// Is `REQUIRE_TEST_DATA` set? CI sets it so that missing data fails a test
/// instead of letting it pass quietly.
pub fn require_data() -> bool {
    std::env::var_os("REQUIRE_TEST_DATA").is_some()
}

/// Add to the case-count file (for the badge), if `CASE_COUNT_FILE` is set.
pub fn record_cases(n: usize) {
    use std::io::Write;
    if let Some(path) = std::env::var_os("CASE_COUNT_FILE") {
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
        {
            let _ = writeln!(f, "{n}");
        }
    }
}
