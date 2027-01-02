//! Device locations and functions, and location boxes.
//!
//! # Semantics
//! - A device's **location** (IEC 81346 `+` aspect) and **function** (`=`) are what is stored on
//!   it: its `location` and `function` properties, each an entry key of the project's list
//!   ([`crate::locations::designations`]). Unset means none, shown `?`. Nothing is inherited from boxes,
//!   pages or the project: those only **propose** ([`context_in`]).
//! - A representation's location ([`rep_location`]): a strip's for every position and level;
//!   else the device's override `location.<type>` (`socket`/`plug` for connector halves); else the
//!   device's.
//! - A symbol's **context** for an aspect is the innermost box carrying that aspect at its anchor,
//!   else its page's value, else the project's. Its tag shows the device's value as a prefix where
//!   the context differs (`=F1+CP1-K01`, [`shown_tag`]); that reads the symbol's own page only.
//! - A **location box** is a drawing aid ([`ecad_model::Aid::Box`]) carrying a
//!   `location`, a `function` or both, drawn as one closed polyline item (layer [`LAYER`])
//!   of a drawn representation with role [`ecad_model::Role::LocationBox`]. Its
//!   label is derived.
//! - A **device's outline** ([`ecad_model::Aid::Outline`], [`outlines`]) is drawn as a box is, on the same layer and in the
//!   same style, and says the device a person chose. It gives nothing to what stands inside it.
//! - Containment ([`contains`]) is point in polygon by the even-odd rule; a point within
//!   [`EDGE_TOL`] of the outline counts as inside. Innermost is the smallest polygon area, ties by
//!   aid ID.
//!
//! # Update map
//! Every function here reads one page's boxes and the representations asked about, never the
//! whole project. Callers decide when to ask: the page drawing on every draw of the active page
//! (tag prefixes and box labels), [`crate::reports`] for the devices a change could move.
//!
//! This module records nothing; [`plan_box_with`] and [`plan_from_item_with`] only build ops.

pub mod aspects;
pub mod commands;
pub(crate) mod described;
pub mod designations;
pub mod name_place;
pub mod outlines;
use std::collections::BTreeMap;

use crate::CmdError;
use ecad_model::look::ShownPlace;
use ecad_model::{
    Aid, AidId, Color, DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Layer, LayerId, LocationBox, Op, PageId, Primitive, Pt,
    Representation, RepresentationId, Style, Subject,
};

use crate::locations::designations::Aspect;
use ecad_model::objects::aid::BoxShows;

pub(crate) use crate::locations::aspects::override_type_ok;

/// A location box's panel temperature key (`setprop {aids}`).
pub(crate) const PANEL_TEMPERATURE_KEY: &str = "panel_temperature";
/// A location box's own location style key (`setprop {aids}`).
pub(crate) const BOX_STYLE_KEY: &str = "style";
/// The key of what a location box's own label shows (`setprop {aids}`).
pub(crate) const BOX_SHOWS_KEY: &str = "shows";
/// The reserved layer of location boxes (`ecad.location-box`).
pub const LAYER: &str = "ECAD-LOCATIONS";
/// The CAD library's dashed linetype, drawn at a jumper bar's scale for its pieces.
pub const LINETYPE: &str = "DASHED";
/// How far the label sits inside the top-left vertex.
pub(crate) const LABEL_INSET: f64 = 1.5;
/// Smallest outline area (mm²): 10 x 10 mm.
pub(crate) const MIN_AREA: f64 = 100.0;
/// A point this close to the outline is inside.
pub(crate) const EDGE_TOL: f64 = 0.01;
/// Most vertices of one box.
pub(crate) const MAX_VERTICES: usize = 10_000;
/// The label of a box that says neither a location nor a function yet.
pub const UNSAID: &str = "?";
/// Refusals of a description that goes with no new designation, or with two.
pub(crate) const DESCRIBES_NOTHING: &str =
    "`description` is for a location or function that is new. Change the one in the list with `designationedit`.";
pub(crate) const DESCRIBES_BOTH: &str = "`description` is for one new location or function: both are new here.";
/// Refusal of a too small outline.
pub(crate) const TOO_SMALL: &str = "A box needs at least 10 x 10 mm.";
/// Refusal of an item that is not a closed polyline.
pub const NOT_CLOSED: &str = "Pick a closed polyline (an open one can be closed with PEDIT first).";

/// One location box on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct LocBox {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub page: PageId,
    /// Its location's tag (`None`: no location, or a key with no entry).
    pub location: Option<String>,
    /// Its stored location key.
    pub location_key: Option<String>,
    /// Its function's tag.
    pub function: Option<String>,
    /// Its stored function key.
    pub function_key: Option<String>,
    pub vertices: Vec<Pt>,
    pub lo: Pt,
    pub hi: Pt,
    pub area: f64,
    /// Its location's stored description, if the entry has one.
    pub location_description: Option<String>,
    /// What its location says in the user fields that print.
    pub location_fields: Vec<String>,
    /// Its function's stored description.
    pub function_description: Option<String>,
    /// Where its label sits (`None`: inside its top-left corner, upright).
    pub label: Option<ecad_model::BoxLabel>,
    /// What its label shows: as it says itself, else the project's default.
    pub shows: BoxShows,
}

/// A device in the sense of locations and the BOM: a device with a tag, or a sub-part named by
/// its parent (a BOM item is a loose part).
pub fn is_device(doc: &Document, c: DeviceId) -> bool {
    doc.devices().get(&c).is_some_and(|x| !x.tag.is_none() || x.part_of.is_some())
}

/// Location box `a`'s values, when `a` is one.
pub fn box_values(doc: &Document, a: AidId) -> Option<&LocationBox> {
    doc.aids().get(&a).and_then(Aid::as_box)
}

