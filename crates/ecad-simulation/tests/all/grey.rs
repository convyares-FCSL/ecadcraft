//! Devices nothing is known of: nothing is live behind one because of a name, and it is told what stands in the way.

use ecad_electrical::symbols::StarterKey as K;
use ecad_electrical::symbols::catalogue::starter;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind, default_potential_id};
use ecad_model::geometry::units::Volts;
use ecad_model::objects::devices::Operator;
use ecad_model::{DeviceId, DeviceType, Document, PotentialId};
use ecad_simulation::model::{Figures, Hand, Kind, Names, Part, Point, Thing, Unknown};
use ecad_simulation::names::Named;
use ecad_simulation::read::{Assumed, Is, Read, read_given};
use ecad_simulation::run::{Act, Open, Run, State, Why};
use ecad_simulation::script::{Outcome, Runner, Script};
use ecad_simulation::setup::Setup;

use super::reader::{At, Board, line_kind, plc::card};

const DC: Supply = Supply::Dc { nominal: Volts(24.0) };

/// A drawing being tried, with a setup.
pub(super) struct Tried {
    doc: Document,
    pub(super) read: Read,
    pub(super) run: Run,
}

impl Tried {
    pub(super) fn of(doc: &Document, setup: &str) -> Tried {
        let setup = Setup::from_json(setup).unwrap_or_else(|e| panic!("{e}"));
        let read = read_given(doc, &Assumed { incoming: setup.supply }, &setup.kinds);
        super::past::is_told(doc, &read);
        super::names::are_numbered(doc, &read);
        let mut run = Run::new(read.circuit.clone(), Figures::default());
        run.advance(100);
        Tried { doc: doc.clone(), read, run }
    }

    pub(super) fn part(&self, c: DeviceId) -> Part {
        let [one] = self.read.devices_of(c) else { panic!("{:?}", self.read.devices_of(c)) };
        Part(*one)
    }

    pub(super) fn kind(&self, c: DeviceId) -> Option<&Kind> {
        self.read.circuit.devices[self.part(c).0].kind.as_ref()
    }

    pub(super) fn state(&self, c: DeviceId) -> State {
        self.run.state(self.part(c)).unwrap()
    }

    pub(super) fn act(&mut self, act: impl Fn(Part) -> Act, on: DeviceId) {
        self.run.act(act(self.part(on))).unwrap();
        self.run.advance(100);
    }

    /// What comes of `script`, from the beginning.
    pub(super) fn runs(&self, script: Script) -> Outcome {
        Runner::new(&self.read.circuit, &Setup::default(), script, &Named::of(&self.doc, &self.read)).unwrap().run_to_end()
    }

    /// Presses a button and lets it go.
    pub(super) fn push(&mut self, on: DeviceId) {
        self.act(Act::Press, on);
        self.act(Act::LetGo, on);
    }

    pub(super) fn point(&self, (c, label): At) -> Point {
        let (t, _) = self.doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label}"));
        self.read.point_of(t).unwrap()
    }

    pub(super) fn is_live(&self, at: At) -> bool {
        self.run.is_live(self.point(at))
    }

    /// What is told of each device nothing is known of: `-K3: -K1 -K2`.
    pub(super) fn behind(&self) -> Vec<String> {
        let names = Named::of(&self.doc, &self.read);
        let name = |p: &Part| names.name(Thing::Part(*p));
        self.read.behind.iter().map(|b| format!("{}: {}", name(&b.device), b.dead.iter().map(name).collect::<Vec<_>>().join(" "))).collect()
    }

    pub(super) fn name(&self, c: DeviceId) -> String {
        Named::of(&self.doc, &self.read).name(Thing::Part(self.part(c)))
    }

    pub(super) fn potential_name(&self, p: PotentialId) -> String {
        self.doc.settings().wiring.potential_name(p)
    }

    /// What a point or a potential is called.
    pub(super) fn called(&self, is: Is) -> String {
        match is {
            Is::Point(t) => ecad_electrical::wires::words::point_words(&self.doc, t),
            Is::Potential(p) => self.potential_name(p),
        }
    }

    pub(super) fn unfed(&self) -> Vec<String> {
        self.read.unfed.iter().map(|p| self.potential_name(*p)).collect()
    }
}

