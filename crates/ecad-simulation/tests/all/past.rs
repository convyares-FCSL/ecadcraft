//! Nothing that opens may do nothing without a word: what is off with things live behind it, because a name leads past it, is told.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::symbols::StarterKey as K;
use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::geometry::units::Volts;
use ecad_model::objects::route::RouteEnd;
use ecad_model::{ConnectionPointId, DeviceId, Document, RouteId};
use ecad_simulation::model::{Part, Point, Way};
use ecad_simulation::read::{Doubt, Is, Read, TakenFor};
use ecad_simulation::run::{Act, State};

use super::fed_side::{note, protects};
use super::grey::{Tried, line};
use super::reader::{At, Board};

const DC: Supply = Supply::Dc { nominal: Volts(24.0) };

// ---- The property, worked out the long way: each device opened for itself, over every drawing the tests read.

/// What is joined to what, by a number for each group.
struct Groups(Vec<usize>);

impl Groups {
    fn of(points: usize, links: impl IntoIterator<Item = [Point; 2]>) -> Groups {
        let mut out = Groups((0..points).collect());
        for [a, b] in links {
            let (a, b) = (out.0[a], out.0[b]);
            if a != b {
                out.0.iter_mut().filter(|x| **x == a).for_each(|x| *x = b);
            }
        }
        out
    }

    fn one(&self, w: &Way) -> bool {
        self.0[w.ends[0]] == self.0[w.ends[1]]
    }
}

/// The points that the lines of the pages join, with no arrow leading on to another of its name.
fn drawn_lines(doc: &Document, read: &Read) -> Vec<[Point; 2]> {
    let first = read.circuit.points;
    let routes: BTreeMap<RouteId, usize> = doc.routes().keys().enumerate().map(|(i, r)| (*r, first + i)).collect();
    let mut out = Vec::new();
    for (id, route) in doc.routes() {
        for end in route.ends {
            match end {
                RouteEnd::Point(t) => out.extend(read.point_of(t).map(|p| [routes[id], p])),
                RouteEnd::On { route, .. } => out.push([routes[id], routes[&route]]),
                RouteEnd::Free => {}
            }
        }
    }
    out
}

