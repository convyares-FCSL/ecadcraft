//! What each kind of potential is in a circuit: which come in, which bring the current back, and which only have what comes to them.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::DeviceId;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind as P, default_potential_id};
use ecad_model::geometry::units::Volts;
use ecad_simulation::run::{Act, State};

use super::grey::Tried;
use super::reader::Board;

const ONE: Supply = Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None };

const fn dc(volts: f64) -> Supply {
    Supply::Dc { nominal: Volts(volts) }
}

/// The potential `name` of `kind` with a supply typed or none.
fn potential(b: &mut Board, name: &'static str, kind: P, supply: Option<Supply>) {
    b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(kind), supply, false));
}

/// A lamp on `page` from the potential `from` to the potential `to`.
fn lamp(b: &mut Board, page: u128, from: &str, to: &str) -> DeviceId {
    let lamp = b.place(page, K::Lamp);
    b.arrow_to(page, from, (lamp, "X1"));
    b.arrow_to(page, to, (lamp, "X2"));
    lamp
}

/// A button on `page` from the potential `from` to the potential `to`. `turned`: drawn the other way round.
fn button(b: &mut Board, page: u128, from: &str, to: &str, turned: bool) -> DeviceId {
    let button = b.place(page, K::Pbno);
    let [fed, gives] = if turned { ["14", "13"] } else { ["13", "14"] };
    b.arrow_to(page, from, (button, fed));
    b.arrow_to(page, to, (button, gives));
    button
}

impl Tried {
    /// The potentials of each mains, with their volts: DC, or the size of AC.
    fn come_in(&self) -> Vec<String> {
        let volts = |v: ecad_simulation::model::Volts| (v.ac[0].hypot(v.ac[1]) + v.dc).round();
        let mains = |m: &ecad_simulation::model::Mains| {
            m.lines.iter().map(|l| format!("{} {}", self.potential_name(l.potential), volts(l.volts))).collect::<Vec<_>>().join(", ")
        };
        self.read.circuit.mains.iter().map(mains).collect()
    }
}

/// A lamp between a line of `kind` and a way back of `back`.
fn between(kind: P, supply: Supply, back: P) -> (Tried, DeviceId) {
    let mut b = Board::new();
    potential(&mut b, "A", kind, Some(supply));
    potential(&mut b, "B", back, None);
    let h = lamp(&mut b, 1, "A", "B");
    (Tried::of(&b.finish(), "{}"), h)
}

#[test]
fn a_phase_comes_in_and_goes_back_by_the_neutral() {
    let (t, h) = between(P::Phase, ONE, P::Neutral);
    assert_eq!((t.come_in(), t.state(h)), (vec!["A 230, B 0".to_string()], State::Lit));
}

#[test]
fn dc_plus_comes_in_and_goes_back_by_the_0v() {
    let (t, h) = between(P::DcPlus, dc(24.0), P::Dc0V);
    assert_eq!((t.come_in(), t.state(h)), (vec!["A 24, B 0".to_string()], State::Lit));
}

/// DC − is live, below the 0 V, and no way back for another line.
#[test]
fn dc_minus_is_a_live_line_below_the_0v() {
    let (t, h) = between(P::DcMinus, dc(-15.0), P::Dc0V);
    assert_eq!((t.come_in(), t.state(h)), (vec!["A -15, B 0".to_string()], State::Lit));
    assert!(t.is_live((h, "X1")) && !t.is_live((h, "X2")));
    let (t, h) = between(P::DcPlus, dc(24.0), P::DcMinus);
    assert_eq!((t.come_in(), t.unfed(), t.state(h)), (vec!["A 24".to_string()], vec!["B".to_string()], State::Off));
}

#[test]
fn a_pen_goes_back_and_an_earth_does_not_whatever_it_follows() {
    let (t, h) = between(P::Phase, ONE, P::Pen);
    assert_eq!((t.come_in(), t.state(h)), (vec!["A 230, B 0".to_string()], State::Lit));
    for follows in [false, true] {
        let mut b = Board::new();
        b.potential("A", move |p| (p.kind, p.supply, p.follows_incoming) = (Some(P::Phase), Some(ONE), follows));
        b.potential("B", move |p| (p.kind, p.follows_incoming) = (Some(P::Earth), follows));
        let h = lamp(&mut b, 1, "A", "B");
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.come_in(), t.state(h)), (vec!["A 230".to_string()], State::Off), "follows the incoming supply: {follows}");
    }
}

