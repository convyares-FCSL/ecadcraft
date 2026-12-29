//! What a drawn circuit shows on its pages while it is tried, and what can be done to each thing of it.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::circuits::simulation::model::{Figures, Part, Thing};
use ecad_electrical::circuits::simulation::page::{Conductors, Figure, Index, Laid, Line, Symbol, offers};
use ecad_electrical::circuits::simulation::read::{Read, read};
use ecad_electrical::circuits::simulation::run::{Act, Fault, Run, Source, State};
use ecad_electrical::circuits::simulation::solve::Flow;
use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::wiring::default_potential_id;
use ecad_model::{DeviceId, DeviceType, Document, PageId, Pt, WireId};

use super::engine::values::{Loop, a_loop};
use super::engine::whole::machine;
use super::reader::{Board, MotorCircuit, motor};

/// A drawing tried, with its pages.
struct Shown {
    doc: Document,
    read: Read,
    index: Index,
    run: Run,
    cut_on: BTreeMap<WireId, PageId>,
}

impl Shown {
    fn of(doc: Document) -> Shown {
        let read = read(&doc);
        let run = Run::new(read.circuit.clone(), Figures::default());
        Shown { index: Index::of(&doc, &read), read, run, doc, cut_on: BTreeMap::new() }
    }

    fn laid(&self, page: u128) -> Laid {
        Laid::of(&self.doc, &self.read, &self.index, PageId(page), &[])
    }

    fn conductors(&self, page: u128) -> Conductors {
        self.laid(page).conductors(&self.index, &self.run, &self.cut_on)
    }

    fn symbols(&self, page: u128, c: DeviceId) -> Vec<Symbol> {
        let part = self.part(c);
        self.laid(page).symbols(&self.run).into_iter().filter(|s| s.part == part).collect()
    }

    fn part(&self, c: DeviceId) -> Part {
        Part(self.read.devices_of(c)[0])
    }

    fn act(&mut self, act: Act) {
        self.run.act(act).unwrap();
    }

    fn push(&mut self, c: DeviceId) {
        let part = self.part(c);
        self.act(Act::Press(part));
        self.run.advance(200);
        self.act(Act::LetGo(part));
        self.run.advance(1_500);
    }

    fn at(&self, page: u128, (c, label): (DeviceId, &str)) -> Pt {
        let (t, _) = self.doc.connection_points_of(c).find(|(_, p)| p.label.as_deref() == Some(label)).unwrap();
        ecad_model::connectivity::derive::connection_point_position(&self.doc, PageId(page), t).unwrap()
    }

    /// The pieces that end at a point of a device.
    fn lines(&self, page: u128, point: (DeviceId, &str)) -> Vec<Line> {
        let at = self.at(page, point);
        let ends = |l: &Line| [l.points[0], l.points[l.points.len() - 1]];
        self.conductors(page).lines.into_iter().filter(|l| ends(l).iter().any(|p| p.near(at, 1e-6))).collect()
    }
}

fn running() -> (Shown, MotorCircuit) {
    let m = motor();
    let mut t = Shown::of(m.doc.clone());
    t.push(m.start);
    assert!(matches!(t.run.state(t.part(m.motor)), Some(State::Turning { .. })));
    (t, m)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.02 * b.max(0.01), "{a} is not {b}");
}

#[test]
fn what_is_live_has_the_potential_that_feeds_it() {
    let m = motor();
    let mut t = Shown::of(m.doc.clone());
    let feed = |t: &Shown| t.lines(1, (m.breaker, "2")).remove(0);
    let to_motor = |t: &Shown| t.lines(1, (m.motor, "U1")).remove(0);
    let l1 = Some(default_potential_id("L1"));
    assert_eq!((feed(&t).live, feed(&t).potential), (true, l1), "past the closed breaker it is still L1");
    assert_eq!((to_motor(&t).live, to_motor(&t).potential, to_motor(&t).flow), (false, None, None));
    t.push(m.start);
    let line = to_motor(&t);
    assert_eq!((line.live, line.potential), (true, l1));
    near(line.amps, 4.0);
    near(line.volts, 231.0);
    let others = ["V1", "W1"].map(|w| t.lines(1, (m.motor, w)).remove(0).potential);
    assert_eq!(others, ["L2", "L3"].map(|n| Some(default_potential_id(n))));

    // The return is not live, but it is there and carries the current back.
    let back = t.lines(2, (m.contactor, "A2"));
    assert!(back.iter().all(|l| !l.live && l.potential == Some(default_potential_id("N"))), "{back:?}");
    assert!(back.iter().any(|l| l.flow.is_some()));
    t.act(Act::Lose(Source::Mains(0)));
    assert!(t.conductors(1).lines.iter().all(|l| !l.live && l.potential.is_none() && l.flow.is_none()));
}

