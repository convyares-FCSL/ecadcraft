//! Where the ways of a drawing lead from each net, and which way round they are drawn.
//!
//! # Semantics
//! - **A lead** goes from one net to another through something that opens: a breaker, a contact, a device nothing is known of. A breaker, an
//!   isolator and an output of electronics are **known**: their first side is the one that is fed.
//! - **A contact does not say which of its sides is fed.** It is drawn from its first point to its second, as a rule from what feeds it to
//!   what it switches: that way round it leads on, whatever comes. The other way round it leads only to a net that has no way in of its
//!   own ([`Leads::has_way_in`]), for what comes in there by an arrow, a terminal, a plug or a supply feeds from its own side.
//!   A change-over can choose between two that feed its common or give its common to one of two, so it is drawn both ways round.
//! - **Two ways that are never closed together,** the two sides of a change-over or an open and a closed contact of one device, do not lead on
//!   from one to the other: nothing ever comes through both.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::NetKey;

use super::super::model::{Moves, Part};

/// One way from a net to another.
#[derive(Debug, Clone, Copy)]
pub(super) struct Lead {
    pub(super) to: NetKey,
    /// What it goes through; none for what is joined inside a slot of a PLC.
    pub(super) by: Option<Part>,
    /// It is drawn this way round.
    pub(super) along: bool,
    /// It is known that this side is fed.
    pub(super) known: bool,
    way: Option<Closed>,
    /// Another way of the same device, never closed together with this one, goes on from where it leads to.
    is_tight: bool,
}

/// A way and when it is closed.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Closed {
    part: Part,
    way: usize,
    at_rest: bool,
    moves: Moves,
}

impl Closed {
    fn is_never_with(&self, other: &Closed) -> bool {
        self.part == other.part
            && match (self.moves, other.moves) {
                (Moves::InPositions(own), Moves::InPositions(others)) => !own.meets(others),
                (Moves::Never, Moves::Never) => false,
                (own, others) => own == others && self.at_rest != other.at_rest,
            }
    }
}

/// How something comes to a net.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Arrival {
    pub(super) by: Option<Part>,
    /// As [`Lead::known`].
    pub(super) known: bool,
    /// As [`Lead::along`].
    pub(super) along: bool,
}

/// All leads of a drawing.
#[derive(Default)]
pub(super) struct Leads {
    from: BTreeMap<NetKey, Vec<Lead>>,
    ways_in: BTreeSet<NetKey>,
}

/// A way of a device, as it leads.
pub(super) struct Drawn {
    pub(super) part: Part,
    pub(super) way: usize,
    pub(super) at_rest: bool,
    pub(super) moves: Moves,
    /// It is one side of a change-over.
    pub(super) is_over: bool,
    pub(super) known: bool,
    /// Nothing ever comes back through it.
    pub(super) one_way: bool,
}

impl Leads {
    fn push(&mut self, from: Option<NetKey>, lead: Option<Lead>) {
        if let (Some(from), Some(lead)) = (from, lead)
            && from != lead.to
        {
            self.from.entry(from).or_default().push(lead);
        }
    }

    /// The way `drawn` between the nets `from` and `to`, as it is drawn.
    pub(super) fn add(&mut self, [from, to]: [Option<NetKey>; 2], drawn: &Drawn) {
        let Drawn { part, way, at_rest, moves, is_over, known, one_way } = *drawn;
        let way = Some(Closed { part, way, at_rest, moves });
        let lead = |to: NetKey, along: bool| Lead { to, by: Some(part), along, known, way, is_tight: false };
        self.push(from, to.map(|to| lead(to, true)));
        if !one_way {
            self.push(to, from.map(|from| lead(from, is_over)));
        }
    }

    /// What leads from one net to another and says nothing more: `by` what, and whether that side is `known` to be fed.
    pub(super) fn add_one(&mut self, from: Option<NetKey>, to: Option<NetKey>, by: Option<Part>, known: bool) {
        self.push(from, to.map(|to| Lead { to, by, along: true, known, way: None, is_tight: false }));
    }

    /// All ways are there: `ways_in` are the nets that something comes in at from elsewhere.
    pub(super) fn done(&mut self, ways_in: BTreeSet<NetKey>) {
        self.ways_in = ways_in;
        let is_tight = |lead: &Lead| {
            let on = self.from.get(&lead.to).into_iter().flatten();
            lead.way.is_some_and(|own| on.filter_map(|next| next.way).any(|other| own.is_never_with(&other)))
        };
        let tight: Vec<Vec<bool>> = self.from.values().map(|leads| leads.iter().map(is_tight).collect()).collect();
        for (leads, tight) in self.from.values_mut().zip(tight) {
            leads.iter_mut().zip(tight).for_each(|(lead, is)| lead.is_tight = is);
        }
    }

    /// Whether something comes into net `n` from elsewhere: a supply, or what the drawing draws there.
    pub(super) fn has_way_in(&self, n: NetKey) -> bool {
        self.ways_in.contains(&n)
    }

    /// Every net that anything leads to from `n`, whichever way round.
    pub(super) fn beside(&self, n: NetKey) -> impl Iterator<Item = NetKey> + '_ {
        self.from.get(&n).into_iter().flatten().map(|lead| lead.to)
    }

    /// Whether `lead` goes on: the way it is drawn, or to where nothing else comes in.
    pub(super) fn goes_on(&self, lead: &Lead) -> bool {
        lead.along || !self.has_way_in(lead.to)
    }

    /// Walks from the nets `from`, by each lead that `may` be gone, and by what `more` leads to from a net. Those it comes to, without
    /// those it began at.
    pub(super) fn walk(
        &self, from: impl IntoIterator<Item = NetKey>, mut may: impl FnMut(&Lead) -> bool, more: impl Fn(NetKey) -> Vec<(NetKey, Arrival)>,
    ) -> BTreeMap<NetKey, Arrival> {
        let starts: BTreeSet<NetKey> = from.into_iter().collect();
        let mut out: BTreeMap<NetKey, Arrival> = BTreeMap::new();
        // How it came to a net counts only where that shuts a way on.
        let mut seen: BTreeSet<(NetKey, Option<(Part, usize)>)> = BTreeSet::new();
        let mut open: Vec<(NetKey, Option<Closed>)> = starts.iter().map(|n| (*n, None)).collect();
        let mut arrive = |to: NetKey, how: Arrival| {
            let is_new = !starts.contains(&to);
            if is_new {
                let was = out.entry(to).or_insert(how);
                if how.known && !was.known {
                    *was = how;
                }
            }
            is_new
        };
        while let Some((at, came)) = open.pop() {
            if seen.contains(&(at, None)) || !seen.insert((at, came.map(|c| (c.part, c.way)))) {
                continue;
            }
            for lead in self.from.get(&at).into_iter().flatten() {
                let is_shut = came.zip(lead.way).is_some_and(|(came, next)| came.is_never_with(&next));
                if !is_shut && may(lead) && arrive(lead.to, Arrival { by: lead.by, known: lead.known, along: lead.along }) {
                    open.push((lead.to, lead.way.filter(|_| lead.is_tight)));
                }
            }
            for (to, how) in more(at) {
                if arrive(to, how) {
                    open.push((to, None));
                }
            }
        }
        out
    }
}
