//! The current of loads and sources added up as they are gathered: what one wire leads to is all that the next wire leads to
//! and what branches off between them, so its sum goes on from the other's.
//!
//! # Semantics
//! - Each load counts once, however many ways lead to it. A source under this one that current passes through (a breaker) gives
//!   what the poles that are fed here do, and is worked out again when another of its poles is reached.
//! - A breaker with a load past it that another source feeds too ([`super::load`]) gives its loads one by one, so that such a
//!   load is still counted once.
//! - A diversity group is one for the loads straight under one source.
//! - Of two sums put together the smaller goes into the larger ([`Gathered::with`]): a load is moved no more often than the
//!   sum it is in can double. Currents are added as whole picoamperes, so the order they come in changes nothing.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

use ecad_model::objects::power::OnAtOnce;
use ecad_model::{ConnectionPointId, DeviceId, NetKey};

use super::budget::{Budget, LoadCurrent};
use super::load::{Feeds, Flows, Past, add};
use super::load_tree::{self, SourceKey};
use super::ways::Reached;

/// A current in whole picoamperes.
type Pico = i128;

fn pico(amps: f64) -> Pico {
    (amps * 1e12).round() as Pico
}

fn amps(of: Pico) -> f64 {
    of as f64 / 1e12
}

/// A diversity group straight under one source.
struct Group {
    on: Option<OnAtOnce>,
    all: Pico,
    /// Of a group that counts so many of its loads, the largest.
    largest: BinaryHeap<Reverse<Pico>>,
    counted: Pico,
}

impl Group {
    /// With a load of `more`; what the group counts more by it.
    fn add(&mut self, more: Pico) -> Pico {
        let before = self.counted;
        self.all += more;
        match self.on {
            Some(OnAtOnce::Count(k)) => {
                self.largest.push(Reverse(more));
                self.counted += more;
                if self.largest.len() > k as usize
                    && let Some(Reverse(least)) = self.largest.pop()
                {
                    self.counted -= least;
                }
            }
            Some(OnAtOnce::Factor(f)) => self.counted = (self.all as f64 * f.0 / 100.0).round() as Pico,
            None => self.counted = self.all,
        }
        self.counted - before
    }
}

/// A source under the one that is added up.
#[derive(Clone, Default)]
struct Under {
    /// The points of it that were reached.
    at: BTreeSet<ConnectionPointId>,
    /// The nets it feeds through their poles.
    nets: BTreeSet<NetKey>,
    /// What it gives; none when its loads are counted here one by one.
    gives: Option<Past>,
}

/// What a sum has straight under its source.
#[derive(Clone, Copy, PartialEq, Default)]
enum Straight<'a> {
    #[default]
    Nothing,
    Load(DeviceId),
    Source(&'a SourceKey),
    Several,
}

/// Loads and sources, and what they draw together.
#[derive(Default)]
pub(super) struct Gathered<'a, 'b> {
    /// Each load with the source it is straight under; none for the one that is added up.
    loads: BTreeMap<DeviceId, (Option<&'a SourceKey>, &'b LoadCurrent)>,
    sources: BTreeMap<&'a SourceKey, Under>,
    /// By the source, the two lines it is between where only those loads are added up, and its name.
    groups: BTreeMap<(Option<&'a SourceKey>, Option<[String; 2]>, String), Group>,
    amps: Pico,
    across: BTreeMap<[String; 2], Pico>,
    /// The largest single start, and all of them.
    start: Pico,
    starts: Pico,
    partial: bool,
    supplies: Vec<Option<super::supply::Given>>,
    straight: Straight<'a>,
    further: bool,
    elsewhere: bool,
}

impl<'a, 'b> Gathered<'a, 'b> {
    /// Add `reached`, of what the walk of `sums` leads to.
    pub(super) fn add(&mut self, flows: &mut Flows<'a>, budget: &'b Budget, sums: Feeds<'b>, reached: &Reached<'a>) {
        self.partial |= reached.left_out;
        self.further |= reached.further;
        self.elsewhere |= reached.elsewhere;
        for d in &reached.loads {
            self.go_straight(Straight::Load(*d));
            if let Some(l) = sums.load(*d) {
                self.load(flows, None, l);
            }
        }
        for (k, at) in &reached.branches {
            self.go_straight(Straight::Source(k));
            self.source(flows, budget, sums, k, at);
        }
    }

