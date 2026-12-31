//! Which side of a breaker, a fuse, an RCD or a disconnect is fed.
//!
//! # Semantics
//! - A pole lets a current through both ways. The side that is fed is the one the supply comes to: neither the numbers of its terminals nor
//!   the supply side stored of them says so. Each pole is asked for itself.
//! - Each side is followed from its net, away from the pole, through other poles and, where these lead to no supply, through contacts; and from
//!   where a potential other than that of the far side comes in to where it is drawn again. The best that is found counts ([`Evidence`]).
//! - The side with the better evidence is fed, and of two that are alike the one where a power supply comes out at the pole itself. With none at
//!   either side it is the stored supply side.
//! - **With as good evidence at both** the drawing leaves it open, as with an arrow at one side and a terminal on the same potential at the other. The stored supply side is taken, or
//!   what is drawn first where none is stored, and it is told ([`TakenFor::FedHere`]). What the potential is typed as fed by settles it.
//!   An intake with no name behind a contact ([`front`](super::front)) is as good as one at the pole.
//!   It is not told where it is drawn as such a pole is as a rule: a main switch, with nothing but the terminals ahead of it and the arrows of
//!   the line behind it; and a feeder that goes out to terminals, of a line that comes in at another place.
//! - **An arrow that leads to nothing** behind a pole, with terminals ahead of it, is hardly a supply that comes in: with nothing on the name it is
//!   more likely where the line comes from, and the terminals are where it goes out. It is told then, once for a device, when no line of it
//!   leads on. With anything on the name it is drawn as a main switch is, and nothing tells the two apart.
//! - **With one name drawn at both sides** they are one conductor, and there is no such side ([`past`](super::super::past) tells it).
//! - A name past the pole can also stand for what comes in ahead of it with no name on it ([`Potentials::front`]). So a supply side with no name
//!   where the drawing ends is taken to be fed though the load side has the name; of a pole that stores no sides, its first end. That is how
//!   an incoming supply is drawn, so it is told only where something speaks against it: a load wired to that side, or a terminal that the line
//!   could come in at behind it. What has a breaker of its own there, as the light of a cabinet has, speaks against nothing.
//! - A fuse bank and an electronic protector have one feed for all their outputs, and are never fed from those.
//! - What is known of a net is worked out once for all poles ([`Known`]), and so is the way to the best that there is ([`Compass`]): a line with a
//!   hundred breakers on it is not gone over for each of them.

use std::cell::OnceCell;
use std::collections::VecDeque;
use std::collections::btree_map::Entry;

use super::super::steps::{Step, count};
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
    /// Something at the net beside the pole draws a current.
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

/// The way to the nearest of some nets: from each net the next one, and none from one of them.
type Way = BTreeMap<NetKey, Option<NetKey>>;

/// What there is at best among the nets that lead to each other, and the way there. Of a line that many poles are on it says for each of them at
/// once what is on the rest of it.
struct Compass {
    /// The number of the group of each net. Those with a name drawn again are in one.
    group: BTreeMap<NetKey, usize>,
    /// The best evidence of each group, and whether the drawing ends there at a net with no potential.
    best: BTreeMap<usize, (Evidence, bool)>,
    to_best: Way,
    to_nameless: Way,
}

/// The nets by what leads from one to another, for all poles.
struct Graph {
    beside: Beside,
    back: Beside,
    /// For the poles of a line, and for those of a way back.
    compass: [OnceCell<Compass>; 2],
    /// The ways to what a potential is typed as fed by, and the steps taken there without one. It is worked out when these come to as many.
    to_feeder: RefCell<BTreeMap<(DeviceId, bool), (usize, Option<Way>)>>,
}

impl Graph {
    fn of(beside: Beside) -> Graph {
        let mut back = Beside::new();
        for (from, to) in beside.iter().flat_map(|(from, all)| all.iter().map(move |to| (*from, *to))) {
            back.entry(to).or_default().push(from);
        }
        Graph { beside, back, compass: Default::default(), to_feeder: RefCell::default() }
    }

