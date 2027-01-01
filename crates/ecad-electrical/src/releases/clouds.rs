//! Revision clouds: which revision each marks, which of them a page shows, and the outlines round what changed.
//!
//! # Semantics
//! - A cloud is a drawing aid ([`ecad_model::Aid::Cloud`]) drawn as one closed outline of arcs. It names its row of the
//!   revision table; its triangle shows that row's rev, worked out when the page is drawn: a pending revision renamed
//!   renames its clouds.
//! - A cloud drawn now marks the pending revision. All clouds are shown, or this revision's only ([`CURRENT_CLOUDS`]): the
//!   pending one's once the project has changed since its newest issue, else those of that issue, so an issued book shows
//!   its own.
//! - The outlines go round the marks of [`super::compare`], [`ROOM`] clear of them; marks nearer than about
//!   [`SQUARE_MM`] share one. A cloud goes round what a person has to look at, never along a line: a wire added, removed or
//!   run elsewhere has one at each of its ends, with the device there where that changed too; a wire whose number, type,
//!   size or colours changed has one round its label. They are found on squares of [`SQUARE_MM`], in
//!   proportion to what the marks cover. A group of marks wholly inside a cloud of the pending revision gets no other.
//!
//! This module draws nothing: ecad-engine turns the outlines into arcs and the triangles into lines.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::Effect;
use ecad_model::document::sheet::unit_scale;
use ecad_model::naming::id::{AidId, IdAllocator};
use ecad_model::registry::{Scope, resolve};
use ecad_model::{Aid, Document, Form, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation, RevisionRow, Role, RouteId, Subject};

use super::compare::{Mark, Outline, Row};
use super::revisions::{issued, pending_n, pending_rev, rows};
use crate::defaults::print::CURRENT_CLOUDS;
use crate::wires::labels::{WireLabel, label_box};

/// The side of the squares the outlines are found on, millimetres of the page. It is the same whatever the size of the arcs, so a
/// cloud drawn before that was changed still counts for what is inside it.
const SQUARE_MM: f64 = 5.0;
/// The length of the arcs of a cloud drawn round an outline, in drawing units (`revisions.cloud_arc`).
pub fn arc(doc: &Document) -> f64 {
    resolve(doc, &crate::defaults::print::CLOUD_ARC, Scope::project()).length(doc)
}
/// The room between a cloud's outline and its triangle, millimetres of the page: clear of the arcs, which bow out of the outline.
const CLEAR_MM: f64 = 2.0;
/// The room between a mark and its cloud, at least, in squares.
const ROOM: f64 = 0.5;
/// The most squares one page's clouds are found on, far more than any sheet has: marks beyond them get no cloud.
const MOST_SQUARES: usize = 1_000_000;

/// The row of the pending revision: what a cloud drawn now marks.
pub fn pending_row(doc: &Document) -> RevisionRow {
    RevisionRow(pending_n(doc))
}

/// The row whose clouds are this revision's; `changed`: the project changed since its newest issue.
fn current_row(doc: &Document, changed: bool) -> RevisionRow {
    let pending = pending_n(doc);
    RevisionRow(if changed || issued(doc).is_empty() { pending } else { pending.saturating_sub(1) })
}

/// The rev of `row`, as its clouds show it.
fn rev_of(doc: &Document, row: RevisionRow) -> String {
    match rows(doc.project()).into_iter().find(|r| r.n == row.0) {
        Some(r) if !r.rev().is_empty() => r.rev().to_string(),
        _ => pending_rev(doc),
    }
}

/// The cloud `item`, already added by the ops before these, marks the pending revision.
pub fn cloud_ops(doc: &Document, ids: &mut IdAllocator, page: PageId, item: ItemId) -> [Op; 2] {
    let id: AidId = ids.fresh();
    let rep = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Aid(id),
        page,
        form: Form::Drawn,
        role: Role::RevisionCloud,
        items: vec![item],
        connection_points: BTreeMap::new(),
        locked: false,
        draws: Default::default(),
    };
    [Op::CreateAid { id, aid: Aid::Cloud(pending_row(doc)) }, Op::LinkRepresentation { id: ids.fresh(), rep }]
}

