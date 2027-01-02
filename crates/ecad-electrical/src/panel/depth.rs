//! The cabinet in depth: what stands on each face as a box in the cabinet, which of them meet with the door shut, and the smallest gap
//! between the plate's side and the door's. All of it is worked out from sizes and places, so a panel with no 3D has the same answer
//! as one with it; a picture from 3D changes how a device looks in a depth view, never what is said here.
//!
//! # Semantics
//! - The cabinet's own directions are x from its left and y from its bottom, seen from the front, and z from its back to its shut
//!   door. The plate and the door are centred on its front ([`Cabinet`]); the plate's front is **Plate to door** behind the door.
//! - A device is a box: its footprint by its depth, from the front of the rail it is on or from its face. One with a shape is a box for
//!   each part of it ([`crate::panel::shape::boxes`]), and is still one thing: it meets another once, by the most any part does. One in a
//!   door or a wall reaches **Depth behind** the other way too. A rail, a trunking run and a busbar on its devices, from the front of its rail, are boxes;
//!   a cut-out, a fitted plate and a dimension are not.
//! - A blank gives no result: with no plate to door nothing on the plate has a place in the cabinet, and a device with no depth, or
//!   one in a door or wall with no depth behind, has no box ([`Solid::box_in`]). It is named as not checked, never as clear.
//! - Two boxes on different faces that reach into each other by more than [`BUTTED_MM`] every way meet, and so does a box on the
//!   plate that reaches so far through the shut door ([`clashes`]). By how much is the shortest way they would have to move apart.
//! - Each box is compared only with those near it on the other face, found by place, so a panel with twice the devices takes about
//!   twice the time.
//!
//! This module excludes how a depth view is drawn (the engine's `panel::depth`).

use std::collections::BTreeMap;

use ecad_model::geometry::units::{Mm, number_text};
use ecad_model::objects::panel::{DepthFrom, Enclosure, Face, Mounting, PanelItemKind};
use ecad_model::{DeviceId, Document, EnclosureId, PanelItemId, Pt, RepresentationId};

use crate::checks::{Fill, Sentence};
use crate::devices::tags::tag_words;
use crate::panel::geometry::{BUTTED_MM, Rect, item_rect, rect_on_device};
use crate::panel::shape::{Step, boxes};
use crate::panel::{Footprint, footprint_area, footprints};
use crate::wires::label_grid::Grid;

/// What a box in the cabinet is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thing {
    Device(DeviceId, RepresentationId),
    /// A rail or a trunking run.
    Run(PanelItemId),
    /// A busbar laid across devices.
    Busbar(DeviceId, PanelItemId),
}

/// A box in the cabinet: from and to along x, y and z, millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box3(pub [(f64, f64); 3]);

impl Box3 {
    pub fn x(&self) -> (f64, f64) {
        self.0[0]
    }

    pub fn y(&self) -> (f64, f64) {
        self.0[1]
    }

    pub fn z(&self) -> (f64, f64) {
        self.0[2]
    }

    /// How far the two reach into each other the way they do least, millimetres; less than 0 when they stand apart.
    fn into(&self, o: &Box3) -> f64 {
        #[cfg(feature = "test-counts")]
        crate::dev::count_box();
        self.0.iter().zip(o.0).map(|(a, b)| a.1.min(b.1) - a.0.max(b.0)).fold(f64::INFINITY, f64::min)
    }

    /// Whether they are one before the other, seen from the front.
    fn faces(&self, o: &Box3) -> bool {
        let over = |a: (f64, f64), b: (f64, f64)| a.1.min(b.1) - a.0.max(b.0) > BUTTED_MM;
        over(self.x(), o.x()) && over(self.y(), o.y())
    }
}

/// One direction of a face in the cabinet: along which of its axes, forwards or backwards, and where the face's 0 is on it.
#[derive(Debug, Clone, Copy)]
struct Way {
    axis: usize,
    back: bool,
    zero: f64,
}

impl Way {
    fn to(axis: usize, zero: f64) -> Way {
        Way { axis, back: false, zero }
    }

