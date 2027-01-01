//! The pictures from 3D on a panel layout page: the part views it shows, read, and where each point of one is drawn.
//!
//! # Semantics
//! - A page's drawing holds the bytes of the views it shows, beside those of its images
//!   ([`crate::Project::images_for`]), so the window, a print, an export and an issued revision all draw the same.
//! - A view is read from its bytes once ([`Views::of`]) and kept by its hash, for every project of the process: the same
//!   hash is the same view. What no page asked for longest goes first, once more than [`MOST_KEPT`] bytes of views are kept.
//! - A device's outline from the side is one of the views a page shows only while it shows a depth view ([`Views::from_side`]).
//! - A picture is drawn at its true size, its middle where the device's is, and is never stretched. When ECAD's size of the
//!   device is no longer the one the picture belongs to, or the view is lost, a rectangle stands in for it ([`StandIn`]).
//!
//! This module excludes taking a drawing from 3D (ecad-electrical `panel::from_3d`) and what covers what on the page
//! ([`super::draw`]).

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex};

use ecad_canvas::doc::{Corner, EntityKind, Line, Outline, PictureFiles, Wipeout};
use ecad_canvas::geom::{Circle, PolyVertex, Vec2};
use ecad_electrical::panel::geometry::same_front;
use ecad_electrical::panel::part_view::{PartView, Point, Segment, Shape};
use ecad_electrical::panel::{Footprint, footprint_size, footprints};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Face, QuarterTurn, Size2};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{Document, Enclosure, PageId, PageKind, Pt};

use super::draw::PanelObject;

/// Most bytes of views, as they stand in the file, that stay read while no page being drawn shows them.
pub const MOST_KEPT: usize = 64 * 1024 * 1024;

/// Why a rectangle stands where the panel has a picture from 3D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StandIn {
    /// The picture belongs to another size than the device, plate or door has now.
    OtherSize { fits: Size2, now: Size2 },
    /// The project's file does not hold the view, or holds other bytes for it.
    Lost,
}

/// The views a page shows, read.
#[derive(Debug, Clone, Default)]
pub struct Views(BTreeMap<AssetHash, Arc<PartView>>);

/// The views panel layout page `page` shows: its enclosure's faces' and its devices', from the side too when it shows a depth view. None for any
/// other page.
pub(crate) fn shown(doc: &Document, page: PageId) -> Vec<AssetHash> {
    let Some(PageKind::PanelLayout { enclosure, view, .. }) = doc.pages().get(&page).map(|p| p.kind) else { return Vec::new() };
    let mut out: Vec<AssetHash> = doc.enclosures().get(&enclosure).into_iter().flat_map(Enclosure::views).collect();
    for s in footprints(doc, enclosure).into_iter().filter_map(|f| f.place.in_3d?.shape) {
        out.push(s.picture.view);
        out.extend(s.from_left.filter(|_| view.shows_depth()).map(|p| p.view));
    }
    out
}

/// A view that was read, or `None` for bytes that are no view.
struct Kept {
    view: Option<Arc<PartView>>,
    bytes: usize,
    /// When a page last asked for it.
    asked: u64,
}

#[derive(Default)]
struct Read {
    views: BTreeMap<AssetHash, Kept>,
    /// How many times pages asked.
    asked: u64,
}

impl Read {
    /// Lets go of the views not asked for just now, those longest ago first, while more than `most` bytes are kept.
    fn make_room(&mut self, most: usize) {
        let mut held: usize = self.views.values().map(|k| k.bytes).sum();
        let mut spare: Vec<(u64, usize, AssetHash)> =
            self.views.iter().filter(|(_, k)| k.asked < self.asked).map(|(h, k)| (k.asked, k.bytes, *h)).collect();
        spare.sort_unstable();
        for (_, bytes, hash) in spare {
            if held <= most {
                return;
            }
            self.views.remove(&hash);
            held -= bytes;
        }
    }
}

static READ: LazyLock<Mutex<Read>> = LazyLock::new(Mutex::default);

fn read(bytes: &[u8]) -> Option<Arc<PartView>> {
    PartView::read(std::str::from_utf8(bytes).ok()?).ok().map(Arc::new)
}

