//! The panel layout: enclosures, the devices placed in them and what their faces hold, read from the
//! document. Each enclosure has one panel layout page; a device placed on it has one footprint, whose
//! outline comes from the device's datasheet values when it is read, never stored.
//!
//! # Semantics
//! - [`enclosures`], [`devices_of`], [`placed`] and [`unplaced`] are what other features (heat, the BOM) read;
//!   nothing here keeps a copy or a list between commits.
//! - An enclosure's devices are those in its location and in the locations under it, up to a location that has an
//!   enclosure of its own: from there they are that one's ([`enclosure_of`]).
//! - A device's footprint size is its datasheet front size; a terminal strip's is its positions × pitch
//!   wide and its size's height high. A device with no size is placed at the standard's placeholder size
//!   (`panel.placeholder`) and [`FootprintSize::placeholder`] says so.
//! - A device is a box of its size or has a [`shape`] within it, and its [`terminals`] stand along the edges of its front. Neither changes
//!   the room it takes.
//! - On the BOM an enclosure is `Enclosure 600 × 800 × 250` (one piece) and a run `DIN rail TS35 × 7.5` or
//!   `Trunking 60 × 80 slotted`, in metres of its cut length ([`bom_description`], [`cut_length`]). A busbar
//!   is a device, bought as one: its place on a panel only says how long it is ([`busbar_span`]).
//! - Rail use is the footprints on the rail measured along it, from the rail's start: the furthest end
//!   reached and the sum of their widths.
//!
//! - A dimension's anchor is found where it is now ([`anchor_point`]), so a dimension follows what it
//!   measures; an anchor whose object is gone has no point.
//!
//! - The panel exchange file, one enclosure written for a 3D program, is [`exchange`]'s.
//!   [`drawing_file`] reads the panel drawing file a 3D program writes back, with each part's picture a [`part_view`], and [`from_3d`] says what
//!   taking one would change and makes the step that does it.
//!
//! - What covers what on the page, and where a label stands, are rules here too: [`run_front`], [`hole`], [`patch`] and
//!   [`labels`].
//! - What the panel layout forms find under the cursor (a footprint, an item, an anchor, a rail to butt on) is
//!   [`pick`]'s.
//!
//! This module records nothing and draws nothing; the engine draws the page on [`LAYER`].

pub(crate) mod busbar_rails;
pub mod checks;
pub mod commands;
pub mod depth;
pub mod drawing_file;
pub mod exchange;
pub mod exchange_names;
pub mod from_3d;
pub mod geometry;
pub mod heat;
pub mod heat_facts;
pub mod holes;
pub mod labels;
pub mod layout;
pub mod names;
pub mod notes;
pub mod part_view;
pub mod patch;
pub mod pick;
pub mod shape;
pub mod terminals;
pub mod underlay;

use ecad_model::geometry::units::number_text;
use ecad_model::objects::devices::DeviceType;
use ecad_model::objects::panel::{
    Axis, BusbarEdge, BusbarEnds, CutOutShape, Face, Mounting, PanelItemKind, PanelPlacement, PlateUse, RailProfile, Size2, TrunkingType,
};
use ecad_model::{
    DeviceId, Document, Enclosure, EnclosureId, Form, LocationId, PageId, PageKind, PanelItem, PanelItemId, Pt, RepresentationId, Role, Subject,
};

use crate::checks::{Fill, Sentence};
use crate::language::{Language, Prints};
use crate::panel::geometry::{Rect, footprint_rect, item_rect};
use crate::panel::labels::Box2;

/// A rail profile as people write it: `TS35 × 7.5`.
pub fn profile_text(p: RailProfile) -> &'static str {
    match p {
        RailProfile::Ts35x7_5 => "TS35 \u{d7} 7.5",
        RailProfile::Ts35x15 => "TS35 \u{d7} 15",
        RailProfile::Ts15 => "TS15",
    }
}

/// A trunking run's type in a sentence: a built-in's word in the language shown, one's own name as typed.
pub fn type_fill(t: &TrunkingType) -> Fill {
    t.word().map_or_else(|| Fill::Text(t.name().to_string()), Fill::Word)
}

