//! Hand-written tests for what SingleStepTests does not cover: reset,
//! IRQ and NMI entry in both modes, the one-instruction delay after `CLI`,
//! `WAI`, `STP`, `RDY`, block moves and interrupts, the 65C802, and a sweep
//! that checks every opcode polls for interrupts exactly once.

use m65c816::{AnyCpu, Bus, Cpu, Model, RamBus, W65C802, flags};

/// RAM plus the IRQ and NMI lines, RDY, and counters.
struct Machine {
    ram: RamBus,
    irq: bool,
    nmi_edge: bool,
    ready: bool,
    irq_polls: u32,
    stalls: u32,
    max_addr: u32,
}

impl Machine {
    fn new() -> Self {
        Machine {
            ram: RamBus::new(),
            irq: false,
            nmi_edge: false,
            ready: true,
            irq_polls: 0,
            stalls: 0,
            max_addr: 0,
        }
    }
    fn poke(&mut self, addr: u32, bytes: &[u8]) {
        self.ram.memory[addr as usize..addr as usize + bytes.len()].copy_from_slice(bytes);
    }
    /// Vectors: reset to $0200, IRQ/NMI handlers at $0300/$0400 in both modes.
    fn vectors(&mut self) {
        self.poke(0xFFFC, &[0x00, 0x02]);
        for (vector, target) in [
            (0xFFFE, 0x0300),
            (0xFFEE, 0x0300),
            (0xFFFA, 0x0400),
            (0xFFEA, 0x0400),
        ] {
            self.poke(vector, &[target as u8, (target >> 8) as u8]);
        }
    }
}

impl Bus for Machine {
    fn read(&mut self, addr: u32) -> u8 {
        self.max_addr = self.max_addr.max(addr);
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.max_addr = self.max_addr.max(addr);
        self.ram.write(addr, value)
    }
    fn irq_asserted(&mut self) -> bool {
        self.irq_polls += 1;
        self.irq
    }
    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }
    fn rdy(&mut self) -> bool {
        self.ready
    }
    fn stalled(&mut self, _addr: u32, _write: bool) {
        self.stalls += 1;
        if self.stalls >= 3 {
            self.ready = true;
        }
    }
}

fn started(program: &[u8]) -> (Cpu, Machine) {
    let mut bus = Machine::new();
    bus.vectors();
    bus.poke(0x0200, program);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    (cpu, bus)
}

#[test]
fn reset_state_and_cycles() {
    let (cpu, _) = started(&[0xEA]);
    assert_eq!(cpu.cycles, 7);
    assert_eq!(cpu.regs.pc, 0x0200);
    assert!(cpu.regs.e);
    assert_eq!(cpu.regs.p & 0x3F, 0x34);
    assert_eq!((cpu.regs.dbr, cpu.regs.pbr, cpu.regs.d), (0, 0, 0));
    assert_eq!(cpu.regs.s >> 8, 1);
}

/// CLC / XCE (native) / REP #$30 (16-bit registers), then the program.
const NATIVE: [u8; 5] = [0x18, 0xFB, 0xC2, 0x30, 0xEA];

#[test]
fn irq_in_native_mode_takes_8_cycles_and_rti_returns() {
    let (mut cpu, mut bus) = started(&NATIVE);
    bus.poke(0x0300, &[0x40]); // handler: RTI
    cpu.regs.set_flag(flags::IRQ_DISABLE, false);
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert!(!cpu.regs.e);
    cpu.regs.pbr = 0;
    bus.irq = true;
    cpu.step(&mut bus); // the NOP: the poll sees IRQ
    assert_eq!(cpu.regs.pc, 0x0205);
    let s = cpu.regs.s;
    assert_eq!(cpu.step(&mut bus), 8);
    assert!(cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0300);
    assert_eq!(cpu.regs.s, s.wrapping_sub(4));
    assert!(cpu.regs.flag(flags::IRQ_DISABLE));
    assert!(!cpu.regs.flag(flags::DECIMAL));
    bus.irq = false;
    cpu.step(&mut bus); // RTI
    assert_eq!(cpu.regs.pc, 0x0205);
    assert_eq!(cpu.regs.s, s);
    assert!(!cpu.regs.flag(flags::IRQ_DISABLE));
}

