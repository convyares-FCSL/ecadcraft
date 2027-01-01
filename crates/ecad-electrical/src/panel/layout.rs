//! Where an enclosure's views stand on its panel layout page: side by side in the order of [`View::ALL`], as the cabinet opens out, all
//! at the page's scale and on one level, a fixed gap of paper apart. The top and the bottom stand above and below: their insides at the
//! plate, their outsides at the door. The block is centred in the frame's drawing area (above the title block's keep-out) with the room its
//! overall dimensions and captions take, so those stay in the drawing area too. A view the enclosure lacks (its door) takes no room.
//! A depth view takes the enclosure's depth by its height, and beside the door what stands out of it.
//!
//! A page of one face may be its drilling drawing: then the room beside it is that of its running dimensions.
//!
//! A page shows whole faces, or one face cropped to a window round a rail and the devices on it ([`PanelView`]). One with notes keeps room
//! for them: beside several views at the left for the plate's, and at the right for what is on a view at the right of the door, else at whichever side of
//! the one view its notes go ([`crate::panel::notes::targets`]).
//!
//! Face millimetres become page positions through [`FaceLayout::to_page`]; nothing stored moves when the
//! scale changes.

use ecad_model::Pt;
use ecad_model::document::sheet::{keep_out, margins_of, sheet_of, unit_scale};
use ecad_model::objects::panel::{Axis, CableEntry, Crop, DepthFrom, Face, FacePt, PanelView, Scale, Shows, Size2, View, ViewSet};
use ecad_model::objects::panel_labels::Labelled;
use ecad_model::{Document, Enclosure, PageId, PageKind, PanelItemKind, Word};

use crate::panel::geometry::{Box2, Rect};
use crate::panel::notes::Side;
use crate::panel::{busbar_span, footprint_area, footprint_at};

/// The least from the middle of one view to the middle of the next, paper millimetres: a narrow side's caption is wider than the side.
const CAPTION_ROOM: f64 = 36.0;
/// How far below a face its overall width dimension is, and beside it its height's ([`FaceLayout::height_at`]), paper millimetres.
pub const OVERALL_OFFSET: f64 = 8.0;
/// How far a dimension's ticks and a hole's cross reach, paper millimetres.
pub const TICK: f64 = 1.5;
/// How far below a face its caption is, paper millimetres.
pub const CAPTION_OFFSET: f64 = 16.0;
/// The room kept under the faces, paper millimetres: the caption's offset and one line of caption text.
pub const BELOW_FACES: f64 = CAPTION_OFFSET + 8.0;
/// The room kept left of the views, and right of them, paper millimetres: the height dimension and its figures.
pub const LEFT_OF_FACES: f64 = OVERALL_OFFSET + 6.0;
/// The side column left of the faces, paper millimetres: the notes, and beside the plate the cable-entry list.
pub const NOTE_ROOM: f64 = 60.0;
/// The room running dimensions take beside a drilling drawing's face, paper millimetres: their line, the way to the figures, the figures.
pub const HOLE_ROOM: f64 = 24.0;
/// The room round a drilling drawing's face where nothing is written, and that of the lines under it, paper millimetres.
const HOLE_EDGE: f64 = 4.0;
pub const HOLE_CAPTION: f64 = 18.0;
/// The room kept below a depth view's caption for what it says of the gap, paper millimetres, where the sheet has it.
pub const FINDING_ROOM: f64 = 14.0;

/// What a cropped view shows: `face` from `lo` to `hi`, face millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub face: Face,
    pub lo: FacePt,
    pub hi: FacePt,
}

/// The views of one enclosure on its page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceLayout {
    pub scale: Scale,
    /// The bottom-left corner of each face shown, paper millimetres, in the order of [`View::ALL`].
    corners: Corners,
    /// Whether everything shown fits the drawing area.
    pub fits: bool,
    /// What the page shows.
    pub view: PanelView,
    /// A cropped view's window; `None` shows its faces whole.
    pub window: Option<Window>,
    /// What a page of one view shows: its window, else the whole face; `None` for a page of several.
    pub shown: Option<Window>,
    /// The page's drawing area, paper millimetres: (left, bottom, right, top) ([`drawing_area`]).
    pub area: Area,
    /// How far a device stands out of the door of a depth view, paper millimetres; 0 with no such view.
    out: f64,
    /// Between two views side by side, paper millimetres.
    gap: f64,
    /// Paper millimetres to drawing units (1, or 1/25.4 in an inch project).
    unit: f64,
}

/// A drawing area, paper millimetres: (left, bottom, right, top).
pub(crate) type Area = (f64, f64, f64, f64);

