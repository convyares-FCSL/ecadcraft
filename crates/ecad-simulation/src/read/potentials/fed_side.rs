//! Which side of a breaker, a fuse, an RCD or a disconnect is fed.
//!
//! # Semantics
//! - A pole lets a current through both ways. The side that is fed is the one the supply comes to: neither the numbers of its terminals nor
//!   the supply side stored of them says so. Each pole is asked for itself.
//! - Each side is followed from its net, away from the pole, through other poles and, where these lead to no supply, through contacts; and from
//!   where a potential other than that of the far side comes in to where it is drawn again. The best that is found counts ([`Evidence`]).
//! - The side with the better evidence is fed. With none at either side it is the stored supply side.
//! - **With as good evidence at both** the drawing leaves it open, as with an arrow at one side and a terminal on the same potential at the other. The stored supply side is taken, or
//!   what is drawn first where none is stored, and it is told ([`TakenFor::FedHere`]). What the potential is typed as fed by settles it.
//!   It is not told where it is drawn as such a pole is as a rule: a main switch, with nothing but the terminals ahead of it and the arrows of
//!   the line behind it; and a feeder that goes out to terminals, of a line that comes in at another place.
//! - **With one name drawn at both sides** they are one conductor, whatever the pole does: that is told too ([`TakenFor::PastIt`]).
//! - A name past the pole can also stand for what comes in ahead of it with no name on it ([`Potentials::front`]). So a supply side with no name
//!   where the drawing ends is taken to be fed though the load side has the name. That is how an incoming supply is drawn, so it is told only
//!   where something speaks against it: a load ahead of the pole, or a terminal that the line could come in at behind it.
//! - A fuse bank and an electronic protector have one feed for all their outputs, and are never fed from those.

use super::*;

/// How sure it is that a supply comes to a net. The later the surer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Evidence {
    None,
    /// It is on a potential that has a supply, and nothing is drawn to come in at it.
    OnSupplied,
    /// A potential comes in that has no supply typed.
    ComesIn,
    /// One with a supply of its own typed does.
    Supplied,
    /// One does that the incoming supply feeds, or a power supply elsewhere.
    Sure,
    /// A supply is made there, or it is typed that it comes in there.
    Here,
}

/// What was found at one side of a pole.
struct Side {
    best: Evidence,
    /// The drawing ends there at a net with no potential, so that a supply could come in.
    ends_nameless: bool,
    /// It ends at the net beside the pole, on a potential: at a terminal, a plug or a device rather than an arrow.
    ends_named: bool,
    /// Something draws a current there.
    has_load: bool,
}

/// A pole, by the points and the nets at its two ends: of one that stores it, the supply side first.
pub(super) struct Pole {
    pub(super) part: Part,
    pub(super) way: usize,
    pub(super) device: DeviceId,
    pub(super) points: [ConnectionPointId; 2],
    pub(super) nets: [NetKey; 2],
    pub(super) has_sides: bool,
    /// It is one of several from one feed.
    pub(super) shares_feed: bool,
}

/// What is taken for the poles of a drawing.
#[derive(Default)]
pub(super) struct FedSides {
    /// The poles fed at their second end.
    pub(super) turned: BTreeSet<(Part, usize)>,
    /// The points of those that store a supply side.
    pub(super) turned_points: BTreeSet<ConnectionPointId>,
    /// The poles of which the drawing leaves it open.
    pub(super) told: Vec<Supposed>,
}

/// Where each net leads on to.
type Beside = BTreeMap<NetKey, Vec<NetKey>>;

