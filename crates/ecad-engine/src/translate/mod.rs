//! Translating a canvas commit into an ECAD transaction.
//!
//! The owner compares the engine's drawing with the last projection it wrote, classifies every
//! difference using the handle map and the engine's provenance records, applies the movement
//! policy (M1 reroute, M2 connected equipment, M3 deliberate reconnection) and the copy
//! policy (whole components are copied independently), and returns ops. Anything it cannot
//! classify is refused, never dropped.
//!
//! # Cost
//! Previews of the proposed ops run in place on the live document ([`Ledger::with_applied`]:
//! applied, checked where they touched it, read, rolled back), never on a copy, and the movement
//! policy goes only through the conductors the ops could have moved ([`Scope`]). Apart from the
//! per-page drawing comparison, a translation costs in proportion to what the edit touched.

mod locked;
pub(crate) mod oops;
mod pieces;
mod single_line;
use crate::ProjectError;
use ecad_electrical::pages::erase::{erase_routes, merge_route_edits, set_route};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ecad_canvas::doc::{Drawing, Entity, Handle, NamedList};
use ecad_canvas::ext::{Provenance, Source};
use ecad_model::connectivity::derive::{connection_point_position, connection_point_positions};
use ecad_model::objects::panel_labels::LabelKey;
use ecad_model::{
    AidId, ConnectionPoint, ConnectionPointId, Definition, DefinitionId, Device, DeviceId, Document, End, Form, IdAllocator, Item, ItemId, ItemKind,
    Ledger, Op, PageId, PlacedImage, PlacedImageId, Primitive, Pt, Representation, RepresentationId, Route, RouteEnd, RouteId, Subject,
};

use crate::convert::{ECAD_PREFIX, MARKER_LAYER, item_from, marker_entity, marker_position};
use crate::panel::draw::PanelObject;
use crate::project::{ClipSnapshot, HandleMap, Mapped};
use {
    ecad_electrical::wires::label_rule::ShownOnce, ecad_electrical::wires::label_rule::first_near, ecad_electrical::wires::labels::path_vertices,
    ecad_electrical::wires::on_wire, ecad_electrical::wires::placing::on_route_of, ecad_electrical::wires::placing::route_at,
    ecad_electrical::wires::routes::route_item,
};

/// Everything the translation reads. The ledger is borrowed mutably only to preview proposed
/// ops in place ([`Ledger::with_applied`]); the translation never changes it.
pub(crate) struct Ctx<'a> {
    pub ledger: &'a mut Ledger,
    pub page: PageId,
    /// The wires of what moved are drawn again to fit ([`ecad_electrical::wires::grab`]), not only taken along at their ends.
    pub grab: bool,
    /// The ops the transaction starts with, such as the one that makes `page`.
    pub before: Vec<Op>,
    pub map: &'a HandleMap,
    pub last: &'a Drawing,
    pub now: &'a Drawing,
    pub provenance: &'a [Provenance],
    pub clips: &'a BTreeMap<u64, ClipSnapshot>,
    pub ids: &'a mut IdAllocator,
    pub tol: f64,
    /// The command that drew this.
    pub command: &'a str,
    /// Tag numbers for copied devices, caught up with the ledger before the edit.
    pub tags: &'a mut ecad_electrical::devices::tags::TagHigh,
}

/// The command that draws a revision cloud.
const REVISION_CLOUD: &str = "revcloud";

/// The History label of a symbol's tag or label moved on its own.
pub(crate) const MOVE_TEXT: &str = "Move text";
/// The label of a contact table dragged as one object.
pub(crate) const MOVE_TABLE: &str = "Move contact table";
/// The History label of a wire label moved along its wire.
pub(crate) const MOVE_PANEL_LABEL: &str = "Move panel label";
pub(crate) const DELETE_PANEL_LABEL: &str = "Delete panel label";
pub(crate) const MOVE_WIRE_LABEL: &str = "Move wire label";
pub(crate) const CHANGE_IMAGE: &str = "Change image";
pub(crate) const COPY_IMAGE: &str = "Copy image";
pub(crate) const DELETE_IMAGE: &str = "Delete image";

/// The result: ops plus the handles of objects the engine created.
#[derive(Debug, Default)]
pub(crate) struct Translation {
    pub ops: Vec<Op>,
    pub new_items: Vec<(ItemId, Handle)>,
    pub new_markers: Vec<((RepresentationId, ConnectionPointId), Handle)>,
    pub new_images: Vec<(PlacedImageId, Handle)>,
    /// Handles whose geometry the owner changed beyond what the engine committed (M2, M3).
    pub amended: BTreeSet<Handle>,
    pub summary: String,
    /// The step's History label when the edit has one of its own (a text moved on its own); else the command's.
    pub label: Option<&'static str>,
    /// Lines to echo after the commit (for example why a wire end was not connected).
    pub notes: Vec<String>,
    /// The device symbols pasted from another page: their devices are proposed this page's function and location.
    pub arrived: Vec<(DeviceId, RepresentationId)>,
}

/// Whether a named list changed; after a paste, more than by what was added at its end.
fn list_changed<T: PartialEq>(last: &NamedList<T>, now: &NamedList<T>, pasted: bool) -> bool {
    if pasted { !last.iter().eq(now.iter().take(last.len())) } else { last != now }
}