type Corners = [Option<(f64, f64)>; View::ALL.len()];

/// The side of a view its height is written at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightAt {
    Left,
    Right,
}

/// The drawing area of `page`: inside the frame's margins, above the
/// title block's keep-out.
pub fn drawing_area(doc: &Document, page: PageId) -> Area {
    let spec = sheet_of(doc, page);
    let m = margins_of(doc, page);
    (m.left, m.bottom + keep_out(doc, page), f64::from(spec.width) - m.right, f64::from(spec.height) - m.top)
}

/// How many columns the views stand in.
const COLUMNS: usize = 10;

/// Where a view stands among its neighbours: its column, from the left, and in it above, in or below the row they share.
fn place_of(view: View) -> (usize, std::cmp::Ordering) {
    use std::cmp::Ordering::{Equal, Greater, Less};
    match view {
        View::Depth(DepthFrom::Left) => (0, Equal),
        View::Face(Face::LeftInside) => (1, Equal),
        View::Face(Face::TopInside) => (2, Greater),
        View::Face(Face::Plate) => (2, Equal),
        View::Face(Face::BottomInside) => (2, Less),
        View::Face(Face::RightInside) => (3, Equal),
        View::Depth(DepthFrom::Right) => (4, Equal),
        View::Face(Face::DoorInside) => (5, Equal),
        View::Face(Face::LeftOutside) => (6, Equal),
        View::Face(Face::TopOutside) => (7, Greater),
        View::Face(Face::DoorOutside) => (7, Equal),
        View::Face(Face::BottomOutside) => (7, Less),
        View::Face(Face::RightOutside) => (8, Equal),
        View::Face(Face::BackOutside) => (9, Equal),
    }
}

/// How large `view` of `enc` is: a face's size, or the enclosure's depth by its height; `None` for a door it lacks.
pub fn view_size(enc: &Enclosure, view: View) -> Option<Size2> {
    match view {
        View::Face(f) => enc.face(f),
        View::Depth(_) => Some(Size2 { width: enc.size.depth, height: enc.size.height }),
    }
}

/// How far the devices of enclosure `e` stand out of its door, millimetres.
fn out_of_door(doc: &Document, e: ecad_model::EnclosureId) -> f64 {
    let out = |d: ecad_model::DeviceId| Some(doc.devices().get(&d)?.datasheet.size?.depth?.0);
    let on_door = crate::panel::placed(doc, e).into_iter().filter(|(_, face)| *face == Face::DoorOutside);
    on_door.filter_map(|(d, _)| out(d)).fold(0.0, f64::max)
}

/// The views of a page side by side, before the block they make is placed on it: paper millimetres.
struct Block {
    /// Each face's bottom-left corner, from the left end of the block and the middle of the row the upright views share.
    corners: Corners,
    /// How wide the views are together, without the room round them.
    width: f64,
    /// How far they reach over and under the middle of the row.
    up: f64,
    down: f64,
    /// The room their overall height at the right takes.
    right: f64,
}

/// The views `views` of `enc` side by side at `scale`, `gap` paper millimetres apart, its devices standing `out` of its door by so many millimetres.
fn block(enc: &Enclosure, views: ViewSet, scale: Scale, out: f64, gap: f64) -> Block {
    use std::cmp::Ordering::{Equal, Greater, Less};
    let n = scale.n();
    let shown = || views.iter().filter_map(|v| view_size(enc, v).map(|s| (v, s.width.0 / n, s.height.0 / n)));
    // How far each column reaches to the left and the right of its middle.
    let mut wide = [(0.0_f64, 0.0_f64); COLUMNS];
    let mut row = 0.0_f64;
    for (view, w, h) in shown() {
        let (column, at) = place_of(view);
        let (left, right) = match view {
            View::Depth(DepthFrom::Left) => (0.0, out / n),
            View::Depth(DepthFrom::Right) => (out / n, 0.0),
            View::Face(_) => (0.0, 0.0),
        };
        if let Some(c) = wide.get_mut(column) {
            *c = (c.0.max(w / 2.0 + left), c.1.max(w / 2.0 + right));
        }
        if at == Equal {
            row = row.max(h);
        }
    }
    let mut middles = [0.0_f64; COLUMNS];
    let mut last: Option<(f64, f64)> = None;
    for (middle, (left, right)) in middles.iter_mut().zip(wide).filter(|(_, w)| w.1 > 0.0) {
        *middle = last.map_or(left, |(m, before)| m + (before + left + gap).max(CAPTION_ROOM));
        last = Some((*middle, right));
    }
    let mut out = Block { corners: Corners::default(), width: last.map_or(0.0, |(m, right)| m + right), up: row / 2.0, down: row / 2.0, right: 0.0 };
    for (corner, view) in out.corners.iter_mut().zip(View::ALL) {
        let Some((_, w, h)) = shown().find(|(v, ..)| *v == view) else { continue };
        let (column, at) = place_of(view);
        let y = match at {
            Equal => -h / 2.0,
            Greater => row / 2.0 + BELOW_FACES,
            Less => -row / 2.0 - BELOW_FACES - h,
        };
        out.up = out.up.max(y + h);
        out.down = out.down.max(-y);
        if view != View::Face(Face::Plate) && at == Equal {
            out.right = LEFT_OF_FACES;
        }
        *corner = Some((middles.get(column).copied().unwrap_or_default() - w / 2.0, y));
    }
    out
}