/// The box representation `r` (`rid`) stands for, if it is one with a drawable outline.
pub fn box_of_rep(doc: &Document, rid: RepresentationId, r: &Representation) -> Option<LocBox> {
    let Subject::Aid(c) = r.subject else { return None };
    if r.form != Form::Drawn || r.role != ecad_model::Role::LocationBox {
        return None;
    }
    let values = box_values(doc, c)?;
    let item = *r.items.first()?;
    let vertices = match &doc.items().get(&item)?.kind {
        ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, .. }) => vertices.clone(),
        _ => return None,
    };
    if vertices.len() < 3 || vertices.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let (lo, hi) = bounds(&vertices);
    let location_key = designations::box_key(values, Aspect::Location);
    let function_key = designations::box_key(values, Aspect::Function);
    Some(LocBox {
        aid: c,
        rep: rid,
        item,
        page: r.page,
        location: designations::shown(doc, Aspect::Location, location_key.as_deref()),
        function: designations::shown(doc, Aspect::Function, function_key.as_deref()),
        location_description: location_key.as_deref().and_then(|k| crate::language::description(doc, Aspect::Location, k)),
        location_fields: values.location.and_then(|l| doc.project().location(l)).map(|l| printed_fields(doc, &l.user)).unwrap_or_default(),
        function_description: function_key.as_deref().and_then(|k| crate::language::description(doc, Aspect::Function, k)),
        label: values.label,
        shows: values.shows.unwrap_or_else(|| crate::defaults::print::box_shows(doc)),
        location_key,
        function_key,
        area: area(&vertices),
        vertices,
        lo,
        hi,
    })
}

/// Every location box on `page` (reads that page's representations only).
pub fn boxes_on(doc: &Document, page: PageId) -> Vec<LocBox> {
    doc.representations_on(page).filter_map(|(rid, r)| box_of_rep(doc, rid, r)).collect()
}

/// Bounding box of a point list.
pub fn bounds(v: &[Pt]) -> (Pt, Pt) {
    let mut lo = Pt::new(f64::INFINITY, f64::INFINITY);
    let mut hi = Pt::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    for p in v {
        lo = Pt::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Pt::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    (lo, hi)
}

/// The area of a polygon (shoelace, absolute).
pub fn area(v: &[Pt]) -> f64 {
    let n = v.len();
    let mut s = 0.0;
    for i in 0..n {
        let (Some(a), Some(b)) = (v.get(i), v.get((i + 1) % n)) else { continue };
        s += a.x * b.y - b.x * a.y;
    }
    (s / 2.0).abs()
}

fn dist_to_segment(p: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((p.x - a.x) * dx + (p.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    p.dist(Pt::new(a.x + t * dx, a.y + t * dy))
}

/// Whether `p` is inside the closed outline `v` (even-odd rule; on the outline counts as inside).
pub fn contains(v: &[Pt], p: Pt) -> bool {
    let n = v.len();
    if n < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    for i in 0..n {
        let (Some(a), Some(b)) = (v.get(i), v.get((i + 1) % n)) else { continue };
        if dist_to_segment(p, *a, *b) <= EDGE_TOL {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether the closed outline `v` crosses itself (two non-adjacent segments intersect).
pub(crate) fn crosses_itself(v: &[Pt]) -> bool {
    let n = v.len();
    if n < 4 {
        return false;
    }
    let seg = |i: usize| (v.get(i).copied(), v.get((i + 1) % n).copied());
    let orient = |a: Pt, b: Pt, c: Pt| (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let ((Some(a), Some(b)), (Some(c), Some(d))) = (seg(i), seg(j)) else { continue };
            let (d1, d2, d3, d4) = (orient(c, d, a), orient(c, d, b), orient(a, b, c), orient(a, b, d));
            if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
                return true;
            }
        }
    }
    false
}

/// A representation's anchor: a symbol's insertion point; for a drawn one its
/// first connection point, else its first item's first point.
pub fn anchor(doc: &Document, r: &Representation) -> Option<Pt> {
    let first = r.items.first().and_then(|i| doc.items().get(i));
    match &r.form {
        Form::Symbol => first.and_then(|i| match &i.kind {
            ItemKind::Symbol(s) => Some(s.placement.origin),
            ItemKind::Primitive(_) => None,
        }),
        Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. } => {
            r.connection_points.values().next().copied().or_else(|| first.and_then(|i| first_point(&i.kind)))
        }
        // A footprint's centre is in face millimetres, not on the page: no box holds it.
        Form::Footprint(_) => None,
    }
    .filter(|p| p.is_finite())
}

fn first_point(k: &ItemKind) -> Option<Pt> {
    match k {
        ItemKind::Symbol(s) => Some(s.placement.origin),
        ItemKind::Primitive(p) => match p {
            Primitive::Line { a, .. } => Some(*a),
            Primitive::Polyline { vertices, .. } => vertices.first().copied(),
            Primitive::Arc { center, .. } | Primitive::Circle { center, .. } => Some(*center),
            Primitive::Text { at, .. } | Primitive::Point { at } => Some(*at),
        },
    }
}

/// The innermost of `boxes` holding `p` (smallest area, then aid ID).
pub fn innermost(boxes: &[LocBox], p: Pt) -> Option<&LocBox> {
    innermost_where(boxes, p, |_| true)
}

/// The innermost of `boxes` carrying aspect `a` and holding `p` (a box without a
/// function is ignored when looking for the function context, and the other way round).
pub(crate) fn innermost_in(boxes: &[LocBox], a: Aspect, p: Pt) -> Option<&LocBox> {
    innermost_where(boxes, p, |b| b.key(a).is_some())
}

fn innermost_where(boxes: &[LocBox], p: Pt, keep: impl Fn(&LocBox) -> bool) -> Option<&LocBox> {
    boxes
        .iter()
        .filter(|b| keep(b))
        .filter(|b| p.x >= b.lo.x - EDGE_TOL && p.x <= b.hi.x + EDGE_TOL && p.y >= b.lo.y - EDGE_TOL && p.y <= b.hi.y + EDGE_TOL)
        .filter(|b| contains(&b.vertices, p))
        .min_by(|a, b| a.area.total_cmp(&b.area).then(a.aid.cmp(&b.aid)))
}

impl LocBox {
    /// Its stored key for aspect `a`.
    pub fn key(&self, a: Aspect) -> Option<&str> {
        match a {
            Aspect::Function => self.function_key.as_deref(),
            Aspect::Location => self.location_key.as_deref(),
        }
    }

    /// Its tag for aspect `a`.
    pub fn tag(&self, a: Aspect) -> Option<&str> {
        match a {
            Aspect::Function => self.function.as_deref(),
            Aspect::Location => self.location.as_deref(),
        }
    }
}

/// Where a value comes from: stored ([`Source::Device`], [`Source::Override`]), its device's for a sub-part
/// ([`Source::Parent`]) or, for a context (a proposal), a box, a page or the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Source {
    /// The device's own value.
    Device,
    /// The device's override for a type of its symbols (`location.<type>`).
    Override,
    /// The function or location of a device a sub-part belongs to (inherited): a sub-part has its device's, unless one is
    /// set on it by hand.
    Parent(DeviceId),
    /// A location box on a page.
    Box { aid: AidId, page: PageId },
    /// A page's `location`.
    Page(PageId),
    /// The project's `location`.
    Project,
    /// Nowhere: no location.
    None,
}

impl Source {
    /// The JSON word (`device`, `box`, `page`, `project`, `none`).
    pub fn word(self) -> &'static str {
        match self {
            Source::Device => "device",
            Source::Override => "override",
            Source::Parent(_) => "parent",
            Source::Box { .. } => "box",
            Source::Page(_) => "page",
            Source::Project => "project",
            Source::None => "none",
        }
    }
}

/// A location (or function) and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Located {
    /// The tag shown (`None`: unset, or a stored key with no entry).
    pub value: Option<String>,
    pub source: Source,
    /// The stored entry key.
    pub key: Option<String>,
}

