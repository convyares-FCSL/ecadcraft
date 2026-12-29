//! Several supplies to one line, and lines that something drawn leads to.

use ecad_electrical::circuits::simulation::read::TakenFor;
use ecad_electrical::circuits::simulation::run::{Act, Source, State};
use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind, default_potential_id};
use ecad_model::geometry::units::Volts;
use ecad_model::{DeviceId, Document};

use super::grey::{Tried, line};
use super::reader::{At, Board};

const DC: Supply = Supply::Dc { nominal: Volts(24.0) };

impl Tried {
    /// What each line that could be fed otherwise was taken for: `24V_B ItsOwn -K2`.
    fn supposed(&self, doc: &Document) -> Vec<String> {
        let of = |s: &ecad_electrical::circuits::simulation::read::Supposed| {
            let device = self.read.circuit.devices[s.by.0].id;
            format!("{} {:?} {}", doc.settings().wiring.potential_name(s.line), s.taken, self.name(device))
        };
        self.read.supposed.iter().map(of).collect()
    }
}

/// How the two supplies come in.
#[derive(Debug, Clone, Copy, PartialEq)]
enum From {
    /// By an arrow with the name of the line, which has a supply typed.
    Arrows,
    /// At a terminal, on a line that is named.
    Terminals,
    /// Out of a power supply on page 1; the contacts are on page 2.
    PowerSupplies,
}

/// 24V and 24V_B, each through a button of its own or the two sides of a change-over switch, onto 24V_OUT with a lamp on it.
struct Two {
    doc: Document,
    switches: Vec<DeviceId>,
    /// On 24V, on 24V_B and on 24V_OUT.
    lamps: [DeviceId; 3],
    /// Of 24V and of 24V_B.
    psus: Vec<DeviceId>,
}

fn two(from: From, over: bool, b_first: bool, out_has_supply: bool) -> Two {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "24V", Some(DC));
    line(&mut b, "24V_B", Some(DC));
    line(&mut b, "24V_OUT", out_has_supply.then_some(DC));
    b.potential("0V", |p| p.kind = Some(PotentialKind::Return));
    let mut names = ["24V", "24V_B"];
    if b_first {
        names.reverse();
    }
    let mut psus = Vec::new();
    if from == From::PowerSupplies {
        for name in names {
            let psu = b.place(1, K::Psu);
            b.arrow_to(1, "L1", (psu, "L"));
            b.arrow_to(1, "N", (psu, "N"));
            let arrow = b.arrow(1, name);
            let plus = b.point((psu, "+"));
            b.line(1, plus, arrow);
            b.arrow_to(1, "0V", (psu, "-"));
            psus.push(psu);
        }
    }
    let mut lamps = Vec::new();
    let mut fed: Vec<At> = Vec::new();
    let mut strip = None;
    for (i, name) in names.into_iter().enumerate() {
        let lamp = b.place(2, K::Lamp);
        if from == From::Terminals {
            let position = ["1", "2"][i];
            let x = b.terminal(2, K::TerminalBlock2, strip, position);
            strip = Some(x);
            let t = b.doc().connection_points_of(x).filter(|(_, p)| p.label.as_deref() == Some(position)).map(|(t, _)| t).next().unwrap();
            let x1 = b.point((lamp, "X1"));
            b.line(2, t, x1);
            b.carries((lamp, "X1"), name);
        } else {
            b.arrow_to(2, name, (lamp, "X1"));
        }
        fed.push((lamp, "X1"));
        lamps.push(lamp);
    }
    let out = b.place(2, K::Lamp);
    let switches = if over {
        let switch = b.place(2, K::Swco);
        b.wire(2, &[(switch, "11"), (out, "X1")]);
        b.wire(2, &[fed[0], (switch, "12")]);
        b.wire(2, &[fed[1], (switch, "14")]);
        vec![switch]
    } else {
        let buttons = [K::Pbno; 2].map(|k| b.place(2, k));
        for (i, button) in buttons.into_iter().enumerate() {
            b.wire(2, &[fed[i], (button, "13")]);
            b.wire(2, &[(button, "14"), (out, "X1")]);
        }
        buttons.to_vec()
    };
    b.carries((out, "X1"), "24V_OUT");
    for lamp in lamps.iter().chain([&out]) {
        b.arrow_to(2, "0V", (*lamp, "X2"));
    }
    if b_first {
        lamps.reverse();
        psus.reverse();
    }
    Two { doc: b.finish(), switches, lamps: [lamps[0], lamps[1], out], psus }
}