impl Block {
    /// The paper it takes with the room for its dimensions and captions, and for notes at the left and the right.
    fn extent(&self, notes: (f64, f64)) -> (f64, f64) {
        (LEFT_OF_FACES + notes.0 + self.width + self.right + notes.1, self.up + self.down + BELOW_FACES)
    }
}

fn fits_in(a: Area, e: (f64, f64)) -> bool {
    e.0 <= a.2 - a.0 + 1e-9 && e.1 <= a.3 - a.1 + 1e-9
}

/// What rail `rail` holds: the rail and the footprints on it, with its face; `None` for a rail that is gone.
fn held(doc: &Document, enc: &Enclosure, rail: ecad_model::PanelItemId) -> Option<(Face, Rect)> {
    let it = doc.panel_items().get(&rail).filter(|it| it.is_rail())?;
    let mut r = crate::panel::geometry::item_rect(&it.kind)?;
    let e = crate::panel::enclosures(doc).find(|(_, x)| x.location == enc.location).map(|(id, _)| id)?;
    for f in crate::panel::footprints(doc, e).iter().filter(|f| f.place.rail == Some(rail)) {
        let a = crate::panel::footprint_area(doc, f);
        r = crate::panel::geometry::Rect { x0: r.x0.min(a.x0), y0: r.y0.min(a.y0), x1: r.x1.max(a.x1), y1: r.y1.max(a.y1) };
    }
    Some((it.face, r))
}

/// The window a view cropped to rail `rail` shows: the rail and the footprints on it with the project's room round them
/// (`panel.rail_margin`), within its face; `None` for a rail that is gone.
pub fn rail_window(doc: &Document, enc: &Enclosure, rail: ecad_model::PanelItemId) -> Option<Window> {
    let (face, r) = held(doc, enc, rail)?;
    let (size, margin) = (enc.face(face)?, crate::defaults::panel::rail_margin(doc));
    let lo = FacePt::new((r.x0 - margin).max(0.0), (r.y0 - margin).max(0.0));
    let hi = FacePt::new((r.x1 + margin).min(size.width.0), (r.y1 + margin).min(size.height.0));
    (hi.x.0 > lo.x.0 && hi.y.0 > lo.y.0).then_some(Window { face, lo, hi })
}

/// The window a view of a band of rails shows ([`Crop::Rails`]): the face's whole width, from halfway between what the
/// two rails hold (their bars and devices) and what the next rail above holds (or the face's top) to halfway to what the
/// next rail below holds (or its bottom), so bands of neighbouring rails tile the face. It reaches further to take in whole
/// each trunking run along the rails lying between them and the neighbouring rails' bars, so a run between two bands
/// prints whole on both.
/// `None` when either rail is gone or they are on different faces.
pub fn rails_window(doc: &Document, enc: &Enclosure, first: ecad_model::PanelItemId, last: ecad_model::PanelItemId) -> Option<Window> {
    let ((face, a), (other, b)) = (held(doc, enc, first)?, held(doc, enc, last)?);
    if face != other {
        return None;
    }
    let size = enc.face(face)?;
    let e = doc.panel_items().get(&first)?.enclosure;
    let (mut top, mut bottom) = (size.height.0, 0.0_f64);
    let others = doc.panel_items().iter().filter(|(id, it)| it.enclosure == e && it.is_rail() && it.face == face && **id != first && **id != last);
    // Halfway between what the two rails hold and what the next rail holds: its devices, not only its bar.
    let (in0, in1) = (a.y0.min(b.y0), a.y1.max(b.y1));
    // The bars of the nearest rails above and below: the face's edges with none.
    let (mut above, mut below) = (size.height.0, 0.0_f64);
    for (id, it) in others {
        let (Some(r), Some((_, on))) = (crate::panel::geometry::item_rect(&it.kind), held(doc, enc, *id)) else { continue };
        if r.y0 >= in1 {
            top = top.min((in1 + on.y0) / 2.0);
            above = above.min(r.y0);
        } else if r.y1 <= in0 {
            bottom = bottom.max((in0 + on.y1) / 2.0);
            below = below.max(r.y1);
        }
    }
    // A trunking run along the rails between them and the next rails' bars prints whole, as a pack draws the runs above
    // and below its two rails: the band reaches past halfway to take it in. A run across the rails is cut as before.
    let runs = doc
        .panel_items()
        .values()
        .filter(|it| it.enclosure == e && it.face == face && matches!(it.kind, PanelItemKind::Trunking { axis: Axis::Horizontal, .. }));
    for r in runs.filter_map(|it| crate::panel::geometry::item_rect(&it.kind)) {
        if r.y0 >= below - 1e-9 && r.y1 <= above + 1e-9 {
            bottom = bottom.min(r.y0);
            top = top.max(r.y1);
        }
    }
    let (lo, hi) = (FacePt::new(0.0, bottom.max(0.0)), FacePt::new(size.width.0, top.min(size.height.0)));
    (hi.y.0 > lo.y.0).then_some(Window { face, lo, hi })
}