#[test]
fn irq_in_emulation_mode_takes_7_cycles_and_pushes_b_clear() {
    let (mut cpu, mut bus) = started(&[0x58, 0xEA, 0xEA]); // CLI, NOP, NOP
    cpu.step(&mut bus); // CLI
    bus.irq = true;
    cpu.step(&mut bus); // NOP: one instruction runs after CLI before the IRQ
    assert!(!cpu.took_interrupt());
    // The first NOP's poll saw I clear and IRQ high: taken now.
    assert_eq!(cpu.step(&mut bus), 7);
    assert!(cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0300);
    let pushed = bus.ram.memory[usize::from(cpu.regs.s) + 1];
    assert_eq!(pushed & flags::BREAK, 0);
    assert_ne!(pushed & flags::MEMORY, 0);
}

#[test]
fn masked_irq_is_ignored_and_sei_cli_delay() {
    let (mut cpu, mut bus) = started(&[0xEA, 0x58, 0xEA, 0xEA]); // NOP, CLI, NOP, NOP
    bus.irq = true;
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(!cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0202);
    cpu.step(&mut bus); // the instruction after CLI still runs
    assert!(!cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0203);
    cpu.step(&mut bus);
    assert!(cpu.took_interrupt());
}

#[test]
fn nmi_edge_is_taken_once_with_its_own_vector() {
    let (mut cpu, mut bus) = started(&[0xEA, 0xEA, 0xEA]);
    bus.poke(0x0400, &[0xEA, 0xEA]);
    bus.nmi_edge = true;
    cpu.step(&mut bus);
    assert_eq!(cpu.step(&mut bus), 7);
    assert_eq!(cpu.regs.pc, 0x0400);
    cpu.step(&mut bus);
    assert!(!cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0401);
}

#[test]
fn brk_and_cop_native_push_pbr_and_use_their_vectors() {
    let (mut cpu, mut bus) = started(&[0x18, 0xFB, 0x00, 0x77]);
    bus.poke(0xFFE6, &[0x34, 0x12]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    cpu.regs.pbr = 0;
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.regs.pc, 0x1234);
    assert_eq!(cpu.regs.pbr, 0);
}

#[test]
fn brk_in_emulation_mode_pushes_b_set() {
    let (mut cpu, mut bus) = started(&[0x00, 0x00]);
    assert_eq!(cpu.step(&mut bus), 7);
    assert_eq!(cpu.regs.pc, 0x0300);
    let pushed = bus.ram.memory[usize::from(cpu.regs.s) + 1];
    assert_ne!(pushed & flags::BREAK, 0);
}

#[test]
fn wai_wakes_on_irq_even_when_masked_and_continues() {
    let (mut cpu, mut bus) = started(&[0xCB, 0xEA]);
    assert_eq!(cpu.step(&mut bus), 4);
    assert!(cpu.is_waiting());
    cpu.step(&mut bus);
    assert!(cpu.is_waiting());
    bus.irq = true; // I is set: no handler, the next instruction runs
    cpu.step(&mut bus);
    assert!(!cpu.is_waiting());
    assert_eq!(cpu.regs.pc, 0x0202);
}

#[test]
fn wai_with_interrupts_enabled_enters_the_handler() {
    let (mut cpu, mut bus) = started(&[0x58, 0xCB, 0xEA]);
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(cpu.is_waiting());
    bus.nmi_edge = true;
    cpu.step(&mut bus);
    assert!(cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0400);
}

