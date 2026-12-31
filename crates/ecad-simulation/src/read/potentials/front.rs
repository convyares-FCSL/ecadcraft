//! Where a line that is named only behind something that opens comes in: ahead of that, where the drawing begins.
//!
//! # Semantics
//! - **Behind a main switch or a breaker** it comes in ahead of it ([`Potentials::front`]).
//! - **Behind a contact** it does too, when nothing on the drawing but arrows has its name, and the net at the first end of the contact has no
//!   name and ends at a terminal, a plug or a device: that is an intake, and the line has what the contact lets through. A contact is drawn from
//!   what feeds it to what it switches. A net with a motor on it is where something goes out.
//! - **A change-over contact** does not say so. With the line at its common and an intake at each of the others, or one of two places it goes to,
//!   it is drawn the same: the line is taken to come in at its arrow. With the line at one of the others, and no line at the third, it is a contact
//!   like any other.
//! - **It is told** ([`TakenFor::FedHere`]) where it could be the other way round as well: of such a change-over, of a contact that is no main
//!   pole, and of a line that leads to nothing. What the line is typed as fed by, the terminals or the plug, settles it.

use super::super::super::model::Shows;
use super::super::steps::{Step, count};
use super::*;

/// The contacts of a drawing by the nets they lie on: all that opens but breakers and main switches, and but for what electronics give.
#[derive(Default)]
pub(super) struct Contacts {
    on: BTreeMap<NetKey, Vec<Contact>>,
    /// The nets with a motor on them.
    motors: BTreeSet<NetKey>,
}

/// A contact as it is seen from the net at one end of it.
#[derive(Clone, Copy)]
struct Contact {
    to: NetKey,
    part: Part,
    /// It is a main pole.
    power: bool,
    seen: SeenFrom,
}

#[derive(Clone, Copy, PartialEq)]
enum SeenFrom {
    /// The end it is drawn from.
    First,
    Second,
    /// The common of a change-over.
    Common,
    /// One of the others of a change-over, with what is at the third.
    Other(Option<NetKey>),
}

/// A place a line comes in at, and the contact on its own net that leads there.
struct ComesIn {
    at: ConnectionPointId,
    part: Part,
    power: bool,
}

impl Contacts {
    pub(super) fn of(circuit: &Circuit, net_at: impl Fn(Point) -> Option<NetKey>) -> Contacts {
        let mut out = Contacts::default();
        for (i, d) in circuit.devices.iter().enumerate() {
            if let Some(Kind::Load(load)) = &d.kind
                && load.shows == Shows::Turns
            {
                out.motors.extend(load.ends.iter().filter_map(|p| net_at(*p)));
            }
            if matches!(d.kind, None | Some(Kind::Card(_) | Kind::FedSensor(_))) {
                continue;
            }
            for w in d.ways.iter().filter(|w| !(w.power && isolates(d))) {
                let [Some(a), Some(b)] = w.ends.map(&net_at) else { continue };
                if a == b {
                    continue;
                }
                let third = d.ways.iter().find(|x| x.ends[0] == w.ends[0] && x.moves == w.moves && x.closed_at_rest != w.closed_at_rest);
                let seen = match third {
                    Some(third) => [SeenFrom::Common, SeenFrom::Other(net_at(third.ends[1]))],
                    None => [SeenFrom::First, SeenFrom::Second],
                };
                for ([from, to], seen) in [[a, b], [b, a]].into_iter().zip(seen) {
                    out.on.entry(from).or_default().push(Contact { to, part: Part(i), power: w.power, seen });
                }
            }
        }
        out
    }

    fn at(&self, n: NetKey) -> &[Contact] {
        self.on.get(&n).map(Vec::as_slice).unwrap_or_default()
    }
}

/// The nets that were come to from others, with those where something comes in: only those that no other of them is ahead of.
fn furthest<T>(mut found: BTreeMap<NetKey, T>, came_from: &BTreeMap<NetKey, NetKey>) -> Vec<T> {
    for start in found.keys().copied().collect::<Vec<_>>() {
        let mut at = start;
        while let Some(m) = came_from.get(&at) {
            found.remove(m);
            at = *m;
        }
    }
    found.into_values().collect()
}

impl Potentials<'_, '_> {
    fn is_nameless(&self, n: NetKey) -> bool {
        let net = self.source.doc.connectivity().net(n);
        !self.made.contains(&n) && net.is_some_and(|net| self.source.table.is_nameless(net))
    }