/// The detail page of rail `rail`, if it has one: a view cropped round it, else the first view of a band of rails that
/// names it or holds it, or of a rectangle of its face that holds the whole rail.
pub fn detail_page_of(doc: &Document, rail: ecad_model::PanelItemId) -> Option<PageId> {
    let it = doc.panel_items().get(&rail)?;
    let view_of = |p: &PageId| match doc.pages().get(p).map(|x| x.kind) {
        Some(PageKind::PanelLayout { view, .. }) => Some(view),
        _ => None,
    };
    let own = crate::panel::pages_of(doc, it.enclosure).find(|p| view_of(p).is_some_and(|v| v.crop() == Some(Crop::Rail(rail))));
    own.or_else(|| {
        let r = crate::panel::geometry::item_rect(&it.kind)?;
        crate::panel::pages_of(doc, it.enclosure).find(|p| {
            view_of(p).is_some_and(|v| match v.crop() {
                Some(Crop::Rails { first, last }) if first == rail || last == rail => true,
                Some(Crop::Rails { first, last }) => doc
                    .enclosures()
                    .get(&it.enclosure)
                    .and_then(|enc| rails_window(doc, enc, first, last))
                    .is_some_and(|w| w.face == it.face && w.lo.y.0 <= r.y0 && r.y1 <= w.hi.y.0),
                Some(Crop::Rect { lo, hi }) => v.shows_face(it.face) && lo.x.0 <= r.x0 && r.x1 <= hi.x.0 && lo.y.0 <= r.y0 && r.y1 <= hi.y.0,
                _ => false,
            })
        })
    })
}

fn id_of(doc: &Document, enc: &Enclosure) -> Option<ecad_model::EnclosureId> {
    crate::panel::enclosures(doc).find(|(_, x)| x.location == enc.location).map(|(id, _)| id)
}

/// The room kept for notes and the cable-entry list at the left and the right of a page of the whole faces of `view`. The left column
/// is kept for any note of the plate or beside it, shown or not, so ticking a view does not move the others. Between the plate and the
/// right side no room is kept: such a note stands by its item or in the room beside its view.
fn note_room(doc: &Document, enc: &Enclosure, view: PanelView) -> (f64, f64) {
    let id = id_of(doc, enc);
    let noted = || doc.panel_items().values().filter(|it| Some(it.enclosure) == id && it.note.is_some() && !it.is_dimension());
    let at_right = noted().any(|it| view.shows_face(it.face) && crate::panel::notes::is_at_right(it.face));
    let left = |face| matches!(face, Face::LeftInside | Face::TopInside | Face::Plate | Face::BottomInside);
    let at_left = noted().any(|it| left(it.face)) || lists(doc, view);
    let room = |has: bool| if has { NOTE_ROOM } else { 0.0 };
    (room(at_left), room(at_right))
}

