//! A strip's list of items kept in step with its drawing ([`follow`]), and the changes to it the strip commands share:
//! its positions relabelled ([`relabel`]), a jumper bar's typed positions read into ends ([`ends_of`]), and what such a
//! change says in a preview ([`change_lines`]).
//!
//! # Semantics
//! - A terminal block is on the list when a symbol draws it, when the strip's offer gives it as a spare
//!   ([`super::strip_model::spare_positions`]), or when a jumper bar joins it. Anything else leaves the list; the
//!   accessories stay where they are.
//! - A block is followed by its connection points: points relabelled take their item, with what it holds and the
//!   accessories after it, to the new label. When only some of its points are relabelled the item stays with the others,
//!   and the relabelled ones are a new item. A newly drawn block takes the undrawn item with its label.
//! - A relabelled block that takes the label of an undrawn one replaces it. The accessories after the undrawn one are then
//!   after the relabelled one, before its own. The jumper bars joining the undrawn one leave it: they would otherwise join
//!   the relabelled block's net without anybody asking. A bar left with one end goes.
//! - A block whose drawing goes loses its fuse rating and its level labels, and a level erased from a drawn one its label.
//!   One not drawn yet keeps what it was given (a copy of a strip), and still has it once it is drawn.
//! - A new or relabelled block goes to its place in label order; every other item stays where it is.
//! - The type and function of a drawn block are its symbol's (the lowest connection point's, when symbols of two types
//!   draw it). One whose symbol says no type keeps what it is.
//! - Running it again on what it left changes nothing.
//!
//! This module excludes the drawing (its symbols and connection points) and the checks.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{BarEnd, Positions, Span, level_of_key, natural_key};
use ecad_model::objects::devices::{BlockFunction, Fuse, PositionLabel, StripItem, StripItemKind, TerminalBlock, TerminalStrip};
use ecad_model::{ConnectionPointId, Device, DeviceId, DeviceType, Document, Op, StripItemId, Subject};

use crate::symbols::StarterKey;
use crate::terminal_strips::accessories::Acc;
use crate::terminal_strips::positions::settled;
use crate::terminal_strips::strip_model::{listed, spare_positions};
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};
use crate::terminal_strips::{Offer, strip_of};

/// A connection point of a strip: its position label, the label it had before the edit (none: it is new) and the type it
/// is drawn as (none: its symbol says no type).
struct Point {
    id: ConnectionPointId,
    label: PositionLabel,
    was: Option<String>,
    ty: Option<&'static BlockType>,
}

/// What an edit takes off a strip's drawing.
#[derive(Default)]
struct Erased {
    /// Each level no point is on any longer: the position label it was on, and its number.
    levels: BTreeSet<(String, u8)>,
    /// The position labels a point was taken off, some of them put back under another.
    labels: BTreeSet<String>,
}

/// What a terminal block of type `ty` does to its wires.
fn function_of(ty: &BlockType) -> BlockFunction {
    match ty.key {
        StarterKey::TerminalBlockFuse => BlockFunction::Fuse(Fuse::default()),
        StarterKey::TerminalBlockDisconnect => BlockFunction::Disconnect,
        StarterKey::TerminalBlockPe => BlockFunction::ProtectiveEarth,
        _ => BlockFunction::FeedThrough,
    }
}

/// A new block of type `ty` labelled `label`.
fn new_block(label: PositionLabel, ty: &BlockType) -> TerminalBlock {
    TerminalBlock { function: function_of(ty), ..TerminalBlock::new(label, tt::type_ref(ty)) }
}

/// `b` drawn as `ty`: its type and function; a fuse stays rated. A part of its own was the other type's, and goes.
pub(crate) fn set_type(b: &mut TerminalBlock, ty: &BlockType) {
    let r = tt::type_ref(ty);
    if b.terminal_type != r {
        b.terminal_type = r;
        b.part = None;
        let function = function_of(ty);
        if !matches!((&b.function, &function), (BlockFunction::Fuse(_), BlockFunction::Fuse(_))) {
            b.function = function;
        }
    }
}

