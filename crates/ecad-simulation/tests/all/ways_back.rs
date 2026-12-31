//! The way back to a supply: which 0 V belongs to which, and a line that is joined to earth.

use std::collections::BTreeSet;

use ecad_electrical::checks::placeholders;
use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialKind as P;
use ecad_model::geometry::units::{Amps, Volts};
use ecad_model::objects::devices::{self, Protection};
use ecad_model::{ConnectionPointId, DeviceId, PotentialId};
use ecad_simulation::read::{Doubt, Is};
use ecad_simulation::run::{Act, State};

use super::grey::Tried;
use super::reader::Board;

const DC: Supply = Supply::Dc { nominal: Volts(24.0) };

fn potential(b: &mut Board, name: &'static str, kind: P, supply: Option<Supply>) {
    b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(kind), supply, false));
}

/// A lamp from potential `from` to potential `to`.
fn lamp(b: &mut Board, from: &str, to: &str) -> DeviceId {
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, from, (lamp, "X1"));
    b.arrow_to(1, to, (lamp, "X2"));
    lamp
}

impl Tried {
    /// What is told of the ways back, in words.
    fn told(&self) -> Vec<String> {
        self.read.doubts.iter().map(|d| d.sentence(|name| self.called(name)).english()).collect()
    }
}

/// 24V_A and 24V_B come in by arrows, each with a 0 V of its own.
fn two_supplies(edit: impl FnOnce(&mut Board)) -> (Tried, [DeviceId; 3]) {
    let mut b = Board::new();
    for (line, back) in [("24V_A", "0V_A"), ("24V_B", "0V_B")] {
        potential(&mut b, line, P::DcPlus, Some(DC));
        potential(&mut b, back, P::Dc0V, None);
    }
    let lamps = [("24V_A", "0V_A"), ("24V_B", "0V_B"), ("24V_A", "0V_B")].map(|(from, to)| lamp(&mut b, from, to));
    edit(&mut b);
    (Tried::of(&b.finish(), "{}"), lamps)
}

/// Each supply comes in at a terminal strip of its own, which its line and its 0 V are typed as fed by.
fn typed(b: &mut Board) {
    for (page, line, back) in [(2, "24V_A", "0V_A"), (3, "24V_B", "0V_B")] {
        let x = b.terminal(page, K::TerminalBlock2, None, "1");
        b.terminal(page, K::TerminalBlock2, Some(x), "2");
        b.arrow_to(page, line, (x, "1"));
        b.arrow_to(page, back, (x, "2"));
        for name in [line, back] {
            b.potential(name, move |p| p.fed_by = Some(x));
        }
    }
}

/// Nothing says which 0 V is whose: it is told of both lines, with the names of both.
#[test]
fn two_supplies_with_a_0v_each_that_nothing_tells_apart_are_told() {
    let (t, lamps) = two_supplies(|_| {});
    assert_eq!([lamps[0], lamps[1]].map(|h| t.state(h)), [State::Lit; 2]);
    let told = t.told();
    assert_eq!(told.len(), 2, "{told:?}");
    for (told, line) in told.iter().zip(["24V_A", "24V_B"]) {
        assert!([line, "0V_A", "0V_B"].iter().all(|name| told.contains(name)), "{told}");
    }
    // One typed with the voltage and the other not does not say it either.
    let (t, _) = two_supplies(|b| b.potential("0V_A", |p| p.supply = Some(DC)));
    assert_eq!(t.told().len(), 2, "{:?}", t.told());
}

#[test]
fn a_lamp_from_one_supply_to_the_0v_of_another_is_dead_without_a_link() {
    let (lit, off) = (State::Lit, State::Off);
    let (t, lamps) = two_supplies(typed);
    assert_eq!((lamps.map(|h| t.state(h)), t.told()), ([lit, lit, off], vec![]));
    // The two 0 V on one terminal.
    let (t, lamps) = two_supplies(|b| {
        typed(b);
        let x = b.terminal(1, K::TerminalBlock2, None, "1");
        b.arrow_to(1, "0V_A", (x, "1"));
        b.arrow_to(1, "0V_B", (x, "1"));
    });
    assert_eq!((lamps.map(|h| t.state(h)), t.told()), ([lit; 3], vec![]));
    // The two 0 V by the closed contact of a button.
    let mut link = None;
    let (mut t, lamps) = two_supplies(|b| {
        typed(b);
        let button = b.place(1, K::Pbnc);
        b.arrow_to(1, "0V_A", (button, "11"));
        b.arrow_to(1, "0V_B", (button, "12"));
        link = Some(button);
    });
    assert_eq!(lamps.map(|h| t.state(h)), [lit; 3]);
    t.act(Act::Press, link.unwrap());
    assert_eq!(lamps.map(|h| t.state(h)), [lit, lit, off]);
}