impl Located {
    fn none() -> Located {
        Located { value: None, source: Source::None, key: None }
    }

    fn of(doc: &Document, a: Aspect, key: &str, source: Source) -> Located {
        Located { value: designations::designation_of(doc, a, key), source, key: Some(key.to_string()) }
    }

    /// Whether a value is stored but names no entry of the list.
    pub fn missing(&self) -> bool {
        self.key.is_some() && self.value.is_none()
    }

    /// `(from box on 105)`, `(from page 105)`, `(project)`; empty for an own value or none.
    pub fn from_words(&self, doc: &Document) -> String {
        match self.source {
            Source::Box { page, .. } => format!("(from box on {})", ecad_model::document::book::page_number(doc, page)),
            Source::Page(p) => format!("(from page {})", ecad_model::document::book::page_number(doc, p)),
            Source::Project => "(project)".into(),
            Source::Parent(_) => "(inherited)".into(),
            Source::Device | Source::Override | Source::None => String::new(),
        }
    }

    /// The value as shown: `+CP1 (from page 105)`, `+CP1`, or `?`.
    pub fn shown(&self, doc: &Document) -> String {
        match &self.value {
            None => "?".into(),
            Some(v) => {
                let w = self.from_words(doc);
                if w.is_empty() { v.clone() } else { format!("{v} {w}") }
            }
        }
    }

    /// The value, or `?`.
    pub fn text(&self) -> String {
        self.value.clone().unwrap_or_else(|| "?".into())
    }
}

/// The boxes of each page asked about, read once per page.
#[derive(Debug, Default)]
pub struct BoxCache {
    pages: BTreeMap<PageId, Vec<LocBox>>,
}

impl BoxCache {
    /// The boxes on `page`.
    pub(crate) fn on(&mut self, doc: &Document, page: PageId) -> &[LocBox] {
        self.pages.entry(page).or_insert_with(|| boxes_on(doc, page))
    }
}

/// The context of aspect `a` at `at` on `page`: the innermost box
/// carrying `a`, else the page's value, else the project's.
pub(crate) fn context_in(doc: &Document, a: Aspect, page: PageId, at: Option<Pt>, boxes: &[LocBox]) -> Located {
    if let Some(b) = box_context(a, at, boxes) {
        return b;
    }
    if let Some(k) = doc.pages().get(&page).and_then(|p| designations::page_key(p, a).or_else(|| kind_key(doc, p, a).flatten())) {
        return Located::of(doc, a, &k, Source::Page(page));
    }
    if let Some(k) = designations::default_key(doc.project(), a) {
        return Located::of(doc, a, &k, Source::Project);
    }
    Located::none()
}

/// The value of aspect `a` of the innermost of `boxes` that carries it and holds `at`.
fn box_context(a: Aspect, at: Option<Pt>, boxes: &[LocBox]) -> Option<Located> {
    let b = innermost_in(boxes, a, at?)?;
    Some(Located { value: b.tag(a).map(str::to_string), source: Source::Box { aid: b.aid, page: b.page }, key: b.key(a).map(str::to_string) })
}

/// The function and location a symbol placed on a page leaves its device with, known before the click: the device's own
/// (a sub-part's location, its device's), else what the page proposes at the point ([`crate::symbols::proposals`]).
/// Read once per page and device; [`PlacedAspects::at`] then answers for each point.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedAspects {
    /// Function, then location; `None`: the device has no value, or is a new one.
    own: [Option<Located>; 2],
    /// The page's or the project's, outside every box.
    page: [Located; 2],
    boxes: Vec<LocBox>,
}

impl PlacedAspects {
    /// For a symbol placed on `page` that joins `device` (`None`: it makes a new one).
    pub fn of(doc: &Document, device: Option<DeviceId>, page: PageId) -> PlacedAspects {
        PlacedAspects {
            own: Aspect::ALL.map(|a| device.map(|c| resolve_in(doc, c, a)).filter(|l| l.key.is_some())),
            page: Aspect::ALL.map(|a| context_in(doc, a, page, None, &[])),
            boxes: boxes_on(doc, page),
        }
    }

    /// The function and the location with the symbol at `at`.
    pub fn at(&self, at: Option<Pt>) -> [Located; 2] {
        let [function, location] = &self.own;
        let [page_function, page_location] = &self.page;
        let of = |a, own: &Option<Located>, page: &Located| own.clone().or_else(|| box_context(a, at, &self.boxes)).unwrap_or_else(|| page.clone());
        [of(Aspect::Function, function, page_function), of(Aspect::Location, location, page_location)]
    }
}

/// The location a page has by its kind: a panel layout page its enclosure's (a footprint on it is in that location), a
/// report page the one its report is of, and `Some(None)` where that is no one location. `None`: the kind says nothing, as for
/// every other page and for the function.
pub(crate) fn kind_key(doc: &Document, page: &ecad_model::Page, a: Aspect) -> Option<Option<String>> {
    use ecad_model::PageKind;
    use ecad_model::objects::report::{self, Place};
    if a != Aspect::Location {
        return None;
    }
    match page.kind {
        PageKind::PanelLayout { enclosure, .. } => doc.enclosures().get(&enclosure).map(|e| Some(e.location.hex())),
        PageKind::Report { report } => Some(match report::report(doc, report)?.place {
            Place::Location(l) => Some(l.hex()),
            Place::Project | Place::BetweenCabinets => None,
        }),
        PageKind::Drawn | PageKind::Generated(_) | PageKind::TerminalStrip { .. } => None,
    }
}

/// The location context of representation `r`.
pub fn rep_context(doc: &Document, r: &Representation, cache: &mut BoxCache) -> Located {
    rep_context_in(doc, Aspect::Location, r, cache)
}

/// Where a stored function or location's tag is also the context's: the hint beside its box.
/// A later variant wins over an earlier one when several symbols give different answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hint {
    /// No symbol's context gives the stored tag: it is set on the device.
    SetHere,
    FromProject,
    FromPage,
    FromBox,
}

