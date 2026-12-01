#![allow(dead_code)]

// Helpers shared by the test suites.

pub mod snes;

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
