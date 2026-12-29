//! Where the mains comes in, what nothing feeds, and a supply assumed for a trial.

use ecad_electrical::circuits::simulation::read::{Assumed, read_with};

use super::*;

const THREE: Supply = Supply::Ac3 { line_to_line: V(400.0), line_to_neutral: Some(V(230.0)), frequency: None };

/// The names of the lines and returns of each mains of `read`.
fn mains(doc: &Document, read: &Read) -> Vec<Vec<String>> {
    let name = |p| doc.settings().wiring.potential_name(p);
    read.circuit.mains.iter().map(|m| m.lines.iter().map(|l| name(l.potential)).collect()).collect()
}

fn unfed(doc: &Document, read: &Read) -> Vec<String> {
    read.unfed.iter().map(|p| doc.settings().wiring.potential_name(*p)).collect()
}

/// L1 to L3 and N drawn with no supply typed: a motor on the lines, and a supply for 24V and 0V on L1 and N.
fn no_supply() -> Board {
    let mut b = Board::new();
    let (motor, psu, lamp) = (b.place(1, K::Motor3), b.place(1, K::Psu), b.place(1, K::Lamp));
    for (name, at) in [("L1", (motor, "U1")), ("L2", (motor, "V1")), ("L3", (motor, "W1")), ("L1", (psu, "L")), ("N", (psu, "N"))] {
        b.arrow_to(1, name, at);
    }
    b.wire(1, &[(psu, "+"), (lamp, "X1")]);
    b.wire(1, &[(psu, "-"), (lamp, "X2")]);
    b.carries((lamp, "X1"), "24V");
    b.carries((lamp, "X2"), "0V");
    b
}

#[test]
fn what_nothing_feeds_is_told_and_a_supply_can_be_assumed_for_it() {
    let doc = no_supply().finish();
    let plain = read(&doc);
    assert_eq!((mains(&doc, &plain), unfed(&doc, &plain)), (Vec::new(), ["L1", "L2", "L3"].map(String::from).to_vec()));
    assert_eq!(read_with(&doc, &Assumed::default()), plain);
    let before = doc.clone();
    let tried = read_with(&doc, &Assumed { incoming: Some(THREE) });
    assert_eq!(doc, before, "the project stays as it is");
    assert_eq!(mains(&doc, &tried), [["L1", "L2", "L3", "N"].map(String::from).to_vec()], "0V is the supply's own return");
    assert!(tried.unfed.is_empty());
    let [l1, l2, ..] = tried.circuit.mains[0].lines.as_slice() else { panic!("two lines") };
    assert!((apart(l1.volts, l2.volts) - 400.0).abs() < 1e-9);
}

#[test]
fn a_supply_assumed_is_that_of_what_follows_the_incoming_one() {
    let mut b = no_supply();
    for name in ["L1", "N"] {
        b.potential(name, |p| p.follows_incoming = true);
    }
    let doc = b.finish();
    assert_eq!(unfed(&doc, &read(&doc)), ["L1", "L2", "L3"]);
    let one = Supply::Ac1 { line_to_neutral: V(230.0), line_to_line: None, frequency: None };
    let tried = read_with(&doc, &Assumed { incoming: Some(one) });
    assert_eq!((mains(&doc, &tried), unfed(&doc, &tried)), (vec![vec!["L1".to_string(), "N".into()]], vec!["L2".to_string(), "L3".into()]));
}

/// L1 is named only behind a main switch or a breaker: it comes in at the terminal ahead of it.
#[test]
fn a_mains_named_only_behind_its_switch_comes_in_ahead_of_it() {
    for key in [K::Isolator3, K::Mcb1, K::Rcd2] {
        for seed in 1..=4 {
            let mut b = Board::seeded(seed);
            b.incoming();
            let x = b.terminal(1, K::TerminalBlock2, None, "1");
            let switch = b.place(1, key);
            let lamp = b.place(1, K::Lamp);
            let again = b.place(2, K::Lamp);
            b.wire(1, &[(x, "1"), (switch, "1")]);
            b.wire(1, &[(switch, "2"), (lamp, "X1")]);
            b.carries((lamp, "X1"), "L1");
            b.arrow_to(2, "L1", (again, "X1"));
            let t = Tested::of(b);
            let l1 = t.potential("L1").unwrap();
            assert!(t.joined(l1, t.at((switch, "1"))), "{key} {seed}: it comes in ahead");
            assert!(!t.joined(l1, t.at((lamp, "X1"))) && !t.joined(l1, t.at((again, "X1"))), "{key} {seed}: and only through the switch");
            assert!(t.joined(t.at((lamp, "X1")), t.at((again, "X1"))), "{key} {seed}: L1 on page 2 is what is behind it");
        }
    }
}

#[test]
fn what_a_switch_leads_to_is_not_ahead_of_it() {
    let mut b = Board::new();
    b.incoming();
    let switch = b.place(1, K::Isolator3);
    b.arrow_to(1, "L1", (switch, "1"));
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(switch, "2"), (x, "1")]);
    let t = Tested::of(b);
    let l1 = t.potential("L1").unwrap();
    // The arrow is drawn below the switch and above the terminal.
    assert!(t.joined(l1, t.at((switch, "1"))) && !t.joined(l1, t.at((switch, "2"))));
}

/// 1L1 is what a breaker makes of L1: with no supply it is dead because L1 is.
#[test]
fn a_line_past_a_breaker_of_an_unfed_one_is_not_told_beside_it() {
    let mut b = no_supply();
    let (breaker, lamp) = (b.place(2, K::Mcb1), b.place(2, K::Lamp));
    b.arrow_to(2, "L1", (breaker, "1"));
    b.wire(2, &[(breaker, "2"), (lamp, "X1")]);
    b.potential("1L1", |p| p.kind = Some(PotentialKind::Line));
    b.carries((lamp, "X1"), "1L1");
    let doc = b.finish();
    assert_eq!(unfed(&doc, &read(&doc)), ["L1", "L2", "L3"]);
    let tried = read_with(&doc, &Assumed { incoming: Some(THREE) });
    assert_eq!((mains(&doc, &tried).concat().join(" "), unfed(&doc, &tried).len()), ("L1 L2 L3 N".to_string(), 0));
}
