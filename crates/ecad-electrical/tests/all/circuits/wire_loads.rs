//! What each wire of a net carries, on random nets: a tree of wires gives each wire just the loads past it, and whatever
//! rings are among them no wire ever reads less than some way of feeding the loads sends through it.

use std::collections::BTreeSet;

use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::circuits::load_tree;
use ecad_model::geometry::units::Amps;
use ecad_model::objects::devices::{Breaker, Load, Protection};
use ecad_model::{ConductorId, ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Document, NetId, Wire, WireId};

pub(super) struct Rng(pub(super) u64);

impl Rng {
    /// A number below `n`.
    pub(super) fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % n
    }
}

/// One net: node 0 is a breaker's output, every other a device that draws `amps` (0: a terminal that draws nothing), joined
/// by `wires`.
struct Net {
    amps: Vec<f64>,
    wires: Vec<(usize, usize)>,
}

impl Net {
    /// A random tree, and `more` wires between any two of its points.
    fn random(rng: &mut Rng, more: usize) -> Net {
        let n = 2 + rng.below(11);
        let amps = (0..n).map(|i| if i == 0 || rng.below(4) == 0 { 0.0 } else { (1 + rng.below(40)) as f64 / 8.0 }).collect();
        let mut wires: Vec<(usize, usize)> = (1..n).map(|i| (rng.below(i), i)).collect();
        for _ in 0..more {
            let a = rng.below(n);
            let b = (a + 1 + rng.below(n - 1)) % n;
            wires.push((a, b));
        }
        // Neither the wires' order nor which end is first says where the current comes from.
        for i in (1..wires.len()).rev() {
            wires.swap(i, rng.below(i + 1));
            if rng.below(2) == 0 {
                wires[i] = (wires[i].1, wires[i].0);
            }
        }
        Net { amps, wires }
    }

    fn doc(&self) -> Document {
        let mut doc = Document::default();
        doc.edit_parts(|p| {
            for (i, amps) in self.amps.iter().enumerate() {
                let device_type = match i {
                    0 => DeviceType::Protection(Protection::Mcb(Breaker::default())),
                    _ if *amps > 0.0 => DeviceType::Load(Load { rated_current: Some(Amps(*amps)), ..Load::default() }),
                    _ => DeviceType::General,
                };
                let id = DeviceId(1 + i as u128);
                p.devices.insert(id, Device { device_type, ..Device::default() });
                let point = ConnectionPoint {
                    owner: id.into(),
                    label: Some(if i == 0 { "2" } else { "X" }.parse().unwrap()),
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: (i == 0).then_some(ecad_model::PointRole::Output),
                };
                p.connection_points.insert(ConnectionPointId(1 + i as u128), point);
            }
            for (w, (a, b)) in self.wires.iter().enumerate() {
                let (w, at) = (1 + w as u128, |i: &usize| ConnectionPointId(1 + *i as u128));
                p.wires.insert(WireId(w), Wire::new(NetId(1), ConductorId(w), at(a), at(b)));
            }
        });
        doc
    }

    /// What each wire carries by the program: the current, and whether it counts all the net's.
    fn read(&self) -> Vec<Option<(f64, bool)>> {
        let doc = self.doc();
        let loads = NetLoads::of(&doc, &load_tree::tree(&doc));
        (0..self.wires.len())
            .map(|w| loads.wire(&doc, WireId(1 + w as u128)).filter(|l| l.amps > 0.0).map(|l| (l.amps, l.all_of.is_some())))
            .collect()
    }

    /// What each wire carries when the loads are fed by the wires `on` only, a tree: the loads that lose their supply when
    /// that wire is cut.
    fn fed_by(&self, on: &BTreeSet<usize>) -> Vec<f64> {
        let cut = |without: usize| {
            let mut live = BTreeSet::from([0]);
            loop {
                let before = live.len();
                for w in on.iter().filter(|w| **w != without) {
                    let (a, b) = self.wires[*w];
                    if live.contains(&a) || live.contains(&b) {
                        live.extend([a, b]);
                    }
                }
                if live.len() == before {
                    return (0..self.amps.len()).filter(|i| !live.contains(i)).map(|i| self.amps[i]).sum();
                }
            }
        };
        (0..self.wires.len()).map(|w| if on.contains(&w) { cut(w) } else { 0.0 }).collect()
    }

    /// A random choice of wires that feeds every point one way.
    fn one_way(&self, rng: &mut Rng) -> BTreeSet<usize> {
        let mut part: Vec<usize> = (0..self.amps.len()).collect();
        let mut order: Vec<usize> = (0..self.wires.len()).collect();
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        order
            .into_iter()
            .filter(|w| {
                let (a, b) = self.wires[*w];
                let (x, y) = (part[a], part[b]);
                part.iter_mut().filter(|p| **p == x).for_each(|p| *p = y);
                x != y
            })
            .collect()
    }
}

#[test]
fn on_a_tree_each_wire_carries_just_the_loads_past_it() {
    let mut rng = Rng(0x5EED_0001);
    for case in 0..400 {
        let net = Net::random(&mut rng, 0);
        let want = net.fed_by(&(0..net.wires.len()).collect());
        for (w, (got, want)) in net.read().into_iter().zip(want).enumerate() {
            // Past a wire that leads to no load there is no current to tell.
            let got = got.map_or(0.0, |(amps, all_of)| {
                assert!(!all_of, "case {case}: {:?} has one way only", net.wires);
                amps
            });
            assert!((got - want).abs() < 1e-9, "case {case}, wire {w} of {:?} with {:?}: {got}, not {want}", net.wires, net.amps);
        }
    }
}

/// How current shares itself between the two ways of a ring is not known. Any share of it is a mix of ways that each feed
/// every load one way, so what never reads less than each of those never reads less than the share.
#[test]
fn with_rings_no_wire_reads_low() {
    let mut rng = Rng(0x5EED_0002);
    let mut rings = 0;
    for case in 0..400 {
        let more = 1 + rng.below(3);
        let net = Net::random(&mut rng, more);
        let all: f64 = net.amps.iter().sum();
        let read = net.read();
        for _ in 0..12 {
            let way = net.one_way(&mut rng);
            for (w, (got, want)) in read.iter().zip(net.fed_by(&way)).enumerate() {
                let got = got.map_or(0.0, |(amps, _)| amps);
                assert!(got >= want - 1e-9, "case {case}, wire {w} of {:?} with {:?}: {got}, but {want} can flow", net.wires, net.amps);
            }
        }
        for (amps, _) in read.iter().flatten().filter(|(_, all_of)| *all_of) {
            rings += 1;
            assert!((amps - all).abs() < 1e-9, "case {case}: said to be all of {all}, reads {amps}");
        }
    }
    assert!(rings > 100, "the nets had rings: {rings}");
}