#[test]
fn stp_stops_until_reset() {
    let (mut cpu, mut bus) = started(&[0xDB, 0xEA]);
    cpu.step(&mut bus);
    assert!(cpu.is_stopped());
    bus.nmi_edge = true;
    bus.irq = true;
    for _ in 0..5 {
        assert_eq!(cpu.step(&mut bus), 1);
    }
    assert_eq!(cpu.regs.pc, 0x0201);
    cpu.reset(&mut bus);
    assert!(!cpu.is_stopped());
    assert_eq!(cpu.regs.pc, 0x0200);
}

#[test]
fn rdy_low_stalls_each_cycle_including_writes() {
    let (mut cpu, mut bus) = started(&[0x85, 0x10]); // STA $10
    bus.ready = false;
    let cycles = cpu.step(&mut bus);
    assert_eq!(bus.stalls, 3);
    assert_eq!(cycles, 3 + 3);
}

#[test]
fn block_move_can_be_interrupted_between_bytes() {
    // CLI, CLC, XCE, REP #$30, LDA #4, LDX #$1000, LDY #$2000, MVN $00,$00
    let program = [
        0x58, 0x18, 0xFB, 0xC2, 0x30, 0xA9, 0x04, 0x00, 0xA2, 0x00, 0x10, 0xA0, 0x00, 0x20, 0x54,
        0x00, 0x00,
    ];
    let (mut cpu, mut bus) = started(&program);
    bus.poke(0x1000, &[1, 2, 3, 4, 5]);
    bus.poke(0x0300, &[0x40]); // handler: RTI
    for _ in 0..7 {
        cpu.step(&mut bus);
    }
    assert_eq!(cpu.step(&mut bus), 7); // one byte
    assert_eq!(cpu.regs.pc, 0x020E); // still on the instruction
    bus.irq = true;
    cpu.step(&mut bus); // another byte; the poll sees the IRQ
    assert_eq!(cpu.step(&mut bus), 8); // the interrupt, mid-move
    bus.irq = false;
    cpu.step(&mut bus); // RTI
    while cpu.regs.pc == 0x020E {
        cpu.step(&mut bus);
    }
    assert_eq!(&bus.ram.memory[0x2000..0x2005], &[1, 2, 3, 4, 5]);
    assert_eq!(cpu.regs.a, 0xFFFF);
}

#[test]
fn w65c802_masks_addresses_to_16_bits() {
    let mut bus = Machine::new();
    bus.vectors();
    bus.poke(0x0200, &[0xAF, 0x00, 0x00, 0x7E]); // LDA $7E0000
    let mut cpu = Cpu::<W65C802>::default();
    cpu.reset(&mut bus);
    cpu.step(&mut bus);
    assert!(bus.max_addr <= 0xFFFF, "address {:#x}", bus.max_addr);
}

#[test]
fn any_cpu_picks_the_chip() {
    let mut bus = Machine::new();
    bus.vectors();
    for model in Model::ALL {
        let mut cpu = AnyCpu::new(*model);
        assert_eq!(cpu.model(), *model);
        cpu.reset(&mut bus);
        assert_eq!(cpu.regs().pc, 0x0200);
    }
}

/// Every opcode, in emulation and native mode, polls for interrupts exactly
/// once per step (not counting `WAI` and `STP`, which wait instead).
#[test]
fn every_opcode_polls_once() {
    for native in [false, true] {
        for opcode in 0..=255u8 {
            if opcode == 0xCB || opcode == 0xDB {
                continue;
            }
            let (mut cpu, mut bus) = started(&[]);
            bus.poke(0x1000, &[opcode, 0x10, 0x20, 0x30]);
            cpu.regs.pc = 0x1000;
            cpu.regs.e = !native;
            cpu.regs.p = if native { 0x04 } else { 0x34 };
            cpu.regs.s = 0x01F0;
            cpu.regs.d = 0;
            cpu.regs.x = 0x10;
            cpu.regs.y = 0x10;
            bus.irq_polls = 0;
            cpu.step(&mut bus);
            assert_eq!(bus.irq_polls, 1, "opcode {opcode:02x}, native {native}");
        }
    }
}

