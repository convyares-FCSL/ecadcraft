//! Face geometry: the rectangle a rail, trunking run, cut-out or footprint covers on its face, in face
//! millimetres from the face's bottom-left corner, and the named points of a rectangle that dimensions
//! anchor to.
//!
//! Rails and trunking are axis-aligned runs: `from` is the run's left or bottom end on its centre line, and
//! the run covers its width across the axis. A footprint's rectangle is centred on its placement, its
//! width and height swapped when it is turned a quarter turn sideways.

use ecad_model::Pt;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Axis, Enclosure, Face, FacePt, ItemPoint, PanelItem, PanelItemKind, PanelPlacement, QuarterTurn, Size2};

/// An axis-aligned rectangle on a face, in face millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

/// How far two rectangles may reach into each other and still stand side by side, in millimetres. A size typed from a datasheet and the
/// maker's model differ by some tenths (a breaker of 18 mm is 17.7 in 3D), so devices butted in 3D reach into each other by ECAD's sizes. An
/// update from 3D takes such differences for the same, in each device's size and in its place.
pub const BUTTED_MM: f64 = 1.0;
/// How far apart two lengths may be and still be the same place or size, millimetres: what rounding in a file or a 3D
/// program moves, and less than anyone sets on a panel.
pub const SAME_MM: f64 = 0.5;
/// How far apart two ends of a cut path may be and still be one point.
const JOINED: f64 = 1e-9;

/// Whether two lengths are the same to within [`SAME_MM`], as those of 3D and of ECAD are compared.
pub(crate) fn same(a: Mm, b: Mm) -> bool {
    (a.0 - b.0).abs() <= SAME_MM
}

/// Whether two widths and heights are the same to an update from 3D, and so to a picture that belongs to one of them.
pub fn same_front(a: &Size2, b: &Size2) -> bool {
    same(a.width, b.width) && same(a.height, b.height)
}

impl Rect {
    /// The rectangle of size `size` centred on `at`.
    pub fn centred(at: FacePt, size: Size2) -> Rect {
        let (hw, hh) = (size.width.0 / 2.0, size.height.0 / 2.0);
        Rect { x0: at.x.0 - hw, y0: at.y.0 - hh, x1: at.x.0 + hw, y1: at.y.0 + hh }
    }

    pub fn width(&self) -> f64 {
        self.x1 - self.x0
    }

    pub fn height(&self) -> f64 {
        self.y1 - self.y0
    }

    /// Whether `p` is on it, or no more than `near` outside its edge.
    pub fn holds(&self, p: FacePt, near: f64) -> bool {
        p.x.0 > self.x0 - near && p.x.0 < self.x1 + near && p.y.0 > self.y0 - near && p.y.0 < self.y1 + near
    }

    /// It `by` further on its face.
    pub fn shifted(&self, by: [f64; 2]) -> Rect {
        Rect { x0: self.x0 + by[0], y0: self.y0 + by[1], x1: self.x1 + by[0], y1: self.y1 + by[1] }
    }