pub(super) fn line(b: &mut Board, name: &'static str, supply: Option<Supply>) {
    b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(supply.map_or(PotentialKind::DcPlus, line_kind)), supply, false));
}

/// The starter of a real drawing: a safety relay with a symbol of its own between the supply and two contactors in line. Every wire of the
/// control circuit is named 24V, but for the way back.
pub(super) struct Starter {
    pub(super) doc: Document,
    pub(super) relay: DeviceId,
    pub(super) stop: DeviceId,
    pub(super) reset: DeviceId,
    pub(super) contactors: [DeviceId; 2],
    pub(super) motor: DeviceId,
}

/// The points of the safety relay.
pub(super) const RELAY: [&str; 16] = ["A1", "A2", "S11", "S12", "S21", "S22", "S34", "Y32", "13", "14", "23", "24", "33", "34", "41", "42"];

pub(super) fn safe_starter() -> Starter {
    starter_behind("24V")
}

/// The same with what is behind the first output of the relay on this potential, which has a supply of its own typed.
fn starter_behind(first: &'static str) -> Starter {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "24V", Some(DC));
    line(&mut b, first, Some(DC));
    b.potential("0V", |p| p.kind = Some(PotentialKind::Dc0V));
    let psu = b.place(1, K::Psu);
    b.arrow_to(1, "L1", (psu, "L"));
    b.arrow_to(1, "N", (psu, "N"));
    let fuse = b.place(1, K::Mcb1);
    b.wire(1, &[(psu, "+"), (fuse, "1")]);
    let relay = b.own(1, "safety_relay_31", &RELAY);
    b.wire(1, &[(fuse, "2"), (relay, "A1"), (relay, "13"), (relay, "23"), (relay, "41")]);
    let stop = b.own(1, "estop_2nc", &["11", "12", "21", "22"]);
    b.wire(1, &[(relay, "S11"), (stop, "12")]);
    b.wire(1, &[(stop, "11"), (relay, "S12")]);
    b.wire(1, &[(relay, "S21"), (stop, "22")]);
    b.wire(1, &[(stop, "21"), (relay, "S22")]);
    let contactors = [K::Coil; 2].map(|k| b.place(1, k));
    b.wire(1, &[(relay, "14"), (contactors[0], "A1")]);
    b.wire(1, &[(relay, "24"), (contactors[1], "A1")]);
    b.wire(1, &[(psu, "-"), (relay, "A2"), (contactors[0], "A2"), (contactors[1], "A2")]);
    // The reset goes through a contact of each contactor that is closed while it is out.
    let reset = b.place(1, K::Pbno);
    let checks = contactors.map(|k| b.add(1, K::Nc, k));
    let [s12, s34] = ["S12", "S34"].map(|l| b.point((relay, l)));
    let [over, under] = ["13", "14"].map(|l| b.point((reset, l)));
    for [from, to] in [[s12, checks[0][0]], [checks[0][1], checks[1][0]], [checks[1][1], over], [under, s34]] {
        b.line(1, from, to);
    }
    let motor = b.place(2, K::Motor3);
    let poles = contactors.map(|k| b.add(2, K::Power3, k));
    for (i, (name, winding)) in [("L1", "U1"), ("L2", "V1"), ("L3", "W1")].into_iter().enumerate() {
        let (arrow, winding) = (b.arrow(2, name), b.point((motor, winding)));
        for [from, to] in [[arrow, poles[0][2 * i]], [poles[0][2 * i + 1], poles[1][2 * i]], [poles[1][2 * i + 1], winding]] {
            b.line(2, from, to);
        }
    }
    let named = [(psu, "+"), (fuse, "2"), (relay, "S11"), (relay, "S12"), (relay, "S21"), (relay, "S22"), (relay, "S34"), (reset, "13")];
    for at in named.into_iter().chain([(relay, "24")]) {
        b.carries(at, "24V");
    }
    b.carries((relay, "14"), first);
    b.carries((psu, "-"), "0V");
    b.carries((contactors[0], "12"), "24V");
    Starter { doc: b.finish(), relay, stop, reset, contactors, motor }
}

