//! Where an enclosure's faces sit on its panel layout page: the plate at the left and the door at the
//! right, a fixed gap of paper apart, both at the page's scale, centred in the frame's drawing area
//! (above the title block's keep-out) with the room their overall dimensions and captions take below and left of
//! them, so those stay in the drawing area too. With no door the plate is centred alone.
//!
//! A page shows one view of its enclosure ([`PanelView`]): the overview (both faces, whole), one face whole, or one
//! face cropped to a window round a rail and the devices on it. A view with notes keeps room for them: the overview at
//! the left of its faces, a view of one face at whichever side its notes go ([`crate::panel::notes::targets`]).
//!
//! Face millimetres become page positions through [`FaceLayout::to_page`]; nothing stored moves when the
//! scale changes.

use ecad_model::Pt;
use ecad_model::document::sheet::{keep_out, margins_of, sheet_of, unit_scale};
use ecad_model::objects::panel::{Axis, CableEntry, Crop, Face, FacePt, PanelView, Scale, Size2, ViewFaces};
use ecad_model::{Document, Enclosure, PageId, PageKind, PanelItemKind, Word};

use crate::panel::geometry::Rect;
use crate::panel::notes::Side;

/// Paper millimetres between the plate and the door.
pub const FACE_GAP: f64 = 20.0;
/// How far below a face its overall width dimension is, and beside it its height's (left of the plate, right of
/// the door, so neither sits in the gap between them), paper millimetres.
pub const OVERALL_OFFSET: f64 = 8.0;
/// How far below a face its caption is, paper millimetres.
pub const CAPTION_OFFSET: f64 = 16.0;
/// The room kept under the faces, paper millimetres: the caption's offset and one line of caption text.
pub const BELOW_FACES: f64 = CAPTION_OFFSET + 8.0;
/// The room kept left of the plate, and right of the door, paper millimetres: the height dimension and its figures.
pub const LEFT_OF_FACES: f64 = OVERALL_OFFSET + 6.0;
/// The side column left of the faces, paper millimetres: the notes, and beside the plate the cable-entry list.
pub const NOTE_ROOM: f64 = 60.0;
/// How far a cropped view reaches past its rail and the devices on it, face millimetres.
pub const CROP_MARGIN: f64 = 15.0;

/// What a cropped view shows: `face` from `lo` to `hi`, face millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub face: Face,
    pub lo: FacePt,
    pub hi: FacePt,
}

/// The faces of one enclosure on its page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceLayout {
    pub scale: Scale,
    /// The plate's bottom-left corner, paper millimetres.
    pub plate: (f64, f64),
    /// The door's bottom-left corner, paper millimetres; `None` with no door.
    pub door: Option<(f64, f64)>,
    /// Whether both faces fit the drawing area.
    pub fits: bool,
    /// What the page shows.
    pub view: PanelView,
    /// A cropped view's window; `None` shows its faces whole.
    pub window: Option<Window>,
    /// What a view of one face shows: its window, else the whole face; `None` for the overview of both faces.
    pub shown: Option<Window>,
    /// The page's drawing area, paper millimetres: (left, bottom, right, top) ([`drawing_area`]).
    pub area: (f64, f64, f64, f64),
    /// Paper millimetres to drawing units (1, or 1/25.4 in an inch project).
    unit: f64,
}

/// The drawing area of `page`, paper millimetres: (left, bottom, right, top): inside the frame's margins, above the
/// title block's keep-out.
pub fn drawing_area(doc: &Document, page: PageId) -> (f64, f64, f64, f64) {
    let spec = sheet_of(doc, page);
    let m = margins_of(doc, page);
    (m.left, m.bottom + keep_out(doc, page), f64::from(spec.width) - m.right, f64::from(spec.height) - m.top)
}

/// The paper size both faces take at `scale`, with the room for their dimensions and captions.
fn extent(enc: &Enclosure, scale: Scale) -> (f64, f64) {
    let n = scale.n();
    let plate = enc.plate;
    let (w, h) = match enc.door {
        Some(door) => ((plate.width.0 + door.width.0) / n + FACE_GAP + LEFT_OF_FACES, plate.height.0.max(door.height.0) / n),
        None => (plate.width.0 / n, plate.height.0 / n),
    };
    (w + LEFT_OF_FACES, h + BELOW_FACES)
}

fn fits_in(a: (f64, f64, f64, f64), e: (f64, f64)) -> bool {
    e.0 <= a.2 - a.0 + 1e-9 && e.1 <= a.3 - a.1 + 1e-9
}

