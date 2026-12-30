//! The panel layout's Checks rows, worked out from scratch for every enclosure: rails too full or with
//! footprints overlapping, anything off its face,
//! footprints overlapping each other or a run, a footprint whose device is in another enclosure or in none, a placed
//! device with no size, devices still to place, faces too big for the sheet, a mounting plate bigger than its
//! enclosure, dimensions that lost an end, busbars whose device left their rail, notes a page has no room for,
//! a face with something on it that no page shows, and loose parts that carry the part number of something drawn (counted twice on the BOM).
//!
//! # Semantics
//! - Rails and trunking runs are named by their number on their enclosure (`Rail 2 on +CP1`): their
//!   place among the enclosure's runs of their kind, from 1, as they lie: the plate's, then the door's, then the walls', and on each
//!   top to bottom (by their top edge), then left to right.
//! - Two footprints on one rail that overlap are `rail-overlap`; any other overlap of two footprints,
//!   or of a footprint and a run other than its own rail, is `footprint-overlap`. Reaching into each other by up to
//!   [`BUTTED_MM`](crate::panel::geometry::BUTTED_MM) is standing side by side. Two footprints from 3D of which one stands
//!   clear before the other are no overlap.
//! - A thing is off its face when it reaches past it by more than [`SAME_MM`]: a maker's model is some thousandths of a millimetre
//!   longer than its catalogue says.
//! - A row points at the footprint, run or face on the enclosure's page.
//! - What meets with the door shut ([`crate::panel::depth`]) is kept by enclosure ([`depth_rows`]), read again only where something
//!   on that enclosure changed ([`in_depth`]).
//! - Devices still to place are one row per enclosure; the release check counts it as a warning.
//! - A loose part's part number is compared with drawn runs' and enclosures' without case, one row per
//!   loose part, naming the first drawn thing that shares it.

use std::collections::BTreeMap;

use ecad_model::Pt;
use ecad_model::geometry::units::number_text;
use ecad_model::objects::panel::{Anchor, BusbarEnds, Face, PanelItemKind, PanelView, PlateUse, Scale};
use ecad_model::{DeviceId, Document, Enclosure, EnclosureId, PageId, PanelItemId, Word};

use crate::checks::{About, Check, CheckSource, Fill, Fix, Key, Kind, Object, Scope, Sentence};
use crate::devices::tags::tag_words;
use crate::panel::busbar_rails;
use crate::panel::depth::{self, Other, Thing};
use crate::panel::geometry::{Rect, SAME_MM, item_rect};
use crate::panel::layout::{FaceLayout, layout, scale_that_fits};
use crate::panel::{Footprint, footprint_area, footprint_size, footprints, page_of, rail_use, to_place};
use ecad_model::document::effect::Effect;

/// The location tag of enclosure `enc` (`+CP1`).
pub fn code(doc: &Document, enc: &Enclosure) -> String {
    doc.project().location_designation(enc.location).unwrap_or_else(|| enc.location.short())
}

pub(crate) fn face_word(face: Face) -> Fill {
    Fill::Word(match face {
        Face::Plate => "the plate",
        Face::DoorOutside => "the door (outside)",
        Face::DoorInside => "the door (inside)",
        Face::LeftOutside => "the left side (outside)",
        Face::LeftInside => "the left side (inside)",
        Face::RightOutside => "the right side (outside)",
        Face::RightInside => "the right side (inside)",
        Face::TopOutside => "the top (outside)",
        Face::TopInside => "the top (inside)",
        Face::BottomOutside => "the bottom (outside)",
        Face::BottomInside => "the bottom (inside)",
        Face::BackOutside => "the back (outside)",
    })
}

/// A rail, trunking run or fitted plate by its number on its enclosure (`Rail 2`, `Gland plate 1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunName {
    Rail(usize),
    Trunking(usize),
    Plate(PlateUse, usize),
}

impl RunName {
    /// `Rail 2`, `Trunking 1`, as a sentence of its own.
    pub fn sentence(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("Rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("Trunking {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Gland, n) => Sentence::new("Gland plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Connector, n) => Sentence::new("Connector plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Mounting, n) => Sentence::new("Side mounting plate {n}").with("n", Fill::own(n.to_string())),
        }
    }