#[test]
fn nothing_is_live_behind_a_device_nothing_is_known_of() {
    let s = safe_starter();
    let t = Tried::of(&s.doc, "{}");
    assert!(t.is_live((s.relay, "A1")) && t.is_live((s.relay, "13")));
    for label in ["14", "24", "S11", "S12", "S21", "S22", "S34"] {
        assert!(!t.is_live((s.relay, label)), "{label}");
    }
    assert_eq!((t.kind(s.relay), t.state(s.contactors[0]), t.state(s.motor)), (None, State::Off, State::Off));
    let through = Some(Why::FeedOpen { open: vec![Open::NotKnown(t.part(s.relay))] });
    assert_eq!(s.contactors.map(|k| t.run.why_off(t.part(k))), [through.clone(), through]);
    let [k1, k2] = s.contactors.map(|k| t.name(k));
    assert_eq!(t.behind(), [format!("{}: {k1} {k2}", t.name(s.relay))], "the button shows nothing, and the motor waits for the contactors");
    assert!(t.unfed().is_empty(), "{:?}", t.unfed());
}

/// 24V on page 2 is only named: with no device between it is that of page 1, whatever else stands on it.
#[test]
fn a_potential_drawn_again_with_nothing_between_is_fed() {
    let mut b = Board::new();
    b.dc_24v();
    let (one, grey, two, third) = (b.place(1, K::Lamp), b.own(1, "box", &["1", "2", "3"]), b.place(1, K::Lamp), b.place(2, K::Lamp));
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(x, "1"), (one, "X1"), (grey, "1")]);
    b.wire(1, &[(grey, "2"), (two, "X1")]);
    b.wire(1, &[(one, "X2"), (two, "X2"), (grey, "3")]);
    b.arrow_to(2, "24V", (third, "X1"));
    b.arrow_to(2, "0V", (third, "X2"));
    b.carries((one, "X1"), "24V");
    b.carries((two, "X1"), "24V");
    b.carries((one, "X2"), "0V");
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!([one, two, third].map(|h| t.state(h)), [State::Lit, State::Off, State::Lit]);
    assert_eq!(t.behind(), [format!("{}: {}", t.name(grey), t.name(two))]);
}

/// A contact that nobody knows of is drawn on a relay whose coil is known.
#[test]
fn a_contact_that_is_not_known_feeds_nothing_by_a_name() {
    let mut b = Board::new();
    b.dc_24v();
    let relay = b.place(1, K::Coil);
    let contact = b.add(1, K::No, relay);
    let lamp = b.place(1, K::Lamp);
    b.arrow_to(1, "24V", (relay, "A1"));
    b.arrow_to(1, "0V", (relay, "A2"));
    let [a1, x1] = [(relay, "A1"), (lamp, "X1")].map(|at| b.point(at));
    b.line(1, a1, contact[0]);
    b.line(1, contact[1], x1);
    b.arrow_to(1, "0V", (lamp, "X2"));
    b.carries((lamp, "X1"), "24V");
    b.edit(|p| {
        let contact = p.definitions.values_mut().find(|d| d.origin.as_ref().unwrap().definition == starter(K::No).id).unwrap();
        contact.origin.as_mut().unwrap().library = ecad_electrical::symbols::project::PROJECT_SYMBOLS;
        *contact.behaviour = Default::default();
    });
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!((t.state(relay), t.state(lamp)), (State::PulledIn, State::Off));
    assert_eq!(t.run.why_off(t.part(lamp)), Some(Why::FeedOpen { open: vec![Open::NotKnown(t.part(relay))] }));
    assert_eq!(t.behind(), [format!("{}: {}", t.name(relay), t.name(lamp))]);
}