    /// Where the mains that is named on net `n` comes in ahead of the switches and breakers that `n` is behind. None when nothing
    /// is drawn there for it to come in at, and when that has a name or a supply of its own. Of several places nothing says which it is, so it
    /// comes in at them all: then none of the switches between them takes anything away, and that is told ([`super::super::past`]).
    pub(super) fn front(&self, n: NetKey) -> Vec<ConnectionPointId> {
        if self.made.contains(&n) {
            return Vec::new();
        }
        let behind = self.place(n);
        let mut found: BTreeMap<NetKey, ConnectionPointId> = BTreeMap::new();
        let mut came_from: BTreeMap<NetKey, NetKey> = BTreeMap::new();
        // Each net with whether every device on the way was gone through from behind.
        let mut open = vec![(n, true)];
        while let Some((at, known)) = open.pop() {
            if at != n
                && let Some((place, t)) = self.comes_in_at(at)
                && (known || place < behind)
            {
                found.insert(at, t);
            }
            count(Step::Front, self.ahead.get(&at).map_or(0, BTreeSet::len));
            for m in self.ahead.get(&at).into_iter().flatten().filter(|m| **m != n && self.is_nameless(**m)) {
                if let std::collections::btree_map::Entry::Vacant(e) = came_from.entry(*m) {
                    e.insert(at);
                    open.push((*m, known && self.sided.contains(&(at, *m))));
                }
            }
        }
        furthest(found, &came_from)
    }

    /// Where line `p` comes in ahead of what its net `n` is behind: the switches and breakers, or else the contacts too.
    pub(super) fn fronts(&self, p: &PotentialDef, n: NetKey) -> Vec<ConnectionPointId> {
        let front = self.front(n);
        if front.is_empty() { self.front_of_contacts(p, n).into_iter().map(|x| x.at).collect() } else { front }
    }

    /// Whether line `p` comes in ahead of a contact that its net `n` is behind.
    pub(super) fn is_behind_a_contact(&self, p: &PotentialDef, n: NetKey) -> bool {
        !self.front_of_contacts(p, n).is_empty()
    }

    /// Whether line `p` can come in from outside and is nowhere but at arrows with its name.
    fn is_only_named(&self, p: &PotentialDef) -> bool {
        can_come_in(p) && self.nets_of(p).iter().all(|n| !self.made.contains(n) && self.is_drawn_again(*n) && self.ends(*n).is_empty())
    }

    /// Whether contact `c` is drawn from what lies at its other side to the net it is seen from.
    fn leads_here_as_drawn(&self, c: &Contact) -> bool {
        match c.seen {
            SeenFrom::Second => true,
            SeenFrom::Other(third) => third.is_none_or(|n| self.on(n).is_none()),
            SeenFrom::First | SeenFrom::Common => false,
        }
    }

