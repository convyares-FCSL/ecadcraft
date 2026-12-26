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
//!   [`SQUARE_MM`] share one. They are found on squares of [`SQUARE_MM`], in proportion to what the marks cover. A group of marks wholly inside a cloud of
//!   the pending revision gets no other.
//!
//! This module draws nothing: ecad-engine turns the outlines into arcs and the triangles into lines.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::Effect;
use ecad_model::document::sheet::unit_scale;
use ecad_model::naming::id::{AidId, IdAllocator};
use ecad_model::registry::{Scope, resolve};
use ecad_model::{Aid, Document, Form, Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, Representation, RevisionRow, Role, Subject};

use super::compare::{Outline, Row};
use super::revisions::{issued, pending_n, pending_rev, rows};
use crate::defaults::print::CURRENT_CLOUDS;

/// The side of the squares the outlines are found on, and the length of a cloud's arcs, millimetres of the page.
pub const SQUARE_MM: f64 = 5.0;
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
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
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
    // Clear of the arcs, which bow out of the outline by about a third of their length.
    let (x, y) = (end.x, end.y + SQUARE_MM * k * 0.4);
    let corners = [Pt::new(x - half, y), Pt::new(x + half, y), Pt::new(x, y + height)];
    Some(Triangle { item: id, rev, corners, at: Pt::new(x, y + height * 0.32) })
}

/// The right end of the top edge of a cloud's outline.
fn top_end(item: &Item) -> Option<Pt> {
    let ItemKind::Primitive(Primitive::Polyline { vertices, .. }) = &item.kind else { return None };
    vertices.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)))
}

/// The outlines round everything `changes` marks, on the pages of `doc`: near ones joined, without those a cloud of the
/// pending revision goes round already.
pub fn round_changes(doc: &Document, changes: &[Row]) -> Vec<(PageId, Vec<Pt>)> {
    let mut marks: BTreeMap<PageId, Vec<&Outline>> = BTreeMap::new();
    for m in changes.iter().flat_map(|r| &r.marks).filter(|m| doc.pages().contains_key(&m.page)) {
        marks.entry(m.page).or_default().push(&m.outline);
    }
    let pending = pending_row(doc);
    let side = SQUARE_MM * unit_scale(doc.settings().length_unit);
    let mut out = Vec::new();
    for page in doc.page_order() {
        let Some(marks) = marks.get(page) else { continue };
        // What the clouds of the pending revision hold already.
        let mut held = BTreeSet::new();
        for (_, item, row) in clouds_on(doc, *page) {
            if row == pending {
                inside(item, side, &mut held);
            }
        }
        out.extend(groups(marks, side).iter().filter(|g| !g.is_subset(&held)).filter_map(|g| round(g, side)).map(|o| (*page, o)));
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

/// The squares `marks` cover, in groups that touch.
fn groups(marks: &[&Outline], side: f64) -> Vec<BTreeSet<Square>> {
    let mut left = BTreeSet::new();
    for m in marks {
        match m {
            Outline::Box(lo, hi) => cover(*lo, *hi, side, &mut left),
            Outline::Line(points) => {
                for (a, b) in points.iter().zip(points.iter().skip(1)) {
                    // A slanted piece in short steps, so its cloud follows it.
                    let straight = (a.x - b.x).abs() < side || (a.y - b.y).abs() < side;
                    let n = if straight { 1 } else { ((a.x - b.x).hypot(a.y - b.y) / side).ceil().clamp(1.0, 10_000.0) as usize };
                    let on = |i: usize| Pt::new(a.x + (b.x - a.x) * i as f64 / n as f64, a.y + (b.y - a.y) * i as f64 / n as f64);
                    for i in 0..n {
                        let (p, q) = (on(i), on(i + 1));
                        cover(Pt::new(p.x.min(q.x), p.y.min(q.y)), Pt::new(p.x.max(q.x), p.y.max(q.y)), side, &mut left);
                    }
                }
            }
        }
    }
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