/// With a supply typed and an arrow of its own it is still no supply: it has what comes to it, and is told when nothing does.
#[test]
fn a_control_and_a_safety_potential_are_fed_from_where_they_come() {
    for kind in [P::Control, P::Safety] {
        let (t, h) = between(kind, dc(24.0), P::Dc0V);
        assert_eq!((t.come_in(), t.unfed(), t.state(h)), (vec![], vec!["A".to_string()], State::Off), "{kind:?}");
        // At a terminal it ends; nothing comes in there, whatever it is typed as fed by.
        for is_typed in [false, true] {
            let mut b = Board::new();
            potential(&mut b, "A", kind, Some(dc(24.0)));
            potential(&mut b, "B", P::Dc0V, None);
            let h = b.place(1, K::Lamp);
            let x = b.terminal(1, K::TerminalBlock2, None, "1");
            b.wire(1, &[(x, "1"), (h, "X1")]);
            b.carries((h, "X1"), "A");
            b.arrow_to(1, "B", (h, "X2"));
            let again = lamp(&mut b, 2, "A", "B");
            if is_typed {
                b.potential("A", move |p| p.fed_by = Some(x));
            }
            let t = Tried::of(&b.finish(), "{}");
            assert_eq!((t.unfed(), [h, again].map(|h| t.state(h))), (vec!["A".to_string()], [State::Off; 2]), "{kind:?}, {is_typed}");
        }
        // The supply assumed for a trial is not for it.
        let mut b = Board::new();
        potential(&mut b, "L1", P::Phase, None);
        potential(&mut b, "A", kind, None);
        for line in ["L1", "A"] {
            lamp(&mut b, 1, line, "N");
        }
        let t = Tried::of(&b.finish(), r#"{"supply": "230 V 1~"}"#);
        assert_eq!((t.come_in(), t.unfed()), (vec!["L1 230, N 0".to_string()], vec!["A".to_string()]), "{kind:?}");
    }
}

/// What carries a signal gives nothing by its name, on another page or with a supply typed; what is drawn to it goes on through it.
#[test]
fn a_signal_never_feeds() {
    let (t, h) = between(P::Signal, dc(24.0), P::Dc0V);
    assert_eq!((t.come_in(), t.unfed(), t.state(h)), (vec![], Vec::<String>::new(), State::Off));
    let mut b = Board::new();
    b.dc_24v();
    potential(&mut b, "S", P::Signal, None);
    let press = b.place(1, K::Pbno);
    let (on, apart) = (b.place(1, K::Lamp), b.place(2, K::Lamp));
    b.arrow_to(1, "24V", (press, "13"));
    b.wire(1, &[(press, "14"), (on, "X1")]);
    b.carries((on, "X1"), "S");
    let x = b.terminal(2, K::TerminalBlock2, None, "1");
    b.wire(2, &[(x, "1"), (apart, "X1")]);
    b.carries((apart, "X1"), "S");
    for (page, h) in [(1, on), (2, apart)] {
        b.arrow_to(page, "0V", (h, "X2"));
    }
    let mut t = Tried::of(&b.finish(), "{}");
    t.act(Act::Press, press);
    assert_eq!([on, apart].map(|h| t.state(h)), [State::Lit, State::Off]);
}

/// 24 V, and a control potential behind the contact of a relay, drawn again on another page: one mains, whatever is typed for the
/// control potential and whichever way round the contact is drawn.
#[test]
fn a_control_potential_behind_a_relay_has_what_the_relay_lets_through() {
    for (kind, turned, typed) in [P::Control, P::Safety].into_iter().flat_map(|k| (0..4).map(move |n| (k, n & 1 > 0, n & 2 > 0))) {
        let case = format!("{kind:?}, turned {turned}, typed {typed}");
        let mut b = Board::new();
        b.dc_24v();
        potential(&mut b, "24VC", kind, typed.then_some(dc(24.0)));
        let press = b.place(1, K::Pbno);
        let relay = b.place(1, K::Coil);
        b.arrow_to(1, "24V", (press, "13"));
        b.wire(1, &[(press, "14"), (relay, "A1")]);
        b.arrow_to(1, "0V", (relay, "A2"));
        let contact = b.add(1, K::No, relay);
        let [fed, gives] = if turned { [contact[1], contact[0]] } else { [contact[0], contact[1]] };
        let (from, to) = (b.arrow(1, "24V"), b.arrow(1, "24VC"));
        b.line(1, from, fed);
        b.line(1, gives, to);
        let lamps = [2, 3].map(|page| lamp(&mut b, page, "24VC", "0V"));
        let doc = b.finish();
        let mut t = Tried::of(&doc, "{}");
        assert_eq!((t.come_in(), t.unfed()), (vec!["24V 24, 0V 0".to_string()], vec![]), "{case}");
        assert!(t.read.potential(default_potential_id("24VC")).is_none() && t.read.supposed.is_empty(), "{case}: {:?}", t.read.supposed);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2], "{case}");
        t.act(Act::Press, press);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "{case}");
        t.act(Act::LetGo, press);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2], "{case}");
    }
}

