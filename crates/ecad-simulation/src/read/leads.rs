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
use super::steps::{Step, count};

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
pub(super) struct Closed {
    part: Part,
    way: usize,
    at_rest: bool,
    moves: Moves,
}

impl Lead {
    /// Whether nothing comes through it that came through `came`.
    pub(super) fn is_shut_after(&self, came: Option<Closed>) -> bool {
        came.zip(self.way).is_some_and(|(came, next)| came.is_never_with(&next))
    }
}

impl Closed {
    /// The way itself, whatever its state.
    pub(super) fn place(&self) -> (Part, usize) {
        (self.part, self.way)
    }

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

/// Where a walk goes on to from a net beside its leads.
#[derive(Default)]
pub(super) struct More {
    /// After what the leads of the net come to.
    pub(super) one_by_one: Vec<(NetKey, Arrival)>,
    /// All of these before anything they lead to: the other nets of one line.
    pub(super) together: Vec<(NetKey, Arrival)>,
}

/// All leads of a drawing.
#[derive(Default)]
pub(super) struct Leads {
    from: BTreeMap<NetKey, Vec<Lead>>,
    /// Those of a net that do not go on ([`Leads::goes_on`]). A net that many contacts come to has as many of them, and a walk leaves them alone.
    refused: BTreeMap<NetKey, Vec<Lead>>,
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
        // The ways of each device on a net.
        let mut on: BTreeMap<(NetKey, Part), Vec<Closed>> = BTreeMap::new();
        for (net, way) in self.from.iter().flat_map(|(net, leads)| leads.iter().filter_map(|lead| Some((*net, lead.way?)))) {
            on.entry((net, way.part)).or_default().push(way);
        }
        let is_tight =
            |lead: &Lead| lead.way.is_some_and(|own| on.get(&(lead.to, own.part)).into_iter().flatten().any(|other| own.is_never_with(other)));
        let tight: Vec<Vec<bool>> = self.from.values().map(|leads| leads.iter().map(is_tight).collect()).collect();
        for (leads, tight) in self.from.values_mut().zip(tight) {
            leads.iter_mut().zip(tight).for_each(|(lead, is)| lead.is_tight = is);
        }
        for (net, leads) in std::mem::take(&mut self.from) {
            let (go, refused): (Vec<Lead>, Vec<Lead>) = leads.into_iter().partition(|lead| self.goes_on(lead));
            self.from.insert(net, go);
            if !refused.is_empty() {
                self.refused.insert(net, refused);
            }
        }
    }

    /// The leads that do not go on, with the net each begins at, in the order they were drawn in.
    pub(super) fn refused(&self) -> impl Iterator<Item = (NetKey, &Lead)> {
        self.refused.iter().flat_map(|(net, leads)| leads.iter().map(move |lead| (*net, lead)))
    }

    /// Whether something comes into net `n` from elsewhere: a supply, or what the drawing draws there.
    pub(super) fn has_way_in(&self, n: NetKey) -> bool {
        self.ways_in.contains(&n)
    }

    /// Every net that anything leads to from `n`, whichever way round.
    pub(super) fn beside(&self, n: NetKey) -> impl Iterator<Item = NetKey> + '_ {
        self.from.get(&n).into_iter().chain(self.refused.get(&n)).flatten().map(|lead| lead.to)
    }

    /// The nets `to`, and all that lead to one of them by what goes on.
    pub(super) fn leading_to(&self, to: BTreeSet<NetKey>) -> BTreeSet<NetKey> {
        let mut back: BTreeMap<NetKey, Vec<NetKey>> = BTreeMap::new();
        for (from, lead) in self.from.iter().flat_map(|(from, leads)| leads.iter().map(move |lead| (*from, lead))) {
            count(Step::Leads, 1);
            back.entry(lead.to).or_default().push(from);
        }
        let mut open: Vec<NetKey> = to.iter().copied().collect();
        let mut out = to;
        while let Some(n) = open.pop() {
            for from in back.get(&n).into_iter().flatten() {
                count(Step::Leads, 1);
                if out.insert(*from) {
                    open.push(*from);
                }
            }
        }
        out
    }

    /// The nets that contacts lead to from two sides, each as it is drawn.
    pub(super) fn meeting(&self) -> BTreeSet<NetKey> {
        let mut by: BTreeMap<NetKey, BTreeSet<(Part, usize)>> = BTreeMap::new();
        for lead in self.from.values().flatten().filter(|lead| lead.along && !lead.known) {
            count(Step::Leads, 1);
            by.entry(lead.to).or_default().extend(lead.way.map(|way| way.place()));
        }
        by.into_iter().filter(|(_, ways)| ways.len() > 1).map(|(n, _)| n).collect()
    }

    /// Whether anything leads on from net `n` as it is drawn.
    pub(super) fn has_way_on(&self, n: NetKey) -> bool {
        self.from.get(&n).into_iter().flatten().any(|lead| lead.along)
    }

    /// Whether `lead` goes on: the way it is drawn, or to where nothing else comes in.
    fn goes_on(&self, lead: &Lead) -> bool {
        lead.along || !self.has_way_in(lead.to)
    }

    /// Walks from the nets `from`, by all that goes on.
    pub(super) fn walk(&self, from: impl IntoIterator<Item = NetKey>) -> BTreeMap<NetKey, Arrival> {
        self.walk_by(from, |_| true, |_, _| More::default())
    }

    /// Walks from the nets `from`, by each lead that goes on and `may` be gone, and by what `more` leads to from a net, which has how it was come
    /// to too. Those it comes to, without those it began at.
    pub(super) fn walk_by(
        &self, from: impl IntoIterator<Item = NetKey>, may: impl Fn(&Lead) -> bool, mut more: impl FnMut(NetKey, Option<Closed>) -> More,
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
        let mut together: Vec<(NetKey, Option<Closed>)> = Vec::new();
        while let Some((at, came)) = together.pop().or_else(|| open.pop()) {
            count(Step::Leads, 1);
            if seen.contains(&(at, None)) || !seen.insert((at, came.map(|c| c.place()))) {
                continue;
            }
            for lead in self.from.get(&at).into_iter().flatten() {
                count(Step::Leads, 1);
                if !lead.is_shut_after(came) && may(lead) && arrive(lead.to, Arrival { by: lead.by, known: lead.known, along: lead.along }) {
                    open.push((lead.to, lead.way.filter(|_| lead.is_tight)));
                }
            }
            let more = more(at, came);
            for (to, how) in more.one_by_one {
                count(Step::Leads, 1);
                if arrive(to, how) {
                    open.push((to, None));
                }
            }
            for (to, how) in more.together {
                count(Step::Leads, 1);
                if arrive(to, how) {
                    together.push((to, None));
                }
            }
        }
        out
    }
}