/// Parts of the drawing outside model-space entities that ECAD pages do not record yet. A change
/// to any of them is refused. A paste (`pasted`) brings what its shapes use and this page has not: a symbol's block, a text
/// style, a line type. That is no change; the page's own are still compared.
fn table_changes(last: &Drawing, now: &Drawing, pasted: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    let user_groups = |d: &Drawing| d.groups.iter().filter(|g| !g.name.starts_with(ECAD_PREFIX)).cloned().collect::<Vec<_>>();
    let blocks = if pasted { last.blocks.iter().any(|(name, b)| now.blocks.get(name) != Some(b)) } else { last.blocks != now.blocks };
    let checks: [(&'static str, bool); 5] = [
        ("layers", list_changed(&last.layers, &now.layers, pasted)),
        ("linetypes", list_changed(&last.linetypes, &now.linetypes, pasted)),
        ("text styles", list_changed(&last.text_styles, &now.text_styles, pasted)),
        ("block definitions", blocks),
        ("groups", user_groups(last) != user_groups(now)),
    ];
    for (name, changed) in checks {
        if changed {
            out.push(name);
        }
    }
    out
}

fn entities(d: &Drawing) -> (Vec<Handle>, HashMap<Handle, &Arc<Entity>>) {
    let order: Vec<Handle> = d.model.iter().map(|e| e.handle).collect();
    (order, d.model.iter().map(|e| (e.handle, e)).collect())
}

/// Apply `ops` to the live document in place, check what they touched, run `read` on the result
/// and roll back. Errors are those a commit of `ops` would report.
///
/// The check is scoped to what `ops` touch (plus the full check in verify mode). On an already
/// invalid document the earlier full-check preview could refuse where this one accepts; a
/// committed document is always valid, so that cannot happen here.
fn preview<R>(ledger: &mut Ledger, ops: &[Op], read: impl FnOnce(&Document) -> R) -> Result<R, ProjectError> {
    ledger.with_applied(ops, read).map_err(ProjectError::from)
}

/// The terminal shown at `at` on `page`, if any.
pub(crate) fn connection_point_at(doc: &Document, page: PageId, at: Pt, tol: f64) -> Option<ConnectionPointId> {
    first_near(&connection_point_positions(doc, page), at, tol)
}

/// What a set of proposed ops could move on a page, worked out on the document before them.
///
/// # Semantics
/// A route can get a movement change only if one of its ends lands on a connection point
/// whose shown position changed, one of its ends moved or is fresh, or it lands on a
/// route the ops changed (a T whose route moved away). So:
/// - `connection_points`: every connection point whose position on the page the ops could change: those
///   of every device and reference arrow whose representation on the page the ops link, unlink or change (as
///   recorded in the ops, before and after), or whose page item they change or remove. Points the
///   ops create have no earlier position, so never count as moved.
/// - `routes`: every route the ops could change (its representation or its item changed, or the
///   route itself added, removed or changed).
///
/// Op kinds a translation does not produce make the scope the whole document, which is exactly
/// the earlier behaviour: `AddPage`, `RemovePage`, `AddLayer`, `RemoveLayer`, `DeleteDevice`,
/// `RemoveConnectionPoint`, the wire and cable ops, `SetProperty`, `RemoveDefinition`,
/// `SetProjectSettings`, `NameVersion`, `UnnameVersion`, and `CreateDevice`, `AddConnectionPoint` or
/// `EmbedDefinition` of an ID the document already has.
#[derive(Debug, Default)]
struct Scope {
    connection_points: BTreeSet<ConnectionPointId>,
    routes: BTreeSet<RouteId>,
}

impl Scope {
    fn of(doc: &Document, page: PageId, ops: &[Op]) -> Scope {
        let mut s = Scope::default();
        let mut devices: BTreeSet<DeviceId> = BTreeSet::new();
        let mut note = |r: &Representation, s: &mut Scope| {
            if r.page != page {
                return;
            }
            match r.subject {
                Subject::Device(c) => {
                    devices.insert(c);
                    s.connection_points.extend(r.connection_points.keys().copied());
                }
                Subject::Route(x) => {
                    s.routes.insert(x);
                }
                // A reference arrow's point moves with it, as a device's do.
                Subject::Aid(a) => s.connection_points.extend(doc.connection_points_of(a).map(|(t, _)| t)),
                // A cable reference places its cores' named points.
                Subject::Cable(_) => s.connection_points.extend(r.connection_points.keys().copied()),
                Subject::Wire(_) => {}
            }
        };
        for op in ops {
            match op {
                Op::ModifyItem { id, .. } | Op::RemoveItem { id, .. } => {
                    if let Some((_, r)) = doc.representation_of_item(*id) {
                        note(r, &mut s);
                    }
                }
                // A new item is shown only through a representation op, noted below.
                Op::AddItem { .. } => {}
                Op::LinkRepresentation { rep, .. } | Op::UnlinkRepresentation { rep, .. } => note(rep, &mut s),
                Op::ModifyRepresentation { before, after, .. } => {
                    note(before, &mut s);
                    note(after, &mut s);
                }
                Op::AddRoute { id, .. } | Op::RemoveRoute { id, .. } | Op::ModifyRoute { id, .. } => {
                    s.routes.insert(*id);
                }
                // An image carries nothing with it.
                Op::CreatePlacedImage { .. } | Op::ModifyPlacedImage { .. } | Op::DeletePlacedImage { .. } => {}
                // New objects; a definition the document lacks cannot be shown by anything in it.
                Op::CreateDevice { id, .. } if !doc.devices().contains_key(id) => {}
                Op::AddConnectionPoint { id, .. } if !doc.connection_points().contains_key(id) => {}
                Op::EmbedDefinition { id, .. } if !doc.definitions().contains_key(id) => {}
                _ => return Scope::everything(doc),
            }
        }
        for c in devices {
            s.connection_points.extend(doc.connection_points_of(c).map(|(t, _)| t));
        }
        s
    }

    fn everything(doc: &Document) -> Scope {
        Scope { connection_points: doc.connection_points().keys().copied().collect(), routes: doc.routes().keys().copied().collect() }
    }
}

/// What [`movement`] needs from the document before the ops: positions of the scope's connection
/// points and the end points of the scope's routes.
struct Earlier {
    positions: BTreeMap<ConnectionPointId, Option<Pt>>,
    /// A route's first and last point, `None` when there was no such route.
    routes: BTreeMap<RouteId, Option<[Pt; 2]>>,
}

/// A wire's line stays one open line.
pub(crate) const ROUTE_SHAPE: &str = "a wire's line stays one open line; draw a new wire instead";

/// What a route end at `at` lands on now: the connection point `found` there,
/// else the interior of another route on `page` (a T), else nothing.
pub(crate) fn landing(doc: &Document, page: PageId, r: RouteId, at: Pt, found: Option<ConnectionPointId>) -> RouteEnd {
    if let Some(t) = found {
        return RouteEnd::Point(t);
    }
    let interior = route_at(doc, page, at, on_wire(doc), Some(r)).filter(|on| {
        doc.routes().get(&on.route).and_then(Route::end_points).is_some_and(|[f, l]| !f.near(on.at, on_wire(doc)) && !l.near(on.at, on_wire(doc)))
    });
    match interior {
        Some(on) => RouteEnd::On { route: on.route, at },
        None => RouteEnd::Free,
    }
}

/// Path `p` through `points` instead, keeping its kind (a line stays a line).
pub(crate) fn drawn_as(p: &Primitive, points: &[Pt]) -> Primitive {
    match (p, points) {
        (Primitive::Line { .. }, [a, b]) => Primitive::Line { a: *a, b: *b },
        _ => Primitive::Polyline { vertices: points.to_vec(), closed: false, bulges: ecad_model::Bulges::STRAIGHT },
    }
}

/// The text a move of `changed` dragged, and by how much: every changed handle is a text of one symbol (its tag
/// block's lines, or one of its labels) moved by the same step; `None` for anything else.
fn dragged_text(
    cx: &Ctx<'_>, changed: &[Handle], before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>,
) -> Option<(RepresentationId, ecad_electrical::devices::texts::TextOf, Pt)> {
    use ecad_electrical::devices::texts::TextOf;
    let insert = |m: &HashMap<Handle, &Arc<Entity>>, h: &Handle| match &m.get(h)?.kind {
        ecad_canvas::doc::EntityKind::Text(t) => Some(Pt::new(t.insert.x, t.insert.y)),
        _ => None,
    };
    let mut found: Option<(RepresentationId, TextOf, Pt)> = None;
    for h in changed {
        let (rid, of) = cx.map.tag_text_of(*h)?;
        let (a, b) = (insert(before, h)?, insert(after, h)?);
        let by = Pt::new(b.x - a.x, b.y - a.y);
        // A tag block's lines move as the tag; a fuse terminal's rating moves on its own (a motor's rating line, which
        // has no place of its own, moves its tag).
        let own_rating = of == TextOf::Rating
            && cx
                .ledger
                .document()
                .representations()
                .get(&rid)
                .is_some_and(|r| ecad_electrical::devices::texts::shows_own_rating(cx.ledger.document(), r));
        let of = if matches!(of, TextOf::ConnectionPoint(_)) || own_rating { of } else { TextOf::Tag };
        match found {
            None => found = Some((rid, of, by)),
            Some((r0, o0, b0)) if r0 == rid && o0 == of && (b0.x - by.x).abs() < 1e-9 && (b0.y - by.y).abs() < 1e-9 => {}
            Some(_) => return None,
        }
    }
    found.filter(|(_, _, by)| by.is_finite() && (by.x != 0.0 || by.y != 0.0))
}

/// The one reference text an edit moved on its own, and by how much: the place under a contact, or a continuation arrow's.
fn dragged_reference(
    cx: &Ctx<'_>, changed: &[Handle], before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>,
) -> Option<(RepresentationId, Pt)> {
    let [h] = changed else { return None };
    let (rep, _) = cx.map.reference_text_of(cx.ledger.document(), *h)?;
    let at = |m: &HashMap<Handle, &Arc<Entity>>| match &m.get(h)?.kind {
        ecad_canvas::doc::EntityKind::Text(t) => Some(Pt::new(t.insert.x, t.insert.y)),
        _ => None,
    };
    let (a, b) = (at(before)?, at(after)?);
    let by = Pt::new(b.x - a.x, b.y - a.y);
    (by.is_finite() && (by.x != 0.0 || by.y != 0.0)).then_some((rep, by))
}

/// A wire label dragged on its own: every changed handle is a part of one label, all moved by the same distance. The
/// line's representation, the label's number on it and that distance.
fn dragged_wire_label(
    cx: &Ctx<'_>, changed: &[Handle], before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>,
) -> Option<(RepresentationId, Option<usize>, Pt)> {
    use ecad_canvas::doc::EntityKind as K;
    let at = |m: &HashMap<Handle, &Arc<Entity>>, h: &Handle| match &m.get(h)?.kind {
        K::Text(t) => Some(Pt::new(t.insert.x, t.insert.y)),
        K::Line(l) => Some(Pt::new(l.a.x, l.a.y)),
        _ => None,
    };
    let mut found: Option<(RepresentationId, Option<usize>, Pt)> = None;
    for h in changed {
        let (rid, number) = cx.map.label_rep(*h)?;
        let (a, b) = (at(before, h)?, at(after, h)?);
        let by = Pt::new(b.x - a.x, b.y - a.y);
        match found {
            None => found = Some((rid, number, by)),
            Some((r0, n0, b0)) if r0 == rid && n0 == number && (b0.x - by.x).abs() < 1e-9 && (b0.y - by.y).abs() < 1e-9 => {}
            Some(_) => return None,
        }
    }
    found.filter(|(_, _, by)| by.is_finite() && (by.x != 0.0 || by.y != 0.0))
}

/// How far text `h` was moved, turned or resized by nothing else.
fn moved_by(h: Handle, before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>) -> Option<Pt> {
    use ecad_canvas::doc::EntityKind as K;
    let (K::Text(a), K::Text(b)) = (&before.get(&h)?.kind, &after.get(&h)?.kind) else { return None };
    let by = Pt::new(b.insert.x - a.insert.x, b.insert.y - a.insert.y);
    (by.is_finite() && a.rotation == b.rotation && a.height == b.height && a.value == b.value).then_some(by)
}

/// A head's contact table dragged as one object: every changed handle is a part of the same head's table, all moved by
/// the same distance. The head and that distance.
fn dragged_table(
    cx: &Ctx<'_>, changed: &[Handle], before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>,
) -> Option<(RepresentationId, Pt)> {
    use ecad_canvas::doc::EntityKind as K;
    let at = |m: &HashMap<Handle, &Arc<Entity>>, h: &Handle| match &m.get(h)?.kind {
        K::Text(t) => Some(Pt::new(t.insert.x, t.insert.y)),
        K::Line(l) => Some(Pt::new(l.a.x, l.a.y)),
        _ => None,
    };
    let doc = cx.ledger.document();
    let mut found: Option<(RepresentationId, Pt)> = None;
    for h in changed {
        let (rid, _) = cx.map.device_reference_part(*h)?;
        let head = ecad_electrical::references::devices::classify::class_in(doc, rid)
            .is_some_and(|(_, c)| c == ecad_electrical::references::devices::classify::Class::Head);
        if !head {
            return None;
        }
        let (a, b) = (at(before, h)?, at(after, h)?);
        let by = Pt::new(b.x - a.x, b.y - a.y);
        match found {
            None => found = Some((rid, by)),
            Some((r0, b0)) if r0 == rid && (b0.x - by.x).abs() < 1e-9 && (b0.y - by.y).abs() < 1e-9 => {}
            Some(_) => return None,
        }
    }
    // The whole table, never one of its parts alone.
    let whole = found.is_some_and(|(rid, _)| (0u32..).map_while(|i| cx.map.reference(rid, i)).count() == changed.len());
    found.filter(|(_, by)| whole && by.is_finite() && (by.x != 0.0 || by.y != 0.0))
}

pub(crate) fn translate(cx: &mut Ctx<'_>) -> Result<Translation, ProjectError> {
    let pasted = cx.provenance.iter().any(|p| matches!(p.source, Source::Clipboard { .. }));
    let changed_tables = table_changes(cx.last, cx.now, pasted);
    if !changed_tables.is_empty() {
        return Err(ProjectError::refused(format!("changes to {} are not recorded on ECAD pages yet", changed_tables.join(", "))));
    }
    let (_, before) = entities(cx.last);
    let (now_order, after) = entities(cx.now);
    let mut t = Translation { ops: std::mem::take(&mut cx.before), ..Translation::default() };
    let mut reps: BTreeMap<RepresentationId, Representation> = BTreeMap::new();
    let rep = |reps: &mut BTreeMap<RepresentationId, Representation>, id: RepresentationId, doc: &Document| -> Result<(), ProjectError> {
        if let std::collections::btree_map::Entry::Vacant(e) = reps.entry(id) {
            e.insert(doc.representations().get(&id).cloned().ok_or(ProjectError::refused("representation missing"))?);
        }
        Ok(())
    };
    let mut counts = [0usize; 4]; // added, modified, removed, copied components
    // Whether an object with a meaning (an item of a representation, a terminal marker) was removed.
    let mut linked_removed = false;
    // Whether such an object was changed in place (BREAK and TRIM keep the handle).
    let mut linked_changed = false;

    // Removed and changed entities.
    let mut removed: Vec<(Handle, &Arc<Entity>)> = before.iter().filter(|(h, _)| !after.contains_key(h)).map(|(h, e)| (*h, *e)).collect();
    removed.sort_by_key(|(h, _)| *h);

    // Computed parts of a traditional-view cable (core labels at the slash, reference flags)
    // are left out of an edit that also touches other objects: a window selection
    // round a labelled cable moves, copies or erases the rest, and the parts are drawn again from
    // the document. An edit of nothing but such parts is refused.
    let prov: HashMap<Handle, (Source, u32)> = cx.provenance.iter().map(|p| (p.new, (p.source, p.batch))).collect();
    // Wire labels are left out the same way: drawn again from the document.
    // Device cross-references too.
    let drawn = |map: &HandleMap, h: Handle| {
        matches!(map.get(h), Some(Mapped::Fan(k)) if !map.is_fan(k))
            || matches!(map.get(h), Some(Mapped::Label(_) | Mapped::DeviceReference(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_)))
    };
    // Device tag texts and terminal labels are left out the same way when changed or
    // copied with other objects; erasing one erases its symbol (below).
    let tag_text = |map: &HandleMap, h: Handle| matches!(map.get(h), Some(Mapped::Tag(_)));
    let copied_source = |h: &Handle, f: &dyn Fn(&HandleMap, Handle) -> bool| match prov.get(h).map(|(s, _)| s) {
        Some(Source::Entity(s)) => f(cx.map, *s),
        Some(Source::Clipboard { serial, handle }) => cx.clips.get(serial).is_some_and(|c| f(&c.map, *handle)),
        None => false,
    };
    let copied_drawn = |h: &Handle| copied_source(h, &|m, x| drawn(m, x) || tag_text(m, x));
    let changed_handles: Vec<Handle> =
        before.iter().filter(|(h, old)| after.get(h).is_some_and(|new| !Arc::ptr_eq(old, new) && ****old != ***new)).map(|(h, _)| *h).collect();
    let added_handles: Vec<Handle> = now_order.iter().copied().filter(|h| !before.contains_key(h)).collect();
    let skipped: BTreeSet<Handle> = removed
        .iter()
        .map(|(h, _)| *h)
        .chain(changed_handles.iter().copied())
        .filter(|h| drawn(cx.map, *h))
        .chain(changed_handles.iter().copied().filter(|h| tag_text(cx.map, *h)))
        // A jumper bar's line moved or copied with other objects is drawn again from its jumper bar.
        .chain(changed_handles.iter().copied().filter(|h| matches!(cx.map.get(*h), Some(Mapped::JumperBar(..)))))
        .chain(added_handles.iter().copied().filter(|h| copied_source(h, &|m, x| matches!(m.get(x), Some(Mapped::JumperBar(..))))))
        // So is a symbol link's line, from its device's symbols.
        .chain(changed_handles.iter().copied().filter(|h| matches!(cx.map.get(*h), Some(Mapped::SymbolLink(..)))))
        .chain(added_handles.iter().copied().filter(|h| copied_source(h, &|m, x| matches!(m.get(x), Some(Mapped::SymbolLink(..))))))
        .chain(added_handles.iter().copied().filter(|h| copied_drawn(h)))
        .collect();
    // One symbol's tag or label moved on its own (dragged, or MOVE on the selected text): it snaps to the nearest
    // anchor of its symbol when dropped near one, else stays where it was dropped (`textplace`).
    if removed.is_empty()
        && added_handles.is_empty()
        && let Some(d) = dragged_text(cx, &changed_handles, &before, &after)
    {
        let (rid, of, by) = d;
        let doc = cx.ledger.document();
        let found = ecad_electrical::styles::commands::text_places::dragged(doc, rid, of, by, &crate::styles::draw::LOOK)
            .map_err(|e| ProjectError::refused(e.to_string()))?;
        if let Some((op, label)) = found {
            t.ops.push(op);
            t.summary = label;
            t.label = Some(MOVE_TEXT);
        }
        t.amended.extend(changed_handles.iter().copied());
        return Ok(t);
    }
    // So does a reference under a contact or at an arrow, where it is dropped.
    if removed.is_empty()
        && added_handles.is_empty()
        && let Some((rid, by)) = dragged_reference(cx, &changed_handles, &before, &after)
    {
        let doc = cx.ledger.document();
        let found = ecad_electrical::styles::commands::text_places::reference_dragged(doc, rid, by, &crate::styles::draw::LOOK)
            .map_err(|e| ProjectError::refused(e.to_string()))?;
        if let Some((op, label)) = found {
            t.ops.push(op);
            t.summary = label;
            t.label = Some(MOVE_TEXT);
        }
        t.amended.extend(changed_handles.iter().copied());
        return Ok(t);
    }
    // A wire label dragged on its own: it goes to the nearest place on its straight (`textplace`), stays on it, and keeps
    // that place while the wire is drawn again.
    if removed.is_empty()
        && added_handles.is_empty()
        && let Some((rid, number, by)) = dragged_wire_label(cx, &changed_handles, &before, &after)
    {
        let doc = cx.ledger.document();
        let label = crate::wires::draw::labels_on_page(doc, cx.page)
            .into_iter()
            .find(|l| l.rep == rid && l.which.number() == number)
            .ok_or(ProjectError::refused("That wire label is not drawn."))?;
        let to = Pt::new(label.at.x + by.x, label.at.y + by.y);
        let on = |r: &ecad_model::Route| r.point_at(label.slid(r, to)?.0).map(|(_, _, p)| p);
        let to = label.route(doc).and_then(on).unwrap_or(to);
        if let Some(op) = ecad_electrical::styles::commands::text_places::wire_label_op(doc, rid, label.which, Some(to))
            .map_err(|e| ProjectError::refused(e.to_string()))?
        {
            t.ops.push(op);
            t.summary = MOVE_WIRE_LABEL.to_string();
            t.label = Some(MOVE_WIRE_LABEL);
        }
        t.amended.extend(changed_handles.iter().copied());
        return Ok(t);
    }
    // A cable's length dragged on its own: it goes beside the nearest place on its cores (`textplace`).
    if removed.is_empty()
        && added_handles.is_empty()
        && let [h] = changed_handles.as_slice()
        && let Some(cable) = cx.map.length_of(*h)
        && let Some(by) = moved_by(*h, &before, &after)
    {
        use ecad_electrical::styles::commands::text_places::{MOVE_CABLE_LENGTH, cable_length_ops};
        let (doc, look) = (cx.ledger.document(), &crate::styles::draw::LOOK);
        let now = ecad_electrical::cables::layout::length_place(doc, cx.page, cable, look);
        let to = now.map(|(at, _)| Pt::new(at.x + by.x, at.y + by.y));
        t.ops = cable_length_ops(doc, cx.page, cable, to, look).map_err(|e| ProjectError::refused(e.to_string()))?;
        t.summary = MOVE_CABLE_LENGTH.to_string();
        t.label = Some(MOVE_CABLE_LENGTH);
        t.amended.insert(*h);
        return Ok(t);
    }
    // A contact table dragged as one object: it keeps that place (`mirrormove` at its new top).
    if removed.is_empty()
        && added_handles.is_empty()
        && let Some((head, by)) = dragged_table(cx, &changed_handles, &before, &after)
    {
        let doc = cx.ledger.document();
        let Some(Subject::Device(c)) = doc.representations().get(&head).map(|r| r.subject) else {
            return Err(ProjectError::refused(ecad_electrical::references::devices::read::TABLE_DERIVED));
        };
        let dev = ecad_electrical::references::devices::classify::device(doc, c);
        let mut places = ecad_electrical::references::devices::places::Places::new(doc);
        let top = crate::references::draw::devices::table(doc, &mut places, &dev)
            .map(|tb| tb.top)
            .ok_or(ProjectError::refused(ecad_electrical::references::devices::read::TABLE_DERIVED))?;
        let m = ecad_electrical::references::commands::devices::plan_mirrormove(doc, c, Some(Pt::new(top.x + by.x, top.y + by.y)), None)
            .map_err(|e| ProjectError::refused(e.to_string()))?;
        t.ops.extend(m.ops);
        t.summary = m.message;
        t.label = Some(MOVE_TABLE);
        t.amended.extend(changed_handles.iter().copied());
        return Ok(t);
    }
    // The sheet frame is left out of an edit of other objects too, and drawn again;
    // its copies are dropped. An edit of nothing but the frame is refused.
    let frame = |m: &HandleMap, h: Handle| matches!(m.get(h), Some(Mapped::Frame(_)));
    let framed: BTreeSet<Handle> = removed
        .iter()
        .map(|(h, _)| *h)
        .chain(changed_handles.iter().copied())
        .filter(|h| frame(cx.map, *h))
        .chain(added_handles.iter().copied().filter(|h| copied_source(h, &frame)))
        .collect();
    let touched = removed.len() + changed_handles.len() + added_handles.len();
    let stay = locked::stay(cx, changed_handles.iter().filter_map(|h| after.get(h).map(|e| (*h, &***e))));
    if !stay.symbols.is_empty() {
        let alone = framed.iter().chain(&skipped).chain(&stay.shapes).collect::<BTreeSet<_>>().len() >= touched;
        let says = ecad_electrical::symbols::lock::stayed(cx.ledger.document(), &stay.symbols, alone);
        if alone {
            return Err(ProjectError::refused(says));
        }
        t.notes.push(says);
        t.amended.extend(stay.shapes.iter().copied());
    }
    if !framed.is_empty() && framed.len() + skipped.len() >= touched {
        return Err(ProjectError::refused(ecad_electrical::pages::frames::DERIVED));
    }
    let skipped: BTreeSet<Handle> = skipped.into_iter().chain(framed).collect();
    if !skipped.is_empty() && skipped.len() == touched {
        let tags_only = skipped.iter().all(|h| tag_text(cx.map, *h) || copied_source(h, &tag_text));
        let label = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::Label(_)));
        let labels_only = skipped.iter().all(|h| label(cx.map, *h) || copied_source(h, &label));
        let reference = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::DeviceReference(_)));
        let references_only = skipped.iter().all(|h| reference(cx.map, *h) || copied_source(h, &reference));
        let jumper_bar = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::JumperBar(..)));
        if skipped.iter().all(|h| jumper_bar(cx.map, *h) || copied_source(h, &jumper_bar)) {
            return Err(ProjectError::refused(ecad_electrical::terminal_strips::jumper_bars::JUMPER_BAR_DERIVED));
        }
        let link = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::SymbolLink(..)));
        if skipped.iter().all(|h| link(cx.map, *h) || copied_source(h, &link)) {
            return Err(ProjectError::refused(ecad_electrical::devices::commands::symbol_links::LINK_DERIVED));
        }
        // A T's dot alone.
        let tee = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::Tee(_)));
        if skipped.iter().all(|h| tee(cx.map, *h) || copied_source(h, &tee)) {
            return Err(ProjectError::refused(ecad_electrical::wires::TEE_DERIVED));
        }
        let end_name = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::EndName(_)));
        if skipped.iter().all(|h| end_name(cx.map, *h) || copied_source(h, &end_name)) {
            return Err(ProjectError::refused(ecad_electrical::wires::END_NAME_DERIVED));
        }
        let order = |m: &HandleMap, x: Handle| matches!(m.get(x), Some(Mapped::WireOrder(_)));
        if skipped.iter().all(|h| order(cx.map, *h) || copied_source(h, &order)) {
            return Err(ProjectError::refused(ecad_electrical::wires::ORDER_DERIVED));
        }
        return Err(ProjectError::refused(if tags_only {
            ecad_electrical::devices::TAG_DERIVED
        } else if labels_only {
            ecad_electrical::wires::LABEL_DERIVED
        } else if references_only {
            {
                // A copy's handle is not mapped: its source says whether it is a table.
                let source = |h: &Handle| match prov.get(h).map(|(s, _)| s) {
                    Some(Source::Entity(s)) => cx.map.get(*s),
                    Some(Source::Clipboard { serial, handle }) => cx.clips.get(serial).and_then(|c| c.map.get(*handle)),
                    None => None,
                };
                crate::references::draw::devices::refusal(cx.ledger.document(), skipped.iter().find_map(|h| cx.map.get(*h).or_else(|| source(h))))
            }
        } else {
            crate::cables::views::DRAWN_REFUSED
        }));
    }
    // Reference texts erased: each erases its reference, after the loop.
    let mut erased_references: Vec<RepresentationId> = Vec::new();
    let mut erased_jumper_bars: BTreeSet<(ecad_model::DeviceId, u32)> = BTreeSet::new();
    let mut erased_links: BTreeSet<(ecad_model::DeviceId, u32)> = BTreeSet::new();
    // Panel labels deleted, and dragged with what of each moved.
    let mut erased_labels: BTreeSet<LabelKey> = BTreeSet::new();
    let mut dragged_labels: BTreeMap<LabelKey, Vec<Handle>> = BTreeMap::new();
    for (h, _) in &removed {
        match cx.map.get(*h) {
            Some(Mapped::Item(id)) => {
                let item = cx.ledger.document().items().get(&id).cloned().ok_or(ProjectError::refused("mapped item missing"))?;
                if let Some((rid, r)) = cx.ledger.document().representation_of_item(id) {
                    linked_removed |= r.role != ecad_model::Role::RevisionCloud;
                    rep(&mut reps, rid, cx.ledger.document())?;
                    if let Some(r) = reps.get_mut(&rid) {
                        r.items.retain(|i| *i != id);
                    }
                }
                t.ops.push(Op::RemoveItem { id, item });
                counts[2] += 1;
            }
            // Left out (above); drawn again from the document.
            Some(Mapped::Fan(_) | Mapped::Label(_) | Mapped::DeviceReference(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_))
                if skipped.contains(h) => {}
            Some(Mapped::Label(_)) => return Err(ProjectError::refused(ecad_electrical::wires::LABEL_DERIVED)),
            Some(Mapped::Tee(_)) => return Err(ProjectError::refused(ecad_electrical::wires::TEE_DERIVED)),
            Some(Mapped::EndName(_)) => return Err(ProjectError::refused(ecad_electrical::wires::END_NAME_DERIVED)),
            Some(Mapped::WireOrder(_)) => return Err(ProjectError::refused(ecad_electrical::wires::ORDER_DERIVED)),
            Some(Mapped::Panel(PanelObject::Label(k))) => {
                erased_labels.insert(k);
            }
            Some(Mapped::Panel(_)) => return Err(ProjectError::refused(ecad_electrical::panel::PANEL_DERIVED)),
            Some(m @ Mapped::DeviceReference(_)) => {
                return Err(ProjectError::refused(crate::references::draw::devices::refusal(cx.ledger.document(), Some(m))));
            }
            // A fan is a view, not an object; it cannot be erased.
            Some(Mapped::Fan(k)) => return Err(ProjectError::refused(crate::cables::views::refusal(cx.map, k))),
            Some(Mapped::RefText(rid)) => erased_references.push(rid),
            // Erasing a jumper bar's line deletes the jumper bar (and its own part keys).
            Some(Mapped::JumperBar(c, n)) => {
                erased_jumper_bars.insert((c, n));
            }
            // Erasing a symbol link's line unlinks its symbols.
            Some(Mapped::SymbolLink(c, g)) => {
                erased_links.insert((c, g));
            }
            Some(Mapped::Frame(_)) => {}
            Some(Mapped::Image(id)) => {
                let placed = placed_image(cx.ledger.document(), id)?.clone();
                t.ops.push(Op::DeletePlacedImage { id, placed: Box::new(placed) });
                counts[2] += 1;
            }
            // Erasing a device's tag text or terminal label erases that symbol.
            Some(Mapped::Tag(rid)) => erased_references.push(rid),
            Some(Mapped::Marker(rid, term)) => {
                linked_removed = true;
                rep(&mut reps, rid, cx.ledger.document())?;
                if let Some(r) = reps.get_mut(&rid) {
                    r.connection_points.remove(&term);
                }
            }
            None => {}
        }
    }
    // Erasing a reference's text erases the reference: its point goes too, unless
    // it was erased with it, and the emptied representation is removed below.
    // One edit per strip: its erased jumper bars, with their own parts, go.
    let mut by_strip: std::collections::BTreeMap<ecad_model::DeviceId, Vec<u32>> = std::collections::BTreeMap::new();
    t.ops.extend(ecad_electrical::devices::commands::symbol_links::unlink_groups(cx.ledger.document(), &erased_links));
    for (c, n) in erased_jumper_bars {
        by_strip.entry(c).or_default().push(n);
    }
    for (c, ns) in by_strip {
        let doc = cx.ledger.document();
        let Some(d) = doc.devices().get(&c) else { continue };
        let Some(s) = d.device_type.as_strip() else { continue };
        let was = s;
        let mut s = s.clone();
        for n in ns {
            if let Some(j) = s.jumper_bars.remove(&n) {
                t.notes.push(format!(
                    "Deleted jumper bar {} {} (Hide, under Jumper bar, keeps a jumper bar and stops drawing it).",
                    ecad_electrical::devices::tags::tag_words(doc, c),
                    was.positions_of(&j).text()
                ));
            }
        }
        let after = ecad_model::Device { device_type: ecad_model::DeviceType::TerminalStrip(s), ..d.clone() };
        if after != *d {
            t.ops.push(Op::ModifyDevice { id: c, before: d.clone(), after });
        }
    }
    for rid in erased_references {
        linked_removed = true;
        rep(&mut reps, rid, cx.ledger.document())?;
        let items: Vec<ItemId> = reps.get(&rid).map(|r| r.items.clone()).unwrap_or_default();
        for id in items {
            let item = cx.ledger.document().items().get(&id).cloned().ok_or(ProjectError::refused("mapped item missing"))?;
            t.ops.push(Op::RemoveItem { id, item });
            counts[2] += 1;
            if let Some(h) = cx.map.item(id) {
                t.amended.insert(h);
            }
        }
        if let Some(r) = reps.get_mut(&rid) {
            r.items.clear();
        }
    }
    let mut changed: Vec<(Handle, &Arc<Entity>)> =
        before.iter().filter_map(|(h, old)| after.get(h).filter(|new| !Arc::ptr_eq(old, new) && **old != ***new).map(|new| (*h, *new))).collect();
    changed.sort_by_key(|(h, _)| *h);
    changed.retain(|(h, _)| !stay.shapes.contains(h));
    let cut = pieces::cut_routes(cx, changed.iter().map(|(h, _)| *h));
    for (h, new) in &changed {
        match cx.map.get(*h) {
            Some(Mapped::Item(id)) => {
                let old = cx.ledger.document().items().get(&id).cloned().ok_or(ProjectError::refused("mapped item missing"))?;
                let item = item_from(cx.ledger.document(), cx.page, new, old.order)?;
                if item.fill != old.fill {
                    // Whether a fill covers what is behind it goes by the item's order.
                    t.amended.insert(*h);
                }
                if std::mem::discriminant(&item.kind) != std::mem::discriminant(&old.kind) {
                    return Err(ProjectError::refused("an object changed kind; this is not supported on ECAD pages yet"));
                }
                if item != old {
                    // A location box stays a closed outline of three points or more.
                    if let Some(m) = ecad_electrical::locations::reshape_refusal(cx.ledger.document(), id, &item) {
                        return Err(ProjectError::refused(m));
                    }
                    linked_changed |= cx.ledger.document().representation_of_item(id).is_some_and(|(_, r)| r.role != ecad_model::Role::RevisionCloud);
                    if let Some((rid, points)) = reference_points_follow(cx.ledger.document(), id, &old, &item) {
                        rep(&mut reps, rid, cx.ledger.document())?;
                        if let Some(r) = reps.get_mut(&rid) {
                            r.connection_points.extend(points);
                        }
                    }
                    // A route's points follow its line.
                    let route = route_edit(cx.ledger.document(), id, &item).map_err(ProjectError::refused)?;
                    t.ops.push(Op::ModifyItem { id, before: old, after: item });
                    t.ops.extend(route);
                    counts[1] += 1;
                }
            }
            Some(Mapped::Fan(_) | Mapped::Label(_) | Mapped::DeviceReference(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_))
                if skipped.contains(h) => {}
            Some(Mapped::Label(_)) => return Err(ProjectError::refused(ecad_electrical::wires::LABEL_DERIVED)),
            Some(Mapped::Tee(_)) => return Err(ProjectError::refused(ecad_electrical::wires::TEE_DERIVED)),
            Some(Mapped::EndName(_)) => return Err(ProjectError::refused(ecad_electrical::wires::END_NAME_DERIVED)),
            Some(Mapped::WireOrder(_)) => return Err(ProjectError::refused(ecad_electrical::wires::ORDER_DERIVED)),
            Some(Mapped::Panel(PanelObject::Label(k))) => dragged_labels.entry(k).or_default().push(*h),
            Some(Mapped::Panel(_)) => return Err(ProjectError::refused(ecad_electrical::panel::PANEL_DERIVED)),
            Some(m @ Mapped::DeviceReference(_)) => {
                return Err(ProjectError::refused(crate::references::draw::devices::refusal(cx.ledger.document(), Some(m))));
            }
            Some(Mapped::Fan(k)) => return Err(ProjectError::refused(crate::cables::views::refusal(cx.map, k))),
            Some(Mapped::RefText(_)) => return Err(ProjectError::refused(ecad_electrical::references::cables::TEXT_DERIVED)),
            Some(Mapped::Frame(_)) => {}
            Some(Mapped::Image(id)) => {
                let doc = cx.ledger.document();
                let placed = placed_image(doc, id)?;
                let after = crate::images::draw::edited(doc, placed, new).map_err(|e| ProjectError::refused(e.to_string()))?;
                if after != *placed {
                    t.ops.push(Op::ModifyPlacedImage { id, before: Box::new(placed.clone()), after: Box::new(after) });
                    counts[1] += 1;
                }
                // Its turn is drawn from the quarter turns it is stored in.
                t.amended.insert(*h);
            }
            Some(Mapped::JumperBar(..)) if skipped.contains(h) => {}
            Some(Mapped::JumperBar(..)) => return Err(ProjectError::refused(ecad_electrical::terminal_strips::jumper_bars::JUMPER_BAR_DERIVED)),
            Some(Mapped::SymbolLink(..)) if skipped.contains(h) => {}
            Some(Mapped::SymbolLink(..)) => return Err(ProjectError::refused(ecad_electrical::devices::commands::symbol_links::LINK_DERIVED)),
            Some(Mapped::Tag(_)) if skipped.contains(h) => {}
            Some(Mapped::Tag(_)) => return Err(ProjectError::refused(ecad_electrical::devices::TAG_DERIVED)),
            Some(Mapped::Marker(rid, term)) => {
                let at = marker_position(new).ok_or(ProjectError::refused("connection point markers can only be moved"))?;
                if marker_entity(at, *h) != ***new {
                    return Err(ProjectError::refused("connection point markers can only be moved"));
                }
                rep(&mut reps, rid, cx.ledger.document())?;
                if let Some(r) = reps.get_mut(&rid) {
                    r.connection_points.insert(term, at);
                }
            }
            None => return Err(ProjectError::refused("an object this page does not know about changed")),
        }
    }

    if !erased_labels.is_empty() || !dragged_labels.is_empty() {
        let doc = cx.ledger.document();
        let page = doc.pages().get(&cx.page).ok_or(ProjectError::refused("page missing"))?;
        let mut labels = page.panel_labels.clone();
        let of_panel = |h: &Handle| matches!(cx.map.get(*h), Some(Mapped::Panel(_)));
        let only = added_handles.is_empty() && removed.iter().map(|(h, _)| h).chain(changed.iter().map(|(h, _)| h)).all(of_panel);
        for (k, moved) in &dragged_labels {
            let to = moved_text(moved, &before, &after).ok_or(ProjectError::refused(ecad_electrical::panel::PANEL_DERIVED))?;
            ecad_electrical::panel::commands::drag_label(doc, cx.page, &mut labels, *k, to)
                .ok_or(ProjectError::refused(ecad_electrical::panel::PANEL_DERIVED))?;
        }
        for k in &erased_labels {
            labels.set(*k, None);
        }
        if labels != page.panel_labels {
            t.ops.push(Op::ModifyPage { id: cx.page, before: page.clone(), after: ecad_model::Page { panel_labels: labels, ..page.clone() } });
        }
        if only {
            t.label = Some(if erased_labels.is_empty() { MOVE_PANEL_LABEL } else { DELETE_PANEL_LABEL });
        }
        counts[1] += dragged_labels.len();
        counts[2] += erased_labels.len();
    }

    // Images alone, or with others: a step that touches nothing else says what it did to them.
    let of_images = |h: &Handle| matches!(cx.map.get(*h), Some(Mapped::Image(_)));
    let image_copied = |h: &Handle| copied_source(h, &|m, x| matches!(m.get(x), Some(Mapped::Image(_))));
    if touched > 0 && removed.iter().map(|(h, _)| h).chain(changed.iter().map(|(h, _)| h)).all(of_images) && added_handles.iter().all(image_copied) {
        t.label = Some(match (removed.is_empty(), added_handles.is_empty()) {
            (false, _) => DELETE_IMAGE,
            (true, false) => COPY_IMAGE,
            (true, true) => CHANGE_IMAGE,
        });
    }

    // Added entities: with provenance (copies, pastes) or new drawing; copies of left-out parts
    // are dropped.
    let added: Vec<Handle> = added_handles.into_iter().filter(|h| !skipped.contains(h)).collect();
    let mut batches: BTreeMap<u32, Vec<(Handle, Source)>> = BTreeMap::new();
    let mut fresh_route_ends: Vec<(RouteId, End)> = Vec::new();
    // The other pieces of a wire's line cut in two.
    let mut others = Vec::new();
    for h in added {
        let piece = match after.get(&h).filter(|_| !prov.contains_key(&h)) {
            Some(e) => pieces::add_piece(cx, &cut, h, e, &mut t, &mut fresh_route_ends)?,
            None => false,
        };
        if piece {
            counts[0] += 1;
        } else {
            others.push(h);
        }
    }
    let added = others;
    // Removing a meaningful object while creating new ones without provenance is a replacement
    // (JOIN, EXPLODE…): what the new objects mean is undecided. Changing one in place while creating new ones that are no
    // pieces of a wire is the same.
    if (linked_removed || linked_changed) && added.iter().any(|h| !prov.contains_key(h)) {
        return Err(ProjectError::refused("this command replaces objects that have an electrical meaning; that is not supported on ECAD pages yet"));
    }
    for h in &added {
        match prov.get(h) {
            Some((src, batch)) => batches.entry(*batch).or_default().push((*h, *src)),
            None => {
                let e = after.get(h).ok_or(ProjectError::refused("added entity missing"))?;
                if e.common.layer == MARKER_LAYER {
                    return Err(ProjectError::refused(format!("the {MARKER_LAYER} layer is reserved for connection point markers")));
                }
                let item = item_from(cx.ledger.document(), cx.page, e, 0)?;
                if matches!(item.kind, ItemKind::Symbol(_)) {
                    return Err(ProjectError::refused("symbols are placed with PLACE, not inserted as blocks"));
                }
                let id: ItemId = cx.ids.fresh();
                t.ops.push(Op::AddItem { id, item });
                if cx.command == REVISION_CLOUD {
                    t.ops.extend(ecad_electrical::releases::clouds::cloud_ops(cx.ledger.document(), cx.ids, cx.page, id));
                }
                t.new_items.push((id, *h));
                counts[0] += 1;
            }
        }
    }
    for (_, batch) in batches {
        copy_batch(cx, &after, &batch, &mut t, &mut fresh_route_ends, &mut counts)?;
    }

    // Representation edits: an emptied representation is removed (its subject stays). A
    // symbol's connection points are in its definition's frame: with no symbol left
    // they place nothing. A cable reference's named points are placed by
    // its point: with the point erased, the reference goes with them.
    let mut unlinked: Vec<(RepresentationId, Representation)> = Vec::new();
    for (id, r) in reps {
        let old = cx.ledger.document().representations().get(&id).cloned().ok_or(ProjectError::refused("representation missing"))?;
        if r.items.is_empty() && (r.connection_points.is_empty() || r.form == Form::Symbol || matches!(r.subject, Subject::Cable(_))) {
            unlinked.push((id, old.clone()));
            t.ops.push(Op::UnlinkRepresentation { id, rep: old });
        } else if r != old {
            t.ops.push(Op::ModifyRepresentation { id, before: old, after: r });
        }
    }

    // Erased device symbols: the terminals only they showed go, and a device
    // whose last symbol went is deleted.
    let (more, notes) = ecad_electrical::devices::merge::erase_followups(cx.ledger.document(), &unlinked);
    t.ops.extend(more);
    t.notes.extend(notes);
    // One of a cable's several slashes erased takes its page's members along.
    t.ops.extend(ecad_electrical::references::cables::slash_erase_followups(cx.ledger.document(), &unlinked));
    // An erased line removes its route; routes landing on it end free.
    erase_routes(cx.ledger.document(), &unlinked, &mut t.ops);
    merge_route_edits(&mut t.ops);

    // Left-out parts beside objects that recorded nothing: nothing else was edited after all.
    if !skipped.is_empty() && t.ops.is_empty() {
        return Err(ProjectError::refused(crate::cables::views::DRAWN_REFUSED));
    }

    movement(cx, &mut t, &fresh_route_ends, &stay.points)?;
    // A symbol put on a line is joined to it.
    let joined = ecad_electrical::wires::dropped::join(cx.ledger, cx.ids, cx.page, &t.ops).map_err(|e| ProjectError::refused(e.to_string()))?;
    t.notes.extend(ecad_electrical::wires::cut_words::said(cx.ledger.document(), &joined));
    let joined = joined.ops;
    if !joined.is_empty() {
        t.amended.extend(joined.iter().filter_map(|op| if let Op::ModifyItem { id, .. } = op { cx.map.item(*id) } else { None }));
        t.ops.extend(joined);
        merge_route_edits(&mut t.ops);
    }
    preview(cx.ledger, &t.ops, |_| ())?;
    t.summary = format!("{} added, {} modified, {} removed, {} components copied", counts[0], counts[1], counts[2], counts[3]);
    Ok(t)
}

