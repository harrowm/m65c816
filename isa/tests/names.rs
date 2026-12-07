use m65c816_isa::names::{ALIASES, Resolved, lookup};
use m65c816_isa::opcodes::{Mnemonic, Mode, OPCODES, opcode_for};

#[test]
fn all_is_in_declaration_order_and_names_match_debug() {
    for (i, m) in Mnemonic::ALL.into_iter().enumerate() {
        assert_eq!(m as usize, i);
        assert_eq!(m.as_str(), format!("{m:?}"));
        assert_eq!(m.to_string(), m.as_str());
    }
}

#[test]
fn every_mnemonic_in_the_table_is_in_all() {
    for (m, _) in OPCODES {
        assert!(Mnemonic::ALL.contains(&m));
    }
    // And every one of them is used: there are 92 mnemonics on the 65C816.
    for m in Mnemonic::ALL {
        assert!(OPCODES.iter().any(|&(x, _)| x == m), "{m}");
    }
    assert_eq!(Mnemonic::ALL.len(), 92);
}

#[test]
fn parse_ignores_case_and_rejects_junk() {
    assert_eq!(Mnemonic::parse("lda"), Some(Mnemonic::LDA));
    assert_eq!(Mnemonic::parse("LdA"), Some(Mnemonic::LDA));
    assert_eq!(Mnemonic::parse("XCE"), Some(Mnemonic::XCE));
    assert_eq!(Mnemonic::parse("ld"), None);
    assert_eq!(Mnemonic::parse("ldaa"), None);
    assert_eq!(Mnemonic::parse(""), None);
    assert_eq!(Mnemonic::parse("INA"), None); // an alias, not a mnemonic
    for m in Mnemonic::ALL {
        assert_eq!(Mnemonic::parse(m.as_str()), Some(m));
    }
}

#[test]
fn aliases_resolve() {
    let r = |name| lookup(name);
    assert_eq!(
        r("lda"),
        Some(Resolved {
            mnemonic: Mnemonic::LDA,
            mode: None
        })
    );
    assert_eq!(
        r("ina"),
        Some(Resolved {
            mnemonic: Mnemonic::INC,
            mode: Some(Mode::Accumulator)
        })
    );
    assert_eq!(
        r("DEA"),
        Some(Resolved {
            mnemonic: Mnemonic::DEC,
            mode: Some(Mode::Accumulator)
        })
    );
    assert_eq!(r("blt").unwrap().mnemonic, Mnemonic::BCC);
    assert_eq!(r("BGE").unwrap().mnemonic, Mnemonic::BCS);
    assert_eq!(r("swa").unwrap().mnemonic, Mnemonic::XBA);
    assert_eq!(r("tad").unwrap().mnemonic, Mnemonic::TCD);
    assert_eq!(r("tda").unwrap().mnemonic, Mnemonic::TDC);
    assert_eq!(r("tas").unwrap().mnemonic, Mnemonic::TCS);
    assert_eq!(r("tsa").unwrap().mnemonic, Mnemonic::TSC);
    assert_eq!(r("cpa").unwrap().mnemonic, Mnemonic::CMP);
    assert_eq!(r("jmpl").unwrap().mnemonic, Mnemonic::JML);
    assert_eq!(r("jsrl").unwrap().mnemonic, Mnemonic::JSL);
    assert_eq!(r("nope"), None);
    assert_eq!(r(""), None);
}

#[test]
fn aliases_never_shadow_real_mnemonics() {
    for (alias, target, _) in ALIASES {
        assert_eq!(Mnemonic::parse(alias), None, "{alias}");
        assert!(Mnemonic::ALL.contains(&target));
    }
}

#[test]
fn reverse_lookup() {
    assert_eq!(opcode_for(Mnemonic::LDA, Mode::ImmediateM), Some(0xA9));
    assert_eq!(opcode_for(Mnemonic::JSL, Mode::Long), Some(0x22));
    assert_eq!(opcode_for(Mnemonic::STA, Mode::ImmediateM), None);
    for op in 0..=255u8 {
        let (m, d) = OPCODES[op as usize];
        assert_eq!(opcode_for(m, d), Some(op));
    }
}