/// The first id from `from` that no item of `items` has.
fn free_id(items: &[StripItem], from: u128) -> StripItemId {
    let mut n = from;
    while items.iter().any(|i| i.id.0 == n) {
        n = n.wrapping_add(1);
    }
    StripItemId(n)
}

/// The id of the undrawn block `label` of strip `c`: the same on two branches that both add it.
fn undrawn_id(items: &[StripItem], c: DeviceId, label: &str) -> StripItemId {
    free_id(items, ecad_model::naming::id::id_of(c.0.to_be_bytes().into_iter().chain(label.bytes())))
}

/// Take the ends on items the strip no longer has out of its jumper bars; a bar that lost one and has fewer than two
/// left goes.
fn drop_lost_ends(s: &mut TerminalStrip) {
    let have: BTreeSet<StripItemId> = s.blocks().map(|(id, _)| id).collect();
    s.jumper_bars.retain(|_, j| {
        let before = j.ends.len();
        j.ends.retain(|e| have.contains(&e.item));
        j.ends.len() == before || j.ends.len() >= 2
    });
}

/// The item a point was on, by the items' labels then.
fn held_by(had: &BTreeMap<&str, StripItemId>, p: &Point) -> Option<StripItemId> {
    had.get(p.was.as_deref()?).copied()
}

/// Which item each label's points take, and the items another one's points were moved onto.
fn claims(was: &TerminalStrip, now: &TerminalStrip, groups: &BTreeMap<&str, Vec<&Point>>) -> BTreeMap<String, StripItemId> {
    let had: BTreeMap<&str, StripItemId> = was.blocks().map(|(id, b)| (b.label.as_str(), id)).collect();
    let has: BTreeMap<&str, StripItemId> = now.blocks().map(|(id, b)| (b.label.as_str(), id)).collect();
    let here: BTreeSet<StripItemId> = has.values().copied().collect();
    let on = |p: &Point| held_by(&had, p).filter(|id| here.contains(id));
    let mut out: BTreeMap<String, StripItemId> = BTreeMap::new();
    let mut taken: BTreeSet<StripItemId> = BTreeSet::new();
    // The points that kept their label keep their item.
    for (label, points) in groups {
        if let Some(id) = points.iter().filter(|p| p.was.as_deref() == Some(label)).find_map(|p| on(p))
            && taken.insert(id)
        {
            out.insert((*label).to_string(), id);
        }
    }
    // The edit relabelled the item itself, with its points or some of them.
    for (label, points) in groups {
        if !out.contains_key(*label)
            && let Some(id) = has.get(label).filter(|id| points.iter().any(|p| on(p).as_ref() == Some(*id)))
            && taken.insert(*id)
        {
            out.insert((*label).to_string(), *id);
        }
    }
    // Relabelled points take theirs along, when nothing of it stayed.
    for (label, points) in groups {
        if !out.contains_key(*label)
            && let Some(id) = points.iter().filter_map(|p| on(p)).find(|id| !taken.contains(id))
        {
            taken.insert(id);
            out.insert((*label).to_string(), id);
        }
    }
    // Points that were on no item: the item with their label. So is one the edit itself put on the strip for them.
    for (label, points) in groups {
        if !out.contains_key(*label)
            && let Some(id) = has.get(label)
            && (points.iter().all(|p| on(p).is_none()) || !had.values().any(|h| h == id))
            && taken.insert(*id)
        {
            out.insert((*label).to_string(), *id);
        }
    }
    out
}

