//! Drawings from 3D: the rules for where an underlay may go, how it is fitted to its page, what its status is and
//! what changed since its map was built.
//!
//! # Semantics
//! - An underlay goes on a drawn page of its own: not a generated page, not a panel layout page, at most one per
//!   page ([`check_page`]).
//! - A new underlay is fitted into the page's room ([`room`]: inside its frame, above its title block), inside a
//!   margin of [`MARGIN`] mm, at the largest scale of [`SCALES`] that fits, centred ([`fit`]).
//! - Its status ([`status`]) is worked out from what the engine found on disk ([`OnDisk`]) and the document:
//!   changed on disk first, then missing, out of date (the map's `built_from` is not the enclosure's fingerprint
//!   now), a device changed in 3D, devices the project lacks, lines only, placed from data, current.
//! - The project keeps no locations with its copy of the map, so a device whose location was renamed or changed since the
//!   export is named only while the map's file is there to say what it was ([`OnDisk::locations`]).
//! - [`changes`] says, by tag, what differs between the map and the enclosure now, as far as the map can tell.
//! - [`device_at`] is the device whose map outline holds a page point: the first view's outline that does.
//!
//! Excludes: reading the DXF and the files on disk (the engine's), the drawing map file (`drawing_map`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::FacePt;
use ecad_model::objects::underlay::{DrawingMap, MapBuilt, MapPlace, MapState, MapText};
use ecad_model::{DeviceId, Document, EnclosureId, PageId, PanelItemId, Primitive, Pt, Underlay, UnderlayId};

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use crate::panel::checks::{RunName, face_word, run_names};
use crate::panel::exchange::{self, ExchangeLocation};

/// The scales a new underlay is placed at (paper mm per sheet mm), largest first.
pub const SCALES: [f64; 7] = [1.0, 0.8, std::f64::consts::FRAC_1_SQRT_2, 0.5, 0.3536, 0.25, 0.1768];
/// The margin kept free around a fitted underlay inside the page's room, paper millimetres.
pub const MARGIN: f64 = 5.0;
/// The height of a device's tag on the drawing, paper millimetres (smaller when its outline is too small).
pub const TAG_MM: f64 = 2.5;
/// The smallest height a tag is drawn at, paper millimetres: below it a tag would not read, so it runs past its
/// outline instead.
pub const MIN_TAG_MM: f64 = 1.5;
/// How far apart two lengths may be and still be the same place or size, millimetres: what rounding in a file or a 3D
/// program moves, and less than anyone sets on a panel.
pub const SAME_MM: f64 = 0.5;
/// The most shapes an underlay's DXF may hold.
pub const MAX_SHAPES: usize = 200_000;

/// Whether `page` can take a new underlay.
///
/// # Errors
/// No such page; a generated or panel layout page; a page that has one.
pub fn check_page(doc: &Document, page: PageId) -> Result<(), CmdError> {
    let p = doc.pages().get(&page).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    if !p.kind.is_schematic() || crate::pages::generated::kind_of(doc, page).is_some() {
        return Err(CmdError::refused("A drawing from 3D goes on a drawn page of its own, not a generated or panel layout page."));
    }
    if doc.underlay_on(page).is_some() {
        return Err(CmdError::refused("That page already has a drawing from 3D."));
    }
    Ok(())
}

/// The room a drawing from 3D has on `page`, in drawing units: (bottom-left, top-right) of the space inside the
/// frame's margins and above its title block.
pub fn room(doc: &Document, page: PageId) -> (Pt, Pt) {
    use ecad_model::document::sheet;
    let spec = sheet::sheet_of(doc, page);
    let m = sheet::margins_of(doc, page);
    let k = sheet::unit_scale(doc.settings().length_unit);
    let (w, h) = (f64::from(spec.width), f64::from(spec.height));
    let lo = Pt::new(m.left * k, (m.bottom + sheet::keep_out(doc, page)) * k);
    let hi = Pt::new((w - m.right).max(m.left) * k, (h - m.top) * k);
    (lo, Pt::new(hi.x.max(lo.x), hi.y.max(lo.y)))
}