impl Views {
    /// The views `page` shows, from their bytes in `files`. One that is not there, or does not read, is lost.
    pub fn of(doc: &Document, page: PageId, files: &PictureFiles) -> Views {
        let named = shown(doc, page);
        if named.is_empty() {
            return Views::default();
        }
        let held = named.iter().filter_map(|h| Some((*h, files.get(&h.0)?)));
        let Ok(mut all) = READ.lock() else {
            return Views(held.filter_map(|(h, bytes)| Some((h, read(bytes)?))).collect());
        };
        all.asked += 1;
        let asked = all.asked;
        let mut out = BTreeMap::new();
        for (hash, bytes) in held {
            let kept = all.views.entry(hash).or_insert_with(|| Kept { view: read(bytes), bytes: bytes.len(), asked });
            kept.asked = asked;
            if let Some(view) = &kept.view {
                out.insert(hash, view.clone());
            }
        }
        all.make_room(MOST_KEPT);
        Views(out)
    }

    /// The view `hash`, unless it is lost.
    pub fn get(&self, hash: &AssetHash) -> Option<&Arc<PartView>> {
        self.0.get(hash)
    }

    fn fitting(&self, hash: &AssetHash, fits: Size2, now: Size2) -> Result<Option<&PartView>, StandIn> {
        if !same_front(&fits, &now) {
            return Err(StandIn::OtherSize { fits, now });
        }
        self.get(hash).map(|v| Some(&**v)).ok_or(StandIn::Lost)
    }

    /// The picture of the device of footprint `f`; `Ok(None)` when 3D gave none.
    ///
    /// # Errors
    /// Why a rectangle stands in for it.
    pub fn of_device(&self, doc: &Document, f: &Footprint) -> Result<Option<&PartView>, StandIn> {
        let Some(s) = f.place.in_3d.as_ref().and_then(|d| d.shape) else { return Ok(None) };
        self.fitting(&s.picture.view, s.picture.fits, footprint_size(doc, f.device).size)
    }

    /// The outline from the cabinet's left of the device of footprint `f`, whose whole depth is `depth`, and whether it is to be mirrored: on the
    /// other side of the door than in 3D the device faces the other way. `None` when its box stands in: 3D gave no outline or one of
    /// another size or turn, or the view is lost.
    pub fn from_side(&self, doc: &Document, f: &Footprint, depth: f64) -> Option<(&PartView, bool)> {
        let in_3d = f.place.in_3d.as_ref().filter(|d| d.turn == f.place.turn)?;
        let picture = in_3d.shape?.from_left?;
        let size = footprint_size(doc, f.device).size;
        let height = if f.place.turn.is_sideways() { size.width } else { size.height };
        let now = Size2 { width: Mm(depth), height };
        let view = self.fitting(&picture.view, picture.fits, now).ok()??;
        Some((view, (in_3d.face == Face::DoorInside) != (f.place.face == Face::DoorInside)))
    }

    /// The outline of `face` of `enc` with its holes; `Ok(None)` when 3D gave none, as for a wall. The door's is as seen from in front,
    /// so its inside is it mirrored ([`Seat::mirrored`]).
    ///
    /// # Errors
    /// Why a rectangle stands in for it.
    pub fn of_face(&self, enc: &Enclosure, face: Face) -> Result<Option<&PartView>, StandIn> {
        let sheet = enc.in_3d.as_ref().and_then(|d| match face {
            Face::Plate => Some(d.plate),
            Face::DoorOutside | Face::DoorInside => d.door,
            _ => None,
        });
        let (Some(sheet), Some(now)) = (sheet, enc.face(face)) else { return Ok(None) };
        self.fitting(&sheet.view, sheet.size, now)
    }
}

/// Each device and face of panel layout page `page` that a rectangle stands in for on its own face, and why. Empty for any other page.
pub fn stand_ins(doc: &Document, page: PageId, views: &Views) -> Vec<(PanelObject, StandIn)> {
    let Some(PageKind::PanelLayout { enclosure, .. }) = doc.pages().get(&page).map(|p| p.kind) else { return Vec::new() };
    let Some(enc) = doc.enclosures().get(&enclosure) else { return Vec::new() };
    let faces = [Face::Plate, Face::DoorOutside].into_iter().filter_map(|f| Some((PanelObject::Face(enclosure, f), views.of_face(enc, f).err()?)));
    let devices = footprints(doc, enclosure).into_iter().filter_map(|f| Some((PanelObject::Footprint(f.rep), views.of_device(doc, &f).err()?)));
    faces.chain(devices).collect()
}