#[test]
fn an_arrow_carries_what_comes_in_at_it() {
    let (t, m) = running();
    // No wire goes from the arrow of L2 to the breaker, and the wire of L1 to page 2 goes back out through its arrow.
    for point in ["1", "3", "5"] {
        let line = t.lines(1, (m.breaker, point)).remove(0);
        assert!(line.live);
        near(line.amps, 4.0);
        let to_breaker = line.points[line.points.len() - 1].near(t.at(1, (m.breaker, point)), 1e-6);
        assert_eq!(line.flow, Some(if to_breaker { Flow::Ahead } else { Flow::Back }), "from the arrow to the breaker");
    }
    let control = t.lines(2, (m.control, "1")).remove(0);
    near(control.amps, 0.07);
    assert_eq!(control.wires.len(), 1);
}

#[test]
fn current_goes_out_to_a_load_and_back_from_it() {
    let (t, m) = running();
    let towards = |line: &Line, at: Pt| {
        let is_last = line.points[line.points.len() - 1].near(at, 1e-6);
        (line.flow == Some(Flow::Ahead)) == is_last
    };
    let (a1, a2) = (t.at(2, (m.contactor, "A1")), t.at(2, (m.contactor, "A2")));
    let from_start = t.lines(2, (m.start, "14")).into_iter().filter(|l| l.points.iter().any(|p| p.near(a1, 1e-6)));
    from_start.for_each(|l| assert!(l.flow.is_some() && towards(&l, a1), "{l:?}"));
    let most = t.lines(2, (m.contactor, "A2")).into_iter().max_by(|a, b| a.amps.total_cmp(&b.amps)).unwrap();
    near(most.amps, 0.07);
    assert!(!towards(&most, a2), "back to the neutral: {most:?}");
}

#[test]
fn a_cut_wire_is_live_up_to_its_cut() {
    let (mut t, m) = running();
    let wire = t.lines(2, (m.stop, "12")).remove(0).wires[0];
    t.act(Act::Cut(wire));
    t.run.advance(1_500);
    let shown = t.conductors(2);
    let [cut] = shown.cuts.as_slice() else { panic!("{:?}", shown.cuts) };
    assert_eq!(cut.wire, wire);
    let halves: Vec<&Line> = shown.lines.iter().filter(|l| l.cut).collect();
    let [a, b] = halves.as_slice() else { panic!("{halves:?}") };
    assert!(a.live != b.live && a.flow.is_none() && b.flow.is_none(), "{halves:?}");
    let live = if a.live { a } else { b };
    let from_stop = live.points.iter().any(|p| p.near(t.at(2, (m.stop, "12")), 1e-6));
    assert!(from_stop, "the side of the stop button is the live one");
    assert!(live.points.iter().any(|p| p.near(cut.at, 1e-6)));
    t.act(Act::MendWire(wire));
    assert!(t.conductors(2).cuts.is_empty());
}

#[test]
fn a_wire_over_two_pages_shows_its_cut_where_it_was_cut() {
    let m = motor();
    let mut t = Shown::of(m.doc.clone());
    // L1 from the breaker on page 1 to that of the control circuit on page 2.
    let wire = t.lines(2, (m.control, "1")).remove(0).wires[0];
    t.act(Act::Cut(wire));
    for page in [1, 2] {
        t.cut_on.insert(wire, PageId(page));
        let marks = [1, 2].map(|p| t.conductors(p).cuts.len());
        assert_eq!(marks[page as usize - 1], 1);
        assert_eq!(marks.iter().sum::<usize>(), 1, "one mark, on page {page}");
        assert!(t.lines(1, (m.breaker, "1")).iter().any(|l| l.live));
        assert!(t.lines(2, (m.control, "1")).iter().all(|l| !l.live));
    }
}

#[test]
fn there_is_one_figure_for_a_net_on_a_page() {
    let (t, m) = running();
    let shown = t.conductors(1);
    // Three phases before the breaker, after it, after the contactor and after the overload relay.
    assert_eq!(shown.figures.len(), 12, "{:?}", shown.figures);
    let route = t.lines(1, (m.motor, "U1")).remove(0).route;
    let figure = shown.figures.iter().find(|f| f.route == route).unwrap();
    assert_eq!(figure.to_string(), "231 V  4.00 A");
    for symbol in t.laid(1).symbols(&t.run) {
        assert!(shown.figures.iter().filter(|f| f.free > 0.0).all(|f| !symbol.at.holds(f.at, 0.0)), "a figure stands clear of the symbols");
    }
    let of = |volts, amps, complete| Figure { volts, amps, complete, ..*figure }.to_string();
    assert_eq!(of(24.0, 0.02, false), "24.0 V  ≥ 20 mA");
    assert_eq!(of(24.0, 0.0, true), "24.0 V  0 A");
    assert_eq!(of(231.0, 12.34, true), "231 V  12.3 A");
}