/// Every device that opens and takes nothing away has its two ends joined by drawn lines, or is told.
pub(super) fn is_told(doc: &Document, read: &Read) {
    let c = &read.circuit;
    let net = |p: Point| if let Is::Point(t) = read.points[p] { doc.connectivity().net_of_connection_point(t) } else { None };
    let is_arrow = |p: Point| matches!(read.points[p], Is::Point(t) if doc.connection_points()[&t].device().is_none());
    // A join that the reading made of a name goes to a potential that comes in, or from one net to another of one name.
    let carried = |p: Point| -> Vec<&PotentialDef> {
        let Some(net) = net(p).and_then(|n| doc.connectivity().net(n)) else { return Vec::new() };
        let wiring = &doc.settings().wiring;
        let named =
            |x: &&PotentialDef| net.potentials.contains_key(&x.id) || net.names.iter().any(|n| wiring.potential(n).is_some_and(|y| y.id == x.id));
        wiring.potentials.iter().filter(named).collect()
    };
    let is_read = |[a, b]: &[Point; 2]| {
        let device = |p: Point| if let Is::Point(t) = read.points[p] { doc.connection_points()[&t].device() } else { None };
        net(*a).is_none() || net(*b).is_none() || net(*a) != net(*b) && device(*a) != device(*b)
    };
    let (by_reading, others): (Vec<[Point; 2]>, Vec<[Point; 2]>) = c.joins.iter().copied().partition(is_read);
    let wires: Vec<[Point; 2]> = c.wires.iter().map(|w| w.ends).collect();
    let points = c.points + doc.routes().len();
    // An arrow's own join can lead through its name.
    let inside = others.iter().copied().filter(|j| !j.iter().any(|p| is_arrow(*p)));
    let by_lines = Groups::of(points, inside.chain(drawn_lines(doc, read)));
    let by_names = Groups::of(points, wires.iter().chain(&c.joins).copied());
    for (i, d) in c.devices.iter().enumerate().filter(|(_, d)| d.kind.is_some()) {
        let closed = |but: usize| {
            c.devices.iter().enumerate().filter(move |(j, d)| *j != but && d.kind.is_some()).flat_map(|(_, d)| d.ways.iter().map(|w| w.ends))
        };
        let as_drawn = Groups::of(points, wires.iter().chain(&others).copied().chain(closed(i)));
        let as_read = Groups::of(points, wires.iter().chain(&others).chain(&by_reading).copied().chain(closed(i)));
        let goes_back = |w: &Way| {
            let on: Vec<&PotentialDef> = w.ends.into_iter().flat_map(carried).collect();
            !on.is_empty() && on.iter().all(|p| p.goes_back())
        };
        let is_past = |w: &&Way| !by_lines.one(w) && (by_names.one(w) || as_read.one(w) && !as_drawn.one(w));
        let past: Vec<&Way> = d.ways.iter().filter(is_past).collect();
        let is_excused = past.iter().all(|w| goes_back(w)) && d.ways.iter().any(|w| !goes_back(w));
        let is_past_it = read.supposed.iter().any(|s| s.taken == TakenFor::PastIt && s.by == Part(i));
        if past.is_empty() || is_excused {
            // The other way round: with one way open, and all else closed, a name leads past it.
            let is_led_past = |(n, w): (usize, &Way)| {
                let rest = || closed(i).chain(d.ways.iter().enumerate().filter(move |(m, _)| *m != n).map(|(_, w)| w.ends));
                let as_drawn = Groups::of(points, wires.iter().chain(&others).copied().chain(rest()));
                let as_read = Groups::of(points, wires.iter().chain(&others).chain(&by_reading).copied().chain(rest()));
                !by_lines.one(w) && (by_names.one(w) || as_read.one(w) && !as_drawn.one(w))
            };
            let is_right = !is_past_it || d.ways.iter().enumerate().any(is_led_past);
            assert!(is_right, "device {i}, {:?}, is told and takes something away: {:?}", d.kind, read.supposed);
            continue;
        }
        let at: BTreeSet<ConnectionPointId> =
            past.iter().flat_map(|w| w.ends).filter_map(|p| if let Is::Point(t) = read.points[p] { Some(t) } else { None }).collect();
        let is_one = |doubt: &Doubt| matches!(doubt, Doubt::Joined { at: ends } if ends.iter().all(|t| at.contains(t)));
        let told = is_past_it || read.doubts.iter().any(is_one);
        assert!(told, "device {i}, {:?}, does nothing when it opens, and nothing says so: {:?} {:?}", d.kind, read.supposed, read.doubts);
    }
}

// ---- The cases.

fn lamp(b: &mut Board, page: u128, from: &str, to: &str) -> DeviceId {
    let lamp = b.place(page, K::Lamp);
    b.arrow_to(page, from, (lamp, "X1"));
    b.arrow_to(page, to, (lamp, "X2"));
    lamp
}

fn terminal_at(b: &mut Board, at: At) -> DeviceId {
    let x = b.terminal(1, K::TerminalBlock2, None, "1");
    b.wire(1, &[(x, "1"), at]);
    x
}

/// The devices that a name leads past, by name.
fn past(t: &Tried) -> Vec<String> {
    let of = t.read.supposed.iter().filter(|s| s.taken == TakenFor::PastIt);
    of.map(|s| t.name(t.read.circuit.devices[s.by.0].id)).collect()
}

fn switch(t: &mut Tried, device: DeviceId, on: bool) {
    t.act(|device| Act::Switch { device, on }, device);
}

/// A terminal, `first`, arrows of L1 with a lamp, and `second` from the same arrows by its terminal `to_arrows` to a terminal at its other.
struct Two {
    t: Tried,
    switches: [DeviceId; 2],
    lamp: DeviceId,
}

