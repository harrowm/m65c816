//! Where the chips differ. The one difference we know of between the WDC W65C816S and the
//! Ricoh 5A22 is the high byte of a `(dp,X)` pointer in emulation mode when the low byte of D
//! is not zero.

use m65c816::{AnyCpu, Cpu, Model, RamBus, Ricoh5A22, Variant, W65C802, W65C816};

/// The example from the `cputest` README: E=1, D=$011A, X=$EE, `lda ($F7,X)`. The pointer's
/// low byte is at $F7+$11A+$EE = $02FF. The 5A22 reads the high byte from $0200 (the same
/// page; here that is the opcode, $A1); the WDC chip reads it from $0300 (here $56).
fn lda_dp_x_indirect<V: Variant>() -> u8 {
    let mut bus = RamBus::new();
    bus.memory[0xFFFC] = 0x00; // reset to $0200
    bus.memory[0xFFFD] = 0x02;
    bus.memory[0x0200] = 0xA1; // LDA ($F7,X)
    bus.memory[0x0201] = 0xF7;
    bus.memory[0x02FF] = 0x34; // the pointer's low byte
    bus.memory[0x0300] = 0x56; // the WDC chip's pointer high byte
    bus.memory[0xA134] = 0xAA; // the 5A22's target
    bus.memory[0x5634] = 0xBB; // the WDC chip's target
    let mut cpu = Cpu::<V>::default();
    cpu.reset(&mut bus);
    cpu.regs.d = 0x011A;
    cpu.regs.x = 0x00EE;
    cpu.step(&mut bus);
    cpu.regs.a as u8
}

#[test]
fn dp_x_indirect_pointer_high_byte_differs_between_the_wdc_chip_and_the_ricoh_5a22() {
    assert_eq!(lda_dp_x_indirect::<Ricoh5A22>(), 0xAA, "5A22: same page");
    assert_eq!(lda_dp_x_indirect::<W65C816>(), 0xBB, "WDC: next address");
    assert_eq!(
        lda_dp_x_indirect::<W65C802>(),
        0xBB,
        "the 65C802 is a WDC chip"
    );
}

#[test]
fn every_model_has_a_name_and_runs() {
    for model in Model::ALL {
        assert!(!model.name().is_empty());
        let mut cpu = AnyCpu::new(*model);
        assert_eq!(cpu.model(), *model);
        let mut bus = RamBus::new();
        bus.memory[0xFFFC] = 0x00;
        bus.memory[0xFFFD] = 0x02;
        bus.memory[0x0200] = 0xEA;
        cpu.reset(&mut bus);
        cpu.step(&mut bus);
        assert_eq!(cpu.regs().pc, 0x0201);
    }
    assert_eq!(Model::ALL.len(), 3);
}

// ---- Found by mutation testing: the names and the run-time chip's accessors. ----

#[test]
fn model_names_and_display_are_exact() {
    assert_eq!(Model::Wdc65C816.name(), "WDC 65C816");
    assert_eq!(Model::Wdc65C802.name(), "WDC 65C802");
    assert_eq!(Model::Ricoh5A22.name(), "Ricoh 5A22");
    assert_eq!(Model::Ricoh5A22.to_string(), "Ricoh 5A22");
    assert_eq!(format!("{}", Model::Wdc65C816), "WDC 65C816");
}

#[test]
fn any_cpu_gives_access_to_its_registers_and_cycle_count() {
    for model in Model::ALL {
        let mut cpu = AnyCpu::new(*model);
        assert_eq!(cpu.cycles(), 0, "{model}: a new CPU has run no cycles");
        cpu.regs_mut().a = 0x1234;
        cpu.regs_mut().x = 0x56;
        assert_eq!((cpu.regs().a, cpu.regs().x), (0x1234, 0x56), "{model}");

        let mut bus = RamBus::new();
        bus.memory[0xFFFC] = 0x00;
        bus.memory[0xFFFD] = 0x02;
        bus.memory[0x0200] = 0xEA;
        cpu.reset(&mut bus);
        assert_eq!(cpu.cycles(), 7, "{model}: reset takes 7 cycles");
        cpu.step(&mut bus);
        assert_eq!(cpu.cycles(), 9, "{model}: a NOP takes 2 more");
    }
}
