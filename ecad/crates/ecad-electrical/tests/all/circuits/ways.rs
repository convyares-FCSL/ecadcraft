//! What each wire carries on random circuits: nets of wires with rings and branches, joined by contacts in parallel and in
//! series and by the fuse and disconnect terminals of one strip. Held against a slow reference that follows every way to
//! every load, one wire at a time. No wire ever reads less, and where nothing is unknown it reads just that.
//!
//! `ECAD_WAYS_CASES` sets how many circuits, `ECAD_WAYS_SEED` the first.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::circuits::budget::{self, Options};
use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree::{self, SourceKey};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::symbols::catalogue::starter;
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Breaker, Load, Operator, Protection, Switching, TerminalStrip};
use ecad_model::{
    Color, ConductorId, ConnectionPoint, ConnectionPointId, DefinitionId, Device, DeviceId, DeviceType, Document, Form, Item, ItemId, ItemKind,
    LayerId, NetId, PageId, PartRole, Representation, RepresentationId, Role, Style, Subject, SymbolInstance, Wire, WireId,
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
}

/// The loads each wire leads to, by the source that feeds it (the fuse last passed, none for the breaker) and by its end
/// the current comes in at.
type Leads = Vec<BTreeMap<Way, BTreeSet<usize>>>;
type Way = (Option<usize>, usize);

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
            let kind = [Kind::Contact, Kind::Contact, Kind::Disconnect, Kind::Fuse][rng.below(4)];
            // A fuse is fed from the net nearer the source.
            let (a, b) = if kind == Kind::Fuse || rng.below(2) == 0 { (a.min(b), a.max(b)) } else { (a, b) };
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
        Circuit { points, wires, crossings, nets }
    }

    fn doc(&self) -> Document {
        let mut doc = Document::default();
        let point = |p: usize| ConnectionPointId(1 + p as u128);
        let (strip, page) = (DeviceId(1), PageId(1));
        let style = Style { layer: LayerId(1), color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
        doc.edit_parts(|d| {
            let mut add = |t: usize, owner: DeviceId, label: String, key: Option<&str>| {
                let p = ConnectionPoint {
                    owner: owner.into(),
                    label: Some(label.parse().unwrap()),
                    key: key.map(|k| k.parse().unwrap()),
                    accepts: Default::default(),
                    protective_earth: false,
                    role: None,
                };
                d.connection_points.insert(point(t), p);
            };
            let device = |device_type| Device { device_type, ..Device::default() };
            d.devices.insert(strip, device(DeviceType::TerminalStrip(TerminalStrip::default())));
            for (t, (_, is)) in self.points.iter().enumerate() {
                let id = DeviceId(100 + t as u128);
                match is {
                    Is::Source => {
                        d.devices.insert(id, device(DeviceType::Protection(Protection::Mcb(Breaker::default()))));
                        add(t, id, "2".into(), None);
                    }
                    Is::Load(amps) => {
                        let load = Load { rated_current: Some(Amps(*amps)), ..Load::default() };
                        d.devices.insert(id, device(if *amps > 0.0 { DeviceType::Load(load) } else { DeviceType::General }));
                        add(t, id, "X".into(), None);
                    }
                    Is::Side(_) => {}
                }
            }
            for (i, (kind, a, b)) in self.crossings.iter().enumerate() {
                let key = match kind {
                    Kind::Contact => {
                        let id = DeviceId(10_000 + i as u128);
                        d.devices.insert(id, device(DeviceType::Switching(Switching { operator: Operator::Manual, ..Switching::default() })));
                        add(*a, id, "13".into(), None);
                        add(*b, id, "14".into(), None);
                        continue;
                    }
                    Kind::Disconnect => StarterKey::TerminalBlockDisconnect,
                    Kind::Fuse => StarterKey::TerminalBlockFuse,
                };
                add(*a, strip, (i + 1).to_string(), Some(".1.1"));
                add(*b, strip, (i + 1).to_string(), Some(".1.2"));
                let (n, definition) = (1 + i as u128, DefinitionId(1 + u128::from(*kind == Kind::Fuse)));
                d.definitions.insert(definition, starter(key).definition().unwrap().clone());
                let kind = ItemKind::Symbol(SymbolInstance { definition, placement: Default::default() });
                d.items.insert(ItemId(n), Item { page, style: style.clone(), kind });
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
                };
                d.representations.insert(RepresentationId(n), r);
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
        self.follow(0, None, &mut vec![0], &mut Vec::new(), &mut BTreeSet::from([0]), &mut out);
        out
    }

    /// Go on from point `at`, fed by `fuse`: `been` are the points passed in this net, `by` the wires so far, `nets` the nets.
    fn follow(&self, at: usize, fuse: Option<usize>, been: &mut Vec<usize>, by: &mut Vec<(usize, Way)>, nets: &mut BTreeSet<usize>, out: &mut Leads) {
        match self.points[at].1 {
            Is::Load(amps) if amps > 0.0 => by.iter().for_each(|(w, way)| {
                out[*w].entry(*way).or_default().insert(at);
            }),
            Is::Side(i) => {
                let (kind, a, b) = self.crossings[i];
                let to = if at == a { b } else { a };
                if (kind != Kind::Fuse || at == a) && nets.insert(self.points[to].0) {
                    let fuse = if kind == Kind::Fuse { Some(i) } else { fuse };
                    self.follow(to, fuse, &mut vec![to], by, nets, out);
                    nets.remove(&self.points[to].0);
                }
            }
            _ => {}
        }
        for (w, (a, b)) in self.wires.iter().enumerate() {
            let to = if *a == at { *b } else { *a };
            if (*a == at || *b == at) && !been.contains(&to) {
                been.push(to);
                by.push((w, (fuse, if *a == at { *a } else { *b })));
                self.follow(to, fuse, been, by, nets, out);
                by.pop();
                been.pop();
            }
        }
    }

    /// The nets reached from net `from` with no fuse between.
    fn unfused(&self, from: usize) -> BTreeSet<usize> {
        let mut on = BTreeSet::from([from]);
        for _ in 0..self.nets {
            for (_, a, b) in self.crossings.iter().filter(|(k, ..)| *k != Kind::Fuse) {
                let (a, b) = (self.points[*a].0, self.points[*b].0);
                if on.contains(&a) || on.contains(&b) {
                    on.extend([a, b]);
                }
            }
        }
        on
    }

    /// Whether each net is fed by the breaker or by one fuse, and by no more.
    fn one_source_each(&self) -> bool {
        let fuses = self.crossings.iter().filter(|(k, ..)| *k == Kind::Fuse).map(|(_, _, b)| self.points[*b].0);
        let mut fed = BTreeSet::new();
        std::iter::once(0).chain(fuses).all(|n| self.unfused(n).into_iter().all(|m| fed.insert(m)))
    }

    /// Whether the two ends of wire `w` are joined by others too.
    fn in_a_ring(&self, w: usize) -> bool {
        let (a, b) = self.wires[w];
        let mut on = BTreeSet::from([a]);
        for _ in 0..self.wires.len() {
            for (i, (x, y)) in self.wires.iter().enumerate() {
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
        let (doc, leads) = (c.doc(), c.leads());
        let tree = load_tree::tree(&doc);
        let loads = NetLoads::of(&doc, &tree);
        let b = budget::budget(&doc, &tree, Options::default(), &|_| None);
        let one_each = c.one_source_each();
        for (w, to) in leads.iter().enumerate() {
            // From one source and one way at a time.
            let least = to.values().map(|on| c.sum(on)).fold(0.0, f64::max);
            // Of fuses that feed each other one draw is left out, and Checks says so.
            if !b.loops.is_empty() {
                count("a wire of fuses in a loop");
                continue;
            }
            let (got, all_of) = loads.wire(&doc, WireId(1 + w as u128)).unwrap_or_default();
            assert!(got >= least - 1e-9, "case {case}, wire {w}: reads {got}, but {least} can flow: {c:#?}");
            if !one_each {
                count("a wire where two sources meet");
                continue;
            }
            let ring = c.in_a_ring(w);
            assert_eq!(all_of, ring && got > 0.0, "case {case}, wire {w}: only a wire in a ring counts all its net's: {c:#?}");
            if ring {
                let net = c.points[c.wires[w].0].0;
                let on = c.wires.iter().zip(&leads).filter(|((a, _), _)| c.points[*a].0 == net);
                let all: BTreeSet<usize> = on.flat_map(|(_, to)| to.values().flatten().copied()).collect();
                assert!((got - c.sum(&all)).abs() < 1e-9, "case {case}, wire {w}: said to be all of its net's {}, reads {got}: {c:#?}", c.sum(&all));
                count("a wire in a ring");
            } else {
                // Which contacts are closed is not known, so each load the wire can lead to counts.
                let want = c.sum(&to.values().flatten().copied().collect());
                assert!((got - want).abs() < 1e-9, "case {case}, wire {w}: reads {got}, not {want}: {c:#?}");
                count("a wire read exactly");
            }
        }
        // The breaker counts each load it feeds once, however many ways lead to it.
        if one_each {
            let all: BTreeSet<usize> = (0..c.points.len()).filter(|t| matches!(c.points[*t].1, Is::Load(a) if a > 0.0)).collect();
            let runs = b.sources[&SourceKey { device: DeviceId(100), output: None }].running;
            assert!((runs - c.sum(&all)).abs() < 1e-9, "case {case}: the breaker runs {runs}, not {}: {c:#?}", c.sum(&all));
            count("a breaker read exactly");
        }
    }
    for what in ["a wire of fuses in a loop", "a wire where two sources meet", "a wire in a ring", "a wire read exactly", "a breaker read exactly"] {
        assert!(seen.get(what).is_some_and(|n| *n > 20), "{what}: {seen:?}");
    }
}