    fn from(axis: usize, zero: f64) -> Way {
        Way { axis, back: true, zero }
    }

    fn put(self, (a, b): (f64, f64), into: &mut [(f64, f64); 3]) {
        let span = if self.back { (self.zero - b, self.zero - a) } else { (self.zero + a, self.zero + b) };
        if let Some(at) = into.get_mut(self.axis) {
            *at = span;
        }
    }

    fn read(self, b: &Box3) -> (f64, f64) {
        let (lo, hi) = b.0.get(self.axis).copied().unwrap_or_default();
        if self.back { (self.zero - hi, self.zero - lo) } else { (lo - self.zero, hi - self.zero) }
    }
}

/// Where a face is: across it, up it, and out of it towards whoever looks at it.
#[derive(Debug, Clone, Copy)]
struct Plane {
    across: Way,
    up: Way,
    out: Way,
}

/// An enclosure as a space to stand things in.
#[derive(Debug, Clone, Copy)]
pub struct Cabinet<'a> {
    enc: &'a Enclosure,
    /// How far the front of the plate is from the back of the cabinet; `None` while nobody typed its room.
    plate: Option<f64>,
}

const X: usize = 0;
const Y: usize = 1;
const Z: usize = 2;

impl<'a> Cabinet<'a> {
    pub fn new(enc: &'a Enclosure) -> Cabinet<'a> {
        Cabinet { enc, plate: enc.room.map(|r| enc.size.depth.0 - r.0) }
    }

    /// It with the front of its plate `at` from its back, to draw one whose room nobody typed.
    #[must_use]
    pub fn with_plate(self, at: f64) -> Cabinet<'a> {
        Cabinet { plate: Some(at), ..self }
    }

    /// How far the front of the plate is from the back.
    pub fn plate(&self) -> Option<f64> {
        self.plate
    }

    /// `None` for a plate with no known place and a door the enclosure lacks.
    fn plane(&self, face: Face) -> Option<Plane> {
        let (w, h, d) = (self.enc.size.width.0, self.enc.size.height.0, self.enc.size.depth.0);
        let size = self.enc.face(face)?;
        let (left, low) = ((w - size.width.0) / 2.0, (h - size.height.0) / 2.0);
        let up = Way::to(Y, 0.0);
        Some(match face {
            Face::Plate => Plane { across: Way::to(X, left), up: Way::to(Y, low), out: Way::to(Z, self.plate?) },
            Face::DoorOutside => Plane { across: Way::to(X, left), up: Way::to(Y, low), out: Way::to(Z, d) },
            Face::DoorInside => Plane { across: Way::from(X, w - left), up: Way::to(Y, low), out: Way::from(Z, d) },
            Face::LeftOutside => Plane { across: Way::to(Z, 0.0), up, out: Way::from(X, 0.0) },
            Face::LeftInside => Plane { across: Way::from(Z, d), up, out: Way::to(X, 0.0) },
            Face::RightOutside => Plane { across: Way::from(Z, d), up, out: Way::to(X, w) },
            Face::RightInside => Plane { across: Way::to(Z, 0.0), up, out: Way::from(X, w) },
            // Drawn above the door, the front edge down, and above the plate, the back edge down.
            Face::TopOutside => Plane { across: Way::to(X, 0.0), up: Way::from(Z, d), out: Way::to(Y, h) },
            Face::TopInside => Plane { across: Way::to(X, 0.0), up: Way::to(Z, 0.0), out: Way::from(Y, h) },
            Face::BottomOutside => Plane { across: Way::to(X, 0.0), up: Way::to(Z, 0.0), out: Way::from(Y, 0.0) },
            Face::BottomInside => Plane { across: Way::to(X, 0.0), up: Way::from(Z, d), out: Way::to(Y, 0.0) },
            Face::BackOutside => Plane { across: Way::from(X, w), up, out: Way::from(Z, 0.0) },
        })
    }

