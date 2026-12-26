//! The volt drop from the supply to each load against its limit (`rating.load_vd_limit`): the figure of
//! [`super::from_supply`], every wire and cable on the way added up.
//!
//! # Semantics
//! - A **load** is what a source of the load tree feeds: a device that draws current, and a power supply or a transformer
//!   by its supply side. A PLC slot fed by its node's backplane has no wire on the way.
//! - A load has one row, at the worst of its points, when its drop is above the limit; it names the wire or cable that adds
//!   the most. Where something on the way has no figure the row says at least, and a drop within the limit has no row.
//! - The way back counts as long as the way out and of its size, or by its own wires where all of them to the supply have a
//!   length and a size ([`super::returns`]).
//! - A load on a line left out of the checks has none.
//!
//! # Update map
//! Read after a commit, for the nets it touched and those of the wires and cables rated again: the loads of the sources that
//! walk one of those nets, and of what those sources feed up to the next power supply or transformer, where the drop starts
//! again; and the loads that come back by a wire rated again. Every other load keeps its rows.

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::{DeviceId, Document, NetKey};

use super::from_supply::{Dropped, FromSupply, Own};
use super::kept::Kept;
use super::load_tree::{LoadTree, SourceKey};
use crate::checks::{Check, Fill, Fix, Kind, Object, Sentence};

/// The loads a change reached, each with its rows; and those on no source now, that have none.
pub(crate) struct Reached {
    pub rows: BTreeMap<DeviceId, Option<Check>>,
}

/// The rows of every load.
pub(crate) fn all(doc: &Document, tree: &LoadTree, kept: &Kept) -> Reached {
    let sources = tree.sources.keys().collect();
    read(doc, tree, kept, &sources, &BTreeSet::new())
}

/// The rows of the loads the nets `changed` reach; `had` are the loads with a row.
pub(crate) fn reached(doc: &Document, tree: &LoadTree, kept: &Kept, changed: &BTreeSet<NetKey>, had: &BTreeSet<DeviceId>) -> Reached {
    let back = kept.power().returns().loads_by(&kept.wires_rated_again(doc));
    // The smaller of the two is gone through, so all the sources together cost no more than their nets.
    let touches = |nets: &BTreeSet<NetKey>| {
        let (few, many) = if nets.len() < changed.len() { (nets, changed) } else { (changed, nets) };
        few.iter().any(|n| many.contains(n))
    };
    let mut left: Vec<&SourceKey> = Vec::new();
    if !changed.is_empty() {
        left.extend(tree.sources.iter().filter(|(_, (_, w))| touches(&w.nets)).map(|(k, _)| k));
        left.extend(tree.incoming.iter().filter(|w| touches(&w.nets)).flat_map(|w| &w.branches));
    }
    if !back.is_empty() {
        left.extend(tree.sources.iter().filter(|(_, (_, w))| loads_of(tree, w).any(|(d, _)| back.contains(&d))).map(|(k, _)| k));
    }
    let mut sources: BTreeSet<&SourceKey> = BTreeSet::new();
    while let Some(k) = left.pop() {
        if let Some((_, walk)) = tree.sources.get(k)
            && sources.insert(k)
        {
            left.extend(walk.branches.iter().filter(|b| tree.sources.get(*b).is_some_and(|(ty, _)| ty.passes_through())));
        }
    }
    read(doc, tree, kept, &sources, had)
}

/// The loads of `walk`'s source and the nets each is on, the power supplies and transformers it feeds among them.
fn loads_of<'a>(tree: &'a LoadTree, walk: &'a super::load_tree::Walk) -> impl Iterator<Item = (DeviceId, &'a BTreeSet<NetKey>)> {
    let starts_again = |k: &SourceKey| tree.sources.get(k).is_some_and(|(ty, _)| !ty.passes_through());
    let supplies = walk.branch_nets.iter().filter(move |(k, _)| starts_again(k)).map(|(k, on)| (k.device, on));
    walk.loads.iter().map(|(d, on)| (*d, on)).chain(supplies)
}

