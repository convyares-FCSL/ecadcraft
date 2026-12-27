//! The symbols of an exported page: their tags as attributes, or their shapes without blocks, and each edge of a PLC slot
//! once.
//!
//! # Semantics
//! - **Tags**: the tag beside a symbol is an attribute named [`TAG`] of its block reference, where it stood and in its
//!   style, and the block defines it. A tag of several lines stays a text: an attribute holds one line.
//! - **Slot edges** ([`single_edges`]): a slot's frame is drawn over the edges of its body and of the slot beside it. Each
//!   stretch is written once, as the frame draws it. The body's block then has a copy without those stretches, for the
//!   references that lie under a frame.
//! - **Exploded** ([`explode`]): every block reference becomes the shapes it draws, blocks in blocks too, and no block is
//!   left. The tags are texts: an attribute needs a block.
//!
//! Excluded: the attributes of anything but a tag.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_canvas::doc::{Drawing, Entity, EntityKind, EntityStore, Handle, Line};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_electrical::devices::texts::TextOf;
use ecad_model::Document;

use crate::project::HandleMap;

/// The attribute that holds a symbol's tag.
pub(super) const TAG: &str = "TAG";
/// Lines this near are one line, in drawing units.
const NEAR: f64 = 1e-6;
/// Deepest block nesting exploded (a guard on cyclic blocks).
const MAX_DEPTH: usize = 16;

/// The tag of each block reference that has one, by the reference.
pub(super) type Attributes = BTreeMap<Handle, Entity>;

/// Take the tags out of `d`'s texts, each to the reference of the symbol it is beside.
pub(super) fn attributes(d: &mut Drawing, doc: &Document, map: &HandleMap) -> Attributes {
    let mut out = Attributes::new();
    let mut taken = BTreeSet::new();
    for h in map.tag_text_handles() {
        let Some((rep, TextOf::Tag)) = map.tag_text_of(h) else { continue };
        let Some(text) = d.model.get(h).filter(|e| matches!(&e.kind, EntityKind::Text(t) if !t.value.contains('\n'))) else { continue };
        let items = doc.representations().get(&rep).into_iter().flat_map(|r| &r.items);
        let symbol = items.filter_map(|i| map.item(*i)).find(|i| d.model.get(*i).is_some_and(|e| matches!(e.kind, EntityKind::Insert(_))));
        if let Some(symbol) = symbol {
            out.insert(symbol, (**text).clone());
            taken.insert(h);
        }
    }
    keep(d, |h| !taken.contains(&h));
    out
}

/// Keep only the shapes `keep` says, in the groups too.
fn keep(d: &mut Drawing, keep: impl Fn(Handle) -> bool) {
    let mut store = EntityStore::new();
    for e in d.model.iter().filter(|e| keep(e.handle)) {
        store.push((**e).clone());
    }
    d.model = store;
    for g in &mut d.groups {
        g.members.retain(|h| keep(*h));
    }
    d.groups.retain(|g| !g.members.is_empty());
}

/// Write each stretch of a slot's edges once: a frame's line loses what an earlier frame's line draws, and a block under a
/// frame what the frame draws.
pub(super) fn single_edges(d: &mut Drawing, doc: &Document, map: &HandleMap) {
    let of_frame = |h: Handle| map.device_reference_part(h).is_some_and(|(rep, _)| ecad_electrical::plc::draw::is_frame_rep(doc, rep));
    let mut drawn: Vec<(Vec2, Vec2)> = Vec::new();
    let mut cut: BTreeMap<Handle, Vec<(Vec2, Vec2)>> = BTreeMap::new();
    for e in d.model.iter().filter(|e| of_frame(e.handle)) {
        let EntityKind::Line(l) = &e.kind else { continue };
        let line = (l.a.xy(), l.b.xy());
        let left = uncovered(line, &drawn);
        if left != [line] {
            cut.insert(e.handle, left);
        }
        drawn.push(line);
    }
    if drawn.is_empty() {
        return;
    }
    let mut names: BTreeSet<String> = d.blocks.keys().map(|n| n.to_lowercase()).collect();
    let mut copies: BTreeMap<String, Vec<(EntityStore, String)>> = BTreeMap::new();
    let mut store = EntityStore::new();
    let mut gone = BTreeSet::new();
    let mut added = Vec::new();
    for e in d.model.iter() {
        let mut e = (**e).clone();
        if let Some(left) = cut.get(&e.handle) {
            let mut left = left.iter();
            match left.next() {
                Some(first) => e.kind = line_of(*first),
                None => {
                    gone.insert(e.handle);
                    continue;
                }
            }
            added.extend(left.map(|l| Entity { kind: line_of(*l), ..e.clone() }));
        }
        if let EntityKind::Insert(i) = &mut e.kind
            && let Some(block) = d.blocks.get(&i.block)
            && let Some(entities) = without(&block.entities, &i.transform(block.base.xy()), &drawn)
        {
            let known = copies.entry(i.block.clone()).or_default();
            let name = match known.iter().find(|(e, _)| same(e, &entities)) {
                Some((_, name)) => name.clone(),
                None => {
                    let name = super::dxf::unique(&format!("{} (in slot)", i.block), &mut names);
                    known.push((entities, name.clone()));
                    name
                }
            };
            i.block = name;
        }
        store.push(e);
    }
    d.model = store;
    for mut e in added {
        e.handle = d.new_handle();
        d.model.push(e);
    }
    let copied: Vec<String> = copies.keys().cloned().collect();
    for (of, known) in copies {
        let Some(block) = d.blocks.get(&of).cloned() else { continue };
        for (entities, name) in known {
            let mut b = (*block).clone();
            b.entities = entities;
            b.name.clone_from(&name);
            d.blocks.insert(name, Arc::new(b));
        }
    }
    let used = |name: &str| all(d).any(|e| matches!(&e.kind, EntityKind::Insert(i) if i.block == name));
    let unused: Vec<String> = copied.into_iter().filter(|name| !used(name)).collect();
    for name in unused {
        d.blocks.remove(&name);
    }
    keep(d, |h| !gone.contains(&h));
}