/// Where and at what scale a drawing of `size` (sheet mm) sits on `page`: centred in its [`room`] inside the
/// margin, at the largest of [`SCALES`] that fits (the smallest when none does).
pub fn fit(doc: &Document, page: PageId, size: [f64; 2]) -> (Pt, f64) {
    let (lo, hi) = room(doc, page);
    let k = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    let (w, h) = (hi.x - lo.x - 2.0 * MARGIN * k, hi.y - lo.y - 2.0 * MARGIN * k);
    let scale = SCALES.iter().copied().find(|s| size[0] * s <= w && size[1] * s <= h).unwrap_or(SCALES[SCALES.len() - 1]);
    (centred(doc, page, size, scale), scale)
}

/// Where a drawing of `size` (sheet mm) at `scale` sits centred in `page`'s [`room`].
pub fn centred(doc: &Document, page: PageId, size: [f64; 2], scale: f64) -> Pt {
    let (lo, hi) = room(doc, page);
    Pt::new(lo.x + (hi.x - lo.x - size[0] * scale) / 2.0, lo.y + (hi.y - lo.y - size[1] * scale) / 2.0)
}

/// The map's device tags as page texts, in drawing units (`k` per paper mm): one per device entry with a tag in
/// every view (plate, door and others alike), at the middle of its outline, horizontal (the map gives no turn),
/// [`TAG_MM`] high or smaller to fit across it but never below [`MIN_TAG_MM`]; with a crop box `area`, only those
/// whose middle is inside it.
pub fn tags(u: &Underlay, area: Option<[Pt; 2]>, k: f64) -> Vec<ecad_model::Primitive> {
    let Some(map) = &u.map else { return Vec::new() };
    let origin = area.map_or(Pt::new(0.0, 0.0), |[a, _]| a);
    let mut out = Vec::new();
    for d in map.views.iter().flat_map(|v| &v.devices) {
        let Some(tag) = d.tag.as_ref().map(ToString::to_string).filter(|t| !t.trim().is_empty()) else { continue };
        let xs = d.outline.iter().map(|p| p[0]);
        let ys = d.outline.iter().map(|p| p[1]);
        let (x0, x1) = (xs.clone().fold(f64::INFINITY, f64::min), xs.fold(f64::NEG_INFINITY, f64::max));
        let (y0, y1) = (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max));
        if !(x0.is_finite() && x1.is_finite() && y0.is_finite() && y1.is_finite()) {
            continue;
        }
        let mid = Pt::new((x0 + x1) / 2.0, (y0 + y1) / 2.0);
        if area.is_some_and(|[a, b]| mid.x < a.x || mid.x > b.x || mid.y < a.y || mid.y > b.y) {
            continue;
        }
        // Horizontal, as high as fits across the outline (about 0.75 of the height per character, 0.6 of its
        // height), never below the smallest that reads: a tag may then run past a narrow outline.
        let (w, h) = ((x1 - x0) * u.scale, (y1 - y0) * u.scale);
        let chars = tag.chars().count().max(1) as f64;
        let fits = (0.9 * w / (0.75 * chars)).min(0.6 * h);
        let height = (TAG_MM * k).min(fits.max(MIN_TAG_MM * k));
        out.push(Primitive::Text {
            at: Pt::new(u.at.x + u.scale * (mid.x - origin.x), u.at.y + u.scale * (mid.y - origin.y)),
            height,
            rotation: ecad_model::geometry::units::Radians(0.0),
            value: tag,
            halign: ecad_model::TextHAlign::Center,
            valign: ecad_model::TextVAlign::Middle,
        });
    }
    out
}

/// The size a drawing shows (its drawing area when cropped to it, else its sheet), sheet mm.
pub fn shown_size(map: Option<&DrawingMap>, crop: bool) -> Option<[f64; 2]> {
    let m = map?;
    match m.sheet.drawing_area.filter(|_| crop) {
        Some([a, b]) => Some([(b[0] - a[0]).abs(), (b[1] - a[1]).abs()]),
        None => Some(m.sheet.size),
    }
}

/// A scale as people read it: `1:1`, `1:1.41`, `1:5` (at most two decimals, no trailing zeros).
pub fn scale_words(scale: f64) -> String {
    let n = format!("{:.2}", 1.0 / scale);
    format!("1:{}", n.trim_end_matches('0').trim_end_matches('.'))
}