    /// The box over `area` of `face`, `out` from and to, less than 0 behind it.
    pub fn boxed(&self, face: Face, area: &Rect, out: (f64, f64)) -> Option<Box3> {
        let p = self.plane(face)?;
        let mut b = [(0.0, 0.0); 3];
        p.across.put((area.x0, area.x1), &mut b);
        p.up.put((area.y0, area.y1), &mut b);
        p.out.put(out, &mut b);
        Some(Box3(b))
    }

    /// The whole of `face`, with no thickness.
    pub fn sheet(&self, face: Face) -> Option<Box3> {
        let s = self.enc.face(face)?;
        self.boxed(face, &Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 }, (0.0, 0.0))
    }
}

/// Something that stands on a face, or a part of it, and how far it reaches out of it. The parts of one thing are next to each other.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Solid {
    pub of: Thing,
    pub face: Face,
    /// What it covers of its face.
    pub area: Rect,
    /// Where it starts: at the front of its rail, else at its face.
    pub from: f64,
    /// Its depth in front of there; `None` for a blank.
    pub depth: Option<f64>,
    /// How far it goes through its face; `None` for a blank, on a device in a door or a wall.
    pub behind: Option<f64>,
}

impl Solid {
    /// From where to where it reaches out of its face; `None` while a depth of it is blank.
    pub fn reach(&self) -> Option<(f64, f64)> {
        let behind = self.behind?;
        Some((if behind > 0.0 { -behind } else { self.from }, self.from + self.depth?))
    }

    /// Its whole depth, in front of its face and behind it; `None` while one of them is blank.
    pub fn whole(&self) -> Option<f64> {
        Some(self.depth? + self.behind?)
    }

    /// Its box in `cabinet`; `None` while that is not known.
    pub fn box_in(&self, cabinet: &Cabinet<'_>) -> Option<Box3> {
        cabinet.boxed(self.face, &self.area, self.reach()?)
    }
}

/// Whether device `d` goes through `face` when it stands there: one in a door or a wall, not on a rail there nor screwed on. Only a mounting
/// said of the device itself counts: what its symbol says is how such a device is usually mounted, and this one was put at `face`.
pub fn goes_through(doc: &Document, d: DeviceId, face: Face, on_rail: bool) -> bool {
    let own = doc.devices().get(&d).and_then(|x| x.datasheet.mounting);
    face != Face::Plate && !on_rail && !matches!(own, Some(Mounting::Rail | Mounting::Plate))
}

/// How far the front of rail `rail` is from its face.
fn rail_front(doc: &Document, rail: PanelItemId) -> Option<f64> {
    match doc.panel_items().get(&rail)?.kind {
        PanelItemKind::Rail { profile, .. } => Some(profile.height().0),
        _ => None,
    }
}

fn busbar(doc: &Document, id: PanelItemId, it: &ecad_model::PanelItem) -> Option<Solid> {
    let PanelItemKind::Busbar { device, rail, .. } = &it.kind else { return None };
    Some(Solid {
        of: Thing::Busbar(*device, id),
        face: it.face,
        area: crate::panel::busbar_span(doc, it)?.bar,
        from: rail_front(doc, *rail)?,
        depth: doc.sheet_of(*device)?.size.and_then(|s| s.depth).map(|d| d.0),
        behind: Some(0.0),
    })
}

fn device(doc: &Document, f: &Footprint) -> Vec<Solid> {
    let Some(sheet) = doc.sheet_of(f.device) else { return Vec::new() };
    let rail = f.place.rail.and_then(|r| rail_front(doc, r));
    let through = goes_through(doc, f.device, f.place.face, rail.is_some());
    let whole = Solid {
        of: Thing::Device(f.device, f.rep),
        face: f.place.face,
        area: footprint_area(doc, f),
        from: rail.unwrap_or(0.0),
        depth: sheet.size.and_then(|s| s.depth).map(|d| d.0),
        behind: if through { sheet.behind.map(|b| b.0) } else { Some(0.0) },
    };
    let Some((size, shape)) = sheet.size.zip(sheet.shape.as_ref()) else { return vec![whole] };
    let part = |s: Step| Solid { area: rect_on_device(size.front(), crate::panel::stands(doc, f), &s.area), depth: s.depth, ..whole };
    boxes(&size, Some(shape)).into_iter().map(part).collect()
}

