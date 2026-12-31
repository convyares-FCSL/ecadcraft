//! Which lines something drawn leads to, and which are a supply of their own.
//!
//! # Semantics
//! - What a supply makes, the incoming supply and a line typed as fed by where it comes in are sure. What they lead to ([`Leads`]) is led to.
//! - Of the lines left, one is a supply of its own when no other leads to it more surely than it leads to that: to a net where nothing else
//!   comes in before one where something does, and the way round a contact is drawn before the other. Only of those that are alike is
//!   the one drawn first taken. What it leads to is led to, and so on.
//! - A control or a safety potential is never a supply of its own. When all others are told apart, one that a contact could lead to and was
//!   not taken to is led to by that contact. One that nothing at all leads to is left, and leads to nothing.
//! - **Two contacts that lead to one net,** each as it is drawn, with a load or a way on there, are a change-over: neither leads back through the
//!   other to the supply behind that. With nothing but the two on the net they are in a row, and the second can be drawn the other way round.
//! - What leads on from a line that is led to begins at every other place its name is drawn again.
//!
//! [`Leads`]: super::super::leads::Leads

use std::collections::btree_map::Entry;

use super::super::leads::{Closed, More};
use super::super::steps::{Step, count};
use super::*;

/// What leads to the lines of a drawing.
#[derive(Default)]
pub(super) struct LedTo {
    pub(super) lines: BTreeSet<PotentialId>,
    pub(super) at: BTreeSet<NetKey>,
    pub(super) unsure: BTreeMap<PotentialId, Supposed>,
}

/// What a line has of which a lead can make a difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
struct Sort {
    dc: Option<bool>,
    plus: Option<bool>,
}

/// How a walk stood at a net.
#[derive(Clone, Copy)]
struct Visit {
    /// The how manieth of its walk.
    order: usize,
    came: Option<Closed>,
}

/// Where a line leads to.
struct Reach {
    of: Option<PotentialId>,
    sort: Sort,
    to: BTreeMap<NetKey, Arrival>,
    /// The nets it was at, also those it began at: what is refused from there could lead on.
    at: BTreeMap<NetKey, Vec<Visit>>,
    /// The nets with a name drawn again behind a device nothing is known of, that this could lead to and was not taken to.
    again: BTreeMap<NetKey, Part>,
    /// The supplies were known before it was gone along: it says nothing of them.
    is_late: bool,
}

/// A lead that a contact could have and was not taken to have.
struct Could<'l> {
    from: NetKey,
    lead: &'l Lead,
    by: Part,
}

/// Which of several lines are a supply of their own before others.
#[derive(Default)]
struct InOrder {
    /// Of each line how many that are left lead to it more surely than it to those.
    led_by: BTreeMap<usize, usize>,
    /// The lines that each leads to so.
    leads_to: BTreeMap<usize, Vec<usize>>,
    /// The least is the first: one with a supply typed, one with a way in, the one drawn first.
    rank: BTreeMap<usize, (bool, bool, Place)>,
    /// Those that are left: first the ones that no other leads to.
    left: BTreeSet<(bool, Option<(bool, bool, Place)>, usize)>,
}

impl InOrder {
    fn key(&self, line: usize) -> (bool, Option<(bool, bool, Place)>, usize) {
        (self.led_by.get(&line).is_some_and(|n| *n > 0), self.rank.get(&line).copied(), line)
    }

    /// Line `line` is no longer left.
    fn take(&mut self, line: usize) {
        self.left.remove(&self.key(line));
        for to in self.leads_to.remove(&line).unwrap_or_default() {
            count(Step::Lines, 1);
            let was = self.left.remove(&self.key(to));
            if let Some(n) = self.led_by.get_mut(&to) {
                *n = n.saturating_sub(1);
            }
            if was {
                self.left.insert(self.key(to));
            }
        }
    }
}

/// A line with a supply of its own, or none, of which it is not known yet whether something leads to it.
struct OwnLine<'p> {
    line: &'p PotentialDef,
    /// Its nets that no other of them leads to.
    heads: Vec<NetKey>,
}

