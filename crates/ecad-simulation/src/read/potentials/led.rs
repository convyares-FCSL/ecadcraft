//! Which lines something drawn leads to, and which are a supply of their own.
//!
//! # Semantics
//! - What a supply makes, the incoming supply and a line typed as fed by where it comes in are sure. What they lead to ([`Leads`]) is led to.
//! - Of the lines left, one is a supply of its own when no other leads to it more surely than it leads to that: to a net where nothing else
//!   comes in before one where something does, and the way round a contact is drawn before the other. Only of those that are alike is
//!   the one drawn first taken. What it leads to is led to, and so on.
//! - A control or a safety potential is never a supply of its own. When all others are told apart, one that a contact could lead to and was
//!   not taken to is led to by that contact. One that nothing at all leads to is left, and leads to nothing.
//! - What leads on from a line that is led to begins at every other place its name is drawn again.
//!
//! [`Leads`]: super::super::leads::Leads

use super::*;

/// What leads to the lines of a drawing.
#[derive(Default)]
pub(super) struct LedTo {
    pub(super) lines: BTreeSet<PotentialId>,
    pub(super) at: BTreeSet<NetKey>,
    pub(super) unsure: BTreeMap<PotentialId, Supposed>,
}

/// Where a line leads to.
struct Reach {
    to: BTreeMap<NetKey, Arrival>,
    /// The nets a contact could lead to and was not taken to, with its device.
    refused: BTreeMap<NetKey, Part>,
}

/// Of each line, the nets a contact could lead to and was not taken to.
type Refused = Vec<(Option<PotentialId>, BTreeMap<NetKey, Part>)>;

/// Which of several lines are a supply of their own before others.
#[derive(Default)]
struct InOrder {
    /// The lines that others lead to more surely than they to those.
    led_by: BTreeMap<PotentialId, BTreeSet<PotentialId>>,
    /// The least is the first: one with a supply typed, one with a way in, the one drawn first.
    rank: BTreeMap<PotentialId, (bool, bool, Place)>,
}

impl InOrder {
    /// The place of the first of those that are `left`.
    fn next(&self, left: &[OwnLine<'_>]) -> Option<usize> {
        let leads = |other: &OwnLine<'_>, by: &BTreeSet<PotentialId>| can_come_in(other.line) && by.contains(&other.line.id);
        let is_led = |own: &OwnLine<'_>| self.led_by.get(&own.line.id).is_some_and(|by| left.iter().any(|other| leads(other, by)));
        let first =
            left.iter().enumerate().filter(|(_, own)| can_come_in(own.line)).min_by_key(|(_, own)| (is_led(own), self.rank.get(&own.line.id)))?;
        Some(first.0)
    }
}

/// A line with a supply of its own, or none, of which it is not known yet whether something leads to it.
struct OwnLine<'p> {
    line: &'p PotentialDef,
    /// Its nets that no other of them leads to.
    heads: Vec<NetKey>,
}