/// Where the middle of a panel label's text was moved to, `moved` being the label's parts that changed; `None` when its text
/// was not moved or something else of it changed.
fn moved_text(moved: &[Handle], before: &HashMap<Handle, &Arc<Entity>>, after: &HashMap<Handle, &Arc<Entity>>) -> Option<Pt> {
    use ecad_canvas::doc::{EntityKind as K, VAlign};
    moved.iter().find_map(|h| match (&before.get(h)?.kind, &after.get(h)?.kind) {
        (K::Text(a), K::Text(b)) => {
            let as_it_was = ecad_canvas::doc::Text { insert: a.insert, align_pt: a.align_pt, ..b.clone() };
            let at = b.align_pt.unwrap_or(b.insert);
            // A tag over a second line stands on its point; every other label has its middle there.
            let up = if b.valign == VAlign::Bottom { b.height * 5.0 / 6.0 } else { 0.0 };
            (as_it_was == *a && at.x.is_finite() && at.y.is_finite()).then(|| Pt::new(at.x, at.y + up))
        }
        _ => None,
    })
}

/// The `ModifyRoute` that keeps route points equal to a changed item's vertices, when the item
/// draws a route (none when it draws something else or the points are the same).
///
/// # Errors
/// [`ROUTE_SHAPE`] when the item is no longer an open path.
pub(crate) fn route_edit(doc: &Document, id: ItemId, item: &Item) -> Result<Option<Op>, &'static str> {
    let Some((_, rep)) = doc.representation_of_item(id) else { return Ok(None) };
    let Subject::Route(r) = rep.subject else { return Ok(None) };
    let points = match &item.kind {
        ItemKind::Primitive(p) => path_vertices(p).ok_or(ROUTE_SHAPE)?,
        ItemKind::Symbol(_) => return Err(ROUTE_SHAPE),
    };
    let before = doc.routes().get(&r).cloned().ok_or("route missing")?;
    if before.points == points {
        return Ok(None);
    }
    let after = Route { points, ..before.clone() };
    Ok(Some(Op::ModifyRoute { id: r, before, after }))
}

