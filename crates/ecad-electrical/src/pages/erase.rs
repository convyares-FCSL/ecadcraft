//! Erasing what is drawn: everything on whole pages ([`erase_pages`]), and the routes an erase takes along
//! ([`erase_routes`]: routes landing on them end free), with the route edits folded so each route changes once
//! ([`merge_route_edits`], [`set_route`]).
//!
//! This module excludes how a page is removed from the book and how a drawing's changes become ops: those are
//! the `deletepage` command and the engine's translation, which call these.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::naming::id::{PageId, RepresentationId, RouteId};
use ecad_model::objects::route::{Route, RouteEnd};
use ecad_model::{Document, Op, Representation, Subject};

/// Route `r` becomes `after` in `ops`: folded into the op that already adds or changes it, else a
/// new `ModifyRoute` from `before` (the route as the ops found it).
pub fn set_route(ops: &mut Vec<Op>, r: RouteId, before: Route, after: Route) {
    for op in ops.iter_mut() {
        match op {
            Op::AddRoute { id, route } if *id == r => {
                *route = after;
                return;
            }
            Op::ModifyRoute { id, after: a, .. } if *id == r => {
                *a = after;
                return;
            }
            _ => {}
        }
    }
    if before != after {
        ops.push(Op::ModifyRoute { id: r, before, after });
    }
}

/// Several `ModifyRoute`s of one route, each worked out on the document before the ops (erase
/// follow-ups beside this translation's own), become one: the later ones' changes (points, each
/// end) are laid onto the first. A later one that follows on from the first replaces its result. One that lands on a route
/// added after the first stays where it is.
pub fn merge_route_edits(ops: &mut Vec<Op>) {
    let mut first: BTreeMap<RouteId, usize> = BTreeMap::new();
    let mut added: BTreeMap<RouteId, usize> = BTreeMap::new();
    let mut out: Vec<Op> = Vec::with_capacity(ops.len());
    for op in std::mem::take(ops) {
        if let Op::AddRoute { id, .. } = &op {
            added.insert(*id, out.len());
        }
        if let Op::ModifyRoute { id, before, after } = &op
            && !after.ends.iter().filter_map(|e| added.get(&e.route()?)).any(|new| first.get(id).is_some_and(|i| new > i))
            && let Some(Op::ModifyRoute { after: a0, .. }) = first.get(id).and_then(|i| out.get_mut(*i))
        {
            if before == a0 {
                *a0 = after.clone();
            } else {
                if after.points != before.points {
                    a0.points = after.points.clone();
                }
                for (slot, (was, now)) in a0.ends.iter_mut().zip(before.ends.iter().zip(after.ends)) {
                    if *was != now {
                        *slot = now;
                    }
                }
            }
            continue;
        }
        if let Op::ModifyRoute { id, .. } = &op {
            first.insert(*id, out.len());
        }
        out.push(op);
    }
    *ops = out;
}

/// The routes whose drawing `unlinked` removed go too (`RemoveRoute`), after the routes landing
/// on them end free where they are; a change planned for a removed route is dropped.
pub fn erase_routes(doc: &Document, unlinked: &[(RepresentationId, Representation)], ops: &mut Vec<Op>) {
    let gone: BTreeSet<RouteId> = unlinked.iter().filter_map(|(_, r)| if let Subject::Route(x) = r.subject { Some(x) } else { None }).collect();
    if gone.is_empty() {
        return;
    }
    ops.retain(|op| !matches!(op, Op::ModifyRoute { id, .. } if gone.contains(id)));
    for r in &gone {
        for tee in doc.tees_of(*r).filter(|x| !gone.contains(x)).collect::<Vec<_>>() {
            let Some(before) = doc.routes().get(&tee) else { continue };
            let mut after = ops
                .iter()
                .find_map(|op| match op {
                    Op::ModifyRoute { id, after, .. } if *id == tee => Some(after.clone()),
                    _ => None,
                })
                .unwrap_or_else(|| before.clone());
            for e in after.ends.iter_mut().filter(|e| e.route() == Some(*r)) {
                *e = RouteEnd::Free;
            }
            set_route(ops, tee, before.clone(), after);
        }
    }
    for r in gone {
        if let Some(route) = doc.routes().get(&r) {
            ops.push(Op::RemoveRoute { id: r, route: route.clone() });
        }
    }
}

/// Everything drawn on `pages` erased, as erasing all of it on the page would: each representation with its items,
/// the loose items, and what the erase takes along (a device whose last symbol was there, the connection points only
/// those symbols showed, a cable slash's members, the routes drawn there; routes landing on them end free). The
/// notes say what went besides the pages.
pub fn erase_pages(doc: &ecad_model::Document, pages: &std::collections::BTreeSet<PageId>) -> (Vec<ecad_model::Op>, Vec<String>) {
    use ecad_model::Op;
    let mut ops = Vec::new();
    let mut unlinked = Vec::new();
    let mut in_reps = std::collections::BTreeSet::new();
    for page in pages {
        for (id, r) in doc.representations_on(*page) {
            ops.push(Op::UnlinkRepresentation { id, rep: r.clone() });
            for i in &r.items {
                in_reps.insert(*i);
                if let Some(item) = doc.items().get(i) {
                    ops.push(Op::RemoveItem { id: *i, item: item.clone() });
                }
            }
            unlinked.push((id, r.clone()));
        }
        for (i, item) in doc.items_on(*page) {
            if !in_reps.contains(&i) {
                ops.push(Op::RemoveItem { id: i, item: item.clone() });
            }
        }
    }
    let (more, notes) = crate::devices::merge::erase_followups(doc, &unlinked);
    ops.extend(more);
    ops.extend(crate::references::cables::slash_erase_followups(doc, &unlinked));
    erase_routes(doc, &unlinked, &mut ops);
    merge_route_edits(&mut ops);
    (ops, notes)
}