fn two(keys: [K; 2], to_arrows: &'static str, named: bool, typed: bool) -> Two {
    let mut b = Board::new();
    b.incoming();
    let make = |b: &mut Board, key: K| if key == K::Isolator3 { b.place(1, key) } else { protects(b, key) };
    let first = make(&mut b, keys[0]);
    let x0 = terminal_at(&mut b, (first, "1"));
    b.arrow_to(1, "L1", (first, "2"));
    let second = make(&mut b, keys[1]);
    b.arrow_to(1, "L1", (second, to_arrows));
    let out = if to_arrows == "1" { "2" } else { "1" };
    terminal_at(&mut b, (second, out));
    let lamp = lamp(&mut b, 2, "L1", "N");
    if named {
        b.carries((first, "1"), "L1");
        b.carries((second, out), "L1");
    }
    if typed {
        b.potential("L1", move |p| p.fed_by = Some(x0));
    }
    Two { t: Tried::of(&b.finish(), "{}"), switches: [first, second], lamp }
}

/// Terminals, a main switch, the arrows of L1, and a fuse from there to more terminals, which look as much like the way in as the first ones.
#[test]
fn a_second_way_in_past_the_main_switch_is_told() {
    for (main, named) in [(K::Isolator3, false), (K::Isolator3, true), (K::Mcb1, false), (K::Mcb1, true)] {
        let Two { mut t, switches: [q0, f5], lamp } = two([main, K::Mcb1], "2", named, false);
        let case = format!("{main:?}, named {named}");
        assert_eq!(t.state(lamp), State::Lit, "{case}");
        // Live by X5 while Q0 is off, and told of both.
        switch(&mut t, q0, false);
        assert_eq!((t.state(lamp), past(&t)), (State::Lit, vec![t.name(q0), t.name(f5)]), "{case}");
        switch(&mut t, f5, false);
        assert_eq!(t.state(lamp), State::Off, "{case}: the arrows have no mains of their own");
    }
}

/// The table says that L1 comes in at X0.
#[test]
fn the_way_in_that_is_typed_is_the_only_one() {
    for (main, named) in [(K::Isolator3, false), (K::Isolator3, true), (K::Mcb1, false), (K::Mcb1, true)] {
        let Two { mut t, switches: [q0, f5], lamp } = two([main, K::Mcb1], "2", named, true);
        assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![]), "{main:?}, named {named}");
        switch(&mut t, f5, false);
        assert_eq!((t.state(lamp), t.is_live((f5, "1"))), (State::Lit, false), "{main:?}, named {named}");
        switch(&mut t, f5, true);
        switch(&mut t, q0, false);
        assert_eq!((t.state(lamp), t.is_live((f5, "1"))), (State::Off, false), "{main:?}, named {named}");
    }
}

/// Two intakes on one busbar: either feeds it alone.
#[test]
fn two_intakes_on_one_busbar_are_told() {
    for named in [false, true] {
        for key in [K::Isolator3, K::Mcb1] {
            let Two { mut t, switches, lamp } = two([key; 2], "2", named, false);
            assert_eq!(past(&t), switches.map(|q| t.name(q)), "{key:?}, named {named}");
            for off in switches {
                switch(&mut t, off, false);
                assert_eq!(t.state(lamp), State::Lit, "{key:?}, named {named}");
                switch(&mut t, off, true);
            }
            switches.into_iter().for_each(|q| switch(&mut t, q, false));
            assert_eq!(t.state(lamp), State::Off, "{key:?}, named {named}: with both off it is dead");
        }
    }
}