    fn go_straight(&mut self, to: Straight<'a>) {
        self.straight = match (self.straight, to) {
            (x, Straight::Nothing) | (Straight::Nothing, x) => x,
            (x, y) if x == y => x,
            _ => Straight::Several,
        };
    }

    /// Count load `l`, straight under source `of`, if it is not there yet.
    fn load(&mut self, flows: &mut Flows<'a>, of: Option<&'a SourceKey>, l: &'b LoadCurrent) {
        flows.steps += 1;
        if self.loads.contains_key(&l.device) {
            return;
        }
        self.loads.insert(l.device, (of, l));
        let given = flows.connected_to(l.device);
        let pair = given.as_ref().and_then(|g| g.between.clone());
        add(&mut self.supplies, given);
        self.partial |= l.from.is_missing();
        self.starts_by(l.inrush - l.amps);
        self.amps += self.draws(flows, (of, None), l);
        if let Some(pair) = pair {
            let more = self.draws(flows, (of, Some(pair.clone())), l);
            *self.across.entry(pair).or_default() += more;
        }
    }

    /// What load `l` adds to the loads `of`, by its diversity group.
    fn draws(&mut self, flows: &Flows<'a>, of: (Option<&'a SourceKey>, Option<[String; 2]>), l: &LoadCurrent) -> Pico {
        let more = pico(l.amps);
        let Some(name) = l.group.as_deref().filter(|_| flows.opts.diversity) else { return more };
        // One group whatever the case it is typed in.
        let group = flows.doc.settings().power.group(name);
        let name = group.map_or(name.trim(), |g| g.name.as_str()).to_lowercase();
        let new = || Group { on: group.map(|g| g.on), all: 0, largest: BinaryHeap::new(), counted: 0 };
        self.groups.entry((of.0, of.1, name)).or_insert_with(new).add(more)
    }

    fn starts_by(&mut self, step: f64) {
        self.start = self.start.max(pico(step));
        self.starts += pico(step).max(0);
    }

    /// Add source `k`, one of `sums`, reached at its points `at`.
    fn source(&mut self, flows: &mut Flows<'a>, budget: &'b Budget, sums: Feeds<'b>, k: &'a SourceKey, at: &BTreeSet<ConnectionPointId>) {
        flows.steps += 1;
        let Some(d) = sums.branch(k) else {
            // It feeds this one back, so its draw is left out.
            self.partial = true;
            return;
        };
        let Some((ty, _)) = flows.tree.sources.get(k) else { return };
        if ty.passes_through() {
            self.fed_at(flows, budget, k, at);
        } else if !self.sources.contains_key(k) {
            let given = flows.connected_to(k.device);
            let gives = Past {
                amps: d.amps,
                inrush: d.inrush,
                across: given.as_ref().and_then(|g| g.between.clone()).map(|pair| (pair, d.amps)).into_iter().collect(),
                partial: d.from.is_missing() || budget.sources.get(k).is_some_and(|s| s.partial),
                supplies: vec![given],
            };
            self.count(&gives, 1);
            self.sources.insert(k, Under { gives: Some(gives), ..Under::default() });
        }
    }

