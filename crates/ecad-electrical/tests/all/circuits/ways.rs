//! What each wire carries on random circuits: nets of wires with rings and branches, joined by contacts in parallel and in
//! series, by the fuse and disconnect terminals of one strip and by the poles of the breaker itself and of another below it,
//! in series and apart; half of them drawn too, with lines that close rings, go on by arrows or are tapped from a rail between two arrows. Held against a slow reference that follows every way to
//! every load, one wire at a time. No wire ever reads less, and where nothing is unknown it reads just that.
//!
//! `ECAD_WAYS_CASES` sets how many circuits, `ECAD_WAYS_SEED` the first.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::circuits::RatedSubject;
use ecad_electrical::circuits::budget::{self, Options};
use ecad_electrical::circuits::from_supply::{FromSupply, Own};
use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree::{self, LoadTree, SourceKey};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::symbols::catalogue::starter;
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Breaker, Load, Operator, Protection, Switching, TerminalStrip};
use ecad_model::{
    Aid, AidId, Color, ConductorId, ConnectionPoint, ConnectionPointId, DefinitionId, Device, DeviceId, DeviceType, Document, Form, Item, ItemId,
    ItemKind, LayerId, NetId, PageId, PartRole, PointRole, Pt, Representation, RepresentationId, Role, Route, RouteEnd, RouteId, Style, Subject,
    SymbolInstance, Wire, WireId,
};

use super::wire_loads::Rng;

/// What a point of a net is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Is {
    /// The breaker's output.
    Source,
    /// A load of so many amperes; 0 for a terminal that draws nothing.
    Load(f64),
    /// One side of a crossing: its number.
    Side(usize),
}

/// What joins two nets.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Contact,
    Disconnect,
    /// Current goes from its first side to its second.
    Fuse,
    /// A pole of a breaker, from its supply side to its output: 0 is the source itself.
    Pole(usize),
}

/// What feeds a wire: a breaker by its number, or the fuse of a crossing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Source {
    Breaker(usize),
    /// A breaker that a way past it leads back into, by its output at this point: current comes in at one of its poles.
    ByOne(usize, usize),
    Fuse(usize),
}