/// Plus and minus 24 V round one 0 V: two supplies with one way back, 48 V between them, and neither leads to the other through a contact.
#[test]
fn plus_and_minus_24v_stand_round_one_0v() {
    for turned in [false, true] {
        let mut b = Board::new();
        b.dc_24v();
        potential(&mut b, "-24V", P::DcMinus, Some(dc(-24.0)));
        let (plus, minus) = (lamp(&mut b, 1, "24V", "0V"), lamp(&mut b, 1, "-24V", "0V"));
        button(&mut b, 3, "24V", "-24V", turned);
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!(t.come_in(), ["24V 24, 0V 0", "-24V -24, 0V 0"], "{turned}");
        assert!(t.unfed().is_empty() && t.read.supposed.is_empty(), "{turned}: {:?}", t.read.supposed);
        assert_eq!([plus, minus].map(|h| t.state(h)), [State::Lit; 2], "{turned}");
        let volts = t.run.between(t.point((plus, "X1")), t.point((minus, "X1"))).unwrap();
        assert!((volts.dc - 48.0).abs() < 0.001, "{turned}: {volts:?}");
        // Each is lost for itself.
        let lost = t.read.circuit.mains.iter().position(|m| m.lines.iter().any(|l| l.volts.dc < 0.0)).unwrap();
        t.run.act(Act::Lose(ecad_simulation::run::Source::Mains(lost))).unwrap();
        t.run.advance(100);
        assert_eq!([plus, minus].map(|h| t.state(h)), [State::Lit, State::Off], "{turned}");
    }
}

/// The kind says the sign and the typed voltage the size, whichever sign was typed. A line with no kind goes by the sign typed.
#[test]
fn the_kind_of_a_dc_line_says_its_sign() {
    for (kind, typed, stands) in [
        (Some(P::DcMinus), 24.0, -24),
        (Some(P::DcMinus), -24.0, -24),
        (Some(P::DcPlus), 24.0, 24),
        (Some(P::DcPlus), -24.0, 24),
        (None, 24.0, 24),
        (None, -24.0, -24),
    ] {
        let mut b = Board::new();
        b.potential("A", move |p| (p.kind, p.supply, p.follows_incoming) = (kind, Some(dc(typed)), false));
        potential(&mut b, "B", P::Dc0V, None);
        let h = lamp(&mut b, 1, "A", "B");
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.come_in(), t.state(h)), (vec![format!("A {stands}, B 0")], State::Lit), "{kind:?} {typed}");
    }
}

/// L+ and L- with 24 V DC typed at both: a load between them has 48 V, with a 0 V drawn and without.
#[test]
fn a_load_between_plus_and_minus_has_both_voltages() {
    for (minus, with_0v) in [(24.0, true), (-24.0, true), (24.0, false), (-24.0, false)] {
        let mut b = Board::new();
        potential(&mut b, "L+", P::DcPlus, Some(dc(24.0)));
        potential(&mut b, "L-", P::DcMinus, Some(dc(minus)));
        if with_0v {
            potential(&mut b, "M", P::Dc0V, None);
            lamp(&mut b, 1, "L+", "M");
        }
        let h = lamp(&mut b, 1, "L+", "L-");
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!(t.state(h), State::Lit, "{minus}, 0 V drawn: {with_0v}");
        let volts = t.run.between(t.point((h, "X1")), t.point((h, "X2"))).unwrap();
        assert!((volts.dc - 48.0).abs() < 0.001, "{volts:?}");
    }
}

/// The one voltage assumed is above the 0 V on L+ and below it on L-.
#[test]
fn a_supply_assumed_for_a_trial_has_the_sign_of_each_line_too() {
    let mut b = Board::new();
    for (name, kind) in [("L+", P::DcPlus), ("L-", P::DcMinus), ("M", P::Dc0V)] {
        b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(kind), None, true));
    }
    let lamps = [("L+", "M"), ("L-", "M"), ("L+", "L-")].map(|(from, to)| lamp(&mut b, 1, from, to));
    let t = Tried::of(&b.finish(), r#"{"supply": "24 V DC"}"#);
    assert_eq!((t.come_in(), lamps.map(|h| t.state(h))), (vec!["L+ 24, L- -24, M 0".to_string()], [State::Lit; 3]));
}