    /// Source `k`, that current passes through, is reached at its points `at` too.
    fn fed_at(&mut self, flows: &mut Flows<'a>, budget: &'b Budget, k: &'a SourceKey, at: &BTreeSet<ConnectionPointId>) {
        let mut left: Vec<(&'a SourceKey, BTreeSet<ConnectionPointId>)> = vec![(k, at.clone())];
        while let Some((k, more)) = left.pop() {
            let Some((ty, walk)) = flows.tree.sources.get(k) else { continue };
            let was = self.sources.get(k);
            if was.is_some_and(|u| more.is_subset(&u.at)) {
                continue;
            }
            let mut at = more;
            at.extend(was.into_iter().flat_map(|u| &u.at));
            let nets = load_tree::poles(flows.doc, k, *ty, walk, &at);
            if let Some(u) = self.sources.get_mut(k).filter(|u| u.nets == nets) {
                u.at = at;
                continue;
            }
            if !flows.has_a_shared_load(k) {
                let gives = flows.past(budget, k, nets.clone());
                self.count(&gives, 1);
                let was = self.sources.insert(k, Under { at, nets, gives: Some(gives) });
                if let Some(was) = was.and_then(|u| u.gives) {
                    self.count(&was, -1);
                }
                continue;
            }
            let reached = flows.reached(k, &nets);
            self.sources.insert(k, Under { at, nets, gives: None });
            let Some(sums) = Feeds::of(budget, k) else { continue };
            self.partial |= reached.left_out || (sums.looped && (reached.further || reached.loads.len() + reached.branches.len() > 1));
            for l in reached.loads.iter().filter_map(|d| sums.load(*d)) {
                self.load(flows, Some(k), l);
            }
            for (under, at) in reached.branches {
                if flows.tree.sources.get(under).is_some_and(|(ty, _)| ty.passes_through()) && sums.branch(under).is_some() {
                    left.push((under, at));
                } else {
                    self.source(flows, budget, sums, under, &at);
                }
            }
        }
    }

    /// Count what a source gives in, or, `times` being -1, out: what it gives through more of its poles is never less.
    fn count(&mut self, gives: &Past, times: Pico) {
        self.amps += times * pico(gives.amps);
        for (pair, a) in &gives.across {
            *self.across.entry(pair.clone()).or_default() += times * pico(*a);
        }
        let step = pico(gives.inrush - gives.amps);
        self.starts += times * step.max(0);
        self.start = self.start.max(step);
        self.partial |= gives.partial;
        gives.supplies.iter().for_each(|g| add(&mut self.supplies, g.clone()));
    }

    /// With all of `other`, of the same walk.
    pub(super) fn with(mut self, mut other: Self, flows: &mut Flows<'a>, budget: &'b Budget) -> Self {
        if self.loads.len() + self.sources.len() < other.loads.len() + other.sources.len() {
            std::mem::swap(&mut self, &mut other);
        }
        self.partial |= other.partial;
        self.further |= other.further;
        self.elsewhere |= other.elsewhere;
        self.go_straight(other.straight);
        for (of, l) in other.loads.into_values() {
            self.load(flows, of, l);
        }
        for (k, under) in other.sources {
            flows.steps += 1;
            if !self.sources.contains_key(k) {
                under.gives.iter().for_each(|gives| self.count(gives, 1));
                self.sources.insert(k, under);
            } else if under.gives.is_none() || !under.nets.is_empty() {
                self.fed_at(flows, budget, k, &under.at);
            }
        }
        self
    }

    /// What they draw together; `looped` when their source feeds itself past others.
    pub(super) fn past(&self, flows: &Flows<'a>, looped: bool) -> Past {
        // Of sources that feed each other, more can come round to all but one load's own lead.
        let partial = self.partial || (looped && (self.further || self.straight == Straight::Several));
        let start = if flows.opts.all_start { self.starts } else { self.start };
        Past {
            amps: amps(self.amps),
            inrush: amps(self.amps + start),
            across: self.across.iter().map(|(pair, a)| (pair.clone(), amps(*a))).collect(),
            partial,
            supplies: self.supplies.clone(),
        }
    }

    /// Something its source feeds through a potential only may come by it.
    pub(super) fn elsewhere(&self) -> bool {
        self.elsewhere
    }
}