/// The one face `view` shows, with the part of it that shows; `None` when it shows several, or a depth view alone.
fn one_face(doc: &Document, enc: &Enclosure, view: PanelView) -> Option<(Face, Option<Window>)> {
    match view.shows {
        Shows::Whole { views, .. } => views.iter().next().filter(|_| views.len() == 1).and_then(View::face).map(|f| (f, None)),
        Shows::Part { face, crop } => {
            let window = match crop {
                Crop::Rail(r) => rail_window(doc, enc, r),
                Crop::Rails { first, last } => rails_window(doc, enc, first, last),
                Crop::Rect { lo, hi } => Some(Window { face, lo, hi }),
            };
            Some((face, window))
        }
        Shows::Plate(plate) => {
            let it = doc.panel_items().get(&plate)?;
            let r = crate::panel::geometry::item_rect(&it.kind)?;
            Some((it.face, Some(Window { face: it.face, lo: FacePt::new(r.x0, r.y0), hi: FacePt::new(r.x1, r.y1) })))
        }
    }
}

/// The views of enclosure `enc` on panel layout page `page`; `None` when `page` is not one, or its one view is of a door the enclosure
/// lacks.
pub fn layout(doc: &Document, page: PageId, enc: &Enclosure) -> Option<FaceLayout> {
    let PageKind::PanelLayout { scale, view, .. } = doc.pages().get(&page)?.kind else { return None };
    laid_out(doc, drawing_area(doc, page), enc, scale, view)
}

/// The views of `enc` that `view` shows, at `scale`, in the drawing area `a`.
fn laid_out(doc: &Document, a: Area, enc: &Enclosure, scale: Scale, view: PanelView) -> Option<FaceLayout> {
    let unit = unit_scale(doc.settings().length_unit);
    let n = scale.n();
    let gap = crate::defaults::panel::view_gap(doc);
    let mut corners = Corners::default();
    if let Some((face, window)) = one_face(doc, enc, view) {
        let size = enc.face(face)?;
        let whole = Window { face, lo: FacePt::new(0.0, 0.0), hi: FacePt::new(size.width.0, size.height.0) };
        let w = window.unwrap_or(whole);
        // A note goes in the margin nearer its item: the left column when one does or the view lists cables, the right
        // when one does, past the same gap.
        if let Some((_, corner)) = view.drilling() {
            let room = |has: bool| if has { HOLE_ROOM } else { HOLE_EDGE };
            let (left, right) = (room(!corner.is_right()), room(corner.is_right()));
            let (above, below) = (room(corner.is_top()), room(!corner.is_top()) + HOLE_CAPTION);
            let extent = (left + (w.hi.x.0 - w.lo.x.0) / n + right, below + (w.hi.y.0 - w.lo.y.0) / n + above);
            let at = ((a.0 + a.2 - extent.0) / 2.0 + left - w.lo.x.0 / n, (a.1 + a.3 - extent.1) / 2.0 + below - w.lo.y.0 / n);
            for (corner, _) in corners.iter_mut().zip(View::ALL).filter(|(_, v)| *v == View::Face(face)) {
                *corner = Some(at);
            }
            return Some(FaceLayout { scale, corners, fits: fits_in(a, extent), out: 0.0, gap, unit, view, window, shown: Some(w), area: a });
        }
        let sides = id_of(doc, enc).map(|e| crate::panel::notes::targets(doc, e, &view, Some(w))).unwrap_or_default();
        let has_left = lists(doc, view) || sides.iter().any(|t| t.side == Side::Left);
        let has_right = sides.iter().any(|t| t.side == Side::Right);
        let (ww, wh) = ((w.hi.x.0 - w.lo.x.0) / n, (w.hi.y.0 - w.lo.y.0) / n);
        // Each column takes its full room when the drawing area has it, else an even share of what is left beside the
        // view, so the notes wrap narrower and stay on the page.
        let columns = f64::from(u8::from(has_left) + u8::from(has_right));
        let free = a.2 - a.0 - ww - LEFT_OF_FACES - if has_right { LEFT_OF_FACES } else { 0.0 };
        let room = if columns > 0.0 { NOTE_ROOM.min(free / columns).max(0.0) } else { 0.0 };
        let left = if has_left { room } else { 0.0 };
        let right = if has_right { room + LEFT_OF_FACES } else { 0.0 };
        let (bw, bh) = (ww + LEFT_OF_FACES + left + right, wh + BELOW_FACES);
        let x = (a.0 + a.2 - bw) / 2.0 + LEFT_OF_FACES + left;
        let y = (a.1 + a.3) / 2.0 + BELOW_FACES / 2.0 - wh / 2.0;
        for (corner, _) in corners.iter_mut().zip(View::ALL).filter(|(_, v)| *v == View::Face(face)) {
            // The face's corner, so that the window's low corner lands at (x, y).
            *corner = Some((x - w.lo.x.0 / n, y - w.lo.y.0 / n));
        }
        return Some(FaceLayout { scale, corners, fits: fits_in(a, (bw, bh)), out: 0.0, gap, unit, view, window, shown: Some(w), area: a });
    }
    let has_depth = view.shows_depth();
    let out = id_of(doc, enc).filter(|_| has_depth).map_or(0.0, |e| out_of_door(doc, e));
    let block = block(enc, view.views()?, scale, out, gap);
    let notes = note_room(doc, enc, view);
    let mut extent = block.extent(notes);
    let fits = fits_in(a, extent);
    let roomy = (extent.0, extent.1 + FINDING_ROOM);
    let findings = if has_depth && fits_in(a, roomy) { FINDING_ROOM } else { 0.0 };
    extent.1 += findings;
    // The block of faces, dimensions and captions is centred.
    let x0 = (a.0 + a.2 - extent.0) / 2.0 + LEFT_OF_FACES + notes.0;
    let middle = (a.1 + a.3 - extent.1) / 2.0 + findings + BELOW_FACES + block.down;
    for (corner, at) in corners.iter_mut().zip(block.corners) {
        *corner = at.map(|(x, y)| (x0 + x, middle + y));
    }
    Some(FaceLayout { scale, corners, fits, out: out / n, gap, unit, view, window: None, shown: None, area: a })
}