    pub fn centre(&self) -> FacePt {
        FacePt::new((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0)
    }

    /// Whether the two reach into each other by more than [`BUTTED_MM`], both across and up.
    pub fn overlaps(&self, o: &Rect) -> bool {
        let (across, up) = (self.x1.min(o.x1) - self.x0.max(o.x0), self.y1.min(o.y1) - self.y0.max(o.y0));
        across > BUTTED_MM && up > BUTTED_MM
    }

    /// How far it reaches past a face of size `face` (0 when wholly inside), in millimetres: the largest
    /// distance any of its edges is past the face's.
    pub fn past(&self, face: Size2) -> f64 {
        [-self.x0, -self.y0, self.x1 - face.width.0, self.y1 - face.height.0].into_iter().fold(0.0, f64::max)
    }

    /// The gap between the two (0 when they touch or overlap): the larger of the gaps along each axis.
    pub fn gap(&self, o: &Rect) -> f64 {
        let dx = (o.x0 - self.x1).max(self.x0 - o.x1).max(0.0);
        let dy = (o.y0 - self.y1).max(self.y0 - o.y1).max(0.0);
        dx.max(dy)
    }

    /// Its extent along `axis`, as (start, end).
    pub fn along(&self, axis: Axis) -> (f64, f64) {
        match axis {
            Axis::Horizontal => (self.x0, self.x1),
            Axis::Vertical => (self.y0, self.y1),
        }
    }

    /// A named point of it; `Start` and `End` are its left and right edges' midpoints (a run's ends are
    /// [`item_point`]'s).
    pub fn point(&self, p: ItemPoint) -> FacePt {
        let (xm, ym) = ((self.x0 + self.x1) / 2.0, (self.y0 + self.y1) / 2.0);
        let (x, y) = match p {
            ItemPoint::Start | ItemPoint::Left => (self.x0, ym),
            ItemPoint::End | ItemPoint::Right => (self.x1, ym),
            ItemPoint::Centre => (xm, ym),
            ItemPoint::Bottom => (xm, self.y0),
            ItemPoint::Top => (xm, self.y1),
            ItemPoint::BottomLeft => (self.x0, self.y0),
            ItemPoint::BottomRight => (self.x1, self.y0),
            ItemPoint::TopLeft => (self.x0, self.y1),
            ItemPoint::TopRight => (self.x1, self.y1),
        };
        FacePt::new(x, y)
    }
}

/// The rectangle of a run of `length` from `from` along `axis`, `across` wide.
fn run(from: FacePt, length: f64, axis: Axis, across: f64) -> Rect {
    let h = across / 2.0;
    match axis {
        Axis::Horizontal => Rect { x0: from.x.0, y0: from.y.0 - h, x1: from.x.0 + length, y1: from.y.0 + h },
        Axis::Vertical => Rect { x0: from.x.0 - h, y0: from.y.0, x1: from.x.0 + h, y1: from.y.0 + length },
    }
}

/// The rectangle a panel item covers on its face; `None` for a dimension, which covers nothing, and a busbar, which
/// lies where its devices are.
pub fn item_rect(kind: &PanelItemKind) -> Option<Rect> {
    match kind {
        PanelItemKind::Rail { from, length, axis, profile, .. } => Some(run(*from, length.0, *axis, profile.width().0)),
        PanelItemKind::Trunking { from, length, axis, width, .. } => Some(run(*from, length.0, *axis, width.0)),
        PanelItemKind::CutOut { at, shape, .. } => Some(Rect::centred(*at, shape.extent())),
        PanelItemKind::FittedPlate { at, size, .. } => Some(Rect::centred(*at, *size)),
        // A busbar lies along its devices: [`crate::panel::busbar_span`] reads it from them.
        PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    }
}

/// The rectangle a footprint of front size `size` covers at `place`.
pub fn footprint_rect(size: Size2, place: &PanelPlacement) -> Rect {
    let size = if place.turn.is_sideways() { Size2::new(size.height.0, size.width.0) } else { size };
    Rect::centred(place.at, size)
}

/// The point `x` from the left and `y` from the bottom of a device of front size `size`, as the device reads, where it stands at
/// `place`: the front turns with it.
pub fn on_device(size: Size2, place: &PanelPlacement, x: f64, y: f64) -> FacePt {
    let (dx, dy) = (x - size.width.0 / 2.0, y - size.height.0 / 2.0);
    let (dx, dy) = match place.turn {
        QuarterTurn::R0 => (dx, dy),
        QuarterTurn::R90 => (-dy, dx),
        QuarterTurn::R180 => (-dx, -dy),
        QuarterTurn::R270 => (dy, -dx),
    };
    FacePt::new(place.at.x.0 + dx, place.at.y.0 + dy)
}

/// The rectangle that part `r` of a device's front covers, as [`on_device`] has its corners.
pub fn rect_on_device(size: Size2, place: &PanelPlacement, r: &Rect) -> Rect {
    let (a, b) = (on_device(size, place, r.x0, r.y0), on_device(size, place, r.x1, r.y1));
    Rect { x0: a.x.0.min(b.x.0), y0: a.y.0.min(b.y.0), x1: a.x.0.max(b.x.0), y1: a.y.0.max(b.y.0) }
}

/// A named point of a panel item: a run's `Start` and `End` are the ends of its centre line, every other
/// point is its rectangle's. `None` for a dimension.
pub fn item_point(kind: &PanelItemKind, p: ItemPoint) -> Option<FacePt> {
    let ends = |from: FacePt, length: f64, axis: Axis| match (p, axis) {
        (ItemPoint::Start, _) => Some(from),
        (ItemPoint::End, Axis::Horizontal) => Some(FacePt::new(from.x.0 + length, from.y.0)),
        (ItemPoint::End, Axis::Vertical) => Some(FacePt::new(from.x.0, from.y.0 + length)),
        _ => None,
    };
    let end = match kind {
        PanelItemKind::Rail { from, length, axis, .. } | PanelItemKind::Trunking { from, length, axis, .. } => ends(*from, length.0, *axis),
        PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    };
    end.or_else(|| item_rect(kind).map(|r| r.point(p)))
}

/// The pieces of the path `points` inside the rectangle, each whole.
pub fn paths_inside(points: &[Pt], lo: Pt, hi: Pt) -> Vec<Vec<Pt>> {
    let mut out: Vec<Vec<Pt>> = Vec::new();
    for w in points.windows(2) {
        let [a, b] = w else { continue };
        let Some((a, b)) = segment_inside(*a, *b, lo, hi) else { continue };
        match out.last_mut().filter(|path| path.last().is_some_and(|end| end.dist(a) <= JOINED)) {
            Some(path) => path.push(b),
            None => out.push(vec![a, b]),
        }
    }
    out
}

/// Where fitted plate `it` is on the views: on its own face, and mirrored on the other side of it.
pub fn plate_views(enc: &Enclosure, it: &PanelItem) -> Vec<(Face, Rect)> {
    let PanelItemKind::FittedPlate { at, size, .. } = &it.kind else { return Vec::new() };
    let behind = it.face.other_side().zip(enc.face(it.face)).map(|(other, s)| (other, Rect::centred(it.face.mirrored(*at, s), *size)));
    std::iter::once((it.face, Rect::centred(*at, *size))).chain(behind).collect()
}

/// The part of the line from `a` to `b` inside the rectangle (Liang–Barsky).
fn segment_inside(a: Pt, b: Pt, lo: Pt, hi: Pt) -> Option<(Pt, Pt)> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (p, q) in [(-dx, a.x - lo.x), (dx, hi.x - a.x), (-dy, a.y - lo.y), (dy, hi.y - a.y)] {
        if p.abs() < 1e-12 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let t = q / p;
        if p < 0.0 {
            t0 = t0.max(t);
        } else {
            t1 = t1.min(t);
        }
        if t0 > t1 {
            return None;
        }
    }
    Some((Pt::new(a.x + t0 * dx, a.y + t0 * dy), Pt::new(a.x + t1 * dx, a.y + t1 * dy)))
}

/// An upright box on the page: its lower left and upper right corners.
pub type Box2 = (Pt, Pt);

/// The box round `points`.
pub fn around(points: &[Pt]) -> Box2 {
    points.iter().fold((Pt::new(f64::INFINITY, f64::INFINITY), Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY)), |(lo, hi), p| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    })
}