/// 1L1 is drawn at both sides of F2. That it is typed as fed by F1 takes nothing away from that.
#[test]
fn a_line_typed_as_fed_and_drawn_at_both_sides_of_a_fuse_is_told() {
    for is_typed in [false, true] {
        let mut b = Board::new();
        b.incoming();
        line(&mut b, "1L1", None);
        let [f1, f2] = [K::Mcb1; 2].map(|key| protects(&mut b, key));
        b.arrow_to(1, "L1", (f1, "1"));
        b.arrow_to(1, "1L1", (f1, "2"));
        b.arrow_to(1, "1L1", (f2, "1"));
        b.arrow_to(1, "1L1", (f2, "2"));
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(f2, "2"), (lamp, "X1")]);
        b.arrow_to(1, "N", (lamp, "X2"));
        if is_typed {
            b.potential("1L1", move |p| p.fed_by = Some(f1));
        }
        let mut t = Tried::of(&b.finish(), "{}");
        switch(&mut t, f2, false);
        assert_eq!((t.state(lamp), past(&t)), (State::Lit, vec![t.name(f2)]), "typed {is_typed}");
        switch(&mut t, f1, false);
        assert_eq!(t.state(lamp), State::Off, "typed {is_typed}");
    }
}

/// L1 comes to terminal 2 by an arrow; at terminal 1 are a lamp and a terminal with no name. As with an MCB, so with all that open.
#[test]
fn whatever_opens_and_is_fed_from_its_lower_side_is_told_as_a_breaker_is() {
    for key in [K::Mcb1, K::Rcd2, K::Isolator3] {
        for is_out_first in [false, true] {
            let mut b = Board::new();
            b.incoming();
            let device = if key == K::Mcb1 { protects(&mut b, key) } else { b.place(1, key) };
            let lamp = b.place(1, K::Lamp);
            b.wire(1, &[(device, "1"), (lamp, "X1")]);
            b.arrow_to(1, "N", (lamp, "X2"));
            if is_out_first {
                terminal_at(&mut b, (device, "1"));
            }
            b.arrow_to(1, "L1", (device, "2"));
            if !is_out_first {
                terminal_at(&mut b, (device, "1"));
            }
            let mut t = Tried::of(&b.finish(), "{}");
            assert_eq!((t.state(lamp), note(&t)), (State::Lit, vec![TakenFor::FedHere]), "{key:?}, {is_out_first}");
            // It is said where it was taken to come in: that side stays live.
            let taken = t.read.supposed[0].at.unwrap().first();
            switch(&mut t, device, false);
            assert!(t.run.is_live(t.read.point_of(taken).unwrap()), "{key:?}, {is_out_first}");
        }
    }
}

/// 24V by an arrow at both sides of a contact of a contactor.
#[test]
fn a_contact_between_two_arrows_of_one_name_is_told() {
    let mut b = Board::new();
    b.dc_24v();
    let safe = b.place(1, K::Coil);
    let contact = b.add(1, K::No, safe);
    for end in contact {
        let arrow = b.arrow(1, "24V");
        b.line(1, arrow, end);
    }
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!(past(&t), [t.name(safe)]);
}

/// The name of an arrow need be no potential.
#[test]
fn a_contact_between_two_arrows_of_a_name_that_is_no_potential_is_told() {
    let mut b = Board::new();
    let button = b.place(1, K::Pbno);
    b.arrow_to(1, "GO", (button, "13"));
    b.arrow_to(1, "GO", (button, "14"));
    let t = Tried::of(&b.finish(), "{}");
    let told: Vec<String> = t.read.doubts.iter().map(|d| d.sentence(|is| t.called(is)).english()).collect();
    let ends = ["13", "14"].map(|end| format!("{}:{end}", t.name(button)));
    assert!(matches!(told.as_slice(), [one] if ends.iter().all(|end| one.contains(end))), "{told:?}, {ends:?}");
}

/// A fuse in the 0 V with 0V at both sides is told; of a breaker for both conductors the 0 V alone is not, and the line is.
#[test]
fn a_way_back_past_a_fuse_is_told_and_beside_a_line_it_is_not() {
    let mut b = Board::new();
    b.dc_24v();
    let fuse = protects(&mut b, K::Fuse);
    ["1", "2"].into_iter().for_each(|end| {
        b.arrow_to(1, "0V", (fuse, end));
    });
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!(past(&t), [t.name(fuse)]);

    for of_line in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let breaker = b.place(1, K::Mcb2);
        ["3", "4"].into_iter().for_each(|end| {
            b.arrow_to(1, "N", (breaker, end));
        });
        b.arrow_to(1, "L1", (breaker, "1"));
        let lamp = b.place(1, K::Lamp);
        b.wire(1, &[(breaker, "2"), (lamp, "X1")]);
        b.arrow_to(1, "N", (lamp, "X2"));
        if of_line {
            b.arrow_to(1, "L1", (breaker, "2"));
        }
        let t = Tried::of(&b.finish(), "{}");
        assert_eq!(past(&t), if of_line { vec![t.name(breaker)] } else { vec![] }, "{of_line}");
    }
}