    /// `rail 2`, `trunking 1`: in the middle of a sentence.
    pub fn lower(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("trunking {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Gland, n) => Sentence::new("gland plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Connector, n) => Sentence::new("connector plate {n}").with("n", Fill::own(n.to_string())),
            RunName::Plate(PlateUse::Mounting, n) => Sentence::new("side mounting plate {n}").with("n", Fill::own(n.to_string())),
        }
    }
}

/// The number of each rail, trunking run and fitted plate of enclosure `e` (`Rail 2`), in English.
pub fn run_numbers(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, String)> {
    run_names(doc, e).into_iter().map(|(id, n)| (id, n.sentence().english())).collect()
}

/// The number of each rail, each trunking run and each fitted plate of one use of enclosure `e`: the plate's, then the door's, then the walls',
/// on each top to bottom, then left to right; ID order only between runs at the same place.
pub fn run_names(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, RunName)> {
    let mut items: Vec<_> = doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).collect();
    // Higher on the face first (face millimetres grow upwards), then further left.
    let place = |kind: &PanelItemKind| item_rect(kind).map_or((0.0, 0.0), |r| (-r.y1, r.x0));
    items.sort_by(|(_, a), (_, b)| {
        let (pa, pb) = (place(&a.kind), place(&b.kind));
        a.face.cmp(&b.face).then(pa.0.total_cmp(&pb.0)).then(pa.1.total_cmp(&pb.1))
    });
    let (mut rails, mut runs) = (0, 0);
    let mut plates: BTreeMap<PlateUse, usize> = BTreeMap::new();
    let mut out = Vec::new();
    for (id, it) in items {
        match it.kind {
            PanelItemKind::Rail { .. } => {
                rails += 1;
                out.push((*id, RunName::Rail(rails)));
            }
            PanelItemKind::Trunking { .. } => {
                runs += 1;
                out.push((*id, RunName::Trunking(runs)));
            }
            PanelItemKind::FittedPlate { usage, .. } => {
                let n = plates.entry(usage).or_default();
                *n += 1;
                out.push((*id, RunName::Plate(usage, *n)));
            }
            PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. } | PanelItemKind::Busbar { .. } => {}
        }
    }
    out
}

/// The panel rows as a whole-project source of the Checks list, rebuilt from scratch when a commit
/// reaches them.
pub(crate) struct PanelRows;

impl CheckSource for PanelRows {
    fn key(&self) -> Key {
        Key::Panel
    }
    fn touched(&self, scope: &Scope) -> bool {
        scope.panel
    }
    fn checks(&self, doc: &Document, _registry: &ecad_model::registry::data::Registry, look: &dyn ecad_model::look::Look) -> Vec<Check> {
        let mut out = checks(doc);
        note_rows(doc, look, &mut out);
        out
    }
}

