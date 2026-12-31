//! The page type catalogue (`page`).
//!
//! A page type says what a page is: Front sheet, Schematic, Network, Single-line, Panel layout,
//! Report, or a project's own. It brings the page's sheet, frame style, title block and zones, and
//! says which generated kinds its pages may be (the hidden field `holds`: Cover sheet holds the
//! cover, revision history and contents, Report the report kinds; an own type holds what the type
//! it was copied from holds). A type never decides where a page goes or how it is numbered,
//! and it has no position (a setting a user could not tell the effect of is not offered).
//!
//! # Semantics
//! - A page's type ([`type_of`]) is its own `page.type` when that names a type that exists, else
//!   from its generated kind, else `schematic`. `ecad_model::document::sheet` holds the
//!   rule, so the sheet the model resolves and the type shown here always agree.
//! - Every built-in takes the project's sheet and frame; only
//!   the front and report types (and Panel layout) draw no zones.
//! - A malformed field value reads as absent and falls through; Checks reports it.
//!
//! This module draws nothing and records nothing.

use ecad_model::document::sheet::{self as msheet, PROJECT_SHEET, SheetSpec};
use ecad_model::objects::styles::PageType;
use ecad_model::objects::styles::page::{TypeBlock, TypeFrame, TypeSheet};
use ecad_model::{Document, PageId, StyleRef, Word};

use crate::CmdError;
use ecad_model::GenKind;
use ecad_model::registry::data::Slot;
use ecad_model::registry::styles::{Builtin, Catalogue, Field};
use ecad_model::registry::{Kind, Value};

fn is_sheet(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case(PROJECT_SHEET) || SheetSpec::parse(s).is_ok()
}

fn is_frame(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case(PROJECT_SHEET) || StyleRef::parse(s).is_some()
}

/// The value a type's `title_block` holds to draw its frame's own block (otherwise a
/// frame style ID whose block the type's pages borrow).
pub const OWN_BLOCK: &str = "frame";

fn is_title_block(s: &str) -> bool {
    s.trim().eq_ignore_ascii_case(OWN_BLOCK) || StyleRef::parse(s).is_some()
}
/// What generated kinds a type holds: none (drawn pages), the front kinds, the report kinds.
pub(crate) const HOLDS: &[&str] = &["none", "front", "report"];