/// The clouds on `page`: each one's item, and the revision it marks.
pub fn clouds_on(doc: &Document, page: PageId) -> impl Iterator<Item = (ItemId, &Item, RevisionRow)> {
    doc.representations_on(page).filter(|(_, r)| r.role == Role::RevisionCloud).filter_map(|(_, r)| {
        let Subject::Aid(a) = r.subject else { return None };
        let row = doc.aids().get(&a)?.as_cloud()?;
        let id = *r.items.first()?;
        Some((id, doc.items().get(&id)?, row))
    })
}

/// A cloud's triangle, and the rev in it.
#[derive(Debug, Clone, PartialEq)]
pub struct Triangle {
    pub item: ItemId,
    pub rev: String,
    pub corners: [Pt; 3],
    /// The middle of the rev.
    pub at: Pt,
}

/// The clouds `page` shows. `changed`: the project changed since its newest issue.
pub fn shown(doc: &Document, page: PageId, changed: bool) -> impl Iterator<Item = (ItemId, &Item, RevisionRow)> {
    let mut clouds = clouds_on(doc, page).peekable();
    let only = match clouds.peek() {
        Some(_) => resolve(doc, &CURRENT_CLOUDS, Scope::project()).flag().then(|| current_row(doc, changed)),
        None => None,
    };
    clouds.filter(move |(_, _, row)| only.is_none_or(|only| only == *row))
}

/// The triangles of the clouds `page` shows, their revs written `mm` high. `changed`: the project changed since its
/// newest issue.
pub fn triangles(doc: &Document, page: PageId, changed: bool, mm: f64) -> Vec<Triangle> {
    let k = unit_scale(doc.settings().length_unit);
    let mut revs: BTreeMap<RevisionRow, String> = BTreeMap::new();
    shown(doc, page, changed)
        .filter_map(|(id, item, row)| {
            let rev = revs.entry(row).or_insert_with(|| rev_of(doc, row)).clone();
            triangle(id, item, rev, mm, k)
        })
        .collect()
}