/// What the table says of the voltage tells them apart too.
#[test]
fn a_0v_with_the_supply_of_its_line_typed_belongs_to_that() {
    let twelve = Supply::Dc { nominal: Volts(12.0) };
    for typed_both in [false, true] {
        let (t, lamps) = two_supplies(|b| {
            b.potential("24V_B", move |p| p.supply = Some(twelve));
            b.potential("0V_A", |p| p.supply = Some(DC));
            b.potential("0V_B", move |p| p.supply = typed_both.then_some(twelve));
        });
        assert_eq!((lamps.map(|h| t.state(h)), t.told()), ([State::Lit, State::Lit, State::Off], vec![]), "{typed_both}");
    }
}

/// 24V_A and 0V_A are the outputs of a power supply that is drawn; 24V_B comes in.
#[test]
fn a_0v_that_a_drawn_supply_makes_belongs_to_that() {
    let (t, lamps) = two_supplies(|b| {
        b.incoming();
        let psu = b.place(3, K::Psu);
        b.arrow_to(3, "L1", (psu, "L"));
        b.arrow_to(3, "N", (psu, "N"));
        b.arrow_to(3, "24V_A", (psu, "+"));
        b.arrow_to(3, "0V_A", (psu, "-"));
    });
    assert_eq!((lamps.map(|h| t.state(h)), t.told()), ([State::Lit, State::Lit, State::Off], vec![]));
}

/// One supply with two 0 V: there is nothing to mix up.
#[test]
fn two_0v_of_the_only_supply_are_one_and_nothing_is_told() {
    let mut b = Board::new();
    b.dc_24v();
    potential(&mut b, "0V_ANALOGUE", P::Dc0V, None);
    let lamps = ["0V", "0V_ANALOGUE"].map(|back| lamp(&mut b, "24V", back));
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!((lamps.map(|h| t.state(h)), t.told()), ([State::Lit; 2], vec![]));
}

// ---- A line on earth.

/// How the neutral is joined to earth.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Bond {
    No,
    /// Drawn on one terminal, and marked there.
    DrawnAndMarked,
    /// Marked at a terminal with the neutral alone.
    MarkedOnly,
}

/// L1 through a breaker of 6 A, with a lamp to N and a button to PE.
fn earthed_by_a_button(bond: Bond) -> (Tried, [DeviceId; 3]) {
    let mut b = Board::new();
    b.incoming();
    b.potential("PE", |p| p.kind = Some(P::Earth));
    let (breaker, button) = (breaker(&mut b), b.place(1, K::Pbno));
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, "L1", (breaker, "1"));
    b.wire(1, &[(breaker, "2"), (lamp, "X1"), (button, "13")]);
    b.arrow_to(1, "N", (lamp, "X2"));
    b.arrow_to(1, "PE", (button, "14"));
    if bond != Bond::No {
        let x = b.terminal(1, K::TerminalBlock2, None, "1");
        b.arrow_to(1, "N", (x, "1"));
        if bond == Bond::DrawnAndMarked {
            b.arrow_to(1, "PE", (x, "1"));
        }
        let at = b.point((x, "1"));
        b.edit(move |p| p.settings.wiring.neutral_earth_bond = Some(at));
    }
    (Tried::of(&b.finish(), "{}"), [breaker, lamp, button])
}

fn breaker(b: &mut Board) -> DeviceId {
    let breaker = b.place(1, K::Mcb1);
    b.set(breaker, |t| {
        *t = ecad_model::DeviceType::Protection(Protection::Mcb(devices::Breaker { rated_current: Some(Amps(6.0)), ..Default::default() }));
    });
    breaker
}

#[test]
fn a_phase_on_earth_trips_its_breaker_where_the_bond_is_marked() {
    for bond in [Bond::DrawnAndMarked, Bond::MarkedOnly] {
        let (mut t, [breaker, lamp, button]) = earthed_by_a_button(bond);
        assert_eq!((t.state(breaker), t.state(lamp), t.told()), (State::On, State::Lit, vec![]), "{bond:?}");
        t.act(Act::Press, button);
        assert_eq!((t.state(breaker), t.state(lamp)), (State::Tripped, State::Off), "{bond:?}");
        assert!(t.run.has_mains(0), "{bond:?}");
    }
}

#[test]
fn with_no_bond_marked_a_phase_on_earth_is_told() {
    let (mut t, [breaker, lamp, button]) = earthed_by_a_button(Bond::No);
    t.act(Act::Press, button);
    assert_eq!((t.state(breaker), t.state(lamp)), (State::On, State::Lit));
    let told = t.told();
    let meets = format!("{}:14", t.name(button));
    assert!(matches!(told.as_slice(), [one] if one.contains("L1") && one.contains(&meets)), "{told:?}, {meets}");
}