static FIELDS: [Field; 7] = [
    Field {
        key: "sheet",
        label: "Sheet",
        kind: Kind::Parsed { max_chars: 64, parse: is_sheet },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "frame",
        label: "Frame style",
        kind: Kind::Parsed { max_chars: 40, parse: is_frame },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field {
        key: "title_block",
        label: "Title block",
        kind: Kind::Parsed { max_chars: 40, parse: is_title_block },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
    Field { key: "zones", label: "Zones", kind: Kind::Flag, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    // Off, the type's pages get no electrical checks, cross-references or
    // numbering.
    Field { key: "checks", label: "Checks and references", kind: Kind::Flag, slot: Slot::new(&crate::defaults::data::DATA), over: None },
    // Not shown: copied with the type, so an own type holds what its source holds.
    Field { key: "holds", label: "Generated kinds", kind: Kind::Choice(HOLDS), slot: Slot::new(&crate::defaults::data::DATA), over: None },
    // The scale a new panel layout page of the type takes.
    Field {
        key: "scale",
        label: "Scale",
        kind: Kind::Choice(<ecad_model::objects::panel::Scale as Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    },
];

static BUILTINS: [Builtin; 7] = [
    Builtin { id: "front", name: "Cover sheet", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "schematic", name: "Schematic", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "network", name: "Network", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "singleline", name: "Single-line", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "panel", name: "Panel layout", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "report", name: "Report", slot: Slot::new(&crate::defaults::data::DATA) },
    Builtin { id: "plain", name: "Plain", slot: Slot::new(&crate::defaults::data::DATA) },
];

fn choices() -> Vec<&'static ecad_model::registry::Entry> {
    vec![&crate::defaults::pages::PAGE_TYPE]
}

/// The page type catalogue.
pub static CATALOGUE: Catalogue = Catalogue {
    catalogue: ecad_model::StyleCatalogue::Page,
    plural: "Page types",
    one: "Page type",
    fields: &FIELDS,
    builtins: &BUILTINS,
    choices,
    project_field: None,
    body,
    typed: None,
    adjust: None,
    set: set_body,
    implicit,
    reach: page_reach,
};

/// The value field `key` of a page style record holds.
fn body<'a>(_: &'a ecad_model::Document, b: &'a ecad_model::objects::styles::StyleBody, key: &str) -> Option<Value<'a>> {
    match b {
        ecad_model::objects::styles::StyleBody::Page(t) => get(t, key),
        _ => None,
    }
}

/// The built-in Cover sheet type (ID `front`).
pub(crate) const FRONT: &str = "front";
/// The built-in Schematic type, a page's type when nothing else says.
pub const SCHEMATIC: &str = "schematic";
/// The built-in Panel layout type (its pages are made by location).
pub const PANEL: &str = "panel";
/// The built-in Report type.
pub const REPORT: &str = "report";

use ecad_model::objects::styles::page::Holds;

/// What a type must hold to take pages of `kind`: a cover, revision history or contents is a
/// Front sheet page, every other kind a Report page.
pub fn holds_of_kind(kind: GenKind) -> Holds {
    match kind {
        GenKind::Cover | GenKind::Revisions | GenKind::Contents => Holds::Front,
        _ => Holds::Report,
    }
}

/// What a page type brings to its pages.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeDraw {
    /// `None`: the project's sheet.
    pub sheet: Option<SheetSpec>,
    /// `None`: the `print.frame.style` choice, as before types.
    pub frame: Option<StyleRef>,

    /// `None`: the frame's own block; else the frame style whose block the pages borrow.
    pub title_block: Option<StyleRef>,
    pub zones: bool,
    pub holds: Holds,
    /// Checks and references.
    pub checks: bool,
}

fn field<'a>(doc: &'a Document, id: &StyleRef, key: &str) -> Option<ecad_model::registry::Resolved<'a>> {
    ecad_model::registry::styles::field_of(doc, &crate::styles::page::CATALOGUE, id, key, None)
}

/// What type `id` brings. Never fails: a malformed field falls through.
pub fn draw_of(doc: &Document, id: &StyleRef) -> TypeDraw {
    let sheet = msheet::type_sheet(doc, id);
    let frame = field(doc, id, "frame")
        .map(|r| r.text())
        .filter(|t| !t.trim().eq_ignore_ascii_case(PROJECT_SHEET))
        .and_then(|t| StyleRef::parse(&t))
        .filter(|f| ecad_model::document::sheet::frame_exists(doc, f));
    let title_block = field(doc, id, "title_block")
        .map(|r| r.text())
        .filter(|t| !t.trim().eq_ignore_ascii_case(OWN_BLOCK))
        .and_then(|t| StyleRef::parse(&t))
        .filter(|f| ecad_model::document::sheet::frame_exists(doc, f));
    let zones = field(doc, id, "zones").is_none_or(|r| ecad_model::naming::words::flag(r.word()) != Some(false));
    let holds = field(doc, id, "holds").and_then(|r| <Holds as Word>::parse(r.word())).unwrap_or(Holds::None);
    let checks = msheet::type_checks(doc, id);
    TypeDraw { sheet, frame, title_block, zones, holds, checks }
}

/// The type of `page`.
pub fn type_of(doc: &Document, page: PageId) -> StyleRef {
    match doc.pages().get(&page) {
        Some(p) => msheet::page_type_of(doc, p),
        None => StyleRef::Builtin(SCHEMATIC.to_string()),
    }
}

/// The type a page of generated kind `kind` (or a drawn page, `None`) has with no `page.type`.
pub fn derived(kind: Option<GenKind>) -> StyleRef {
    let kind = kind.map_or(ecad_model::PageKind::Drawn, ecad_model::PageKind::generated);
    StyleRef::Builtin(msheet::derived_page_type(kind).to_string())
}

