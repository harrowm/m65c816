#!/usr/bin/env python3
"""Writes tests/snes_op_timing.expected: how many master clocks each test of SourMesen's
op_timing_test should take on a SNES, worked out from the W65C816S datasheet's cycle tables
(which cycles of an instruction are bus cycles and which are internal), not from our CPU.

    python3 -I scripts/gen_op_timing_expected.py testdata/snes-timing/SnesTests/op_timing_test/src

Each test runs one instruction 100 times (or a short sequence, for the stack, jump and block-move
tests) between two reads of the PPU's dot counter. The model is the sum of the cycles' clocks:

  P  an opcode or operand fetch from the code bank's ROM         8 clocks, 6 with FastROM
  A  data in the code bank's ROM (`a:$8000`, and the 16-bit pointers, which hold $8000 by then)
                                                                  8 clocks, 6 with FastROM
  W  work RAM (direct page, stack)                                8 clocks
  L  bank $00 ROM (`f:$8000`, and the 24-bit pointers)            8 clocks
  M  bank $FF (block moves)                                       8 clocks, 6 with FastROM
  I  an internal cycle                                            6 clocks

Not modelled: BRK/RTI and COP/RTI (they run the ROM's handlers). Direct page is $0000 (DL = 0),
the index registers are 0 (no page crossings), branches stay in the page, and the CPU runs in
native mode.

The 16-bit pointers `dirPtr` hold $8000 because earlier tests stored a value read from ROM there.
That is an assumption of the model, read off the memory the ROM leaves behind, not the datasheet.

Output lines: `<pass> <group> <test> <label> <clocks>`; pass 0 is slow ROM, 1 is FastROM; group and
test are numbered as in the ROM (group 0..26, test from 1).
"""
import re, sys, os

# main1..main27 in the ROM's order (see main.s): the source files by main number
ORDER = ["abs","abs_idx_x","abs_idx_x_rmw","abs_idx_y","abs_rmw","abs_store","abslng","abslng_idx_x",
         "acc_rmw","branch","direct","direct_idx_x","direct_idx_x_ind","direct_idx_x_rmw","direct_idx_y",
         "direct_ind","direct_ind_idx_y","direct_ind_idx_y_lng","direct_ind_lng","direct_rmw","direct_store",
         "imm","imp","move","stk","stk_rel","stk_rel_ind_idx_y"]

READ_A = {"ADC","AND","BIT","CMP","EOR","LDA","ORA","SBC"}
READ_X = {"CPX","CPY","LDX","LDY"}
WRITE_A = {"STA","STZ"}
WRITE_X = {"STX","STY"}
RMW = {"ASL","DEC","INC","LSR","ROL","ROR","TRB","TSB"}


def cyc_clocks(seq, fast):
    """seq: string of cycle letters"""
    t = 0
    for c in seq:
        if c == "I": t += 6
        elif c in "PA": t += 6 if fast else 8
        elif c == "M": t += 6 if fast else 8
        else: t += 8   # W, L
    return t

class Unmodelled(Exception): pass

def classify(mn, ops):
    o = ops.replace(" ", "").lower()
    if o == "": return "imp"
    if o == "a": return "acc"
    if o.startswith("#"): return "imm"
    if o.startswith("a:"): return "abs_x" if o.endswith(",x") else "abs_y" if o.endswith(",y") else "abs"
    if o.startswith("f:"): return "long_x" if o.endswith(",x") else "long"
    if o.startswith("(") and o.endswith(",s),y"): return "sr_ind_y"
    if o.startswith("(") and o.endswith(",x)"): return "dp_x_ind"
    if o.startswith("(") and o.endswith("),y"): return "dp_ind_y"
    if o.startswith("("): return "dp_ind"
    if o.startswith("[") and o.endswith("],y"): return "dp_lng_y"
    if o.startswith("["): return "dp_lng"
    if o.endswith(",s"): return "sr"
    if o.endswith(",x"): return "dp_x"
    if o.endswith(",y"): return "dp_y"
    return "dp"

def data_cycles(mode, mn, M, X):
    """Cycles of a load/store/ALU/RMW instruction."""
    wa = 1 if M else 2
    wx = 1 if X else 2
    if mn in READ_A or mn in WRITE_A or mn in RMW: w = wa
    elif mn in READ_X or mn in WRITE_X: w = wx
    else: raise Unmodelled(mn)
    idx16 = not X
    write = mn in WRITE_A or mn in WRITE_X
    rmw = mn in RMW
    if mode == "imm": return "P" + "P"*w
    if mode == "abs": return "PPP" + "A"*w + ("I" + "A"*w if rmw else "")
    if mode in ("abs_x", "abs_y"):
        if rmw: return "PPPI" + "A"*w + "I" + "A"*w
        if write: return "PPPI" + "A"*w
        return "PPP" + ("I" if idx16 else "") + "A"*w
    if mode in ("long", "long_x"): return "PPPP" + "L"*w
    if mode == "acc": return "PI"
    if mode == "dp": return "PP" + "W"*w + ("I" + "W"*w if rmw else "")
    if mode in ("dp_x", "dp_y"): return "PPI" + "W"*w + ("I" + "W"*w if rmw else "")
    # The 16-bit pointers hold $8000 by then (see the notes): the data is in the code bank's ROM.
    if mode == "dp_x_ind": return "PPI" + "WW" + "A"*w
    if mode == "dp_ind": return "PP" + "WW" + "A"*w
    if mode == "dp_ind_y":
        if write: return "PP" + "WW" + "I" + "A"*w
        return "PP" + "WW" + ("I" if idx16 else "") + "A"*w
    if mode in ("dp_lng", "dp_lng_y"): return "PP" + "WWW" + "W"*w
    if mode == "sr": return "PPI" + "W"*w
    if mode == "sr_ind_y": return "PPI" + "WW" + "I" + "A"*w
    raise Unmodelled(mode)

