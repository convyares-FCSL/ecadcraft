//! What both sides did to one panel: a location's enclosure, an enclosure's layout page, a device's footprint, and a place
//! on a face.
//!
//! # Semantics
//! - A location has one enclosure, and an enclosure one overview page. Where each side brings its own, a conflict asks whose
//!   stays; the other goes from its side with its pages, rails, cut-outs and footprints before the sides are compared
//!   ([`settle`]). Its devices stay in the project, to be placed.
//! - A device has one footprint. One that each side placed is one footprint, whichever ids it has, so where the two places
//!   differ the ordinary comparison asks.
//! - Two devices the sides put in one place on a face are a conflict too ([`resolve_places`]): the one kept stays, the other
//!   goes back to where it was before the branches parted, or off the panel where that is taken or it was on none. Devices
//!   that one side alone put there are that side's own doing: Checks says so, not the merge.
//! - What one side put on a fitted plate that the other moved to another face stays where it is, on no plate
//!   ([`settle_plates`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::document::project::designation;
use crate::geometry::units::number_text;
use crate::naming::id::{EnclosureId, LocationId, PageId, RepresentationId};
use crate::objects::panel_labels::{LabelKey, Labelled};
use crate::{Document, Form, PageKind, PanelItemKind, Representation, Subject};

use super::rules::{drop_use, references, users_of};
use super::state::*;

/// The three states once each location has one enclosure, each enclosure one overview and each device one footprint: `None`
/// for one that stays as it is.
#[derive(Default)]
pub(super) struct Settled {
    pub(super) ancestor: Option<Document>,
    pub(super) target: Option<Document>,
    pub(super) source: Option<Document>,
}

/// Asks whose enclosure and whose overview page stays wherever each side brings its own, and makes one footprint of the two
/// each side gave a device. Until it is answered the target's stays.
pub(super) fn settle(ctx: &mut Ctx<'_, '_>) -> Settled {
    let mut out = Settled::default();
    let touched = &ctx.inp.scope.touched;
    if touched.enclosures.is_empty() && touched.pages.is_empty() && touched.representations.is_empty() && !ctx.inp.scope.project {
        return out;
    }
    let (a, t, s) = (ctx.inp.ancestor, ctx.inp.target, ctx.inp.source);
    // Whether the merge keeps an object: one side added it, or neither took it out.
    let kept = |obj: Obj| !holds(a, obj) || (holds(t, obj) && holds(s, obj));
    let mut there: BTreeMap<LocationId, Vec<EnclosureId>> = BTreeMap::new();
    for (id, e) in &s.enclosures {
        there.entry(e.location).or_default().push(*id);
    }
    let mut lost: Vec<(bool, Obj)> = Vec::new();
    for (ours, e) in &t.enclosures {
        for theirs in there.get(&e.location).into_iter().flatten().filter(|x| *x != ours) {
            if !(kept(Obj::Enclosure(*ours)) && kept(Obj::Enclosure(*theirs))) {
                continue;
            }
            let c = Conflict {
                id: format!("{}/enclosure", ours.hex()),
                kind: ConflictKind::Value,
                drop_unconnects: false,
                object: Obj::Enclosure(*theirs),
                what: format!(
                    "{} \u{b7} each side has its own enclosure there, and a location has one: the other goes with its layout, and its devices are to be placed again",
                    code_of(t, *ours)
                ),
                target: enclosure_words(t, *ours),
                source: enclosure_words(s, *theirs),
                choices: vec![Choice::Target, Choice::Source],
                chosen: None,
            };
            let source_stays = matches!(ctx.ask(c), Some(Choice::Source));
            lost.push((source_stays, Obj::Enclosure(if source_stays { *ours } else { *theirs })));
        }
    }
    let overviews = |d: &Document| -> BTreeMap<EnclosureId, PageId> {
        let of = |(id, p): (&PageId, &crate::Page)| match p.kind {
            PageKind::PanelLayout { enclosure, view, .. } if view.is_overview() => Some((enclosure, *id)),
            _ => None,
        };
        d.pages.iter().filter_map(of).collect()
    };
    let theirs = overviews(s);
    for (e, ours) in overviews(t) {
        let Some(theirs) = theirs.get(&e).copied().filter(|p| *p != ours) else { continue };
        if !(kept(Obj::Page(ours)) && kept(Obj::Page(theirs))) {
            continue;
        }
        let c = Conflict {
            id: format!("{}/layout", ours.hex()),
            kind: ConflictKind::Value,
            drop_unconnects: false,
            object: Obj::Page(theirs),
            what: format!("{} \u{b7} each side added its panel layout page: the other goes, and its devices are to be placed again", code_of(t, e)),
            target: format!("{}, {}", name_of(&[t], Obj::Page(ours)), placed_words(t, e)),
            source: format!("{}, {}", name_of(&[s], Obj::Page(theirs)), placed_words(s, e)),
            choices: vec![Choice::Target, Choice::Source],
            chosen: None,
        };
        let source_stays = matches!(ctx.ask(c), Some(Choice::Source));
        lost.push((source_stays, Obj::Page(if source_stays { ours } else { theirs })));
    }
    for (from_target, root) in lost {
        let (side, own) = if from_target { (&mut out.target, t) } else { (&mut out.source, s) };
        take_out(side.get_or_insert_with(|| own.clone()), a, root);
    }
    one_footprint(ctx.inp, &mut out);
    for d in [&mut out.ancestor, &mut out.target, &mut out.source].into_iter().flatten() {
        d.rebuild_index();
    }
    out
}

