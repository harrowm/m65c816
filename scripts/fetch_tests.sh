#!/usr/bin/env bash
# Downloads the external 65816 test suites into testdata/ (git-ignored).
#
#   testdata/65816/        SingleStepTests/65816 (MIT): per-opcode JSON, cycle by cycle (~2.7 GB)
#   testdata/6502_65C02_functional_tests/   Klaus Dormann's functional test (run in emulation mode)
#   testdata/mre_interrupt/   Dormann's interrupt test (needs a feedback register at $BFFC)
#   testdata/amb5l_ca65/   ca65 port of Klaus Dormann's / Bruce Clark's decimal test (we build the
#                          65816 form; needs `brew install cc65`)
#   testdata/krom-snes/    PeterLemon/SNES CPUTest/CPU: prebuilt SNES ROMs, one per instruction group
#   testdata/snes-timing/  SourMesen/SnesTests op_timing_test: prebuilt SNES ROM (instruction timing)
#   testdata/snes-tests/   gilyon/snes-tests (MIT): SNES CPU test ROM; we build cputest-full.sfc
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p testdata

clone() { # clone <url> <dir>: shallow clone, or update if already present
    if [ -d "$2/.git" ]; then git -C "$2" pull --ff-only; else git clone --depth 1 "$1" "$2"; fi
}

clone https://github.com/SingleStepTests/65816.git testdata/65816
clone https://github.com/Klaus2m5/6502_65C02_functional_tests.git testdata/6502_65C02_functional_tests
clone https://github.com/amb5l/6502_65C02_functional_tests.git testdata/amb5l_ca65
if command -v ca65 >/dev/null && command -v ld65 >/dev/null; then
    (cd testdata/amb5l_ca65/ca65 &&
        sed 's/^cputype = 0/cputype = 2/' 6502_decimal_test.ca65 > 65816_decimal_test.ca65 &&
        ca65 -l 65816_decimal_test.lst 65816_decimal_test.ca65 &&
        ld65 65816_decimal_test.o -o 65816_decimal_test.bin -C example.cfg 2>/dev/null)
else
    echo "NOTE: ca65 not found (brew install cc65); decimal test will be skipped"
fi
# Dormann's interrupt test (prebuilt image and ca65 source from mre/mos6502). The 65C02 form
# (D_clear = 1: interrupts clear D, as on the 65C816) is built with ca65.
mkdir -p testdata/mre_interrupt
curl -fsSL -o testdata/mre_interrupt/6502_interrupt_test.bin \
    https://raw.githubusercontent.com/mre/mos6502/master/tests/assets/6502_interrupt_test.bin
for f in 6502_interrupt_test.s linker.cfg; do
    curl -fsSL -o testdata/mre_interrupt/$f \
        https://raw.githubusercontent.com/mre/mos6502/master/tests/assets/$f
done
if command -v ca65 >/dev/null && command -v ld65 >/dev/null; then
    (cd testdata/mre_interrupt &&
        sed 's/^D_clear     = 0/D_clear     = 1/' 6502_interrupt_test.s > 65C02_interrupt_test.s &&
        ca65 -o 65C02_interrupt_test.o 65C02_interrupt_test.s &&
        ld65 -C linker.cfg 65C02_interrupt_test.o -o 65C02_interrupt_test.bin)
fi

# krom's (Peter Lemon's) SNES CPU tests: one prebuilt ROM per instruction group in
# CPUTest/CPU. No licence is stated, so they are fetched, never committed. Only that
# folder is checked out (the repository is 240 MB).
if [ ! -d testdata/krom-snes/.git ]; then
    git clone --depth 1 --filter=blob:none --sparse https://github.com/PeterLemon/SNES.git testdata/krom-snes
fi
git -C testdata/krom-snes sparse-checkout set CPUTest/CPU
git -C testdata/krom-snes pull --ff-only

# SourMesen's op_timing_test: one prebuilt ROM that times every addressing mode with the PPU's
# H/V counters (no licence stated: fetched, never committed; pinned to the commit tests/snes_op_timing.golden was made from).
mkdir -p testdata/snes-timing
curl -fsSL -o testdata/snes-timing/op_timing_test_v2.sfc \
    https://raw.githubusercontent.com/SourMesen/SnesTests/634d6828f9dbd57020c7a05b9e6dd8c79a6f7c9a/op_timing_test/op_timing_test_v2.sfc
# Its sources, only to regenerate tests/snes_op_timing.expected (scripts/gen_op_timing_expected.py).
if [ ! -d testdata/snes-timing/SnesTests ]; then
    mkdir -p testdata/snes-timing/SnesTests
    curl -fsSL https://github.com/SourMesen/SnesTests/archive/634d6828f9dbd57020c7a05b9e6dd8c79a6f7c9a.tar.gz |
        tar xz -C testdata/snes-timing/SnesTests --strip-components=1
fi

clone https://github.com/gilyon/snes-tests.git testdata/snes-tests
# Build the full 65816 test ROM (needs Python 3 and ca65/ld65). The label file tells
# tests/snes_cputest.rs where `success` and `fail` are.
if command -v ca65 >/dev/null && command -v ld65 >/dev/null; then
    (cd testdata/snes-tests/cputest &&
        python3 -I make_cpu_tests.py &&
        ca65 main.asm -o cputest-full.o &&
        ld65 -C lorom.cfg -o cputest-full.sfc cputest-full.o -Ln cputest-full.lbl)
else
    echo "NOTE: ca65 not found (brew install cc65); the SNES cputest ROM will be skipped"
fi
echo "Test data ready in testdata/"
