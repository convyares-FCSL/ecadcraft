//! An intake with no name on it, through a contactor or a change-over contact onto the arrow of its line: the line has what the contact lets
//! through, and where the drawing does not tell which side is fed that is said.

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::wiring::PotentialKind as P;
use ecad_model::{ConnectionPointId, DeviceId};
use ecad_simulation::read::TakenFor;
use ecad_simulation::run::{Act, State};

use super::fed_side::{note, protects};
use super::grey::Tried;
use super::reader::{At, Board};

/// A terminal with no name, its line to `to`.
fn intake(b: &mut Board, to: ConnectionPointId) -> DeviceId {
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    let at = b.point((x, "1"));
    b.line(1, at, to);
    x
}

/// A lamp on page 2 from L1 to N.
fn lamp(b: &mut Board) -> DeviceId {
    let lamp = b.place(2, K::Lamp);
    b.arrow_to(2, "L1", (lamp, "X1"));
    b.arrow_to(2, "N", (lamp, "X2"));
    lamp
}

/// A relay whose coil a button works from 24 V, so that it does not hang on the line it switches.
fn relay(b: &mut Board) -> [DeviceId; 2] {
    let (coil, button) = (b.place(3, K::Coil), b.place(3, K::Pbno));
    b.arrow_to(3, "24V", (button, "13"));
    b.wire(3, &[(button, "14"), (coil, "A1")]);
    b.arrow_to(3, "0V", (coil, "A2"));
    [coil, button]
}

fn board() -> Board {
    let mut b = Board::new();
    b.incoming();
    b.dc_24v();
    b
}

#[test]
fn a_line_behind_a_contactor_has_what_that_lets_through() {
    for key in [K::Power1, K::No] {
        let mut b = board();
        let [coil, button] = relay(&mut b);
        let pole = b.add(1, key, coil);
        intake(&mut b, pole[0]);
        let arrow = b.arrow(1, "L1");
        b.line(1, pole[1], arrow);
        let lamp = lamp(&mut b);
        let mut t = Tried::of(&b.finish(), "{}");
        let told = if key == K::No { vec![TakenFor::FedHere] } else { vec![] };
        assert_eq!((t.state(lamp), note(&t)), (State::Off, told), "{key:?}");
        t.act(Act::Press, button);
        assert_eq!(t.state(lamp), State::Lit, "{key:?}");
        t.act(Act::LetGo, button);
        assert_eq!(t.state(lamp), State::Off, "{key:?}");
    }
}

/// A breaker or a main switch before the contactor or behind it: each takes L1 away.
#[test]
fn a_main_switch_in_the_same_line_takes_it_away_too() {
    for (key, is_first) in [K::Mcb1, K::Isolator3].into_iter().flat_map(|key| [true, false].map(|first| (key, first))) {
        let mut b = board();
        let [coil, button] = relay(&mut b);
        let pole = b.add(1, K::Power1, coil);
        let main = if key == K::Mcb1 { protects(&mut b, key) } else { b.place(1, key) };
        let [up, down] = ["1", "2"].map(|end| b.point((main, end)));
        let arrow = b.arrow(1, "L1");
        if is_first {
            intake(&mut b, up);
            b.line(1, down, pole[0]);
            b.line(1, pole[1], arrow);
        } else {
            intake(&mut b, pole[0]);
            b.line(1, pole[1], up);
            b.line(1, down, arrow);
        }
        let lamp = lamp(&mut b);
        let mut t = Tried::of(&b.finish(), "{}");
        let case = format!("{key:?}, before the contactor {is_first}");
        assert_eq!((t.state(lamp), note(&t)), (State::Off, vec![]), "{case}");
        t.act(Act::Press, button);
        assert_eq!(t.state(lamp), State::Lit, "{case}");
        t.act(|device| Act::Switch { device, on: false }, main);
        assert_eq!(t.state(lamp), State::Off, "{case}");
    }
}

/// Two intakes by two contactors, neither with a name: L1 has what either lets through. That both are taken for one supply is told.
#[test]
fn a_change_over_by_contactors_needs_one_of_them_closed() {
    let mut b = board();
    let relays = [relay(&mut b), relay(&mut b)];
    let arrow = b.arrow(1, "L1");
    for [coil, _] in relays {
        let pole = b.add(1, K::Power1, coil);
        intake(&mut b, pole[0]);
        b.line(1, pole[1], arrow);
    }
    let h = lamp(&mut b);
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((t.state(h), note(&t)), (State::Off, vec![TakenFor::PastIt; 2]));
    for [_, button] in relays {
        t.act(Act::Press, button);
        assert_eq!(t.state(h), State::Lit);
        t.act(Act::LetGo, button);
        assert_eq!(t.state(h), State::Off);
    }
}