/// Gives the footprint of a device that both sides placed the target's id in the other two states.
fn one_footprint(inp: &Inputs<'_>, out: &mut Settled) {
    let placed = |d: &Document| -> BTreeMap<Subject, RepresentationId> {
        let of = |id: &RepresentationId| d.representations.get(id).filter(|r| r.form.footprint().is_some()).map(|r| (r.subject, *id));
        inp.scope.touched.representations.iter().filter_map(of).collect()
    };
    let ours = placed(out.target.as_ref().unwrap_or(inp.target));
    if ours.is_empty() {
        return;
    }
    let theirs = placed(out.source.as_ref().unwrap_or(inp.source));
    let before = placed(inp.ancestor);
    for (device, id) in &ours {
        let Some(other) = theirs.get(device) else { continue };
        if other != id {
            rename(out.source.get_or_insert_with(|| inp.source.clone()), *other, *id);
        }
        if let Some(was) = before.get(device).filter(|was| *was != id) {
            rename(out.ancestor.get_or_insert_with(|| inp.ancestor.clone()), *was, *id);
        }
    }
}

/// Footprint `from` of `d` under the id `to`, with its labels.
fn rename(d: &mut Document, from: RepresentationId, to: RepresentationId) {
    let Some(r) = d.representations.remove(&from) else { return };
    if let Some(p) = d.pages.get_mut(&r.page) {
        let own = std::mem::take(&mut p.panel_labels.own);
        let named = |k: LabelKey| if k.of == Labelled::Footprint(from) { LabelKey { of: Labelled::Footprint(to), ..k } } else { k };
        p.panel_labels.own = own.into_iter().map(|(k, l)| (named(k), l)).collect();
    }
    d.representations.insert(to, r);
}