/// The supply of 24V (`false`) or of 24V_B, as it is lost.
fn source(t: &Tried, two: &Two, of_b: bool) -> Source {
    if let Some(psu) = two.psus.get(usize::from(of_b)) {
        return Source::Supply(t.part(*psu));
    }
    let point = t.read.potential(default_potential_id(if of_b { "24V_B" } else { "24V" })).expect("it comes in");
    Source::Mains(t.read.circuit.mains.iter().position(|m| m.lines[0].point == point).unwrap())
}

#[test]
fn two_supplies_feed_one_line_each_from_its_own_side() {
    let (lit, off) = (State::Lit, State::Off);
    for from in [From::Arrows, From::Terminals, From::PowerSupplies] {
        for (over, b_first, out_has_supply) in (0..8).map(|n| (n & 1 > 0, n & 2 > 0, n & 4 > 0)) {
            let made = two(from, over, b_first, out_has_supply);
            let case = format!("{from:?}, change-over {over}, 24V_B first {b_first}, typed {out_has_supply}");
            let mut t = Tried::of(&made.doc, "{}");
            let now = |t: &Tried| made.lamps.map(|h| t.state(h));
            // At rest a change-over has the one at its closed side; with buttons 24V_OUT is dead.
            assert_eq!(now(&t), [lit, lit, if over { lit } else { off }], "{case}");
            assert!(t.read.potential(default_potential_id("24V_OUT")).is_none(), "{case}: 24V_OUT is no supply");
            for lost_b in [false, true] {
                // The switches in the order they are drawn: the first is of whichever line comes first.
                let through = |of_b: bool| if of_b == b_first { 0 } else { 1 };
                let supply = source(&t, &made, lost_b);
                t.run.act(Act::Lose(supply)).unwrap();
                t.run.advance(100);
                assert_eq!(now(&t)[..2], if lost_b { [lit, off] } else { [off, lit] }, "{case}, {lost_b} lost");
                // 24V_OUT has the one that is left through its own way, and nothing through the other.
                for of_b in [false, true] {
                    let on = if over { (through(of_b) == 1).then_some(made.switches[0]) } else { Some(made.switches[through(of_b)]) };
                    on.into_iter().for_each(|s| t.act(Act::Press, s));
                    assert_eq!(now(&t)[2], if of_b == lost_b { off } else { lit }, "{case}, {lost_b} lost, through {of_b}");
                    on.into_iter().for_each(|s| t.act(if over { Act::Press } else { Act::LetGo }, s));
                }
                t.run.act(Act::GiveBack(supply)).unwrap();
                t.run.advance(100);
            }
            assert!(t.run.notices().is_empty(), "{case}: {:?}", t.run.notices());
            let said = t.supposed(&made.doc);
            // Two contacts of two devices could lead on from one to the other; the two sides of a change-over never do.
            let is_said = from != From::PowerSupplies && !over;
            assert_eq!(!said.is_empty(), is_said, "{case}: {said:?}");
            assert!(said.iter().all(|s| s.contains(" ItsOwn ")), "{case}: {said:?}");
        }
    }
}

/// Both at once: the two are joined, and no current goes round.
#[test]
fn both_supplies_at_once_do_no_harm() {
    let made = two(From::Arrows, false, false, false);
    let mut t = Tried::of(&made.doc, "{}");
    made.switches.iter().for_each(|s| t.act(Act::Press, *s));
    assert_eq!(made.lamps.map(|h| t.state(h)), [State::Lit; 3]);
    assert!(t.run.notices().is_empty(), "{:?}", t.run.notices());
}

/// The mains and a generator, through the power contacts of two contactors.
#[test]
fn a_generator_is_a_supply_beside_the_mains() {
    for generator_first in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let supply = Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None };
        line(&mut b, "G1", Some(supply));
        let mut names = ["L1", "G1"];
        if generator_first {
            names.reverse();
        }
        let coils = [K::Coil; 2].map(|k| b.place(3, k));
        let lamp = b.place(1, K::Lamp);
        let x1 = b.point((lamp, "X1"));
        for (name, coil) in names.into_iter().zip(coils) {
            let arrow = b.arrow(1, name);
            let pole = b.add(1, K::Power1, coil);
            b.line(1, arrow, pole[0]);
            b.line(1, pole[1], x1);
        }
        b.arrow_to(1, "N", (lamp, "X2"));
        let t = Tried::of(&b.finish(), "{}");
        assert!(t.read.potential(default_potential_id("G1")).is_some() && t.read.potential(default_potential_id("L1")).is_some());
    }
}

