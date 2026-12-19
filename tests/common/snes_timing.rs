//! The tiny SNES of `snes.rs` with a master clock: every bus cycle costs what it does on the
//! console (6, 8 or 12 master clocks by address; 6 for an internal cycle), DRAM refresh stops
//! the CPU for 40 clocks on every line, and the PPU's H/V counters (`$2137` latch, `$213C`,
//! `$213D`) count dots from that clock. Enough for SourMesen's `op_timing_test`.

use super::snes::Snes;
use m65c816::Bus;

const LINE: u64 = 1364; // master clocks per line
const LINES: u64 = 262; // per frame
const REFRESH_AT: u64 = 538; // the CPU stops here on each line...
const REFRESH: u64 = 40; // ...for this long

pub struct TimedSnes {
    pub inner: Snes,
    /// Master clocks since reset.
    pub master: u64,
    fast: bool,
    latch_h: u16,
    latch_v: u16,
    h_high: bool,
    v_high: bool,
    /// The VRAM text each time the ROM turned the screen on (`$2100 = $0F`).
    pub screens: Vec<Vec<u8>>,
    /// The first 8 KiB of WRAM at the same moments.
    pub wrams: Vec<Vec<u8>>,
}

impl TimedSnes {
    pub fn new(rom: Vec<u8>) -> Self {
        TimedSnes {
            inner: Snes::new(rom),
            master: 0,
            fast: false,
            latch_h: 0,
            latch_v: 0,
            h_high: false,
            v_high: false,
            screens: Vec::new(),
            wrams: Vec::new(),
        }
    }

    /// Master clocks for a bus cycle at `addr`.
    fn speed(&self, addr: u32) -> u64 {
        let (bank, off) = ((addr >> 16) as u8, addr & 0xFFFF);
        match bank {
            0x40..=0x7F => 8,
            0xC0..=0xFF => {
                if self.fast {
                    6
                } else {
                    8
                }
            }
            _ => match off {
                0x0000..=0x1FFF => 8,
                0x2000..=0x3FFF => 6,
                0x4000..=0x41FF => 12,
                0x4200..=0x5FFF => 6,
                0x6000..=0x7FFF => 8,
                _ => {
                    if bank >= 0x80 && self.fast {
                        6
                    } else {
                        8
                    }
                }
            },
        }
    }

    fn tick(&mut self, clocks: u64) {
        let before = self.master % LINE;
        self.master += clocks;
        // Refresh: the CPU is held once per line, when the clock passes REFRESH_AT.
        let after = before + clocks;
        if before <= REFRESH_AT && after > REFRESH_AT
            || (after >= LINE && after - LINE > REFRESH_AT)
        {
            self.master += REFRESH;
        }
    }

    fn dot_and_line(&self) -> (u16, u16) {
        let in_frame = self.master % (LINE * LINES);
        ((in_frame % LINE / 4) as u16, (in_frame / LINE) as u16)
    }
}

impl Bus for TimedSnes {
    fn read(&mut self, addr: u32) -> u8 {
        let clocks = self.speed(addr);
        self.tick(clocks);
        let reg = addr & 0xFFFF;
        // The registers are in banks $00-$3F and $80-$BF.
        if !matches!(addr >> 16, 0x40..=0x7F | 0xC0..=0xFF) {
            match reg {
                0x2137 => {
                    let (h, v) = self.dot_and_line();
                    self.latch_h = h;
                    self.latch_v = v;
                    self.h_high = false;
                    self.v_high = false;
                    return 0;
                }
                0x213C => {
                    let r = if self.h_high {
                        self.latch_h >> 8
                    } else {
                        self.latch_h & 0xFF
                    };
                    self.h_high = !self.h_high;
                    return r as u8;
                }
                0x213D => {
                    let r = if self.v_high {
                        self.latch_v >> 8
                    } else {
                        self.latch_v & 0xFF
                    };
                    self.v_high = !self.v_high;
                    return r as u8;
                }
                0x4212 => {
                    // HVBJOY: bit 7 vblank (lines 225 and up), bit 6 hblank.
                    let (dot, line) = self.dot_and_line();
                    return u8::from(line >= 225) << 7 | u8::from(!(1..274).contains(&dot)) << 6;
                }
                _ => {}
            }
        }
        self.inner.read(addr)
    }

    fn write(&mut self, addr: u32, value: u8) {
        let clocks = self.speed(addr);
        self.tick(clocks);
        match addr & 0xFFFF {
            0x420D if !matches!(addr >> 16, 0x40..=0x7F | 0xC0..=0xFF) => {
                self.fast = value & 1 != 0
            }
            0x2100 if value == 0x0F => {
                self.screens.push(self.inner.vram.clone());
                self.wrams.push(self.inner.wram[..0x2000].to_vec());
            }
            _ => {}
        }
        self.inner.write(addr, value);
    }

    fn idle(&mut self, _addr: u32) {
        self.tick(6);
    }
}