/// A cable reference's named points follow its point: when item `id` is a
/// reference's point moved from `old` to `item`, that reference and its connection points moved
/// by the same distance (as the document has them, so a moved marker of one of them agrees).
pub(crate) fn reference_points_follow(
    doc: &Document, id: ItemId, old: &Item, item: &Item,
) -> Option<(RepresentationId, BTreeMap<ConnectionPointId, Pt>)> {
    let (rid, rep) = doc.representation_of_item(id)?;
    if !matches!(rep.subject, Subject::Cable(_)) || rep.connection_points.is_empty() {
        return None;
    }
    let (ItemKind::Primitive(Primitive::Point { at: a }), ItemKind::Primitive(Primitive::Point { at: b })) = (&old.kind, &item.kind) else {
        return None;
    };
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    Some((rid, rep.connection_points.iter().map(|(t, p)| (*t, Pt::new(p.x + dx, p.y + dy))).collect()))
}

/// What a paste reads of the page objects were copied from, as it was when they were put on the clipboard: the
/// page's representations, the devices they show with their connection points and definitions, and the routes
/// they draw. A paste reads nothing else, so the rest of the document is not kept.
#[derive(Debug, Clone, Default)]
pub(crate) struct ClipPage {
    representations: BTreeMap<RepresentationId, Representation>,
    devices: BTreeMap<DeviceId, Device>,
    connection_points: BTreeMap<DeviceId, Vec<(ConnectionPointId, ConnectionPoint)>>,
    definitions: BTreeMap<DefinitionId, Definition>,
    routes: BTreeMap<RouteId, Route>,
    images: BTreeMap<PlacedImageId, PlacedImage>,
    /// What is on a single-line page.
    single_lines: BTreeMap<AidId, ecad_model::SingleLine>,
    /// The items that are in front of the drawing or behind it ([`Item::order`]).
    orders: BTreeMap<ItemId, i32>,
}