impl Potentials<'_, '_> {
    /// The lines that something drawn leads to, and the nets of them where it does. `makes_dc`: whether a supply makes DC on a net.
    pub(super) fn led_to(&self, makes_dc: &BTreeMap<NetKey, bool>) -> LedTo {
        let mut out = LedTo::default();
        let mut reached: BTreeMap<NetKey, Arrival> = BTreeMap::new();
        let mut refused: Refused = Vec::new();
        let go = |of: Option<PotentialId>, reach: Reach, reached: &mut BTreeMap<NetKey, Arrival>, refused: &mut Refused| {
            for (n, how) in reach.to {
                let was = reached.entry(n).or_insert(how);
                if how.known && !was.known {
                    *was = how;
                }
            }
            refused.push((of, reach.refused));
        };
        for n in self.made.iter().filter(|n| self.on(**n).is_none()) {
            go(None, self.reach(&[*n], makes_dc.get(n).copied(), false), &mut reached, &mut refused);
        }
        let is_made = |p: &PotentialDef| self.nets_of(p).iter().any(|n| self.made.contains(n));
        let is_sure = |p: &PotentialDef| is_made(p) || can_come_in(p) && (p.follows_incoming || self.comes_in_by(p));
        for p in self.table().iter().filter(|p| is_line(p) && is_sure(p)) {
            let dc = self.nets_of(p).iter().find_map(|n| makes_dc.get(n).copied());
            go(Some(p.id), self.reach(self.nets_of(p), dc.or(p.supply.map(is_dc)), false), &mut reached, &mut refused);
        }
        let mut left: Vec<OwnLine<'_>> = Vec::new();
        for line in self.table().iter().filter(|p| is_line(p) && !is_sure(p) && self.fed_by(p).is_none() && !self.nets_of(p).is_empty()) {
            let heads = self.heads(&self.can_be_fed(self.nets_of(line)));
            if heads.is_empty() {
                // It has the voltage of some electronics alone.
                out.lines.insert(line.id);
            } else {
                left.push(OwnLine { line, heads });
            }
        }
        let first = self.in_order(&left);
        let mut sources: Vec<OwnLine<'_>> = Vec::new();
        while !left.is_empty() {
            if let Some(i) = left.iter().position(|own| own.heads.iter().any(|n| reached.contains_key(n))) {
                let OwnLine { line, heads } = left.remove(i);
                let at: Vec<(NetKey, Arrival)> = heads.iter().filter_map(|n| Some((*n, *reached.get(n)?))).collect();
                let comes_in_elsewhere = heads.iter().any(|n| !reached.contains_key(n) && self.leads.has_way_in(*n));
                let unsure = at.iter().find(|(n, how)| !how.known && (self.leads.has_way_in(*n) || !how.along && comes_in_elsewhere));
                if let Some((n, by)) = unsure.filter(|_| can_come_in(line)).and_then(|(n, how)| Some((*n, how.by?))) {
                    out.unsure.insert(line.id, Supposed { line: line.id, taken: TakenFor::LedTo, by, at: self.entry(n) });
                }
                out.lines.insert(line.id);
                out.at.extend(at.iter().map(|(n, _)| *n));
                // From where it was led to the way on is gone already.
                let others: Vec<NetKey> = self.nets_of(line).iter().copied().filter(|n| !reached.contains_key(n)).collect();
                go(Some(line.id), self.reach(&others, line.supply.map(is_dc), false), &mut reached, &mut refused);
                continue;
            }
            let Some(i) = first.next(&left) else {
                let could = |n: &NetKey| refused.iter().any(|(_, refused)| refused.contains_key(n));
                let Some(i) = left.iter().position(|own| own.heads.iter().any(could)) else { break };
                let OwnLine { line, heads } = left.remove(i);
                out.lines.insert(line.id);
                out.at.extend(heads.iter().copied().filter(could));
                // The supplies are known by now: it has what comes from them, and is none for them.
                let is_source = |n: &NetKey| self.on(*n).is_some_and(|p| sources.iter().any(|own| own.line.id == p.id));
                let mut reach = self.reach(self.nets_of(line), line.supply.map(is_dc), false);
                reach.refused.retain(|n, _| !is_source(n));
                go(Some(line.id), reach, &mut reached, &mut refused);
                continue;
            };
            let own = left.remove(i);
            go(Some(own.line.id), self.reach(self.nets_of(own.line), own.line.supply.map(is_dc), false), &mut reached, &mut refused);
            sources.push(own);
        }
        for OwnLine { line, heads } in &sources {
            let others = refused.iter().filter(|(of, _)| *of != Some(line.id)).map(|(_, refused)| refused);
            let could = others.flat_map(|refused| heads.iter().filter_map(|n| Some((*n, *refused.get(n)?)))).min_by_key(|(_, by)| *by);
            if let Some((n, by)) = could {
                out.unsure.insert(line.id, Supposed { line: line.id, taken: TakenFor::ItsOwn, by, at: self.entry(n) });
            }
        }
        out
    }