impl Hint {
    /// The words beside the value.
    pub fn words(self) -> &'static str {
        match self {
            Hint::SetHere => "set here",
            Hint::FromProject => "from project",
            Hint::FromPage => "from page",
            Hint::FromBox => "from box",
        }
    }
}

/// The [`Hint`] of the stored value `stored` of aspect `a`, over the device's symbols `reps`: the
/// strongest source among the symbols whose context gives the same entry (a box first).
pub fn stored_hint(doc: &Document, a: Aspect, reps: &[&Representation], stored: &Located, cache: &mut BoxCache) -> Hint {
    let mut hint = Hint::SetHere;
    for r in reps {
        let x = rep_context_in(doc, a, r, cache);
        if x.key.is_some() && x.key == stored.key {
            let h = match x.source {
                Source::Box { .. } => Hint::FromBox,
                Source::Page(_) => Hint::FromPage,
                Source::Project => Hint::FromProject,
                _ => Hint::SetHere,
            };
            hint = hint.max(h);
        }
    }
    hint
}

/// The context of aspect `a` of representation `r`.
pub(crate) fn rep_context_in(doc: &Document, a: Aspect, r: &Representation, cache: &mut BoxCache) -> Located {
    let at = anchor(doc, r);
    let boxes = cache.on(doc, r.page);
    context_in(doc, a, r.page, at, boxes)
}

/// The tag of the one context of aspect `a` all of device `c`'s symbols share, if they share
/// one that has a value (the Checks row's **Use it**).
pub fn shared_context(doc: &Document, c: DeviceId, a: Aspect) -> Option<String> {
    let mut cache = BoxCache::default();
    let mut shared: Option<Located> = None;
    for (_, r) in doc.representations_of(Subject::Device(c)) {
        let x = rep_context_in(doc, a, r, &mut cache);
        match &shared {
            None => shared = Some(x),
            Some(s) if s.key != x.key => return None,
            Some(_) => {}
        }
    }
    shared.and_then(|s| s.value)
}

/// Device `c`'s value of aspect `a`: its own field, else none; a sub-part's is its device's unless one is set on it by
/// hand ([`holder`]).
pub(crate) fn resolve_in(doc: &Document, c: DeviceId, a: Aspect) -> Located {
    let at = holder(doc, c, a);
    match doc.devices().get(&at).and_then(|x| designations::device_key(x, a)) {
        Some(k) => Located::of(doc, a, &k, if at == c { Source::Device } else { Source::Parent(at) }),
        None => Located::none(),
    }
}

/// What of a device its sub-parts read: how it is named, and its function and location. When it changes, every sub-part below
/// it is drawn and listed anew.
pub(crate) fn sub_parts_read(
    d: &ecad_model::Device,
) -> (&ecad_model::naming::tag::TagSlot, Option<&ecad_model::objects::sub_part::PartOf>, [(Option<String>, bool); 2]) {
    (&d.tag, d.part_of.as_deref(), Aspect::ALL.map(|a| (designations::device_key(d, a), designations::device_fixed(d, a))))
}

/// The device whose function or location device `c` has: `c` itself, or for a sub-part the nearest of itself and the
/// devices it belongs to with one set by hand, else the outermost that has any (a page or a box only proposes one, so
/// it gives way to the device's). The one rule every reader uses (reports, panels, the tag prefix).
fn holder(doc: &Document, c: DeviceId, a: Aspect) -> DeviceId {
    let mut at = c;
    for d in std::iter::once(c).chain(doc.belongs_to(c)) {
        let Some(device) = doc.devices().get(&d) else { break };
        if designations::device_fixed(device, a) {
            return d;
        }
        if designations::device_key(device, a).is_some() {
            at = d;
        }
    }
    at
}

/// Device `c`'s location entry: its own, but a sub-part's is its device's unless one is set on it by hand ([`holder`]).
pub fn location_id(doc: &Document, c: DeviceId) -> Option<ecad_model::LocationId> {
    doc.devices().get(&holder(doc, c, Aspect::Location))?.location.id()
}

/// Device `c`'s location: its stored `location` (a sub-part's, its device's unless set by hand), else none. `cache` is not
/// read; it stays for callers that also read contexts.
pub fn resolve_with(doc: &Document, c: DeviceId, _cache: &mut BoxCache) -> Located {
    resolve_in(doc, c, Aspect::Location)
}

/// Device `c`'s location.
pub fn resolve(doc: &Document, c: DeviceId) -> Located {
    resolve_in(doc, c, Aspect::Location)
}

/// Device `c`'s function.
pub fn resolve_function(doc: &Document, c: DeviceId) -> Located {
    resolve_in(doc, c, Aspect::Function)
}

/// The part of its device representation `r` is, for a location override: the socket or plug for a connector half or
/// pin (a pin pair uses the socket's), else its part role; `None` for a head.
pub(crate) fn override_part(doc: &Document, r: &Representation) -> Option<ecad_model::PartPlace> {
    use crate::symbols::Side;
    if let Some(side) = crate::connectors::rep_side(doc, r) {
        return Some(if side == Side::Plug { ecad_model::PartPlace::Plug } else { ecad_model::PartPlace::Socket });
    }
    let t = crate::symbols::reps::rep_type(doc, r);
    (t != ecad_model::PartRole::Head).then_some(ecad_model::PartPlace::Role(t))
}

/// Representation `r`'s location, first match wins: a strip's own (a strip has
/// no overrides); the device's override for `r`'s type; the device's; none.
pub fn rep_location(doc: &Document, c: DeviceId, r: &Representation) -> Located {
    if crate::terminal_strips::strip_of(doc, c).is_some() {
        return resolve(doc, c);
    }
    let own = doc.devices().get(&c).zip(override_part(doc, r)).and_then(|(d, p)| d.part_locations.get(&p));
    if let Some(id) = own {
        return Located::of(doc, Aspect::Location, &id.hex(), Source::Override);
    }
    resolve(doc, c)
}

/// The location of half `side` of connector `c`: its socket or plug override, else the connector's.
pub fn half_location(doc: &Document, c: DeviceId, side: crate::symbols::Side) -> Located {
    let part = if side == crate::symbols::Side::Plug { ecad_model::PartPlace::Plug } else { ecad_model::PartPlace::Socket };
    match doc.devices().get(&c).and_then(|x| x.part_locations.get(&part)) {
        Some(id) => Located::of(doc, Aspect::Location, &id.hex(), Source::Override),
        None => resolve(doc, c),
    }
}