/// Whether what `view` shows of `enc` fits `page`'s drawing area at `scale`.
pub fn fits_at(doc: &Document, page: PageId, enc: &Enclosure, scale: Scale, view: PanelView) -> bool {
    fits_area(doc, drawing_area(doc, page), enc, scale, view)
}

/// Whether what `view` shows of `enc` fits the drawing area `area` at `scale`.
pub(crate) fn fits_area(doc: &Document, area: Area, enc: &Enclosure, scale: Scale, view: PanelView) -> bool {
    laid_out(doc, area, enc, scale, view).is_none_or(|l| l.fits)
}

/// The first scale of the list, from 1:1, at which what `view` shows of `enc` fits `page`'s drawing area.
pub fn scale_that_fits(doc: &Document, page: PageId, enc: &Enclosure, view: PanelView) -> Option<Scale> {
    let area = drawing_area(doc, page);
    <Scale as Word>::ALL.iter().copied().find(|s| fits_area(doc, area, enc, *s, view))
}

impl FaceLayout {
    /// Paper millimetres `mm` in drawing units.
    pub fn paper(&self, mm: f64) -> f64 {
        mm * self.unit
    }

    /// Face millimetres `mm` in drawing units, at the page's scale.
    pub fn face(&self, mm: f64) -> f64 {
        mm / self.scale.n() * self.unit
    }