/// `name` with the Item number `inline` of its row on the BOM, when it has one to show there.
pub fn with_item(lang: Language, name: &str, inline: Option<&str>) -> String {
    inline.map_or_else(|| name.to_string(), |n| lang.said(&Sentence::new("{name} \u{b7} item {number}").with("name", name).with("number", n)))
}

/// What a rail, trunking run or fitted plate is, in words: `DIN rail TS35 × 7.5`, `Trunking 60 × 80 slotted`,
/// `Gland plate 200 × 100`; `None` for cut-outs, dimensions and a busbar, whose words are its device's.
pub fn bom_description(kind: &PanelItemKind) -> Option<Sentence> {
    match kind {
        PanelItemKind::Rail { profile, .. } => Some(Sentence::new("DIN rail {profile}").with("profile", profile_text(*profile))),
        PanelItemKind::Trunking { width, depth, trunking_type, .. } => {
            let size = format!("{} \u{d7} {}", number_text(width.0, ""), number_text(depth.0, ""));
            Some(Sentence::new("Trunking {size} {type}").with("size", size).with("type", type_fill(trunking_type)))
        }
        PanelItemKind::FittedPlate { usage, size, .. } => {
            let size = format!("{} \u{d7} {}", number_text(size.width.0, ""), number_text(size.height.0, ""));
            let said = match usage {
                PlateUse::Gland => "Gland plate {size}",
                PlateUse::Connector => "Connector plate {size}",
                PlateUse::Mounting => "Side mounting plate {size}",
            };
            Some(Sentence::new(said).with("size", size))
        }
        PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    }
}

/// A run's cut length in mm, as drawn; `None` for cut-outs, dimensions, fitted plates (bought whole) and a busbar, whose length is
/// [`busbar_span`]'s.
pub fn cut_length(kind: &PanelItemKind) -> Option<f64> {
    match kind {
        PanelItemKind::Rail { length, .. } | PanelItemKind::Trunking { length, .. } => Some(length.0),
        PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    }
}

/// A run's or fitted plate's part fields; `None` for cut-outs, dimensions and a busbar, whose part is its device's.
pub fn run_part(kind: &PanelItemKind) -> Option<&ecad_model::objects::parts::PartLine> {
    match kind {
        PanelItemKind::Rail { part, .. } | PanelItemKind::Trunking { part, .. } | PanelItemKind::FittedPlate { part, .. } => Some(part),
        PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => None,
    }
}

/// Where a busbar lies on its face.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BusbarSpan {
    /// Its two end devices' footprints and everything between them, as one rectangle.
    pub over: Rect,
    /// The bar: as long as its devices span, against the edge of them it lies on.
    pub bar: Rect,
    /// Its device has no size yet, so the bar is drawn [`UNSIZED_BAR`] across.
    pub unsized_bar: bool,
    /// Its rail's direction.
    pub axis: Axis,
    /// Its length along the rail, mm: from one end device's outer edge to the other's.
    pub length: f64,
}

/// A busbar with no size is drawn this far across, in mm: a usual comb busbar.
const UNSIZED_BAR: f64 = 16.0;

/// The two devices busbar `item` lies across from the first to the last: the two picked, or with Auto the first and the last along its rail
/// that its runs join, one twice when they join no other. `None` when it is not a busbar, and with Auto when none of its
/// runs is on a device on its rail.
pub fn busbar_ends(doc: &Document, item: &PanelItem) -> Option<(DeviceId, DeviceId)> {
    let PanelItemKind::Busbar { device, rail, ends, .. } = &item.kind else { return None };
    match ends {
        BusbarEnds::Between { from, to } => Some((*from, *to)),
        BusbarEnds::Auto => {
            let PanelItemKind::Rail { axis, .. } = doc.panel_items().get(rail)?.kind else { return None };
            let points = doc.runs_of(*device).filter_map(|w| doc.wires().get(&w)).flat_map(|w| w.ends);
            let joined: std::collections::BTreeSet<DeviceId> =
                points.filter_map(|p| stands_on(doc, doc.connection_points().get(&p)?.device()?, *rail)).map(|f| f.device).collect();
            let start = |d: DeviceId| Some(footprint_area(doc, &footprint_of(doc, d)?).along(axis).0);
            let mut along: Vec<(f64, DeviceId)> = joined.into_iter().filter_map(|d| Some((start(d)?, d))).collect();
            along.sort_by(|a, b| a.0.total_cmp(&b.0));
            Some((along.first()?.1, along.last()?.1))
        }
    }
}