/// The window a view cropped to rail `rail` shows: the rail and the footprints on it, [`CROP_MARGIN`] round them,
/// within its face; `None` for a rail that is gone.
pub fn rail_window(doc: &Document, enc: &Enclosure, rail: ecad_model::PanelItemId) -> Option<Window> {
    let it = doc.panel_items().get(&rail).filter(|it| it.is_rail())?;
    let mut r = crate::panel::geometry::item_rect(&it.kind)?;
    let e = crate::panel::enclosures(doc).find(|(_, x)| x.location == enc.location).map(|(id, _)| id)?;
    for f in crate::panel::footprints(doc, e).iter().filter(|f| f.place.rail == Some(rail)) {
        let a = crate::panel::footprint_area(doc, f);
        r = crate::panel::geometry::Rect { x0: r.x0.min(a.x0), y0: r.y0.min(a.y0), x1: r.x1.max(a.x1), y1: r.y1.max(a.y1) };
    }
    let size = enc.face(it.face)?;
    let lo = FacePt::new((r.x0 - CROP_MARGIN).max(0.0), (r.y0 - CROP_MARGIN).max(0.0));
    let hi = FacePt::new((r.x1 + CROP_MARGIN).min(size.width.0), (r.y1 + CROP_MARGIN).min(size.height.0));
    (hi.x.0 > lo.x.0 && hi.y.0 > lo.y.0).then_some(Window { face: it.face, lo, hi })
}

/// The window a view of a band of rails shows ([`Crop::Rails`]): the face's whole width, from halfway between what the
/// two rails hold (their bars and devices) and what the next rail above holds (or the face's top) to halfway to what the
/// next rail below holds (or its bottom), so bands of neighbouring rails tile the face. It reaches further to take in whole
/// each trunking run along the rails lying between them and the neighbouring rails' bars, so a run between two bands
/// prints whole on both.
/// `None` when either rail is gone or they are on different faces.
pub fn rails_window(doc: &Document, enc: &Enclosure, first: ecad_model::PanelItemId, last: ecad_model::PanelItemId) -> Option<Window> {
    let (a, b) = (rail_window(doc, enc, first)?, rail_window(doc, enc, last)?);
    if a.face != b.face {
        return None;
    }
    let (y0, y1) = (a.lo.y.0.min(b.lo.y.0), a.hi.y.0.max(b.hi.y.0));
    let size = enc.face(a.face)?;
    let e = doc.panel_items().get(&first)?.enclosure;
    let (mut top, mut bottom) = (size.height.0, 0.0_f64);
    let others = doc.panel_items().iter().filter(|(id, it)| it.enclosure == e && it.is_rail() && it.face == a.face && **id != first && **id != last);
    // Halfway between what the two rails hold and what the next rail holds: its devices, not only its bar.
    let (in0, in1) = (y0 + CROP_MARGIN, y1 - CROP_MARGIN);
    // The bars of the nearest rails above and below: the face's edges with none.
    let (mut above, mut below) = (size.height.0, 0.0_f64);
    for (id, it) in others {
        let (Some(r), Some(w)) = (crate::panel::geometry::item_rect(&it.kind), rail_window(doc, enc, *id)) else { continue };
        let (lo, hi) = (w.lo.y.0 + CROP_MARGIN, w.hi.y.0 - CROP_MARGIN);
        if r.y0 >= in1 {
            top = top.min((in1 + lo) / 2.0);
            above = above.min(r.y0);
        } else if r.y1 <= in0 {
            bottom = bottom.max((in0 + hi) / 2.0);
            below = below.max(r.y1);
        }
    }
    // A trunking run along the rails between them and the next rails' bars prints whole, as a pack draws the runs above
    // and below its two rails: the band reaches past halfway to take it in. A run across the rails is cut as before.
    let runs = doc
        .panel_items()
        .values()
        .filter(|it| it.enclosure == e && it.face == a.face && matches!(it.kind, PanelItemKind::Trunking { axis: Axis::Horizontal, .. }));
    for r in runs.filter_map(|it| crate::panel::geometry::item_rect(&it.kind)) {
        if r.y0 >= below - 1e-9 && r.y1 <= above + 1e-9 {
            bottom = bottom.min(r.y0);
            top = top.max(r.y1);
        }
    }
    let (lo, hi) = (FacePt::new(0.0, bottom.max(0.0)), FacePt::new(size.width.0, top.min(size.height.0)));
    (hi.y.0 > lo.y.0).then_some(Window { face: a.face, lo, hi })
}