impl ClipPage {
    /// The objects of `page` in `doc` a paste reads.
    pub(crate) fn of(doc: &Document, page: PageId) -> ClipPage {
        let mut c = ClipPage {
            images: ecad_electrical::images::on_page(doc, page).map(|(id, p)| (id, p.clone())).collect(),
            orders: doc.items_on(page).filter(|(_, i)| i.order != 0).map(|(id, i)| (id, i.order)).collect(),
            ..ClipPage::default()
        };
        for (id, r) in doc.representations_on(page) {
            match r.subject {
                Subject::Device(d) => {
                    if let Some(device) = doc.devices().get(&d) {
                        if let Some(def) = device.definition
                            && let Some(x) = doc.definitions().get(&def)
                        {
                            c.definitions.insert(def, x.clone());
                        }
                        c.connection_points.insert(d, doc.connection_points_of(d).map(|(t, x)| (t, x.clone())).collect());
                        c.devices.insert(d, device.clone());
                    }
                }
                Subject::Route(route) => {
                    if let Some(x) = doc.routes().get(&route) {
                        c.routes.insert(route, x.clone());
                    }
                }
                Subject::Aid(a) => {
                    if let Some(s) = ecad_electrical::single_line::of_aid(doc, a) {
                        c.single_lines.insert(a, s.clone());
                        if let Some((d, device)) = s.device().and_then(|d| Some((d, doc.devices().get(&d)?))) {
                            c.devices.insert(d, device.clone());
                        }
                        let drawn = r.items.iter().filter_map(|i| match &doc.items().get(i)?.kind {
                            ItemKind::Symbol(s) => Some(s),
                            ItemKind::Primitive(_) => None,
                        });
                        c.definitions.extend(drawn.filter_map(|s| Some((s.definition, doc.definitions().get(&s.definition)?.clone()))));
                    }
                }
                Subject::Wire(_) | Subject::Cable(_) => {}
            }
            c.representations.insert(id, doc.symbol_apart(r));
        }
        c
    }
}

