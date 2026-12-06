//! The panel layout's Checks rows, worked out from scratch for every enclosure: rails too full or with
//! footprints overlapping, trunking fill over its limit or with no data, anything off its face,
//! footprints overlapping each other or a run, a footprint whose device has another location, a placed
//! device with no size, devices still to place, faces too big for the sheet, a mounting plate bigger than its
//! enclosure, dimensions that lost an end, loose parts that carry the part number of something drawn (counted
//! twice on the BOM), and drawings from 3D out of date or naming devices the project lacks.
//!
//! # Semantics
//! - Rails and trunking runs are named by their number on their enclosure (`Rail 2 on +CP1`): their
//!   place among the enclosure's runs of their kind, from 1, as they lie: the plate's before the door's, then
//!   top to bottom (by their top edge), then left to right.
//! - Two footprints on one rail that overlap are `rail-overlap`; any other overlap of two footprints,
//!   or of a footprint and a run other than its own rail, is `footprint-overlap`.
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

use crate::checks::{Check, CheckSource, Fix, Key, Kind, Object, Scope};
use crate::devices::tags::tag_words;
use crate::panel::geometry::{Rect, item_rect};
use crate::panel::layout::{FaceLayout, layout, scale_that_fits};
use crate::panel::{Footprint, footprint_area, footprint_size, footprints, page_of, rail_use, to_place};
use ecad_model::document::effect::Effect;

/// The location code of enclosure `enc` (`+CP1`).
pub fn code(doc: &Document, enc: &Enclosure) -> String {
    doc.project().location(enc.location).map_or_else(|| enc.location.short(), |l| l.code.to_string())
}

fn face_word(face: Face) -> &'static str {
    match face {
        Face::Plate => "the plate",
        Face::Door => "the door",
    }
}