impl Potentials<'_, '_> {
    /// The side of each of `poles` that is fed. `contacts` are the nets at the two ends of everything else that opens,
    /// `loads` the nets that something draws a current from.
    pub(super) fn fed_sides(&self, poles: &[Pole], contacts: &[[NetKey; 2]], loads: &BTreeSet<NetKey>) -> FedSides {
        let mut by_poles = Beside::new();
        for pole in poles {
            let [a, b] = pole.nets;
            by_poles.entry(b).or_default().push(a);
            if !pole.shares_feed {
                by_poles.entry(a).or_default().push(b);
            }
        }
        let mut by_all = by_poles.clone();
        for [a, b] in contacts {
            by_all.entry(*a).or_default().push(*b);
            by_all.entry(*b).or_default().push(*a);
        }
        let mut out = FedSides::default();
        for pole in poles {
            let [a, b] = pole.nets;
            let (is_turned, taken) = if a == b {
                (false, Some(TakenFor::PastIt))
            } else if pole.shares_feed {
                (false, None)
            } else {
                let (is_turned, is_open) = self.is_turned(pole, [&by_poles, &by_all], loads);
                (is_turned, is_open.then_some(TakenFor::FedHere))
            };
            if is_turned {
                out.turned.insert((pole.part, pole.way));
                out.turned_points.extend(pole.points.iter().filter(|_| pole.has_sides));
            }
            let [fed, other] = if is_turned { [b, a] } else { [a, b] };
            let line = self.on(fed).or(self.on(other)).filter(|p| is_line(p));
            if let (Some(taken), Some(line)) = (taken, line)
                && !out.told.iter().any(|s| s.line == line.id && s.by == pole.part)
            {
                let at = if taken == TakenFor::PastIt { Some(pole.points[1]) } else { self.entry(fed) };
                out.told.push(Supposed { line: line.id, taken, by: pole.part, at });
            }
        }
        out
    }

    /// Whether `pole` is fed at its second end, and whether the drawing leaves that open.
    fn is_turned(&self, pole: &Pole, [by_poles, by_all]: [&Beside; 2], loads: &BTreeSet<NetKey>) -> (bool, bool) {
        let [a, b] = pole.nets;
        let is_fed_by_it = |n: NetKey| self.on(n).and_then(|p| self.fed_by(p)) == Some(pole.device);
        match (is_fed_by_it(a), is_fed_by_it(b)) {
            (true, false) => return (true, false),
            (false, true) => return (false, false),
            (true, true) | (false, false) => {}
        }
        let mut sides = [self.side(a, b, by_poles, loads), self.side(b, a, by_poles, loads)];
        if sides.iter().all(|s| s.best < Evidence::Supplied) {
            let further = [self.side(a, b, by_all, loads), self.side(b, a, by_all, loads)];
            if further.iter().any(|s| s.best >= Evidence::Supplied) {
                sides = further;
            }
        }
        let [ahead, behind] = sides;
        if ahead.best > behind.best {
            return (false, false);
        }
        if behind.best > ahead.best {
            let could_be_ahead = ahead.best == Evidence::None && ahead.ends_nameless;
            return match behind.best {
                Evidence::None | Evidence::OnSupplied | Evidence::ComesIn if could_be_ahead => (false, false),
                Evidence::Supplied | Evidence::Sure if could_be_ahead => (false, pole.has_sides && (ahead.has_load || behind.ends_named)),
                Evidence::None | Evidence::OnSupplied | Evidence::ComesIn | Evidence::Supplied | Evidence::Sure | Evidence::Here => (true, false),
            };
        }
        let is_one_line = self.on(a).zip(self.on(b)).is_some_and(|(p, q)| p.id == q.id);
        let is_first = !pole.has_sides && is_one_line && self.place(b) < self.place(a);
        let (taken, other) = if is_first { ((b, &behind), (a, &ahead)) } else { ((a, &ahead), (b, &behind)) };
        (is_first, ahead.best > Evidence::None && !self.is_plain(taken, other, is_one_line))
    }