/// The scale a drawing from 3D shows its panel at on paper: its view's scale (the first plate view that gives one,
/// else the first view that does) times the scale it is placed at. None when its map gives no view scale.
pub fn drawing_scale(u: &Underlay) -> Option<f64> {
    let views = &u.map.as_ref()?.views;
    let plate = views.iter().find(|v| v.looks_at == ecad_model::objects::underlay::LooksAt::Plate && v.scale.is_some());
    plate.or_else(|| views.iter().find(|v| v.scale.is_some())).and_then(|v| v.scale).map(|s| s * u.scale)
}

/// The map's enclosure must be `e`.
///
/// # Errors
/// It names another enclosure, by its location's code.
pub fn check_map_enclosure(doc: &Document, map: &DrawingMap, e: ecad_model::EnclosureId) -> Result<(), CmdError> {
    if map.enclosure == e {
        return Ok(());
    }
    let other =
        doc.enclosures().get(&map.enclosure).map_or_else(|| "an enclosure not in this project".to_string(), |x| crate::panel::checks::code(doc, x));
    Err(CmdError::refused(format!("The drawing map is for another enclosure ({other}).")))
}

/// What the engine found on disk for an underlay's files.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OnDisk {
    /// The DXF's file is there.
    pub dxf_there: bool,
    /// The map's file is there, or the underlay names none.
    pub map_there: bool,
    /// The DXF's file or the map's differs from what was read.
    pub changed: bool,
    /// Each device's location when it was exported, from the map's file; empty when that file is not there or differs.
    pub locations: BTreeMap<DeviceId, ExchangeLocation>,
}

/// An underlay's status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Current,
    /// The DXF or map on disk differs from the kept copy.
    Changed,
    /// The DXF's file is not there; the kept copy is shown.
    Missing,
    /// The map's file is not there; the kept map is used.
    MapMissing,
    /// The map's enclosure is no longer in the project.
    EnclosureGone,
    /// The enclosure cannot be exported now (over the exchange's caps), so its map cannot be compared.
    Unchecked,
    /// The map was built from another export; `devices` of the map's devices changed or went.
    OutOfDate {
        devices: usize,
    },
    /// The panel is as exported, but `devices` of its devices were moved, resized or given another part in 3D.
    Differs {
        devices: usize,
        /// Every one was only moved.
        moved_only: bool,
    },
    /// The map names devices the project lacks, with the tags it gives.
    UnknownDevices(Vec<String>),
    /// No map: lines only.
    LinesOnly,
    /// Placed by an agent with no path.
    FromData,
}

impl Status {
    /// The word in `underlayinfo`.
    pub fn word(&self) -> &'static str {
        match self {
            Status::Current => "current",
            Status::Changed => "changed",
            Status::Missing => "missing",
            Status::MapMissing => "map missing",
            Status::EnclosureGone => "out of date",
            Status::Unchecked => "cannot be checked",
            Status::OutOfDate { .. } => "out of date",
            Status::Differs { .. } => "differs",
            Status::UnknownDevices(_) => "unknown devices",
            Status::LinesOnly => "no device map",
            Status::FromData => "from data",
        }
    }

    /// What the page shows, in words; empty for a current underlay.
    pub fn words(&self, made_by: Option<&MapText>) -> String {
        self.sentence(made_by).english()
    }

    /// What the page shows, as a sentence; none for a current underlay.
    pub fn sentence(&self, made_by: Option<&MapText>) -> Sentence {
        match self {
            Status::Current => Sentence::none(),
            Status::Changed => match made_by {
                Some(m) => Sentence::new("Changed in {program}").with("program", m.to_string()),
                None => Sentence::new("Changed in the 3D program"),
            },
            Status::Missing => Sentence::new("File missing; showing the kept copy"),
            Status::MapMissing => Sentence::new("Map file missing; showing the kept map"),
            Status::EnclosureGone => Sentence::new("Out of date: its enclosure is gone"),
            Status::Unchecked => Sentence::new("Cannot be checked: the enclosure is too large to export"),
            Status::OutOfDate { devices: 0 } => Sentence::new("Out of date: the panel changed"),
            Status::OutOfDate { devices: 1 } => Sentence::new("Out of date: 1 device changed"),
            Status::OutOfDate { devices } => Sentence::new("Out of date: {n} devices changed").with("n", *devices),
            Status::Differs { devices: 1, .. } => Sentence::new("1 device changed in 3D"),
            Status::Differs { devices, .. } => Sentence::new("{n} devices changed in 3D").with("n", *devices),
            Status::UnknownDevices(t) if t.len() == 1 => Sentence::new("1 device not in the project"),
            Status::UnknownDevices(t) => Sentence::new("{n} devices not in the project").with("n", t.len()),
            Status::LinesOnly => Sentence::new("Lines only"),
            Status::FromData => Sentence::new("Placed from data"),
        }
    }
}