/// The number of each rail and each trunking run of enclosure `e` (`Rail 2`): the plate's before the door's,
/// then top to bottom, then left to right; ID order only between runs at the same place.
pub fn run_numbers(doc: &Document, e: EnclosureId) -> Vec<(PanelItemId, String)> {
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
                out.push((*id, format!("Rail {rails}")));
            }
            PanelItemKind::Trunking { .. } => {
                runs += 1;
                out.push((*id, format!("Trunking {runs}")));
            }
            PanelItemKind::CutOut { .. } | PanelItemKind::Dimension { .. } => {}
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
    fn checks(&self, doc: &Document, _registry: &ecad_model::registry::data::Registry, _look: &dyn ecad_model::look::Look) -> Vec<Check> {
        checks(doc)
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
        | Effect::Project { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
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

/// The rows of the drawings from 3D: out of date, and each device a map names that the project lacks.
fn underlay_rows(doc: &Document, out: &mut Vec<Check>) {
    use crate::panel::underlay::{Status, status, unknown_devices};
    for u in doc.underlays().values() {
        let Some(map) = &u.map else { continue };
        let row = |kind: Kind, which: String| Check { kind, page: Some(u.page), at: None, object: Object::None, which, fix: None };
        let words = |s: &Status| s.words(map.made_by.as_ref());
        if let s @ (Status::OutOfDate { .. } | Status::EnclosureGone) = status(doc, u, None) {
            let cp = u.enclosure.and_then(|e| doc.enclosures().get(&e)).map_or_else(String::new, |e| code(doc, e));
            out.push(row(Kind::UnderlayOutOfDate, format!("{cp}'s drawing from 3D: {}; export again", words(&s))));
        }
        for (_, tag) in unknown_devices(doc, map) {
            out.push(row(Kind::UnderlayUnknownDevice, format!("The drawing from 3D names {tag}, which is not in the project")));
        }
    }
}

/// One row per loose part whose part number a drawn run or an enclosure also carries.
fn loose_and_drawn(doc: &Document, out: &mut Vec<Check>) {
    use ecad_model::objects::loose_part::Bom;
    let low = |t: Option<&ecad_model::objects::devices::PartText>| t.map(|t| t.as_str().trim().to_lowercase()).filter(|t| !t.is_empty());
    let mut drawn: Vec<(String, Object, String, Option<ecad_model::PageId>)> = Vec::new();
    for (e, enc) in doc.enclosures() {
        let cp = code(doc, enc);
        let page = page_of(doc, *e);
        if let Some(pn) = low(enc.part.part_number.as_ref()) {
            drawn.push((pn, Object::Enclosure(*e), format!("{cp}'s enclosure"), page));
        }
        let names = run_numbers(doc, *e);
        for (id, it) in doc.panel_items().iter().filter(|(_, it)| it.enclosure == *e) {
            let Some(pn) = crate::panel::run_part(&it.kind).and_then(|p| low(p.part_number.as_ref())) else { continue };
            let name = names.iter().find(|(i, _)| i == id).map_or_else(|| "a run".to_string(), |(_, n)| n.to_lowercase());
            drawn.push((pn, Object::PanelItem(*id), format!("{name} on {cp}"), page));
        }
    }
    if drawn.is_empty() {
        return;
    }
    for p in doc.loose_parts().values() {
        for line in p.bom_lines() {
            let Some(pn) = line.part_number.as_deref().map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty()) else { continue };
            if let Some((_, object, what, page)) = drawn.iter().find(|(d, ..)| *d == pn) {
                let shown = line.part_number.as_deref().map_or_else(String::new, |t| t.trim().to_string());
                out.push(Check {
                    kind: Kind::LooseAndDrawn,
                    page: *page,
                    at: None,
                    object: *object,
                    which: format!("Item {shown} is also drawn as {what}; the BOM counts both"),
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
    let names = run_numbers(doc, e);
    let name = |id: PanelItemId| names.iter().find(|(i, _)| *i == id).map_or_else(|| "A run".to_string(), |(_, n)| n.clone());
    let mut row = |kind: Kind, at: Option<Pt>, object: Object, which: String| out.push(Check { kind, page, at, object, which, fix: None });

    if let (Some(p), Some(l)) = (page, at_page.as_ref())
        && !l.fits
    {
        let sheet = ecad_model::document::sheet::sheet_of(doc, p);
        let fit = scale_that_fits(doc, p, enc).map_or_else(String::new, |s| format!("; use {}", s.word()));
        row(Kind::PanelTooBig, None, Object::Enclosure(e), format!("{cp}'s panel does not fit {} at {}{fit}", sheet.summary(), l.scale.word()));
    }
    // Accepted as typed (a check never refuses), and said here.
    let (plate, size) = (enc.plate, enc.size);
    if plate.width.0 > size.width.0 + 1e-6 || plate.height.0 > size.height.0 + 1e-6 {
        let mm = |v: f64| number_text(v, "");
        let which = format!(
            "{cp}'s mounting plate {} \u{d7} {} is bigger than the enclosure {} \u{d7} {}",
            mm(plate.width.0),
            mm(plate.height.0),
            mm(size.width.0),
            mm(size.height.0)
        );
        row(Kind::PlateTooBig, None, Object::Enclosure(e), which);
    }

    let items: Vec<(PanelItemId, &ecad_model::PanelItem)> =
        doc.panel_items().iter().filter(|(_, it)| it.enclosure == e).map(|(k, v)| (*k, v)).collect();
    for (id, it) in &items {
        let Some(face) = enc.face(it.face) else {
            row(Kind::OffFace, None, Object::PanelItem(*id), format!("{} is on the {}, which {cp} no longer has", name(*id), face_word(it.face)));
            continue;
        };
        if let Some(r) = item_rect(&it.kind) {
            let past = r.past(face);
            if past > 1e-6 {
                let what = match it.kind {
                    PanelItemKind::CutOut { .. } => "A cut-out".to_string(),
                    _ => name(*id),
                };
                row(
                    Kind::OffFace,
                    at(it.face, &r),
                    Object::PanelItem(*id),
                    format!("{what} is off {} by {}", face_word(it.face), number_text(past, "mm")),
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
                format!("{} on {cp}: {} of {} used", name(*id), number_text(u.used.round(), ""), number_text(u.length, "mm")),
            );
        }
        if let PanelItemKind::Dimension { a, b, .. } = &it.kind
            && [a, b].into_iter().any(|x| !anchor_exists(doc, x))
        {
            let on = page.map_or_else(String::new, |p| format!(" on {}", crate::references::cables::page_words(doc, p)));
            row(Kind::DimensionOrphan, None, Object::PanelItem(*id), format!("A dimension{on} lost its end"));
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
                format!("{} on {cp}: no outer diameter for {} mm\u{b2}", name(f.run), sizes.join(", ")),
            );
        } else if f.is_over()
            && let Some(p) = f.percent
        {
            suggested.extend(f.suggested.map(|wd| (f.run, wd)));
            let use_ = f.suggested.map_or_else(String::new, |(w, d)| format!("; use {} \u{d7} {}", number_text(w, ""), number_text(d, "")));
            row(Kind::TrunkingFill, r, Object::PanelItem(f.run), format!("{} on {cp}: {p} % of {} %{use_}", name(f.run), number_text(f.limit, "")));
        }
    }

    let placed: Vec<(Footprint, Rect)> = footprints(doc, e).into_iter().map(|f| (f, footprint_area(doc, &f))).collect();
    for (i, (f, r)) in placed.iter().enumerate() {
        let tag = tag_words(doc, f.device);
        let here = at(f.place.face, r);
        if let Some(face) = enc.face(f.place.face) {
            let past = r.past(face);
            if past > 1e-6 {
                row(
                    Kind::OffFace,
                    here,
                    Object::Device(f.device),
                    format!("{tag} is off {} by {}", face_word(f.place.face), number_text(past, "mm")),
                );
            }
        } else {
            row(Kind::OffFace, None, Object::Device(f.device), format!("{tag} is on the {}, which {cp} no longer has", face_word(f.place.face)));
        }
        let size = footprint_size(doc, f.device);
        if size.placeholder {
            row(
                Kind::NoSize,
                here,
                Object::Device(f.device),
                format!("{tag} has no size; drawn {} \u{d7} {}", size.size.width.0, size.size.height.0),
            );
        }
        if let Some(dev) = doc.devices().get(&f.device)
            && dev.location.id() != Some(enc.location)
        {
            let other = dev.location.id().and_then(|l| doc.project().location(l)).map_or_else(|| "no location".to_string(), |l| l.code.to_string());
            row(Kind::FootprintLocation, here, Object::Device(f.device), format!("{tag} is in {other} but placed on {cp}'s panel"));
        }
        for (g, s) in placed.iter().skip(i + 1) {
            if g.place.face != f.place.face || !r.overlaps(s) {
                continue;
            }
            let other = tag_words(doc, g.device);
            match (f.place.rail, g.place.rail) {
                (Some(a), Some(b)) if a == b => {
                    row(Kind::RailOverlap, here, Object::Device(f.device), format!("{tag} and {other} overlap on {}", name(a).to_lowercase()))
                }
                _ => row(Kind::FootprintOverlap, here, Object::Device(f.device), format!("{tag} overlaps {other}")),
            }
        }
        for (id, it) in &items {
            let is_run = matches!(it.kind, PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. });
            if !is_run || it.face != f.place.face || f.place.rail == Some(*id) {
                continue;
            }
            if item_rect(&it.kind).is_some_and(|s| r.overlaps(&s)) {
                row(Kind::FootprintOverlap, here, Object::Device(f.device), format!("{tag} overlaps {}", name(*id).to_lowercase()));
            }
        }
    }

    let left = to_place(doc, e).len();
    if left > 0 {
        let devices = if left == 1 { "device" } else { "devices" };
        row(Kind::NotInPanel, None, Object::Enclosure(e), format!("{cp}: {left} {devices} not in panel yet"));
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