/// The footprint device `d` has on `rail`: its own, or that of the device it is a sub-part of.
fn stands_on(doc: &Document, d: DeviceId, rail: PanelItemId) -> Option<Footprint> {
    let whole = std::iter::once(d).chain(doc.belongs_to(d));
    whole.into_iter().find_map(|d| footprint_of(doc, d)).filter(|f| f.place.rail == Some(rail))
}

/// Where busbar `item` lies, read from its end devices' footprints; `None` when it is not a busbar, its rail is gone, an end
/// device has no footprint on that rail, or none of its runs says what it lies across.
pub fn busbar_span(doc: &Document, item: &PanelItem) -> Option<BusbarSpan> {
    let PanelItemKind::Busbar { device, rail, edge, .. } = &item.kind else { return None };
    let PanelItemKind::Rail { axis, .. } = doc.panel_items().get(rail)?.kind else { return None };
    let (from, to) = busbar_ends(doc, item)?;
    let on = |d: DeviceId| footprint_of(doc, d).filter(|f| f.place.rail == Some(*rail)).map(|f| footprint_area(doc, &f));
    let (a, b) = (on(from)?, on(to)?);
    let over = Rect { x0: a.x0.min(b.x0), y0: a.y0.min(b.y0), x1: a.x1.max(b.x1), y1: a.y1.max(b.y1) };
    let size = doc.devices().get(device).and_then(|d| d.datasheet.size);
    let across = size.map_or(UNSIZED_BAR, |s| s.height.0);
    let bar = match (axis, edge) {
        (Axis::Horizontal, BusbarEdge::Top) => Rect { y0: over.y1, y1: over.y1 + across, ..over },
        (Axis::Horizontal, BusbarEdge::Bottom) => Rect { y0: over.y0 - across, y1: over.y0, ..over },
        (Axis::Vertical, BusbarEdge::Top) => Rect { x0: over.x1, x1: over.x1 + across, ..over },
        (Axis::Vertical, BusbarEdge::Bottom) => Rect { x0: over.x0 - across, x1: over.x0, ..over },
    };
    let (s, e) = over.along(axis);
    Some(BusbarSpan { over, bar, unsized_bar: size.is_none(), axis, length: e - s })
}

/// The panel item that says where busbar device `d` lies; `None` for any other device, for a busbar on no panel and for one that has
/// a footprint of its own.
pub fn busbar_place(doc: &Document, d: DeviceId) -> Option<(PanelItemId, &PanelItem)> {
    // Only a busbar has one, so asking this of every device reads no panel item for the rest.
    doc.devices().get(&d).filter(|x| matches!(x.device_type, DeviceType::Busbar(_)))?;
    doc.panel_items().iter().find(|(_, it)| it.busbar() == Some(d)).map(|(id, it)| (*id, it))
}

/// The BOM row a label of panel item `id` says the number of: its own, a busbar's its device's.
pub fn bom_owner(id: PanelItemId, it: &PanelItem) -> crate::reports::Owner {
    it.busbar().map_or(crate::reports::Owner::PanelItem(id), crate::reports::Owner::Device)
}

/// The devices busbar `item` spans, in order along its rail: those on its rail whose footprint's middle lies within its
/// span, its end devices included. Empty when it is not drawn ([`busbar_span`] is `None`).
pub fn busbar_devices(doc: &Document, item: &PanelItem) -> Vec<DeviceId> {
    let (PanelItemKind::Busbar { rail, .. }, Some(span)) = (&item.kind, busbar_span(doc, item)) else { return Vec::new() };
    let (s, e) = span.over.along(span.axis);
    devices_along(doc, item.enclosure, *rail).into_iter().filter(|(mid, _)| (s..=e).contains(mid)).map(|(_, d)| d).collect()
}