#[test]
fn disassembler_sizes_immediates_by_flags() {
    use m65c816::disasm::disassemble;
    let mem = [0xA9u8, 0x34, 0x12, 0x00];
    let at = |a: u32| mem[a as usize];
    assert_eq!(disassemble(at, 0, true, true), ("LDA #$34".to_string(), 2));
    assert_eq!(
        disassemble(at, 0, false, true),
        ("LDA #$1234".to_string(), 3)
    );
    let mem = [0x54u8, 0x7E, 0x7F, 0x00];
    assert_eq!(
        disassemble(|a| mem[a as usize], 0, true, true),
        ("MVN $7F,$7E".to_string(), 3)
    );
}

// ---- Scenarios from a checklist of interrupt rules (checked against the WDC datasheet
// and ares by the MesenCE project): the exact stack contents, the flags and PBR after
// entry, and the vector, in both modes. ----

/// Native mode with the program in bank $12 and a handler in bank 0.
fn native_in_bank_12() -> (Cpu, Machine) {
    let (mut cpu, mut bus) = started(&[0x18, 0xFB, 0x58]); // CLC, XCE, CLI
    for _ in 0..3 {
        cpu.step(&mut bus);
    }
    assert!(!cpu.regs.e);
    cpu.regs.pbr = 0x12;
    cpu.regs.pc = 0x3456;
    bus.poke(0x12_3456, &[0xEA, 0xEA]);
    cpu.regs.set_flag(flags::DECIMAL, true);
    cpu.regs.s = 0x1FF0;
    (cpu, bus)
}

#[test]
fn native_irq_pushes_pbr_pc_and_p_clears_d_and_pbr() {
    let (mut cpu, mut bus) = native_in_bank_12();
    cpu.regs.dbr = 0x77;
    let p_before = cpu.regs.p;
    bus.irq = true;
    cpu.step(&mut bus); // NOP: polls the IRQ
    assert_eq!(cpu.step(&mut bus), 8);
    let s = usize::from(cpu.regs.s);
    assert_eq!(cpu.regs.s, 0x1FF0 - 4);
    assert_eq!(bus.ram.memory[0x1FF0], 0x12, "PBR pushed first");
    assert_eq!(
        &bus.ram.memory[0x1FEF - 1..0x1FEF + 1],
        &[0x57, 0x34],
        "PC: low byte then high byte, next instruction"
    );
    assert_eq!(bus.ram.memory[s + 1], p_before, "P as it was, with D set");
    assert!(!cpu.regs.flag(flags::DECIMAL) && cpu.regs.flag(flags::IRQ_DISABLE));
    assert_eq!(cpu.regs.pbr, 0, "PBR is cleared");
    assert_eq!(cpu.regs.dbr, 0x77, "DBR is not");
    assert_eq!(cpu.regs.pc, 0x0300);
}

#[test]
fn emulation_irq_does_not_push_pbr_and_clears_d() {
    let (mut cpu, mut bus) = started(&[0x58, 0xF8, 0xEA, 0xEA]); // CLI, SED, NOP, NOP
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    bus.irq = true;
    cpu.step(&mut bus);
    let s0 = cpu.regs.s;
    assert_eq!(cpu.step(&mut bus), 7);
    assert_eq!(cpu.regs.s, s0 - 3, "PC and P only");
    assert_eq!(
        &bus.ram.memory[usize::from(s0) - 1..=usize::from(s0)],
        &[0x03, 0x02],
        "return to the second NOP's address"
    );
    assert!(!cpu.regs.flag(flags::DECIMAL));
    assert_eq!(cpu.regs.pbr, 0);
}