/// L1 at the common of a change-over contact with terminals at both others.
fn change_over(typed: Option<usize>) -> (Tried, DeviceId, DeviceId) {
    let mut b = board();
    let over = b.place(1, K::Swco);
    let xs = ["12", "14"].map(|end| {
        let at = b.point((over, end));
        intake(&mut b, at)
    });
    b.arrow_to(1, "L1", (over, "11"));
    let lamp = lamp(&mut b);
    if let Some(i) = typed {
        let x = xs[i];
        b.potential("L1", move |p| p.fed_by = Some(x));
    }
    (Tried::of(&b.finish(), "{}"), over, lamp)
}

/// Two intakes onto L1, or L1 out to one of two places: both are drawn just so.
#[test]
fn a_change_over_contact_with_the_line_at_its_common_is_told_until_it_is_typed() {
    let (mut t, over, lamp) = change_over(None);
    assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![TakenFor::FedHere]));
    let part = t.part(over);
    assert_eq!(t.read.supposed[0].by, part);
    t.act(Act::Press, over);
    assert_eq!(t.state(lamp), State::Lit, "taken to come in at the arrow");
    for (typed, at_rest, pressed) in [(0, State::Lit, State::Off), (1, State::Off, State::Lit)] {
        let (mut t, over, lamp) = change_over(Some(typed));
        assert_eq!((t.state(lamp), note(&t)), (at_rest, vec![]), "typed {typed}");
        t.act(Act::Press, over);
        assert_eq!(t.state(lamp), pressed, "typed {typed}");
    }
}

/// With nothing on L1 but its arrow behind the contact, the terminal is as likely where it goes out.
#[test]
fn a_line_that_goes_nowhere_is_told() {
    let mut b = board();
    let [coil, _] = relay(&mut b);
    let pole = b.add(1, K::Power1, coil);
    intake(&mut b, pole[0]);
    let arrow = b.arrow(1, "L1");
    b.line(1, pole[1], arrow);
    assert_eq!(note(&Tried::of(&b.finish(), "{}")), [TakenFor::FedHere]);
}

/// What goes out through a contact is right as it is drawn, and L1 is there whatever that does.
#[test]
fn a_contact_that_feeds_a_terminal_changes_nothing() {
    type Draw = fn(&mut Board, &[ConnectionPointId], At);
    let cases: [(&str, Draw); 4] = [
        ("from L1 out to the terminal", |b, pole, _| {
            let arrow = b.arrow(1, "L1");
            b.line(1, arrow, pole[0]);
            intake(b, pole[1]);
        }),
        ("drawn the other way round, with L1 coming in at a terminal of its own", |b, pole, lamp| {
            let arrow = b.arrow(1, "L1");
            b.line(1, arrow, pole[1]);
            intake(b, pole[0]);
            let x = b.terminal(2, K::TerminalBlock2, None, "1");
            b.wire(2, &[(x, "1"), lamp]);
        }),
        ("the way out to a motor", |b, pole, _| {
            let arrow = b.arrow(1, "L1");
            b.line(1, arrow, pole[1]);
            let motor = b.place(1, K::Motor3);
            let u = b.point((motor, "U1"));
            b.line(1, u, pole[0]);
            intake(b, u);
        }),
        ("from a line with a name of its own", |b, pole, _| {
            b.potential("K1", |p| (p.kind, p.supply, p.follows_incoming) = (Some(P::Control), None, false));
            let [l1, k1] = ["L1", "K1"].map(|name| b.arrow(1, name));
            b.line(1, l1, pole[1]);
            b.line(1, k1, pole[0]);
        }),
    ];
    for (case, draw) in cases {
        let mut b = board();
        let [coil, button] = relay(&mut b);
        let pole = b.add(1, K::Power1, coil);
        let h = lamp(&mut b);
        draw(&mut b, &pole, (h, "X1"));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.state(h), note(&t)), (State::Lit, vec![]), "{case}");
        t.act(Act::Press, button);
        assert_eq!(t.state(h), State::Lit, "{case}");
    }
}