/// Line `line` through a breaker of 6 A onto one terminal with PE. `joined`: the ways back on another terminal with PE; that of N is marked.
fn wired_to_earth(line: &'static str, joined: &[&'static str]) -> (Tried, DeviceId) {
    let mut b = Board::new();
    b.incoming();
    b.potential("PE", |p| p.kind = Some(P::Earth));
    b.dc_24v();
    let breaker = breaker(&mut b);
    let strip = b.terminal(1, K::TerminalBlock2, None, "1");
    b.arrow_to(1, line, (breaker, "1"));
    b.wire(1, &[(breaker, "2"), (strip, "1")]);
    b.arrow_to(1, "PE", (strip, "1"));
    for (line, back) in [("L1", "N"), ("24V", "0V")] {
        lamp(&mut b, line, back);
    }
    for back in joined {
        let x = b.terminal(2, K::TerminalBlock2, None, "1");
        b.arrow_to(2, back, (x, "1"));
        b.arrow_to(2, "PE", (x, "1"));
        if *back == "N" {
            let at = b.point((x, "1"));
            b.edit(move |p| p.settings.wiring.neutral_earth_bond = Some(at));
        }
    }
    (Tried::of(&b.finish(), "{}"), breaker)
}

/// A bond of the AC side says nothing of a DC supply, and a 0 V on earth nothing of the AC side.
#[test]
fn a_line_on_earth_trips_only_where_its_own_way_back_is_on_earth_too() {
    for (line, back, other) in [("L1", "N", "0V"), ("24V", "0V", "N")] {
        for joined in [vec![], vec![other], vec![back], vec!["N", "0V"]] {
            let (t, breaker) = wired_to_earth(line, &joined);
            let case = format!("{line}, on earth: {joined:?}");
            let told = t.told();
            if joined.contains(&back) {
                assert_eq!((t.state(breaker), told), (State::Tripped, vec![]), "{case}");
                continue;
            }
            assert_eq!(t.state(breaker), State::On, "{case}");
            assert!(matches!(told.as_slice(), [one] if one.starts_with(&format!("{line} meets earth at (no tag):1,"))), "{case}: {told:?}");
        }
    }
}

/// Out of a power supply: its + has the name of its line, or that of its point where the line has none.
#[test]
fn the_plus_of_a_power_supply_on_earth_is_told_unless_its_minus_is_on_earth_too() {
    for (named, joined) in [(true, false), (false, false), (true, true)] {
        let mut b = Board::new();
        b.incoming();
        b.potential("PE", |p| p.kind = Some(P::Earth));
        let psu = b.place(1, K::Psu);
        b.arrow_to(1, "L1", (psu, "L"));
        b.arrow_to(1, "N", (psu, "N"));
        let button = b.place(1, K::Pbno);
        b.wire(1, &[(psu, "+"), (button, "13")]);
        b.arrow_to(1, "PE", (button, "14"));
        if named {
            potential(&mut b, "24V", P::DcPlus, None);
            b.carries((button, "13"), "24V");
        }
        if joined {
            b.arrow_to(1, "PE", (psu, "-"));
        }
        let t = Tried::of(&b.finish(), "{}");
        let line = if named { "24V".to_string() } else { format!("{}:+", t.name(psu)) };
        let told = t.told();
        assert_eq!(told.len(), usize::from(!joined), "{told:?}");
        assert!(told.iter().all(|one| one.contains(&line)), "{told:?}, {line}");
    }
}

/// A lamp between a line and earth joins nothing, and what is only drawn beside earth neither.
#[test]
fn nothing_is_told_of_a_circuit_that_meets_no_earth() {
    let mut b = Board::new();
    b.incoming();
    b.potential("PE", |p| p.kind = Some(P::Earth));
    lamp(&mut b, "L1", "N");
    lamp(&mut b, "L2", "PE");
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    let y = b.terminal(1, K::TerminalBlock2, Some(x), "2");
    b.arrow_to(1, "PE", (x, "1"));
    b.arrow_to(1, "N", (y, "2"));
    assert_eq!(Tried::of(&b.finish(), "{}").told(), Vec::<String>::new());
}

/// The sentences name all that they fill in, and nothing else.
#[test]
fn every_doubt_reads_as_a_sentence() {
    let (line, at) = (PotentialId(1), ConnectionPointId(2));
    let returns = vec![PotentialId(3), PotentialId(4)];
    let mut all = vec![Doubt::SeveralReturns { line, returns: returns.clone() }, Doubt::AnothersReturn { line, returns }];
    all.extend([false, true].map(|is_dc| Doubt::OnEarth { line: Is::Potential(line), at, is_dc }));
    let two = [at, ConnectionPointId(5)];
    all.push(Doubt::Joined { at: two });
    all.extend([None, Some(line)].map(|line| Doubt::BehindTwo { line, at: two }));
    all.push(Doubt::OnePhase { lines: vec![line, PotentialId(3)], at: two });
    for doubt in all {
        let sentence = doubt.sentence(|is| if let Is::Potential(p) = is { format!("P{}", p.0) } else { "-X1:4".to_string() });
        let named: BTreeSet<&str> = placeholders(sentence.template()).into_iter().collect();
        assert_eq!(named, sentence.values().iter().map(|(name, _)| *name).collect(), "{:?}", sentence.template());
        assert!(!sentence.english().contains(['{', '}']));
    }
}