/// Where copied objects come from: the live document, or the page kept when they were put on the clipboard.
#[derive(Clone, Copy)]
enum CopyFrom<'a> {
    Live(&'a Document),
    Clip(&'a ClipPage),
}

impl<'a> CopyFrom<'a> {
    /// The representations on `page`, in ID order.
    fn representations_on(self, page: PageId) -> Vec<(&'a RepresentationId, &'a Representation)> {
        let map = match self {
            CopyFrom::Live(d) => d.representations(),
            CopyFrom::Clip(c) => &c.representations,
        };
        map.iter().filter(|(_, r)| r.page == page).collect()
    }

    /// Symbol `r` with its points listed where the device has others of the same keys: the copy has to know its own.
    fn symbol_apart(self, r: &Representation) -> Representation {
        match self {
            CopyFrom::Live(d) => d.symbol_apart(r),
            // Listed when it was put on the clipboard.
            CopyFrom::Clip(_) => r.clone(),
        }
    }

    fn device(self, id: DeviceId) -> Option<&'a Device> {
        match self {
            CopyFrom::Live(d) => d.devices().get(&id),
            CopyFrom::Clip(c) => c.devices.get(&id),
        }
    }

    fn single_line(self, id: AidId) -> Option<&'a ecad_model::SingleLine> {
        match self {
            CopyFrom::Live(d) => ecad_electrical::single_line::of_aid(d, id),
            CopyFrom::Clip(c) => c.single_lines.get(&id),
        }
    }

    fn definition(self, id: DefinitionId) -> Option<&'a Definition> {
        match self {
            CopyFrom::Live(d) => d.definitions().get(&id),
            CopyFrom::Clip(c) => c.definitions.get(&id),
        }
    }

    fn connection_points_of(self, device: DeviceId) -> Vec<(ConnectionPointId, &'a ConnectionPoint)> {
        match self {
            CopyFrom::Live(d) => d.connection_points_of(device).collect(),
            CopyFrom::Clip(c) => c.connection_points.get(&device).map(|v| v.iter().map(|(t, x)| (*t, x)).collect()).unwrap_or_default(),
        }
    }

    fn image(self, id: PlacedImageId) -> Option<&'a PlacedImage> {
        match self {
            CopyFrom::Live(d) => d.placed_images().get(&id),
            CopyFrom::Clip(c) => c.images.get(&id),
        }
    }

    fn route(self, id: RouteId) -> Option<&'a Route> {
        match self {
            CopyFrom::Live(d) => d.routes().get(&id),
            CopyFrom::Clip(c) => c.routes.get(&id),
        }
    }

    /// Where an item lies from back to front: its copy lies there too.
    fn order(self, id: ItemId) -> i32 {
        match self {
            CopyFrom::Live(d) => d.items().get(&id).map_or(0, |i| i.order),
            CopyFrom::Clip(c) => c.orders.get(&id).copied().unwrap_or_default(),
        }
    }
}

fn placed_image(doc: &Document, id: PlacedImageId) -> Result<&PlacedImage, ProjectError> {
    doc.placed_images().get(&id).ok_or(ProjectError::refused("mapped image missing"))
}