    /// The part of `face` of `enc` the view shows, as a box on the page.
    pub fn shown_box(&self, enc: &Enclosure, face: Face) -> Option<crate::panel::labels::Box2> {
        match self.window {
            Some(w) if w.face != face => None,
            Some(w) => self.to_page(w.face, w.lo).zip(self.to_page(w.face, w.hi)),
            None => enc.face(face).and_then(|s| self.box_on_page(face, &Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 })),
        }
    }

    /// Whether the view shows the middle of `on`, a box on the page over `face`.
    pub fn shows_middle(&self, enc: &Enclosure, face: Face, on: crate::panel::labels::Box2) -> bool {
        let (x, y) = ((on.0.x + on.1.x) / 2.0, (on.0.y + on.1.y) / 2.0);
        match self.window {
            Some(_) => self.shown_box(enc, face).is_some_and(|(lo, hi)| x > lo.x && x < hi.x && y > lo.y && y < hi.y),
            None => self.has(face),
        }
    }

    /// The faces shown that the enclosure has, in the order they stand.
    pub fn faces(&self) -> impl Iterator<Item = Face> + '_ {
        View::ALL.into_iter().zip(self.corners).filter(|(_, at)| at.is_some()).filter_map(|(v, _)| v.face())
    }

    /// Every view shown, the depth views too, in the order they stand.
    pub fn views(&self) -> impl Iterator<Item = View> + '_ {
        View::ALL.into_iter().zip(self.corners).filter(|(_, at)| at.is_some()).map(|(v, _)| v)
    }

    /// Whether the page shows `face`.
    pub fn has(&self, face: Face) -> bool {
        self.corner(face).is_some()
    }

    /// The face what belongs to the whole enclosure is written at: the plate, else the first one shown.
    pub fn main_face(&self) -> Option<Face> {
        if self.has(Face::Plate) { Some(Face::Plate) } else { self.faces().next() }
    }

    /// The side of `view` its overall height is written at: the plate's at its left, the outermost views' on the outside, the others',
    /// which are as high as a neighbour, nowhere. The depth of a top or bottom, and the height on a page of one view, is at the left. A
    /// depth view's is at the back of the cabinet, clear of what stands out of the door.
    pub fn height_at(&self, view: View) -> Option<HeightAt> {
        let upright = |v: &View| place_of(*v).1.is_eq();
        if view == View::Face(Face::Plate) || !upright(&view) || self.shown.is_some() {
            return Some(HeightAt::Left);
        }
        let (first, last) = (self.views().find(upright) == Some(view), self.views().filter(upright).last() == Some(view));
        match view {
            View::Depth(from) => (first || last).then_some(if from == DepthFrom::Left { HeightAt::Left } else { HeightAt::Right }),
            View::Face(_) if last => Some(HeightAt::Right),
            View::Face(_) => first.then_some(HeightAt::Left),
        }
    }

    /// How wide the caption of `view` of `enc` may be to stay clear of its neighbours', page units.
    pub fn caption_width(&self, enc: &Enclosure, view: View) -> f64 {
        let own = view_size(enc, view).map_or(0.0, |s| s.width.0 / self.scale.n());
        self.paper((own + self.gap).max(CAPTION_ROOM) - 2.0)
    }

    /// The bottom-left corner of `face`, paper millimetres; `None` for a face the page does not show.
    fn corner(&self, face: Face) -> Option<(f64, f64)> {
        self.corner_of(View::Face(face))
    }

    fn corner_of(&self, view: View) -> Option<(f64, f64)> {
        View::ALL.iter().zip(self.corners).find(|(v, _)| **v == view).and_then(|(_, at)| at)
    }

    /// The page position of point `p` of `view`, millimetres from its bottom-left corner; `None` for a view the page does not show.
    pub fn view_to_page(&self, view: View, p: FacePt) -> Option<Pt> {
        let (x0, y0) = self.corner_of(view)?;
        let n = self.scale.n();
        Some(Pt::new((x0 + p.x.0 / n) * self.unit, (y0 + p.y.0 / n) * self.unit))
    }

    /// The box on the page that `r` of `view` is drawn as; `None` for a view the page does not show.
    pub fn view_box(&self, view: View, r: &Rect) -> Option<crate::panel::labels::Box2> {
        Some((self.view_to_page(view, FacePt::new(r.x0, r.y0))?, self.view_to_page(view, FacePt::new(r.x1, r.y1))?))
    }

    /// The box on the page of depth view `from` of `enc`, with what stands out of its door.
    pub fn depth_box(&self, enc: &Enclosure, from: DepthFrom) -> Option<crate::panel::labels::Box2> {
        let whole = Rect { x0: 0.0, y0: 0.0, x1: enc.size.depth.0, y1: enc.size.height.0 };
        let (lo, hi) = self.view_box(View::Depth(from), &whole)?;
        let out = self.paper(self.out);
        Some(match from {
            DepthFrom::Left => (lo, Pt::new(hi.x + out, hi.y)),
            DepthFrom::Right => (Pt::new(lo.x - out, lo.y), hi),
        })
    }

    /// Whether page position `at` is over a depth view, where nothing is placed or moved.
    pub fn is_over_depth(&self, enc: &Enclosure, at: Pt) -> bool {
        let boxes = <DepthFrom as Word>::ALL.iter().filter_map(|from| self.depth_box(enc, *from));
        boxes.into_iter().any(|(lo, hi)| at.x >= lo.x && at.x <= hi.x && at.y >= lo.y && at.y <= hi.y)
    }

    /// The box on the page that `r` of `face` is drawn as; `None` for a face the page does not show.
    pub fn box_on_page(&self, face: Face, r: &Rect) -> Option<crate::panel::labels::Box2> {
        Some((self.to_page(face, FacePt::new(r.x0, r.y0))?, self.to_page(face, FacePt::new(r.x1, r.y1))?))
    }

    /// The page position of point `p` on `face`; `None` for a face the page does not show.
    pub fn to_page(&self, face: Face, p: FacePt) -> Option<Pt> {
        self.view_to_page(View::Face(face), p)
    }

    /// Page position `at` in `face`'s millimetres, wherever it is (past the face's edges too); `None` for a face the page does not show.
    pub fn on_face(&self, face: Face, at: Pt) -> Option<FacePt> {
        let (x0, y0) = self.corner(face)?;
        let n = self.scale.n();
        Some(FacePt::new((at.x / self.unit - x0) * n, (at.y / self.unit - y0) * n))
    }

    /// The point of the face under page position `at`, with its face; `None` when `at` is over none, or past the window.
    pub fn from_page(&self, enc: &Enclosure, at: Pt) -> Option<(Face, FacePt)> {
        self.faces().find_map(|face| {
            let (p, size) = (self.on_face(face, at)?, enc.face(face)?);
            let within = |lo: FacePt, hi: FacePt| p.x.0 >= lo.x.0 && p.x.0 <= hi.x.0 && p.y.0 >= lo.y.0 && p.y.0 <= hi.y.0;
            let on = within(FacePt::new(0.0, 0.0), FacePt { x: size.width, y: size.height });
            (on && self.window.is_none_or(|w| w.face == face && within(w.lo, w.hi))).then_some((face, p))
        })
    }

    /// The left (`right`: the right) edge of what is shown, page units.
    fn edge(&self, enc: &Enclosure, right: bool) -> Option<f64> {
        let (lo, hi) = self.shown_rect(enc)?;
        Some(if right { hi.x } else { lo.x })
    }

    /// Where the page's side column ends at the right, page units: left of what is shown, past its height dimension.
    pub fn column_right(&self, enc: &Enclosure) -> Option<f64> {
        Some(self.edge(enc, false)? - self.paper(LEFT_OF_FACES + 2.0))
    }

    /// Where the right-hand note column starts at the left, page units: past what is shown by the same gap the left column keeps.
    pub fn column_left(&self, enc: &Enclosure) -> Option<f64> {
        Some(self.edge(enc, true)? + self.paper(LEFT_OF_FACES + 2.0))
    }

    /// How wide a note column is, page units: [`NOTE_ROOM`] less its gaps, or less where the drawing area is narrower
    /// (`left`: the left column, else the right one).
    pub fn column_width(&self, enc: &Enclosure, left: bool) -> f64 {
        let full = self.paper(NOTE_ROOM - 6.0);
        let room = if left {
            self.column_right(enc).map(|r| r - self.paper(self.area.0))
        } else {
            self.column_left(enc).map(|l| self.paper(self.area.2) - l)
        };
        room.map_or(full, |r| full.min(r - self.paper(2.0)).max(0.0))
    }

    /// What is shown, page units (low and high corners): its window, else its faces.
    pub fn shown_rect(&self, enc: &Enclosure) -> Option<(Pt, Pt)> {
        if let Some(w) = self.window {
            return Some((self.to_page(w.face, w.lo)?, self.to_page(w.face, w.hi)?));
        }
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for view in self.views() {
            let Some(s) = view_size(enc, view) else { continue };
            for p in [FacePt::new(0.0, 0.0), FacePt::new(s.width.0, s.height.0)].iter().filter_map(|p| self.view_to_page(view, *p)) {
                lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
                hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
            }
        }
        (lo.x.is_finite() && hi.x.is_finite()).then_some((lo, hi))
    }
}