/// Strip `c` as its drawing (`points`) and offer make it: `was` before the edit, `now` as the edit's own ops leave it,
/// `erased` the levels the edit takes off the drawing.
fn reconciled(doc: &Document, c: DeviceId, was: &TerminalStrip, now: &TerminalStrip, points: &[Point], erased: &Erased) -> TerminalStrip {
    let mut groups: BTreeMap<&str, Vec<&Point>> = BTreeMap::new();
    for p in points {
        groups.entry(p.label.as_str()).or_default().push(p);
    }
    for g in groups.values_mut() {
        g.sort_by_key(|p| p.id);
    }
    let claims = claims(was, now, &groups);
    let holder: BTreeMap<StripItemId, &str> = claims.iter().map(|(l, id)| (*id, l.as_str())).collect();
    let has: BTreeMap<StripItemId, &TerminalBlock> = now.blocks().collect();
    // A terminal's own symbol decides, and the strip where it says none or draws several types.
    let type_at = |label: &str| {
        let held = claims.get(label).and_then(|id| has.get(id)).copied().or_else(|| now.block(label));
        let on_strip = held.and_then(|b| tt::by_type_ref(doc, b.terminal_type));
        let p = groups.get(label).and_then(|g| g.first())?;
        Some(p.ty.map(|drawn| settled(drawn, on_strip)).or(on_strip).unwrap_or_else(tt::feedthrough))
    };
    let drawn: Vec<(&str, &'static BlockType)> = groups.keys().filter_map(|l| Some((*l, type_at(l)?))).collect();
    let mut spares: BTreeMap<String, &'static BlockType> =
        Offer::of_entries(doc, &now.offer).map(|o| spare_positions(&o, &drawn, &listed(doc, now)).into_iter().collect()).unwrap_or_default();
    let joined: BTreeSet<StripItemId> = now.jumper_bars.values().flat_map(|j| &j.ends).map(|e| e.item).collect();
    let had: BTreeMap<&str, StripItemId> = was.blocks().map(|(id, b)| (b.label.as_str(), id)).collect();
    let was_drawn: BTreeSet<StripItemId> =
        points.iter().filter_map(|p| p.was.as_deref()).chain(erased.labels.iter().map(String::as_str)).filter_map(|l| had.get(l).copied()).collect();
    let mut items: Vec<StripItem> = Vec::with_capacity(now.items.len());
    let mut moved: BTreeSet<StripItemId> = BTreeSet::new();
    // What a block whose points all went to another one held.
    let mut left: BTreeMap<String, TerminalBlock> = BTreeMap::new();
    // The accessories after a block whose label another one takes, by that label.
    let mut behind: Vec<(PositionLabel, Vec<StripItem>)> = Vec::new();
    let mut taken_over = false;
    for i in &now.items {
        let mut i = i.clone();
        let id = i.id;
        if i.as_block().is_some() {
            taken_over = false;
        } else if taken_over && !i.closes() {
            if let Some((_, after)) = behind.last_mut() {
                after.push(i);
            }
            continue;
        }
        if let StripItemKind::TerminalBlock(b) = &mut i.kind {
            if let Some(label) = holder.get(&id) {
                b.levels.retain(|n, _| !erased.levels.iter().any(|(l, m)| m == n && had.get(l.as_str()) == Some(&id)));
                if b.label.as_str() != *label
                    && let Some(l) = groups.get(label).and_then(|g| g.first()).map(|p| p.label.clone())
                {
                    b.label = l;
                    moved.insert(id);
                }
                if let Some(drawn) = groups.get(label).and_then(|g| g.first()).and_then(|p| p.ty) {
                    set_type(b, settled(drawn, tt::by_type_ref(doc, b.terminal_type)));
                }
            } else {
                // Its points, if it had any, are on another block now.
                if let Some(to) = points.iter().find(|p| held_by(&had, p) == Some(id)) {
                    left.insert(to.label.to_string(), b.clone());
                }
                if groups.contains_key(b.label.as_str()) {
                    behind.push((b.label.clone(), Vec::new()));
                    taken_over = true;
                    continue;
                }
                let spare = spares.remove(b.label.as_str());
                if let Some(ty) = spare {
                    set_type(b, ty);
                } else if !joined.contains(&id) {
                    continue;
                }
                if was_drawn.contains(&id) {
                    b.levels.clear();
                    if let BlockFunction::Fuse(f) = &mut b.function {
                        *f = Fuse::default();
                    }
                }
            }
        }
        items.push(i);
    }
    let new_drawn = groups.iter().filter(|(l, _)| !claims.contains_key(**l)).filter_map(|(_, g)| g.first().copied());
    let mut fresh: Vec<StripItem> = Vec::new();
    for p in new_drawn {
        let id = free_id(&fresh, free_id(&items, p.id.0).0);
        fresh.push(StripItem::block(id, new_block(p.label.clone(), p.ty.unwrap_or_else(tt::feedthrough))));
    }
    items.extend(fresh.iter().cloned());
    moved.extend(fresh.iter().map(|i| i.id));
    for (label, ty) in spares {
        if let Ok(l) = PositionLabel::new(&label) {
            let id = undrawn_id(&items, c, &label);
            items.push(StripItem::block(id, new_block(l, ty)));
            moved.insert(id);
        }
    }
    for (label, after) in behind {
        let at = items.iter().position(|i| i.as_block().is_some_and(|b| b.label == label)).map_or(items.len(), |n| n + 1);
        items.splice(at..at, after);
    }
    for i in &mut items {
        if let StripItemKind::TerminalBlock(b) = &mut i.kind
            && holder.contains_key(&i.id)
            && let Some(o) = left.get(b.label.as_str())
        {
            b.take(o);
        }
    }
    // Before any closing accessory: `place_by_label` puts those last.
    let mut out = TerminalStrip { items, ..now.clone() };
    out.place_by_label(&moved);
    drop_lost_ends(&mut out);
    out
}

/// The strips `ops` may put out of step with their drawing.
fn strips_in(doc: &Document, ops: &[Op]) -> BTreeSet<DeviceId> {
    let mut out = BTreeSet::new();
    for op in ops {
        match op {
            Op::AddConnectionPoint { connection_point, .. } | Op::RemoveConnectionPoint { connection_point, .. } => {
                out.extend(connection_point.device());
            }
            Op::ModifyDevice { id, before, after } if before.device_type != after.device_type => {
                out.insert(*id);
            }
            Op::CreateDevice { id, .. } => {
                out.insert(*id);
            }
            Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => {
                if let Subject::Device(c) = rep.subject {
                    out.insert(c);
                }
            }
            Op::ModifyItem { id, .. } => {
                if let Some((_, r)) = doc.representation_of_item(*id)
                    && let Subject::Device(c) = r.subject
                {
                    out.insert(c);
                }
            }
            _ => {}
        }
    }
    out.retain(|c| strip_of(doc, *c).is_some());
    out
}

/// The labels the connection points `ops` take off strip `c` had first; none for one they add new. With what those that
/// stay off take from its drawing.
fn labels_before(doc: &Document, ops: &[Op], c: DeviceId) -> (BTreeMap<ConnectionPointId, Option<String>>, Erased) {
    let mut out = BTreeMap::new();
    let mut erased = BTreeSet::new();
    for op in ops {
        match op {
            Op::RemoveConnectionPoint { id, connection_point: p } => {
                let label = p.label.as_ref().filter(|_| p.device() == Some(c)).map(ToString::to_string);
                if let std::collections::btree_map::Entry::Vacant(e) = out.entry(*id) {
                    if !doc.connection_points().contains_key(id)
                        && let (Some(l), Some((n, _))) = (&label, level_of_key(p.key.as_ref()))
                    {
                        erased.extend(u8::try_from(n).ok().map(|n| (l.clone(), n)));
                    }
                    e.insert(label);
                }
            }
            Op::AddConnectionPoint { id, .. } => {
                out.entry(*id).or_insert(None);
            }
            _ => {}
        }
    }
    let labels = out.values().flatten().cloned().collect();
    if !erased.is_empty() {
        // A level some other point is still on is not erased.
        for (id, x) in doc.connection_points_of(c) {
            let label = out.get(&id).cloned().unwrap_or_else(|| x.label.as_ref().map(ToString::to_string));
            if let (Some(l), Some((n, _))) = (label, level_of_key(x.key.as_ref())) {
                erased.retain(|(m, k)| *m != l || u32::from(*k) != n);
            }
        }
    }
    (out, Erased { levels: erased, labels })
}

/// Strip `c` before `ops`, on the document after them.
fn before(ops: &[Op], c: DeviceId) -> Option<&TerminalStrip> {
    ops.iter().find_map(|op| match op {
        Op::ModifyDevice { id, before, .. } if *id == c => Some(before.device_type.as_strip()),
        Op::CreateDevice { id, .. } if *id == c => Some(None),
        _ => None,
    })?
}

/// The ops that bring the strips `ops` changed back in step with their drawing, on the document after `ops`.
pub fn follow(doc: &Document, ops: &[Op]) -> Vec<Op> {
    let mut out = Vec::new();
    for c in strips_in(doc, ops) {
        let (Some(d), Some(now)) = (doc.devices().get(&c), strip_of(doc, c)) else { continue };
        let was = before(ops, c);
        let (labels, erased) = labels_before(doc, ops, c);
        let points: Vec<Point> = doc
            .connection_points_of(c)
            .filter_map(|(id, x)| {
                let label = PositionLabel::new(x.label.as_ref()?.as_str()).ok()?;
                let was = labels.get(&id).cloned().unwrap_or_else(|| Some(label.to_string()));
                Some(Point { id, label, was, ty: tt::drawn_type(doc, id) })
            })
            .collect();
        let after = reconciled(doc, c, was.unwrap_or(now), now, &points, &erased);
        if after != *now {
            let after = Device { device_type: DeviceType::TerminalStrip(after), ..d.clone() };
            out.push(Op::ModifyDevice { id: c, before: d.clone(), after });
        }
    }
    out
}

/// Each strip a relabelling `ops` (`RemoveConnectionPoint` + `AddConnectionPoint` of one id) moves, as it is and as
/// [`follow`] will leave it, on the document before `ops`.
pub(crate) fn relabelled(doc: &Document, ops: &[Op]) -> Vec<(DeviceId, TerminalStrip, TerminalStrip)> {
    let added: BTreeMap<ConnectionPointId, Option<&ecad_model::PointLabel>> = ops
        .iter()
        .filter_map(|op| match op {
            Op::AddConnectionPoint { id, connection_point } => Some((*id, connection_point.label.as_ref())),
            _ => None,
        })
        .collect();
    let strips = crate::terminal_strips::accessories::relabels(ops).into_keys();
    strips
        .filter_map(|c| {
            let was = strip_of(doc, c)?;
            let points: Vec<Point> = doc
                .connection_points_of(c)
                .filter_map(|(id, x)| {
                    let old = x.label.as_ref()?;
                    let label = added.get(&id).copied().unwrap_or(Some(old))?;
                    Some(Point { id, label: PositionLabel::new(label.as_str()).ok()?, was: Some(old.to_string()), ty: tt::drawn_type(doc, id) })
                })
                .collect();
            Some((c, was.clone(), reconciled(doc, c, was, was, &points, &Erased::default())))
        })
        .collect()
}

/// Relabel the blocks of `strip` by `map` (old → new; all at once, so a swap is one), drawn or not, and take the blocks
/// `gone` off it. Each relabelled block goes to its place in label order with the accessories after it; what followed a
/// block taken off stays on the rail.
pub(crate) fn relabel(strip: &mut TerminalStrip, map: &BTreeMap<String, String>, gone: &BTreeSet<String>) {
    let mut moved = BTreeSet::new();
    strip.items.retain(|i| !i.as_block().is_some_and(|b| gone.contains(b.label.as_str())));
    for i in &mut strip.items {
        if let StripItemKind::TerminalBlock(b) = &mut i.kind
            && let Some(l) = map.get(b.label.as_str()).and_then(|l| PositionLabel::new(l).ok())
        {
            b.label = l;
            moved.insert(i.id);
        }
    }
    strip.place_by_label(&moved);
    drop_lost_ends(strip);
}

/// The terminal block at position `label` of `strip`, as type `ty`: the one there, else a new one put in its place.
pub(crate) fn hold<'a>(strip: &'a mut TerminalStrip, c: DeviceId, label: &PositionLabel, ty: &BlockType) -> Option<&'a mut TerminalBlock> {
    if strip.block(label.as_str()).is_none() {
        let id = undrawn_id(&strip.items, c, label.as_str());
        strip.items.push(StripItem::block(id, new_block(label.clone(), ty)));
        strip.place_by_label(&BTreeSet::from([id]));
    }
    let b = strip.block_mut(label.as_str())?;
    set_type(b, ty);
    Some(b)
}

