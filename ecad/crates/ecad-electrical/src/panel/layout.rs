//! Where an enclosure's faces sit on its panel layout page: the plate at the left and the door at the
//! right, a fixed gap of paper apart, both at the page's scale, centred in the frame's drawing area
//! (above the title block's keep-out) with the room their overall dimensions and captions take below and left of
//! them, so those stay in the drawing area too. With no door the plate is centred alone.
//!
//! Face millimetres become page positions through [`FaceLayout::to_page`]; nothing stored moves when the
//! scale changes.

use ecad_model::Pt;
use ecad_model::document::sheet::{keep_out, margins_of, sheet_of, unit_scale};
use ecad_model::objects::panel::{Face, FacePt, Scale, Size2};
use ecad_model::{Document, Enclosure, PageId, PageKind, Word};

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
    /// Paper millimetres to drawing units (1, or 1/25.4 in an inch project).
    unit: f64,
}

/// The drawing area of `page`, paper millimetres: (left, bottom, right, top).
fn area(doc: &Document, page: PageId) -> (f64, f64, f64, f64) {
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

/// The faces of enclosure `enc` on panel layout page `page`; `None` when `page` is not one.
pub fn layout(doc: &Document, page: PageId, enc: &Enclosure) -> Option<FaceLayout> {
    let PageKind::PanelLayout { scale, .. } = doc.pages().get(&page)?.kind else { return None };
    let a = area(doc, page);
    let (w, h) = extent(enc, scale);
    // The block of faces, dimensions and captions is centred; the faces sit at its top right.
    let x0 = (a.0 + a.2 - w) / 2.0 + LEFT_OF_FACES;
    let mid_y = (a.1 + a.3) / 2.0 + BELOW_FACES / 2.0;
    let n = scale.n();
    let plate = (x0, mid_y - enc.plate.height.0 / n / 2.0);
    let door = enc.door.map(|d| (x0 + enc.plate.width.0 / n + FACE_GAP, mid_y - d.height.0 / n / 2.0));
    let unit = unit_scale(doc.settings().length_unit);
    Some(FaceLayout { scale, plate, door, fits: fits_in(a, (w, h)), unit })
}

/// Whether both faces of `enc` fit `page`'s drawing area at `scale`.
pub fn fits_at(doc: &Document, page: PageId, enc: &Enclosure, scale: Scale) -> bool {
    fits_in(area(doc, page), extent(enc, scale))
}

/// The first scale of the list, from 1:1, at which both faces fit `page`'s drawing area.
pub fn scale_that_fits(doc: &Document, page: PageId, enc: &Enclosure) -> Option<Scale> {
    let a = area(doc, page);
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

    /// The page position of point `p` on `face`; `None` for a door the enclosure lacks.
    pub fn to_page(&self, face: Face, p: FacePt) -> Option<Pt> {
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
        if let Some(p) = on(self.plate, enc.plate) {
            return Some((Face::Plate, p));
        }
        match (self.door, enc.door) {
            (Some(o), Some(s)) => on(o, s).map(|p| (Face::Door, p)),
            _ => None,
        }
    }
}