/// The devices on `rail` of enclosure `e`, each once, in order along it, with where the middle of its footprint is on it.
pub fn devices_along(doc: &Document, e: EnclosureId, rail: PanelItemId) -> Vec<(f64, DeviceId)> {
    let Some(PanelItemKind::Rail { axis, .. }) = doc.panel_items().get(&rail).map(|r| &r.kind) else { return Vec::new() };
    let mut on: Vec<(f64, DeviceId)> = footprints(doc, e)
        .into_iter()
        .filter(|f| f.place.rail == Some(rail))
        .map(|f| {
            let (a, b) = footprint_area(doc, &f).along(*axis);
            ((a + b) / 2.0, f.device)
        })
        .collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut seen = std::collections::BTreeSet::new();
    on.retain(|(_, d)| seen.insert(*d));
    on
}

/// The device of every busbar laid on a panel. Its length follows any device on its rail, so a device change reaches them
/// all (a panel has few).
pub fn laid_busbars(doc: &Document) -> impl Iterator<Item = DeviceId> + '_ {
    doc.panel_items().values().filter_map(PanelItem::busbar)
}

/// An enclosure in words: `Enclosure 600 × 800 × 250`, with its IP rating when it has one (`Enclosure 600 × 800 × 250 IP65`).
pub fn enclosure_description(e: &Enclosure) -> Sentence {
    let n = |v: ecad_model::geometry::units::Mm| number_text(v.0, "");
    let size = format!("{} \u{d7} {} \u{d7} {}", n(e.size.width), n(e.size.height), n(e.size.depth));
    let size = e.ip_rating.map_or_else(|| size.clone(), |ip| format!("{size} {ip}"));
    Sentence::new("Enclosure {size}").with("size", size)
}

/// Each enclosure, in ID order.
pub fn enclosures(doc: &Document) -> impl Iterator<Item = (EnclosureId, &Enclosure)> {
    doc.enclosures().iter().map(|(id, e)| (*id, e))
}

/// The enclosure at location entry `location`, if it has one.
pub fn enclosure_at(doc: &Document, location: LocationId) -> Option<EnclosureId> {
    enclosures(doc).find(|(_, e)| e.location == location).map(|(id, _)| id)
}

/// The locations from `l` up to the one whose enclosure holds what is there: `l` alone when it has an enclosure of its
/// own. Empty when neither it nor any location above it has one.
pub(crate) fn way_to_enclosure(doc: &Document, l: LocationId) -> Vec<LocationId> {
    let mut way = Vec::new();
    let mut at = Some(l);
    while let Some(x) = at.filter(|_| way.len() < ecad_model::document::project::MAX_LEVELS) {
        way.push(x);
        if enclosure_at(doc, x).is_some() {
            return way;
        }
        at = doc.project().location(x).and_then(|e| e.parent);
    }
    Vec::new()
}

/// The temperature `inside` gives the enclosure device `d` is in.
pub(crate) fn inside_at(doc: &Document, inside: &std::collections::BTreeMap<LocationId, f64>, d: DeviceId) -> Option<f64> {
    if inside.is_empty() {
        return None;
    }
    inside.get(way_to_enclosure(doc, crate::locations::location_id(doc, d)?).last()?).copied()
}

/// The enclosure device `d` is in: its location's, else the nearest one's above that has an enclosure.
pub fn enclosure_of(doc: &Document, d: DeviceId) -> Option<EnclosureId> {
    let l = crate::locations::location_id(doc, d)?;
    enclosure_at(doc, *way_to_enclosure(doc, l).last()?)
}