/// The function and the location of device `c` beside its symbol `r`, each with whether it is said there: always, never,
/// or where the box the symbol is in, or else its page, says another. `None` for one the device does not have. Reads `r`'s
/// page only.
pub(crate) fn places_beside(
    doc: &Document, c: DeviceId, r: &Representation, [function, location]: [ShownPlace; 2], cache: &mut BoxCache,
) -> [Option<(String, bool)>; 2] {
    let mut one = |a: Aspect, own: Located, shown: ShownPlace| {
        let (key, words) = (own.key, own.value?);
        let said = match shown {
            ShownPlace::Yes => true,
            ShownPlace::No => false,
            ShownPlace::Differs => rep_context_in(doc, a, r, cache).key != key,
        };
        key.is_some().then_some((words, said))
    };
    [one(Aspect::Function, resolve_function(doc, c), function), one(Aspect::Location, rep_location(doc, c, r), location)]
}

/// The tag a symbol representation `r` of device `c` shows in one with the function and the location (`=F1+CP1-K01`), each
/// where `shown` ([`places_beside`]) says so, the function first.
pub(crate) fn full_tag(doc: &Document, c: DeviceId, r: &Representation, tag: &str, shown: [ShownPlace; 2], cache: &mut BoxCache) -> String {
    let said = places_beside(doc, c, r, shown, cache).into_iter().flatten().filter(|(_, on)| *on);
    before_tag(&said.map(|(words, _)| words).collect::<String>(), tag)
}

/// `tag` where no page says the function and location, as on the label on the device: both before it (`=F1+CP1-K01`).
pub(crate) fn tag_alone(function: &Located, location: &Located, tag: &str) -> String {
    let words = |x: &Located| x.key.as_ref().and(x.value.clone()).unwrap_or_default();
    before_tag(&format!("{}{}", words(function), words(location)), tag)
}

/// `tag` after `prefix`, or alone where that is empty.
fn before_tag(prefix: &str, tag: &str) -> String {
    if prefix.is_empty() { tag.to_string() } else { located_tag(prefix, tag) }
}

/// `tag` after location `loc` (`+X1`). A tag stored without its `-` (the project's tag dash off)
/// gets it back here: IEC 81346 separates the location and product aspects by their prefix signs,
/// and `+X1K01` would read as one location.
pub fn located_tag(loc: &str, tag: &str) -> String {
    let t = tag.trim_start();
    if t.is_empty() || t.starts_with(['-', '=', '+']) { format!("{loc}{t}") } else { format!("{loc}-{t}") }
}

/// The label of a box at its top-left vertex (greatest y, then least x): `+CP1`, `=F1`, or both
/// (`=F1 +CP1`); a key with no entry shows its sign and `?`.
pub fn label_of(b: &LocBox) -> (String, Pt) {
    let part = |a: Aspect| b.key(a).map(|_| b.tag(a).map_or_else(|| format!("{}?", a.sign()), str::to_string));
    let text = [part(Aspect::Function), part(Aspect::Location)].into_iter().flatten().collect::<Vec<_>>().join(" ");
    (if text.is_empty() { UNSAID.into() } else { text }, top_left(&b.vertices, b.lo))
}

/// Where a label sits that has no place of its own: inside the top-left of the corners `vertices` (`or`: there are none).
fn top_left(vertices: &[Pt], or: Pt) -> Pt {
    let tl = vertices.iter().copied().max_by(|p, q| p.y.total_cmp(&q.y).then(q.x.total_cmp(&p.x))).unwrap_or(or);
    Pt::new(tl.x + LABEL_INSET, tl.y - LABEL_INSET)
}

/// The style of a frame's outline on layer `layer`: dash-dot (it is drawn in the location style either way).
fn frame_style(layer: LayerId) -> Style {
    Style {
        layer,
        color: Color::ByLayer,
        linetype: ecad_model::text!(ecad_model::LinetypeName, ecad_model::palette::line::DASHDOT),
        lineweight: crate::cables::words::WIRE_WEIGHT as i16,
    }
}

/// The ID of layer [`LAYER`], with the op that adds it when the document has none.
fn layer_ops(doc: &Document, ids: &mut IdAllocator) -> (LayerId, Vec<Op>) {
    if let Some((id, _)) = doc.layers().iter().find(|(_, l)| l.name == LAYER) {
        return (*id, Vec::new());
    }
    let id: LayerId = ids.fresh();
    (id, vec![Op::AddLayer { id, layer: Layer { name: ecad_model::text!(ecad_model::LayerName, LAYER) } }])
}

/// Check an outline for a box.
///
/// # Errors
/// Fewer than three points, a non-finite point, too many points, or too small.
pub(crate) fn check_outline(v: &[Pt]) -> Result<(), CmdError> {
    if v.len() < 3 {
        return Err(CmdError::refused("A box needs at least three points."));
    }
    if v.len() > MAX_VERTICES {
        return Err(CmdError::refused(format!("A box has at most {MAX_VERTICES} points.")));
    }
    if v.iter().any(|p| !p.is_finite()) {
        return Err(CmdError::refused("Every point must be a finite [x, y]."));
    }
    if area(v) < MIN_AREA {
        return Err(CmdError::refused(TOO_SMALL));
    }
    Ok(())
}

/// What a planned box will be.
#[derive(Debug, Clone)]
pub struct Planned {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub ops: Vec<Op>,
    /// The echo for tags the box added to the project's list.
    pub added: Option<String>,
}

/// What a new box says, as typed.
#[derive(Debug, Clone, Default)]
pub(crate) struct NewBox<'a> {
    /// A function, a location, both or neither yet.
    pub values: Vec<(Aspect, &'a str)>,
    /// The description of the one of them that the project's list does not have yet.
    pub description: Option<&'a str>,
    /// Where its name goes.
    pub label: Option<ecad_model::BoxLabel>,
}