    /// Whether a pole with as good evidence at both sides is drawn as such a one is as a rule, fed at the side `taken`.
    fn is_plain(&self, (n, taken): (NetKey, &Side), (m, other): (NetKey, &Side), is_one_line: bool) -> bool {
        // Whether the line of a net has a place to come in at on another net.
        let has_origin = |of: NetKey| {
            let nets = self.on(of).map(|p| self.nets_of(p)).unwrap_or_default();
            nets.iter().any(|x| *x != n && *x != m && (self.made.contains(x) || !self.ends(*x).is_empty()))
        };
        if !is_one_line {
            return has_origin(n) && !has_origin(m);
        }
        // An arrow is no more than a name. The terminals ahead of a main switch are where the supply comes in; those behind a feeder's breaker
        // are where it goes out, when its line comes in elsewhere.
        let is_main_switch = taken.ends_named && !other.ends_named && !taken.has_load;
        let is_feeder = !taken.ends_named && other.ends_named && has_origin(n);
        is_main_switch || is_feeder
    }

    /// What leads to net `from`, away from the net `other`.
    fn side(&self, from: NetKey, other: NetKey, beside: &Beside, loads: &BTreeSet<NetKey>) -> Side {
        let own = [from, other].map(|n| self.on(n));
        let is_return = own.iter().flatten().any(|p| !is_line(p));
        let ways_in: Vec<DeviceId> = own.iter().flatten().filter_map(|p| self.way_in_of(p)).collect();
        let mut out = Side { best: Evidence::None, ends_nameless: false, ends_named: false, has_load: false };
        let mut seen = BTreeSet::from([from, other]);
        let mut open = vec![from];
        while let Some(n) = open.pop() {
            let on = self.on(n);
            if on.is_some_and(|p| is_line(p) == is_return) {
                continue;
            }
            let found = if ways_in.iter().any(|c| self.is_on(*c, n)) { Evidence::Here } else { self.evidence(n) };
            out.best = out.best.max(found);
            out.ends_nameless |= on.is_none() && self.comes_in_at(n).is_some();
            out.ends_named |= n == from && on.is_some() && !self.ends(n).is_empty();
            out.has_load |= loads.contains(&n);
            if out.best == Evidence::Here {
                break;
            }
            // Where its name is drawn again counts only from where it is drawn itself, and never for a name that the far side has too.
            let again = on
                .filter(|_| found == Evidence::ComesIn || found == Evidence::Supplied)
                .filter(|p| own[1].is_none_or(|q| q.id != p.id))
                .map(|p| self.nets_of(p))
                .unwrap_or_default();
            open.extend(beside.get(&n).into_iter().flatten().chain(again).copied().filter(|m| seen.insert(*m)));
        }
        out
    }

    fn evidence(&self, n: NetKey) -> Evidence {
        if self.made.contains(&n) {
            return Evidence::Here;
        }
        let Some(p) = self.on(n) else { return Evidence::None };
        if is_line(p) && !can_come_in(p) {
            return Evidence::None;
        }
        let is_sure = p.follows_incoming || self.way_in_of(p).is_some() || self.nets_of(p).iter().any(|n| self.made.contains(n));
        match (self.comes_in_at(n).is_some(), is_sure, p.supply.is_some()) {
            (true, true, _) => Evidence::Sure,
            (true, false, true) => Evidence::Supplied,
            (true, false, false) => Evidence::ComesIn,
            (false, true, _) | (false, false, true) => Evidence::OnSupplied,
            (false, false, false) => Evidence::None,
        }
    }

    /// The terminals or the plug that potential `p` is typed as fed by.
    pub(super) fn way_in_of(&self, p: &PotentialDef) -> Option<DeviceId> {
        let kind = |c: &DeviceId| self.source.doc.devices().get(c).map(|d| &d.device_type);
        self.fed_by(p).filter(|c| matches!(kind(c), Some(DeviceType::TerminalStrip(_) | DeviceType::Connector(_))))
    }

    /// Whether a point of device `c` is on net `n`.
    pub(super) fn is_on(&self, c: DeviceId, n: NetKey) -> bool {
        let doc = &self.source.doc;
        doc.connection_points_of(c).any(|(t, _)| doc.connectivity().net_of_connection_point(t) == Some(n))
    }
}