/// Whether `effect` may change the panel rows: an enclosure or panel item, a page, a representation, a
/// device (its size, mounting, location), the project's lists, a
/// standard or project value, or a loose part (its part number). Nothing else does. A project with no enclosure has no rows, so any of
/// these costs nothing there.
pub(crate) fn touches(doc: &Document, effect: &Effect<'_>) -> bool {
    if doc.enclosures().is_empty() && !matches!(effect, Effect::Enclosure { .. }) {
        return false;
    }
    match effect {
        Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Page { .. }
        | Effect::Rep { .. }
        | Effect::Device { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Style { .. }
        | Effect::LoosePart { .. } => true,
        // The runs of a busbar say what it lies across.
        Effect::Wire { before, after, .. } => before.and_then(|w| w.busbar) != after.and_then(|w| w.busbar),
        Effect::Layer { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Underlay { .. }
        | Effect::Item { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Aid { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The enclosures whose rows of their own (depth, [`crate::panel::busbar_rails`]) `effect` may change: one changed, or something that
/// stands on it, or that a busbar laid on it joins, was moved, sized or named otherwise. All of them for a setting that names devices or draws pages in another way.
pub(crate) fn in_depth(doc: &Document, effect: &Effect<'_>, out: &mut std::collections::BTreeSet<EnclosureId>) {
    use ecad_model::{ObjectRef, Subject};
    if doc.enclosures().is_empty() && !matches!(effect, Effect::Enclosure { .. }) {
        return;
    }
    match effect {
        Effect::Enclosure { id, .. } => _ = out.insert(*id),
        Effect::PanelItem { before, after, .. } => out.extend(before.iter().chain(after.iter()).map(|it| it.enclosure)),
        Effect::Page { before, after, .. } => out.extend(before.iter().chain(after.iter()).filter_map(|p| p.kind.enclosure())),
        Effect::Rep { before, after, .. } => {
            for r in before.iter().chain(after.iter()) {
                out.extend(doc.pages().get(&r.page).and_then(|p| p.kind.enclosure()));
                if let Subject::Device(d) = r.subject {
                    out.extend(stands_on(doc, d));
                    if matches!(r.form, ecad_model::Form::Footprint(_)) {
                        out.extend(busbar_rails::joining(doc, d));
                    }
                }
            }
        }
        Effect::Device { id, .. } | Effect::Prop { object: ObjectRef::Device(id), .. } => {
            out.extend(stands_on(doc, *id));
            out.extend(busbar_rails::joining(doc, *id));
        }
        // The runs of a busbar say what it lies across.
        Effect::Wire { before, after, .. } => {
            out.extend(before.iter().chain(after.iter()).filter_map(|w| w.busbar).filter_map(|d| stands_on(doc, d)));
        }
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, .. }
        | Effect::Project { .. }
        | Effect::Designation { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. } => out.extend(doc.enclosures().keys()),
        Effect::Prop { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Style { .. }
        | Effect::LoosePart { .. }
        | Effect::Layer { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Underlay { .. }
        | Effect::Item { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Aid { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => {}
    }
}

/// The enclosure device `d` has its footprint on, or lies in as a busbar.
pub(crate) fn stands_on(doc: &Document, d: DeviceId) -> Option<EnclosureId> {
    if let Some((_, it)) = crate::panel::busbar_place(doc, d) {
        return Some(it.enclosure);
    }
    let page = doc.representations_of(ecad_model::Subject::Device(d)).find(|(_, r)| matches!(r.form, ecad_model::Form::Footprint(_)))?.1.page;
    doc.pages().get(&page)?.kind.enclosure()
}

/// What of enclosure `e` meets with its door shut: one row for each two things, and for each that reaches through the door.
pub fn depth_rows(doc: &Document, e: EnclosureId) -> Vec<Check> {
    let Some(enc) = doc.enclosures().get(&e) else { return Vec::new() };
    let solids = depth::solids(doc, e);
    let clashes = depth::clashes(enc, &solids);
    if clashes.is_empty() {
        return Vec::new();
    }
    let page = page_of(doc, e);
    let l = page.and_then(|p| layout(doc, p, enc));
    let runs: BTreeMap<PanelItemId, RunName> = run_names(doc, e).into_iter().collect();
    let run = |id: PanelItemId| runs.get(&id).copied();
    let by = |mm: f64| number_text((mm * 10.0).round() / 10.0, "mm");
    let row = |c: &depth::Clash| {
        let a = solids.get(c.a)?;
        let (object, first) = match a.of {
            Thing::Device(d, _) | Thing::Busbar(d, _) => (Object::Device(d), Fill::own(tag_words(doc, d))),
            Thing::Run(id) => (Object::PanelItem(id), Fill::own(run(id)?.sentence())),
        };
        let said = match c.b {
            Other::Door => Sentence::new("{a} on {face} reaches through the shut door by {by}"),
            Other::Solid(b) => {
                let b = solids.get(b)?;
                let second = match b.of {
                    Thing::Device(d, _) | Thing::Busbar(d, _) => Fill::name(About::Device(d), tag_words(doc, d)),
                    Thing::Run(id) => Fill::name(About::PanelItem(id), run(id)?.lower()),
                };
                // What goes through the door is in it, not on it.
                let said = match b.face {
                    Face::DoorOutside => Sentence::new("{a} on {face} and {b} in the door meet by {by} with the door shut"),
                    Face::DoorInside => {
                        Sentence::new("{a} on {face} and {b} on {other} meet by {by} with the door shut").with("other", face_word(b.face))
                    }
                    _ => Sentence::new("{a} on {face} and {b} on {other} meet by {by}").with("other", face_word(b.face)),
                };
                said.with("b", second)
            }
            // The plate is never what two boxes are compared with.
            Other::Plate => return None,
        };
        let at = l.as_ref().and_then(|l| l.to_page(a.face, a.area.centre()));
        Some(Check {
            kind: Kind::DepthClash,
            page,
            at,
            object,
            said: said.with("a", first).with("face", face_word(a.face)).with("by", by(c.by)),
            fix: None,
        })
    };
    clashes.iter().filter_map(row).collect()
}

/// Every panel layout row of the project.
pub fn checks(doc: &Document) -> Vec<Check> {
    let mut out = Vec::new();
    for (e, enc) in doc.enclosures() {
        enclosure_checks(doc, *e, enc, &mut out);
    }
    loose_and_drawn(doc, &mut out);
    out
}

/// One row per loose part whose part number a drawn run or an enclosure also carries.
fn loose_and_drawn(doc: &Document, out: &mut Vec<Check>) {
    use ecad_model::objects::loose_part::Bom;
    let low = |t: Option<&str>| t.map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty());
    let mut drawn: Vec<(String, Object, Sentence, Option<ecad_model::PageId>)> = Vec::new();
    for (e, enc) in doc.enclosures() {
        let cp = code(doc, enc);
        let page = page_of(doc, *e);
        if let Some(pn) = low(enc.part.manufacturer_part_no()) {
            drawn.push((pn, Object::Enclosure(*e), Sentence::new("{code}'s enclosure").with("code", Fill::own(cp.clone())), page));
        }
        let names = run_names(doc, *e);
        for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == *e) {
            let Some(pn) = crate::panel::run_part(&it.kind).and_then(|p| low(p.manufacturer_part_no())) else { continue };
            let name = names.iter().find(|(i, _)| i == id).map_or_else(|| Sentence::new("a run"), |(_, n)| n.lower());
            drawn.push((pn, Object::PanelItem(*id), Sentence::new("{run} on {code}").with("run", name).with("code", Fill::own(cp.clone())), page));
        }
    }
    if drawn.is_empty() {
        return;
    }
    for p in doc.loose_parts().values() {
        for line in p.bom_lines() {
            let Some(pn) = line.manufacturer_part_no.as_deref().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()) else { continue };
            if let Some((_, object, what, page)) = drawn.iter().find(|(d, ..)| *d == pn) {
                let shown = line.manufacturer_part_no.as_deref().map_or_else(String::new, |t| t.trim().to_string());
                out.push(Check {
                    kind: Kind::LooseAndDrawn,
                    page: *page,
                    at: None,
                    object: *object,
                    said: Sentence::new("Item {item} is also drawn as {what}; the BOM counts both").with("item", shown).with("what", what.clone()),
                    fix: None,
                });
            }
        }
    }
}

fn enclosure_checks(doc: &Document, e: EnclosureId, enc: &Enclosure, out: &mut Vec<Check>) {
    let first = out.len();
    let page = page_of(doc, e);
    let at_page = page.and_then(|p| layout(doc, p, enc));
    let at = |face: Face, r: &Rect| at_page.as_ref().and_then(|l: &FaceLayout| l.to_page(face, r.centre()));
    let cp = code(doc, enc);
    let names = run_names(doc, e);
    let name = |id: PanelItemId| names.iter().find(|(i, _)| *i == id).map_or_else(|| Sentence::new("A run"), |(_, n)| n.sentence());
    let lower = |id: PanelItemId| names.iter().find(|(i, _)| *i == id).map_or_else(|| Sentence::new("a run"), |(_, n)| n.lower());
    let mut row = |kind: Kind, at: Option<Pt>, object: Object, said: Sentence| out.push(Check { kind, page, at, object, said, fix: None });

    if let (Some(p), Some(l)) = (page, at_page.as_ref())
        && !l.fits
    {
        let sheet = ecad_model::document::sheet::sheet_of(doc, p);
        let said = match scale_that_fits(doc, p, enc, l.view) {
            Some(s) => Sentence::new("{code}'s panel does not fit {sheet} at {scale}; use {fit}").with("fit", s.word()),
            None => Sentence::new("{code}'s panel does not fit {sheet} at {scale}"),
        };
        row(
            Kind::PanelTooBig,
            None,
            Object::Enclosure(e),
            said.with("code", Fill::own(cp.clone())).with("sheet", sheet.summary()).with("scale", l.scale.word()),
        );
    }
    // Accepted as typed (a check never refuses), and said here.
    let (plate, size) = (enc.plate, enc.size);
    let over = (plate.width.0 - size.width.0).max(plate.height.0 - size.height.0);
    if over > -1e-6 {
        let mm = |v: f64| number_text(v, "");
        let said = if over > 1e-6 {
            Sentence::new("{code}'s mounting plate {pw} \u{d7} {ph} is bigger than the enclosure {ew} \u{d7} {eh}")
        } else {
            Sentence::new("{code}'s mounting plate {pw} \u{d7} {ph} is as large as the enclosure {ew} \u{d7} {eh}")
        };
        let said = said
            .with("code", Fill::own(cp.clone()))
            .with("pw", mm(plate.width.0))
            .with("ph", mm(plate.height.0))
            .with("ew", mm(size.width.0))
            .with("eh", mm(size.height.0));
        row(Kind::PlateTooBig, None, Object::Enclosure(e), said);
    }

    let items: Vec<(PanelItemId, &ecad_model::PanelItem)> =
        doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).map(|(k, v)| (*k, v)).collect();
    for (id, it) in &items {
        let Some(face) = enc.face(it.face) else {
            row(
                Kind::OffFace,
                None,
                Object::PanelItem(*id),
                Sentence::new("{what} is on {face}, which {code} no longer has")
                    .with("what", name(*id))
                    .with("face", face_word(it.face))
                    .with("code", Fill::own(cp.clone())),
            );
            continue;
        };
        if let Some(r) = item_rect(&it.kind) {
            let past = r.past(face);
            if past > SAME_MM {
                let what = match it.kind {
                    PanelItemKind::CutOut { .. } => Sentence::new("A cut-out"),
                    _ => name(*id),
                };
                row(
                    Kind::OffFace,
                    at(it.face, &r),
                    Object::PanelItem(*id),
                    Sentence::new("{what} is off {face} by {past}")
                        .with("what", what)
                        .with("face", face_word(it.face))
                        .with("past", number_text(past, "mm")),
                );
            }
        }
        if let PanelItemKind::Rail { .. } = it.kind
            && let Some(u) = rail_use(doc, *id)
            && u.is_full()
        {
            let r = item_rect(&it.kind);
            row(
                Kind::RailFull,
                r.and_then(|r| at(it.face, &r)),
                Object::PanelItem(*id),
                Sentence::new("{run} on {code}: {used} of {length} used")
                    .with("run", name(*id))
                    .with("code", Fill::own(cp.clone()))
                    .with("used", number_text(u.used.round(), ""))
                    .with("length", number_text(u.length, "mm")),
            );
        }
        if let PanelItemKind::Dimension { a, b, .. } = &it.kind
            && [a, b].into_iter().any(|x| !anchor_exists(doc, x))
        {
            let said = match page {
                Some(p) => {
                    Sentence::new("A dimension on page {page} lost its end").with("page", Fill::own(crate::references::cables::page_number(doc, p)))
                }
                None => Sentence::new("A dimension lost its end"),
            };
            row(Kind::DimensionOrphan, None, Object::PanelItem(*id), said);
        }
        if let (Some(bar), Some(span)) = (it.busbar(), crate::panel::busbar_span(doc, it).filter(|s| s.unsized_bar)) {
            let said = Sentence::new("{tag} has no size; drawn {w} \u{d7} {h}")
                .with("tag", Fill::own(tag_words(doc, bar)))
                .with("w", Fill::number(span.bar.width().round()))
                .with("h", Fill::number(span.bar.height().round()));
            row(Kind::NoSize, at(it.face, &span.bar), Object::Device(bar), said);
        }
        if let PanelItemKind::Busbar { device, rail, ends, .. } = &it.kind
            && crate::panel::busbar_span(doc, it).is_none()
        {
            let said = match ends {
                BusbarEnds::Auto => Sentence::new("{bar} on {code} is not drawn: none of its runs is on a device on its rail"),
                BusbarEnds::Between { from, to } => {
                    let off = [*from, *to].into_iter().find(|d| crate::panel::footprint_of(doc, *d).is_none_or(|f| f.place.rail != Some(*rail)));
                    let tag = off.map_or_else(String::new, |d| tag_words(doc, d));
                    Sentence::new("{bar} on {code} is not drawn: {tag} is not on its rail").with("tag", Fill::names(off.map(About::Device), tag))
                }
            };
            let said = said.with("bar", Fill::name(About::Device(*device), tag_words(doc, *device))).with("code", Fill::own(cp.clone()));
            row(Kind::BusbarOffRail, None, Object::PanelItem(*id), said);
        }
    }

    let placed: Vec<(Footprint, Rect)> = footprints(doc, e)
        .into_iter()
        .map(|f| {
            let area = footprint_area(doc, &f);
            (f, area)
        })
        .collect();
    for (i, (f, r)) in placed.iter().enumerate() {
        let tag = tag_words(doc, f.device);
        let here = at(f.place.face, r);
        if let Some(face) = enc.face(f.place.face) {
            let past = r.past(face);
            if past > SAME_MM {
                row(
                    Kind::OffFace,
                    here,
                    Object::Device(f.device),
                    Sentence::new("{tag} is off {face} by {past}")
                        .with("tag", Fill::own(tag.clone()))
                        .with("face", face_word(f.place.face))
                        .with("past", number_text(past, "mm")),
                );
            }
        } else {
            row(
                Kind::OffFace,
                None,
                Object::Device(f.device),
                Sentence::new("{tag} is on {face}, which {code} no longer has")
                    .with("tag", Fill::own(tag.clone()))
                    .with("face", face_word(f.place.face))
                    .with("code", Fill::own(cp.clone())),
            );
        }
        let size = footprint_size(doc, f.device);
        if size.placeholder {
            row(
                Kind::NoSize,
                here,
                Object::Device(f.device),
                Sentence::new("{tag} has no size; drawn {w} \u{d7} {h}")
                    .with("tag", Fill::own(tag.clone()))
                    .with("w", Fill::number(size.size.width.0))
                    .with("h", Fill::number(size.size.height.0)),
            );
        }
        if doc.devices().contains_key(&f.device) && crate::panel::enclosure_of(doc, f.device) != Some(e) {
            let other = crate::locations::location_id(doc, f.device)
                .and_then(|l| doc.project().location_designation(l))
                .map_or(Fill::own(Fill::Word("no location")), Fill::own);
            row(
                Kind::FootprintLocation,
                here,
                Object::Device(f.device),
                Sentence::new("{tag} is in {other} but placed on {code}'s panel")
                    .with("tag", Fill::own(tag.clone()))
                    .with("other", other)
                    .with("code", Fill::own(cp.clone()))
                    .also(Fill::names(crate::locations::location_id(doc, f.device).map(About::Location), "")),
            );
        }
        for (g, s) in placed.iter().skip(i + 1) {
            if g.place.face != f.place.face || !r.overlaps(s) {
                continue;
            }
            let other = tag_words(doc, g.device);
            match (f.place.rail, g.place.rail) {
                (Some(a), Some(b)) if a == b => row(
                    Kind::RailOverlap,
                    here,
                    Object::Device(f.device),
                    Sentence::new("{tag} and {other} overlap on {run}")
                        .with("tag", Fill::own(tag.clone()))
                        .with("other", Fill::name(About::Device(g.device), other))
                        .with("run", lower(a))
                        .also(Fill::name(About::PanelItem(a), "")),
                ),
                // One before the other in 3D: seen from the front they overlap, and nothing meets.
                _ if crate::panel::from_3d::rows::clear_in_depth(&f.place, &g.place) => {}
                _ => row(
                    Kind::FootprintOverlap,
                    here,
                    Object::Device(f.device),
                    Sentence::new("{tag} overlaps {other}")
                        .with("tag", Fill::own(tag.clone()))
                        .with("other", Fill::name(About::Device(g.device), other)),
                ),
            }
        }
        for (id, it) in &items {
            let is_run = matches!(it.kind, PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. });
            if !is_run || it.face != f.place.face || f.place.rail == Some(*id) {
                continue;
            }
            if item_rect(&it.kind).is_some_and(|s| r.overlaps(&s)) {
                row(
                    Kind::FootprintOverlap,
                    here,
                    Object::Device(f.device),
                    Sentence::new("{tag} overlaps {run}")
                        .with("tag", Fill::own(tag.clone()))
                        .with("run", lower(*id))
                        .also(Fill::name(About::PanelItem(*id), "")),
                );
            }
        }
    }

    let left = to_place(doc, e).len();
    if left > 0 {
        let said = if left == 1 {
            Sentence::new("{code}: 1 device not in panel yet")
        } else {
            Sentence::new("{code}: {n} devices not in panel yet").with("n", left)
        };
        row(Kind::NotInPanel, None, Object::Enclosure(e), said.with("code", Fill::own(cp.clone())));
    }
    for c in out.iter_mut().skip(first) {
        c.fix = fix_of(doc, c, page, enc).map(Fix::Panel);
    }
    not_shown(doc, e, enc, page, out);
}

/// What is on a face of an enclosure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OnFace {
    pub devices: usize,
    /// Rails, trunking runs, dimensions and busbars.
    pub items: usize,
    /// Cut-outs and fitted plates, which are seen from both sides.
    pub cut_outs: usize,
}

/// What is on each face of enclosure `e` that has something.
pub fn on_faces(doc: &Document, e: EnclosureId) -> BTreeMap<Face, OnFace> {
    let mut on: BTreeMap<Face, OnFace> = BTreeMap::new();
    for f in footprints(doc, e) {
        on.entry(f.place.face).or_default().devices += 1;
    }
    for it in doc.panel_items().values().filter(|it| it.enclosure == e) {
        let n = on.entry(it.face).or_default();
        *(if matches!(it.kind, PanelItemKind::CutOut { .. } | PanelItemKind::FittedPlate { .. }) { &mut n.cut_outs } else { &mut n.items }) += 1;
    }
    on
}

/// The faces of enclosure `e` that have something no page of it shows, with what is on each. A cut-out and a fitted plate are
/// seen from both sides, so one is shown where the other side is.
pub fn faces_not_shown(doc: &Document, e: EnclosureId, enc: &Enclosure) -> Vec<(Face, OnFace)> {
    let views: Vec<PanelView> = crate::panel::pages_of(doc, e)
        .filter_map(|p| match doc.pages().get(&p)?.kind {
            ecad_model::PageKind::PanelLayout { view, .. } => Some(view),
            _ => None,
        })
        .collect();
    let shown = |f: Face| views.iter().any(|v| v.shows_face(f));
    let seen_through = |f: Face, on: &OnFace| on.devices + on.items == 0 && f.other_side().is_some_and(shown);
    on_faces(doc, e).into_iter().filter(|(f, on)| enc.face(*f).is_some() && !shown(*f) && !seen_through(*f, on)).collect()
}

/// One row for each face with something on it that no page shows. An enclosure with no overview page has none: nothing of it is drawn.
fn not_shown(doc: &Document, e: EnclosureId, enc: &Enclosure, page: Option<PageId>, out: &mut Vec<Check>) {
    let Some(page) = page else { return };
    for (face, on) in faces_not_shown(doc, e, enc) {
        let said = match (on.devices, on.items + on.cut_outs) {
            (1, 0) => Sentence::new("{code}: 1 device on {face} is on no page"),
            (0, 1) => Sentence::new("{code}: 1 item on {face} is on no page"),
            (0, _) => Sentence::new("{code}: {items} items on {face} are on no page"),
            (_, 0) => Sentence::new("{code}: {n} devices on {face} are on no page"),
            _ => Sentence::new("{code}: {n} devices and {items} items on {face} are on no page"),
        };
        // Known by the enclosure and the face: one more device there is no other finding.
        let count = |n: usize| Fill::own(n.to_string());
        out.push(Check {
            kind: Kind::FaceNotShown,
            page: Some(page),
            at: None,
            object: Object::Enclosure(e),
            said: said
                .with("code", Fill::own(code(doc, enc)))
                .with("n", count(on.devices))
                .with("items", count(on.items + on.cut_outs))
                .with("face", face_word(face)),
            fix: Some(Fix::Panel(PanelFix::ShowFace(page, face))),
        });
    }
}

/// The fix of panel row `c` on enclosure `enc`'s `page`, if it has one.
fn fix_of(doc: &Document, c: &Check, page: Option<PageId>, enc: &Enclosure) -> Option<PanelFix> {
    match (c.kind, c.object) {
        (Kind::PanelTooBig, _) => page.and_then(|p| {
            let l = layout(doc, p, enc)?;
            scale_that_fits(doc, p, enc, l.view).map(|s| PanelFix::UseScale(p, s))
        }),
        (Kind::DimensionOrphan, Object::PanelItem(id)) => Some(PanelFix::Delete(id)),
        (Kind::BusbarOffRail, Object::PanelItem(id)) => Some(PanelFix::Delete(id)),
        (Kind::FootprintLocation, Object::Device(d)) => Some(PanelFix::FootprintLocation(d)),
        (Kind::RailOverlap, Object::Device(d)) => crate::panel::footprint_of(doc, d).and_then(|f| f.place.rail).map(PanelFix::CloseUp),
        _ => None,
    }
}

/// A panel row's fix: each button runs one command, one transaction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PanelFix {
    /// **Close up** the footprints on a rail (`closeup`).
    CloseUp(PanelItemId),
    /// **Use 1:5**: the page's scale that fits (`pageprops scale`).
    UseScale(PageId, Scale),
    /// **Move to this panel** (the enclosure's location: `panelmove` by nothing with `location: move`) or
    /// **Remove from panel** (`removefootprint`).
    FootprintLocation(DeviceId),
    /// **Delete** the dimension (`deletepanelitem`).
    Delete(PanelItemId),
    /// **Show it on page 5**: the face joins the views of the page (`pageprops show`).
    ShowFace(PageId, Face),
}

impl PanelFix {
    /// The buttons' words.
    pub fn labels(self) -> Vec<String> {
        match self {
            PanelFix::CloseUp(_) => vec!["Close up".into()],
            PanelFix::UseScale(_, s) => vec![format!("Use {}", s.word())],
            PanelFix::FootprintLocation(_) => vec!["Move to this panel".into(), "Remove from panel".into()],
            PanelFix::Delete(_) => vec!["Delete".into()],
            PanelFix::ShowFace(..) => vec!["Show it on the layout page".into()],
        }
    }

    /// The command and parameters of button `k` (one transaction); `None` past the last button.
    pub fn command(self, k: usize) -> Option<(&'static str, serde_json::Value)> {
        use serde_json::json;
        Some(match (self, k) {
            (PanelFix::CloseUp(r), 0) => ("closeup", json!({"item": r.hex()})),
            (PanelFix::UseScale(p, s), 0) => ("pageprops", json!({"page": p.hex(), "scale": s.word()})),
            (PanelFix::FootprintLocation(d), 0) => ("panelmove", json!({"device": d.hex(), "by": [0, 0], "location": "move"})),
            (PanelFix::FootprintLocation(d), 1) => ("removefootprint", json!({"device": d.hex()})),
            (PanelFix::Delete(r), 0) => ("deletepanelitem", json!({"item": r.hex()})),
            (PanelFix::ShowFace(p, f), 0) => ("pageprops", json!({"page": p.hex(), "show": [f.word()]})),
            _ => return None,
        })
    }

    /// Button `k` as one command line (the Checks panel runs it through the command path).
    pub fn line(self, k: usize) -> Option<String> {
        self.command(k).map(|(c, p)| format!("{c} {p}"))
    }
}

/// Whether what anchor `a` names still exists.
fn anchor_exists(doc: &Document, a: &Anchor) -> bool {
    match a {
        Anchor::Face { .. } => true,
        Anchor::Item { item, .. } => doc.panel_items().contains_key(item),
        Anchor::Footprint { rep, .. } => doc.representations().contains_key(rep),
    }
}

/// One row per note a panel layout page has no room for (`crate::panel::notes`), on that page.
fn note_rows(doc: &Document, look: &dyn ecad_model::look::Look, out: &mut Vec<Check>) {
    for (item, page) in crate::panel::notes::not_shown(doc, look) {
        let Some(it) = doc.panel_items().get(&item) else { continue };
        let name = crate::panel::commands::item_name(doc, item, it);
        let cp = doc.enclosures().get(&it.enclosure).map_or_else(String::new, |e| code(doc, e));
        out.push(Check {
            kind: Kind::PanelNoteNotShown,
            page: Some(page),
            at: None,
            object: Object::PanelItem(item),
            said: Sentence::new("The note of the {item} on {code} does not fit this page; shorten it or the notes above it")
                .with("item", name)
                .with("code", Fill::own(cp)),
            fix: None,
        });
    }
}