/// An output of a card with no supply group, and one of a sensor with two outputs.
#[test]
fn an_output_that_is_not_known_feeds_nothing_by_a_name() {
    use ecad_model::objects::plc::{DigitalSignal, Signal};
    let mut b = Board::new();
    b.dc_24v();
    let rows = "1;signal;0\n2;signal;1\nM;common;\nL1+;supply in;\nL2+;supply in;";
    let a = b.slot("-A1", card(&[(Signal::DigitalOut(DigitalSignal::Dc24v), 2)]), rows);
    b.channels(1, a);
    let lamp = b.place(1, K::Lamp);
    let other = b.place(1, K::Lamp);
    b.wire(1, &[(a, "1"), (lamp, "X1")]);
    b.arrow_to(1, "24V", (other, "X1"));
    for h in [lamp, other] {
        b.arrow_to(1, "0V", (h, "X2"));
    }
    b.carries((lamp, "X1"), "24V");
    let t = Tried::of(&b.finish(), "{}");
    let device = &t.read.circuit.devices[t.part(a).0];
    assert!(device.unknown.contains(&Unknown::Channel(0)), "{:?}", device.unknown);
    assert_eq!((t.state(lamp), t.state(other)), (State::Off, State::Lit));
}

/// A power supply with a symbol of its own: its 24V is not there by itself because its voltage is typed.
#[test]
fn a_supply_that_is_not_known_gives_nothing_by_a_name() {
    let mut b = Board::new();
    b.incoming();
    line(&mut b, "24V", Some(DC));
    b.potential("0V", |p| p.kind = Some(PotentialKind::Dc0V));
    let psu = b.own(1, "psu_own", &["L", "N", "+", "-"]);
    let (lamp, again) = (b.place(1, K::Lamp), b.place(2, K::Lamp));
    b.arrow_to(1, "L1", (psu, "L"));
    b.arrow_to(1, "N", (psu, "N"));
    b.wire(1, &[(psu, "+"), (lamp, "X1")]);
    b.wire(1, &[(psu, "-"), (lamp, "X2")]);
    b.arrow_to(2, "24V", (again, "X1"));
    b.arrow_to(2, "0V", (again, "X2"));
    b.carries((lamp, "X1"), "24V");
    b.carries((lamp, "X2"), "0V");
    let doc = b.finish();
    let t = Tried::of(&doc, "{}");
    assert_eq!([lamp, again].map(|h| t.state(h)), [State::Off; 2]);
    assert_eq!(t.behind(), [format!("{}: {} {}", t.name(psu), t.name(lamp), t.name(again))]);
    assert!(t.unfed().is_empty(), "it is told with the supply: {:?}", t.unfed());
    let given = r#"{ "kinds": [ { "symbol": "psu_own", "is": "power_supply", "input": ["L", "N"], "output": ["+", "-"], "gives": "24 V DC" } ] }"#;
    let t = Tried::of(&doc, given);
    assert_eq!([lamp, again].map(|h| t.state(h)), [State::Lit; 2]);
    assert!(t.behind().is_empty());
}

/// A contact that opens leads from 24V to 24V_SAFE, which has the same supply typed: it has what comes through.
fn safe_line(own_symbol: bool, fed_by: bool) -> (Document, DeviceId, [DeviceId; 2]) {
    let mut b = Board::new();
    b.dc_24v();
    line(&mut b, "24V_SAFE", Some(DC));
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    let button = if own_symbol { b.own(1, "box", &["13", "14"]) } else { b.place(1, K::Pbno) };
    let (lamp, again) = (b.place(1, K::Lamp), b.place(2, K::Lamp));
    b.wire(1, &[(x, "1"), (button, "13")]);
    b.wire(1, &[(button, "14"), (lamp, "X1")]);
    b.arrow_to(2, "24V_SAFE", (again, "X1"));
    for (page, h) in [(1, lamp), (2, again)] {
        b.arrow_to(page, "0V", (h, "X2"));
    }
    b.carries((button, "13"), "24V");
    b.carries((lamp, "X1"), "24V_SAFE");
    if fed_by {
        b.potential("24V_SAFE", move |p| p.fed_by = Some(button));
    }
    (b.finish(), button, [lamp, again])
}