/// Takes `root` out of `d` with everything that cannot be without it. What of that was elsewhere in the ancestor `a` goes back
/// there: a device moved here from another panel.
fn take_out(d: &mut Document, a: &Document, root: Obj) {
    let mut gone: BTreeSet<Obj> = BTreeSet::new();
    let mut aids: BTreeSet<Obj> = BTreeSet::new();
    let mut next = vec![root];
    while let Some(x) = next.pop() {
        if let Obj::Representation(r) = x
            && let Some(Subject::Aid(of)) = d.representations.get(&r).map(|r| r.subject)
        {
            aids.insert(Obj::Aid(of));
        }
        let users = users_of(d, x);
        copy(d, &Document::default(), x);
        gone.insert(x);
        for u in users {
            for (y, how) in references(d, u) {
                if y != x || !holds(d, u) {
                    continue;
                }
                if how == Use::Whole {
                    next.push(u);
                } else {
                    drop_use(d, u, x, how, &mut BTreeSet::new());
                }
            }
        }
    }
    for x in aids {
        if users_of(d, x).is_empty() {
            copy(d, &Document::default(), x);
        }
    }
    let mut back: Vec<Obj> = gone.into_iter().filter(|x| *x != root && holds(a, *x)).collect();
    back.iter().for_each(|x| copy(d, a, *x));
    loop {
        let (stay, leave): (Vec<Obj>, Vec<Obj>) = back.iter().partition(|x| references(d, **x).iter().all(|(y, _)| holds(d, *y)));
        if leave.is_empty() {
            break;
        }
        leave.iter().for_each(|x| copy(d, &Document::default(), *x));
        back = stay;
    }
    let pages = &d.pages;
    d.page_order.retain(|p| pages.contains_key(p));
}

/// `+CP1` of enclosure `e`.
fn code_of(d: &Document, e: EnclosureId) -> String {
    d.enclosures.get(&e).and_then(|x| designation(&d.project.locations, x.location)).unwrap_or_else(|| e.short())
}

/// `600 × 600 × 210 mm, 2 rails, 3 devices on it`.
fn enclosure_words(d: &Document, e: EnclosureId) -> String {
    let n = |v: crate::geometry::units::Mm| number_text(v.0, "");
    let size = d.enclosures.get(&e).map(|x| format!("{} \u{d7} {} \u{d7} {} mm, ", n(x.size.width), n(x.size.height), n(x.size.depth)));
    format!("{}{}", size.unwrap_or_default(), placed_words(d, e))
}

/// `2 rails, 3 devices on it`.
fn placed_words(d: &Document, e: EnclosureId) -> String {
    let rails = d.panel_items.values().filter(|x| x.enclosure == e && matches!(x.kind, PanelItemKind::Rail { .. })).count();
    let on = |r: &&Representation| r.form.footprint().is_some() && d.pages.get(&r.page).and_then(|p| p.kind.enclosure()) == Some(e);
    let devices = d.representations.values().filter(on).count();
    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    format!("{}, {} on it", many(rails, "rail"), many(devices, "device"))
}