/// The lines of which it is not known yet, and what was found of them so far.
struct Asked<'p> {
    lines: Vec<Option<OwnLine<'p>>>,
    /// The lines that have each net for a head.
    heads: BTreeMap<NetKey, Vec<usize>>,
    /// Those with a head that something leads to.
    reached: BTreeSet<usize>,
    order: InOrder,
}

impl<'p> Asked<'p> {
    /// The lines on net `n` that are still asked.
    fn on(&self, n: NetKey) -> impl Iterator<Item = usize> + '_ {
        self.heads.get(&n).into_iter().flatten().copied().filter(|i| self.lines.get(*i).is_some_and(Option::is_some))
    }

    fn take(&mut self, i: usize) -> Option<OwnLine<'p>> {
        count(Step::Lines, 1);
        self.reached.remove(&i);
        self.order.take(i);
        self.lines.get_mut(i)?.take()
    }
}

/// The heads of control and safety potentials that a contact could lead to, found as the walks come by.
#[derive(Default)]
struct Coming<'l> {
    from: BTreeMap<NetKey, Vec<&'l Lead>>,
    /// The nets that were looked at, by what makes a difference there.
    seen: BTreeSet<(NetKey, Sort, Option<(Part, usize)>)>,
    nets: BTreeSet<NetKey>,
}

impl Potentials<'_, '_> {
    /// The lines that something drawn leads to, and the nets of them where it does. `makes_dc`: whether a supply makes DC on a net.
    pub(super) fn led_to(&self, makes_dc: &BTreeMap<NetKey, bool>) -> LedTo {
        let mut out = LedTo::default();
        let mut walks: Vec<Reach> = Vec::new();
        for n in self.made.iter().filter(|n| self.on(**n).is_none()) {
            walks.push(self.reach(None, &[*n], makes_dc.get(n).copied()));
        }
        let is_made = |p: &PotentialDef| self.nets_of(p).iter().any(|n| self.made.contains(n));
        let is_sure = |p: &PotentialDef| is_made(p) || can_come_in(p) && (p.follows_incoming || self.comes_in_by(p));
        let mut lines: Vec<Option<OwnLine<'_>>> = Vec::new();
        for p in self.table().iter().filter(|p| is_line(p)) {
            if is_sure(p) {
                let dc = self.nets_of(p).iter().find_map(|n| makes_dc.get(n).copied());
                walks.push(self.reach(Some(p.id), self.nets_of(p), dc.or(p.supply.map(is_dc))));
            } else if self.fed_by(p).is_none() && !self.nets_of(p).is_empty() {
                let heads = self.heads(&self.can_be_fed(self.nets_of(p)));
                if heads.is_empty() {
                    // It has the voltage of some electronics alone.
                    out.lines.insert(p.id);
                } else {
                    lines.push(Some(OwnLine { line: p, heads }));
                }
            }
        }
        let mut heads: BTreeMap<NetKey, Vec<usize>> = BTreeMap::new();
        for (i, own) in lines.iter().enumerate() {
            own.iter().flat_map(|own| &own.heads).for_each(|n| heads.entry(*n).or_default().push(i));
        }
        let order = self.in_order(&lines, &heads);
        let mut asked = Asked { lines, heads, reached: BTreeSet::new(), order };
        let mut coming = self.coming(&asked);
        let mut reached: BTreeMap<NetKey, Arrival> = BTreeMap::new();
        let (mut from_one, mut from_two): (BTreeSet<NetKey>, BTreeSet<NetKey>) = Default::default();
        let mut of_a_supply = |walk: &Reach| from_two.extend(walk.to.keys().filter(|n| !from_one.insert(**n)));
        for walk in &walks {
            of_a_supply(walk);
            self.came_to(walk, &mut reached, &mut asked, &mut coming);
        }
        let mut sources: Vec<OwnLine<'_>> = Vec::new();
        loop {
            let mut is_supply = false;
            let (line, from, is_late) = if let Some(OwnLine { line, heads }) = asked.reached.first().copied().and_then(|i| asked.take(i)) {
                let at: Vec<(NetKey, Arrival)> = heads.iter().filter_map(|n| Some((*n, *reached.get(n)?))).collect();
                let comes_in_elsewhere = heads.iter().any(|n| !reached.contains_key(n) && self.leads.has_way_in(*n));
                let unsure = at.iter().find(|(n, how)| !how.known && (self.leads.has_way_in(*n) || !how.along && comes_in_elsewhere));
                if let Some((n, by)) = unsure.filter(|_| can_come_in(line)).and_then(|(n, how)| Some((*n, how.by?))) {
                    out.unsure.insert(line.id, Supposed { line: line.id, taken: TakenFor::LedTo, by, at: self.entry(n).map(Where::One) });
                }
                out.lines.insert(line.id);
                out.at.extend(at.iter().map(|(n, _)| *n));
                // From where it was led to the way on is gone already.
                (line, self.nets_of(line).iter().copied().filter(|n| !reached.contains_key(n)).collect(), false)
            } else if let Some(own) = asked.order.left.first().map(|(.., i)| *i).and_then(|i| asked.take(i)) {
                let line = own.line;
                is_supply = true;
                sources.push(own);
                (line, self.nets_of(line).to_vec(), false)
            } else {
                // The supplies are known by now: a control or a safety potential has what comes from them, and is none for them.
                let could = coming.nets.iter().flat_map(|n| asked.on(*n)).min();
                let Some(OwnLine { line, heads }) = could.and_then(|i| asked.take(i)) else { break };
                out.lines.insert(line.id);
                out.at.extend(heads.iter().copied().filter(|n| coming.nets.contains(n)));
                (line, self.nets_of(line).to_vec(), true)
            };
            let walk = Reach { is_late, ..self.reach(Some(line.id), &from, line.supply.map(is_dc)) };
            if is_supply {
                of_a_supply(&walk);
            }
            self.came_to(&walk, &mut reached, &mut asked, &mut coming);
            walks.push(walk);
        }
        self.own_after_all(&sources, &walks, &mut out);
        // One that two supplies lead to is the place where they are chosen between.
        out.unsure.retain(|line, s| s.taken != TakenFor::LedTo || !self.nets.get(line).into_iter().flatten().any(|n| from_two.contains(n)));
        out
    }

