#!/usr/bin/env bash
# Downloads the external 65816 test suites into testdata/ (git-ignored).
#
#   testdata/65816/        SingleStepTests/65816 (MIT): per-opcode JSON, cycle by cycle (~2.7 GB)
#   testdata/amb5l_ca65/   ca65 port of Klaus Dormann's / Bruce Clark's decimal test (we build the
#                          65816 form; needs `brew install cc65`)
#   testdata/snes-tests/   gilyon/snes-tests (MIT): SNES CPU test ROM sources and generated tests
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p testdata

clone() { # clone <url> <dir>: shallow clone, or update if already present
    if [ -d "$2/.git" ]; then git -C "$2" pull --ff-only; else git clone --depth 1 "$1" "$2"; fi
}

clone https://github.com/SingleStepTests/65816.git testdata/65816
clone https://github.com/amb5l/6502_65C02_functional_tests.git testdata/amb5l_ca65
if command -v ca65 >/dev/null && command -v ld65 >/dev/null; then
    (cd testdata/amb5l_ca65/ca65 &&
        sed 's/^cputype = 0/cputype = 2/' 6502_decimal_test.ca65 > 65816_decimal_test.ca65 &&
        ca65 -l 65816_decimal_test.lst 65816_decimal_test.ca65 &&
        ld65 65816_decimal_test.o -o 65816_decimal_test.bin -C example.cfg 2>/dev/null)
else
    echo "NOTE: ca65 not found (brew install cc65); decimal test will be skipped"
fi
clone https://github.com/gilyon/snes-tests.git testdata/snes-tests
echo "Test data ready in testdata/"
