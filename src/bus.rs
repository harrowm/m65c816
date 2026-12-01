//! The bus: the only way the CPU talks to the rest of the machine.
//!
//! Every clock cycle of the 65C816 is one bus cycle, and the core makes the
//! same ones, in the same order, as the chip: each call to a method here is
//! one clock. A machine can therefore advance its video, timers and sound
//! inside these methods and stay in step with the processor.
//!
//! You must implement [`read`](Bus::read) and [`write`](Bus::write). The
//! other methods say what *kind* of cycle this is (the chip's `VDA`, `VPA`,
//! `VPB` and `MLB` pins). They default to `read`/`write`, so a plain machine
//! ignores them; a machine that needs them (a SNES or Apple IIGS picks the
//! speed of a cycle from them) overrides them.
//!
//! One method is **not** optional in spirit: [`idle`](Bus::idle). The chip
//! has many cycles in which it uses no bus; the default does nothing, so a
//! machine that ticks its devices inside `read` and `write` must override
//! `idle` to tick as well, or its timing will drift.

use alloc::boxed::Box;

/// A 24-bit address bus (16 MiB) with 8-bit data.
pub trait Bus {
    /// A data read (`VDA` high).
    fn read(&mut self, addr: u32) -> u8;

    /// A data write (`VDA` high).
    fn write(&mut self, addr: u32, value: u8);

    /// A cycle in which the chip does not use the bus (`VDA` and `VPA` low).
    /// `addr` is what the address pins show, which is not valid data.
    fn idle(&mut self, addr: u32) {
        let _ = addr;
    }

    /// The read that fetches an opcode (`VDA` and `VPA` high, `SYNC`).
    fn read_opcode(&mut self, addr: u32) -> u8 {
        self.read(addr)
    }

    /// A read of an instruction's operand bytes (`VPA` high).
    fn read_program(&mut self, addr: u32) -> u8 {
        self.read(addr)
    }

    /// A read of an interrupt vector (`VPB` low).
    fn read_vector(&mut self, addr: u32) -> u8 {
        self.read(addr)
    }

    /// A read during a read-modify-write instruction (`MLB` low).
    fn read_locked(&mut self, addr: u32) -> u8 {
        self.read(addr)
    }

    /// A write during a read-modify-write instruction (`MLB` low).
    fn write_locked(&mut self, addr: u32, value: u8) {
        self.write(addr, value);
    }

    /// The internal cycle of a read-modify-write instruction in emulation
    /// mode, in which the chip writes the unmodified value back (`VDA` and
    /// `VPA` low, `RWB` low, `MLB` low). The default treats it as an idle
    /// cycle; a machine that cares can see the write here.
    fn idle_write_locked(&mut self, addr: u32, value: u8) {
        self.idle(addr);
        let _ = value;
    }

    /// Is the (level-triggered, active) IRQ line being held asserted? The CPU
    /// asks once per instruction, just before its last cycle.
    fn irq_asserted(&mut self) -> bool {
        false
    }

    /// Has a falling edge occurred on the NMI line since the last call?
    /// Implementations must clear their "edge seen" flag when it is read.
    fn take_nmi_edge(&mut self) -> bool {
        false
    }

    /// Is the `RDY` pin high? While it is low the processor waits instead of
    /// starting its next cycle; unlike the NMOS 6502 the 65C816 also waits
    /// on write cycles. Each cycle it waits is one clock, reported to
    /// [`stalled`](Bus::stalled).
    fn rdy(&mut self) -> bool {
        true
    }

    /// A clock cycle in which the processor waited because `rdy` was low. It
    /// is waiting to do the cycle at `addr`, a write if `write`. The default
    /// repeats a read, which also makes time pass in a machine that ticks in
    /// `read`.
    fn stalled(&mut self, addr: u32, write: bool) {
        let _ = write;
        self.read(addr);
    }
}

/// A flat 16 MiB of RAM with no devices. Handy for tests.
pub struct RamBus {
    pub memory: Box<[u8; 1 << 24]>,
}

impl RamBus {
    pub fn new() -> Self {
        RamBus {
            // Built as a slice and converted, so the 16 MiB never sits on the stack.
            memory: alloc::vec![0u8; 1 << 24]
                .into_boxed_slice()
                .try_into()
                .expect("the length is 1 << 24"),
        }
    }
}

impl Default for RamBus {
    fn default() -> Self {
        Self::new()
    }
}

impl Bus for RamBus {
    fn read(&mut self, addr: u32) -> u8 {
        self.memory[(addr & 0xFF_FFFF) as usize]
    }

    fn write(&mut self, addr: u32, value: u8) {
        self.memory[(addr & 0xFF_FFFF) as usize] = value;
    }
}