#[test]
fn symbols_show_their_contacts_on_every_page() {
    let m = motor();
    let mut t = Shown::of(m.doc.clone());
    let closed = |t: &Shown, page, c| t.symbols(page, c).iter().flat_map(|s| s.contacts.iter().map(|x| x.closed)).collect::<Vec<_>>();
    assert_eq!((closed(&t, 1, m.contactor), closed(&t, 2, m.contactor)), (vec![false; 3], vec![false]));
    assert_eq!((closed(&t, 1, m.overload), closed(&t, 2, m.overload)), (vec![true; 3], vec![true]));
    t.push(m.start);
    assert_eq!((closed(&t, 1, m.contactor), closed(&t, 2, m.contactor)), (vec![true; 3], vec![true]));
    assert_eq!(t.symbols(1, m.motor)[0].text.as_deref(), Some("forward 100 %"));

    let overload = t.part(m.overload);
    t.act(Act::Trip(overload));
    t.run.advance(100);
    assert_eq!((closed(&t, 1, m.overload), closed(&t, 2, m.overload)), (vec![true; 3], vec![false]));
    for page in [1, 2] {
        let symbol = t.symbols(page, m.overload).remove(0);
        assert!(symbol.flashes && symbol.says == ["tripped by hand"], "{symbol:?}");
    }
    assert!(t.symbols(1, m.breaker).iter().all(|s| !s.flashes && !s.grey));
}

#[test]
fn a_wire_drawn_twice_is_the_same_wire_on_both_lines() {
    let mut b = Board::new();
    b.incoming();
    let lamps = [K::Lamp, K::Lamp].map(|k| b.place(1, k));
    let [upper, lower] = lamps.map(|c| b.point((c, "X1")));
    // Two lines between the same two points.
    b.line(1, upper, lower);
    b.line(1, upper, lower);
    b.wire(1, &[(lamps[0], "X2"), (lamps[1], "X2")]);
    for (name, label) in [("L1", "X1"), ("N", "X2")] {
        let (arrow, at) = (b.arrow(1, name), b.point((lamps[0], label)));
        b.line(1, arrow, at);
    }
    let t = Shown::of(b.finish());
    let shown = t.conductors(1);
    assert_eq!(shown.lines.len(), 5, "each line once");
    let twice: Vec<&Line> = shown.lines.iter().filter(|l| l.live && !l.wires.is_empty()).collect();
    let [one, other] = twice.as_slice() else { panic!("{shown:?}") };
    assert!(one.wires == other.wires && one.flow.is_some() && other.flow.is_some());
    // Neither lamp says what it draws, so the arrow brings in at least what is known.
    let arrow = shown.lines.iter().find(|l| l.live && l.wires.is_empty()).unwrap();
    assert!(arrow.flow.is_some() && !arrow.complete, "{arrow:?}");
    assert!(shown.figures.iter().all(|f| f.to_string().contains('≥')), "{:?}", shown.figures);
}

#[test]
fn a_device_that_nothing_is_known_of_is_grey() {
    let mut b = Board::new();
    let (lamp, box_) = (b.place(1, K::Lamp), b.place(1, K::Lamp));
    b.set(box_, |t| *t = DeviceType::General);
    let t = Shown::of(b.finish());
    assert!(!t.symbols(1, lamp)[0].grey);
    let grey = t.symbols(1, box_).remove(0);
    assert!(grey.grey && grey.state == State::Unknown);
    assert!(offers(&t.run, Thing::Part(grey.part), &BTreeSet::new()).is_empty());
}

#[test]
fn a_place_on_a_page_leads_to_what_is_drawn_there() {
    let m = motor();
    let t = Shown::of(m.doc.clone());
    // The holding contact on page 2 is the contactor's, and the trip contact the overload relay's.
    for (page, c) in [(1, m.contactor), (2, m.contactor), (2, m.overload), (1, m.motor), (2, m.start)] {
        let laid = t.laid(page);
        for symbol in t.symbols(page, c) {
            let middle = Pt::new(f64::midpoint(symbol.at.lo.x, symbol.at.hi.x), f64::midpoint(symbol.at.lo.y, symbol.at.hi.y));
            assert_eq!(laid.part_at(middle), Some(Thing::Part(t.part(c))));
            assert_eq!(laid.part_of(symbol.rep, middle), Some(Thing::Part(t.part(c))));
        }
    }
    assert_eq!(t.laid(1).part_at(Pt::new(5_000.0, 5_000.0)), None);
}