/// The frame style `page` is drawn with: `ecad_model::document::sheet::frame_style`, the one resolver (the
/// page's own, its page type's, the project's, the standard's, the built-in).
pub fn frame_style(doc: &Document, page: PageId) -> StyleRef {
    msheet::frame_style(doc, page)
}

/// A built-in's fixed subtitle on the Settings table; own types have none.
pub fn subtitle(id: &StyleRef) -> &'static str {
    match id {
        StyleRef::Builtin(w) => match w.as_str() {
            "front" => "Cover, revisions, contents",
            "network" => "From ports and cables",
            "singleline" => "From the load tree",
            "panel" => "Panels and doors to scale",
            "report" => "Parts, cables, terminal blocks, PLC",
            "plain" => "Imported drawings and notes",
            _ => "",
        },
        StyleRef::Own(_) => "",
    }
}

/// The generated kinds a type that `holds` them takes, in the picker's order.
pub fn kinds(holds: Holds) -> &'static [GenKind] {
    match holds {
        Holds::Front => &[GenKind::Cover, GenKind::Revisions, GenKind::Contents],
        Holds::Report => &[GenKind::TerminalBlocks, GenKind::PlcNodes, GenKind::IoTest, GenKind::Network],
        Holds::None => &[],
    }
}

/// The types `page` can be changed to, with their names, in the catalogue's order: a generated page's hold its kind; a panel layout
/// page's are Panel layout and the project's own drawn types; a drawn page's are every other drawn type.
pub fn takes(doc: &Document, page: PageId) -> Vec<(StyleRef, String)> {
    let Some(kind) = doc.pages().get(&page).map(|p| p.kind) else { return Vec::new() };
    let fits = |id: &StyleRef| match kind.generated_kind() {
        Some(k) => draw_of(doc, id).holds == holds_of_kind(k),
        None if kind.enclosure().is_some() => panel_only(id) || (matches!(id, StyleRef::Own(_)) && draw_of(doc, id).holds == Holds::None),
        None => !panel_only(id) && draw_of(doc, id).holds == Holds::None,
    };
    ordered(doc).into_iter().filter(|r| fits(&r.id)).map(|r| (r.id, r.name)).collect()
}

/// The value `page.type` takes to make `page` one of type `to`: `None` clears it, where `to` is the type its kind gives.
pub fn stored_as(doc: &Document, page: PageId, to: &StyleRef) -> Option<String> {
    let kind = doc.pages().get(&page)?.kind;
    (StyleRef::Builtin(msheet::derived_page_type(kind).to_string()) != *to).then(|| to.text())
}

/// Whether changing `page` to type `to` takes devices or wires drawn on it out of the checks, cross-references and numbering.
pub fn leaves_out(doc: &Document, page: PageId, to: &StyleRef) -> bool {
    let drawn = || doc.representations_on(page).next().is_some() || doc.routes_on(page).next().is_some();
    msheet::page_checks(doc, page) && !msheet::type_checks(doc, to) && drawn()
}

/// The scale a new panel layout page of type `id` takes (its `scale` field; the built-in is 1:4).
pub fn scale_of(doc: &Document, id: &StyleRef) -> ecad_model::objects::panel::Scale {
    field(doc, id, "scale").and_then(|r| Word::parse(r.word())).unwrap_or_default()
}

/// Whether type `id` is the built-in Panel layout: its pages are made by location (`newpage {location}`).
pub(crate) fn panel_only(id: &StyleRef) -> bool {
    matches!(id, StyleRef::Builtin(w) if w == PANEL)
}

/// The refusal of `newpage {type: "panel"}` with no location.
pub(crate) const PANEL_BY_LOCATION: &str = "A panel layout page is made for a location: choose New page, the type Panel layout, then the location (typed: newpage {\"location\": \"+CP1\"}).";

/// Whether type `id` holds generated pages only (the built-in Front sheet and Report):
/// `newpage {type}` with no `generated` is refused for them.
pub(crate) fn generated_only(id: &StyleRef) -> bool {
    matches!(id, StyleRef::Builtin(w) if w == FRONT || w == REPORT)
}

/// The types in the picker's and the table's order: the catalogue's (built-ins in their order,
/// then own types by name).
pub fn ordered(doc: &Document) -> Vec<ecad_model::registry::styles::Row> {
    ecad_model::registry::styles::rows(doc, &CATALOGUE)
}