/// The values of new box `new`, each stored as an entry's id ([`designations::Pending`]), typed so fixed.
fn new_box(
    doc: &Document, ids: &mut IdAllocator, new: &NewBox<'_>, pending: &mut designations::Pending, ops: &mut Vec<Op>,
) -> Result<LocationBox, CmdError> {
    let mut b = LocationBox { label: new.label.and_then(ecad_model::BoxLabel::stored), ..LocationBox::default() };
    // The last level of each designation that is new.
    let mut added = Vec::new();
    for (a, text) in &new.values {
        if text.trim().is_empty() {
            continue;
        }
        let had = ops.len();
        let key = pending.store(doc, ids, *a, text, ops)?;
        if ops.len() > had {
            added.push(ops.len() - 1);
        }
        b = designations::with_box_key(&b, *a, Some(&key));
    }
    if let Some(d) = new.description.map(str::trim).filter(|d| !d.is_empty()) {
        let [at] = added.as_slice() else {
            return Err(CmdError::refused(if added.is_empty() { DESCRIBES_NOTHING } else { DESCRIBES_BOTH }));
        };
        let d = designations::list_description(d)?;
        if let Some(Op::AddDesignation(e)) = ops.get_mut(*at) {
            let said = designations::described(e, <ecad_model::Language as crate::language::Prints>::of(doc), Some(d));
            *e = e.with(e.raw_parent(), e.tag().clone(), said);
        }
    }
    Ok(b)
}

/// The ops of new box `new`, drawn on `page` with outline `vertices`. A tag not in the project's list adds its entry in
/// the same ops.
///
/// # Errors
/// As [`check_outline`]; a value that is not a valid tag.
pub(crate) fn plan_box_with(doc: &Document, ids: &mut IdAllocator, page: PageId, new: &NewBox<'_>, vertices: Vec<Pt>) -> Result<Planned, CmdError> {
    let mut pending = designations::Pending::default();
    let mut list_ops = Vec::new();
    page_takes(doc, page, &vertices)?;
    let values = new_box(doc, ids, new, &mut pending, &mut list_ops)?;
    let planned = plan_frame(doc, ids, page, vertices, Framed { aid: Aid::Box(values), role: ecad_model::Role::LocationBox, first: list_ops })?;
    Ok(Planned { added: pending.words(), ..planned })
}

/// Whether a frame with corners `vertices` can be drawn on `page`.
///
/// # Errors
/// No such page, or as [`check_outline`].
fn page_takes(doc: &Document, page: PageId, vertices: &[Pt]) -> Result<(), CmdError> {
    if !doc.pages().contains_key(&page) {
        return Err(CmdError::NotFound(ecad_model::Noun::Page));
    }
    check_outline(vertices)
}

/// What a new frame is: its aid, the role its outline has, and the ops that go before it.
pub(crate) struct Framed {
    pub aid: Aid,
    pub role: ecad_model::Role,
    pub first: Vec<Op>,
}

/// The representation of aid `aid` drawn as `item` on `page`.
fn frame_rep(aid: AidId, page: PageId, role: ecad_model::Role, item: ItemId) -> Representation {
    Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Aid(aid),
        page,
        form: Form::Drawn,
        role,
        items: vec![item],
        connection_points: BTreeMap::new(),
        locked: false,
        draws: Default::default(),
    }
}

/// The ops that draw a new frame on `page` with outline `vertices`.
///
/// # Errors
/// No such page, or as [`check_outline`].
pub(crate) fn plan_frame(doc: &Document, ids: &mut IdAllocator, page: PageId, vertices: Vec<Pt>, framed: Framed) -> Result<Planned, CmdError> {
    page_takes(doc, page, &vertices)?;
    let (layer, mut ops) = layer_ops(doc, ids);
    ops.extend(framed.first);
    let aid: AidId = ids.fresh();
    let item: ItemId = ids.fresh();
    let rep: RepresentationId = ids.fresh();
    ops.push(Op::CreateAid { id: aid, aid: framed.aid });
    let kind = ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, bulges: ecad_model::Bulges::STRAIGHT });
    ops.push(Op::AddItem { id: item, item: Item::new(page, frame_style(layer), kind) });
    ops.push(Op::LinkRepresentation { id: rep, rep: frame_rep(aid, page, framed.role, item) });
    Ok(Planned { aid, rep, item, ops, added: None })
}

/// The ops that turn the existing closed polyline `item` into box `new`.
///
/// # Errors
/// Not a closed polyline, part of another object, or as [`plan_box_with`].
pub(crate) fn plan_from_item_with(doc: &Document, ids: &mut IdAllocator, item: ItemId, new: &NewBox<'_>) -> Result<Planned, CmdError> {
    plain_outline(doc, item)?;
    let mut pending = designations::Pending::default();
    let mut list_ops = Vec::new();
    let values = new_box(doc, ids, new, &mut pending, &mut list_ops)?;
    let planned = plan_frame_of(doc, ids, item, Framed { aid: Aid::Box(values), role: ecad_model::Role::LocationBox, first: list_ops })?;
    Ok(Planned { added: pending.words(), ..planned })
}

/// Item `item`, when it is a closed polyline of no object that a frame can take as its outline.
///
/// # Errors
/// Not a closed polyline, part of another object, or as [`check_outline`].
pub(crate) fn plain_outline(doc: &Document, item: ItemId) -> Result<&Item, CmdError> {
    let it = doc.items().get(&item).ok_or(CmdError::NotFound(ecad_model::Noun::Object))?;
    if let Some((_, r)) = doc.representation_of_item(item) {
        let who = match r.subject {
            Subject::Device(c) => crate::devices::tags::tag_words(doc, c),
            Subject::Wire(_) | Subject::Route(_) => "a wire".into(),
            Subject::Cable(_) => "a cable".into(),
            Subject::Aid(a) => match doc.aids().get(&a).map(ecad_model::Aid::kind) {
                Some(ecad_model::AidKind::Box) => "another location box".to_string(),
                Some(ecad_model::AidKind::Outline) => "a device's outline".to_string(),
                Some(ecad_model::AidKind::Cloud) => "a revision cloud".into(),
                Some(ecad_model::AidKind::Overview) => "a node's overview".into(),
                Some(ecad_model::AidKind::SingleLine) => "what is drawn on a single-line page".into(),
                Some(ecad_model::AidKind::Continuation) | None => "a reference arrow".into(),
            },
        };
        return Err(CmdError::refused(format!("That outline belongs to {who}; draw a box instead.")));
    }
    match &it.kind {
        ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, .. }) => check_outline(vertices).map(|()| it),
        _ => Err(CmdError::refused(NOT_CLOSED)),
    }
}

/// The ops that make the closed polyline `item` the outline of a new frame.
///
/// # Errors
/// As [`plain_outline`].
pub(crate) fn plan_frame_of(doc: &Document, ids: &mut IdAllocator, item: ItemId, framed: Framed) -> Result<Planned, CmdError> {
    let it = plain_outline(doc, item)?;
    let (layer, mut ops) = layer_ops(doc, ids);
    ops.extend(framed.first);
    let aid: AidId = ids.fresh();
    let rep: RepresentationId = ids.fresh();
    let after = Item { style: frame_style(layer), ..it.clone() };
    ops.push(Op::CreateAid { id: aid, aid: framed.aid });
    if after != *it {
        ops.push(Op::ModifyItem { id: item, before: it.clone(), after });
    }
    ops.push(Op::LinkRepresentation { id: rep, rep: frame_rep(aid, it.page, framed.role, item) });
    Ok(Planned { aid, rep, item, ops, added: None })
}