    /// Takes in where `walk` came to.
    fn came_to<'l>(&'l self, walk: &Reach, reached: &mut BTreeMap<NetKey, Arrival>, asked: &mut Asked<'_>, coming: &mut Coming<'l>) {
        for (n, how) in &walk.to {
            count(Step::Lines, 1);
            let was = reached.entry(*n).or_insert(*how);
            if how.known && !was.known {
                *was = *how;
            }
            let on: Vec<usize> = asked.on(*n).collect();
            asked.reached.extend(on);
        }
        coming.nets.extend(walk.again.keys().filter(|n| asked.heads.contains_key(n)));
        for (n, visits) in walk.at.iter().filter(|(n, _)| coming.from.contains_key(n)) {
            for came in visits.iter().map(|visit| visit.came) {
                if coming.seen.insert((*n, walk.sort, came.map(|c| c.place()))) {
                    let leads = coming.from.get(n).into_iter().flatten();
                    let to = leads.filter(|lead| !lead.is_shut_after(came) && self.can_lead(lead, walk.sort)).map(|lead| lead.to);
                    coming.nets.extend(to);
                }
            }
        }
    }

    /// The leads to the control and the safety potentials that are `asked`, by where they begin.
    fn coming(&self, asked: &Asked<'_>) -> Coming<'_> {
        let is_control = |i: &usize| asked.lines.get(*i).and_then(Option::as_ref).is_some_and(|own| !can_come_in(own.line));
        let mut out = Coming::default();
        for (from, lead) in self.leads.refused().filter(|(_, lead)| !lead.known && lead.by.is_some()) {
            if asked.heads.get(&lead.to).into_iter().flatten().any(is_control) {
                out.from.entry(from).or_default().push(lead);
            }
        }
        out
    }

    /// Tells those of the `sources` that a contact could lead to from another line. Of several contacts the first of the circuit is named.
    fn own_after_all(&self, sources: &[OwnLine<'_>], walks: &[Reach], out: &mut LedTo) {
        let heads: BTreeSet<NetKey> = sources.iter().flat_map(|own| own.heads.iter().copied()).collect();
        let mut could: BTreeMap<NetKey, Vec<Could<'_>>> = BTreeMap::new();
        let meeting = self.leads.meeting();
        let is_change_over = |n: &NetKey| meeting.contains(n) && self.goes_to_something(*n);
        let refused = self.leads.refused().filter(|(from, lead)| !lead.known && heads.contains(&lead.to) && !is_change_over(from));
        for (from, lead) in refused {
            could.entry(lead.to).or_default().extend(lead.by.map(|by| Could { from, lead, by }));
        }
        let begins: BTreeSet<NetKey> = could.values().flatten().map(|could| could.from).collect();
        let mut walks_at: BTreeMap<NetKey, Vec<usize>> = BTreeMap::new();
        for (i, walk) in walks.iter().enumerate().filter(|(_, walk)| !walk.is_late) {
            walk.at.keys().filter(|n| begins.contains(n)).for_each(|n| walks_at.entry(*n).or_default().push(i));
            walk.again.keys().filter(|n| heads.contains(n)).for_each(|n| walks_at.entry(*n).or_default().push(i));
        }
        let mut again: BTreeMap<NetKey, Part> = BTreeMap::new();
        for (n, by) in walks.iter().filter(|walk| !walk.is_late).flat_map(|walk| &walk.again) {
            let least = again.entry(*n).or_insert(*by);
            *least = (*least).min(*by);
        }
        for OwnLine { line, heads } in sources {
            // By the contact, then by the walk, then by the head.
            let mut first: Option<(Part, usize, NetKey)> = None;
            for n in heads {
                let could = could.get(n).map(Vec::as_slice).unwrap_or_default();
                let mut from: BTreeSet<NetKey> = could.iter().map(|could| could.from).collect();
                from.insert(*n);
                let Some(least) = could.iter().map(|could| could.by).chain(again.get(n).copied()).min() else { continue };
                // The walks at those nets, in their order.
                let mut next: BTreeSet<(usize, NetKey, usize)> =
                    from.iter().filter_map(|from| Some((*walks_at.get(from)?.first()?, *from, 0))).collect();
                let mut last = None;
                while let Some((i, from, place)) = next.pop_first() {
                    count(Step::Lines, 1);
                    next.extend(walks_at.get(&from).and_then(|on| on.get(place + 1)).map(|i| (*i, from, place + 1)));
                    if last.replace(i) == Some(i) {
                        continue;
                    }
                    let Some(walk) = walks.get(i).filter(|walk| walk.of != Some(line.id)) else { continue };
                    let Some(by) = self.first_refused(walk, *n, could) else { continue };
                    if first.is_none_or(|(was, at, _)| (by, i) < (was, at)) {
                        first = Some((by, i, *n));
                    }
                    if by <= least {
                        break;
                    }
                }
            }
            if let Some((by, _, n)) = first {
                out.unsure.insert(line.id, Supposed { line: line.id, taken: TakenFor::ItsOwn, by, at: self.entry(n).map(Where::One) });
            }
        }
    }

    /// Whether net `n` is there for something else than the contacts that come to it: a load, an arrow, a way out, or what leads on from it.
    fn goes_to_something(&self, n: NetKey) -> bool {
        self.drawn_from.contains(&n) || self.comes_in_at(n).is_some() || self.leads.has_way_on(n)
    }

    /// The contact by which `walk` first could have come to net `n`, of those that `could` lead there.
    fn first_refused(&self, walk: &Reach, n: NetKey, could: &[Could<'_>]) -> Option<Part> {
        count(Step::Lines, could.len());
        let when = |could: &Could<'_>| {
            let visits = walk.at.get(&could.from)?.iter().filter(|visit| !could.lead.is_shut_after(visit.came));
            visits.map(|visit| visit.order).min().filter(|_| self.can_lead(could.lead, walk.sort))
        };
        // Of those from one net the one that is drawn first.
        let first = could.iter().filter_map(|could| Some((when(could)?, could.by))).min_by_key(|(order, _)| *order);
        first.map(|(_, by)| by).or_else(|| walk.again.get(&n).copied())
    }

    /// The order in which these lines, that no other supply leads to, are taken for a supply of their own. `heads` are the lines on each net.
    fn in_order(&self, lines: &[Option<OwnLine<'_>>], heads: &BTreeMap<NetKey, Vec<usize>>) -> InOrder {
        let mut out = InOrder::default();
        let all = || lines.iter().enumerate().filter_map(|(i, own)| Some((i, own.as_ref()?)));
        if lines.len() > 1 {
            // From one line to another: whether to a net that nothing else comes in at, and whether the way it is drawn.
            let mut comes: BTreeMap<(usize, usize), (bool, bool)> = BTreeMap::new();
            for (from, own) in all() {
                let dc = own.line.supply.map(is_dc);
                let on = |n: &NetKey| heads.get(n).into_iter().flatten().copied().filter(|to| *to != from).collect::<Vec<_>>();
                for n in self.reach(own.line.id.into(), self.nets_of(own.line), dc).to.keys() {
                    count(Step::Lines, 1);
                    on(n).into_iter().for_each(|to| comes.entry((from, to)).or_default().0 |= !self.leads.has_way_in(*n));
                }
                for n in self.reach_as_drawn(self.nets_of(own.line), dc).keys() {
                    on(n).into_iter().for_each(|to| _ = comes.get_mut(&(from, to)).map(|how| how.1 = true));
                }
            }
            for ((from, to), (is_bare, is_drawn)) in &comes {
                count(Step::Lines, 1);
                let is_led = match comes.get(&(*to, *from)) {
                    None => true,
                    Some((back_is_bare, back_is_drawn)) if is_bare == back_is_bare => *is_drawn && !back_is_drawn,
                    Some(_) => *is_bare,
                };
                let can_lead = lines.get(*from).and_then(Option::as_ref).is_some_and(|own| can_come_in(own.line));
                if is_led && can_lead {
                    *out.led_by.entry(*to).or_default() += 1;
                    out.leads_to.entry(*from).or_default().push(*to);
                }
            }
            for (i, own) in all() {
                let place = own.heads.iter().map(|n| self.place(*n)).min().unwrap_or((usize::MAX, 0, 0));
                out.rank.insert(i, (own.line.supply.is_none(), !own.heads.iter().any(|n| self.leads.has_way_in(*n)), place));
            }
        }
        out.left = all().filter(|(_, own)| can_come_in(own.line)).map(|(i, _)| out.key(i)).collect();
        out
    }

    /// Whether a line of this sort can go through `lead`, by what is known of the net there: DC makes no AC, plus no minus, and a line no way back.
    fn can_lead(&self, lead: &Lead, sort: Sort) -> bool {
        let on = self.on(lead.to);
        let other_side = on.and_then(is_plus).zip(sort.plus).is_some_and(|(to, from)| to != from);
        let other_sort = on.and_then(|p| p.supply).zip(sort.dc).is_some_and(|(s, dc)| is_dc(s) != dc);
        on.is_none_or(is_line) && !other_sort && !other_side
    }

    fn sort_of(&self, from: &[NetKey], dc: Option<bool>) -> Sort {
        Sort { dc, plus: from.iter().find_map(|n| self.on(*n).and_then(is_plus)) }
    }

    /// The nets that what is drawn leads to from the nets `from` of line `of`, that has DC or AC when that is known.
    fn reach(&self, of: Option<PotentialId>, from: &[NetKey], dc: Option<bool>) -> Reach {
        let sort = self.sort_of(from, dc);
        let mut at: BTreeMap<NetKey, Vec<Visit>> = BTreeMap::new();
        let mut lines = LinesGone::new();
        let mut order = 0;
        let more = |n: NetKey, came: Option<Closed>| {
            order += 1;
            at.entry(n).or_default().push(Visit { order, came });
            self.past_unknown(n, dc, &mut lines)
        };
        let to = self.leads.walk_by(from.iter().copied(), |lead| self.can_lead(lead, sort), more);
        let mut again: BTreeMap<NetKey, Part> = BTreeMap::new();
        for a in from.iter().chain(to.keys()) {
            // A name that is drawn again behind a device nothing is known of is taken for a supply there.
            for (nets, part) in self.unknown_on(*a) {
                let is_again = |b: &&NetKey| self.on(**b).and_then(|p| p.supply).is_some_and(is_dc) && self.is_drawn_again(**b);
                nets.iter().filter(|b| **b != *a && dc == Some(true)).filter(is_again).for_each(|b| _ = again.entry(*b).or_insert(part));
            }
        }
        Reach { of, sort, to, at, again, is_late: false }
    }

    /// The same by the ways as they are drawn alone.
    fn reach_as_drawn(&self, from: &[NetKey], dc: Option<bool>) -> BTreeMap<NetKey, Arrival> {
        let sort = self.sort_of(from, dc);
        let mut lines = LinesGone::new();
        self.leads.walk_by(from.iter().copied(), |lead| lead.along && self.can_lead(lead, sort), |n, _| self.past_unknown(n, dc, &mut lines))
    }

    /// The devices nothing is known of on net `n`, with their nets.
    fn unknown_on(&self, n: NetKey) -> impl Iterator<Item = (&BTreeSet<NetKey>, Part)> {
        let on = self.unknown_at.get(&n).into_iter().flatten();
        on.filter_map(|i| {
            count(Step::Leads, 1);
            Some((self.unknown.get(*i)?, *self.unknown_parts.get(*i)?))
        })
    }

    /// Where devices nothing is known of lead from net `a`, and the other nets of a line that is typed as fed by what leads here. `gone` are the
    /// lines of which these were said already.
    fn past_unknown(&self, a: NetKey, dc: Option<bool>, gone: &mut LinesGone) -> More {
        let mut out = More::default();
        for (nets, part) in self.unknown_on(a) {
            let can_be = |b: &NetKey| match (dc, self.on(*b).and_then(|p| p.supply).map(is_dc)) {
                (Some(true), Some(false)) => false,
                (_, Some(true)) => !self.is_drawn_again(*b) || dc != Some(true),
                (_, Some(false) | None) => self.comes_in_at(*b).is_none(),
            };
            let how = Arrival { by: Some(part), known: false, along: true };
            out.one_by_one.extend(nets.iter().filter(|b| **b != a && can_be(b)).map(|b| (*b, how)));
        }
        if let Some(p) = self.on(a).filter(|p| is_line(p) && self.fed_by(p).is_some()) {
            let how = Arrival { by: None, known: true, along: true };
            match gone.entry(p.id) {
                Entry::Vacant(first) => {
                    first.insert(Some(a));
                    out.together.extend(self.nets_of(p).iter().filter(|b| **b != a).map(|b| (*b, how)));
                }
                // From another net of it the first is come to as well.
                Entry::Occupied(mut first) => {
                    if let Some(b) = first.get().filter(|b| *b != a) {
                        out.together.push((b, how));
                        first.insert(None);
                    }
                }
            }
        }
        out
    }
}

/// The lines whose nets a walk was sent to, each with the net it was sent from, until that was come to as well.
type LinesGone = BTreeMap<PotentialId, Option<NetKey>>;