/// Every shape of `d`, those of its blocks too.
fn all(d: &Drawing) -> impl Iterator<Item = &Arc<Entity>> {
    d.model.iter().chain(d.blocks.values().flat_map(|b| b.entities.iter()))
}

fn line_of((a, b): (Vec2, Vec2)) -> EntityKind {
    EntityKind::Line(Line { a: a.to3(0.0), b: b.to3(0.0) })
}

fn same(a: &EntityStore, b: &EntityStore) -> bool {
    a.iter().count() == b.iter().count() && a.iter().zip(b.iter()).all(|(a, b)| a.kind == b.kind)
}

/// The shapes of a block placed by `m`, without what `drawn` covers; `None`: it covers nothing.
fn without(entities: &EntityStore, m: &Mat3, drawn: &[(Vec2, Vec2)]) -> Option<EntityStore> {
    let back = m.inverse()?;
    let mut changed = false;
    let mut out = EntityStore::new();
    for e in entities.iter() {
        let sides: Vec<(Vec2, Vec2)> = match &e.kind {
            EntityKind::Line(l) => vec![(l.a.xy(), l.b.xy())],
            EntityKind::LwPolyline(p) if p.const_width == 0.0 && p.vertices.iter().all(|v| v.bulge == 0.0) => {
                let next = p.vertices.iter().skip(1).chain(p.vertices.first().filter(|_| p.closed));
                p.vertices.iter().zip(next).map(|(a, b)| (a.p, b.p)).collect()
            }
            _ => Vec::new(),
        };
        let placed: Vec<(Vec2, Vec2)> = sides.iter().map(|(a, b)| (m.apply(*a), m.apply(*b))).collect();
        let left: Vec<Vec<(Vec2, Vec2)>> = placed.iter().map(|l| uncovered(*l, drawn)).collect();
        if left.iter().zip(&placed).all(|(left, l)| left[..] == [*l]) {
            out.push((**e).clone());
            continue;
        }
        changed = true;
        for (a, b) in left.into_iter().flatten() {
            out.push(Entity { kind: line_of((back.apply(a), back.apply(b))), ..(**e).clone() });
        }
    }
    changed.then_some(out)
}

/// The stretches of `line` that no line of `drawn` covers.
fn uncovered(line: (Vec2, Vec2), drawn: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let (a, b) = line;
    let along = b - a;
    let length = along.len();
    if length < NEAR {
        return vec![line];
    }
    let unit = along * (1.0 / length);
    let off = |p: Vec2| (unit.x * (p - a).y - unit.y * (p - a).x).abs();
    let at = |p: Vec2| unit.x * (p - a).x + unit.y * (p - a).y;
    let mut left: Vec<(f64, f64)> = vec![(0.0, length)];
    for (c, d) in drawn.iter().filter(|(c, d)| off(*c) < NEAR && off(*d) < NEAR) {
        let (lo, hi) = (at(*c).min(at(*d)), at(*c).max(at(*d)));
        left = left.into_iter().flat_map(|(s, e)| [(s, e.min(lo)), (s.max(hi), e)]).filter(|(s, e)| e - s > NEAR).collect();
    }
    if left == [(0.0, length)] {
        return vec![line];
    }
    left.into_iter().map(|(s, e)| (a + unit * s, a + unit * e)).collect()
}

/// Every block reference as the shapes it draws, and no block.
pub(super) fn explode(d: &mut Drawing) {
    for _ in 0..MAX_DEPTH {
        if !d.model.iter().any(|e| matches!(e.kind, EntityKind::Insert(_))) {
            break;
        }
        let mut store = EntityStore::new();
        let mut members: BTreeMap<Handle, Vec<Handle>> = BTreeMap::new();
        let model = std::mem::take(&mut d.model);
        for e in model.iter() {
            let Some(pieces) = ecad_canvas::cmd::block_pieces(d, e) else {
                if !matches!(e.kind, EntityKind::Insert(_)) {
                    store.push((**e).clone());
                }
                continue;
            };
            for (common, kind) in pieces {
                let handle = d.new_handle();
                members.entry(e.handle).or_default().push(handle);
                store.push(Entity { handle, common, kind });
            }
        }
        for g in &mut d.groups {
            g.members = g.members.iter().flat_map(|h| members.get(h).cloned().unwrap_or_else(|| vec![*h])).collect();
        }
        d.model = store;
    }
    d.blocks.clear();
    let left: BTreeSet<Handle> = d.model.iter().filter(|e| !matches!(e.kind, EntityKind::Insert(_))).map(|e| e.handle).collect();
    keep(d, |h| left.contains(&h));
}