/// 24V, a button, and 24V_SAFE with an arrow that goes on to page 2: led to, whichever is drawn first, and that is said.
fn safe(arrow: bool, upside_down: bool, made: bool, fed_by: Option<fn(DeviceId, DeviceId) -> DeviceId>) -> (Document, DeviceId, [DeviceId; 2]) {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "24V", Some(DC));
    line(&mut b, "24V_SAFE", Some(DC));
    b.potential("0V", |p| p.kind = Some(PotentialKind::Return));
    if made {
        let psu = b.place(3, K::Psu);
        b.arrow_to(3, "L1", (psu, "L"));
        b.arrow_to(3, "N", (psu, "N"));
        let (plus, out) = (b.point((psu, "+")), b.arrow(3, "24V"));
        b.line(3, plus, out);
        b.arrow_to(3, "0V", (psu, "-"));
    }
    let (lamp, again) = (b.place(1, K::Lamp), b.place(2, K::Lamp));
    if arrow {
        b.arrow_to(1, "24V_SAFE", (lamp, "X1"));
    }
    let button = b.place(1, K::Pbno);
    let [fed, gives] = if upside_down { ["14", "13"] } else { ["13", "14"] };
    b.wire(1, &[(lamp, "X1"), (button, gives)]);
    b.arrow_to(1, "24V", (button, fed));
    b.carries((lamp, "X1"), "24V_SAFE");
    b.arrow_to(2, "24V_SAFE", (again, "X1"));
    let x = b.terminal(2, K::TerminalBlock2, None, "1");
    b.wire(2, &[(again, "X1"), (x, "1")]);
    for (page, h) in [(1, lamp), (2, again)] {
        b.arrow_to(page, "0V", (h, "X2"));
    }
    if let Some(of) = fed_by {
        let device = of(button, x);
        b.potential("24V_SAFE", move |p| p.fed_by = Some(device));
    }
    (b.finish(), button, [lamp, again])
}

#[test]
fn a_line_behind_a_contact_is_led_to_whichever_is_drawn_first() {
    for (arrow, upside_down, made) in (0..8).map(|n| (n & 1 > 0, n & 2 > 0, n & 4 > 0)) {
        if arrow && upside_down {
            continue;
        }
        let case = format!("arrow {arrow}, upside down {upside_down}, out of a power supply {made}");
        let (doc, button, lamps) = safe(arrow, upside_down, made, None);
        let mut t = Tried::of(&doc, "{}");
        assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2], "{case}");
        t.act(Act::Press, button);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "{case}");
        let said = t.supposed(&doc);
        let expected = format!("24V_SAFE LedTo {}", t.name(button));
        assert_eq!(said, if arrow || upside_down { vec![expected] } else { vec![] }, "{case}");
    }
}

/// Drawn from the side of its arrow, a contact between 24V and 24V_SAFE is taken for one between two supplies: that is said, and "fed by"
/// settles it either way.
#[test]
fn what_a_line_is_fed_by_settles_it() {
    let (doc, button, lamps) = safe(true, true, true, None);
    let t = Tried::of(&doc, "{}");
    assert_eq!(t.supposed(&doc), [format!("24V_SAFE ItsOwn {}", t.name(button))]);
    assert_eq!(t.read.supposed[0].taken, TakenFor::ItsOwn);
    assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2]);

    let (doc, button, lamps) = safe(true, true, true, Some(|button, _| button));
    let mut t = Tried::of(&doc, "{}");
    assert!(t.supposed(&doc).is_empty());
    assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2]);
    t.act(Act::Press, button);
    assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2]);

    let (doc, _, lamps) = safe(true, false, true, Some(|_, terminals| terminals));
    let t = Tried::of(&doc, "{}");
    assert!(t.supposed(&doc).is_empty(), "{:?}", t.supposed(&doc));
    assert_eq!(lamps.map(|h| t.state(h)), [State::Lit; 2], "it comes in at the terminals");
}