/// The devices in enclosure `e`, placed or not, in ID order.
pub fn devices_of(doc: &Document, e: EnclosureId) -> Vec<DeviceId> {
    if !doc.enclosures().contains_key(&e) {
        return Vec::new();
    }
    // Read once per location: a panel has many more devices than locations.
    let mut held: std::collections::BTreeMap<LocationId, bool> = std::collections::BTreeMap::new();
    let mut is_held =
        |l: LocationId| *held.entry(l).or_insert_with(|| way_to_enclosure(doc, l).last().and_then(|l| enclosure_at(doc, *l)) == Some(e));
    doc.devices()
        .iter()
        .filter(|(_, x)| !x.device_type.is_collection())
        .map(|(d, _)| *d)
        .filter(|d| crate::locations::location_id(doc, *d).is_some_and(&mut is_held))
        .collect()
}

/// The panel layout overview page of enclosure `e` (it holds the footprints of every face), if it has one.
pub fn page_of(doc: &Document, e: EnclosureId) -> Option<PageId> {
    pages_of(doc, e).find(|p| matches!(doc.pages().get(p).map(|x| x.kind), Some(PageKind::PanelLayout { view, .. }) if view.is_overview()))
}

/// Every panel layout page of enclosure `e`, in book order: its overview and its detail views.
pub fn pages_of(doc: &Document, e: EnclosureId) -> impl Iterator<Item = PageId> + '_ {
    doc.page_order().iter().copied().filter(move |p| doc.pages().get(p).is_some_and(|x| x.kind.enclosure() == Some(e)))
}

/// The page that is the drilling drawing of fitted plate `plate`, if it has one.
pub fn drilling_page_of(doc: &Document, plate: PanelItemId) -> Option<PageId> {
    let e = doc.panel_items().get(&plate)?.enclosure;
    pages_of(doc, e).find(|p| doc.pages().get(p).is_some_and(|x| x.kind.plate() == Some(plate)))
}

/// The detail page of rail `rail`, if it has one: a view cropped round it, else the first view of a band of rails that
/// names it or holds it, or of a rectangle of its face that holds the whole rail.
pub fn detail_page_of(doc: &Document, rail: PanelItemId) -> Option<PageId> {
    use ecad_model::objects::panel::Crop;
    let it = doc.panel_items().get(&rail)?;
    let view_of = |p: &PageId| match doc.pages().get(p).map(|x| x.kind) {
        Some(PageKind::PanelLayout { view, .. }) => Some(view),
        _ => None,
    };
    let own = pages_of(doc, it.enclosure).find(|p| view_of(p).is_some_and(|v| v.crop() == Some(Crop::Rail(rail))));
    own.or_else(|| {
        let r = geometry::item_rect(&it.kind)?;
        pages_of(doc, it.enclosure).find(|p| {
            view_of(p).is_some_and(|v| match v.crop() {
                Some(Crop::Rails { first, last }) if first == rail || last == rail => true,
                Some(Crop::Rails { first, last }) => doc
                    .enclosures()
                    .get(&it.enclosure)
                    .and_then(|enc| layout::rails_window(doc, enc, first, last))
                    .is_some_and(|w| w.face == it.face && w.lo.y.0 <= r.y0 && r.y1 <= w.hi.y.0),
                Some(Crop::Rect { lo, hi }) => v.shows_face(it.face) && lo.x.0 <= r.x0 && r.x1 <= hi.x.0 && lo.y.0 <= r.y0 && r.y1 <= hi.y.0,
                _ => false,
            })
        })
    })
}

/// A device placed on a panel layout page.
#[derive(Debug, Clone, PartialEq)]
pub struct Footprint {
    pub rep: RepresentationId,
    pub device: DeviceId,
    pub place: PanelPlacement,
}

/// The footprints on enclosure `e`'s page, in ID order.
pub fn footprints(doc: &Document, e: EnclosureId) -> Vec<Footprint> {
    let Some(page) = page_of(doc, e) else { return Vec::new() };
    doc.representations_on(page)
        .filter_map(|(rep, r)| match (&r.form, r.subject) {
            (Form::Footprint(place), Subject::Device(device)) => {
                #[cfg(feature = "test-counts")]
                crate::dev::count(crate::dev::Counted::Footprint);
                Some(Footprint { rep, device, place: place.clone() })
            }
            _ => None,
        })
        .collect()
}

