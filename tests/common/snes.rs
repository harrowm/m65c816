//! A tiny Super Nintendo for running CPU test ROMs: LoROM, 128 KiB of WRAM, a
//! `$4210` that reports vblank, and just enough of the PPU to catch the text a
//! ROM writes to VRAM.

use m65c816::Bus;

/// About one frame of CPU cycles (1.79 MHz / 60 Hz).
const FRAME_CYCLES: i64 = 29_780;

pub struct Snes {
    pub rom: Vec<u8>,
    pub wram: Vec<u8>,
    /// What RDNMI (`$4210`) returns next; it flips on every read so a ROM's
    /// wait for vblank always ends.
    vblank: bool,
    vmain: u8,
    /// NMITIMEN (`$4200`): bit 7 enables the vblank NMI.
    nmitimen: u8,
    /// Clock cycles until the next vblank NMI edge.
    frame_countdown: i64,
    nmi_edge: bool,
    vram_address: u16,
    /// The low byte of each VRAM word (the test ROMs print ASCII there).
    pub vram: Vec<u8>,
}

impl Snes {
    pub fn new(rom: Vec<u8>) -> Self {
        Snes {
            rom,
            wram: vec![0; 1 << 17],
            vblank: false,
            vmain: 0,
            nmitimen: 0,
            frame_countdown: FRAME_CYCLES,
            nmi_edge: false,
            vram_address: 0,
            vram: vec![0; 1 << 16],
        }
    }

    /// Is `addr` in WRAM, and where?
    fn wram_index(addr: u32) -> Option<usize> {
        let (bank, offset) = ((addr >> 16) as u8, (addr & 0xFFFF) as usize);
        match bank {
            0x7E | 0x7F => Some(usize::from(bank - 0x7E) << 16 | offset),
            0x00..=0x3F | 0x80..=0xBF if offset < 0x2000 => Some(offset),
            _ => None,
        }
    }

    fn rom_index(&self, addr: u32) -> Option<usize> {
        let (bank, offset) = ((addr >> 16) as usize, (addr & 0xFFFF) as usize);
        let in_rom = matches!(bank, 0x00..=0x3F | 0x80..=0xBF | 0x40..=0x6F | 0xC0..=0xFF)
            && offset >= 0x8000;
        in_rom.then(|| ((bank & 0x3F) * 0x8000 + (offset - 0x8000)) % self.rom.len())
    }

    /// The zero-terminated string written to VRAM word address `address`.
    pub fn text_at(&self, address: usize) -> String {
        self.vram[address..]
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| char::from(b))
            .collect()
    }

    /// The text on screen: the 32 x 32 map at VRAM word `$7C00` (krom's ROMs put BG1 there) as lines, blanks dropped.
    pub fn screen(&self) -> String {
        (0..32)
            .map(|row| {
                let start = 0x7C00 + row * 32;
                self.vram[start..start + 32]
                    .iter()
                    .map(|&b| if b == 0 { ' ' } else { char::from(b) })
                    .collect::<String>()
            })
            .filter(|line| !line.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// All the VRAM bytes as text (zero bytes as spaces), to search for words.
    pub fn vram_text(&self) -> String {
        self.vram
            .iter()
            .map(|&b| if b == 0 { ' ' } else { char::from(b) })
            .collect()
    }
}

impl Snes {
    /// Called after every CPU step with the cycles it took: once a frame, if NMI is
    /// enabled, a vblank NMI edge arrives.
    pub fn advance(&mut self, cycles: u64) {
        self.frame_countdown -= cycles as i64;
        if self.frame_countdown <= 0 {
            self.frame_countdown += FRAME_CYCLES;
            if self.nmitimen & 0x80 != 0 {
                self.nmi_edge = true;
            }
        }
    }
}

impl Bus for Snes {
    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }

    fn read(&mut self, addr: u32) -> u8 {
        if let Some(i) = Self::wram_index(addr) {
            return self.wram[i];
        }
        if let Some(i) = self.rom_index(addr) {
            return self.rom[i];
        }
        if addr & 0xFFFF == 0x4210 {
            self.vblank = !self.vblank;
            // Bit 7 is the NMI flag, bits 6-4 are open bus (the address high byte, $42, so
            // bit 6 is set: a `bit $4210` sets V) and bits 3-0 the CPU version.
            return if self.vblank { 0xC2 } else { 0x42 };
        }
        0
    }

    fn write(&mut self, addr: u32, value: u8) {
        if let Some(i) = Self::wram_index(addr) {
            self.wram[i] = value;
            return;
        }
        match addr & 0xFFFF {
            0x4200 => self.nmitimen = value,
            0x2115 => self.vmain = value,
            0x2116 => self.vram_address = self.vram_address & 0xFF00 | u16::from(value),
            0x2117 => self.vram_address = self.vram_address & 0x00FF | u16::from(value) << 8,
            0x2118 => {
                self.vram[usize::from(self.vram_address)] = value;
                if self.vmain & 0x80 == 0 {
                    self.vram_address = self.vram_address.wrapping_add(1);
                }
            }
            0x2119 if self.vmain & 0x80 != 0 => {
                self.vram_address = self.vram_address.wrapping_add(1);
            }
            _ => {}
        }
    }
}