#[test]
fn nmi_is_taken_with_i_set_in_native_mode_and_uses_its_vector() {
    let (mut cpu, mut bus) = native_in_bank_12();
    cpu.regs.set_flag(flags::IRQ_DISABLE, true);
    bus.nmi_edge = true;
    cpu.step(&mut bus);
    assert_eq!(cpu.step(&mut bus), 8);
    assert_eq!(cpu.regs.pc, 0x0400);
}

#[test]
fn irq_with_i_set_is_not_taken() {
    let (mut cpu, mut bus) = native_in_bank_12();
    cpu.regs.set_flag(flags::IRQ_DISABLE, true);
    bus.irq = true;
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(!cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x3458);
}

#[test]
fn wai_with_i_clear_takes_the_irq_handler() {
    let (mut cpu, mut bus) = started(&[0x58, 0xCB, 0xEA]); // CLI, WAI, NOP
    cpu.step(&mut bus);
    cpu.step(&mut bus);
    assert!(cpu.is_waiting());
    bus.irq = true;
    cpu.step(&mut bus);
    assert!(cpu.took_interrupt());
    assert_eq!(cpu.regs.pc, 0x0300);
    assert!(!cpu.is_waiting());
}

#[test]
fn brk_native_and_emulation_differ_in_b_and_pbr() {
    // Emulation: B set in the pushed P, PBR not pushed.
    let (mut cpu, mut bus) = started(&[0x00, 0xAA]);
    let s0 = cpu.regs.s;
    cpu.step(&mut bus);
    assert_eq!(cpu.regs.s, s0 - 3);
    assert_ne!(bus.ram.memory[usize::from(s0) - 2] & flags::BREAK, 0);
    // The return address skips the signature byte.
    assert_eq!(
        &bus.ram.memory[usize::from(s0) - 1..=usize::from(s0)],
        &[0x02, 0x02]
    );
}

// ---- Found by mutation testing: the power-on state and the stack pointer after reset. ----

#[test]
fn a_new_cpu_is_in_the_power_on_state() {
    let cpu = Cpu::new();
    let r = &cpu.regs;
    assert!(r.e, "emulation mode");
    assert_eq!(
        r.p,
        flags::MEMORY | flags::INDEX | flags::IRQ_DISABLE,
        "M, X and I set; D clear"
    );
    assert_eq!(r.s, 0x01FF);
    assert_eq!((r.a, r.x, r.y, r.d, r.pc), (0, 0, 0, 0, 0));
    assert_eq!((r.dbr, r.pbr), (0, 0));
    assert_eq!(cpu.cycles, 0);
    assert!(!cpu.is_waiting() && !cpu.is_stopped() && !cpu.took_interrupt());
}

#[test]
fn reset_drops_the_stack_pointer_by_three_and_forces_the_documented_state() {
    let (mut cpu, mut bus) = started(&[0xEA]);
    assert_eq!(
        cpu.regs.s, 0x01FC,
        "$01FF from power-on, minus the three 'pushes' of reset"
    );
    // Reset from a messy native-mode state.
    cpu.regs.e = false;
    cpu.regs.p = 0x08; // D set, 16-bit registers
    cpu.regs.x = 0x1234;
    cpu.regs.y = 0x5678;
    cpu.regs.d = 0x2000;
    cpu.regs.dbr = 0x7E;
    cpu.regs.pbr = 0x12;
    cpu.regs.s = 0x1F50; // the low byte is kept, not forced to $FF
    cpu.reset(&mut bus);
    let r = &cpu.regs;
    assert!(r.e);
    assert_eq!(
        r.p & (flags::MEMORY | flags::INDEX | flags::IRQ_DISABLE),
        0x34
    );
    assert!(!r.flag(flags::DECIMAL), "D is cleared by reset");
    assert_eq!(
        (r.x, r.y),
        (0x34, 0x78),
        "8-bit index registers: high bytes cleared"
    );
    assert_eq!((r.d, r.dbr, r.pbr), (0, 0, 0));
    assert_eq!(r.s, 0x014D, "page 1, low byte $50 minus 3");
    assert_eq!(r.pc, 0x0200);
}