/// The box a [`Planned`] box will be, read from its ops (for proposals before it is committed).
pub(crate) fn planned_box(doc: &Document, p: &Planned) -> Option<LocBox> {
    let mut props = None;
    let mut vertices = None;
    let mut page = None;
    for op in &p.ops {
        match op {
            Op::CreateAid { id, aid: Aid::Box(b) } if *id == p.aid => props = Some(b.clone()),
            Op::AddItem { id, item } | Op::ModifyItem { id, after: item, .. } if *id == p.item => {
                page = Some(item.page);
                if let ItemKind::Primitive(Primitive::Polyline { vertices: v, .. }) = &item.kind {
                    vertices = Some(v.clone());
                }
            }
            _ => {}
        }
    }
    let (props, page) = (props?, page.or_else(|| doc.items().get(&p.item).map(|i| i.page))?);
    let vertices = vertices.or_else(|| match &doc.items().get(&p.item)?.kind {
        ItemKind::Primitive(Primitive::Polyline { vertices, .. }) => Some(vertices.clone()),
        _ => None,
    })?;
    let (lo, hi) = bounds(&vertices);
    let location_key = designations::box_key(&props, Aspect::Location);
    let function_key = designations::box_key(&props, Aspect::Function);
    // A tag the box adds to the list is in the ops, not in `doc` yet.
    let tag = |a: Aspect, k: &Option<String>| {
        k.as_ref().and_then(|k| {
            designations::designation_of(doc, a, k).or_else(|| {
                let mut project = doc.project().clone();
                for op in &p.ops {
                    if let Op::AddDesignation(e) = op {
                        project.change_entry(None, Some(e), true).ok()?;
                    }
                }
                designations::designation_in(&project, a, k)
            })
        })
    };
    Some(LocBox {
        aid: p.aid,
        rep: p.rep,
        item: p.item,
        page,
        location: tag(Aspect::Location, &location_key),
        function: tag(Aspect::Function, &function_key),
        location_description: None,
        location_fields: Vec::new(),
        function_description: None,
        label: props.label,
        shows: BoxShows::default(),
        location_key,
        function_key,
        area: area(&vertices),
        vertices,
        lo,
        hi,
    })
}

/// Why changing item `id` of `doc` to `after` is refused: a location
/// box's outline cannot be opened or cut below three points. The words give the way out.
pub fn reshape_refusal(doc: &Document, id: ItemId, after: &Item) -> Option<String> {
    let (_, r) = doc.representation_of_item(id)?;
    let Subject::Aid(c) = r.subject else { return None };
    if !matches!(r.role, ecad_model::Role::LocationBox | ecad_model::Role::DeviceOutline) {
        return None;
    }
    let ok = matches!(&after.kind, ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, .. }) if vertices.len() >= 3);
    if ok {
        return None;
    }
    let loc = match doc.aids().get(&c)? {
        Aid::Outline(o) => outlines::device_words(doc, o.device),
        _ => boxes_on(doc, r.page).into_iter().find(|b| b.aid == c).map_or_else(|| "+?".to_string(), |b| label_of(&b).0),
    };
    let what = if r.role == ecad_model::Role::DeviceOutline { "The outline of" } else { "Location box" };
    Some(format!(
        "{what} {loc} is a closed outline of at least three points, so it cannot be opened or cut down to a line. \
         To use a plain polyline instead, erase it (its outline or its {loc} label; U brings it back) and draw the polyline."
    ))
}

/// How many device symbols on `b`'s page are inside it, and how many of those keep an own
/// location that differs (for the echo and the box's Properties).
pub(crate) fn inside_counts(doc: &Document, b: &LocBox) -> (usize, usize) {
    let mut cache = BoxCache::default();
    let (mut n, mut keeps) = (0, 0);
    for (_, r) in doc.representations_on(b.page) {
        let Subject::Device(c) = r.subject else { continue };
        if !is_device(doc, c) {
            continue;
        }
        let Some(at) = anchor(doc, r) else { continue };
        if innermost(cache.on(doc, b.page), at).map(|x| x.aid) != Some(b.aid) {
            continue;
        }
        n += 1;
        if b.location_key.is_some()
            && doc
                .devices()
                .get(&c)
                .and_then(|x| designations::device_key(x, Aspect::Location))
                .is_some_and(|own| Some(&own) != b.location_key.as_ref())
        {
            keeps += 1;
        }
    }
    (n, keeps)
}

/// Natural order of two location or tag texts: digit runs compare by value (`+CP2` < `+CP10`).
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    natural_key(a).cmp(&natural_key(b))
}

/// The key of [`natural_cmp`].
pub fn natural_key(s: &str) -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();
    for ch in s.chars() {
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            if !digits.is_empty() {
                out.push((std::mem::take(&mut text), digits.parse().unwrap_or(u64::MAX)));
                digits.clear();
            }
            text.extend(ch.to_lowercase());
        }
    }
    out.push((text, if digits.is_empty() { 0 } else { digits.parse().unwrap_or(u64::MAX) }));
    out
}

/// A box's label as drawn: what it says, its alignment point and justification, and its turn.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxLabelText {
    pub rep: RepresentationId,
    pub text: String,
    pub at: Pt,
    pub halign: ecad_model::TextHAlign,
    pub valign: ecad_model::TextVAlign,
    pub rotation: ecad_model::TextTurn,
}

/// A designation in a box's label, as `shows` says; its tag where there is no description.
pub(crate) fn name_words(shows: BoxShows, tag: String, description: Option<&str>) -> String {
    match (shows, description.map(str::trim).filter(|d| !d.is_empty())) {
        (BoxShows::Tag, _) | (_, None) => tag,
        (BoxShows::Description, Some(d)) => d.to_string(),
        (BoxShows::Both, Some(d)) => format!("{tag} - {d}"),
    }
}

/// The values `user` of a location's fields that print.
fn printed_fields(doc: &Document, user: &ecad_model::UserValues) -> Vec<String> {
    crate::user_fields::printed(doc, ecad_model::objects::fields::Object::Designation, user).into_iter().map(str::to_string).collect()
}