/// The map's devices the project lacks: their tags as the map gives them (`?` with none), once each.
pub fn unknown_devices(doc: &Document, map: &DrawingMap) -> Vec<(DeviceId, String)> {
    let mut out: Vec<(DeviceId, String)> = Vec::new();
    for d in map.views.iter().flat_map(|v| v.devices.iter()) {
        if !doc.devices().contains_key(&d.id) && !out.iter().any(|(id, _)| *id == d.id) {
            out.push((d.id, d.tag.as_ref().map_or_else(|| "?".to_string(), ToString::to_string)));
        }
    }
    out
}

/// The status of underlay `u`, with what the engine found on disk (`None` for an underlay placed from data).
pub fn status(doc: &Document, u: &Underlay, disk: Option<OnDisk>) -> Status {
    status_and_changes(doc, u, disk).0
}

/// One difference between a drawing from 3D and the enclosure now.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    /// The device that differs; none for the one line that names no device.
    pub device: Option<DeviceId>,
    /// What differs, by tag.
    pub said: Sentence,
    /// Only where it stands, not what it is: laying a panel out in 3D is the usual way.
    pub place_only: bool,
}

/// How many devices `changes` name.
fn devices_named(changes: &[Change]) -> usize {
    changes.iter().filter_map(|c| c.device).collect::<BTreeSet<_>>().len()
}

/// The status of underlay `u` and its [`changes`], from one export of its enclosure.
pub fn status_and_changes(doc: &Document, u: &Underlay, disk: Option<OnDisk>) -> (Status, Vec<Change>) {
    if let Some(d) = &disk {
        if d.changed {
            return (Status::Changed, Vec::new());
        }
        if !d.dxf_there {
            return (Status::Missing, Vec::new());
        }
        if !d.map_there {
            return (Status::MapMissing, Vec::new());
        }
    }
    let Some(map) = &u.map else {
        return (if disk.is_none() { Status::FromData } else { Status::LinesOnly }, Vec::new());
    };
    let Some(e) = u.enclosure.filter(|e| doc.enclosures().contains_key(e)) else { return (Status::EnclosureGone, Vec::new()) };
    let Ok(now) = exchange::export(doc, ecad_model::ProjectId(0), e) else { return (Status::Unchecked, Vec::new()) };
    let none = BTreeMap::new();
    let changes = changes_from(doc, e, map, &now, disk.as_ref().map_or(&none, |d| &d.locations));
    let devices = devices_named(&changes);
    if now.fingerprint.0 != map.built_from.hex() {
        return (Status::OutOfDate { devices }, changes);
    }
    if devices > 0 {
        return (Status::Differs { devices, moved_only: changes.iter().all(|c| c.place_only) }, changes);
    }
    let unknown = unknown_devices(doc, map);
    if !unknown.is_empty() {
        return (Status::UnknownDevices(unknown.into_iter().map(|(_, t)| t).collect()), Vec::new());
    }
    (if disk.is_none() { Status::FromData } else { Status::Current }, Vec::new())
}

/// What differs between `u`'s map and its enclosure now, by tag.
///
/// - A device added, removed or with another tag since the export (`-K07: added`, `-K03: removed`,
///   `-K01: tag (was -K1)`).
/// - A device moved, resized or given another part, when the map says what it was built from: since the export in
///   ECAD (`-K01 moved from rail 1 to rail 2`), or in 3D (`-Q02 was 18 × 90 mm, now 36 × 90 mm in 3D`). A value
///   that is the same on both sides now is no difference, whoever changed it; one that a side does not give
///   says nothing; a length within [`SAME_MM`] is the same.
/// - What it cannot say from the kept map: whose location was renamed or changed ([`status_and_changes`] does, with the
///   map's file).
/// - `something else changed (…)` when the fingerprint differs but no device does.
///
/// Empty when the two agree or there is no map.
pub fn changes(doc: &Document, u: &Underlay) -> Vec<Change> {
    let (Some(map), Some(e)) = (&u.map, u.enclosure) else { return Vec::new() };
    let Ok(now) = exchange::export(doc, ecad_model::ProjectId(0), e) else { return Vec::new() };
    changes_from(doc, e, map, &now, &BTreeMap::new())
}