/// Every device, busbar, rail and trunking run on enclosure `e`.
pub fn solids(doc: &Document, e: EnclosureId) -> Vec<Solid> {
    let runs = doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).filter_map(|(id, it)| {
        let depth = match &it.kind {
            PanelItemKind::Rail { profile, .. } => profile.height(),
            PanelItemKind::Trunking { depth, .. } => *depth,
            PanelItemKind::Busbar { .. } => return busbar(doc, *id, it),
            _ => return None,
        };
        let Mm(depth) = depth;
        Some(Solid { of: Thing::Run(*id), face: it.face, area: item_rect(&it.kind)?, from: 0.0, depth: Some(depth), behind: Some(0.0) })
    });
    runs.chain(footprints(doc, e).iter().flat_map(|f| device(doc, f))).collect()
}

/// What a thing on the plate meets, or is nearest to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Other {
    /// One of the solids, by its place in the list.
    Solid(usize),
    /// The shut door itself.
    Door,
    /// The mounting plate itself.
    Plate,
}

impl Other {
    fn solid(self) -> Option<usize> {
        match self {
            Other::Solid(i) => Some(i),
            Other::Door | Other::Plate => None,
        }
    }
}

/// Two things that would be in one place with the door shut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clash {
    /// One of the solids, by its place in the list.
    pub a: usize,
    pub b: Other,
    /// By how much, millimetres.
    pub by: f64,
}

/// The place of `b` in a grid of boxes, in whole centimetres and more: a cabinet is far larger than a page, for which the grid is made.
fn cell(b: &Rect) -> (Pt, Pt) {
    const SHRINK: f64 = 5.0;
    (Pt::new(b.x0 / SHRINK, b.y0 / SHRINK), Pt::new(b.x1 / SHRINK, b.y1 / SHRINK))
}

/// The boxes on one face, by where they stand on it, and how far they reach out of it and behind it.
struct OnFace {
    plane: Plane,
    at: Grid<(usize, Box3)>,
    boxes: Vec<(usize, Box3)>,
    reach: (f64, f64),
}

impl OnFace {
    /// The boxes that may meet `b`.
    fn near(&self, b: &Box3) -> Vec<&(usize, Box3)> {
        let out = self.plane.out.read(b);
        if out.1 <= self.reach.0 || out.0 >= self.reach.1 {
            return Vec::new();
        }
        self.at.near(&cell(&self.area(b)))
    }

    fn area(&self, b: &Box3) -> Rect {
        let ((x0, x1), (y0, y1)) = (self.plane.across.read(b), self.plane.up.read(b));
        Rect { x0, y0, x1, y1 }
    }
}

fn by_face(cabinet: &Cabinet<'_>, solids: &[Solid]) -> BTreeMap<Face, OnFace> {
    let mut faces: BTreeMap<Face, OnFace> = BTreeMap::new();
    for (i, s) in solids.iter().enumerate() {
        let (Some(b), Some(reach), Some(plane)) = (s.box_in(cabinet), s.reach(), cabinet.plane(s.face)) else { continue };
        let on = faces.entry(s.face).or_insert_with(|| OnFace {
            plane,
            at: Grid::default(),
            boxes: Vec::new(),
            reach: (f64::INFINITY, f64::NEG_INFINITY),
        });
        on.reach = (on.reach.0.min(reach.0), on.reach.1.max(reach.1));
        on.at.insert(cell(&s.area), (i, b));
        on.boxes.push((i, b));
    }
    faces
}

/// The place of a face in a sentence about two: what is on the door comes second.
fn rank(face: Face) -> (u8, Face) {
    let rank = match face {
        Face::Plate => 0,
        Face::DoorInside => 2,
        Face::DoorOutside => 3,
        _ => 1,
    };
    (rank, face)
}