/// Whether a view of enclosure `enc` shows a note: any of its items has one.
fn has_notes(doc: &Document, enc: &Enclosure) -> bool {
    let id = crate::panel::enclosures(doc).find(|(_, x)| x.location == enc.location).map(|(id, _)| id);
    doc.panel_items().values().any(|it| Some(it.enclosure) == id && it.note.is_some())
}

/// The faces of enclosure `enc` on panel layout page `page`; `None` when `page` is not one.
pub fn layout(doc: &Document, page: PageId, enc: &Enclosure) -> Option<FaceLayout> {
    let PageKind::PanelLayout { scale, view, .. } = doc.pages().get(&page)?.kind else { return None };
    let a = drawing_area(doc, page);
    let unit = unit_scale(doc.settings().length_unit);
    let n = scale.n();
    // One face: whole, or the window a crop shows.
    let one = match view.faces {
        ViewFaces::Both => None,
        ViewFaces::Plate => Some(Face::Plate),
        ViewFaces::Door => Some(Face::Door),
    };
    if let Some(face) = one {
        let size = enc.face(face)?;
        let whole = Window { face, lo: FacePt::new(0.0, 0.0), hi: FacePt::new(size.width.0, size.height.0) };
        let window = match view.crop {
            Crop::Whole => None,
            Crop::Rail(r) => rail_window(doc, enc, r),
            Crop::Rails { first, last } => rails_window(doc, enc, first, last),
            Crop::Rect { lo, hi } => Some(Window { face, lo, hi }),
        };
        let w = window.unwrap_or(whole);
        // A note goes in the margin nearer its item: the left column when one does or the view lists cables, the right
        // when one does, past the same gap.
        let sides = crate::panel::enclosures(doc)
            .find(|(_, x)| x.location == enc.location)
            .map(|(e, _)| crate::panel::notes::targets(doc, e, view.faces, Some(w)))
            .unwrap_or_default();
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
        // The face's corner, so that the window's low corner lands at (x, y).
        let origin = (x - w.lo.x.0 / n, y - w.lo.y.0 / n);
        let (plate, door) = match face {
            Face::Plate => (origin, None),
            Face::Door => (origin, Some(origin)),
        };
        return Some(FaceLayout { scale, plate, door, fits: fits_in(a, (bw, bh)), unit, view, window, shown: Some(w), area: a });
    }
    // The overview: every note in the left column.
    let notes = if has_notes(doc, enc) || lists(doc, view) { NOTE_ROOM } else { 0.0 };
    let (w, h) = extent(enc, scale);
    let w = w + notes;
    // The block of faces, dimensions and captions is centred; the faces sit at its top right.
    let x0 = (a.0 + a.2 - w) / 2.0 + LEFT_OF_FACES + notes;
    let mid_y = (a.1 + a.3) / 2.0 + BELOW_FACES / 2.0;
    let plate = (x0, mid_y - enc.plate.height.0 / n / 2.0);
    let door = enc.door.map(|d| (x0 + enc.plate.width.0 / n + FACE_GAP, mid_y - d.height.0 / n / 2.0));
    Some(FaceLayout { scale, plate, door, fits: fits_in(a, (w, h)), unit, view, window: None, shown: None, area: a })
}

/// Whether both faces of `enc` fit `page`'s drawing area at `scale`.
pub fn fits_at(doc: &Document, page: PageId, enc: &Enclosure, scale: Scale) -> bool {
    fits_in(drawing_area(doc, page), extent(enc, scale))
}