/// How device `tag`'s location differs from `was`, the one it was exported with: renamed (the same entry of the list), or
/// another one. `None` when it reads the same.
fn relocated(tag: &str, was: &ExchangeLocation, now: &ExchangeLocation) -> Option<Sentence> {
    if was.designation == now.designation {
        return None;
    }
    let said =
        if was.id == now.id { Sentence::new("{tag}: location renamed, {from} → {to}") } else { Sentence::new("{tag}: location {from} → {to}") };
    Some(said.with("tag", tag).with("from", was.designation.clone()).with("to", now.designation.clone()))
}

fn changes_from(
    doc: &Document, e: EnclosureId, map: &DrawingMap, now: &exchange::PanelExchange, locations: &BTreeMap<DeviceId, ExchangeLocation>,
) -> Vec<Change> {
    let same_export = now.fingerprint.0 == map.built_from.hex();
    let mut out: Vec<Change> = Vec::new();
    let built: BTreeMap<DeviceId, &MapBuilt> = map.devices.iter().map(|b| (b.id, b)).collect();
    let names = run_names(doc, e);
    for x in &now.devices {
        let Some(id) = exchange::device_id(&x.id) else { continue };
        let tag = x.tag.clone().unwrap_or_else(|| "?".to_string());
        if !same_export {
            match map.first_view_of(id).map(|(_, m)| m) {
                None if x.placement.is_some() => {
                    out.push(Change { device: Some(id), said: Sentence::new("{tag}: added").with("tag", tag.clone()), place_only: false })
                }
                None => {}
                Some(m) => {
                    if let Some(was) = m.tag.as_ref().map(ToString::to_string).filter(|w| *w != tag) {
                        let said = Sentence::new("{tag}: tag (was {was})").with("tag", tag.clone()).with("was", was);
                        out.push(Change { device: Some(id), said, place_only: false });
                    }
                }
            }
        }
        if let Some(said) = locations.get(&id).and_then(|was| relocated(&tag, was, &x.location)) {
            out.push(Change { device: Some(id), said, place_only: false });
        }
        if let Some(b) = built.get(&id) {
            let said = differences(doc, e, &names, &tag, b, &state_of(x));
            out.extend(said.into_iter().map(|(said, place_only)| Change { device: Some(id), said, place_only }));
        }
    }
    if same_export {
        return out;
    }
    // Those no longer in the enclosure: at another location now, or, when it was drawn, removed.
    let mut seen: BTreeSet<DeviceId> = now.devices.iter().filter_map(|x| exchange::device_id(&x.id)).collect();
    let drawn = map.views.iter().flat_map(|v| v.devices.iter()).map(|d| (d.id, Some(d)));
    for (id, drawn) in drawn.chain(locations.keys().map(|id| (*id, None))) {
        if !seen.insert(id) {
            continue;
        }
        let was_tag = drawn.map(|d| d.tag.as_ref().map_or_else(|| "?".to_string(), ToString::to_string));
        let tag = crate::devices::tags::tag_shown_of(doc, id).or_else(|| was_tag.clone()).unwrap_or_else(|| "?".to_string());
        let at = crate::locations::location_id(doc, id).map(|l| ExchangeLocation::of(doc, l));
        let elsewhere = locations.get(&id).zip(at).and_then(|(was, at)| relocated(&tag, was, &at));
        let removed = was_tag.map(|tag| Sentence::new("{tag}: removed").with("tag", tag));
        if let Some(said) = elsewhere.or(removed) {
            out.push(Change { device: Some(id), said, place_only: false });
        }
    }
    if out.is_empty() {
        out.push(Change {
            device: None,
            said: Sentence::new("something else changed (rails, trunking, the enclosure or a detail of a device)"),
            place_only: false,
        });
    }
    out
}

/// Device `x` of an export as a drawing map gives one.
fn state_of(x: &exchange::ExchangeDevice) -> MapState {
    let text = |t: &Option<String>| t.as_ref().and_then(|t| t.parse().ok());
    MapState {
        place: (x.placement.as_ref())
            .and_then(|p| Some(MapPlace { face: p.face.placed_on()?, at: p.at, rail: p.rail.as_deref().and_then(exchange::item_id) })),
        size: x.size,
        manufacturer: text(&x.part.manufacturer),
        manufacturer_part_no: text(&x.part.manufacturer_part_no),
    }
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= SAME_MM)
}