IMPLIED2 = {"CLC","CLD","CLI","CLV","SEC","SED","SEI","NOP","TAX","TAY","TCD","TCS","TDC","TSC","TSX",
            "TXA","TXS","TXY","TYA","TYX","XCE","DEX","DEY","INX","INY"}

def instr_cycles(text, M, X):
    t = text.strip()
    mn = t.split()[0].upper()
    ops = t[len(t.split()[0]):].strip()
    wa = 1 if M else 2
    wx = 1 if X else 2
    if mn in IMPLIED2: return "PI"
    if mn == "XBA": return "PII"
    if mn in ("SEP", "REP"): return "PPI"
    if mn == "PHA": return "PI" + "W"*wa
    if mn == "PLA": return "PII" + "W"*wa
    if mn in ("PHX", "PHY"): return "PI" + "W"*wx
    if mn in ("PLX", "PLY"): return "PII" + "W"*wx
    if mn in ("PHB", "PHK", "PHP"): return "PIW"
    if mn in ("PLB", "PLP"): return "PIIW"
    if mn == "PHD": return "PIWW"
    if mn == "PLD": return "PIIWW"
    if mn == "PEA": return "PPPWW"
    if mn == "PEI": return "PPWWWW"
    if mn == "PER": return "PPPIWW"
    if mn == "RTS": return "PIIWWI"
    if mn == "RTL": return "PIIWWW"
    if mn == "JSR": return "PPIWWP" + "PIIWWI"      # and the target's rts
    if mn == "JSL": return "PPWIPPWW" + "PIIWWW"    # and the target's rtl
    if mn == "JMP":
        o = ops.replace(" ", "").lower()
        if o.startswith("(") and o.endswith(",x)"): return "PPPIWW"
        if o.startswith("("): return "PPPWW"
        return "PPP"
    if mn == "JML":
        o = ops.replace(" ", "")
        if o.startswith("("): return "PPPWWW"    # jml [abs]
        return "PPPP"
    if mn == "BRA": return "PPI"
    if mn == "BRL": return "PPPI"
    if mn in ("MVN", "MVP"): raise Unmodelled("move")
    return data_cycles(classify(mn, ops), mn, M, X)

BRANCHES = {"BNE","BEQ","BCC","BCS","BMI","BPL","BVC","BVS"}

def run_proc(lines, label):
    """Walk a runTest body. Returns (outside_cycles, inside_cycles) as lists of cycle strings:
    the 100 repeated part is counted once in `inside`."""
    M = X = 0   # runTest is entered with setaxy16
    outside, inside = [], []
    rep = False
    for l in lines:
        low = l.lower()
        if low == ".repeat 100": rep = True; continue
        if low == ".endrepeat": rep = False; continue
        if l == ":" or l.startswith("."): continue
        dst = inside if rep else outside
        if l in ("testXM", "testAXY16", "testX", "testM"):
            m, x = {"testXM": (1,1), "testAXY16": (0,0), "testX": (0,1), "testM": (1,0)}[l]
            n = {"testXM": 1, "testAXY16": 1, "testX": 2, "testM": 2}[l]
            dst.extend(["PPI"] * n); M, X = m, x; continue
        if l in ("saveSP", "loadSP"):
            if l == "saveSP":
                dst += ["PPI", "PI", "PP" + "WW", "PPP", "PI"]     # rep, tsc, sta dp, lda #, tcs
            else:
                dst += ["PPI", "PP" + "WW", "PI"]
            M = X = 0; continue
        mn = l.split()[0].upper()
        if mn == "SEP" or mn == "REP":
            v = int(l.split("#$")[1], 16)
            if mn == "SEP":
                if v & 0x20: M = 1
                if v & 0x10: X = 1
            else:
                if v & 0x20: M = 0
                if v & 0x10: X = 0
        if mn in BRANCHES:
            taken = label[-1] == "Y"
            dst.append("PPI" if taken else "PP"); continue
        if mn in ("BRK", "COP"): raise Unmodelled("brk")
        if mn in ("MVN", "MVP"):
            dst.append("PPPMMII" * 5)     # A = 4: five bytes, each a full 7-cycle instruction
            continue
        dst.append(instr_cycles(l, M, X))
    return outside, inside

def clocks(cycles, fast):
    t = 0
    for c in cycles:
        t += cyc_clocks(c, fast)
    return t

def parse(src):
    labels = dict((int(n), s.strip()) for n, s in re.findall(r'test(\d+):\s+\.asciiz\s+"([^"]*)"', src))
    procs = {}
    for n, body in re.findall(r"\.proc runTest(\d+)\n(.*?)\.endproc", src, re.S):
        lines = [l.split(";")[0].strip() for l in body.split("\n")]
        procs[int(n)] = [l for l in lines if l]
    return labels, procs


def main():
    src_dir = sys.argv[1]
    out = []
    for g, name in enumerate(ORDER):
        src = open(os.path.join(src_dir, f"test_{name}.s")).read()
        labels, procs = parse(src)
        for t, lines in sorted(procs.items()):
            label = labels[t]
            try:
                outside, inside = run_proc(lines, label.replace(" ", ""))
            except Unmodelled:
                continue
            for p in (0, 1):
                total = clocks(outside, p == 1) + 100 * clocks(inside, p == 1)
                out.append(f"{p} {g} {t} {label} {total}")
    out.sort(key=lambda l: tuple(int(x) for x in l.split()[:3]))
    open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tests", "snes_op_timing.expected"), "w").write("\n".join(out) + "\n")
    print(len(out), "expected values")


if __name__ == "__main__":
    main()