    /// The way to the nearest of `to`, over the nets that `may` be gone through.
    fn way(&self, to: impl IntoIterator<Item = NetKey>, may: impl Fn(NetKey) -> bool) -> Way {
        let mut out: Way = to.into_iter().filter(|n| may(*n)).map(|n| (n, None)).collect();
        let mut open: VecDeque<NetKey> = out.keys().copied().collect();
        while let Some(n) = open.pop_front() {
            for from in self.back.get(&n).into_iter().flatten().copied() {
                count(Step::Sides, 1);
                if let Entry::Vacant(e) = out.entry(from)
                    && may(from)
                {
                    e.insert(Some(n));
                    open.push_back(from);
                }
            }
        }
        out
    }
}

/// Whether `way` leads from `from` to its end without net `but`.
fn leads(way: &Way, from: NetKey, but: NetKey) -> bool {
    let mut at = from;
    loop {
        count(Step::Sides, 1);
        match way.get(&at) {
            Some(None) => return true,
            Some(Some(next)) if *next != but => at = *next,
            Some(Some(_)) | None => return false,
        }
    }
}

/// What is known of the nets, whichever pole asks.
struct Known {
    evidence: BTreeMap<NetKey, Evidence>,
    /// Those that the drawing ends at.
    ends: BTreeSet<NetKey>,
    /// Of each line, those where it is made or could come in.
    origins: BTreeMap<PotentialId, Vec<NetKey>>,
    /// Those that something draws a current from.
    loads: BTreeSet<NetKey>,
}

impl Potentials<'_, '_> {
    /// The side of each of `poles` that is fed. `contacts` are the nets at the two ends of everything else that opens,
    /// `loads` the nets that something draws a current from.
    pub(super) fn fed_sides(&self, poles: &[Pole], contacts: &[[NetKey; 2]], loads: BTreeSet<NetKey>) -> FedSides {
        let known = self.known(loads);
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
        let [by_poles, by_all] = [by_poles, by_all].map(Graph::of);
        let mut out = FedSides::default();
        let mut told: BTreeSet<(PotentialId, Part)> = BTreeSet::new();
        // Of each device where its lines come in, of those behind which nothing is; none when something is behind one of them.
        let mut goes_nowhere: BTreeMap<Part, Option<Supposed>> = BTreeMap::new();
        for pole in poles {
            let [a, b] = pole.nets;
            let (is_turned, is_open) = if a == b || pole.shares_feed { (false, false) } else { self.is_turned(pole, [&by_poles, &by_all], &known) };
            if is_turned {
                out.turned.insert((pole.part, pole.way));
                out.turned_points.extend(pole.points.iter().filter(|_| pole.has_sides));
            }
            let [fed, other] = if is_turned { [b, a] } else { [a, b] };
            let line = self.on(fed).or(self.on(other)).filter(|p| is_line(p));
            if let Some(line) = line.filter(|line| is_open && told.insert((line.id, pole.part))) {
                out.told.push(Supposed { line: line.id, taken: TakenFor::FedHere, by: pole.part, at: self.entry(fed).map(Where::One) });
            }
            if let Some(line) = self.on(other).or(self.on(fed)).filter(|line| is_line(line)) {
                let comes_in = || self.leads_to_nothing(line, [fed, other], pole).then(|| self.first_end([fed, other], &by_poles, &known)).flatten();
                let found = comes_in().map(|at| Supposed { line: line.id, taken: TakenFor::FedHere, by: pole.part, at: Some(Where::One(at)) });
                match goes_nowhere.entry(pole.part) {
                    Entry::Vacant(e) => _ = e.insert(found),
                    Entry::Occupied(mut e) if found.is_none() => _ = e.insert(None),
                    Entry::Occupied(_) => {}
                }
            }
        }
        let is_told = |s: &Supposed| out.told.iter().any(|other| other.by == s.by);
        let more: Vec<Supposed> = goes_nowhere.into_values().flatten().filter(|s| !is_told(s)).collect();
        out.told.extend(more);
        out
    }