/// Three poles with their line at both sides: one row, which names the device, a line and the two places.
#[test]
fn a_device_is_told_once_for_all_its_poles() {
    let mut b = Board::new();
    b.incoming();
    let main = b.place(1, K::Isolator3);
    for (name, ends) in [("L1", ["1", "2"]), ("L2", ["3", "4"]), ("L3", ["5", "6"])] {
        ends.into_iter().for_each(|end| {
            b.arrow_to(1, name, (main, end));
        });
    }
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!(note(&t), [TakenFor::PastIt]);
    let row = &t.read.supposed[0];
    let places: Vec<String> = row.at.unwrap().all().map(|at| t.called(Is::Point(at))).collect();
    assert_eq!((t.potential_name(row.line), places), ("L1".to_string(), ["1", "2"].map(|end| format!("{}:{end}", t.name(main))).to_vec()));
}

/// What a line drawn past a fuse does is on the page for all to see.
#[test]
fn a_drawn_bridge_past_a_fuse_is_not_told() {
    for by_arrow in [false, true] {
        let mut b = Board::new();
        b.incoming();
        let fuse = protects(&mut b, K::Fuse);
        b.arrow_to(1, "L1", (fuse, "1"));
        b.wire(1, &[(fuse, "1"), (fuse, "2")]);
        if by_arrow {
            b.arrow_to(1, "L1", (fuse, "2"));
        }
        assert_eq!(note(&Tried::of(&b.finish(), "{}")), vec![], "{by_arrow}");
    }
    // Round two breakers in a ring, each from an arrow of its own.
    let mut b = Board::new();
    b.incoming();
    let ring = [K::Mcb1; 2].map(|key| protects(&mut b, key));
    ring.into_iter().for_each(|breaker| b.arrow_to(1, "L1", (breaker, "1")));
    let lamp = b.place(1, K::Lamp);
    ring.into_iter().for_each(|breaker| b.wire(1, &[(breaker, "2"), (lamp, "X1")]));
    b.arrow_to(1, "N", (lamp, "X2"));
    assert_eq!(note(&Tried::of(&b.finish(), "{}")), vec![]);
}

/// Two poles side by side as one, between two places that the reading joins.
#[test]
fn poles_side_by_side_do_not_hide_each_other() {
    let mut b = Board::new();
    b.incoming();
    let main = b.place(1, K::Isolator3);
    b.wire(1, &[(main, "1"), (main, "3")]);
    b.wire(1, &[(main, "2"), (main, "4")]);
    terminal_at(&mut b, (main, "1"));
    let other = protects(&mut b, K::Mcb1);
    b.arrow_to(1, "L1", (main, "2"));
    b.arrow_to(1, "L1", (other, "2"));
    terminal_at(&mut b, (other, "1"));
    b.carries((main, "1"), "L1");
    b.carries((other, "1"), "L1");
    let t = Tried::of(&b.finish(), "{}");
    assert_eq!(past(&t), [t.name(main), t.name(other)]);
}