fn same_place(a: &MapPlace, b: &MapPlace) -> bool {
    a.face == b.face && near(&a.at, &b.at)
}

fn same_size(a: &[f64; 3], b: &[f64; 3]) -> bool {
    near(a, b)
}

/// Whether two parts are the same as far as both sides give them.
fn same_part(a: &MapState, b: &MapState) -> bool {
    let same = |a: &Option<MapText>, b: &Option<MapText>| a.is_none() || b.is_none() || a == b;
    same(&a.manufacturer, &b.manufacturer) && same(&a.manufacturer_part_no, &b.manufacturer_part_no)
}

/// How the device built as `b` differs from ECAD's `now`: its place, its size, its part, each changed in ECAD since
/// the export, in 3D, or both, and whether it is only its place.
fn differences(doc: &Document, e: EnclosureId, names: &[(PanelItemId, RunName)], tag: &str, b: &MapBuilt, now: &MapState) -> Vec<(Sentence, bool)> {
    let was = &b.exported;
    let model = b.in_3d.as_ref();
    let mut out = Vec::new();
    if let Some(from) = &was.place {
        let mut model = model.and_then(|m| m.place.clone());
        // A 3D program knows no rails: the one under it is named, for a device that was on one.
        if let Some(p) = model.as_mut().filter(|p| p.rail.is_none() && from.rail.is_some()) {
            p.rail = crate::panel::pick::rail_under(doc, e, p.face, FacePt::new(p.at[0], p.at[1]));
        }
        for (to, in_3d) in changed(from, now.place.as_ref(), model.as_ref(), same_place) {
            out.push((moved(names, tag, from, to, in_3d), true));
        }
    }
    if let Some(from) = &was.size {
        for (to, in_3d) in changed(from, now.size.as_ref(), model.and_then(|m| m.size.as_ref()), same_size) {
            let said = if in_3d { Sentence::new("{tag} was {from}, now {to} in 3D") } else { Sentence::new("{tag} was {from}, now {to}") };
            // The depth is said only when it is what differs.
            let deep = !near(&from[2..], &to[2..]);
            out.push((said.with("tag", tag).with("from", size_words(from, deep)).with("to", size_words(to, deep)), false));
        }
    }
    for (to, in_3d) in changed(was, Some(now), model, same_part) {
        let said =
            if in_3d { Sentence::new("{tag}: another part in 3D, {from} → {to}") } else { Sentence::new("{tag}: another part, {from} → {to}") };
        out.push((said.with("tag", tag).with("from", part_words(was, to)).with("to", part_words(to, was)), false));
    }
    out
}

/// What `from` became: in ECAD (`false`) and in 3D (`true`), where each is known and not the same; nothing when the
/// two agree now.
fn changed<'a, T>(from: &T, ecad: Option<&'a T>, model: Option<&'a T>, same: impl Fn(&T, &T) -> bool) -> Vec<(&'a T, bool)> {
    if ecad.zip(model).is_some_and(|(e, m)| same(e, m)) {
        return Vec::new();
    }
    [(ecad, false), (model, true)].into_iter().filter_map(|(to, in_3d)| Some((to?, in_3d))).filter(|(to, _)| !same(from, to)).collect()
}

/// `-K01 moved from rail 1 to rail 2`; on the same rail or face, from point to point.
fn moved(names: &[(PanelItemId, RunName)], tag: &str, from: &MapPlace, to: &MapPlace, in_3d: bool) -> Sentence {
    let place = |p: &MapPlace| match p.rail {
        Some(r) => match names.iter().find(|(id, _)| *id == r) {
            Some((_, n)) => n.lower().into(),
            None => Fill::Word("a rail that is gone"),
        },
        None => face_word(p.face),
    };
    let point = |p: &MapPlace| Sentence::new("x {x}, y {y} mm").with("x", length(p.at[0])).with("y", length(p.at[1]));
    if (from.face, from.rail) == (to.face, to.rail) {
        let said = if in_3d {
            Sentence::new("{tag} moved in 3D on {where} from {from} to {to}")
        } else {
            Sentence::new("{tag} moved on {where} from {from} to {to}")
        };
        return said.with("tag", tag).with("where", place(from)).with("from", point(from)).with("to", point(to));
    }
    let said = if in_3d { Sentence::new("{tag} moved in 3D from {from} to {to}") } else { Sentence::new("{tag} moved from {from} to {to}") };
    said.with("tag", tag).with("from", place(from)).with("to", place(to))
}