/// The label of box `b` as drawn: for each aspect its tag, its entry's description, or the description after the tag
/// (`+CP1 - Control panel`), as [`LocBox::shows`] says; the tag where there is no description. The location's user fields that
/// print stand last (`+CP1 - Control panel - Room 3`).
pub fn drawn_label(b: &LocBox) -> BoxLabelText {
    let part = |a: Aspect, description: &Option<String>| {
        b.key(a).map(|_| {
            let tag = b.tag(a).map_or_else(|| format!("{}?", a.sign()), str::to_string);
            let fields = if a == Aspect::Location { b.location_fields.as_slice() } else { &[] };
            std::iter::once(name_words(b.shows, tag, description.as_deref())).chain(fields.iter().cloned()).collect::<Vec<_>>().join(" - ")
        })
    };
    let text = [part(Aspect::Function, &b.function_description), part(Aspect::Location, &b.location_description)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ");
    placed_label(b.rep, if text.is_empty() { UNSAID.into() } else { text }, &b.vertices, b.label)
}

/// `text` as the label of the frame `rep` with corners `vertices`: at its stored place `label` ([`LABEL_INSET`] from the
/// edge it stands at), else inside the frame's top-left corner; upright or reading upwards. Outside a corner it runs
/// along the frame's edge: above or below it when upright, beside it when it reads upwards.
fn placed_label(rep: RepresentationId, text: String, vertices: &[Pt], label: Option<ecad_model::BoxLabel>) -> BoxLabelText {
    use ecad_model::{Compass8, TextHAlign as H, TextTurn, TextVAlign as V};
    let (lo, hi) = bounds(vertices);
    let Some(l) = label else {
        let at = top_left(vertices, lo);
        return BoxLabelText { rep, text, at, halign: H::Left, valign: V::Top, rotation: TextTurn::Upright };
    };
    let (dx, dy) = Compass8::step(l.anchor);
    // Which way the text leaves the frame on each axis; 0: it stays along the edge.
    let (out_x, out_y) = match (l.outside, l.rotation) {
        (false, _) => (0, 0),
        (true, TextTurn::Upright) if dy != 0 => (0, dy),
        (true, TextTurn::Quarter) if dx != 0 => (dx, 0),
        (true, _) => (dx, dy),
    };
    // The point on an axis, and the side of it the text's box is on (1: up or right of it).
    let along = |side: i8, out: i8, lo: f64, hi: f64| {
        let edge = match side {
            1 => hi,
            -1 => lo,
            _ => (lo + hi) / 2.0,
        };
        let inset = if l.outside && out == 0 { 0.0 } else { LABEL_INSET };
        let grows = if out == 0 { -side } else { out };
        (edge + inset * f64::from(grows), grows)
    };
    let ((x, right), (y, up)) = (along(dx, out_x, lo.x, hi.x), along(dy, out_y, lo.y, hi.y));
    // A text turned a quarter has its start at the bottom of its box on the page, and its top at the left.
    let (halign, valign) = match l.rotation {
        TextTurn::Upright => (
            match right {
                1 => H::Left,
                -1 => H::Right,
                _ => H::Center,
            },
            match up {
                1 => V::Bottom,
                -1 => V::Top,
                _ => V::Middle,
            },
        ),
        TextTurn::Quarter => (
            match up {
                1 => H::Left,
                -1 => H::Right,
                _ => H::Center,
            },
            match right {
                1 => V::Top,
                -1 => V::Bottom,
                _ => V::Middle,
            },
        ),
    };
    BoxLabelText { rep, text, at: Pt::new(x, y), halign, valign, rotation: l.rotation }
}

/// The labels of the boxes and the devices' outlines on `page`, as drawn.
pub fn labels_on_page(doc: &Document, page: PageId) -> Vec<BoxLabelText> {
    let mut out: Vec<BoxLabelText> = boxes_on(doc, page).iter().map(drawn_label).collect();
    out.extend(outlines::outlines_on(doc, page).iter().map(|o| outlines::drawn_label(doc, o)));
    out
}

/// The polyline item on `page` whose outline passes within `tol` of `at` (any, closed or not:
/// the command says which ones are refused).
pub fn outline_at(doc: &Document, page: ecad_model::PageId, at: ecad_model::Pt, tol: f64) -> Option<ecad_model::ItemId> {
    doc.items()
        .iter()
        .filter(|(_, i)| i.page == page)
        .filter_map(|(id, i)| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, closed, .. }) => {
                let n = vertices.len();
                let segs = if *closed { n } else { n.saturating_sub(1) };
                let d = (0..segs)
                    .filter_map(|k| Some(at.dist(ecad_model::geometry::geom::nearest_on_segment(at, *vertices.get(k)?, *vertices.get((k + 1) % n)?))))
                    .fold(f64::INFINITY, f64::min);
                (d <= tol).then_some((d, *id))
            }
            _ => None,
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Pt> {
        vec![Pt::new(x0, y0), Pt::new(x1, y0), Pt::new(x1, y1), Pt::new(x0, y1)]
    }

    #[test]
    fn containment_is_even_odd_with_the_outline_inside() {
        let v = sq(0.0, 0.0, 10.0, 10.0);
        assert!(contains(&v, Pt::new(5.0, 5.0)));
        assert!(contains(&v, Pt::new(10.0, 5.0)));
        assert!(contains(&v, Pt::new(0.0, 0.0)));
        assert!(!contains(&v, Pt::new(10.1, 5.0)));
        // An L shape: the notch is outside.
        let l = vec![Pt::new(0.0, 0.0), Pt::new(20.0, 0.0), Pt::new(20.0, 10.0), Pt::new(10.0, 10.0), Pt::new(10.0, 20.0), Pt::new(0.0, 20.0)];
        assert!(contains(&l, Pt::new(5.0, 15.0)));
        assert!(!contains(&l, Pt::new(15.0, 15.0)));
        assert!((area(&l) - 300.0).abs() < 1e-9);
    }

    #[test]
    fn a_bow_tie_crosses_itself_and_a_square_does_not() {
        assert!(!crosses_itself(&sq(0.0, 0.0, 10.0, 10.0)));
        let bow = vec![Pt::new(0.0, 0.0), Pt::new(10.0, 10.0), Pt::new(10.0, 0.0), Pt::new(0.0, 10.0)];
        assert!(crosses_itself(&bow));
    }

    #[test]
    fn natural_order_compares_numbers_by_value() {
        let mut v = vec!["+CP10", "+CP2", "+CP1", "+FIELD"];
        v.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(v, ["+CP1", "+CP2", "+CP10", "+FIELD"]);
    }
}