/// Whether panel layout page `page` lists the cables entering its enclosure: its view shows the plate and lists
/// cables, and the project has cables.
pub fn lists_cables(doc: &Document, page: PageId) -> bool {
    matches!(doc.pages().get(&page).map(|p| p.kind), Some(PageKind::PanelLayout { view, .. }) if lists(doc, view))
}

/// Whether `view` lists the cables entering its enclosure: it shows the plate, its cable-entry list is shown and the
/// project has cables.
fn lists(doc: &Document, view: PanelView) -> bool {
    view.drilling().is_none() && view.shows_face(Face::Plate) && view.cable_entry == CableEntry::Shown && !doc.cables().is_empty()
}

/// Where what `of` names is drawn on panel layout page `page`, page units; `None` when the page does not draw it.
pub fn labelled_box(doc: &Document, page: PageId, of: Labelled) -> Option<Box2> {
    let e = doc.pages().get(&page)?.kind.enclosure()?;
    let enc = doc.enclosures().get(&e)?;
    let l = layout(doc, page, enc)?;
    match of {
        Labelled::Footprint(rep) => footprint_at(doc, rep).and_then(|f| l.box_on_page(f.place.face, &footprint_area(doc, &f))),
        Labelled::Item(i) => {
            let it = doc.panel_items().get(&i).filter(|it| it.enclosure == e)?;
            let r = crate::panel::geometry::item_rect(&it.kind).or_else(|| busbar_span(doc, it).map(|s| s.bar))?;
            l.box_on_page(it.face, &r)
        }
        Labelled::Enclosure => {
            let face = l.main_face()?;
            let s = enc.face(face)?;
            l.box_on_page(face, &Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 })
        }
    }
}