    /// Whether an intake lies ahead of net `from` of a pole that has line `p` at its other net, by a contact and by the poles that `beside` has.
    pub(super) fn has_intake_by_contact<'b>(&self, p: &PotentialDef, [from, other]: [NetKey; 2], beside: impl Fn(NetKey) -> &'b [NetKey]) -> bool {
        if !self.is_nameless(from) || !self.is_only_named(p) {
            return false;
        }
        let mut seen = BTreeSet::from([(from, false), (other, false), (other, true)]);
        let mut open = vec![(from, false)];
        while let Some((n, is_past_a_contact)) = open.pop() {
            if is_past_a_contact && !self.ends(n).is_empty() {
                return true;
            }
            let contacts = self.contacts.at(n);
            count(Step::Sides, 1 + contacts.len() + beside(n).len());
            let by_contact = contacts.iter().filter(|c| self.leads_here_as_drawn(c)).map(|c| (c.to, true));
            let next = by_contact.chain(beside(n).iter().map(|m| (*m, is_past_a_contact)));
            let next: Vec<_> = next.filter(|(m, _)| self.is_nameless(*m) && !self.contacts.motors.contains(m)).collect();
            open.extend(next.into_iter().filter(|x| seen.insert(*x)));
        }
        false
    }

    /// The places ahead of the contacts that net `n` of line `p` is behind.
    fn front_of_contacts(&self, p: &PotentialDef, n: NetKey) -> Vec<ComesIn> {
        if self.contacts.on.is_empty() || !self.is_only_named(p) {
            return Vec::new();
        }
        let as_drawn = |c: &Contact| self.leads_here_as_drawn(c);
        let Some(typed) = self.fed_by(p) else { return self.ahead_of_contacts(n, as_drawn, |_| true) };
        // By the terminals or the plug it is typed as fed by, whichever way round the contacts are drawn, when they are not as a rule.
        let device = |t: ConnectionPointId| self.source.doc.connection_points().get(&t).and_then(|x| x.device());
        let is_typed = |t: ConnectionPointId| self.way_in_of(p).is_some() && device(t) == Some(typed);
        let found = self.ahead_of_contacts(n, as_drawn, is_typed);
        if found.is_empty() { self.ahead_of_contacts(n, |_| true, is_typed) } else { found }
    }

    /// The ends of the drawing with no name ahead of net `n`, by the contacts that `may` be gone through and by switches and breakers.
    fn ahead_of_contacts(&self, n: NetKey, may: impl Fn(&Contact) -> bool, is_end: impl Fn(ConnectionPointId) -> bool) -> Vec<ComesIn> {
        let mut found: BTreeMap<NetKey, ComesIn> = BTreeMap::new();
        let mut came_from: BTreeMap<NetKey, NetKey> = BTreeMap::new();
        let mut open: Vec<(NetKey, Option<(Part, bool)>)> = vec![(n, None)];
        while let Some((at, by)) = open.pop() {
            if let Some((part, power)) = by
                && let Some(end) = self.ends(at).into_iter().find(|t| is_end(*t))
            {
                found.insert(at, ComesIn { at: end, part, power });
            }
            let contacts = self.contacts.at(at);
            let ahead = self.ahead.get(&at);
            count(Step::Front, contacts.len() + ahead.map_or(0, BTreeSet::len));
            let by_contact = contacts.iter().filter(|c| may(c)).map(|c| (c.to, by.or(Some((c.part, c.power)))));
            for (m, by) in by_contact.chain(ahead.into_iter().flatten().map(|m| (*m, by))) {
                if m != n
                    && !self.contacts.motors.contains(&m)
                    && self.is_nameless(m)
                    && let std::collections::btree_map::Entry::Vacant(e) = came_from.entry(m)
                {
                    e.insert(at);
                    open.push((m, by));
                }
            }
        }
        furthest(found, &came_from)
    }

    /// What line `p` was taken for where only a contact lies between it and an intake, and that does not say which side is fed.
    pub(super) fn behind_a_contact(&self, p: &PotentialDef) -> Option<Supposed> {
        if self.fed_by(p).is_some() || self.contacts.on.is_empty() || !self.is_only_named(p) {
            return None;
        }
        self.nets_of(p).iter().filter(|n| self.front(**n).is_empty()).find_map(|n| {
            let found = self.front_of_contacts(p, *n);
            let told = |by: Part, at: ConnectionPointId| Supposed { line: p.id, taken: TakenFor::FedHere, by, at: Some(Where::One(at)) };
            if let Some(first) = found.first() {
                let is_open = found.iter().any(|x| !x.power) || self.is_only_at(p, *n, &found);
                return is_open.then(|| told(first.part, first.at));
            }
            let part = self.with_intakes_at_both(*n)?;
            self.entry(*n).map(|at| told(part, at))
        })
    }

    /// Whether net `n` is all there is of line `p`, with nothing on it but the contacts it comes in by.
    fn is_only_at(&self, p: &PotentialDef, n: NetKey, by: &[ComesIn]) -> bool {
        let doc = &self.source.doc;
        let on = |part: Part| self.contacts.at(n).iter().any(|c| c.part == part);
        let leads_on = self.contacts.at(n).iter().any(|c| matches!(c.seen, SeenFrom::First | SeenFrom::Common));
        let points = doc
            .connectivity()
            .net(n)
            .map(|net| net.connection_points.iter().filter(|t| doc.connection_points().get(*t).is_some_and(|x| x.device().is_some())));
        let contacts = by.iter().filter(|x| on(x.part)).count();
        self.nets_of(p).len() == 1 && !leads_on && points.is_some_and(|points| points.count() == contacts)
    }

    /// The change-over whose common is on net `n`, with an intake with no name at both the others.
    fn with_intakes_at_both(&self, n: NetKey) -> Option<Part> {
        let is_intake = |c: &&Contact| {
            c.seen == SeenFrom::Common && !self.contacts.motors.contains(&c.to) && self.is_nameless(c.to) && !self.ends(c.to).is_empty()
        };
        let intakes: Vec<Part> = self.contacts.at(n).iter().filter(is_intake).map(|c| c.part).collect();
        intakes.iter().zip(intakes.iter().skip(1)).find(|(a, b)| a == b).map(|(a, _)| *a)
    }
}