/// A view where it stands on the page.
#[derive(Clone, Copy)]
pub(super) struct Seat<'a> {
    pub(super) view: &'a PartView,
    /// The middle of the view's box on the page.
    pub(super) at: Pt,
    pub(super) turn: QuarterTurn,
    /// Seen from behind: left and right change places.
    pub(super) mirrored: bool,
    /// Page units for a hundredth of a millimetre of the view.
    pub(super) unit: f64,
}

impl Seat<'_> {
    fn point(&self, p: Point) -> Vec2 {
        let [w, h] = self.view.size().map(f64::from);
        let (x, y) = ((f64::from(p.x) - w / 2.0) * self.unit, (f64::from(p.y) - h / 2.0) * self.unit);
        let (x, y) = match self.turn {
            QuarterTurn::R0 => (x, y),
            QuarterTurn::R90 => (-y, x),
            QuarterTurn::R180 => (-x, -y),
            QuarterTurn::R270 => (y, -x),
        };
        Vec2::new(self.at.x + if self.mirrored { -x } else { x }, self.at.y + y)
    }

    /// The corners of the path `segments`, each with how the way to the next bends, and where the path ends.
    fn corners<'s>(&self, segments: impl Iterator<Item = Segment> + 's) -> (Vec<Corner>, Option<Vec2>) {
        let mut end = None;
        let corners = segments
            .map(|s| {
                let (Segment::Line { from, to } | Segment::Arc { from, to, .. }) = s;
                end = Some(self.point(to));
                Corner { p: self.point(from), bulge: if self.mirrored { -s.bulge() } else { s.bulge() } }
            })
            .collect();
        (corners, end)
    }

    fn circle(&self, centre: Point, radius: i32) -> Circle {
        Circle::new(self.point(centre), f64::from(radius) * self.unit)
    }

    fn outline(&self, shape: Shape<'_>) -> Outline {
        match shape {
            Shape::Circle { centre, radius } => Outline::Circle(self.circle(centre, radius)),
            Shape::Path { segments, .. } => Outline::Path(self.corners(segments).0),
        }
    }

    /// What it covers: a blank area without its line for each piece of the outline.
    pub(super) fn areas(&self) -> impl Iterator<Item = Wipeout> {
        self.view.outline().map(|p| Wipeout { boundary: self.outline(p.outer()), holes: p.holes().map(|h| self.outline(h)).collect(), line: false })
    }

    /// The lines seen on it.
    pub(super) fn lines(&self) -> impl Iterator<Item = EntityKind> {
        self.view.lines().map(|shape| {
            let Shape::Path { segments, closed } = shape else { return self.outline(shape).line() };
            let (corners, end) = self.corners(segments);
            if let ([only], Some(end)) = (corners.as_slice(), end)
                && only.bulge == 0.0
            {
                return EntityKind::Line(Line { a: only.p.to3(0.0), b: end.to3(0.0) });
            }
            let ends = end.filter(|_| !closed).map(|p| Corner { p, bulge: 0.0 });
            let vertices = corners.into_iter().chain(ends).map(|c| PolyVertex::with_bulge(c.p, c.bulge)).collect();
            EntityKind::LwPolyline(ecad_canvas::doc::LwPolyline { vertices, closed, const_width: 0.0, fill: None })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_asked_for_longest_ago_go_first_and_the_ones_on_the_page_stay() {
        let kept = |asked| Kept { view: None, bytes: 10, asked };
        let hash = |n| AssetHash([n; 32]);
        let mut r = Read { views: [(hash(1), kept(2)), (hash(2), kept(1)), (hash(3), kept(3)), (hash(4), kept(3))].into(), asked: 3 };
        r.make_room(30);
        assert_eq!(r.views.keys().copied().collect::<Vec<_>>(), [hash(1), hash(3), hash(4)]);
        r.make_room(0);
        assert_eq!(r.views.keys().copied().collect::<Vec<_>>(), [hash(3), hash(4)], "those the page shows stay however large");
    }
}
