//! The panel layout's Checks rows, worked out from scratch for every enclosure: rails too full or with
//! footprints overlapping, trunking fill over its limit or with no data, anything off its face,
//! footprints overlapping each other or a run, a footprint whose device is in another enclosure or in none, a placed
//! device with no size, devices still to place, faces too big for the sheet, a mounting plate bigger than its
//! enclosure, dimensions that lost an end, busbars whose device left their rail, notes a page has no room for,
//! loose parts that carry the part number of something drawn (counted twice on the BOM), and drawings
//! from 3D out of date or naming devices the project lacks.
//!
//! # Semantics
//! - Rails and trunking runs are named by their number on their enclosure (`Rail 2 on +CP1`): their
//!   place among the enclosure's runs of their kind, from 1, as they lie: the plate's before the door's, then
//!   top to bottom (by their top edge), then left to right.
//! - Two footprints on one rail that overlap are `rail-overlap`; any other overlap of two footprints,
//!   or of a footprint and a run other than its own rail, is `footprint-overlap`. Reaching into each other by up to
//!   [`BUTTED_MM`](crate::panel::geometry::BUTTED_MM) is standing side by side. Two footprints from 3D of which one stands
//!   clear before the other are no overlap.
//! - A thing is off its face when it reaches past it by more than [`SAME_MM`]: a maker's model is some thousandths of a millimetre
//!   longer than its catalogue says.
//! - A row points at the footprint, run or face on the enclosure's page.
//! - Devices still to place are one row per enclosure; the release check counts it as a warning.
//! - A loose part's part number is compared with drawn runs' and enclosures' without case, one row per
//!   loose part, naming the first drawn thing that shares it.
//! - A drawing from 3D's rows are on its page: one `underlay-out-of-date` row, and one
//!   `underlay-unknown-device` row per device its map names that the project lacks. Whether its files changed
//!   or went is read from disk, so it is its page's status, not a row here.

use ecad_model::Pt;
use ecad_model::geometry::units::number_text;
use ecad_model::objects::panel::{Anchor, Face, PanelItemKind, Scale};
use ecad_model::{DeviceId, Document, Enclosure, EnclosureId, PageId, PanelItemId, Word};

use crate::checks::{About, Check, CheckSource, Fill, Fix, Key, Kind, Object, Scope, Sentence};
use crate::devices::tags::tag_words;
use crate::panel::geometry::{Rect, item_rect};
use crate::panel::layout::{FaceLayout, layout, scale_that_fits};
use crate::panel::underlay::SAME_MM;
use crate::panel::{Footprint, footprint_area, footprint_size, footprints, page_of, rail_use, to_place};
use ecad_model::document::effect::Effect;

/// The location code of enclosure `enc` (`+CP1`).
pub fn code(doc: &Document, enc: &Enclosure) -> String {
    doc.project().location_designation(enc.location).unwrap_or_else(|| enc.location.short())
}

pub(crate) fn face_word(face: Face) -> Fill {
    match face {
        Face::Plate => Fill::Word("the plate"),
        Face::Door => Fill::Word("the door"),
    }
}

/// A rail or trunking run by its number on its enclosure (`Rail 2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunName {
    Rail(usize),
    Trunking(usize),
}

impl RunName {
    /// `Rail 2`, `Trunking 1`, as a sentence of its own.
    pub fn sentence(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("Rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("Trunking {n}").with("n", Fill::own(n.to_string())),
        }
    }

    /// `rail 2`, `trunking 1`: in the middle of a sentence.
    pub fn lower(self) -> Sentence {
        match self {
            RunName::Rail(n) => Sentence::new("rail {n}").with("n", Fill::own(n.to_string())),
            RunName::Trunking(n) => Sentence::new("trunking {n}").with("n", Fill::own(n.to_string())),
        }
    }
}

/// The number of each rail and each trunking run of enclosure `e` (`Rail 2`), in English.
pub fn run_numbers(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, String)> {
    run_names(doc, e).into_iter().map(|(id, n)| (id, n.sentence().english())).collect()
}