/// `found` with each two things in it once, by the most their parts meet.
fn once(found: Vec<Clash>, solids: &[Solid]) -> Vec<Clash> {
    let thing = |i: usize| solids.get(i).map(|s| (s.of, s.face));
    let mut at: BTreeMap<_, usize> = BTreeMap::new();
    let mut out: Vec<Clash> = Vec::new();
    for c in found {
        let n = *at.entry((thing(c.a), c.b.solid().map(thing))).or_insert(out.len());
        match out.get_mut(n) {
            Some(had) if had.by < c.by => *had = c,
            Some(_) => {}
            None => out.push(c),
        }
    }
    out
}

/// Those of `solids`, all that stands on `enc`, that meet with its door shut.
pub fn clashes(enc: &Enclosure, solids: &[Solid]) -> Vec<Clash> {
    let cabinet = Cabinet::new(enc);
    let mut faces: Vec<(Face, OnFace)> = by_face(&cabinet, solids).into_iter().collect();
    faces.sort_by_key(|(f, _)| rank(*f));
    let mut out = Vec::new();
    for (n, (face, one)) in faces.iter().enumerate() {
        for (a, box_a) in &one.boxes {
            if *face == Face::Plate
                && let Some(door) = cabinet.sheet(Face::DoorOutside).filter(|d| d.faces(box_a))
                && box_a.z().1 - door.z().0 > BUTTED_MM
            {
                out.push(Clash { a: *a, b: Other::Door, by: box_a.z().1 - door.z().0 });
            }
            for (_, other) in faces.iter().skip(n + 1) {
                for (b, box_b) in other.near(box_a) {
                    let by = box_a.into(box_b);
                    if by > BUTTED_MM {
                        out.push(Clash { a: *a, b: Other::Solid(*b), by });
                    }
                }
            }
        }
    }
    once(out, solids)
}

/// The smallest gap between what is on the plate's side and what is on the door's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    /// Millimetres; less than 0 when the two meet.
    pub mm: f64,
    /// One of the solids, by its place in the list.
    pub a: usize,
    pub to: Other,
}

/// The smallest gap in `enc` with its door shut, among those of `solids` whose place is known: from something on the plate to what the
/// door has there or to the door itself, or from what the door has to the plate. `None` with nothing to measure from.
pub fn smallest_gap(enc: &Enclosure, solids: &[Solid]) -> Option<Gap> {
    let cabinet = Cabinet::new(enc);
    let (plate, door) = (cabinet.sheet(Face::Plate)?, cabinet.sheet(Face::DoorOutside)?);
    let shut = door.z().0;
    let faces = by_face(&cabinet, solids);
    let boxes = |f: Face| faces.get(&f).map(|on| on.boxes.as_slice()).unwrap_or_default();
    let mut behind_door: Grid<(usize, Box3)> = Grid::default();
    let front = |b: &Box3| cell(&Rect { x0: b.x().0, y0: b.y().0, x1: b.x().1, y1: b.y().1 });
    let mut all: Vec<Gap> = Vec::new();
    // What does not reach inside the door leaves the door itself as the nearest thing.
    for (i, b) in boxes(Face::DoorInside).iter().chain(boxes(Face::DoorOutside)).filter(|(_, b)| b.z().0 < shut) {
        behind_door.insert(front(b), (*i, *b));
        if b.faces(&plate) {
            all.push(Gap { mm: b.z().0 - plate.z().1, a: *i, to: Other::Plate });
        }
    }
    for (a, b) in boxes(Face::Plate) {
        if b.faces(&door) {
            all.push(Gap { mm: shut - b.z().1, a: *a, to: Other::Door });
        }
        let near = behind_door.near(&front(b)).into_iter().filter(|(_, d)| d.faces(b));
        all.extend(near.map(|(i, d)| Gap { mm: d.z().0 - b.z().1, a: *a, to: Other::Solid(*i) }));
    }
    all.into_iter().min_by(|a, b| a.mm.total_cmp(&b.mm))
}

/// What a depth view of enclosure `e` has to show and to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Depth {
    /// What stands on the plate and on both sides of the door.
    pub solids: Vec<Solid>,
    /// Those of them that meet, or that reach through the door.
    pub clashes: Vec<Clash>,
    pub gap: Option<Gap>,
}