    /// Whether `line`, one that comes in, is behind `pole` alone, by an arrow, with nothing there that it leads to. What has another name ahead of
    /// the pole is fed from there.
    fn leads_to_nothing(&self, line: &PotentialDef, [fed, other]: [NetKey; 2], pole: &Pole) -> bool {
        let doc = &self.source.doc;
        let has_supply = can_come_in(line) && (line.follows_incoming || line.supply.is_some());
        let is_same = self.on(fed).is_none_or(|p| p.id == line.id);
        let is_only_there = has_supply && is_same && self.is_drawn_again(other) && self.nets_of(line).iter().all(|n| *n == fed || *n == other);
        let net = doc.connectivity().net(other).filter(|_| is_only_there);
        net.is_some_and(|net| {
            count(Step::Sides, 1);
            let mut devices = net.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device());
            devices.all(|device| device == pole.device)
        })
    }

    /// The first terminal, plug or device that the drawing ends at on the way from net `fed` of a pole, away from the net `other`.
    fn first_end(&self, [fed, other]: [NetKey; 2], graph: &Graph, known: &Known) -> Option<ConnectionPointId> {
        let mut seen = BTreeSet::from([fed, other]);
        let mut open = VecDeque::from([fed]);
        while let Some(n) = open.pop_front() {
            if known.ends.contains(&n) {
                return self.entry(n);
            }
            let beside = graph.beside.get(&n).map(Vec::as_slice).unwrap_or_default();
            count(Step::Sides, beside.len());
            open.extend(beside.iter().copied().filter(|m| seen.insert(*m)));
        }
        None
    }

    fn known(&self, loads: BTreeSet<NetKey>) -> Known {
        let made: BTreeSet<PotentialId> = self.nets.iter().filter(|(_, nets)| nets.iter().any(|n| self.made.contains(n))).map(|(p, _)| *p).collect();
        let all = || self.source.doc.connectivity().nets().map(|(n, _)| n);
        let ends: BTreeSet<NetKey> = all().filter(|n| !self.ends(*n).is_empty()).collect();
        let is_origin = |n: &NetKey| self.made.contains(n) || ends.contains(n);
        let origins = self.nets.iter().map(|(p, nets)| (*p, nets.iter().copied().filter(is_origin).collect())).collect();
        Known { evidence: all().map(|n| (n, self.evidence(n, &made))).collect(), ends, origins, loads }
    }

    /// Whether `pole` is fed at its second end, and whether the drawing leaves that open.
    fn is_turned(&self, pole: &Pole, [by_poles, by_all]: [&Graph; 2], known: &Known) -> (bool, bool) {
        let [a, b] = pole.nets;
        let is_fed_by_it = |n: NetKey| self.on(n).and_then(|p| self.fed_by(p)) == Some(pole.device);
        match (is_fed_by_it(a), is_fed_by_it(b)) {
            (true, false) => return (true, false),
            (false, true) => return (false, false),
            (true, true) | (false, false) => {}
        }
        let mut sides = [self.side(pole, [a, b], by_poles, known), self.side(pole, [b, a], by_poles, known)];
        if sides.iter().all(|s| s.best < Evidence::Supplied) {
            let further = [self.side(pole, [a, b], by_all, known), self.side(pole, [b, a], by_all, known)];
            if further.iter().any(|s| s.best >= Evidence::Supplied) {
                sides = further;
            }
        }
        let [ahead, behind] = sides;
        if ahead.best > behind.best {
            return (false, false);
        }
        if behind.best > ahead.best {
            let by_contact =
                |line: &PotentialDef| self.has_intake_by_contact(line, [a, b], |n| by_poles.beside.get(&n).map(Vec::as_slice).unwrap_or_default());
            let could_be_ahead = ahead.best == Evidence::None && (ahead.ends_nameless || self.on(b).is_some_and(by_contact));
            return match behind.best {
                Evidence::None | Evidence::OnSupplied | Evidence::ComesIn if could_be_ahead => (false, false),
                Evidence::Supplied | Evidence::Sure if could_be_ahead => (false, ahead.has_load || behind.ends_named),
                Evidence::None | Evidence::OnSupplied | Evidence::ComesIn | Evidence::Supplied | Evidence::Sure | Evidence::Here => (true, false),
            };
        }
        // Two power supplies onto one line, each by a fuse of its own: each fuse is fed from the supply beside it.
        let is_made = [a, b].map(|n| self.made.contains(&n));
        if is_made[0] != is_made[1] {
            return (is_made[1], false);
        }
        let is_one_line = self.on(a).zip(self.on(b)).is_some_and(|(p, q)| p.id == q.id);
        // With no sides stored a terminal at the second end that is drawn first is where it comes in. An arrow there is only a name.
        let is_first = !pole.has_sides && is_one_line && behind.ends_named && self.place(b) < self.place(a);
        let (taken, other) = if is_first { ((b, &behind), (a, &ahead)) } else { ((a, &ahead), (b, &behind)) };
        (is_first, ahead.best > Evidence::None && !self.is_plain(taken, other, is_one_line, known))
    }

    /// Whether a pole with as good evidence at both sides is drawn as such a one is as a rule, fed at the side `taken`.
    fn is_plain(&self, (n, taken): (NetKey, &Side), (m, other): (NetKey, &Side), is_one_line: bool, known: &Known) -> bool {
        // Whether the line of a net has a place to come in at on another net.
        let has_origin = |of: NetKey| {
            let origins = self.on(of).and_then(|p| known.origins.get(&p.id));
            origins.into_iter().flatten().any(|x| *x != n && *x != m)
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

    /// What leads to net `from` of `pole`, away from the net `other`.
    fn side(&self, pole: &Pole, [from, other]: [NetKey; 2], graph: &Graph, known: &Known) -> Side {
        let own = [from, other].map(|n| self.on(n));
        let is_return = own.iter().flatten().any(|p| !is_line(p));
        let feeders = own.iter().flatten().filter_map(|p| self.fed_by(p)).filter(|c| *c != pole.device);
        let feeds: Vec<(DeviceId, &BTreeSet<NetKey>)> = feeders.filter_map(|c| Some((c, self.on_feeder.get(&c)?))).collect();
        let mut out = Side { best: Evidence::None, ends_nameless: false, ends_named: false, has_load: false };
        if self.on(from).is_some_and(|p| is_line(p) == is_return) {
            return out;
        }
        out.ends_named = self.on(from).is_some() && known.ends.contains(&from);
        out.has_load = known.loads.contains(&from);
        if let Some((best, ends_nameless)) = self.at_best(graph, [from, other], is_return, &feeds, known) {
            return Side { best, ends_nameless, ..out };
        }
        let mut steps = 0;
        let mut seen = BTreeSet::from([from, other]);
        let mut open = vec![from];
        while let Some(n) = open.pop() {
            let beside = graph.beside.get(&n).map(Vec::as_slice).unwrap_or_default();
            steps += 1 + beside.len();
            let on = self.on(n);
            if on.is_some_and(|p| is_line(p) == is_return) {
                continue;
            }
            let found =
                if feeds.iter().any(|(_, on)| on.contains(&n)) { Evidence::Here } else { known.evidence.get(&n).copied().unwrap_or(Evidence::None) };
            out.best = out.best.max(found);
            out.ends_nameless |= on.is_none() && self.comes_in_at(n).is_some();
            if out.best == Evidence::Here {
                break;
            }
            // Where its name is drawn again counts only from where it is drawn itself, and never for a name that the far side has too.
            let again = on
                .filter(|_| found == Evidence::ComesIn || found == Evidence::Supplied)
                .filter(|p| own[1].is_none_or(|q| q.id != p.id))
                .map(|p| self.nets_of(p))
                .unwrap_or_default();
            open.extend(beside.iter().chain(again).copied().filter(|m| seen.insert(*m)));
        }
        count(Step::Sides, steps);
        for (c, _) in feeds {
            graph.to_feeder.borrow_mut().entry((c, is_return)).or_default().0 += steps;
        }
        out
    }

    /// What [`Potentials::side`] finds, when that can be told without going over all that leads there: the best that there is at all is there, and
    /// the way to it does not go through the pole. None when it cannot.
    fn at_best(
        &self, graph: &Graph, [from, other]: [NetKey; 2], is_return: bool, feeds: &[(DeviceId, &BTreeSet<NetKey>)], known: &Known,
    ) -> Option<(Evidence, bool)> {
        let [of_line, of_return] = &graph.compass;
        let compass = if is_return { of_return } else { of_line }.get_or_init(|| self.compass(graph, is_return, known));
        let group = compass.group.get(&from)?;
        let mut could_be_fed = false;
        for (c, on) in feeds {
            if on.contains(&from) {
                return Some((Evidence::Here, false));
            }
            count(Step::Sides, on.len().min(compass.group.len()));
            if !on.iter().any(|n| compass.group.get(n) == Some(group)) {
                continue;
            }
            could_be_fed = true;
            let mut ways = graph.to_feeder.borrow_mut();
            let (steps, way) = ways.entry((*c, is_return)).or_default();
            if way.is_none() && *steps >= compass.group.len() {
                *way = Some(graph.way(on.iter().copied(), |n| compass.group.contains_key(&n)));
            }
            if way.as_ref().is_some_and(|way| leads(way, from, other)) {
                return Some((Evidence::Here, false));
            }
        }
        if could_be_fed {
            return None;
        }
        match *compass.best.get(group)? {
            (Evidence::None, false) => Some((Evidence::None, false)),
            (Evidence::None, true) => leads(&compass.to_nameless, from, other).then_some((Evidence::None, true)),
            (best, _) => leads(&compass.to_best, from, other).then_some((best, false)),
        }
    }

    fn compass(&self, graph: &Graph, is_return: bool, known: &Known) -> Compass {
        let nets: Vec<NetKey> = known.evidence.keys().copied().filter(|n| self.on(*n).is_none_or(|p| is_line(p) != is_return)).collect();
        let mut group: BTreeMap<NetKey, usize> = BTreeMap::new();
        for (i, start) in nets.iter().enumerate() {
            let mut open = vec![*start];
            while let Some(n) = open.pop() {
                count(Step::Sides, 1);
                if group.contains_key(&n) || nets.binary_search(&n).is_err() {
                    continue;
                }
                group.insert(n, i);
                let both = [&graph.beside, &graph.back].into_iter().filter_map(|to| to.get(&n)).flatten();
                open.extend(both);
            }
        }
        // A name that is drawn again joins its groups.
        let mut joined = super::super::past::Groups::new(nets.len());
        for all in self.nets.values() {
            let of: Vec<usize> = all.iter().filter_map(|n| group.get(n).copied()).collect();
            of.windows(2).filter_map(|two| <[usize; 2]>::try_from(two).ok()).for_each(|two| _ = joined.join(two));
        }
        group.values_mut().for_each(|own| *own = joined.of(*own));
        let evidence = |n: &NetKey| known.evidence.get(n).copied().unwrap_or(Evidence::None);
        let is_nameless = |n: &NetKey| self.on(*n).is_none() && self.comes_in_at(*n).is_some();
        let mut best: BTreeMap<usize, (Evidence, bool)> = BTreeMap::new();
        for (n, own) in &group {
            let (most, has_nameless) = best.entry(*own).or_insert((Evidence::None, false));
            *most = (*most).max(evidence(n));
            *has_nameless |= is_nameless(n);
        }
        let is_best = |(n, own): &(&NetKey, &usize)| best.get(*own).is_some_and(|(most, _)| *most > Evidence::None && *most == evidence(n));
        let to_best = graph.way(group.iter().filter(is_best).map(|(n, _)| *n), |n| group.contains_key(&n));
        let to_nameless = graph.way(group.keys().copied().filter(is_nameless), |n| group.contains_key(&n));
        Compass { group, best, to_best, to_nameless }
    }

    /// What net `n` says for itself. `made` are the potentials that a supply makes.
    fn evidence(&self, n: NetKey, made: &BTreeSet<PotentialId>) -> Evidence {
        if self.made.contains(&n) {
            return Evidence::Here;
        }
        let Some(p) = self.on(n) else { return Evidence::None };
        if is_line(p) && !can_come_in(p) {
            return Evidence::None;
        }
        let is_sure = p.follows_incoming || self.way_in_of(p).is_some() || made.contains(&p.id);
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
}