/// `strip` with the terminal block of each label of `spare` on it, as its type: those there, and new ones in their place.
pub(crate) fn hold_all(strip: &mut TerminalStrip, c: DeviceId, spare: &BTreeMap<String, &'static BlockType>) {
    let mut to_add = spare.clone();
    for i in &mut strip.items {
        if let StripItemKind::TerminalBlock(b) = &mut i.kind
            && let Some(ty) = to_add.remove(b.label.as_str())
        {
            set_type(b, ty);
        }
    }
    let mut new = BTreeSet::new();
    for (label, ty) in to_add {
        let Ok(label) = PositionLabel::new(&label) else { continue };
        let id = undrawn_id(&strip.items, c, label.as_str());
        strip.items.push(StripItem::block(id, new_block(label, ty)));
        new.insert(id);
    }
    strip.place_by_label(&new);
}

/// The ends that `p`, as typed, joins on strip `c`: a run's are every block of `strip` from one end to the other. A
/// position the strip does not have yet is put on it, undrawn.
pub fn ends_of(strip: &mut TerminalStrip, c: DeviceId, p: &Positions) -> Vec<BarEnd> {
    for end in p.0.iter().flat_map(|i| i.ends()) {
        if strip.block(end.position.as_str()).is_none() {
            hold(strip, c, &end.position, tt::feedthrough());
        }
    }
    let rail: Vec<(StripItemId, &str)> = strip.blocks().map(|(id, b)| (id, b.label.as_str())).collect();
    let at = |l: &str| rail.iter().position(|(_, x)| *x == l);
    let mut out: Vec<BarEnd> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut add = |item: StripItemId, level: u32, clamp: u8| {
        let e = BarEnd { item, level: u8::try_from(level).unwrap_or(1), clamp };
        if seen.insert(e) {
            out.push(e);
        }
    };
    for span in p.spans() {
        match span {
            Span::Positions { a, b, level, point } => {
                if let (Some(i), Some(j)) = (at(&a), at(&b)) {
                    for (id, _) in rail.get(i.min(j)..=i.max(j)).unwrap_or_default() {
                        add(*id, level, point.unwrap_or(1));
                    }
                }
            }
            Span::Levels { position, lo, hi } => {
                if let Some((id, _)) = at(&position).and_then(|i| rail.get(i)) {
                    (lo..=hi).for_each(|n| add(*id, n, 1));
                }
            }
        }
    }
    out
}