/// The one way round a pole that is drawn goes through the next pole of the same switch, which opens with it.
#[test]
fn a_way_round_a_pole_through_another_pole_of_its_own_is_none() {
    let mut b = Board::new();
    b.incoming();
    let main = b.place(1, K::Isolator3);
    let [f1, f2, other] = [K::Mcb1; 3].map(|key| protects(&mut b, key));
    for (fuse, ends) in [(f1, ["1", "3"]), (f2, ["2", "4"])] {
        b.wire(1, &[(main, ends[0]), (fuse, "1")]);
        b.wire(1, &[(fuse, "2"), (main, ends[1])]);
    }
    terminal_at(&mut b, (main, "1"));
    b.arrow_to(1, "L1", (main, "2"));
    b.arrow_to(1, "L1", (other, "2"));
    terminal_at(&mut b, (other, "1"));
    b.carries((main, "1"), "L1");
    b.carries((other, "1"), "L1");
    let mut t = Tried::of(&b.finish(), "{}");
    assert!(past(&t).contains(&t.name(main)), "{:?}", t.read.supposed);
    switch(&mut t, main, false);
    assert!(t.is_live((main, "2")));
}

/// A cabinet as it is drawn as a rule: nothing is told of it.
#[test]
fn nothing_is_told_of_a_right_drawing() {
    for (main, named) in [(K::Isolator3, false), (K::Isolator3, true), (K::Mcb3, false), (K::Mcb3, true)] {
        let mut b = Board::new();
        b.incoming();
        b.dc_24v();
        // The table has a voltage for 24V, and a power supply makes it.
        let x0 = [1, 2, 3].map(|_| b.terminal(1, K::TerminalBlock2, None, "1"));
        let q0 = b.place(1, main);
        for (x, (name, [fed, out])) in x0.into_iter().zip([("L1", ["1", "2"]), ("L2", ["3", "4"]), ("L3", ["5", "6"])]) {
            b.wire(1, &[(x, "1"), (q0, fed)]);
            b.arrow_to(1, name, (q0, out));
            if named {
                b.carries((q0, fed), name);
            }
        }
        // Ahead of the main switch: the light of the cabinet, and a socket at terminals.
        let [f1, f2] = [K::Mcb1; 2].map(|key| protects(&mut b, key));
        b.wire(1, &[(q0, "1"), (f1, "1")]);
        let light = b.place(1, K::Lamp);
        b.wire(1, &[(f1, "2"), (light, "X1")]);
        b.arrow_to(1, "N", (light, "X2"));
        b.wire(1, &[(q0, "3"), (f2, "1")]);
        terminal_at(&mut b, (f2, "2"));
        // Behind it: a socket through an RCD and a breaker for both conductors.
        let rcd = b.place(1, K::Rcd2);
        b.arrow_to(1, "L3", (rcd, "1"));
        b.arrow_to(1, "N", (rcd, "N1"));
        let both = b.place(1, K::Mcb2);
        b.wire(1, &[(rcd, "2"), (both, "1")]);
        b.wire(1, &[(rcd, "N2"), (both, "3")]);
        ["2", "4"].into_iter().for_each(|end| {
            terminal_at(&mut b, (both, end));
        });
        // 24 V, and ten fuses from it.
        let (f3, psu) = (protects(&mut b, K::Mcb1), b.place(1, K::Psu));
        b.arrow_to(1, "L2", (f3, "1"));
        b.wire(1, &[(f3, "2"), (psu, "L")]);
        b.arrow_to(1, "N", (psu, "N"));
        b.arrow_to(1, "24V", (psu, "+"));
        b.arrow_to(1, "0V", (psu, "-"));
        let names = ["24V1", "24V2", "24V3", "24V4", "24V5", "24V6", "24V7", "24V8", "24V9", "24V10"];
        for name in names {
            line(&mut b, name, Some(DC));
            let fuse = protects(&mut b, K::Fuse);
            b.arrow_to(1, "24V", (fuse, "1"));
            b.arrow_to(1, name, (fuse, "2"));
            lamp(&mut b, 3, name, "0V");
        }
        // Two breakers from one line, onto a change-over.
        let over = b.place(1, K::Swco);
        for end in ["12", "14"] {
            let breaker = protects(&mut b, K::Mcb1);
            b.arrow_to(1, "L1", (breaker, "1"));
            b.wire(1, &[(breaker, "2"), (over, end)]);
        }
        let last = b.place(1, K::Lamp);
        b.wire(1, &[(over, "11"), (last, "X1")]);
        b.arrow_to(1, "N", (last, "X2"));
        let mut t = Tried::of(&b.finish(), "{}");
        let case = format!("{main:?}, named {named}");
        let told: Vec<String> = t
            .read
            .supposed
            .iter()
            .map(|s| format!("{} {:?} {}", t.potential_name(s.line), s.taken, t.name(t.read.circuit.devices[s.by.0].id)))
            .collect();
        assert_eq!((told, &t.read.doubts), (vec![], &vec![]), "{case}");
        assert_eq!([light, last].map(|h| t.state(h)), [State::Lit; 2], "{case}");
        switch(&mut t, q0, false);
        assert_eq!([light, last].map(|h| t.state(h)), [State::Lit, State::Off], "{case}");
    }
}