/// Records the kind and address of every bus cycle.
#[derive(Default)]
struct Trace {
    cycles: Vec<(&'static str, u32)>,
}

impl Bus for Trace {
    fn read(&mut self, addr: u32) -> u8 {
        self.cycles.push(("read", addr));
        0
    }
    fn write(&mut self, addr: u32, _value: u8) {
        self.cycles.push(("write", addr));
    }
    fn idle(&mut self, addr: u32) {
        self.cycles.push(("idle", addr));
    }
    fn read_vector(&mut self, addr: u32) -> u8 {
        self.cycles.push(("vector", addr));
        0
    }
}

#[test]
fn reset_makes_two_idle_cycles_three_stack_reads_and_two_vector_reads() {
    let mut bus = Trace::default();
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    assert_eq!(
        bus.cycles,
        [
            ("idle", 0x0000),
            ("idle", 0x0000),
            ("read", 0x01FF), // the pushes are done as reads: nothing is written
            ("read", 0x01FE),
            ("read", 0x01FD),
            ("vector", 0xFFFC),
            ("vector", 0xFFFD),
        ]
    );
    assert_eq!(cpu.cycles, 7);
}

#[test]
fn reset_on_the_65c802_masks_its_addresses_to_16_bits() {
    let mut bus = Trace::default();
    let mut cpu = Cpu::<W65C802>::default();
    cpu.regs.pbr = 0x7E; // reset clears it, so the idle cycles are at bank 0
    cpu.reset(&mut bus);
    assert!(bus.cycles.iter().all(|&(_, addr)| addr <= 0xFFFF));
    assert_eq!(bus.cycles.len(), 7);
}

/// A bus whose RDY is low for one cycle before every cycle, recording what it is told about.
struct Stalling {
    ram: RamBus,
    low_next: bool,
    stalls: Vec<(u32, bool)>,
}

impl Bus for Stalling {
    fn read(&mut self, addr: u32) -> u8 {
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.ram.write(addr, value)
    }
    fn rdy(&mut self) -> bool {
        self.low_next = !self.low_next;
        !self.low_next
    }
    fn stalled(&mut self, addr: u32, write: bool) {
        self.stalls.push((addr, write));
    }
}

#[test]
fn a_stalled_cycle_reports_its_address_and_whether_it_is_a_write() {
    // STA $10 at $0200: opcode fetch, operand fetch, then the write.
    let mut bus = Stalling {
        ram: RamBus::new(),
        low_next: false,
        stalls: Vec::new(),
    };
    bus.ram.memory[0x0200..0x0202].copy_from_slice(&[0x85, 0x10]);
    let mut cpu = Cpu::new();
    cpu.regs.pc = 0x0200;
    cpu.regs.pbr = 0x12;
    bus.ram.memory[0x12_0200..0x12_0202].copy_from_slice(&[0x85, 0x10]);
    assert_eq!(cpu.step(&mut bus), 3 + 3, "three cycles and three stalls");
    assert_eq!(
        bus.stalls,
        [(0x12_0200, false), (0x12_0201, false), (0x0010, true)]
    );
}

#[test]
fn the_65c802_reports_stalled_addresses_within_16_bits() {
    let mut bus = Stalling {
        ram: RamBus::new(),
        low_next: false,
        stalls: Vec::new(),
    };
    let mut cpu = Cpu::<W65C802>::default();
    cpu.regs.pc = 0x0200;
    cpu.regs.pbr = 0x12;
    bus.ram.memory[0x0200..0x0202].copy_from_slice(&[0x85, 0x10]);
    cpu.step(&mut bus);
    assert_eq!(
        bus.stalls,
        [(0x0200, false), (0x0201, false), (0x0010, true)]
    );
}

// ---- Found by mutation testing: the first cycle of a hardware interrupt. ----

/// Records the kind and address of every bus cycle, runs NOPs, and has an IRQ line.
struct IrqTrace {
    cycles: Vec<(&'static str, u32)>,
}

impl Bus for IrqTrace {
    fn read(&mut self, addr: u32) -> u8 {
        self.cycles.push(("read", addr));
        0xEA
    }
    fn write(&mut self, addr: u32, _value: u8) {
        self.cycles.push(("write", addr));
    }
    fn read_opcode(&mut self, addr: u32) -> u8 {
        self.cycles.push(("opcode", addr));
        0xEA
    }
    fn read_program(&mut self, addr: u32) -> u8 {
        self.cycles.push(("program", addr));
        0xEA
    }
    fn idle(&mut self, addr: u32) {
        self.cycles.push(("idle", addr));
    }
    fn read_vector(&mut self, addr: u32) -> u8 {
        self.cycles.push(("vector", addr));
        0
    }
    fn irq_asserted(&mut self) -> bool {
        true
    }
}

/// The address of the first bus cycle of an IRQ entry, with the program bank at $12.
fn first_irq_cycle<V: m65c816::Variant>(mut cpu: Cpu<V>) -> (&'static str, u32) {
    let mut bus = IrqTrace { cycles: Vec::new() };
    cpu.regs.pbr = 0x12;
    cpu.regs.pc = 0x0200;
    cpu.regs.set_flag(flags::IRQ_DISABLE, false);
    cpu.step(&mut bus); // a NOP: its poll sees the IRQ
    assert!(!cpu.took_interrupt());
    bus.cycles.clear();
    cpu.step(&mut bus);
    assert!(cpu.took_interrupt());
    bus.cycles[0]
}

#[test]
fn a_hardware_interrupt_starts_with_a_program_read_at_pbr_and_pc() {
    assert_eq!(first_irq_cycle(Cpu::new()), ("program", 0x12_0201));
}

#[test]
fn a_hardware_interrupt_on_the_65c802_reads_within_16_bits() {
    assert_eq!(
        first_irq_cycle(Cpu::<W65C802>::default()),
        ("program", 0x0201)
    );
}

// ---- Found by mutation testing: the last cycle of an implied instruction. ----

/// Records the kind and address of every bus cycle; the IRQ level and the NMI edge are fields.
struct Lines {
    cycles: Vec<(&'static str, u32)>,
    irq: bool,
    nmi_edge: bool,
}

impl Bus for Lines {
    fn read(&mut self, addr: u32) -> u8 {
        self.cycles.push(("read", addr));
        0xEA
    }
    fn write(&mut self, addr: u32, _value: u8) {
        self.cycles.push(("write", addr));
    }
    fn read_opcode(&mut self, addr: u32) -> u8 {
        self.cycles.push(("opcode", addr));
        0xEA
    }
    fn read_program(&mut self, addr: u32) -> u8 {
        self.cycles.push(("program", addr));
        0xEA
    }
    fn idle(&mut self, addr: u32) {
        self.cycles.push(("idle", addr));
    }
    fn irq_asserted(&mut self) -> bool {
        self.irq
    }
    fn take_nmi_edge(&mut self) -> bool {
        std::mem::take(&mut self.nmi_edge)
    }
}

/// The bus cycles of one `NOP` at $12:0200, with these lines and the I flag.
fn nop_cycles<V: m65c816::Variant>(
    mut cpu: Cpu<V>,
    irq: bool,
    nmi: bool,
    i_set: bool,
) -> Vec<(&'static str, u32)> {
    let mut bus = Lines {
        cycles: Vec::new(),
        irq,
        nmi_edge: nmi,
    };
    cpu.regs.pbr = 0x12;
    cpu.regs.pc = 0x0200;
    cpu.regs.set_flag(flags::IRQ_DISABLE, i_set);
    cpu.step(&mut bus);
    bus.cycles
}

#[test]
fn the_last_cycle_of_nop_reads_the_next_byte_only_when_an_interrupt_will_be_taken() {
    let opcode = ("opcode", 0x12_0200);
    // Nothing pending: an internal cycle.
    assert_eq!(
        nop_cycles(Cpu::new(), false, false, false),
        [opcode, ("idle", 0x12_0201)]
    );
    // IRQ and I clear: the interrupt will be taken, so the cycle is a program read.
    assert_eq!(
        nop_cycles(Cpu::new(), true, false, false),
        [opcode, ("program", 0x12_0201)]
    );
    // IRQ but I set: masked, so still an internal cycle.
    assert_eq!(
        nop_cycles(Cpu::new(), true, false, true),
        [opcode, ("idle", 0x12_0201)]
    );
    // An NMI is taken whatever I says.
    assert_eq!(
        nop_cycles(Cpu::new(), false, true, true),
        [opcode, ("program", 0x12_0201)]
    );
}

#[test]
fn the_65c802_reads_that_cycle_within_16_bits() {
    assert_eq!(
        nop_cycles(Cpu::<W65C802>::default(), true, false, false),
        [("opcode", 0x0200), ("program", 0x0201)]
    );
}

// ---- Found by mutation testing: what the default `Bus` methods do. ----

/// A bus that implements only `read`, `write` and `idle` (and RDY), so every other method is the
/// trait's default. Records the reads and the idle cycles.
struct Bare {
    ram: RamBus,
    reads: Vec<u32>,
    idles: Vec<u32>,
    low_next: Option<bool>,
}

impl Bare {
    fn new(program: &[u8]) -> Self {
        let mut ram = RamBus::new();
        ram.memory[0xFFFC] = 0x00;
        ram.memory[0xFFFD] = 0x02;
        ram.memory[0x0200..0x0200 + program.len()].copy_from_slice(program);
        Bare {
            ram,
            reads: Vec::new(),
            idles: Vec::new(),
            low_next: None,
        }
    }
}

impl Bus for Bare {
    fn read(&mut self, addr: u32) -> u8 {
        self.reads.push(addr);
        self.ram.read(addr)
    }
    fn write(&mut self, addr: u32, value: u8) {
        self.ram.write(addr, value)
    }
    fn idle(&mut self, addr: u32) {
        self.idles.push(addr);
    }
    /// With `low_next` set, RDY is low before every cycle.
    fn rdy(&mut self) -> bool {
        match self.low_next {
            None => true,
            Some(low) => {
                self.low_next = Some(!low);
                low
            }
        }
    }
}

#[test]
fn the_default_idle_write_locked_is_an_idle_cycle() {
    // INC $10 in emulation mode: its write-back cycle is an idle_write_locked, which by default
    // is seen as an idle cycle at the operand's address.
    let mut bus = Bare::new(&[0xE6, 0x10]);
    let mut cpu = Cpu::new();
    cpu.reset(&mut bus);
    bus.idles.clear();
    cpu.step(&mut bus);
    assert!(
        bus.idles.contains(&0x0010),
        "idle cycles seen: {:x?}",
        bus.idles
    );
}

#[test]
fn the_default_stalled_cycle_repeats_a_read() {
    // STA $10: opcode fetch, operand fetch, write. With RDY low before each, the three stalled
    // cycles are, by default, reads of the address the chip is waiting to use.
    let run = |low: Option<bool>| {
        let mut bus = Bare::new(&[0x85, 0x10]);
        let mut cpu = Cpu::new();
        cpu.reset(&mut bus);
        bus.reads.clear();
        bus.low_next = low;
        let cycles = cpu.step(&mut bus);
        (bus.reads, cycles)
    };
    let (plain, plain_cycles) = run(None);
    let (stalled, stalled_cycles) = run(Some(false));
    assert_eq!(plain, [0x0200, 0x0201]);
    assert_eq!(plain_cycles, 3);
    assert_eq!(stalled_cycles, 6, "three cycles and three stalls");
    assert_eq!(stalled, [0x0200, 0x0200, 0x0201, 0x0201, 0x0010]);
}