/// How many pages have each type, in one pass over the pages (asked on demand: the Settings
/// table and the picker, never per op).
pub fn counts(doc: &Document) -> std::collections::BTreeMap<StyleRef, usize> {
    let mut out = std::collections::BTreeMap::new();
    for p in doc.pages().values() {
        *out.entry(msheet::page_type_of(doc, p)).or_insert(0) += 1;
    }
    out
}

/// Whether record `r` of a page type names frame style `frame`, for its frame or for its title block.
fn names_frame(r: &ecad_model::objects::styles::StyleRecord, frame: &StyleRef) -> bool {
    let ecad_model::objects::styles::StyleBody::Page(t) = &r.body else { return false };
    matches!(&t.frame, Some(TypeFrame::Style(id)) if id == frame) || matches!(&t.title_block, Some(TypeBlock::Style(id)) if id == frame)
}

/// The page types that name frame style `frame`, for their frame or for their title block, in the table's order.
pub fn types_with_frame(doc: &Document, frame: &StyleRef) -> Vec<ecad_model::registry::styles::Row> {
    let named = |id: &StyleRef| {
        let of = |layer| ecad_model::registry::styles::record(doc, layer, ecad_model::StyleCatalogue::Page, id);
        [ecad_model::StyleLayer::Project, ecad_model::StyleLayer::Standard].into_iter().filter_map(of).any(|r| names_frame(r, frame))
    };
    ordered(doc).into_iter().filter(|r| named(&r.id)).collect()
}

/// How many pages take their frame and their sheet from the project.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Follow {
    /// Pages with the project's frame, and pages whose frame is their own or their type's.
    pub frame: usize,
    pub own_frame: usize,
    /// Pages on the project's sheet: neither their frame, they themselves nor their type have one.
    pub sheet: usize,
}

/// How many pages of `doc` follow the project's frame and its sheet.
pub fn pages_following(doc: &Document) -> Follow {
    let mut out = Follow::default();
    for (id, page) in doc.pages() {
        let own = page.display.get(msheet::FRAME_STYLE_KEY).and_then(|v| StyleRef::parse(v)).is_some_and(|f| msheet::frame_exists(doc, &f));
        *(if own || msheet::page_type_frame(doc, *id).is_some() { &mut out.own_frame } else { &mut out.frame }) += 1;
        let reads = |s: Option<SheetSpec>| s.is_some_and(|s| s.check().is_ok());
        if msheet::frame_sheet(doc, *id).is_none() && !reads(page.sheet) && !reads(msheet::page_type_sheet(doc, *id)) {
            out.sheet += 1;
        }
    }
    out
}

/// Whether the project, and whether its standard, gives its pages frame style `frame`.
pub fn frame_choosers(doc: &Document, frame: &StyleRef) -> [bool; 2] {
    let names =
        |p: Option<&ecad_model::Properties>| p.and_then(|p| p.get(msheet::FRAME_STYLE_KEY)).and_then(|v| StyleRef::parse(v)).as_ref() == Some(frame);
    [names(Some(doc.display())), names(doc.standard().map(|s| &s.values))]
}

/// The ops that move the page types, and the pages with a title block of their own, from frame style `from` to `to`.
pub(crate) fn move_frame(doc: &Document, from: &StyleRef, to: &StyleRef) -> Vec<ecad_model::Op> {
    use ecad_model::Op;
    let catalogue = ecad_model::StyleCatalogue::Page;
    let mut out = Vec::new();
    for layer in [ecad_model::StyleLayer::Project, ecad_model::StyleLayer::Standard] {
        for (id, before) in ecad_model::registry::styles::records(doc, layer, catalogue).filter(|(_, r)| names_frame(r, from)) {
            let mut after = before.clone();
            if let ecad_model::objects::styles::StyleBody::Page(t) = &mut after.body {
                if t.frame == Some(TypeFrame::Style(from.clone())) {
                    t.frame = Some(TypeFrame::Style(to.clone()));
                }
                if t.title_block == Some(TypeBlock::Style(from.clone())) {
                    t.title_block = Some(TypeBlock::Style(to.clone()));
                }
            }
            out.push(Op::SetStyle { layer, catalogue, id: id.clone(), before: Some(before.clone()), after: Some(after) });
        }
    }
    for (id, before) in doc.pages().iter().filter(|(_, p)| p.title_block.as_ref() == Some(from)) {
        let after = ecad_model::Page { title_block: Some(to.clone()), ..before.clone() };
        out.push(Op::ModifyPage { id: *id, before: before.clone(), after });
    }
    out
}