/// The number of each rail and each trunking run of enclosure `e`: the plate's before the door's,
/// then top to bottom, then left to right; ID order only between runs at the same place.
pub fn run_names(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, RunName)> {
    let mut items: Vec<_> = doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).collect();
    // Higher on the face first (face millimetres grow upwards), then further left.
    let place = |kind: &PanelItemKind| item_rect(kind).map_or((0.0, 0.0), |r| (-r.y1, r.x0));
    items.sort_by(|(_, a), (_, b)| {
        let (pa, pb) = (place(&a.kind), place(&b.kind));
        (a.face == Face::Door).cmp(&(b.face == Face::Door)).then(pa.0.total_cmp(&pb.0)).then(pa.1.total_cmp(&pb.1))
    });
    let (mut rails, mut runs) = (0, 0);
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
/// device (its size, mounting, location), a wire or connection point (fill), the project's lists, a
/// standard or project value, or a loose part (its part number). Nothing else does. A project with no enclosure has no rows, so any of
/// these costs nothing there.
pub(crate) fn touches(doc: &Document, effect: &Effect<'_>) -> bool {
    if doc.enclosures().is_empty() && !matches!(effect, Effect::Enclosure { .. }) {
        return false;
    }
    match effect {
        Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Page { .. }
        | Effect::Rep { .. }
        | Effect::Device { .. }
        | Effect::Wire { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::Style { .. }
        | Effect::LoosePart { .. } => true,
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Aid { .. }
        | Effect::Image { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// Every panel layout row of the project (the drawings from 3D's rows are [`UnderlayRows`]).
pub fn checks(doc: &Document) -> Vec<Check> {
    let mut out = Vec::new();
    for (e, enc) in doc.enclosures() {
        enclosure_checks(doc, *e, enc, &mut out);
    }
    loose_and_drawn(doc, &mut out);
    out
}

/// The rows of the drawings from 3D as a whole-project source, kept on their pages though a plain page has
/// checks off, and rebuilt when a commit reaches the panel rows.
pub(crate) struct UnderlayRows;

impl CheckSource for UnderlayRows {
    fn key(&self) -> Key {
        Key::Underlays
    }
    fn touched(&self, scope: &Scope) -> bool {
        scope.panel
    }
    fn kept_on_pages_off(&self) -> bool {
        true
    }
    fn checks(&self, doc: &Document, _registry: &ecad_model::registry::data::Registry, _look: &dyn ecad_model::look::Look) -> Vec<Check> {
        let mut out = Vec::new();
        underlay_rows(doc, &mut out);
        out
    }
}

/// The rows of the drawings from 3D: out of date or given another size or part in 3D (a move there is the usual way), and each device a map names that the project lacks.
fn underlay_rows(doc: &Document, out: &mut Vec<Check>) {
    use crate::panel::underlay::{Status, status, unknown_devices};
    for u in doc.underlays().values() {
        let Some(map) = &u.map else { continue };
        // A panel that took a drawing from 3D has the rows of that ([`crate::panel::from_3d`]) and not these.
        if u.enclosure.and_then(|e| doc.enclosures().get(&e)).is_some_and(|e| e.in_3d.is_some()) {
            continue;
        }
        let row = |kind: Kind, said: Sentence| Check { kind, page: Some(u.page), at: None, object: Object::None, said, fix: None };
        let now = status(doc, u, None);
        if let Status::OutOfDate { .. } | Status::EnclosureGone | Status::Differs { moved_only: false, .. } = now {
            let cp = u.enclosure.and_then(|e| doc.enclosures().get(&e)).map_or_else(String::new, |e| code(doc, e));
            // Which side is right is the person's to say when it was changed in 3D, so nothing is asked for.
            let said = match now {
                Status::Differs { .. } => Sentence::new("{code}'s drawing from 3D: {status}"),
                _ => Sentence::new("{code}'s drawing from 3D: {status}; export again"),
            };
            out.push(row(Kind::UnderlayOutOfDate, said.with("code", Fill::own(cp)).with("status", now.sentence(map.made_by.as_ref()))));
        }
        for (_, tag) in unknown_devices(doc, map) {
            out.push(row(
                Kind::UnderlayUnknownDevice,
                Sentence::new("The drawing from 3D names {tag}, which is not in the project").with("tag", tag),
            ));
        }
    }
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
        let said = match scale_that_fits(doc, p, enc) {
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
    if plate.width.0 > size.width.0 + 1e-6 || plate.height.0 > size.height.0 + 1e-6 {
        let mm = |v: f64| number_text(v, "");
        let said = Sentence::new("{code}'s mounting plate {pw} \u{d7} {ph} is bigger than the enclosure {ew} \u{d7} {eh}")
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
        if let PanelItemKind::Busbar { rail, from, to, .. } = &it.kind
            && crate::panel::busbar_span(doc, it).is_none()
        {
            let off = [*from, *to].into_iter().find(|d| crate::panel::footprint_of(doc, *d).is_none_or(|f| f.place.rail != Some(*rail)));
            let tag = off.map_or_else(String::new, |d| tag_words(doc, d));
            let said = Sentence::new("A busbar on {code} is not drawn: {tag} is not on its rail")
                .with("code", Fill::own(cp.clone()))
                .with("tag", Fill::names(off.map(About::Device), tag));
            row(Kind::BusbarOffRail, None, Object::PanelItem(*id), said);
        }
    }

    let mut suggested: Vec<(PanelItemId, (f64, f64))> = Vec::new();
    for f in crate::panel::fill::fills(doc, e) {
        let r = items.iter().find(|(i, _)| *i == f.run).and_then(|(_, it)| item_rect(&it.kind).and_then(|r| at(it.face, &r)));
        if !f.missing.is_empty() {
            let sizes: Vec<&str> = f.missing.iter().map(String::as_str).collect();
            row(
                Kind::TrunkingFillNoData,
                r,
                Object::PanelItem(f.run),
                Sentence::new("{run} on {location}: no outer diameter for {sizes} mm\u{b2}")
                    .with("run", name(f.run))
                    .with("location", Fill::own(cp.clone()))
                    .with("sizes", sizes.join(", ")),
            );
        } else if f.is_over()
            && let Some(p) = f.percent
        {
            suggested.extend(f.suggested.map(|wd| (f.run, wd)));
            let said = match f.suggested {
                Some((w, d)) => Sentence::new("{run} on {code}: {p} % of {limit} %; use {w} \u{d7} {d}")
                    .with("w", number_text(w, ""))
                    .with("d", number_text(d, "")),
                None => Sentence::new("{run} on {code}: {p} % of {limit} %"),
            };
            row(
                Kind::TrunkingFill,
                r,
                Object::PanelItem(f.run),
                said.with("run", name(f.run)).with("code", Fill::own(cp.clone())).with("p", p).with("limit", number_text(f.limit, "")),
            );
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
        c.fix = fix_of(doc, c, page, enc, &suggested).map(Fix::Panel);
    }
}

/// The fix of panel row `c` on enclosure `enc`'s `page`, if it has one.
fn fix_of(doc: &Document, c: &Check, page: Option<PageId>, enc: &Enclosure, suggested: &[(PanelItemId, (f64, f64))]) -> Option<PanelFix> {
    match (c.kind, c.object) {
        (Kind::PanelTooBig, _) => page.and_then(|p| scale_that_fits(doc, p, enc).map(|s| PanelFix::UseScale(p, s))),
        (Kind::DimensionOrphan, Object::PanelItem(id)) => Some(PanelFix::Delete(id)),
        (Kind::BusbarOffRail, Object::PanelItem(id)) => Some(PanelFix::Delete(id)),
        (Kind::TrunkingFill, Object::PanelItem(id)) => suggested.iter().find(|(r, _)| *r == id).map(|(_, (w, d))| PanelFix::UseSize(id, *w, *d)),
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
    /// **Use 60 × 100**: the trunking run's suggested size (`trunking size`).
    UseSize(PanelItemId, f64, f64),
    /// **Use 1:5**: the page's scale that fits (`pageprops scale`).
    UseScale(PageId, Scale),
    /// **Move to this panel** (the enclosure's location: `panelmove` by nothing with `location: move`) or
    /// **Remove from panel** (`removefootprint`).
    FootprintLocation(DeviceId),
    /// **Delete** the dimension (`deletepanelitem`).
    Delete(PanelItemId),
}

impl PanelFix {
    /// The buttons' words.
    pub fn labels(self) -> Vec<String> {
        match self {
            PanelFix::CloseUp(_) => vec!["Close up".into()],
            PanelFix::UseSize(_, w, d) => vec![format!("Use {} \u{d7} {}", number_text(w, ""), number_text(d, ""))],
            PanelFix::UseScale(_, s) => vec![format!("Use {}", s.word())],
            PanelFix::FootprintLocation(_) => vec!["Move to this panel".into(), "Remove from panel".into()],
            PanelFix::Delete(_) => vec!["Delete".into()],
        }
    }

    /// The command and parameters of button `k` (one transaction); `None` past the last button.
    pub fn command(self, k: usize) -> Option<(&'static str, serde_json::Value)> {
        use serde_json::json;
        Some(match (self, k) {
            (PanelFix::CloseUp(r), 0) => ("closeup", json!({"item": r.hex()})),
            (PanelFix::UseSize(r, w, d), 0) => ("trunking", json!({"item": r.hex(), "size": format!("{w}x{d}")})),
            (PanelFix::UseScale(p, s), 0) => ("pageprops", json!({"page": p.hex(), "scale": s.word()})),
            (PanelFix::FootprintLocation(d), 0) => ("panelmove", json!({"device": d.hex(), "by": [0, 0], "location": "move"})),
            (PanelFix::FootprintLocation(d), 1) => ("removefootprint", json!({"device": d.hex()})),
            (PanelFix::Delete(r), 0) => ("deletepanelitem", json!({"item": r.hex()})),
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