impl Source {
    fn breaker(self) -> Option<usize> {
        match self {
            Source::Breaker(q) | Source::ByOne(q, _) => Some(q),
            Source::Fuse(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
struct Circuit {
    /// Every point, with its net.
    points: Vec<(usize, Is)>,
    /// Between two points of one net.
    wires: Vec<(usize, usize)>,
    /// Between two points of two nets.
    crossings: Vec<(Kind, usize, usize)>,
    nets: usize,
    /// How it is drawn, when it is: a line for each wire, in order, then the other half of those drawn in two and the lines
    /// that make rings no wire shows.
    lines: Vec<(usize, Goes)>,
    /// The net of each arrow, all of one net's of one name. The first is numbered after the last point.
    arrows: Vec<usize>,
    /// The lines each wire that is not drawn in one is drawn by.
    halves: BTreeMap<usize, Vec<usize>>,
}

/// What a line from a point goes to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Goes {
    To(usize),
    /// Another line, at this part of its length.
    On(usize, f64),
}

/// Which arrows of one name are one place.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Arrows {
    Apart,
    Joined,
    /// With all that only lines join to one of them.
    WithTheirRails,
}

/// The loads each wire leads to, by the source that feeds it (the last passed) and by its end the current comes in at.
type Leads = Vec<BTreeMap<Way, BTreeSet<usize>>>;
type Way = (Source, usize);

impl Circuit {
    fn random(rng: &mut Rng) -> Circuit {
        let nets = 2 + rng.below(4);
        let mut points = vec![(0, Is::Source)];
        for n in 0..nets {
            for _ in 0..rng.below(3) + usize::from(n + 1 == nets) {
                let amps = if rng.below(5) == 0 { 0.0 } else { (1 + rng.below(40)) as f64 / 8.0 };
                points.push((n, Is::Load(amps)));
            }
        }
        let mut crossings = Vec::new();
        let mut cross = |rng: &mut Rng, points: &mut Vec<(usize, Is)>, a: usize, b: usize| {
            let kind = [Kind::Contact, Kind::Contact, Kind::Disconnect, Kind::Fuse, Kind::Pole(0), Kind::Pole(1)][rng.below(6)];
            // A fuse and a pole are fed from the net nearer the source.
            let (a, b) = if matches!(kind, Kind::Fuse | Kind::Pole(_)) || rng.below(2) == 0 { (a.min(b), a.max(b)) } else { (a, b) };
            points.push((a, Is::Side(crossings.len())));
            points.push((b, Is::Side(crossings.len())));
            crossings.push((kind, points.len() - 2, points.len() - 1));
        };
        for n in 1..nets {
            let from = rng.below(n);
            cross(rng, &mut points, from, n);
        }
        // More ways: beside another, or anywhere.
        for _ in 0..rng.below(4) {
            let a = rng.below(nets);
            let b = (a + 1 + rng.below(nets - 1)) % nets;
            cross(rng, &mut points, a, b);
        }
        let mut wires = Vec::new();
        for n in 0..nets {
            let mut on: Vec<usize> = (0..points.len()).filter(|p| points[*p].0 == n).collect();
            for i in (1..on.len()).rev() {
                on.swap(i, rng.below(i + 1));
            }
            for i in 1..on.len() {
                wires.push((on[rng.below(i)], on[i]));
            }
            if on.len() > 2 && rng.below(4) == 0 {
                let a = rng.below(on.len());
                wires.push((on[a], on[(a + 1 + rng.below(on.len() - 1)) % on.len()]));
            }
        }
        for i in (1..wires.len()).rev() {
            wires.swap(i, rng.below(i + 1));
            if rng.below(2) == 0 {
                wires[i] = (wires[i].1, wires[i].0);
            }
        }
        let mut c = Circuit { points, wires, crossings, nets, lines: Vec::new(), arrows: Vec::new(), halves: BTreeMap::new() };
        if rng.below(2) == 0 {
            c.draw(rng);
        }
        c
    }

    fn draw(&mut self, rng: &mut Rng) {
        self.lines = self.wires.iter().map(|(a, b)| (*a, Goes::To(*b))).collect();
        let part = |rng: &mut Rng| (1 + rng.below(7)) as f64 / 8.0;
        for w in 0..self.wires.len() {
            // Not to the end of the wire, but to another line that goes there.
            let (a, b) = self.wires[w];
            let there = |(v, (x, y)): (usize, &(usize, usize))| v < w && (*x == b || *y == b);
            let on: Vec<usize> = self.wires.iter().enumerate().filter(|x| there(*x)).map(|(v, _)| v).collect();
            if !on.is_empty() && rng.below(3) == 0 {
                self.lines[w] = (a, Goes::On(on[rng.below(on.len())], part(rng)));
            }
        }
        for w in 0..self.wires.len() {
            let (a, b) = self.wires[w];
            if self.lines[w].1 != Goes::To(b) || rng.below(3) > 0 {
                continue;
            }
            let mut arrow = || {
                self.arrows.push(self.points[a].0);
                self.points.len() + self.arrows.len() - 1
            };
            let (first, second) = (arrow(), arrow());
            let next = self.lines.len();
            if rng.below(2) == 0 {
                self.lines[w].1 = Goes::To(first);
                self.lines.push((b, Goes::To(second)));
                self.halves.insert(w, vec![w, next]);
            } else {
                // Both tapped from a rail.
                self.lines[w].1 = Goes::On(next, 0.25);
                self.lines.extend([(first, Goes::To(second)), (b, Goes::On(next, 0.75))]);
                self.halves.insert(w, vec![w, next, next + 1]);
            }
        }
        for _ in 0..rng.below(3) {
            let v = rng.below(self.wires.len());
            let net = self.points[self.wires[v].0].0;
            let of: Vec<usize> = (0..self.points.len()).filter(|p| self.points[*p].0 == net).collect();
            let (a, b) = (of[rng.below(of.len())], of[rng.below(of.len())]);
            if rng.below(2) == 0 {
                self.lines.push((a, Goes::On(v, part(rng))));
            } else if a != b {
                self.lines.push((a, Goes::To(b)));
            }
        }
    }

    /// Where a point is drawn: on a curve, so that no line runs over another's points.
    fn place(p: usize) -> Pt {
        Pt { x: 10.0 * p as f64, y: (p * p) as f64 }
    }

    /// Where line `i` ends.
    fn end_of(&self, i: usize) -> Pt {
        match self.lines[i].1 {
            Goes::To(b) => Self::place(b),
            Goes::On(v, part) => {
                let (from, to) = (Self::place(self.lines[v].0), self.end_of(v));
                Pt { x: from.x + (to.x - from.x) * part, y: from.y + (to.y - from.y) * part }
            }
        }
    }

    /// The lines cut where another meets them: what each piece runs between, a place on a line by its line and its part.
    /// The arrows of one name are one place as `arrows` says.
    fn pieces(&self, arrows: Arrows) -> Vec<[(usize, u64); 2]> {
        let place = |to: Goes| match to {
            Goes::To(p) => (p, 0),
            Goes::On(v, part) => (1_000 + v, (part * 8.0) as u64),
        };
        let mut out: Vec<[(usize, u64); 2]> = Vec::new();
        for (i, (a, to)) in self.lines.iter().enumerate() {
            let mut met: Vec<(usize, u64)> = self.lines.iter().map(|(_, to)| place(*to)).filter(|(v, _)| *v == 1_000 + i).collect();
            met.sort_unstable();
            met.dedup();
            let on: Vec<(usize, u64)> = std::iter::once((*a, 0)).chain(met).chain([place(*to)]).collect();
            out.extend(on.windows(2).map(|w| [w[0], w[1]]));
        }
        let first = self.points.len();
        let name = |p: (usize, u64)| (first..1_000).contains(&p.0).then(|| (10_000 + self.arrows[p.0 - first], 0));
        let mut one: BTreeMap<(usize, u64), (usize, u64)> = BTreeMap::new();
        if arrows != Arrows::Apart {
            one.extend(out.iter().flatten().filter_map(|p| Some((*p, name(*p)?))));
        }
        loop {
            // What lines alone join to an arrow.
            let more = out.iter().flat_map(|[a, b]| [(a, b), (b, a)]);
            let more: Vec<_> = more.filter(|(a, b)| b.0 >= first && !one.contains_key(b) && one.contains_key(a)).map(|(a, b)| (*b, one[a])).collect();
            if arrows != Arrows::WithTheirRails || more.is_empty() {
                break;
            }
            one.extend(more);
        }
        out.iter().map(|p| p.map(|x| one.get(&x).copied().unwrap_or(x))).filter(|[a, b]| a != b).collect()
    }

    /// How many ways the lines lead from `at` to `to`, through no place twice; 2 for more.
    fn ways(pieces: &[[(usize, u64); 2]], at: (usize, u64), to: (usize, u64), been: &mut Vec<(usize, u64)>) -> usize {
        if at == to {
            return 1;
        }
        been.push(at);
        let mut n = 0;
        for [a, b] in pieces {
            for (from, next) in [(a, b), (b, a)] {
                if *from == at && n < 2 && !been.contains(next) {
                    n += Self::ways(pieces, *next, to, been);
                }
            }
        }
        been.pop();
        n
    }

    fn doc(&self) -> Document {
        let mut doc = Document::default();
        let point = |p: usize| ConnectionPointId(1 + p as u128);
        let (strip, page) = (DeviceId(1), PageId(1));
        let style = Style { layer: LayerId(1), color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        doc.edit_parts(|d| {
            let mut add = |t: usize, owner: DeviceId, label: String, key: Option<&str>, role: Option<PointRole>| {
                let p = ConnectionPoint {
                    owner: owner.into(),
                    label: Some(label.parse().unwrap()),
                    key: key.map(|k| k.parse().unwrap()),
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role,
                };
                d.connection_points.insert(point(t), p);
            };
            let device = |device_type| Device { device_type, ..Device::default() };
            d.devices.insert(strip, device(DeviceType::TerminalStrip(TerminalStrip::default())));
            let breakers = [DeviceId(100), DeviceId(20_000)];
            d.devices.insert(breakers[1], device(DeviceType::Protection(Protection::Mcb(Breaker::default()))));
            for (t, (_, is)) in self.points.iter().enumerate() {
                let id = DeviceId(100 + t as u128);
                match is {
                    Is::Source => {
                        d.devices.insert(id, device(DeviceType::Protection(Protection::Mcb(Breaker::default()))));
                        add(t, id, "2".into(), None, Some(PointRole::Output));
                    }
                    Is::Load(amps) => {
                        let load = Load { rated_current: Some(Amps(*amps)), ..Load::default() };
                        d.devices.insert(id, device(if *amps > 0.0 { DeviceType::Load(load) } else { DeviceType::General }));
                        add(t, id, "X".into(), None, None);
                    }
                    Is::Side(_) => {}
                }
            }
            for (i, (kind, a, b)) in self.crossings.iter().enumerate() {
                let key = match kind {
                    Kind::Contact => {
                        let id = DeviceId(10_000 + i as u128);
                        d.devices.insert(id, device(DeviceType::Switching(Switching { operator: Operator::Manual, ..Switching::default() })));
                        add(*a, id, "13".into(), None, None);
                        add(*b, id, "14".into(), None, None);
                        continue;
                    }
                    Kind::Pole(q) => {
                        // 3 and 4, 5 and 6, 7 and 8, 13 and 14: 1 and 2 are the source's own.
                        let supply = [3, 5, 7][i % 3] + 10 * (i / 3);
                        add(*a, breakers[*q], supply.to_string(), None, Some(PointRole::Supply));
                        add(*b, breakers[*q], (supply + 1).to_string(), None, Some(PointRole::Output));
                        continue;
                    }
                    Kind::Disconnect => StarterKey::TerminalBlockDisconnect,
                    Kind::Fuse => StarterKey::TerminalBlockFuse,
                };
                add(*a, strip, (i + 1).to_string(), Some(".1.1"), None);
                add(*b, strip, (i + 1).to_string(), Some(".1.2"), None);
                let (n, definition) = (1 + i as u128, DefinitionId(1 + u128::from(*kind == Kind::Fuse)));
                d.definitions.insert(definition, starter(key).iso_definition().unwrap().clone());
                let kind = ItemKind::Symbol(SymbolInstance { definition, placement: Default::default() });
                d.items.insert(ItemId(n), Item::new(page, style.clone(), kind));
                let shows = [*a, *b].map(|t| (point(t), Default::default()));
                let r = Representation {
                    subject: Subject::Device(strip),
                    page,
                    form: Form::Symbol,
                    role: Role::Part(PartRole::Head),
                    items: vec![ItemId(n)],
                    connection_points: shows.into(),
                    texts: Default::default(),
                    description: None,
                    locked: false,
                    draws: Default::default(),
                };
                d.representations.insert(RepresentationId(n), r);
            }
            for (k, net) in self.arrows.iter().enumerate() {
                let id = AidId(1 + k as u128);
                d.aids.insert(id, Aid::Continuation { name: Some(format!("N{net}").parse().unwrap()), caption: None, direction: None, link: None });
                let p = ConnectionPoint {
                    owner: id.into(),
                    label: None,
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                };
                d.connection_points.insert(point(self.points.len() + k), p);
            }
            for (i, (a, to)) in self.lines.iter().enumerate() {
                let last = self.end_of(i);
                let end = match to {
                    Goes::To(b) => RouteEnd::Point(point(*b)),
                    Goes::On(v, _) => RouteEnd::On { route: RouteId(1 + *v as u128), at: last },
                };
                let points = vec![Self::place(*a), last];
                let route = Route {
                    page,
                    points,
                    ends: [RouteEnd::Point(point(*a)), end],
                    potential: None,
                    label_at: Vec::new(),
                    label_form: None,
                    length_at: None,
                };
                d.routes.insert(RouteId(1 + i as u128), route);
            }
            for (w, (a, b)) in self.wires.iter().enumerate() {
                let (net, w) = (NetId(1 + self.points[*a].0 as u128), 1 + w as u128);
                d.wires.insert(WireId(w), Wire::new(net, ConductorId(w), point(*a), point(*b)));
            }
        });
        doc
    }

    /// The loads each wire leads to, by following every way there is from the source: along wires, in each net once, over
    /// any contact, as if it were closed.
    fn leads(&self) -> Leads {
        let mut out = vec![Default::default(); self.wires.len()];
        let starts = self.starts(0);
        let outputs = self.poles(0).map(|(_, b)| b).filter(|b| starts.contains(&self.points[*b].0));
        for at in std::iter::once(0).chain(outputs) {
            self.follow(at, Source::Breaker(0), &mut vec![at], &mut Vec::new(), &mut BTreeSet::from([self.points[at].0]), &mut out);
        }
        out
    }

    /// As [`Self::leads`], but a way may come back to a net it left, at another point of it: in each point once.
    fn round(&self) -> Leads {
        let mut out = vec![Default::default(); self.wires.len()];
        let starts = self.starts(0);
        let outputs = self.poles(0).map(|(_, b)| b).filter(|b| starts.contains(&self.points[*b].0));
        for at in std::iter::once(0).chain(outputs) {
            let shut = starts.iter().copied().filter(|n| *n != self.points[at].0).collect();
            self.follow_round(at, Source::Breaker(0), &mut vec![at], &mut Vec::new(), &shut, &mut out);
        }
        out
    }

    /// Go on from point `at`, fed by `from`: `been` are all the points passed, `by` the wires, `shut` the nets that way never
    /// comes to.
    fn follow_round(&self, at: usize, from: Source, been: &mut Vec<usize>, by: &mut Vec<(usize, Way)>, shut: &BTreeSet<usize>, out: &mut Leads) {
        if matches!(self.points[at].1, Is::Load(amps) if amps > 0.0) {
            by.iter().for_each(|(w, way)| {
                out[*w].entry(*way).or_default().insert(at);
            });
        }
        if let Is::Side(i) = self.points[at].1 {
            let (kind, a, b) = self.crossings[i];
            let to = if at == a { b } else { a };
            let net = self.points[to].0;
            let (goes, next) = match kind {
                Kind::Contact | Kind::Disconnect => (true, from),
                Kind::Fuse => (at == a, Source::Fuse(i)),
                Kind::Pole(q) => (at == a, Source::Breaker(q)),
            };
            if goes && !shut.contains(&net) && !been.contains(&to) {
                let mut past = shut.clone();
                if next != from {
                    past.extend(been.iter().map(|p| self.points[*p].0));
                }
                been.push(to);
                self.follow_round(to, next, been, by, &past, out);
                been.pop();
            }
        }
        for (w, (a, b)) in self.wires.iter().enumerate() {
            let to = if *a == at { *b } else { *a };
            if (*a == at || *b == at) && !been.contains(&to) {
                been.push(to);
                by.push((w, (from, at)));
                self.follow_round(to, from, been, by, shut, out);
                by.pop();
                been.pop();
            }
        }
    }

    /// The two sides of each pole of breaker `q`.
    fn poles(&self, q: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.crossings.iter().filter(move |(k, ..)| *k == Kind::Pole(q)).map(|(_, a, b)| (*a, *b))
    }

    /// The nets breaker `q` gives out on where what feeds it is not past another output of it. What leads back to the net
    /// that feeds that other output comes to where it already is.
    fn starts(&self, q: usize) -> BTreeSet<usize> {
        let net = |p: usize| self.points[p].0;
        let past = self.past_outputs(q);
        let by_itself = |a: usize| past.iter().any(|(fed, on)| *fed != Some(a) && on.contains(&a));
        let own = self.poles(q).filter(|(a, _)| !by_itself(net(*a))).map(|(_, b)| net(b));
        own.chain((q == 0).then_some(0)).collect()
    }

    /// The nets past each output of breaker `q` without the net that feeds the output, which is with it.
    fn past_outputs(&self, q: usize) -> Vec<(Option<usize>, BTreeSet<usize>)> {
        let net = |p: usize| self.points[p].0;
        let mut outs: Vec<(Option<usize>, usize)> = self.poles(q).map(|(a, b)| (Some(net(a)), net(b))).collect();
        outs.extend((q == 0).then_some((None, 0)));
        let past = |(fed, out): &(Option<usize>, usize)| {
            let mut on = BTreeSet::from([*out]);
            for _ in 0..self.nets {
                for (kind, a, b) in &self.crossings {
                    let (a, b) = (net(*a), net(*b));
                    let both = matches!(kind, Kind::Contact | Kind::Disconnect);
                    if on.contains(&a) && (both || *kind == Kind::Pole(q)) && Some(b) != *fed {
                        on.insert(b);
                    }
                    if on.contains(&b) && both && Some(a) != *fed {
                        on.insert(a);
                    }
                }
            }
            on
        };
        outs.iter().map(|o| (o.0, past(o))).collect()
    }

    /// Go on from point `at`, fed by `from`, by the output `one` alone when current comes in at one of its outputs: `been` are the points passed in this net, `by` the wires so far, `nets` the nets.
    fn follow(&self, at: usize, from: Source, been: &mut Vec<usize>, by: &mut Vec<(usize, Way)>, nets: &mut BTreeSet<usize>, out: &mut Leads) {
        match self.points[at].1 {
            Is::Load(amps) if amps > 0.0 => by.iter().for_each(|(w, way)| {
                out[*w].entry(*way).or_default().insert(at);
            }),
            Is::Side(i) => {
                let (kind, a, b) = self.crossings[i];
                let to = if at == a { b } else { a };
                let net = self.points[to].0;
                let (goes, next) = match kind {
                    Kind::Contact | Kind::Disconnect => (true, from),
                    Kind::Fuse => (at == a, Source::Fuse(i)),
                    // A pole of the breaker that feeds it conducts either way.
                    Kind::Pole(q) if from.breaker() == Some(q) => (at == a || self.fed_by(from).contains(&net), from),
                    Kind::Pole(q) => (at == a, Source::Breaker(q)),
                };
                // Nor through the net of another output of the breaker.
                let other = from.breaker().is_some_and(|q| next == from && self.starts(q).contains(&net));
                if goes && !other && !nets.contains(&net) {
                    let mut past = nets.clone();
                    past.insert(net);
                    let next = next.breaker().filter(|q| next != from && self.starts(*q).is_empty()).map_or(next, |q| Source::ByOne(q, to));
                    self.follow(to, next, &mut vec![to], by, &mut past, out);
                }
            }
            _ => {}
        }
        for (w, (a, b)) in self.wires.iter().enumerate() {
            let to = if *a == at { *b } else { *a };
            if (*a == at || *b == at) && !been.contains(&to) {
                been.push(to);
                by.push((w, (from, if *a == at { *a } else { *b })));
                self.follow(to, from, been, by, nets, out);
                by.pop();
                been.pop();
            }
        }
    }

    /// The most wires passed on a way from point `at` to each point, each net gone through once; `n` were passed so far.
    fn far(&self, at: usize, been: &mut Vec<usize>, nets: &BTreeSet<usize>, n: usize, out: &mut Vec<Option<usize>>) {
        out[at] = out[at].max(Some(n));
        if let Is::Side(i) = self.points[at].1 {
            let (kind, a, b) = self.crossings[i];
            let to = if at == a { b } else { a };
            let net = self.points[to].0;
            if (at == a || !matches!(kind, Kind::Fuse)) && !nets.contains(&net) {
                let mut past = nets.clone();
                past.insert(net);
                self.far(to, &mut vec![to], &past, n, out);
            }
        }
        for (a, b) in &self.wires {
            let to = if *a == at { *b } else { *a };
            if (*a == at || *b == at) && !been.contains(&to) {
                been.push(to);
                self.far(to, been, nets, n + 1, out);
                been.pop();
            }
        }
    }

    /// The nets source `s` feeds, with no other source between. The net that feeds a fuse is not one of them, whatever leads
    /// back to it.
    fn fed_by(&self, s: Source) -> BTreeSet<usize> {
        let i = match s {
            Source::Breaker(q) | Source::ByOne(q, _) => return self.past_outputs(q).into_iter().flat_map(|(_, on)| on).collect(),
            Source::Fuse(i) => i,
        };
        let (_, a, b) = self.crossings[i];
        let feeds_it = self.points[a].0;
        let mut on = BTreeSet::from([self.points[b].0]);
        for _ in 0..self.nets {
            for (_, a, b) in self.crossings.iter().filter(|(k, ..)| matches!(k, Kind::Contact | Kind::Disconnect)) {
                let (a, b) = (self.points[*a].0, self.points[*b].0);
                if a != feeds_it && b != feeds_it && (on.contains(&a) || on.contains(&b)) {
                    on.extend([a, b]);
                }
            }
        }
        on
    }

    /// Whether some output of breaker `q` is fed by the breaker itself only, in a ring: nothing says at which of its poles
    /// current comes in.
    fn feeds_itself(&self, q: usize) -> bool {
        let mut on = self.starts(q);
        for _ in 0..self.nets {
            for (kind, a, b) in &self.crossings {
                let (a, b) = (self.points[*a].0, self.points[*b].0);
                if on.contains(&a) && *kind != Kind::Fuse && (*kind == Kind::Pole(q) || !matches!(kind, Kind::Pole(_))) {
                    on.insert(b);
                }
                if on.contains(&b) && matches!(kind, Kind::Contact | Kind::Disconnect) {
                    on.insert(a);
                }
            }
        }
        self.poles(q).any(|(_, b)| !on.contains(&self.points[b].0))
    }

    /// Whether a pole of breaker `q` is fed by the breaker itself and by another source: whether current comes in there is
    /// not known.
    fn fed_by_both(&self, q: usize) -> bool {
        let (own, starts) = (self.fed_by(Source::Breaker(q)), self.starts(q));
        let fuses = (0..self.crossings.len()).filter(|i| self.crossings[*i].0 == Kind::Fuse).map(Source::Fuse);
        let others: Vec<BTreeSet<usize>> = fuses.chain([Source::Breaker(1 - q)]).map(|s| self.fed_by(s)).collect();
        self.poles(q).any(|(a, b)| {
            let (a, b) = (self.points[a].0, self.points[b].0);
            own.contains(&a) && !starts.contains(&b) && others.iter().any(|on| on.contains(&a))
        })
    }

    /// The nets each source feeds.
    fn feeds(&self) -> Vec<BTreeSet<usize>> {
        let fuses = (0..self.crossings.len()).filter(|i| self.crossings[*i].0 == Kind::Fuse).map(Source::Fuse);
        [Source::Breaker(0), Source::Breaker(1)].into_iter().chain(fuses).map(|s| self.fed_by(s)).collect()
    }

    /// Whether wire `w` is the only one of its net.
    fn alone(&self, w: usize) -> bool {
        let net = |w: usize| self.points[self.wires[w].0].0;
        (0..self.wires.len()).all(|v| v == w || net(v) != net(w))
    }

    /// Whether the lines lead from one end of wire `w` to the other by more ways than one, or the two ends are joined by
    /// other wires too.
    fn in_a_ring(&self, w: usize) -> bool {
        self.drawn_in_a_ring(w, Arrows::Apart) || self.drawn_in_a_ring(w, Arrows::WithTheirRails) || self.joined_beside(w, &self.wires)
    }

    fn drawn_in_a_ring(&self, w: usize, arrows: Arrows) -> bool {
        let (a, b) = self.wires[w];
        !self.lines.is_empty() && Self::ways(&self.pieces(arrows), (a, 0), (b, 0), &mut Vec::new()) > 1
    }

    /// Whether wire `w` can be in a ring when each line no wire shows is wired too. One that ends on another line can be
    /// wired to either end of that.
    fn can_be_in_a_ring(&self, w: usize) -> bool {
        let mut all = self.wires.clone();
        let own = self.halves.get(&w);
        let extra = self.lines.iter().enumerate().filter(|(i, _)| *i >= self.wires.len() || self.halves.contains_key(i));
        for (_, (a, to)) in extra.filter(|(i, _)| !own.is_some_and(|own| own.contains(i))) {
            let mut to = *to;
            while let Goes::On(v, _) = to {
                all.push((*a, self.lines[v].0));
                to = self.lines[v].1;
            }
            if let Goes::To(b) = to {
                all.push((*a, b));
            }
        }
        // Two outputs of one breaker on a net feed it side by side: also a wire beside them may be given all of it.
        for q in [0, 1] {
            let outs: Vec<usize> = self.poles(q).map(|(_, b)| b).chain((q == 0).then_some(0)).collect();
            all.extend(outs.iter().flat_map(|a| outs.iter().map(|b| (*a, *b))).filter(|(a, b)| a < b && self.points[*a].0 == self.points[*b].0));
        }
        // The arrows of a net are one place.
        let first = self.points.len();
        let place = |p: usize| if p >= first { 10_000 + self.arrows[p - first] } else { p };
        let all: Vec<(usize, usize)> = all.into_iter().map(|(a, b)| (place(a), place(b))).collect();
        let net = self.points[self.wires[w].0].0;
        let twice = [0, 1].iter().any(|q| self.poles(*q).filter(|(_, b)| self.points[*b].0 == net).count() > 1);
        twice || self.in_a_ring(w) || self.drawn_in_a_ring(w, Arrows::Joined) || self.joined_beside(w, &all)
    }

    /// Whether `joins` lead from one end of wire `w` to the other without it.
    fn joined_beside(&self, w: usize, joins: &[(usize, usize)]) -> bool {
        let (a, b) = self.wires[w];
        let mut on = BTreeSet::from([a]);
        for _ in 0..joins.len() {
            for (i, (x, y)) in joins.iter().enumerate() {
                if i != w && (on.contains(x) || on.contains(y)) {
                    on.extend([*x, *y]);
                }
            }
        }
        on.contains(&b)
    }

    fn sum(&self, loads: &BTreeSet<usize>) -> f64 {
        loads.iter().map(|t| if let Is::Load(a) = self.points[*t].1 { a } else { 0.0 }).sum()
    }
}

fn setting(name: &str, or: usize) -> usize {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or)
}

#[test]
fn no_wire_reads_less_than_any_way_to_a_load_needs() {
    let first = setting("ECAD_WAYS_SEED", 0);
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    let mut count = |what: &'static str| *seen.entry(what).or_default() += 1;
    for case in first..first + setting("ECAD_WAYS_CASES", 1000) {
        let mut rng = Rng(0x5EED_1000 + 0x9E37_79B9 * case as u64);
        let c = Circuit::random(&mut rng);
        let (doc, leads, round) = (c.doc(), c.leads(), c.round());
        let tree = load_tree::tree(&doc);
        let loads = NetLoads::of(&doc, &tree);
        let b = budget::budget(&doc, &tree, Options::default(), &|_| None);
        let feeds = c.feeds();
        let itself = (0..2).any(|q| c.feeds_itself(q) || c.fed_by_both(q));
        // Each wire drops 1 %: the drop to a point is how many are passed on the worst way there.
        let ring = (0..c.wires.len()).any(|v| c.can_be_in_a_ring(v));
        if !ring && !itself && b.loops.is_empty() && !c.crossings.iter().any(|(k, ..)| matches!(k, Kind::Pole(_))) {
            let mut far = vec![None; c.points.len()];
            c.far(0, &mut vec![0], &BTreeSet::from([c.points[0].0]), 0, &mut far);
            let sums = one_percent_each(&doc, &tree);
            let fuse = c.crossings.iter().any(|(k, ..)| matches!(k, Kind::Fuse));
            for (w, (p, q)) in c.wires.iter().enumerate() {
                let Some(want) = far[*p].max(far[*q]) else { continue };
                let got = sums.of(&doc, RatedSubject::Wire(WireId(1 + w as u128))).unwrap_or_default();
                // Past a fuse the ways to it and from it are put together, whether or not both can be closed.
                let same = got.percent == want as f64 || fuse && got.percent > want as f64;
                assert!(same && !got.at_least(), "case {case}, wire {w}: {got:?} from the supply, not {want}: {c:#?}");
                count("a drop from the supply");
            }
        }
        for (w, to) in leads.iter().enumerate() {
            // From one source and one way at a time.
            let least = to.values().map(|on| c.sum(on)).fold(0.0, f64::max);
            let load = loads.wire(&doc, WireId(1 + w as u128));
            let (got, all_of, whole) = load.map_or((0.0, false, true), |l| (l.amps, l.all_of.is_some(), l.whole));
            // Of sources that feed each other one draw is left out, and all that rests on it says `at least`.
            if !b.loops.is_empty() || itself {
                assert!(got >= least - 1e-9 || !whole, "case {case}, wire {w}: reads {got} as all of it, but {least} can flow: {c:#?}");
                count(if whole { "a wire apart from the fuses in a loop" } else { "a wire of fuses in a loop" });
                continue;
            }
            assert!(whole, "case {case}, wire {w}: at least, and nothing is left out: {c:#?}");
            assert!(got >= least - 1e-9, "case {case}, wire {w}: reads {got}, but {least} can flow: {c:#?}");
            // A net is one source's own; what is past it may be fed side by side.
            let net = c.points[c.wires[w].0].0;
            let fed = |n: &usize| feeds.iter().filter(|on| on.contains(n)).count();
            if feeds.iter().filter(|on| on.contains(&net)).flatten().any(|n| fed(n) > 1) {
                count("a wire where two sources meet");
                continue;
            }
            // All that can come round by contacts beside another wire is told, where it is more.
            if !c.crossings.iter().any(|(k, ..)| matches!(k, Kind::Pole(_))) {
                let most = c.sum(&round[w].values().flatten().copied().collect());
                let beside = loads.beside(&doc, RatedSubject::Wire(WireId(1 + w as u128))).map_or(got, |b| b.amps);
                // Where a net is in a ring, which way round it is fed is not known.
                let ring = (0..c.wires.len()).any(|v| c.can_be_in_a_ring(v));
                let same = if ring { beside >= most - 1e-9 } else { (beside - most).abs() < 1e-9 };
                assert!(same, "case {case}, wire {w}: {beside} at the most, not {most}: {c:#?}");
                count(if ring {
                    "a wire near a ring"
                } else if most > got {
                    "a wire beside another"
                } else {
                    "a wire on one way only"
                });
            }
            // Nothing past a net is nothing past its wires.
            let ring = all_of && got > 0.0;
            assert!(ring || !c.in_a_ring(w) || c.alone(w) || got == 0.0, "case {case}, wire {w}: in a ring, and not said: {c:#?}");
            assert!(!ring || c.can_be_in_a_ring(w), "case {case}, wire {w}: said to be in a ring, and in none: {c:#?}");
            if ring {
                let net = c.points[c.wires[w].0].0;
                let on = c.wires.iter().zip(&leads).filter(|((a, _), _)| c.points[*a].0 == net);
                let all: BTreeSet<usize> = on.flat_map(|(_, to)| to.values().flatten().copied()).collect();
                assert!((got - c.sum(&all)).abs() < 1e-9, "case {case}, wire {w}: said to be all of its net's {}, reads {got}: {c:#?}", c.sum(&all));
                let by_arrows = !c.drawn_in_a_ring(w, Arrows::Apart) && c.drawn_in_a_ring(w, Arrows::WithTheirRails);
                count(match c.lines.is_empty() {
                    true => "a wire in a ring",
                    false if by_arrows => "a wire in a ring by arrows",
                    false => "a wire drawn in a ring",
                });
            } else {
                // Which contacts are closed is not known, so each load the wire can lead to counts.
                let want = c.sum(&to.values().flatten().copied().collect());
                assert!((got - want).abs() < 1e-9, "case {case}, wire {w}: reads {got}, not {want}: {c:#?}");
                count(match c.halves.get(&w).map(Vec::len) {
                    None if c.lines.is_empty() => "a wire read exactly",
                    None => "a drawn wire read exactly",
                    Some(2) => "a wire drawn by arrows read exactly",
                    Some(_) => "a wire tapped from a rail read exactly",
                });
            }
        }
        // The breaker counts each load it feeds once, however many ways and fuses lead to it.
        let runs = &b.sources[&SourceKey { device: DeviceId(100), output: None }];
        let all: BTreeSet<usize> = (0..c.points.len()).filter(|t| matches!(c.points[*t].1, Is::Load(a) if a > 0.0)).collect();
        let all = c.sum(&all);
        if b.loops.is_empty() && !itself {
            assert!((runs.current_drawn - all).abs() < 1e-9, "case {case}: the breaker runs {}, not {all}: {c:#?}", runs.current_drawn);
            let nets = c.nets;
            let double = (0..nets).any(|n| feeds.iter().filter(|on| on.contains(&n)).count() > 1);
            count(if double { "a breaker above two fuses side by side" } else { "a breaker read exactly" });
        } else {
            assert!(
                runs.partial || runs.current_drawn >= all - 1e-9,
                "case {case}: the breaker runs {} of {all}, and does not say so: {c:#?}",
                runs.current_drawn
            );
        }
    }
    for what in [
        "a wire of fuses in a loop",
        "a wire where two sources meet",
        "a wire in a ring",
        "a wire drawn in a ring",
        "a wire read exactly",
        "a drawn wire read exactly",
        "a wire drawn by arrows read exactly",
        "a wire tapped from a rail read exactly",
        "a wire in a ring by arrows",
        "a drop from the supply",
        "a wire on one way only",
        "a breaker read exactly",
        "a breaker above two fuses side by side",
    ] {
        assert!(seen.get(what).is_some_and(|n| *n > 20), "{what}: {seen:?}");
    }
    assert!(seen.get("a wire beside another").is_some_and(|n| *n > 10), "{seen:?}");
}

/// The drop from the supply to every point, when each wire drops 1 %.
fn one_percent_each(doc: &Document, tree: &LoadTree) -> FromSupply {
    let all = tree.sources.values().flat_map(|(_, w)| w.nets.iter().copied()).collect();
    FromSupply::new(doc, tree, &all, &mut |_| Own::Drop { percent: 1.0, known_only: false, at_rating: false, there_and_back: true, volts: 230.0 })
}

/// Contacts one after the other, two side by side each time: twice as many are twice the work.
#[test]
fn the_drop_from_the_supply_takes_work_as_the_size_of_the_circuit() {
    let steps = |n: usize| {
        let mut points = vec![(0, Is::Source)];
        let (mut wires, mut crossings, mut last) = (Vec::new(), Vec::new(), 0);
        for net in 0..n {
            for _ in 0..2 {
                let (a, b) = (points.len(), points.len() + 1);
                points.extend([(net, Is::Side(crossings.len())), (net + 1, Is::Side(crossings.len()))]);
                wires.push((last, a));
                crossings.push((Kind::Contact, a, b));
                if last + 2 == a && points[last].0 == net {
                    last = a;
                }
            }
            let b = points.len() - 1;
            wires.push((b - 2, b));
            last = b;
        }
        points.push((n, Is::Load(1.0)));
        wires.push((last, points.len() - 1));
        let c = Circuit { points, wires, crossings, nets: n + 1, lines: Vec::new(), arrows: Vec::new(), halves: BTreeMap::new() };
        let doc = c.doc();
        let sums = one_percent_each(&doc, &load_tree::tree(&doc));
        let end = sums.of(&doc, RatedSubject::Wire(WireId(c.wires.len() as u128))).expect("the load is reached");
        assert!(end.percent >= n as f64 && !end.at_least(), "{end:?}");
        sums.steps
    };
    let (some, more) = (steps(20), steps(40));
    assert!(more <= some * 2 + some / 5, "{some} steps, then {more}");
}