/// Every offer for everything of `run` can be done, and a click does the first of them or none.
fn all_can_be_done(run: &Run) {
    let circuit = run.circuit();
    let mut things: Vec<Thing> = circuit.wires.iter().map(|w| Thing::Wire(w.id)).collect();
    things.extend((0..circuit.mains.len()).map(Thing::Mains));
    for part in (0..circuit.devices.len()).map(Part) {
        things.push(Thing::Part(part));
        things.extend((0..4).filter(|n| run.output(part, *n).is_some()).map(|n| Thing::Output(part, n)));
        things.extend((0..4).filter(|n| run.input(part, *n).is_some()).map(|n| Thing::Input(part, n)));
        things.extend((0..4).flat_map(|n| [Thing::Output(part, n), Thing::Input(part, n)]).filter(|t| run.value(*t).is_some()));
    }
    for thing in things {
        let all = offers(run, thing, &BTreeSet::new());
        assert!(all.iter().skip(1).all(|o| !o.on_click), "{thing:?}: {all:?}");
        for offer in all {
            let mut run = run.clone();
            assert_eq!(run.act(offer.act), Ok(()), "{thing:?}: {offer}");
            assert!(offer.let_go.is_none_or(|act| run.act(act) == Ok(())), "{thing:?}: {offer}");
            let is_harm = matches!(offer.act, Act::Fail { .. } | Act::Cut(_) | Act::Lose(_));
            let is_harm = is_harm || matches!(offer.act, Act::Force { value: Some(_), .. } | Act::ForceValue { .. });
            assert!(!(offer.on_click && is_harm), "a click does no harm: {thing:?}: {offer}");
        }
    }
}

#[test]
fn whatever_is_offered_can_be_done() {
    let (t, m) = running();
    all_can_be_done(&t.run);
    let mut tripped = t.run.clone();
    for part in [m.overload, m.breaker, m.control].map(|c| t.part(c)) {
        tripped.act(Act::Trip(part)).unwrap();
    }
    all_can_be_done(&tripped);
    let mut worn = t.run.clone();
    worn.act(Act::Fail { thing: Thing::Part(t.part(m.motor)), fault: Fault::BurntOut }).unwrap();
    worn.act(Act::Lose(Source::Mains(0))).unwrap();
    all_can_be_done(&worn);

    let mut values = a_loop();
    let said = |values: &Loop, thing: Thing| offers(&values.bench.run, thing, &BTreeSet::new()).iter().map(ToString::to_string).collect::<Vec<_>>();
    let input = Thing::Input(values.card, 1);
    all_can_be_done(&values.bench.run);
    assert_eq!(
        (said(&values, Thing::Part(values.sensor)), said(&values, input)),
        (vec!["Set to 10".into(), "Under range".into(), "Over range".into()], vec!["Force to 4".to_string(), "Force to 20".into()])
    );
    values.bench.run.act(Act::ForceValue { device: values.card, channel: 1, to: 4.0 }).unwrap();
    all_can_be_done(&values.bench.run);
    assert_eq!(said(&values, input), ["Stop forcing", "Force to 20"]);

    let (mut bench, parts) = machine();
    bench.run.advance(100);
    all_can_be_done(&bench.run);
    let [breaker, supply, card, ..] = parts;
    bench.run.act(Act::Force { device: card, channel: 0, value: Some(true) }).unwrap();
    bench.run.act(Act::Lose(Source::Supply(supply))).unwrap();
    bench.run.act(Act::Switch { device: breaker, on: false }).unwrap();
    all_can_be_done(&bench.run);
}

#[test]
fn a_click_works_a_device() {
    let (t, m) = running();
    let click = |run: &Run, c: DeviceId| {
        let first = offers(run, Thing::Part(t.part(c)), &BTreeSet::new()).into_iter().find(|o| o.on_click);
        first.map(|o| (o.to_string(), o.let_go.is_some()))
    };
    assert_eq!(click(&t.run, m.stop), Some(("Press and hold".into(), true)));
    assert_eq!(click(&t.run, m.breaker), Some(("Switch off".into(), false)));
    assert_eq!(click(&t.run, m.overload), Some(("Trip".into(), false)));
    assert_eq!((click(&t.run, m.motor), click(&t.run, m.contactor)), (None, None));
    let mut run = t.run.clone();
    for c in [m.breaker, m.overload] {
        run.act(Act::Trip(t.part(c))).unwrap();
    }
    assert_eq!(click(&run, m.breaker), Some(("Switch on".into(), false)));
    assert_eq!(click(&run, m.overload), Some(("Reset".into(), false)));
}