    /// The order in which these lines, that no other supply leads to, are taken for a supply of their own.
    fn in_order(&self, lines: &[OwnLine<'_>]) -> InOrder {
        if lines.len() < 2 {
            return InOrder::default();
        }
        let reach = |own: &OwnLine<'_>, strict: bool| self.reach(self.nets_of(own.line), own.line.supply.map(is_dc), strict).to;
        let both: Vec<[BTreeMap<NetKey, Arrival>; 2]> = lines.iter().map(|own| [reach(own, false), reach(own, true)]).collect();
        let mut out = InOrder::default();
        for (to, own) in lines.iter().enumerate() {
            let comes = |from: usize, to: usize, strict: usize| lines[to].heads.iter().any(|n| both[from][strict].contains_key(n));
            // To a net that nothing else comes in at.
            let is_bare = |from: usize, to: usize| lines[to].heads.iter().any(|n| both[from][0].contains_key(n) && !self.leads.has_way_in(*n));
            for from in (0..lines.len()).filter(|from| *from != to && comes(*from, to, 0)) {
                let is_led = match (is_bare(from, to), is_bare(to, from)) {
                    _ if !comes(to, from, 0) => true,
                    (true, false) => true,
                    (false, true) => false,
                    (true, true) | (false, false) => comes(from, to, 1) && !comes(to, from, 1),
                };
                if is_led {
                    out.led_by.entry(own.line.id).or_default().insert(lines[from].line.id);
                }
            }
            let place = own.heads.iter().map(|n| self.place(*n)).min().unwrap_or((usize::MAX, 0, 0));
            out.rank.insert(own.line.id, (own.line.supply.is_none(), !own.heads.iter().any(|n| self.leads.has_way_in(*n)), place));
        }
        out
    }

    /// The nets that what is drawn leads to from the nets `from` of one line, that has DC or AC when that is known. `strict`: only the way
    /// round it is drawn.
    fn reach(&self, from: &[NetKey], dc: Option<bool>, strict: bool) -> Reach {
        let mut refused: BTreeMap<NetKey, Part> = BTreeMap::new();
        let plus = from.iter().find_map(|n| self.on(*n).and_then(is_plus));
        let may = |lead: &Lead| {
            let on = self.on(lead.to);
            let other_side = on.and_then(is_plus).zip(plus).is_some_and(|(to, from)| to != from);
            let other_sort = on.and_then(|p| p.supply).zip(dc).is_some_and(|(s, dc)| is_dc(s) != dc);
            if on.is_some_and(|p| !is_line(p)) || other_sort || other_side {
                return false;
            }
            let goes_on = if strict { lead.along } else { self.leads.goes_on(lead) };
            if let (false, false, Some(by)) = (goes_on, lead.known, lead.by) {
                refused.entry(lead.to).or_insert(by);
            }
            goes_on
        };
        let to = self.leads.walk(from.iter().copied(), may, |a| self.past_unknown(a, dc));
        for a in from.iter().chain(to.keys()) {
            // A name that is drawn again behind a device nothing is known of is taken for a supply there.
            for (nets, part) in self.unknown_on(*a) {
                let is_again = |b: &&NetKey| self.on(**b).and_then(|p| p.supply).is_some_and(is_dc) && self.is_drawn_again(**b);
                nets.iter().filter(|b| **b != *a && dc == Some(true)).filter(is_again).for_each(|b| _ = refused.entry(*b).or_insert(part));
            }
        }
        Reach { to, refused }
    }

    /// The devices nothing is known of on net `n`, with their nets.
    fn unknown_on(&self, n: NetKey) -> impl Iterator<Item = (&BTreeSet<NetKey>, Part)> {
        self.unknown.iter().zip(self.unknown_parts.iter().copied()).filter(move |(nets, _)| nets.contains(&n))
    }

    /// Where devices nothing is known of lead from net `a`, and the other nets of a line that is typed as fed by what leads here.
    fn past_unknown(&self, a: NetKey, dc: Option<bool>) -> Vec<(NetKey, Arrival)> {
        let mut out: Vec<(NetKey, Arrival)> = Vec::new();
        for (nets, part) in self.unknown_on(a) {
            let can_be = |b: &NetKey| match (dc, self.on(*b).and_then(|p| p.supply).map(is_dc)) {
                (Some(true), Some(false)) => false,
                (_, Some(true)) => !self.is_drawn_again(*b) || dc != Some(true),
                (_, Some(false) | None) => self.comes_in_at(*b).is_none(),
            };
            let how = Arrival { by: Some(part), known: false, along: true };
            out.extend(nets.iter().filter(|b| **b != a && can_be(b)).map(|b| (*b, how)));
        }
        if let Some(p) = self.on(a).filter(|p| is_line(p) && self.fed_by(p).is_some()) {
            let how = Arrival { by: None, known: true, along: true };
            out.extend(self.nets_of(p).iter().filter(|b| **b != a).map(|b| (*b, how)));
        }
        out
    }
}