/// Asks which stay of the devices the two sides put in one place on a face, and moves the others away.
pub(super) fn resolve_places(ctx: &mut Ctx<'_, '_>, m: &mut Document, meets: &Meets<'_>) {
    let (a, t, s) = (ctx.inp.ancestor, ctx.inp.target, ctx.inp.source);
    let as_in = |m: &Document, d: &Document, id: &RepresentationId| {
        m.representations.get(id).zip(d.representations.get(id)).is_some_and(|(x, y)| x.page == y.page && x.form == y.form)
    };
    let (mut ours, mut theirs) = (Vec::new(), Vec::new());
    for id in &ctx.inp.scope.touched.representations {
        if m.representations.get(id).is_none_or(|r| r.form.footprint().is_none()) {
            continue;
        }
        match (as_in(m, t, id), as_in(m, s, id)) {
            (true, false) if !as_in(m, a, id) => ours.push(*id),
            (false, true) if !as_in(m, a, id) => theirs.push(*id),
            _ => {}
        }
    }
    if ours.is_empty() || theirs.is_empty() {
        return;
    }
    let indexed = |m: &Document| {
        let mut d = m.clone();
        d.rebuild_index();
        d
    };
    // Devices that meet, and those that meet these, are one question.
    let mut groups: Vec<BTreeSet<RepresentationId>> = Vec::new();
    for (x, y) in meets(&indexed(m), &ours, &theirs) {
        let (with, mut rest): (Vec<_>, Vec<_>) = groups.into_iter().partition(|g| g.contains(&x) || g.contains(&y));
        rest.push(with.into_iter().flatten().chain([x, y]).collect());
        groups = rest;
    }
    groups.sort();
    let docs = [t, s, a];
    let tag = |id: &RepresentationId| {
        let of = docs.iter().find_map(|d| d.representations.get(id)).map(|r| r.subject);
        if let Some(Subject::Device(d)) = of { name_of(&docs, Obj::Device(d)) } else { id.short() }
    };
    let mut moved: Vec<RepresentationId> = Vec::new();
    for g in groups {
        let (mine, other): (Vec<_>, Vec<_>) = g.iter().copied().partition(|id| ours.contains(id));
        let Some((first, r)) = g.first().and_then(|id| Some((id, m.representations.get(id)?))) else { continue };
        let on = m.pages.get(&r.page).and_then(|p| p.kind.enclosure()).map(|e| code_of(m, e)).unwrap_or_default();
        let face = r.form.footprint().map(|p| p.face.name()).unwrap_or_default();
        let names = |ids: &[RepresentationId]| ids.iter().map(&tag).collect::<Vec<_>>().join(", ");
        let fate = |id: &RepresentationId| {
            let was = a.representations.get(id).is_some_and(|r| r.form.footprint().is_some());
            format!(
                "{} {}",
                tag(id),
                if was { "goes back to where it was, or off the panel if its place is taken" } else { "comes off the panel, to be placed again" }
            )
        };
        let side = |stay: &[RepresentationId], go: &[RepresentationId]| {
            format!("{} stay{}; {}", names(stay), if stay.len() == 1 { "s" } else { "" }, go.iter().map(fate).collect::<Vec<_>>().join(", "))
        };
        let object = other.first().and_then(|id| s.representations.get(id)).map(|r| r.subject);
        let c = Conflict {
            id: format!("rule/place/{}", first.hex()),
            kind: ConflictKind::Value,
            drop_unconnects: false,
            object: if let Some(Subject::Device(d)) = object { Obj::Device(d) } else { Obj::Representation(*first) },
            what: format!("{} and {} are in the same place on {on}, {face}", names(&mine), names(&other)),
            target: side(&mine, &other),
            source: side(&other, &mine),
            choices: vec![Choice::Target, Choice::Source],
            chosen: None,
        };
        let go = if matches!(ctx.ask(c), Some(Choice::Source)) { mine } else { other };
        for id in go {
            let was = a.representations.get(&id).filter(|r| r.form.footprint().is_some() && m.pages.contains_key(&r.page)).cloned();
            match was {
                Some(mut r) => {
                    if let Form::Footprint(p) = &mut r.form {
                        p.rail = p.rail.filter(|rail| m.panel_items.contains_key(rail));
                        p.plate = p.plate.filter(|plate| m.panel_items.contains_key(plate));
                    }
                    m.representations.insert(id, r);
                    moved.push(id);
                }
                None => {
                    m.representations.remove(&id);
                }
            }
        }
    }
    if moved.is_empty() {
        return;
    }
    // Where it was may be taken by now.
    let put: Vec<RepresentationId> = ours.into_iter().chain(theirs).filter(|id| !moved.contains(id) && m.representations.contains_key(id)).collect();
    for (id, _) in meets(&indexed(m), &moved, &put) {
        m.representations.remove(&id);
    }
}

/// Takes what no longer lies on the face of the fitted plate it names off that plate. A device on a rail is where its rail is.
pub(super) fn settle_plates(inp: &Inputs<'_>, m: &mut Document) {
    let plates: BTreeMap<_, _> = m.panel_items.iter().filter(|(_, it)| it.is_fitted_plate()).map(|(id, it)| (*id, (it.enclosure, it.face))).collect();
    for id in &inp.scope.touched.panel_items {
        if let Some(it) = m.panel_items.get_mut(id) {
            let at = (it.enclosure, it.face);
            it.plate = it.plate.filter(|p| plates.get(p) == Some(&at));
        }
    }
    let pages = &m.pages;
    for id in &inp.scope.touched.representations {
        let Some(r) = m.representations.get_mut(id) else { continue };
        let e = pages.get(&r.page).and_then(|p| p.kind.enclosure());
        if let Form::Footprint(p) = &mut r.form {
            let at = e.map(|e| (e, p.face));
            p.plate = p.plate.filter(|x| p.rail.is_none() && at.is_some() && plates.get(x).copied() == at);
        }
    }
}