/// Where each position of a strip is on its rail.
pub(crate) struct Rail(BTreeMap<String, usize>);

/// A position's place in rail order; one the list does not have comes last, in label order.
pub(crate) type RailKey = (usize, Vec<(u8, u128, String)>);

impl Rail {
    /// The sort key of position `label`.
    pub(crate) fn key(&self, label: &str) -> RailKey {
        (self.0.get(label).copied().unwrap_or(usize::MAX), natural_key(label))
    }
}

/// Strip `c`'s rail.
pub(crate) fn rail(doc: &Document, c: DeviceId) -> Rail {
    Rail(strip_of(doc, c).map(|s| s.blocks().enumerate().map(|(i, (_, b))| (b.label.to_string(), i)).collect()).unwrap_or_default())
}

/// The accessories on the rail after each block of `s`, up to the next one, by its item.
pub(crate) fn after_blocks(s: &TerminalStrip) -> BTreeMap<StripItemId, Vec<Acc>> {
    let mut out: BTreeMap<StripItemId, Vec<Acc>> = BTreeMap::new();
    let mut last = None;
    for i in &s.items {
        match &i.kind {
            StripItemKind::TerminalBlock(_) => last = Some(i.id),
            StripItemKind::Accessory(a) if !a.closes => {
                if let Some(id) = last {
                    out.entry(id).or_default().push(Acc::Gap(a.item.clone()));
                }
            }
            StripItemKind::Accessory(_) => {}
        }
    }
    out
}