fn read(doc: &Document, tree: &LoadTree, kept: &Kept, sources: &BTreeSet<&SourceKey>, had: &BTreeSet<DeviceId>) -> Reached {
    let mut out = Reached { rows: BTreeMap::new() };
    if sources.is_empty() && had.is_empty() {
        return out;
    }
    let walks = sources.iter().filter_map(|k| tree.sources.get(*k)).map(|(_, w)| w);
    let again: BTreeSet<DeviceId> = walks.flat_map(|w| loads_of(tree, w)).map(|(d, _)| d).collect();
    // Every net a load is on, by any source: its worst point may be on another than the one that changed.
    let mut on: BTreeMap<DeviceId, BTreeSet<NetKey>> = BTreeMap::new();
    for (d, nets) in tree.sources.values().flat_map(|(_, w)| loads_of(tree, w)) {
        if again.contains(&d) || had.contains(&d) {
            on.entry(d).or_default().extend(nets);
        }
    }
    out.rows.extend(had.iter().filter(|d| !on.contains_key(d)).map(|d| (*d, None)));
    on.retain(|d, _| again.contains(d));
    // With no figure on any wire or cable there is nothing to add up.
    if !kept.results.values().any(|r| r.voltdrop.is_ok()) {
        out.rows.extend(on.into_keys().map(|d| (d, None)));
        return out;
    }
    let paths = &Paths::new(doc);
    let to: BTreeSet<NetKey> = on.values().flatten().copied().collect();
    let sums = FromSupply::new(doc, tree, &to, &mut |s| Own::of(kept.results.get(&s)));
    let limit = super::circuit::project_number(doc, &crate::defaults::rating::LOAD_VD_LIMIT);
    let power = kept.power();
    // Of a wire, or of the cable it is a core of.
    let ohms = |w: ecad_model::WireId| {
        let of = doc.cables_of(w).into_iter().next().map_or(super::RatedSubject::Wire(w), super::RatedSubject::Cable);
        kept.results.get(&of)?.ohms
    };
    let row = |d: DeviceId, nets: &BTreeSet<NetKey>| {
        let dropped = sums.of_load(doc, d, nets)?;
        let dropped = match power.returns().drop_back(d, &ohms) {
            Some(back) => dropped.with_own_back(doc, &back),
            None => dropped,
        };
        if dropped.percent <= limit {
            return None;
        }
        super::supply::are_checked(paths, nets.iter().copied()).then(|| over(doc, d, &dropped, limit))
    };
    out.rows.extend(on.iter().map(|(d, nets)| (*d, row(*d, nets))));
    out
}

/// The row of load `d`, whose drop from the supply is above `limit`.
fn over(doc: &Document, d: DeviceId, x: &Dropped, limit: f64) -> Check {
    use ecad_model::geometry::units::{decimal_text, digits_apart};
    let said = match (x.at_least(), x.at_rating) {
        (false, false) => Sentence::new("{load} is {percent} % down from the supply; limit {limit} %; {part} drops the most, {most} %"),
        (true, false) => Sentence::new("{load} is at least {percent} % down from the supply; limit {limit} %; {part} drops the most, {most} %"),
        (false, true) => Sentence::new(
            "{load} would be {percent} % down from the supply, a current not known taken at its protective device's rating; limit {limit} %; {part} drops the most, {most} %",
        ),
        (true, true) => Sentence::new(
            "{load} would be at least {percent} % down from the supply, a current not known taken at its protective device's rating; limit {limit} %; {part} drops the most, {most} %",
        ),
    };
    let (part, most) = x.most.map_or((Fill::own(String::new()), 0.0), |(s, percent)| (s.fill(doc), percent));
    let said = said
        .with("load", Fill::own(crate::devices::tags::tag_words(doc, d)))
        .with("percent", decimal_text(x.percent, digits_apart(x.percent, &[limit], 1)))
        .with("limit", crate::devices::ratings::dataset::fmt_num(limit))
        .with("part", part)
        .with("most", super::circuit::fmt_percent(most));
    let (page, at) = crate::symbols::reps::goto_place(doc, d).map_or((None, None), |(p, a)| (Some(p), a));
    Check { kind: Kind::VoltdropLoad, page, at, object: Object::Device(d), said, fix: x.most.map(|(s, _)| Fix::ShowRating(s)) }
}