/// One copy operation's new entities.
fn copy_batch(
    cx: &mut Ctx<'_>, after: &HashMap<Handle, &Arc<Entity>>, batch: &[(Handle, Source)], t: &mut Translation, fresh_ends: &mut Vec<(RouteId, End)>,
    counts: &mut [usize; 4],
) -> Result<(), ProjectError> {
    // Resolve sources against the live document or the clipboard snapshot.
    let mut src_doc: Option<CopyFrom<'_>> = None;
    let mut src_map: Option<&HandleMap> = None;
    // The page the objects were copied from: this one, unless they were pasted from another.
    let mut src_page = cx.page;
    let mut by_source: HashMap<Handle, Handle> = HashMap::new();
    for (new, src) in batch {
        let (doc, map, h) = match src {
            Source::Entity(h) => (CopyFrom::Live(cx.ledger.document()), cx.map, *h),
            Source::Clipboard { serial, handle } => {
                let snap =
                    cx.clips.get(serial).ok_or(ProjectError::refused("the clipboard was filled before this project recorded it; copy again"))?;
                src_page = snap.page;
                (CopyFrom::Clip(&snap.source), &snap.map, *handle)
            }
        };
        match map.get(h) {
            Some(Mapped::Fan(k)) => return Err(ProjectError::refused(crate::cables::views::refusal(map, k))),
            Some(Mapped::RefText(_)) => return Err(ProjectError::refused(ecad_electrical::references::cables::TEXT_DERIVED)),
            Some(Mapped::Frame(_)) => return Err(ProjectError::refused(ecad_electrical::pages::frames::DERIVED)),
            Some(Mapped::Tee(_)) => return Err(ProjectError::refused(ecad_electrical::wires::TEE_DERIVED)),
            Some(Mapped::EndName(_)) => return Err(ProjectError::refused(ecad_electrical::wires::END_NAME_DERIVED)),
            Some(Mapped::WireOrder(_)) => return Err(ProjectError::refused(ecad_electrical::wires::ORDER_DERIVED)),
            _ => {}
        }
        src_doc = Some(doc);
        src_map = Some(map);
        by_source.insert(h, *new);
    }
    let (Some(sdoc), Some(smap)) = (src_doc, src_map) else { return Ok(()) };
    let mut consumed: BTreeSet<Handle> = BTreeSet::new();
    let mut point_map: BTreeMap<ConnectionPointId, ConnectionPointId> = BTreeMap::new();

    // Whole component representations: independent copies. Each source device's copy, and its symbols with theirs.
    let mut devices: BTreeMap<DeviceId, (DeviceId, Vec<(RepresentationId, RepresentationId)>)> = BTreeMap::new();
    for (rid, r) in sdoc.representations_on(src_page) {
        let Subject::Device(src_comp) = r.subject else { continue };
        let item_handles: Vec<Handle> = r.items.iter().filter_map(|i| smap.item(*i)).collect();
        let marker_handles: Vec<(ConnectionPointId, Handle)> =
            r.connection_points.keys().filter_map(|tm| smap.marker(*rid, *tm).map(|h| (*tm, h))).collect();
        let all_copied = item_handles.len() == r.items.len()
            // A symbol's connection points are in its definition's frame: it has no markers.
            && marker_handles.len() == if r.form == Form::Drawn { r.connection_points.len() } else { 0 }
            && item_handles.iter().chain(marker_handles.iter().map(|(_, h)| h)).all(|h| by_source.contains_key(h));
        if !all_copied || item_handles.is_empty() {
            continue;
        }
        let r = &sdoc.symbol_apart(r);
        // Its symbols copied together are one new device, made with the first of them.
        let new_comp = if let Some((made, _)) = devices.get(&src_comp) {
            *made
        } else {
            let comp = sdoc.device(src_comp).cloned().ok_or(ProjectError::refused("source component missing"))?;
            if let Some(def) = comp.definition
                && !cx.ledger.document().definitions().contains_key(&def)
            {
                let d = sdoc.definition(def).cloned().ok_or(ProjectError::refused("source definition missing"))?;
                t.ops.push(Op::EmbedDefinition { id: def, definition: d });
            }
            let new_comp: DeviceId = cx.ids.fresh();
            // A copied device gets the next tag of its prefix.
            let mut comp = comp;
            if !comp.tag.is_none() {
                let tag = ecad_electrical::devices::merge::copy_tag(cx.ledger.document(), cx.tags, &comp);
                comp = match tag {
                    Some(g) => comp.with_tag(Some(&g.text), g.state),
                    None => comp.with_tag(None, ecad_model::naming::tag::TagState::Automatic),
                };
            }
            t.ops.push(Op::CreateDevice { id: new_comp, device: Device { ..comp } });
            for (src_t, term) in sdoc.connection_points_of(src_comp) {
                let nt: ConnectionPointId = cx.ids.fresh();
                point_map.insert(src_t, nt);
                t.ops.push(Op::AddConnectionPoint { id: nt, connection_point: ConnectionPoint { owner: new_comp.into(), ..term.clone() } });
            }
            devices.insert(src_comp, (new_comp, Vec::new()));
            new_comp
        };
        let new_rep: RepresentationId = cx.ids.fresh();
        let mut items = Vec::new();
        for (src_item, sh) in r.items.iter().zip(&item_handles) {
            let nh = by_source.get(sh).copied().ok_or(ProjectError::refused("copy missing"))?;
            let e = after.get(&nh).ok_or(ProjectError::refused("copied entity missing"))?;
            let item = item_from(cx.ledger.document(), cx.page, e, sdoc.order(*src_item))?;
            let id: ItemId = cx.ids.fresh();
            t.ops.push(Op::AddItem { id, item });
            t.new_items.push((id, nh));
            items.push(id);
            consumed.insert(nh);
        }
        let mut cps = BTreeMap::new();
        if r.form == Form::Symbol {
            for (src_t, at) in &r.connection_points {
                cps.insert(point_map.get(src_t).copied().ok_or(ProjectError::refused("connection point not copied"))?, *at);
            }
        }
        for (src_t, sh) in &marker_handles {
            let nh = by_source.get(sh).copied().ok_or(ProjectError::refused("copy missing"))?;
            let e = after.get(&nh).ok_or(ProjectError::refused("copied marker missing"))?;
            let at = marker_position(e).ok_or(ProjectError::refused("copied marker is not a marker"))?;
            let nt = point_map.get(src_t).copied().ok_or(ProjectError::refused("connection point not copied"))?;
            cps.insert(nt, at);
            t.new_markers.push(((new_rep, nt), nh));
            consumed.insert(nh);
        }
        if let Some((_, symbols)) = devices.get_mut(&src_comp) {
            symbols.push((*rid, new_rep));
        }
        if src_page != cx.page {
            t.arrived.push((new_comp, new_rep));
        }
        t.ops.push(Op::LinkRepresentation {
            id: new_rep,
            rep: Representation {
                texts: r.texts.clone(),
                description: r.description.clone(),
                subject: Subject::Device(new_comp),
                page: cx.page,
                form: r.form.clone(),
                role: r.role,
                items,
                connection_points: cps,
                locked: false,
                draws: r.draws.clone(),
            },
        });
        counts[3] += 1;
    }

    // The copies keep their symbols' own text keys, under the new representations.
    let symbols: BTreeMap<DeviceId, Vec<(RepresentationId, RepresentationId)>> = devices.into_values().collect();
    for op in &mut t.ops {
        if let Op::CreateDevice { id, device } = op
            && let Some(symbols) = symbols.get(id)
        {
            ecad_electrical::devices::text_place::copy_symbol_keys(&mut device.properties, symbols);
        }
    }

    // Whole routes: new routes; ends follow copied connection points, else are resolved later.
    for (_, r) in sdoc.representations_on(src_page) {
        let Subject::Route(src_r) = r.subject else { continue };
        let handles: Vec<Handle> = r.items.iter().filter_map(|i| smap.item(*i)).collect();
        if handles.is_empty() || handles.len() != r.items.len() || !handles.iter().all(|h| by_source.contains_key(h)) {
            continue;
        }
        let src = sdoc.route(src_r).cloned().ok_or(ProjectError::refused("source route missing"))?;
        let new_r: RouteId = cx.ids.fresh();
        let new_rep: RepresentationId = cx.ids.fresh();
        let mut items = Vec::new();
        let mut added = Vec::new();
        let mut points: Option<Vec<Pt>> = None;
        for sh in &handles {
            let nh = by_source.get(sh).copied().ok_or(ProjectError::refused("copy missing"))?;
            let e = after.get(&nh).ok_or(ProjectError::refused("copied entity missing"))?;
            let item = item_from(cx.ledger.document(), cx.page, e, 0)?;
            if points.is_none() {
                points = Some(match &item.kind {
                    ItemKind::Primitive(p) => path_vertices(p).ok_or(ProjectError::refused(ROUTE_SHAPE))?,
                    ItemKind::Symbol(_) => return Err(ProjectError::refused(ROUTE_SHAPE)),
                });
            }
            let id: ItemId = cx.ids.fresh();
            added.push(Op::AddItem { id, item });
            t.new_items.push((id, nh));
            items.push(id);
            consumed.insert(nh);
        }
        let points = points.ok_or(ProjectError::refused(ROUTE_SHAPE))?;
        let mut ends = [RouteEnd::Free; 2];
        for ((end, slot), src_end) in End::BOTH.into_iter().zip(ends.iter_mut()).zip(src.ends) {
            match src_end.point().and_then(|src_t| point_map.get(&src_t)) {
                Some(nt) => *slot = RouteEnd::Point(*nt),
                None => fresh_ends.push((new_r, end)),
            }
        }
        t.ops.push(Op::AddRoute { id: new_r, route: Route { label_form: src.label_form, ..Route::new(cx.page, points, ends) } });
        t.ops.extend(added);
        t.ops.push(Op::LinkRepresentation {
            id: new_rep,
            rep: Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Route(new_r),
                page: cx.page,
                form: Form::Drawn,
                role: r.role,
                items,
                connection_points: BTreeMap::new(),
                locked: false,
                draws: Default::default(),
            },
        });
    }

    let of = single_line::Copied { doc: sdoc, map: smap, page: src_page, by_source: &by_source, after };
    consumed.extend(single_line::copy(cx.ledger.document(), cx.ids, cx.tags, cx.page, &of, t)?);

    // A copy of a revision cloud is one too.
    let clouds: BTreeSet<Handle> = sdoc
        .representations_on(src_page)
        .into_iter()
        .filter(|(_, r)| r.role == ecad_model::Role::RevisionCloud)
        .flat_map(|(_, r)| r.items.iter().filter_map(|i| smap.item(*i)))
        .collect();
    // Everything else in the batch: plain copies of plain or partly copied items.
    for (new, src) in batch {
        if consumed.contains(new) {
            continue;
        }
        let sh = match src {
            Source::Entity(h) | Source::Clipboard { handle: h, .. } => *h,
        };
        if matches!(smap.get(sh), Some(Mapped::Marker(..))) {
            return Err(ProjectError::refused("copying connection point markers without their whole component is not supported yet"));
        }
        let e = after.get(new).ok_or(ProjectError::refused("copied entity missing"))?;
        if let Some(Mapped::Image(id)) = smap.get(sh) {
            let doc = cx.ledger.document();
            let from = sdoc.image(id).filter(|p| doc.images().contains_key(&p.image));
            let from = from.ok_or(ProjectError::refused("That image is no longer in the project."))?;
            let placed = crate::images::draw::edited(doc, from, e).map_err(|e| ProjectError::refused(e.to_string()))?;
            let id: PlacedImageId = cx.ids.fresh();
            t.ops.push(Op::CreatePlacedImage { id, placed: Box::new(PlacedImage { page: cx.page, ..placed }) });
            t.new_images.push((id, *new));
            t.amended.insert(*new);
            counts[0] += 1;
            continue;
        }
        let order = if let Some(Mapped::Item(id)) = smap.get(sh) { sdoc.order(id) } else { 0 };
        let item = item_from(cx.ledger.document(), cx.page, e, order)?;
        if matches!(item.kind, ItemKind::Symbol(_)) {
            return Err(ProjectError::refused("a symbol copied without its component; this is not supported yet"));
        }
        let id: ItemId = cx.ids.fresh();
        t.ops.push(Op::AddItem { id, item });
        if clouds.contains(&sh) {
            t.ops.extend(ecad_electrical::releases::clouds::cloud_ops(cx.ledger.document(), cx.ids, cx.page, id));
        }
        t.new_items.push((id, *new));
    }
    Ok(())
}