/// The first scale of the list, from 1:1, at which both faces fit `page`'s drawing area.
pub fn scale_that_fits(doc: &Document, page: PageId, enc: &Enclosure) -> Option<Scale> {
    let a = drawing_area(doc, page);
    <Scale as Word>::ALL.iter().copied().find(|s| fits_in(a, extent(enc, *s)))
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
            None => self.view.faces.shows(face),
        }
    }

    /// The box on the page that `r` of `face` is drawn as; `None` for a face the page does not show.
    pub fn box_on_page(&self, face: Face, r: &Rect) -> Option<crate::panel::labels::Box2> {
        Some((self.to_page(face, FacePt::new(r.x0, r.y0))?, self.to_page(face, FacePt::new(r.x1, r.y1))?))
    }

    /// The page position of point `p` on `face`; `None` for a door the enclosure lacks or a face the view does not
    /// show.
    pub fn to_page(&self, face: Face, p: FacePt) -> Option<Pt> {
        if !self.view.faces.shows(face) {
            return None;
        }
        let (x0, y0) = match face {
            Face::Plate => self.plate,
            Face::Door => self.door?,
        };
        let n = self.scale.n();
        Some(Pt::new((x0 + p.x.0 / n) * self.unit, (y0 + p.y.0 / n) * self.unit))
    }

    /// Page position `at` in `face`'s millimetres, wherever it is (past the face's edges too); `None` for a
    /// door the enclosure lacks.
    pub fn on_face(&self, face: Face, at: Pt) -> Option<FacePt> {
        let (x0, y0) = match face {
            Face::Plate => self.plate,
            Face::Door => self.door?,
        };
        let n = self.scale.n();
        Some(FacePt::new((at.x / self.unit - x0) * n, (at.y / self.unit - y0) * n))
    }

    /// The point of a face under page position `at`, with its face: the plate's when `at` is over it, the
    /// door's when over that, else `None`.
    pub fn from_page(&self, enc: &Enclosure, at: Pt) -> Option<(Face, FacePt)> {
        let n = self.scale.n();
        let (px, py) = (at.x / self.unit, at.y / self.unit);
        let on = |o: (f64, f64), s: Size2| {
            let (x, y) = ((px - o.0) * n, (py - o.1) * n);
            (x >= 0.0 && y >= 0.0 && x <= s.width.0 && y <= s.height.0).then(|| FacePt::new(x, y))
        };
        let inside = |face: Face, p: FacePt| {
            self.view.faces.shows(face)
                && self.window.is_none_or(|w| w.face == face && p.x.0 >= w.lo.x.0 && p.x.0 <= w.hi.x.0 && p.y.0 >= w.lo.y.0 && p.y.0 <= w.hi.y.0)
        };
        if let Some(p) = on(self.plate, enc.plate).filter(|p| inside(Face::Plate, *p)) {
            return Some((Face::Plate, p));
        }
        match (self.door, enc.door) {
            (Some(o), Some(s)) => on(o, s).filter(|p| inside(Face::Door, *p)).map(|p| (Face::Door, p)),
            _ => None,
        }
    }

    /// Where the view's side column ends at the right, page units: left of the leftmost face shown (or the window),
    /// past its height dimension.
    pub fn column_right(&self) -> Option<f64> {
        let face = if self.view.faces.shows(Face::Plate) { Face::Plate } else { Face::Door };
        let corner = match self.window {
            Some(w) => self.to_page(w.face, w.lo)?,
            None => self.to_page(face, FacePt::new(0.0, 0.0))?,
        };
        Some(corner.x - self.paper(LEFT_OF_FACES + 2.0))
    }

    /// Where a single-face view's right-hand note column starts at the left, page units: past the shown window's right
    /// edge by the same gap the left column keeps; `None` for the overview.
    pub fn column_left(&self) -> Option<f64> {
        let w = self.shown?;
        Some(self.to_page(w.face, w.hi)?.x + self.paper(LEFT_OF_FACES + 2.0))
    }

    /// How wide a note column is, page units: [`NOTE_ROOM`] less its gaps, or less where the drawing area is narrower
    /// (`left`: the left column, else the right one).
    pub fn column_width(&self, left: bool) -> f64 {
        let full = self.paper(NOTE_ROOM - 6.0);
        let room =
            if left { self.column_right().map(|r| r - self.paper(self.area.0)) } else { self.column_left().map(|l| self.paper(self.area.2) - l) };
        room.map_or(full, |r| full.min(r - self.paper(2.0)).max(0.0))
    }

    /// The shown part of the view, page units (low and high corners): its window, else its faces.
    pub fn shown_rect(&self, enc: &Enclosure) -> Option<(Pt, Pt)> {
        if let Some(w) = self.window {
            return Some((self.to_page(w.face, w.lo)?, self.to_page(w.face, w.hi)?));
        }
        let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
        let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
        for face in [Face::Plate, Face::Door] {
            let Some(s) = enc.face(face) else { continue };
            for p in [FacePt::new(0.0, 0.0), FacePt::new(s.width.0, s.height.0)].iter().filter_map(|p| self.to_page(face, *p)) {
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
    view.faces.shows(Face::Plate) && view.cable_entry == CableEntry::Shown && !doc.cables().is_empty()
}