/// Device `d`'s footprint, wherever it is placed.
pub fn footprint_of(doc: &Document, d: DeviceId) -> Option<Footprint> {
    doc.representations_of(Subject::Device(d)).find_map(|(rep, r)| match (&r.form, r.role) {
        (Form::Footprint(place), Role::Footprint) => Some(Footprint { rep, device: d, place: place.clone() }),
        _ => None,
    })
}

/// The devices on the panel in enclosure `e`, its laid busbars among them, and on which face.
pub fn placed(doc: &Document, e: EnclosureId) -> Vec<(DeviceId, Face)> {
    let laid = doc.panel_items().values().filter(|it| it.enclosure == e).filter_map(|it| Some((it.busbar()?, it.face)));
    footprints(doc, e).into_iter().map(|f| (f.device, f.place.face)).chain(laid).collect()
}

/// Whether device `d` is on a panel: it has a footprint, or is a busbar laid across devices.
pub fn is_placed(doc: &Document, d: DeviceId) -> bool {
    footprint_of(doc, d).is_some() || busbar_place(doc, d).is_some()
}

/// The devices in enclosure `e` that are not on the panel, in ID order (devices mounted elsewhere included;
/// [`to_place`] leaves them out).
pub fn unplaced(doc: &Document, e: EnclosureId) -> Vec<DeviceId> {
    devices_of(doc, e).into_iter().filter(|id| !is_placed(doc, *id)).collect()
}

/// Whether device `d` still has a place to be given in its enclosure: it is in one, is not on the panel and is not mounted
/// elsewhere.
pub fn is_to_place(doc: &Document, d: DeviceId) -> bool {
    doc.devices().get(&d).is_some_and(|x| !x.device_type.is_collection())
        && !is_placed(doc, d)
        && !mounts_elsewhere(doc, d)
        && enclosure_of(doc, d).is_some()
}

fn mounts_elsewhere(doc: &Document, d: DeviceId) -> bool {
    doc.devices().get(&d).is_some_and(|x| x.datasheet.mounting == Some(Mounting::Elsewhere))
}

/// The devices still to place in enclosure `e`: [`unplaced`] less those mounted elsewhere.
pub fn to_place(doc: &Document, e: EnclosureId) -> Vec<DeviceId> {
    unplaced(doc, e).into_iter().filter(|id| !mounts_elsewhere(doc, *id)).collect()
}

/// What Place from list says when enclosure `e` has nothing left to place: every device in it is on
/// the panel, or it has no devices yet and how to give it one.
pub fn nothing_to_place(doc: &Document, e: EnclosureId) -> String {
    let Some(enc) = doc.enclosures().get(&e) else { return String::new() };
    let code = checks::code(doc, enc);
    if !devices_of(doc, e).is_empty() {
        format!("All devices of {code} are on the panel.")
    } else {
        format!(
            "{code} has no devices yet. Give a device the location {code} (its Location row, or a location box round its symbol), then place it here."
        )
    }
}

/// A footprint's front size, and whether it is the standard's placeholder.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FootprintSize {
    pub size: Size2,
    pub placeholder: bool,
}

/// Device `d`'s footprint size: its datasheet front size, a terminal strip's positions × pitch, or the
/// standard's placeholder when it has none.
pub fn footprint_size(doc: &Document, d: DeviceId) -> FootprintSize {
    let placeholder = FootprintSize { size: crate::defaults::panel::placeholder(doc), placeholder: true };
    let Some(dev) = doc.devices().get(&d) else { return placeholder };
    let sheet = &*dev.datasheet;
    match (&dev.device_type, sheet.pitch, sheet.size) {
        (DeviceType::TerminalStrip(_), Some(pitch), Some(size)) => {
            let n = crate::terminal_strips::terminal_blocks::positions(doc, d).len().max(1);
            FootprintSize { size: Size2::new(n as f64 * pitch.0, size.height.0), placeholder: false }
        }
        (_, _, Some(size)) => FootprintSize { size: size.front(), placeholder: false },
        (_, _, None) => placeholder,
    }
}