impl Depth {
    /// The solids of each thing in turn: a device with a shape has one for each part of it.
    pub fn things(&self) -> impl Iterator<Item = &[Solid]> {
        self.solids.chunk_by(|a, b| a.of == b.of)
    }
}

/// The depth of enclosure `e`, `enc`.
pub fn depth(doc: &Document, e: EnclosureId, enc: &Enclosure) -> Depth {
    let mut solids = solids(doc, e);
    solids.retain(|s| (s.face == Face::Plate || s.face.is_door()) && enc.face(s.face).is_some());
    Depth { clashes: clashes(enc, &solids), gap: smallest_gap(enc, &solids), solids }
}

/// What a depth view says under it, and whom it names.
#[derive(Debug, Clone, Default)]
pub struct Findings {
    /// What meets.
    pub met: Vec<Sentence>,
    /// The smallest gap; none beside what meets.
    pub gap: Option<Sentence>,
    /// What was not judged, by what is missing.
    pub unchecked: Vec<Sentence>,
    /// The things the view names, each by the place in the list of its first solid, with its name.
    pub named: Vec<(usize, Sentence)>,
}

/// The most things one line names.
const MOST_NAMED: usize = 3;

/// What there is to say of `depth`, that of enclosure `e`, `enc`. What is in the door and reaches the bare plate has no row in Checks,
/// which is about two things; here it is said.
pub fn findings(doc: &Document, e: EnclosureId, enc: &Enclosure, depth: &Depth) -> Findings {
    let runs: BTreeMap<_, _> = crate::panel::checks::run_names(doc, e).into_iter().collect();
    let name = |i: usize| match depth.solids.get(i).map(|s| s.of) {
        Some(Thing::Device(d, _) | Thing::Busbar(d, _)) => Fill::own(tag_words(doc, d)),
        Some(Thing::Run(id)) => runs.get(&id).map_or_else(|| Fill::Text(String::new()), |n| Fill::own(n.sentence())),
        None => Fill::Text(String::new()),
    };
    let mm = |v: f64| number_text((v * 10.0).round() / 10.0, "");
    let mut out = Findings::default();
    let mut named: Vec<usize> = Vec::new();
    let through = depth.gap.filter(|g| g.to == Other::Plate && g.mm < -BUTTED_MM).map(|g| (g.a, g.to, -g.mm));
    let met: Vec<_> = depth.clashes.iter().map(|c| (c.a, c.b, c.by)).chain(through).collect();
    for (a, b, _) in &met {
        named.push(*a);
        named.extend(b.solid());
    }
    for (a, b, by) in met.iter().take(MOST_NAMED) {
        let said = match b {
            Other::Solid(b) => Sentence::new("{a} and {b} meet by {by}").with("b", name(*b)),
            Other::Door => Sentence::new("{a} meets the door by {by}"),
            Other::Plate => Sentence::new("{a} meets the plate by {by}"),
        };
        out.met.push(said.with("a", name(*a)).with("by", mm(*by)));
    }
    if met.len() > MOST_NAMED {
        out.met.push(Sentence::new("and {n} more").with("n", met.len() - MOST_NAMED));
    }
    if let Some(g) = depth.gap.filter(|_| met.is_empty()) {
        named.push(g.a);
        named.extend(g.to.solid());
        let said = match g.to {
            Other::Solid(b) => Sentence::new("Smallest gap {mm}: {a} to {b}").with("b", name(b)),
            Other::Door => Sentence::new("Smallest gap {mm}: {a} to the door"),
            Other::Plate => Sentence::new("Smallest gap {mm}: {a} to the plate"),
        };
        out.gap = Some(said.with("mm", mm(g.mm.max(0.0))).with("a", name(g.a)));
    }
    // A thing of several parts is named once, by its first.
    let first = |i: usize| depth.solids.iter().take(i).rposition(|s| depth.solids.get(i).is_some_and(|x| x.of != s.of)).map_or(0, |n| n + 1);
    named.iter_mut().for_each(|i| *i = first(*i));
    named.sort_unstable();
    named.dedup();
    out.named = named.into_iter().map(|i| (i, Sentence::subject(name(i)))).collect();
    let mut without = |which: Vec<usize>, one: &'static str, several: &'static str| {
        let tags = Fill::Saids(which.iter().take(MOST_NAMED).map(|i| Sentence::subject(name(*i))).collect());
        match which.len() {
            0 => {}
            n if n > MOST_NAMED => out.unchecked.push(Sentence::new(several).with("tags", tags).with("n", n - MOST_NAMED)),
            _ => out.unchecked.push(Sentence::new(one).with("tags", tags)),
        }
    };
    let blank =
        |is: fn(&Solid) -> bool| depth.solids.iter().enumerate().filter(|(i, s)| is(s) && first(*i) == *i).map(|(i, _)| i).collect::<Vec<_>>();
    without(blank(|s| s.depth.is_none()), "Not checked: no depth for {tags}", "Not checked: no depth for {tags} and {n} more");
    without(blank(|s| s.behind.is_none()), "Not checked: no depth behind for {tags}", "Not checked: no depth behind for {tags} and {n} more");
    if enc.room.is_none() {
        out.unchecked.insert(0, Sentence::new("Not checked: no plate to door"));
    }
    out
}