#[test]
fn a_line_of_its_own_behind_a_contact_has_what_comes_through() {
    for fed_by in [false, true] {
        let (doc, button, lamps) = safe_line(false, fed_by);
        let mut t = Tried::of(&doc, "{}");
        assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2]);
        assert!(t.read.potential(default_potential_id("24V_SAFE")).is_none() && t.unfed().is_empty());
        t.act(Act::Press, button);
        assert_eq!(t.state(lamps[0]), State::Lit);
        assert_eq!(t.state(lamps[1]), State::Lit, "and so has 24V_SAFE on page 2, typed as fed by the button ({fed_by}) or not");
        t.act(Act::LetGo, button);
        assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2]);
    }
    let (doc, grey, lamps) = safe_line(true, false);
    let t = Tried::of(&doc, "{}");
    assert_eq!(lamps.map(|h| t.state(h)), [State::Off; 2]);
    assert_eq!(t.behind(), [format!("{}: {} {}", t.name(grey), t.name(lamps[0]), t.name(lamps[1]))]);
}

/// L1 before a breaker and 1L1 behind it have the same supply typed.
#[test]
fn a_line_behind_a_breaker_is_no_mains_of_its_own() {
    let mut b = Board::new();
    b.incoming();
    let supply = Some(Supply::Ac1 { line_to_neutral: Volts(230.0), line_to_line: None, frequency: None });
    for name in ["L1", "1L1", "N"] {
        b.potential(name, move |p| {
            p.kind = Some(if name == "N" { PotentialKind::Neutral } else { PotentialKind::Phase });
            (p.supply, p.follows_incoming) = (supply, false);
        });
    }
    let (breaker, lamp) = (b.place(1, K::Mcb1), b.place(1, K::Lamp));
    b.arrow_to(1, "L1", (breaker, "1"));
    b.wire(1, &[(breaker, "2"), (lamp, "X1")]);
    b.arrow_to(1, "N", (lamp, "X2"));
    b.carries((lamp, "X1"), "1L1");
    let mut t = Tried::of(&b.finish(), "{}");
    assert_eq!(t.read.circuit.mains.iter().map(|m| m.lines.len()).collect::<Vec<_>>(), [2], "L1 and N");
    assert_eq!(t.state(lamp), State::Lit);
    t.act(|device| Act::Switch { device, on: false }, breaker);
    assert_eq!(t.state(lamp), State::Off);
}

/// Forward and reverse: a contactor leads from L1 to the wire that has L3 through the other one, and L3 comes in all the same.
#[test]
fn the_phases_of_a_reversing_starter_all_come_in() {
    let mut b = Board::new();
    b.incoming();
    let supply = Supply::Ac3 { line_to_line: Volts(400.0), line_to_neutral: Some(Volts(230.0)), frequency: None };
    for name in ["L1", "L2", "L3"] {
        b.potential(name, move |p| (p.kind, p.supply, p.follows_incoming) = (Some(PotentialKind::Phase), Some(supply), false));
    }
    let [forward, reverse] = [K::Coil; 2].map(|k| b.place(3, k));
    let poles = [forward, reverse].map(|k| b.add(1, K::Power3, k));
    let motor = b.place(1, K::Motor3);
    for (i, (name, winding)) in [("L1", "U1"), ("L2", "V1"), ("L3", "W1")].into_iter().enumerate() {
        let (arrow, end) = (b.arrow(1, name), b.point((motor, winding)));
        // The other way round, the first and the third change places.
        for [from, to] in [[arrow, poles[0][2 * i]], [arrow, poles[1][2 * i]], [poles[0][2 * i + 1], end], [poles[1][2 * (2 - i) + 1], end]] {
            b.line(1, from, to);
        }
        b.carries((motor, winding), name);
    }
    let t = Tried::of(&b.finish(), "{}");
    let mains: Vec<usize> = t.read.circuit.mains.iter().map(|m| m.lines.len()).collect();
    assert_eq!(mains, [3], "{:?}", t.read.circuit.mains);
}