/// The pages of type `id`, in page order.
pub fn pages_of(doc: &Document, id: &StyleRef) -> Vec<PageId> {
    doc.page_order().iter().copied().filter(|p| doc.pages().get(p).is_some_and(|x| msheet::page_type_of(doc, x) == *id)).collect()
}

/// The pages a `SetStyle` of catalogue `page` reaches, worked out on the
/// document before it: those whose `page.type` names the type, and those whose resolved type it
/// is. With whether it changes their sheet (the per-page sheet path: their grids and the
/// references to items on them). `None` for any other op. One pass over the pages.
pub fn touched_by(doc: &Document, op: &ecad_model::Op) -> Option<(Vec<PageId>, bool)> {
    let ecad_model::Op::SetStyle { catalogue, id, before, after, .. } = op else { return None };
    reach(doc, *catalogue, id, before.as_ref(), after.as_ref())
}

/// [`touched_by`] for a style effect: the pages a record of catalogue `page` set from `before` to
/// `after` reaches, and whether their sheet changes. `None` for any other catalogue.
pub(crate) fn touched_by_effect(doc: &Document, effect: &ecad_model::document::effect::Effect<'_>) -> Option<(Vec<PageId>, bool)> {
    let ecad_model::document::effect::Effect::Style { catalogue, id, before, after, .. } = effect else { return None };
    reach(doc, *catalogue, id, *before, *after)
}

fn reach(
    doc: &Document, catalogue: ecad_model::StyleCatalogue, id: &ecad_model::StyleRef, before: Option<&ecad_model::StyleRecord>,
    after: Option<&ecad_model::StyleRecord>,
) -> Option<(Vec<PageId>, bool)> {
    if catalogue != ecad_model::StyleCatalogue::Page {
        return None;
    }
    let text = id.text();
    let pages = doc
        .page_order()
        .iter()
        .copied()
        .filter(|p| doc.pages().get(p).is_some_and(|x| x.page_type.as_ref().is_some_and(|v| v.text() == text) || msheet::page_type_of(doc, x) == *id))
        .collect();
    let sheet = |r: Option<&ecad_model::StyleRecord>| r.and_then(|r| r.body.page()).and_then(|p| p.sheet);
    // A new or removed record can also make a `page.type` start or stop naming a type.
    let sheet_changed = sheet(before) != sheet(after) || before.is_none() != after.is_none();
    Some((pages, sheet_changed))
}

/// The refusal for a generated `kind` given a type of the wrong position.
pub(crate) fn kind_refusal(kind: GenKind) -> String {
    let (one, ty) = match holds_of_kind(kind) {
        Holds::Front => ("Cover sheet", "Cover sheet"),
        _ => ("Report", "Report"),
    };
    format!("A {} page is a {one} page; choose a {ty} type.", kind.title().to_lowercase())
}

/// The refusal for a generated-only type with no `generated`.
pub(crate) fn generated_refusal(doc: &Document, id: &StyleRef) -> String {
    let pos = draw_of(doc, id).holds;
    let list: Vec<String> = kinds(pos).iter().map(|k| format!("\"{}\"", ecad_model::Word::word(*k))).collect();
    let words = match list.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    };
    format!("A {} page is generated: give generated: {words}.", ecad_model::registry::styles::name(doc, &crate::styles::page::CATALOGUE, id))
}