/// 24V on page 1 makes 24V_SAFE, and 24V_SAFE on page 2 makes 24V_LAST: neither is a supply.
#[test]
fn a_line_behind_a_line_that_is_led_to_is_led_to() {
    let mut b = Board::new();
    b.dc_24v();
    line(&mut b, "24V_SAFE", Some(DC));
    line(&mut b, "24V_LAST", Some(DC));
    let mut buttons = Vec::new();
    // Drawn from the last to the first.
    for (page, from, to) in [(2, "24V_SAFE", "24V_LAST"), (1, "24V", "24V_SAFE")] {
        let button = b.place(page, K::Pbno);
        b.arrow_to(page, to, (button, "14"));
        b.arrow_to(page, from, (button, "13"));
        buttons.push(button);
    }
    let lamp = b.place(3, K::Lamp);
    b.arrow_to(3, "24V_LAST", (lamp, "X1"));
    b.arrow_to(3, "0V", (lamp, "X2"));
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!((t.state(lamp), t.read.circuit.mains.len()), (State::Off, 1));
    t.act(Act::Press, buttons[0]);
    assert_eq!(t.state(lamp), State::Off);
    t.act(Act::Press, buttons[1]);
    assert_eq!(t.state(lamp), State::Lit);
}

/// A start button and the contact that holds, each drawn with an arrow of its own to 24V.
#[test]
fn a_contact_that_holds_has_24v_by_an_arrow_of_its_own() {
    let mut b = Board::new();
    b.dc_24v();
    let (start, coil) = (b.place(1, K::Pbno), b.place(1, K::Coil));
    let holds = b.add(1, K::No, coil);
    b.arrow_to(1, "24V", (start, "13"));
    b.wire(1, &[(start, "14"), (coil, "A1")]);
    let (arrow, a1) = (b.arrow(1, "24V"), b.point((coil, "A1")));
    b.line(1, arrow, holds[0]);
    b.line(1, holds[1], a1);
    b.arrow_to(1, "0V", (coil, "A2"));
    let doc = b.finish();
    let mut t = Tried::of(&doc, "{}");
    t.push(start);
    assert_eq!(t.state(coil), State::PulledIn, "it holds itself");
    assert!(t.supposed(&doc).is_empty());
}

/// 24V drawn again behind a contact of 24V has only what comes through that, and it is said.
#[test]
fn a_name_drawn_again_behind_its_own_contact_is_said() {
    let mut b = Board::new();
    b.dc_24v();
    let (button, lamp) = (b.place(1, K::Pbno), b.place(1, K::Lamp));
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(x, "1"), (button, "13")]);
    b.carries((button, "13"), "24V");
    b.arrow_to(1, "24V", (button, "14"));
    b.wire(1, &[(button, "14"), (lamp, "X1")]);
    b.arrow_to(1, "0V", (lamp, "X2"));
    let doc = b.finish();
    let t = Tried::of(&doc, "{}");
    assert_eq!((t.state(lamp), t.supposed(&doc)), (State::Off, vec![format!("24V BehindItself {}", t.name(button))]));
}

/// Two supplies through a box with a symbol of its own, as a module with diodes in it: each feeds its own side, and what is behind the box is
/// told with it.
#[test]
fn two_supplies_on_a_device_nothing_is_known_of_are_both_there() {
    for names in [["24V", "24V_B"], ["24V_B", "24V"]] {
        let mut b = Board::new();
        for name in names {
            line(&mut b, name, Some(DC));
        }
        b.potential("0V", |p| p.kind = Some(PotentialKind::Return));
        let lamps = [1, 2, 3].map(|_| b.place(1, K::Lamp));
        let boxes = [1, 2].map(|_| b.own(1, "diode_own", &["A", "K"]));
        for i in 0..2 {
            b.arrow_to(1, names[i], (lamps[i], "X1"));
            b.wire(1, &[(lamps[i], "X1"), (boxes[i], "A")]);
            b.wire(1, &[(boxes[i], "K"), (lamps[2], "X1")]);
        }
        lamps.iter().for_each(|h| b.arrow_to(1, "0V", (*h, "X2")));
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!(lamps.map(|h| t.state(h)), [State::Lit, State::Lit, State::Off]);
        assert_eq!(t.behind().len(), 2, "{:?}", t.behind());
    }
}