/// The front that device `d` takes up at `place`, before its turn: [`footprint_size`], but a terminal strip is as wide as its model in 3D
/// while its picture is of the strip as it is. Its end brackets and covers stand beside its positions, and no width typed in ECAD holds them.
pub fn room_size(doc: &Document, d: DeviceId, place: &PanelPlacement) -> Size2 {
    let own = footprint_size(doc, d).size;
    let is_strip = doc.devices().get(&d).is_some_and(|x| matches!(x.device_type, DeviceType::TerminalStrip(_)));
    let in_3d = place.in_3d.as_ref().and_then(|s| s.shape).filter(|s| is_strip && from_3d::same_front(&s.picture.fits, &own));
    in_3d.map_or(own, |s| Size2 { width: s.size.width, ..own })
}

/// The rectangle footprint `f` covers on its face.
pub fn footprint_area(doc: &Document, f: &Footprint) -> Rect {
    #[cfg(feature = "test-counts")]
    crate::dev::count(crate::dev::Counted::Footprint);
    footprint_rect(room_size(doc, f.device, &f.place), &f.place)
}

/// How much of a rail its footprints use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RailUse {
    /// The rail's length.
    pub length: f64,
    /// The footprints' widths along the rail, summed.
    pub used: f64,
    /// How far past the rail's ends the furthest footprint reaches (0 when none does).
    pub past_end: f64,
    /// How many footprints sit on it.
    pub devices: usize,
}

impl RailUse {
    /// Whether its footprints need more than it has.
    pub fn is_full(&self) -> bool {
        self.used > self.length + 1e-6 || self.past_end > 1e-6
    }
}

/// The use of rail `rail`; `None` when it is not a rail.
pub fn rail_use(doc: &Document, rail: PanelItemId) -> Option<RailUse> {
    let item = doc.panel_items().get(&rail)?;
    let PanelItemKind::Rail { length, axis, .. } = &item.kind else { return None };
    let (start, end) = item_rect(&item.kind)?.along(*axis);
    let on: Vec<Rect> = footprints(doc, item.enclosure).iter().filter(|f| f.place.rail == Some(rail)).map(|f| footprint_area(doc, f)).collect();
    // Folded from zero: an empty `sum` of floats is negative zero.
    let used = on.iter().map(|r| along_len(r, *axis)).fold(0.0, |a, b| a + b);
    let past_end = on.iter().map(|r| r.along(*axis)).map(|(a, b)| (start - a).max(b - end).max(0.0)).fold(0.0, f64::max);
    Some(RailUse { length: length.0, used, past_end, devices: on.len() })
}

fn along_len(r: &Rect, axis: Axis) -> f64 {
    let (a, b) = r.along(axis);
    b - a
}

/// How far a rail or trunking run stands from its face, as far as covering goes; `None` for any other item.
pub fn run_front(kind: &PanelItemKind) -> Option<f64> {
    match kind {
        PanelItemKind::Rail { .. } => Some(0.0),
        PanelItemKind::Trunking { depth, .. } => Some(depth.0),
        _ => None,
    }
}

/// The hole in the door or wall that footprint `f`'s device stands in, by its datasheet.
pub fn hole(doc: &Document, f: &Footprint) -> Option<CutOutShape> {
    hole_on(&doc.devices().get(&f.device)?.datasheet, f.place.face)
}

/// The hole a device with `sheet` needs on `face`: one that goes through a door, on either side of it, or through a wall.
pub fn hole_on(sheet: &ecad_model::Datasheet, face: Face) -> Option<CutOutShape> {
    let through = match sheet.mounting? {
        Mounting::Door => face.is_door(),
        Mounting::Wall => face.is_wall(),
        Mounting::Rail | Mounting::Plate | Mounting::Elsewhere => false,
    };
    sheet.cut_out.filter(|_| through)
}