/// The value of field `key` that `t` sets, if it sets one.
pub fn get<'a>(t: &'a PageType, key: &str) -> Option<Value<'a>> {
    match key {
        "sheet" => t.sheet.map(|v| match v {
            TypeSheet::Project => Value::Text(PROJECT_SHEET),
            TypeSheet::Sheet(s) => Value::Sheet(s),
        }),
        "frame" => t.frame.as_ref().map(|v| match v {
            TypeFrame::Project => Value::Text(PROJECT_SHEET),
            TypeFrame::Style(id) => Value::of_style(id),
        }),
        "title_block" => t.title_block.as_ref().map(|v| match v {
            TypeBlock::Frame => Value::Text(OWN_BLOCK),
            TypeBlock::Style(id) => Value::of_style(id),
        }),
        "zones" => t.zones.map(Value::Flag),
        "checks" => t.checks.map(Value::Flag),
        "holds" => t.holds.map(|v| Value::Choice(v.word())),
        "scale" => t.scale.map(|v| Value::Choice(v.word())),
        _ => None,
    }
}

/// Set (`Some`) or clear (`None`) field `key` of `t` from its text, as the `style` command
/// checked it.
///
/// # Errors
/// An unknown field, or text the field does not take, in words.
pub fn set(t: &mut PageType, key: &str, value: Option<&str>) -> Result<(), CmdError> {
    let bad = |what: &str| CmdError::refused(format!("{key} takes {what}, not {:?}.", value.unwrap_or_default()));
    let flag = |v: &str| ecad_model::naming::words::flag(v).ok_or_else(|| bad("yes or no"));
    match (key, value) {
        ("sheet", None) => t.sheet = None,
        ("frame", None) => t.frame = None,
        ("title_block", None) => t.title_block = None,
        ("zones", None) => t.zones = None,
        ("checks", None) => t.checks = None,
        ("holds", None) => t.holds = None,
        ("scale", None) => t.scale = None,
        ("sheet", Some(v)) => t.sheet = Some(TypeSheet::parse(v).ok_or_else(|| bad("project or a sheet"))?),
        ("frame", Some(v)) => t.frame = Some(TypeFrame::parse(v).ok_or_else(|| bad("project or a frame style"))?),
        ("title_block", Some(v)) => t.title_block = Some(TypeBlock::parse(v).ok_or_else(|| bad("frame or a frame style"))?),
        ("zones", Some(v)) => t.zones = Some(flag(v)?),
        ("checks", Some(v)) => t.checks = Some(flag(v)?),
        ("holds", Some(v)) => t.holds = Some(Word::parse(v).ok_or_else(|| bad(&HOLDS.join(", ")))?),
        ("scale", Some(v)) => t.scale = Some(Word::parse(v).ok_or_else(|| bad(&<ecad_model::objects::panel::Scale as Word>::WORDS.join(", ")))?),
        _ => return Err(CmdError::refused(format!("Page types have no field {key:?}."))),
    }
    Ok(())
}

/// [`set`] on a record body of this catalogue.
fn set_body(b: &mut ecad_model::objects::styles::StyleBody, key: &str, value: Option<&str>) -> Result<(), ecad_model::registry::styles::Refused> {
    match b {
        ecad_model::objects::styles::StyleBody::Page(x) => set(x, key, value).map_err(|e| ecad_model::registry::styles::Refused(e.to_string())),
        other => Err(crate::styles::wrong_body(other, CATALOGUE.one)),
    }
}

/// Pages with no own type whose generated kind (or none) gives `id`.
fn implicit(doc: &Document, _: &ecad_model::registry::Entry, id: &StyleRef) -> usize {
    doc.pages()
        .values()
        .filter(|p| !p.page_type.as_ref().is_some_and(|t| ecad_model::registry::styles::exists(doc, &CATALOGUE, t)))
        .filter(|p| ecad_model::document::sheet::page_type_of(doc, p) == *id)
        .count()
}

/// A page type reaches its pages only.
fn page_reach(doc: &Document, op: &ecad_model::Op, _: &StyleRef) -> ecad_model::registry::styles::Reach {
    match touched_by(doc, op) {
        Some((pages, _)) => ecad_model::registry::styles::Reach::Only(pages.into_iter().collect()),
        None => ecad_model::registry::styles::Reach::Also(std::collections::BTreeSet::new()),
    }
}