/// Movement policy. Adds route changes and their line amendments to `t`.
///
/// # Semantics
/// Goes through the routes of the proposed document in ID order, but only those [`Scope`] says
/// could have moved: routes landing on a connection point whose position the ops could change,
/// routes the ops change, routes landing on those, and routes with a fresh end. Any other route
/// has the same points, ends, landings and point positions before and after the ops, so the
/// policy gives it nothing to do. Positions are worked out per point, only for the scope's
/// points; the page's point positions, which a moved route end is matched against, are
/// listed at most once per edit.
fn movement(cx: &mut Ctx<'_>, t: &mut Translation, fresh_ends: &[(RouteId, End)], stay: &BTreeSet<ConnectionPointId>) -> Result<(), ProjectError> {
    let (page, tol) = (cx.page, cx.tol);
    // Before the ops: what they could move, and where it is now.
    let doc = cx.ledger.document();
    let scope = Scope::of(doc, page, &t.ops);
    let earlier = Earlier {
        positions: scope.connection_points.iter().map(|term| (*term, connection_point_position(doc, page, *term))).collect(),
        routes: scope.routes.iter().map(|r| (*r, doc.routes().get(r).and_then(Route::end_points))).collect(),
    };
    if cx.grab {
        let points: Vec<ConnectionPointId> = scope.connection_points.iter().copied().collect();
        let after = preview(cx.ledger, &t.ops, |proposed| {
            points.iter().map(|x| (*x, connection_point_position(proposed, page, *x))).collect::<BTreeMap<_, _>>()
        })?;
        let doc = cx.ledger.document();
        let mut carried = ecad_electrical::wires::grab::Carried::default();
        for (x, was) in &earlier.positions {
            if let (Some(a), Some(Some(b))) = (was, after.get(x)) {
                carried.points.insert(*x, Pt::new(b.x - a.x, b.y - a.y));
            }
        }
        for op in &t.ops {
            if let Op::ModifyItem { id, before, after } = op
                && let (ItemKind::Symbol(a), ItemKind::Symbol(b)) = (&before.kind, &after.kind)
                && let Some((rep, _)) = doc.representation_of_item(*id)
            {
                let (a, b) = (a.placement.origin, b.placement.origin);
                carried.symbols.insert(rep, Pt::new(b.x - a.x, b.y - a.y));
            }
        }
        let mut moves: Moves = Default::default();
        for (r, route) in ecad_electrical::wires::grab::plan(doc, page, &carried) {
            if let Some(before) = doc.routes().get(&r) {
                record(doc, r, before, route, &mut moves);
            }
        }
        apply_moves(cx.map, t, moves);
        return Ok(());
    }
    // After the ops, on the live document, rolled back afterwards.
    let moves = preview(cx.ledger, &t.ops, |proposed| moved(proposed, page, tol, &scope, &earlier, fresh_ends, stay))?;
    apply_moves(cx.map, t, moves);
    Ok(())
}

/// Fold the policy's changes into `t`: each line amendment into the op that already touches the
/// item, else a modification; each route change likewise ([`set_route`]).
pub(crate) fn apply_moves(map: &HandleMap, t: &mut Translation, (amend, routes): Moves) {
    for (id, (before, after)) in amend {
        let handle = map.item(id).or_else(|| t.new_items.iter().find(|(i, _)| *i == id).map(|(_, h)| *h));
        let mut folded = false;
        for op in t.ops.iter_mut() {
            match op {
                Op::ModifyItem { id: i, after: a, .. } if *i == id => {
                    *a = after.clone();
                    folded = true;
                }
                Op::AddItem { id: i, item } if *i == id => {
                    *item = after.clone();
                    folded = true;
                }
                _ => {}
            }
        }
        if !folded {
            t.ops.push(Op::ModifyItem { id, before, after });
        }
        if let Some(h) = handle {
            t.amended.insert(h);
        }
    }
    for (r, (before, after)) in routes {
        set_route(&mut t.ops, r, before, after);
    }
}

/// Route lines to amend (their item in `proposed`, and the amended item) and routes to change
/// (as in `proposed`, and changed), as the policy produces them.
pub(crate) type Moves = (BTreeMap<ItemId, (Item, Item)>, BTreeMap<RouteId, (Route, Route)>);

/// The movement policy on the proposed document, for the routes `scope` names.
fn moved(
    proposed: &Document, page: PageId, tol: f64, scope: &Scope, earlier: &Earlier, fresh_ends: &[(RouteId, End)], stay: &BTreeSet<ConnectionPointId>,
) -> Moves {
    let mut candidates: BTreeSet<RouteId> = scope.routes.clone();
    candidates.extend(fresh_ends.iter().map(|(r, _)| *r));
    for term in &scope.connection_points {
        candidates.extend(proposed.routes_at(*term));
    }
    for r in &scope.routes {
        candidates.extend(proposed.tees_of(*r));
    }
    let mut shown = ShownOnce::new(proposed, page);
    let mut found = |at: Pt, toward: Pt| shown.landing(at, toward, tol);
    let mut out: Moves = Default::default();
    for r in &candidates {
        let Some(route) = proposed.routes().get(r).filter(|x| x.page == page) else { continue };
        // A route outside the scope's routes kept its points.
        let old_ends = match earlier.routes.get(r) {
            Some(old) => *old,
            None => route.end_points(),
        };
        // A connection point outside the scope is where it was.
        let takes_to = |term: ConnectionPointId| match earlier.positions.get(&term) {
            Some(was) => was.zip(connection_point_position(proposed, page, term)).filter(|(a, b)| !a.near(*b, 1e-9)).map(|(_, b)| b),
            None if stay.contains(&term) => connection_point_position(proposed, page, term),
            None => None,
        };
        let after = route_moved(proposed, page, *r, route, old_ends, fresh_ends, takes_to, &mut found);
        record(proposed, *r, route, after, &mut out);
    }
    out
}

/// One route under the movement policy: `old_ends` are its end points
/// before the ops (`None` for a route the ops made), `takes_to` gives where a connection point that takes its lines' ends
/// along is after them, and `found` the connection point shown at a place.
///
/// - M2: an end on a connection point that moved follows it; one on a symbol locked in place stays there.
/// - M3: an end that moved (or is fresh) lands on what is there now ([`landing`]): a connection
///   point, another route's interior, or nothing. `found` gives the connection point an end at a place lands on, from
///   the direction of its line's next point, and where that point is: the end is moved onto it (a terminal's
///   point on the side its wire comes from, so the wire stops at the circle).
/// - An end on another route that no longer passes there lands on what is there now the same way.
#[allow(clippy::too_many_arguments)]
pub(crate) fn route_moved(
    proposed: &Document, page: PageId, r: RouteId, route: &Route, old_ends: Option<[Pt; 2]>, fresh_ends: &[(RouteId, End)],
    takes_to: impl Fn(ConnectionPointId) -> Option<Pt>, found: &mut dyn FnMut(Pt, Pt) -> Option<(ConnectionPointId, Pt)>,
) -> Route {
    let eps = 1e-9;
    let mut after = route.clone();
    let Some(new_ends) = route.end_points() else { return after };
    for (i, end) in End::BOTH.into_iter().enumerate() {
        let (Some(new_end), Some(landed)) = (new_ends.get(i).copied(), route.ends.get(i).copied()) else { continue };
        let fresh = fresh_ends.contains(&(r, end));
        // The line's next point from this end: what the end faces.
        let n = route.points.len();
        let toward = if end == End::A { route.points.get(1) } else { n.checked_sub(2).and_then(|k| route.points.get(k)) }.copied().unwrap_or(new_end);
        let mut land = |at: Pt, after: &mut Route| {
            let hit = found(at, toward);
            if let Some((_, p)) = hit
                && !p.near(at, eps)
            {
                let slot = if end == End::A { after.points.first_mut() } else { after.points.last_mut() };
                if let Some(q) = slot {
                    *q = p;
                }
            }
            landing(proposed, page, r, hit.map_or(at, |(_, p)| p), hit.map(|(t, _)| t))
        };
        let end_moved = fresh || old_ends.and_then(|o| o.get(i).copied()).is_some_and(|o| !o.near(new_end, eps));
        let snapped = match landed {
            RouteEnd::Point(term) => match takes_to(term) {
                Some(np) => {
                    // M2: the end follows its connection point.
                    if !new_end.near(np, eps) {
                        let slot = if end == End::A { after.points.first_mut() } else { after.points.last_mut() };
                        if let Some(p) = slot {
                            *p = np;
                        }
                    }
                    None
                }
                // M3: a deliberate reconnection, resolved once.
                _ if end_moved => Some(land(new_end, &mut after)),
                _ => None,
            },
            RouteEnd::On { route: x, .. } => (end_moved || on_route_of(proposed, x, new_end).is_none()).then(|| land(new_end, &mut after)),
            RouteEnd::Free => end_moved.then(|| land(new_end, &mut after)),
        };
        if let (Some(e), Some(slot)) = (snapped, after.ends.get_mut(i)) {
            *slot = e;
        }
    }
    after
}

/// Note route `r`'s change (`route` in the proposed document, `after` as the policy left it) in
/// `out`, with its line's amendment when its points changed.
pub(crate) fn record(proposed: &Document, r: RouteId, route: &Route, after: Route, out: &mut Moves) {
    if after == *route {
        return;
    }
    if after.points != route.points
        && let Some((_, id, item)) = route_item(proposed, r)
        && let ItemKind::Primitive(p) = &item.kind
    {
        out.0.insert(id, (item.clone(), Item { kind: ItemKind::Primitive(drawn_as(p, &after.points)), ..item.clone() }));
    }
    out.1.insert(r, (route.clone(), after));
}