/// What box `b` covers of the depth view from `from`: millimetres from the view's bottom-left corner, less than 0 or more than its
/// width for what stands out of the cabinet.
pub fn seen(b: &Box3, from: DepthFrom, enc: &Enclosure) -> Rect {
    let ((z0, z1), (y0, y1)) = (b.z(), b.y());
    let deep = enc.size.depth.0;
    match from {
        DepthFrom::Left => Rect { x0: z0, y0, x1: z1, y1 },
        DepthFrom::Right => Rect { x0: deep - z1, y0, x1: deep - z0, y1 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ecad_model::LocationId;
    use ecad_model::objects::panel::{FacePt, Size2, Size3};

    fn cabinet() -> Enclosure {
        Enclosure { room: Some(Mm(180.0)), ..Enclosure::new(LocationId(1), Size3::new(600.0, 800.0, 210.0), Size2::new(500.0, 700.0)) }
    }

    fn point(face: Face, enc: &Enclosure, at: FacePt) -> [f64; 3] {
        let spot = Rect { x0: at.x.0, y0: at.y.0, x1: at.x.0, y1: at.y.0 };
        Cabinet::new(enc).boxed(face, &spot, (0.0, 0.0)).unwrap().0.map(|s| s.0)
    }

    /// A point of a door or wall and the same point seen from its other side are one place in the cabinet.
    #[test]
    fn both_sides_of_a_wall_are_one_place() {
        let enc = cabinet();
        for face in <Face as ecad_model::Word>::ALL {
            let Some(other) = face.other_side() else { continue };
            let at = FacePt::new(30.0, 40.0);
            assert_eq!(point(*face, &enc, at), point(other, &enc, face.mirrored(at, enc.face(*face).unwrap())), "{}", face.name());
        }
    }

    /// Left and right are as seen from the front, and the bottom-left corner is that of what one sees.
    #[test]
    fn each_face_is_where_one_sees_it() {
        let enc = cabinet();
        let origin = |f| point(f, &enc, FacePt::new(0.0, 0.0));
        assert_eq!(origin(Face::Plate), [50.0, 50.0, 30.0]);
        assert_eq!(origin(Face::DoorOutside), [0.0, 0.0, 210.0]);
        assert_eq!(origin(Face::LeftOutside), [0.0, 0.0, 0.0], "from outside, the back is at the left");
        assert_eq!(origin(Face::RightOutside), [600.0, 0.0, 210.0], "and at the right on the right side");
        assert_eq!(origin(Face::TopInside), [0.0, 800.0, 0.0], "above the plate, the back edge down");
        assert_eq!(origin(Face::BottomOutside), [0.0, 0.0, 0.0], "under the door, the front edge up");
        assert_eq!(origin(Face::BackOutside), [600.0, 0.0, 0.0]);
    }
}