/// A length as a difference shows it: two decimals at most, and never `-0`.
fn length(v: f64) -> Fill {
    let v = (v * 100.0).round() / 100.0;
    Fill::Number(if v == 0.0 { 0.0 } else { v }, 2)
}

fn size_words(s: &[f64; 3], deep: bool) -> Sentence {
    let said = if deep { Sentence::new("{w} × {h} × {d} mm").with("d", length(s[2])) } else { Sentence::new("{w} × {h} mm") };
    said.with("w", length(s[0])).with("h", length(s[1]))
}

/// The part of `s` as a difference from `other` shows it: its part number, after its manufacturer when that differs too.
/// A value only one side gives is left out.
fn part_words(s: &MapState, other: &MapState) -> String {
    let manufacturer = s.manufacturer.as_ref().filter(|m| other.manufacturer.as_ref().is_some_and(|o| o != *m));
    let number = s.manufacturer_part_no.as_ref().filter(|_| other.manufacturer_part_no.is_some());
    manufacturer.into_iter().chain(number).map(ToString::to_string).collect::<Vec<_>>().join(" ")
}

/// Whether shape `p` lies wholly inside the box `[lo, hi]` (a cropped underlay draws only those).
pub fn inside(p: &Primitive, [lo, hi]: [Pt; 2]) -> bool {
    let within = |q: &Pt| q.x >= lo.x && q.x <= hi.x && q.y >= lo.y && q.y <= hi.y;
    match p {
        Primitive::Line { a, b } => within(a) && within(b),
        Primitive::Polyline { vertices, .. } => vertices.iter().all(within),
        Primitive::Arc { center, radius, .. } | Primitive::Circle { center, radius } => {
            within(&Pt::new(center.x - radius, center.y - radius)) && within(&Pt::new(center.x + radius, center.y + radius))
        }
        Primitive::Text { at, .. } | Primitive::Point { at } => within(at),
    }
}

/// The underlay a command names, by its id or by its page.
///
/// # Errors
/// Neither or both given; no underlay there.
pub fn named(doc: &Document, underlay: Option<UnderlayId>, page: Option<PageId>) -> Result<(UnderlayId, Underlay), CmdError> {
    let found = match (underlay, page) {
        (Some(id), None) => doc.underlays().get(&id).map(|u| (id, u.clone())),
        (None, Some(page)) => doc.underlay_on(page).map(|(id, u)| (id, u.clone())),
        _ => return Err(CmdError::input("Give `underlay` or `page`.")),
    };
    found.ok_or_else(|| CmdError::refused("There is no drawing from 3D there."))
}

/// The sheet point of `u`'s drawing that page point `p` falls on (the inverse of where the engine draws it).
pub fn sheet_point(u: &Underlay, p: Pt) -> [f64; 2] {
    let origin = u.map.as_ref().and_then(|m| m.sheet.drawing_area).filter(|_| u.crop).map_or([0.0, 0.0], |[a, _]| a);
    [origin[0] + (p.x - u.at.x) / u.scale, origin[1] + (p.y - u.at.y) / u.scale]
}

/// The device whose outline on the drawing from 3D of `page` holds page point `p`: the first, in the map's
/// order, whose outline does; `None` off the drawing area of a cropped drawing, with no map, or on no outline.
pub fn device_at(doc: &Document, page: PageId, p: Pt) -> Option<DeviceId> {
    let (_, u) = doc.underlay_on(page)?;
    let map = u.map.as_ref()?;
    let q = sheet_point(u, p);
    if let Some([a, b]) = map.sheet.drawing_area.filter(|_| u.crop)
        && !(q[0] >= a[0].min(b[0]) && q[0] <= a[0].max(b[0]) && q[1] >= a[1].min(b[1]) && q[1] <= a[1].max(b[1]))
    {
        return None;
    }
    map.views.iter().flat_map(|v| v.devices.iter()).find(|d| d.contains(q)).map(|d| d.id)
}