/// The name of `face` as a page prints it under the view: `Mounting plate`, `Right side (outside)`.
pub fn face_title(face: Face) -> &'static str {
    match face {
        Face::Plate => "Mounting plate",
        Face::DoorOutside => "Door (outside)",
        Face::DoorInside => "Door (inside)",
        Face::LeftOutside => "Left side (outside)",
        Face::LeftInside => "Left side (inside)",
        Face::RightOutside => "Right side (outside)",
        Face::RightInside => "Right side (inside)",
        Face::TopOutside => "Top (outside)",
        Face::TopInside => "Top (inside)",
        Face::BottomOutside => "Bottom (outside)",
        Face::BottomInside => "Bottom (inside)",
        Face::BackOutside => "Back (outside)",
    }
}

/// Where in `to`, the box of footprint `f`, a leader goes: to its middle, or beside the centre marks of a device in a hole,
/// which a leader in line with them would lengthen.
pub fn leader_box(doc: &Document, f: &Footprint, to: Box2) -> Box2 {
    if hole(doc, f).is_none() {
        return to;
    }
    let x = to.0.x + 0.85 * (to.1.x - to.0.x);
    (Pt::new(x, to.0.y), Pt::new(x, to.1.y))
}

/// A cut-out's size as the commands take it: `120x120`, or a diameter `22.5`.
pub fn cut_out_text(shape: &CutOutShape) -> String {
    match shape {
        ecad_model::objects::panel::CutOutShape::Rect { width, height } => format!("{}x{}", width.0, height.0),
        ecad_model::objects::panel::CutOutShape::Round { diameter } => format!("{}", diameter.0),
    }
}

/// The locked layer a panel layout page is drawn on.
pub const LAYER: &str = "ECAD-PANEL";
/// The layer of a panel layout page's labels, which a person may drag and delete.
pub const LABEL_LAYER: &str = "ECAD-PANEL-LABELS";

/// Footprint `rep`, read from its representation.
pub fn footprint_at(doc: &Document, rep: RepresentationId) -> Option<Footprint> {
    let r = doc.representations().get(&rep)?;
    match (&r.form, r.subject) {
        (Form::Footprint(place), Subject::Device(device)) => Some(Footprint { rep, device, place: place.clone() }),
        _ => None,
    }
}

/// Where dimension anchor `a` is on enclosure `enc`: its face and point; `None` when what it names is gone
/// (or is a door the enclosure lacks).
pub fn anchor_point(doc: &Document, enc: &Enclosure, a: &ecad_model::objects::panel::Anchor) -> Option<(Face, ecad_model::objects::panel::FacePt)> {
    use ecad_model::objects::panel::Anchor;
    match a {
        Anchor::Face { face, point } => {
            let s = enc.face(*face)?;
            Some((*face, Rect { x0: 0.0, y0: 0.0, x1: s.width.0, y1: s.height.0 }.point(*point)))
        }
        Anchor::Item { item, point } => {
            let it = doc.panel_items().get(item)?;
            Some((it.face, geometry::item_point(&it.kind, *point)?))
        }
        Anchor::Footprint { rep, point } => {
            let f = footprint_at(doc, *rep)?;
            Some((f.place.face, footprint_area(doc, &f).point(*point)))
        }
    }
}

/// What dimension `it` measures along its axis, in mm; `None` for another item, and while an end is lost.
pub fn dimension_length(doc: &Document, it: &PanelItem) -> Option<f64> {
    let PanelItemKind::Dimension { a, b, axis, .. } = &it.kind else { return None };
    let enc = doc.enclosures().get(&it.enclosure)?;
    let ((fa, pa), (fb, pb)) = (anchor_point(doc, enc, a)?, anchor_point(doc, enc, b)?);
    let apart = match axis {
        ecad_model::objects::panel::Axis::Horizontal => pb.x.0 - pa.x.0,
        ecad_model::objects::panel::Axis::Vertical => pb.y.0 - pa.y.0,
    };
    (fa == fb).then_some(apart.abs())
}

/// A measured length as a dimension prints it: whole millimetres.
pub fn dimension_text(mm: f64) -> String {
    number_text(mm.round(), "")
}

/// The refusal when a canvas edit reaches a panel layout page's computed drawing.
pub const PANEL_DERIVED: &str = "The panel layout is drawn from its records; use Move, Rotate or Remove on its wheel.";