/// 1L1 is typed as fed by F1. Past F2 its name stands at terminals too: it comes from F1, and F2 takes the terminals away.
#[test]
fn what_a_line_is_typed_as_fed_by_says_which_side_of_the_next_fuse_is_fed() {
    for [fed, out] in [["1", "2"], ["2", "1"]] {
        let mut b = Board::new();
        b.incoming();
        line(&mut b, "1L1", None);
        let [f1, f2] = [K::Mcb1; 2].map(|key| protects(&mut b, key));
        b.arrow_to(1, "L1", (f1, "1"));
        b.arrow_to(1, "1L1", (f1, "2"));
        b.arrow_to(1, "1L1", (f2, fed));
        let x = terminal_at(&mut b, (f2, out));
        b.carries((f2, out), "1L1");
        b.potential("1L1", move |p| p.fed_by = Some(f1));
        let mut t = Tried::of(&b.finish(), "{}");
        assert_eq!((t.is_live((x, "1")), note(&t)), (true, vec![]), "fed at {fed}");
        switch(&mut t, f2, false);
        assert!(!t.is_live((x, "1")), "fed at {fed}");
    }
}

/// Drawings made by chance, of a few places that devices, wires, names and terminals join: what is told is held against the long way.
#[test]
fn drawings_made_by_chance_are_told_right() {
    let mut told = 0;
    for seed in 0..100_u64 {
        let mut state = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
        let mut any = |of: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 20) as usize % of
        };
        let mut b = Board::new();
        b.incoming();
        b.dc_24v();
        let mut ends: Vec<At> = Vec::new();
        for _ in 0..2 + any(5) {
            let (key, labels): (K, &[&'static str]) = [
                (K::Mcb1, &["1", "2"][..]),
                (K::Fuse, &["1", "2"]),
                (K::Mcb2, &["1", "2", "3", "4"]),
                (K::Rcd2, &["1", "2", "N1", "N2"]),
                (K::Isolator3, &["1", "2", "3", "4"]),
                (K::Pbno, &["13", "14"]),
                (K::Swco, &["11", "12", "14"]),
                (K::Lamp, &["X1", "X2"]),
            ][any(8)];
            let device = b.place(1, key);
            ends.extend(labels.iter().map(|label| (device, *label)));
        }
        let mut wired = BTreeSet::new();
        for _ in 0..any(6) {
            let (a, z) = (any(ends.len()), any(ends.len()));
            if a != z && wired.insert([a.min(z), a.max(z)]) {
                b.wire(1, &[ends[a], ends[z]]);
            }
        }
        for at in ends.iter().copied() {
            match any(5) {
                0 | 1 => b.arrow_to(1, ["L1", "L1", "24V", "N", "0V"][any(5)], at),
                2 => {
                    terminal_at(&mut b, at);
                    if any(3) > 0 {
                        b.carries(at, ["L1", "L1", "24V", "N"][any(4)]);
                    }
                }
                _ => {}
            }
        }
        // Holds it against the long way.
        let doc = b.finish();
        let read = ecad_simulation::read::read(&doc);
        is_told(&doc, &read);
        told += usize::from(read.supposed.iter().any(|s| s.taken == TakenFor::PastIt));
    }
    assert!((15..100).contains(&told), "{told} of them have something to tell");
}