/// What goes with its terminal blocks from `was` to `now`, one line each (`-X01: partition after 4 → after 6`,
/// `-X01: jumper bar 1-4 → 3-6`); `why` says why an end leaves a jumper bar (`deleted`).
pub(crate) fn change_lines(tag: &str, was: &TerminalStrip, now: &TerminalStrip, why: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let labels: BTreeMap<StripItemId, &PositionLabel> = now.blocks().map(|(id, b)| (id, &b.label)).collect();
    let moved: Vec<(StripItemId, &TerminalBlock, &PositionLabel)> =
        was.blocks().filter_map(|(id, b)| Some((id, b, *labels.get(&id)?))).filter(|(_, b, l)| b.label != **l).collect();
    let after = after_blocks(was);
    for (id, b, to) in &moved {
        if let Some(items) = after.get(id) {
            let words: Vec<String> = items.iter().map(|a| a.words().english()).collect();
            lines.push(format!("{tag}: {} after {} \u{2192} after {to}", words.join(", "), b.label));
        }
    }
    lines.extend(moved.iter().filter(|(_, b, _)| b.marker).map(|(_, b, to)| format!("{tag}: marker on {} \u{2192} on {to}", b.label)));
    lines.extend(moved.iter().filter(|(_, b, _)| b.part.is_some()).map(|(_, b, to)| format!("{tag}: part of {} \u{2192} {to}", b.label)));
    lines.extend(moved.iter().filter(|(_, b, _)| !b.levels.is_empty()).map(|(_, b, to)| format!("{tag}: level labels of {} \u{2192} {to}", b.label)));
    lines.extend(moved.iter().filter(|(_, b, _)| b.fuse().is_some()).map(|(_, b, to)| format!("{tag}: rating of {} \u{2192} {to}", b.label)));
    for (n, j) in &was.jumper_bars {
        let before = was.positions_of(j).text();
        let mut lost: Vec<&str> = Vec::new();
        for e in &j.ends {
            if let Some((_, b)) = was.blocks().find(|(id, _)| *id == e.item && !labels.contains_key(id))
                && !lost.contains(&b.label.as_str())
            {
                lost.push(b.label.as_str());
            }
        }
        let lost = lost.join(", ");
        let Some(k) = now.jumper_bars.get(n) else {
            lines.push(format!("{tag}: jumper bar {before} removed ({lost} {why})"));
            continue;
        };
        if !lost.is_empty() {
            lines.push(format!("{tag}: jumper bar {before} leaves {lost} {why}"));
        }
        let text = now.positions_of(k).text();
        if text != before {
            lines.push(format!("{tag}: jumper bar {before} \u{2192} {text}"));
        }
    }
    lines
}