/// The built-in symbol says what a main switch is, whatever type the device stores and whatever size the copy has.
#[test]
fn a_main_switch_is_one_by_its_built_in_symbol() {
    let of = |stored: Option<DeviceType>, edit: &dyn Fn(&mut ecad_model::Definition)| {
        let mut b = Board::new();
        let switch = b.place(1, K::Isolator3);
        if let Some(stored) = stored {
            b.set(switch, |t| *t = stored);
        }
        let mut doc = b.finish();
        doc.edit_parts(|p| p.definitions.values_mut().for_each(edit));
        let t = Tried::of(&doc, "{}");
        (t.kind(switch).cloned(), t.read.circuit.devices[t.part(switch).0].ways.len())
    };
    let coil = DeviceType::Switching(ecad_model::objects::devices::Switching { operator: Operator::Coil(Default::default()), ..Default::default() });
    let is_switch = (Some(Kind::Disconnect), 3);
    for stored in [None, Some(DeviceType::General), Some(coil)] {
        assert_eq!(of(stored.clone(), &|_| {}), is_switch, "{stored:?}");
    }
    // An older copy: another pitch, and in some projects no word of where it came from.
    let wider = |d: &mut ecad_model::Definition| d.connection_points.iter_mut().for_each(|p| p.at.x += 5.0);
    assert_eq!(of(None, &wider), is_switch);
    let of_old = |d: &mut ecad_model::Definition| {
        wider(d);
        d.origin = None;
    };
    assert_eq!(of(None, &of_old), is_switch);
    // One that a person drew again is a symbol of the project, which says it still. Its points are known by their keys, whatever
    // their labels say.
    let edited = |d: &mut ecad_model::Definition| d.origin.as_mut().unwrap().library = ecad_electrical::symbols::project::PROJECT_SYMBOLS;
    assert_eq!(of(None, &edited), is_switch);
    let blank = |d: &mut ecad_model::Definition| {
        edited(d);
        *d.behaviour = Default::default();
    };
    assert_eq!(of(None, &blank).0, None, "one that says nothing");
    let labelled = |d: &mut ecad_model::Definition| {
        d.origin = None;
        d.connection_points[5].label = "T3".parse().ok();
    };
    assert_eq!(of(None, &labelled), is_switch);
    let mut b = Board::new();
    let button = b.place(1, K::Pbno);
    b.set(button, |t| *t = DeviceType::General);
    assert_eq!(Tried::of(&b.finish(), "{}").kind(button), Some(&Kind::Hand(Hand::SpringsBack)));
}

/// 24V_SAFE behind the output of a safety relay is there while that is closed, and nothing else feeds it.
#[test]
fn a_safe_line_is_there_while_its_relay_is_on() {
    let s = starter_behind("24V_SAFE");
    let grey = Tried::of(&s.doc, "{}");
    assert!(!grey.is_live((s.relay, "14")) && grey.unfed().is_empty(), "{:?}", grey.unfed());
    // What a person leaves out is not known: the contact 41-42 here.
    let kinds = r#"{ "kinds": [
        { "device": "-K1", "is": "safety_relay", "supply": ["A1", "A2"], "channels": [["S11", "S12"], ["S21", "S22"]], "reset": ["S12", "S34"],
          "ways": [ { "pole": "no", "points": ["13", "14"] }, { "pole": "no", "points": ["23", "24"] } ] },
        { "symbol": "estop_2nc", "is": "switch", "ways": [ { "pole": "nc", "points": ["11", "12"] }, { "pole": "nc", "points": ["21", "22"] } ] } ] }"#;
    let mut t = Tried::of(&s.doc, &kinds.replace("-K1", &grey.name(s.relay)));
    assert!(!t.is_live((s.relay, "14")));
    t.push(s.reset);
    assert!(t.is_live((s.relay, "14")) && !t.is_live((s.relay, "42")));
    assert_eq!(t.state(s.contactors[0]), State::PulledIn);
    t.push(s.stop);
    assert!(!t.is_live((s.relay, "14")));
}