/// Whether `effect` adds, removes or changes a cloud; `doc` is the state after it.
pub(crate) fn touched_by(doc: &Document, effect: &Effect<'_>) -> bool {
    match effect {
        Effect::Aid { before, after, .. } => before.iter().chain(after.iter()).any(|a| a.as_cloud().is_some()),
        Effect::Item { id, .. } => doc.representation_of_item(*id).is_some_and(|(_, r)| r.role == Role::RevisionCloud),
        Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The clouds on `page` that `shown`, those with a triangle, leaves out.
pub fn hidden(doc: &Document, page: PageId, shown: &BTreeSet<ItemId>) -> BTreeSet<ItemId> {
    clouds_on(doc, page).filter(|(id, item, _)| !shown.contains(id) && top_end(item).is_some()).map(|(id, _, _)| id).collect()
}

/// The triangle over the right end of the top edge of cloud `item`, on the outline whatever its shape, wide enough for
/// `rev` written `mm` high; `k` drawing units a millimetre.
fn triangle(id: ItemId, item: &Item, rev: String, mm: f64, k: f64) -> Option<Triangle> {
    let end = top_end(item)?;
    let half = mm * k * (1.2 + 0.5 * rev.chars().count() as f64);
    let height = 2.0 * half * 0.866;
    let (x, y) = (end.x, end.y + CLEAR_MM * k);
    let corners = [Pt::new(x - half, y), Pt::new(x + half, y), Pt::new(x, y + height)];
    Some(Triangle { item: id, rev, corners, at: Pt::new(x, y + height * 0.32) })
}

/// The right end of the top edge of a cloud's outline.
fn top_end(item: &Item) -> Option<Pt> {
    let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &item.kind else { return None };
    vertices.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
}

/// The boxes a person has to look at to see the change `marks` show on one page (module docs): the labels that say it,
/// where one is drawn, else each thing marked, a line by its ends with `side` of it there. `labels`: the box of each label
/// the page draws, by its line.
fn looked_at(marks: &[&Mark], labels: &BTreeMap<RouteId, Vec<(Pt, Pt)>>, side: f64) -> Vec<(Pt, Pt)> {
    let texts: Vec<(Pt, Pt)> = marks.iter().filter_map(|m| labels.get(&m.label?)).flatten().copied().collect();
    if !texts.is_empty() {
        return texts;
    }
    let end = |at: Pt, next: Pt| {
        let part = (side / at.dist(next)).min(1.0);
        crate::locations::bounds(&[at, Pt::new(at.x + (next.x - at.x) * part, at.y + (next.y - at.y) * part)])
    };
    let of = |m: &&Mark| match &m.outline {
        Outline::Box(lo, hi) => vec![(*lo, *hi)],
        Outline::Line(points) => match (points.as_slice(), points.as_slice()) {
            ([a, b, ..], [.., y, z]) => vec![end(*a, *b), end(*z, *y)],
            _ => Vec::new(),
        },
    };
    marks.iter().flat_map(of).collect()
}

/// The outlines round everything `changes` marks, on the pages of `doc`: near ones joined, without those a cloud of the
/// pending revision goes round already. `labels`: the wire labels a page draws.
pub fn round_changes(doc: &Document, changes: &[Row], mut labels: impl FnMut(PageId) -> Vec<WireLabel>) -> Vec<(PageId, Vec<Pt>)> {
    // Each change's marks, by page.
    let mut marks: BTreeMap<PageId, BTreeMap<usize, Vec<&Mark>>> = BTreeMap::new();
    for (n, m) in changes.iter().enumerate().flat_map(|(n, r)| r.marks.iter().map(move |m| (n, m))) {
        if doc.pages().contains_key(&m.page) {
            marks.entry(m.page).or_default().entry(n).or_default().push(m);
        }
    }
    let pending = pending_row(doc);
    let side = SQUARE_MM * unit_scale(doc.settings().length_unit);
    let mut out = Vec::new();
    for page in doc.page_order() {
        let Some(marks) = marks.get(page) else { continue };
        let mut texts: BTreeMap<RouteId, Vec<(Pt, Pt)>> = BTreeMap::new();
        if marks.values().flatten().any(|m| m.label.is_some()) {
            for l in labels(*page) {
                if let Some(Subject::Route(r)) = doc.representations().get(&l.rep).map(|r| r.subject) {
                    texts.entry(r).or_default().push(label_box(&l));
                }
            }
        }
        // What the clouds of the pending revision hold already.
        let mut held = BTreeSet::new();
        for (_, item, row) in clouds_on(doc, *page) {
            if row == pending {
                inside(item, side, &mut held);
            }
        }
        let mut covered = BTreeSet::new();
        for (lo, hi) in marks.values().flat_map(|m| looked_at(m, &texts, side)) {
            cover(lo, hi, side, &mut covered);
        }
        out.extend(groups(covered).iter().filter(|g| !g.is_subset(&held)).filter_map(|g| round(g, side)).map(|o| (*page, o)));
    }
    out
}

type Square = (i32, i32);

/// The squares from `lo` to `hi` along one axis. A square has its middle on a multiple of `side`, so an outline runs between
/// the lines drawn on that grid, never along one.
fn squares(lo: f64, hi: f64, side: f64) -> std::ops::RangeInclusive<i32> {
    // A bound on the edge of a square, but for rounding, takes no more of it.
    const EDGE: f64 = 1e-6;
    let first = (lo / side + 0.5 + EDGE).floor() as i32;
    let last = (hi / side + 0.5 - EDGE).ceil() as i32 - 1;
    first..=last.max(first)
}

/// The squares the box from `lo` to `hi` covers with its room round it.
fn cover(lo: Pt, hi: Pt, side: f64, out: &mut BTreeSet<Square>) {
    if ![lo.x, lo.y, hi.x, hi.y].iter().all(|v| v.is_finite()) {
        return;
    }
    let room = side * ROOM;
    for x in squares(lo.x - room, hi.x + room, side) {
        for y in squares(lo.y - room, hi.y + room, side) {
            if out.len() >= MOST_SQUARES {
                return;
            }
            out.insert((x, y));
        }
    }
}

/// The squares whose middle is inside the outline of cloud `item`, found row by row where its edges cross.
fn inside(item: &Item, side: f64, out: &mut BTreeSet<Square>) {
    let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &item.kind else { return };
    let mut crossed: BTreeMap<i32, Vec<f64>> = BTreeMap::new();
    for (a, b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
        let (lo, hi) = if a.y <= b.y { (a, b) } else { (b, a) };
        if !(lo.is_finite() && hi.is_finite()) {
            return;
        }
        for y in (lo.y / side).ceil() as i32..(hi.y / side).ceil() as i32 {
            if crossed.len() >= MOST_SQUARES {
                return;
            }
            crossed.entry(y).or_default().push(lo.x + (hi.x - lo.x) * (f64::from(y) * side - lo.y) / (hi.y - lo.y));
        }
    }
    for (y, mut xs) in crossed {
        xs.sort_by(f64::total_cmp);
        for [from, to] in xs.as_chunks::<2>().0 {
            for x in (from / side).ceil() as i32..=(to / side).floor() as i32 {
                if out.len() >= MOST_SQUARES {
                    return;
                }
                out.insert((x, y));
            }
        }
    }
}

/// The squares of `left` in groups that touch.
fn groups(mut left: BTreeSet<Square>) -> Vec<BTreeSet<Square>> {
    let mut out = Vec::new();
    while let Some(first) = left.pop_first() {
        let (mut group, mut next) = (BTreeSet::from([first]), vec![first]);
        while let Some((x, y)) = next.pop() {
            for s in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if left.remove(&s) {
                    group.insert(s);
                    next.push(s);
                }
            }
        }
        out.push(group);
    }
    out
}

/// The outer edge of a group of squares, by its corners, anticlockwise.
fn round(group: &BTreeSet<Square>, side: f64) -> Option<Vec<Pt>> {
    // From the lowest square of the leftmost column, along its foot, keeping the group on the left.
    let start = *group.first()?;
    let has = |x: i32, y: i32| group.contains(&(x, y));
    let (mut at, mut dir) = (start, (1, 0));
    let mut corners = Vec::new();
    // Each edge of a square is walked at most once.
    for _ in 0..=group.len().saturating_mul(4) {
        let (x, y) = (at.0 + dir.0, at.1 + dir.1);
        at = (x, y);
        // The squares ahead of this corner, to the left and to the right of the way walked.
        let (ahead_left, ahead_right) = match dir {
            (1, 0) => (has(x, y), has(x, y - 1)),
            (0, 1) => (has(x - 1, y), has(x, y)),
            (-1, 0) => (has(x - 1, y - 1), has(x - 1, y)),
            _ => (has(x, y - 1), has(x - 1, y - 1)),
        };
        let turned = match (ahead_left, ahead_right) {
            (false, _) => (-dir.1, dir.0),
            (true, false) => dir,
            (true, true) => (dir.1, -dir.0),
        };
        if turned != dir {
            corners.push(Pt::new((f64::from(x) - 0.5) * side, (f64::from(y) - 0.5) * side));
            dir = turned;
        }
        if at == start && dir == (1, 0) {
            return Some(corners);
        }
    }
    None
}
