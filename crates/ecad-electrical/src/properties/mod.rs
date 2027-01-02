//! The ECAD section of the canvas's Properties palette (moved out of the
//! engine): the sections and rows shown for picked objects, built as a plain copy the
//! UI draws, and the command line a row edit writes. Edits go through the
//! commands' JSON forms (`setprop`, `pageprops`, `projectprops`), never through here.
//!
//! # Update map (`HOW-WE-WORK.md` "Derived views")
//! A [`PropsView`] names the objects its rows read ([`PropsView::deps`]). It is rebuilt when the
//! selection or the active page changes, and after a change whose Properties-feed set
//! ([`crate::views::PropsFeed`]) meets those
//! objects (or that could touch anything, `None`); every other change leaves it as it is. A build
//! reads the selected objects, their pages and the project's properties only: O(selected).
//!
//! This module intentionally contains **no** selection picking (drawing handles are the engine's,
//! which builds the view from them), and excludes editing several kinds at once, cable members and
//! cores (read only here), and free project properties (Project Properties holds them).

pub mod commands;
pub(crate) mod row;
pub(crate) mod view;
use crate::checks::{Fill, Sentence};
use crate::circuits::paths::Paths;
use ecad_model::objects::fields::{FieldId, Object};
use std::collections::{BTreeMap, BTreeSet};

use crate::references::commands::change;
use ecad_model::Word;
use ecad_model::document::book::{Book, FUNCTION_KEY, LOCATION_KEY, NUMBER_KEY};
use ecad_model::objects::aid::ReferenceDirection;
use ecad_model::{CableId, DeviceId, Document, End, ObjectRef, PageId, Subject, WireId};

/// What a row edits, as the command that writes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    Page(PageId),
    Project,
    Devices(Vec<DeviceId>),
    /// Continuation arrows.
    Aids(Vec<ecad_model::AidId>),
    Wire(WireId),
    /// A drawn line with a free end, which carries no wire yet.
    Line(ecad_model::RouteId),
    Cable(CableId),
    /// A cable's reference end.
    Reference(ecad_model::RepresentationId),
}

/// What a section is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionKind {
    Page,
    Box,
    /// A device's outline.
    Outline,
    /// A line or a busbar of a single-line page.
    SingleLine,
    Device,
    Continuation,
    Wire,
    /// A drawn line with a free end.
    Line,
    Cable,
    Reference,
    JumperBar,
    /// The objects selected on the page, by element name.
    Objects,
}

impl SectionKind {
    /// The word that names the section in ids and in the agent's reads.
    pub fn word(self) -> &'static str {
        match self {
            SectionKind::Page => "page",
            SectionKind::Box => "box",
            SectionKind::Outline => "outline",
            SectionKind::SingleLine => "single_line",
            SectionKind::Device => "device",
            SectionKind::Continuation => "continuation",
            SectionKind::Wire => "wire",
            SectionKind::Line => "line",
            SectionKind::Cable => "cable",
            SectionKind::Reference => "reference",
            SectionKind::JumperBar => "jumper_bar",
            SectionKind::Objects => "objects",
        }
    }
}

/// One section: `ECAD · PAGE 105`, its rows, a note and the buttons it offers.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    pub title: String,
    pub kind: SectionKind,
    pub target: Option<Target>,
    pub rows: Vec<Row>,
    pub note: Option<String>,
    pub buttons: Vec<Button>,
}

/// A button a section offers: what it does, with what it acts on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Button {
    /// **Go to** a cable reference.
    GoTo(ecad_model::RepresentationId),
    /// **Show plan**: Terminals ▸ Strips on this strip.
    ShowPlan(DeviceId),
    /// **Show cores**: a cable's cores.
    ShowCores(ecad_model::CableId),
    /// A device reference's go-to: from `source` to `target` (the coil when `None`), shown as `label`.
    RefGoto { source: ecad_model::RepresentationId, target: Option<ecad_model::RepresentationId>, label: String },
}

impl Button {
    /// The words on the button.
    pub fn label(&self) -> &str {
        match self {
            Button::GoTo(_) => "Go to",
            Button::ShowPlan(_) => "Show plan",
            Button::ShowCores(_) => "Show cores",
            Button::RefGoto { label, .. } => label,
        }
    }
}

impl Section {
    /// The title without the `ECAD · ` that marks it in the host's Properties palette.
    pub fn shown_title(&self) -> &str {
        self.title.trim_start_matches("ECAD \u{b7} ")
    }
}

/// The whole ECAD section for one selection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PropsView {
    pub sections: Vec<Section>,
    /// The objects its rows read: a change touching none of them leaves it as it is.
    pub deps: BTreeSet<ObjectRef>,
}

/// The Sheet combo's choices for a page: the project's sheet, then the presets.
pub(crate) fn sheet_choices(doc: &Document) -> Vec<String> {
    let mut out = vec![format!("Project ({})", doc.sheet().summary())];
    out.extend(ecad_model::document::papers::presets().iter().map(|p| p.name.clone()));
    out
}

/// The keys of a page's type and folder rows: `setdefault` and `movepage` change them, not `pageprops`.
pub const PAGE_TYPE_ROW: &str = "page_type";
pub const FOLDER_ROW: &str = "folder";

/// The properties of `page`: its number, description, location, function, sheet, type and folder, its user fields that have a name,
/// and which texts it shows.
pub fn page_section(doc: &Document, registry: &ecad_model::registry::data::Registry, page: PageId) -> Section {
    let book = Book::of(doc);
    let pg = doc.pages().get(&page);
    let number = book.number(doc, page);
    let mut rows =
        vec![Row::rw(NUMBER_KEY, "Number", number.clone()), Row::rw("title", "Description", pg.map(|x| x.title.to_string()).unwrap_or_default())];
    for (key, label) in [(LOCATION_KEY, "Location"), (FUNCTION_KEY, "Function")] {
        // Stored as entry keys, shown as tags (page and project fields).
        let shown = |v: Option<String>| v.map(|v| crate::locations::designations::display(doc, key, &v));
        let a = crate::locations::designations::Aspect::of_property(key);
        let own = a.and_then(|a| pg.and_then(|x| crate::locations::designations::page_key(x, a)));
        let mut r = match shown(own) {
            Some(v) => Row::rw(key, label, v),
            None => {
                let by_kind = a.and_then(|a| pg.and_then(|x| crate::locations::kind_key(doc, x, a)));
                let from = match by_kind {
                    None => "project",
                    Some(_) if pg.is_some_and(|x| x.kind.report().is_some()) => "report",
                    Some(_) => "enclosure",
                };
                let inherited = shown(a.and_then(|a| crate::locations::designations::inherited_key(doc, page, a)));
                let mut r = Row::rw(key, label, inherited.as_ref().map(|v| format!("{v} ({from})")).unwrap_or_default());
                r.inherited = inherited.is_some();
                r
            }
        };
        (r.choices, r.entries) = tags(doc, key);
        rows.push(r);
    }
    let mut sheet = Row::rw(
        ecad_model::document::sheet::SHEET_KEY,
        "Sheet",
        match pg.and_then(|x| x.sheet) {
            Some(t) => t.text(),
            None => format!("Project ({})", doc.sheet().summary()),
        },
    );
    sheet.choices = sheet_choices(doc);
    rows.push(sheet);
    let page_type = crate::styles::page::type_of(doc, page);
    rows.push(Row::ro(PAGE_TYPE_ROW, "Type", ecad_model::registry::styles::name(doc, &crate::styles::page::CATALOGUE, &page_type)));
    let folder = ecad_model::document::book::folder_of(doc, page).filter(|f| doc.folders().contains_key(f));
    let path = crate::releases::revisions::folder_path(doc, folder);
    rows.push(Row::ro(FOLDER_ROW, "Folder", if path.is_empty() { TOP_LEVEL.into() } else { path }));
    rows.extend(user_rows(doc, Object::Page, &pg.map(|x| &x.user).into_iter().collect::<Vec<_>>()));
    // The page's Texts group.
    text_rows(doc, registry, TextsAt::Page(page), &mut rows);
    Section {
        title: format!("ECAD · PAGE {number}"),
        kind: SectionKind::Page,
        target: Some(Target::Page(page)),
        rows,
        note: None,
        buttons: Vec::new(),
    }
}

/// The user fields of `object` that have a name, each with the one value `of` (the objects shown) say, or `*varies*`; under one
/// that does not fit its field's kind, what is wrong with it.
fn user_rows(doc: &Document, object: Object, of: &[&ecad_model::UserValues]) -> Vec<Row> {
    let row = |(n, name): (ecad_model::UserFieldNo, String)| {
        let values: BTreeSet<_> = of.iter().map(|u| u.get(&n)).collect();
        let varies = values.len() > 1;
        let value = if varies { "*varies*".into() } else { values.into_iter().flatten().next().map(ToString::to_string).unwrap_or_default() };
        let field = n.field(object);
        let choices = match field.map(|f| crate::user_fields::kind(doc, f)) {
            Some(ecad_model::UserFieldKind::List(all)) => all.iter().map(ToString::to_string).collect(),
            Some(ecad_model::UserFieldKind::Text | ecad_model::UserFieldKind::Number) | None => Vec::new(),
        };
        let below = field.filter(|_| !varies && !value.is_empty()).and_then(|f| crate::user_fields::problem(doc, f, &value));
        Row { place: DevicePlace::User, varies, choices, below, ..Row::rw(crate::user_fields::key(n), &name, value) }
    };
    crate::user_fields::named(doc, object).into_iter().map(row).collect()
}

/// The full designations of `key`'s aspect in the project's list, offered as completions, and their entries.
fn tags(doc: &Document, key: &str) -> (Vec<String>, Vec<crate::locations::designations::Entry>) {
    let entries = crate::locations::designations::Aspect::of_property(key).map(|a| crate::locations::designations::entries(doc, a));
    let entries = entries.unwrap_or_default();
    (entries.iter().map(|e| e.designation.clone()).collect(), entries)
}

/// A location box: Function and Location (editable, either may
/// be empty), Shows, where its name goes, Panel temperature and Style (editable; unset shows the project's, faint), the
/// computed inside temperature of the enclosure at its location (read only, from Heat; a warning
/// note when it is above the panel temperature the ratings use), Vertices and Devices inside.
/// `tree` is the kept load tree, if there is one (else it is traced here).
pub fn box_section(
    doc: &Document, registry: &ecad_model::registry::data::Registry, b: ecad_model::AidId, tree: Option<&crate::circuits::load_tree::LoadTree>,
) -> Section {
    use crate::locations::designations::{self as d, Aspect};
    let shape = doc.representations_of(Subject::Aid(b)).find_map(|(rid, r)| crate::locations::box_of_rep(doc, rid, r));
    let values = crate::locations::box_values(doc, b);
    let shown = |a: Aspect| values.and_then(|x| d::box_key(x, a)).map(|k| d::display(doc, a.property(), &k)).unwrap_or_default();
    let location = shown(Aspect::Location);
    let mut rows = Vec::new();
    for (key, label, a) in [(FUNCTION_KEY, "Function", Aspect::Function), (LOCATION_KEY, "Location", Aspect::Location)] {
        let mut r = Row::rw(key, label, shown(a));
        (r.choices, r.entries) = tags(doc, key);
        rows.push(r);
    }
    rows.push(box_shows_row(doc, values));
    rows.extend(crate::locations::name_place::rows(values.and_then(|x| x.label)));
    rows.push(box_temperature_row(doc, values));
    let computed = values.and_then(|x| x.location).and_then(|l| computed_inside(doc, l, tree));
    if let Some((t, reads)) = computed {
        let t = crate::devices::ratings::dataset::fmt_num(round1(t));
        rows.push(Row::ro(
            COMPUTED_INSIDE_KEY,
            "Computed inside (\u{b0}C)",
            match reads {
                InsideReads::Exactly => format!("{t} from Heat"),
                InsideReads::AtLeast => format!("at least {t} from Heat"),
                InsideReads::OrBelow => format!("{t} or below from Heat"),
            },
        ));
    }
    let note = computed.and_then(|(t, _)| hotter_note(doc, values, t));
    rows.push(box_style_row(doc, registry, b));
    let location = shape.as_ref().map_or(location, |s| crate::locations::label_of(s).0);
    if let Some(s) = &shape {
        rows.push(Row::ro("vertices", "Vertices", s.vertices.len().to_string()));
        let (n, keeps) = crate::locations::inside_counts(doc, s);
        let words = if keeps == 0 { n.to_string() } else { format!("{n}, {keeps} keep their own location") };
        rows.push(Row::ro("inside", "Devices inside", words));
    }
    Section {
        title: format!("ECAD · LOCATION BOX {location}"),
        kind: SectionKind::Box,
        target: Some(Target::Aids(vec![b])),
        rows,
        note,
        buttons: Vec::new(),
    }
}

/// A device's outline: the device it goes round, by its tag (editable), and what it is of.
pub fn outline_section(doc: &Document, a: ecad_model::AidId) -> Section {
    use crate::locations::outlines;
    let device = outlines::outline_values(doc, a).map(|o| o.device);
    let words = device.map(|c| outlines::device_words(doc, c)).unwrap_or_default();
    let mut rows = vec![Row::rw(outlines::DEVICE_KEY, "Device", words.clone())];
    if let Some(d) = device.and_then(|c| doc.devices().get(&c)).and_then(|d| d.description.as_ref()) {
        rows.push(Row::ro("description", "Description", d.to_string()));
    }
    Section {
        title: format!("ECAD · DEVICE OUTLINE {words}"),
        kind: SectionKind::Outline,
        target: Some(Target::Aids(vec![a])),
        rows,
        note: None,
        buttons: Vec::new(),
    }
}

/// What is on a single-line page and is no device: a line's cable and conductors; the name of the supply, a way or a busbar, and what each
/// carries. `None` for anything else.
pub fn single_line_section(doc: &Document, a: ecad_model::AidId) -> Option<Section> {
    use crate::single_line::{self as sl, commands as keys};
    use ecad_model::objects::devices::fields::FieldValue;
    let (title, rows) = match sl::of_aid(doc, a)? {
        ecad_model::SingleLine::Symbol(_) => return None,
        ecad_model::SingleLine::Supply(s) => {
            let name = s.name.as_ref().map(ToString::to_string).unwrap_or_default();
            let supply = sl::incoming_words(doc).unwrap_or_default();
            // The project's incoming supply is set in Settings, for the whole project.
            let rows = vec![
                Row::rw(keys::NAME_KEY, "Name", name.clone()),
                Row::ro(keys::SUPPLY_KEY, "Incoming supply", supply),
                Row::rw(keys::FAULT_LEVEL_KEY, "Fault level", s.fault_level.map(|l| l.to_string()).unwrap_or_default()),
            ];
            (format!("ECAD · SINGLE-LINE SUPPLY {name}"), rows)
        }
        ecad_model::SingleLine::Way(w) => {
            let name = w.name.as_ref().map(ToString::to_string).unwrap_or_default();
            let mut spare = Row::rw(keys::SPARE_KEY, "Spare", if w.spare { "yes" } else { "no" }.to_string());
            spare.choices = vec!["no".into(), "yes".into()];
            let rows = vec![
                Row::rw(keys::NAME_KEY, "Name", name.clone()),
                Row::rw(keys::POWER_KEY, "Rated power", w.power.map(FieldValue::show).unwrap_or_default()),
                Row::rw(keys::CURRENT_KEY, "Rated current", w.current.map(FieldValue::show).unwrap_or_default()),
                spare,
            ];
            (format!("ECAD · SINGLE-LINE WAY {name}"), rows)
        }
        ecad_model::SingleLine::Line(l) => {
            let tag = l.cable.map(|k| crate::cables::cable_title(doc, k)).unwrap_or_default();
            let mut cable = Row::rw(keys::CABLE_KEY, "Cable", tag.clone());
            cable.choices = doc.cables().keys().map(|k| crate::cables::cable_title(doc, *k)).collect();
            let by_type = l.cable.and_then(|k| sl::cable_conductors(doc, k)).map(sl::conductor_words);
            let conductors = match by_type {
                // What the cable's type says is not picked here.
                Some(words) => Row::ro(keys::CONDUCTORS_KEY, "Conductors", words),
                None => {
                    let mut r = Row::rw(keys::CONDUCTORS_KEY, "Conductors", l.conductors.map(sl::conductor_words).unwrap_or_default());
                    r.choices = sl::CONDUCTORS.iter().map(|(w, _)| (*w).to_string()).collect();
                    r
                }
            };
            (format!("ECAD · SINGLE-LINE FEED {tag}"), vec![cable, conductors])
        }
        ecad_model::SingleLine::Busbar(b) => {
            let name = b.name.as_ref().map(ToString::to_string).unwrap_or_default();
            let supply = b.supply.map(|s| s.to_string()).unwrap_or_default();
            let current = Row::rw(keys::CURRENT_KEY, "Rated current", b.rated_current.map(FieldValue::show).unwrap_or_default());
            let rows = vec![Row::rw(keys::NAME_KEY, "Name", name.clone()), Row::rw(keys::SUPPLY_KEY, "Supply", supply), current];
            (format!("ECAD · SINGLE-LINE BUSBAR {name}"), rows)
        }
    };
    let title = title.trim_end().to_string();
    Some(Section { title, kind: SectionKind::SingleLine, target: Some(Target::Aids(vec![a])), rows, note: None, buttons: Vec::new() })
}

/// The key of a location box's read-only Computed inside row (not a setprop key).
pub const COMPUTED_INSIDE_KEY: &str = "computed_inside";

use crate::panel::heat::InsideReads;

pub use crate::properties::row::{DevicePlace, Row, RowKind, TextLevel};

fn round1(t: f64) -> f64 {
    (t * 10.0).round() / 10.0
}

/// The computed inside temperature of the enclosure at location `l` (Heat, worked out from the loads
/// before derating), if it has one, and how it reads.
/// `tree` is the kept load tree, if there is one.
fn computed_inside(doc: &Document, l: ecad_model::LocationId, tree: Option<&crate::circuits::load_tree::LoadTree>) -> Option<(f64, InsideReads)> {
    let e = doc.enclosures().iter().find(|(_, e)| e.location == l).map(|(id, _)| *id)?;
    let budgets = match tree {
        Some(t) => {
            let opts = crate::circuits::budget::Options { diversity: true, all_start: crate::defaults::power::all_start(doc) };
            crate::panel::heat::budgets_with(doc, &crate::circuits::budget::budget(doc, t, opts, &|_| None))
        }
        None => crate::panel::heat::budgets(doc),
    };
    let b = budgets.into_iter().find(|x| x.enclosure == e)?;
    Some((b.inside()?, b.inside_reads()))
}

/// Whether location box `b` shows a computed inside temperature: its location has an enclosure.
pub fn box_shows_heat(doc: &Document, b: ecad_model::AidId) -> bool {
    let l = crate::locations::box_values(doc, b).and_then(|x| x.location);
    l.is_some_and(|l| doc.enclosures().values().any(|e| e.location == l))
}

/// The warning when the computed inside temperature `t` is above the panel temperature typed (the box's own, else the
/// project's), so that wires are rated at it.
fn hotter_note(doc: &Document, values: Option<&ecad_model::LocationBox>, t: f64) -> Option<String> {
    let fmt = crate::devices::ratings::dataset::fmt_num;
    let (used, whose) = match values.and_then(|x| x.panel_temperature) {
        Some(p) => (p.0, "typed here"),
        None => (
            ecad_model::registry::resolve(doc, &crate::defaults::rating::PANEL_TEMPERATURE, ecad_model::registry::Scope::project()).number(),
            "the project's",
        ),
    };
    (t > used).then(|| {
        format!(
            "Warning: the enclosure's computed inside temperature, {} \u{b0}C, is above the panel temperature {whose}, {} \u{b0}C. Its panel wires are rated at the computed one.",
            fmt(round1(t)),
            fmt(used)
        )
    })
}

/// What a box's label shows: its own choice, else the project's (faint).
fn box_shows_row(doc: &Document, values: Option<&ecad_model::LocationBox>) -> Row {
    use ecad_model::Word as _;
    use ecad_model::objects::aid::BoxShows;
    let own = values.and_then(|x| x.shows);
    let shown = own.unwrap_or_else(|| crate::defaults::print::box_shows(doc));
    let mut r = Row::rw(crate::locations::BOX_SHOWS_KEY, "Shows", shown.word().to_string());
    r.inherited = own.is_none();
    r.choices = BoxShows::WORDS.iter().map(ToString::to_string).collect();
    r
}

/// A box's Panel temperature row, in °C: its own, else the project's (faint).
fn box_temperature_row(doc: &Document, values: Option<&ecad_model::LocationBox>) -> Row {
    let key = crate::locations::PANEL_TEMPERATURE_KEY;
    let label = "Panel temperature (\u{b0}C)";
    match values.and_then(|x| x.panel_temperature) {
        Some(t) => Row::rw(key, label, crate::devices::ratings::dataset::fmt_num(t.0)),
        None => {
            let project =
                ecad_model::registry::resolve(doc, &crate::defaults::rating::PANEL_TEMPERATURE, ecad_model::registry::Scope::project()).number();
            Row { inherited: true, ..Row::rw(key, label, crate::devices::ratings::dataset::fmt_num(project)) }
        }
    }
}

/// A box's Style row: its own location style's name, else the project's (faint); the
/// location styles' names as choices.
fn box_style_row(doc: &Document, registry: &ecad_model::registry::data::Registry, b: ecad_model::AidId) -> Row {
    use ecad_model::registry::styles::{chosen, exists, name, rows};
    let cat = registry.catalogue(ecad_model::StyleCatalogue::Location);
    let own = crate::locations::box_values(doc, b).and_then(|x| x.style.as_ref()).filter(|s| cat.is_some_and(|c| exists(doc, c, s)));
    let project = || registry.find(LOCATION_STYLE_KEY).map(|e| chosen(doc, e, ecad_model::registry::Scope::project()));
    let style = own.cloned().or_else(project);
    let shown = match (cat, &style) {
        (Some(c), Some(s)) => name(doc, c, s),
        (_, s) => s.as_ref().map(ecad_model::StyleRef::text).unwrap_or_default(),
    };
    let mut r = Row::rw(crate::locations::BOX_STYLE_KEY, "Style", shown);
    // An own style naming none that exists falls through to the project's, shown faint too (the
    // Checks list has its row).
    r.inherited = own.is_none();
    r.choices = cat.map(|c| rows(doc, c).into_iter().map(|x| x.name).collect()).unwrap_or_default();
    r
}

/// A device's datasheet value rows, as `setprop` takes them: `size` (`45x90x75`), `mounting` (one of its words),
/// each with what its symbol says while it is blank, as `rail_at` is on a device for a rail; its shape and the line of terminals along each edge of its front, `cut_out` (`22.5` round, `92x92`), `behind` on a device
/// that goes through a door or a wall and, on a terminal strip, `pitch`; then its heat ([`heat_rows`]).
fn datasheet_rows(doc: &Document, id: DeviceId, d: &ecad_model::Device) -> Vec<Row> {
    use ecad_model::Word;
    use ecad_model::objects::panel::{CutOutShape, Mounting};
    let n = |v: f64| {
        let r = (v * 100.0).round() / 100.0;
        if r.fract() == 0.0 { format!("{r:.0}") } else { format!("{r}") }
    };
    let own = &d.datasheet;
    let s = doc.sheet_of(id).unwrap_or(std::borrow::Cow::Borrowed(&**own));
    // What its symbol says where the device says nothing is shown faint.
    let from_symbol = |row: Row, is_own: bool, is_said: bool| Row { inherited: !is_own && is_said, ..row };
    let size = s.size.map(|z| z.typed()).unwrap_or_default();
    let cut = s
        .cut_out
        .map(|c| match c {
            CutOutShape::Rect { width, height } => format!("{}x{}", n(width.0), n(height.0)),
            CutOutShape::Round { diameter } => n(diameter.0),
        })
        .unwrap_or_default();
    let mut mounting = Row::rw("mounting", "Mounting", s.mounting.map(|m| m.word().to_string()).unwrap_or_default());
    mounting.choices = Mounting::WORDS.iter().map(ToString::to_string).collect();
    let mounting = from_symbol(mounting, own.mounting.is_some(), s.mounting.is_some());
    let mut rows = vec![from_symbol(Row::rw("size", "Size W \u{d7} H \u{d7} D (mm)", size), own.size.is_some(), s.size.is_some())];
    rows.extend(front_rows(doc, &BTreeSet::from([id])));
    rows.push(mounting);
    let on_rail = || crate::panel::footprint_of(doc, id).is_some_and(|f| f.place.rail.is_some());
    if s.rail_at.is_some() || s.mounting == Some(Mounting::Rail) || on_rail() {
        let row = Row::rw("rail_at", "Rail above lower edge (mm)", s.rail_at.map(|r| n(r.0)).unwrap_or_default());
        rows.push(from_symbol(row, own.rail_at.is_some(), s.rail_at.is_some()));
    }
    rows.extend([from_symbol(Row::rw("cut_out", "Cut-out (mm)", cut), own.cut_out.is_some(), s.cut_out.is_some())]);
    let through = || {
        let place = crate::panel::footprint_of(doc, id).map(|f| f.place);
        let there = place.is_some_and(|p| crate::panel::depth::goes_through(doc, id, p.face, p.rail.is_some()));
        there || matches!(s.mounting, Some(Mounting::Door | Mounting::Wall))
    };
    if s.behind.is_some() || through() {
        let row = Row::rw("behind", "Depth behind (mm)", s.behind.map(|b| n(b.0)).unwrap_or_default());
        rows.push(from_symbol(row, own.behind.is_some(), s.behind.is_some()));
    }
    if matches!(d.device_type, ecad_model::DeviceType::TerminalStrip(_)) {
        rows.push(Row::rw("pitch", "Pitch (mm)", s.pitch.map(|p| n(p.0)).unwrap_or_default()));
    }
    rows.extend(heat_rows(d));
    rows.into_iter().map(|r| Row { place: DevicePlace::Panel, ..r }).collect()
}

/// What the front of `devices` is like: their shape, while each has a size, and the terminals along its edges.
fn front_rows(doc: &Document, devices: &BTreeSet<DeviceId>) -> Vec<Row> {
    let mut rows = shape_rows(doc, devices);
    rows.extend(terminal_rows(doc, devices));
    rows
}

/// The shape of `devices` and what is typed of it. None with a terminal strip among them or a device with no size, which has no shape.
fn shape_rows(doc: &Document, devices: &BTreeSet<DeviceId>) -> Vec<Row> {
    use ecad_model::{DeviceShape, ShapeKind, Word as _};
    let of = |c: &DeviceId| {
        let sheet = doc.sheet_of(*c)?;
        sheet.size.filter(|_| crate::terminal_strips::strip_of(doc, *c).is_none())?;
        Some(sheet)
    };
    let Some(sheets) = devices.iter().map(of).collect::<Option<Vec<_>>>() else { return Vec::new() };
    let all: Vec<Option<&DeviceShape>> = sheets.iter().map(|s| s.shape.as_ref()).collect();
    // What its symbol says where the device says nothing is shown faint.
    let is_own = |c: &DeviceId| doc.devices().get(c).is_some_and(|d| d.datasheet.shape.is_some());
    let inherited = all.iter().any(Option::is_some) && !devices.iter().any(is_own);
    let kind = |s: &Option<&DeviceShape>| s.map_or(ShapeKind::Box, DeviceShape::kind);
    let row = |key: &str, label: &str, value: &dyn Fn(&Option<&DeviceShape>) -> String| {
        let mut each = all.iter().map(value);
        let first = each.next().unwrap_or_default();
        let varies = each.any(|v| v != first);
        let inherited = inherited && !varies && !first.is_empty();
        Row { varies, inherited, place: DevicePlace::Panel, ..Row::rw(key, label, if varies { "*varies*".into() } else { first }) }
    };
    let mut shape = row("shape", "Shape", &|s| kind(s).label().to_string());
    shape.choices = ShapeKind::ALL.iter().map(|k| k.label().to_string()).collect();
    let mut rows = vec![shape];
    let first = all.first().map(kind);
    if !all.iter().all(|s| Some(kind(s)) == first) {
        return rows;
    }
    let mm = |v: Option<ecad_model::geometry::units::Mm>| v.map(|v| ecad_model::geometry::units::number_text(v.0, "")).unwrap_or_default();
    match first {
        Some(ShapeKind::Stepped) => {
            let length = |s: &Option<&DeviceShape>, raised: bool| match s {
                Some(DeviceShape::Stepped { nose, shoulder }) => mm(if raised { *nose } else { *shoulder }),
                _ => String::new(),
            };
            rows.push(row("nose", "Raised middle, height (mm)", &|s| length(s, true)));
            rows.push(row("shoulder", "Depth at the terminals (mm)", &|s| length(s, false)));
        }
        Some(ShapeKind::Custom) => rows.push(row("blocks", "Blocks (mm)", &|s| match s {
            Some(DeviceShape::Custom { blocks }) => crate::panel::shape::blocks_typed(blocks),
            _ => String::new(),
        })),
        _ => {}
    }
    rows
}

/// The words before each edge's line, in the order of [`crate::panel::terminals::EDGES`].
const TERMINALS: [&str; 4] = ["Terminals, top", "Terminals, bottom", "Terminals, left", "Terminals, right"];

/// The terminals along each edge of the front of `devices`: a line as it is typed, or, faint, what the symbols say or,
/// while nobody says any, what the drawing suggests, which is not printed. None with a terminal
/// strip among them or a device with no labelled point.
fn terminal_rows(doc: &Document, devices: &BTreeSet<DeviceId>) -> Vec<Row> {
    use crate::panel::terminals::{EDGES, From, Line, lines};
    let has_front =
        |c: &DeviceId| crate::terminal_strips::strip_of(doc, *c).is_none() && doc.connection_points_of(*c).any(|(_, x)| x.label.is_some());
    if !devices.iter().all(has_front) {
        return Vec::new();
    }
    let all: Vec<[Line; 4]> = devices.iter().map(|c| lines(doc, *c)).collect();
    let row = |(n, (_, key)): (usize, &(ecad_model::DeviceEdge, &str))| {
        let mut each = all.iter().filter_map(|l| l.get(n));
        let line = each.next()?;
        let varies = each.any(|l| l != line);
        let missing = (!varies && !line.not_placed.is_empty()).then(|| line.missing());
        Some(Row {
            varies,
            inherited: line.from != From::Typed && !line.rows.is_empty() && !varies,
            below: missing.map(|labels| Sentence::new("Not placed: {labels}").with("labels", labels)),
            place: DevicePlace::Panel,
            ..Row::rw(key, TERMINALS.get(n)?, if varies { "*varies*".into() } else { line.typed() })
        })
    };
    EDGES.iter().enumerate().filter_map(row).collect()
}

/// A device's heat rows: Heat loss and Cooling or heating, with the figures of the kind chosen.
fn heat_rows(d: &ecad_model::Device) -> Vec<Row> {
    use ecad_model::objects::power::{Climate, ClimateKind};
    let p = &d.datasheet.power;
    let mut rows = vec![Row::rw("heat_loss", "Heat loss (W)", p.heat_loss.map(|w| power_number(w.0)).unwrap_or_default())];
    let mut kind = Row::rw("climate", "Cooling or heating", p.climate.as_ref().map(|c| c.kind().label().to_string()).unwrap_or_default());
    kind.choices = ClimateKind::ALL.iter().map(|k| k.label().to_string()).collect();
    rows.push(kind);
    if let Some(c) = &p.climate {
        if let Climate::Custom { name, .. } = c {
            rows.push(Row::rw("climate_name", "Name", name.as_ref().map(ToString::to_string).unwrap_or_default()));
        }
        rows.extend(c.figures().iter().map(|f| Row::rw(f.word(), climate_label(*f), c.figure(*f).map(power_number).unwrap_or_default())));
    }
    rows
}

/// A power value as its row shows it.
fn power_number(v: f64) -> String {
    crate::devices::ratings::dataset::fmt_num((v * 1000.0).round() / 1000.0)
}

/// What a device takes from its supply or gives, beside its rating: Current drawn only on a
/// device that draws from a supply and has no current field of its own (a PLC slot, a general device: a
/// breaker's, a fuse's or a power supply's current is its rating's Rated, Output or Input current); Inrush on loads, motors and power supplies; Boost
/// and Derating on sources; Diversity group (the project's groups offered) on loads.
fn power_rows(doc: &Document, id: DeviceId, d: &ecad_model::Device) -> Vec<Row> {
    use ecad_model::DeviceType as T;
    use ecad_model::objects::devices::Operator;
    let n = power_number;
    let p = &d.datasheet.power;
    // A current drawn of its own: a device that draws from a supply and has no current in its rating.
    let current_drawn = match &d.device_type {
        T::PlcSlot(_) | T::General => true,
        T::Switching(s) => !matches!(s.operator, Operator::Coil(_) | Operator::SolidState(_)),
        T::Load(_) | T::Motor(_) | T::Indicator(_) | T::Sensor(_) | T::PlcNode(_) => false,
        T::PowerSupply(_) | T::Protection(_) | T::TerminalStrip(_) | T::Connector(_) | T::Busbar(_) => false,
    };
    let draws = matches!(d.device_type, T::Load(_) | T::Motor(_) | T::Indicator(_) | T::Sensor(_) | T::PowerSupply(_));
    let source = !crate::circuits::load_tree::device_sources(doc, id).is_empty();
    let load = crate::circuits::load_tree::is_load(doc, id);
    let mut rows = Vec::new();
    if current_drawn {
        rows.push(Row::rw("current_drawn", "Current drawn (A)", p.current_drawn.map(|a| n(a.0)).unwrap_or_default()));
    }
    if draws {
        rows.push(Row::rw("inrush", "Inrush (A)", p.inrush.map(|a| n(a.0)).unwrap_or_default()));
    }
    if source {
        rows.push(Row::rw("boost", "Boost (A)", p.boost.map(|a| n(a.0)).unwrap_or_default()));
        let derating = p.derating.map(|x| format!("{}C {}%/K", n(x.from.0), n(x.slope.0))).unwrap_or_default();
        rows.push(Row::rw("derating", "Derating", derating));
    }
    if load {
        let mut g = Row::rw("diversity_group", "Diversity group", p.diversity_group.as_ref().map(ToString::to_string).unwrap_or_default());
        g.choices = doc.settings().power.groups.iter().map(|x| x.name.to_string()).collect();
        rows.push(g);
        // How many of the group are on at once is the group's, the same for every load in it.
        if let Some(on) = p.diversity_group.as_ref().and_then(|g| doc.settings().power.group(g.as_str())) {
            rows.push(Row::ro("on_at_once", "On at once", on.on.shown()));
        }
    }
    rows.into_iter().map(|r| Row { place: DevicePlace::Rating, ..r }).collect()
}

/// What the field of figure `f` of a cooler or heater is called.
fn climate_label(f: ecad_model::objects::power::ClimateFigure) -> &'static str {
    use ecad_model::objects::power::ClimateFigure as F;
    match f {
        F::Airflow => "Airflow (m\u{b3}/h)",
        F::HeaterPower => "Heater power (W)",
        F::CoolingPower => "Cooling power (W)",
        F::CoolingInside => "Stated at inside (\u{b0}C)",
        F::CoolingAmbient => "Stated at ambient (\u{b0}C)",
        F::CoolingPerKelvin => "Cooling per kelvin (W/K)",
    }
}

/// The registry key of the project's location box style.
const LOCATION_STYLE_KEY: &str = "location.style";

/// The device properties in the order the device's panel shows them: Identity (tag, description,
/// location with its overrides, function), then Parts (manufacturer, part number). The same keys as
/// [`crate::devices::PROPERTIES`], whose order the Devices list keeps.
/// A page's folder when it sits at the top level of the book.
pub const TOP_LEVEL: &str = "(top level)";

pub const DEVICE_TAB: [&str; 6] = ["tag", "description", "location", "function", "manufacturer", "manufacturer_part_no"];

/// The key of the read row giving the selected symbol's type ([`DevicePlace::Drawn`]).
pub const REP_TYPE_KEY: &str = "rep_type";

pub fn device_section(
    doc: &Document, registry: &ecad_model::registry::data::Registry, plc: Option<&crate::plc::kept::Plc>, devices: &BTreeSet<DeviceId>,
    symbol: Option<ecad_model::RepresentationId>,
) -> Section {
    let one = devices.len() == 1;
    // With no symbol selected, a function or location is offered from where the device is first drawn.
    let context = symbol.or_else(|| {
        let c = devices.first().copied().filter(|_| one)?;
        crate::symbols::reps::head(doc, c).or_else(|| doc.representations_of(Subject::Device(c)).next().map(|(r, _)| r))
    });
    let mut rows = Vec::new();
    for key in DEVICE_TAB {
        let Some(&(key, label)) = crate::devices::PROPERTIES.iter().find(|(k, _)| *k == key) else { continue };
        // A part's fields read by the name the project shows them by.
        let label = match key {
            "manufacturer" => crate::required_fields::heading(doc, FieldId::PartMaker, label),
            "manufacturer_part_no" => crate::required_fields::heading(doc, FieldId::ManufacturerPartNo, label),
            _ => label.to_string(),
        };
        // A tag is shown as drawn, with the `?` of a provisional one, a sub-part's with its device's.
        let read = |c: &DeviceId| if key == "tag" { crate::devices::tags::tag_shown_of(doc, *c) } else { doc.devices().get(c)?.value(key) };
        let values: BTreeSet<Option<String>> = devices.iter().map(read).collect();
        let sub_part = one && devices.iter().next().and_then(|c| doc.devices().get(c)).is_some_and(|d| d.part_of.is_some());
        let varies = values.len() > 1;
        let value = if varies {
            "*varies*".into()
        } else {
            // A function or location shows its tag (`?` for a key with no entry).
            values.into_iter().next().flatten().map(|v| crate::locations::designations::display(doc, key, &v)).unwrap_or_default()
        };
        // A sub-part's tag is its device's and its name: set them below.
        let mut r = if key == "tag" && (!one || sub_part) { Row::ro(key, &label, value) } else { Row::rw(key, &label, value) };
        r.varies = varies;
        // A sub-part with no function or location set by hand has its device's, shown as inherited.
        if let Some(a) = crate::locations::designations::Aspect::of_property(key)
            && one
            && let Some(c) = devices.iter().next().copied()
            && let located = crate::locations::resolve_in(doc, c, a)
            && matches!(located.source, crate::locations::Source::Parent(_))
        {
            r.value = located.value.unwrap_or_else(|| "?".into());
            r.inherited = true;
        }
        r.place = if matches!(key, "manufacturer" | "manufacturer_part_no") { DevicePlace::Parts } else { DevicePlace::Identity };
        if key == "tag" && one {
            r.tag_state = devices.iter().next().and_then(|c| doc.devices().get(c)).and_then(|d| d.tag.state());
        }
        // An unset function or location is `?`, with the selected
        // symbol's context offered as **Use +CP1**. Only a sub-part's is inherited (above).
        if let Some(a) = crate::locations::designations::Aspect::of_property(key) {
            (r.choices, r.entries) = tags(doc, key);
            if !varies && r.value.is_empty() {
                r.proposal = proposal(doc, a, context);
            }
        }
        rows.push(r);
        // The device it belongs to and its name there (`subpart`).
        if key == "tag"
            && one
            && let Some(d) = devices.iter().next().and_then(|c| doc.devices().get(c))
        {
            use crate::devices::commands::sub_part::{PART_NAME_KEY, PART_OF_KEY};
            let of = d.part_of.as_ref().map(|p| crate::devices::tags::tag_words(doc, p.device)).unwrap_or_default();
            rows.push(Row { place: DevicePlace::PartOf, ..Row::rw(PART_OF_KEY, "Part of", of) });
            if let Some(p) = &d.part_of {
                rows.push(Row { place: DevicePlace::PartOf, ..Row::rw(PART_NAME_KEY, "Name there", p.name.to_string()) });
            }
        }
        // The overrides: a connector's halves; a non-strip device's
        // terminal symbols.
        if key == LOCATION_KEY
            && one
            && let Some(c) = devices.iter().next().copied()
        {
            override_rows(doc, c, &mut rows);
        }
    }
    if one && let Some((id, c)) = devices.iter().next().and_then(|c| Some((*c, doc.devices().get(c)?))) {
        rows.extend(datasheet_rows(doc, id, c));
    } else if !one {
        rows.extend(front_rows(doc, devices));
    }
    // Of several, the fields they all have: a device's, a connector's or a PLC node's and slot's.
    let objects: BTreeSet<Object> =
        devices.iter().filter_map(|c| doc.devices().get(c)).map(|d| ecad_model::objects::user::object_of(&d.device_type)).collect();
    if let (Some(object), 1) = (objects.first(), objects.len()) {
        rows.extend(user_rows(doc, *object, &devices.iter().filter_map(|c| doc.devices().get(c)).map(|d| &d.user).collect::<Vec<_>>()));
    }
    let title = if one {
        let c = devices.iter().next().copied();
        let tag = c.and_then(|c| crate::devices::tags::tag_shown_of(doc, c)).unwrap_or_else(|| "(no tag)".into());
        if let Some(r) = symbol.and_then(|s| doc.representations().get(&s)) {
            let name = crate::devices::tags::rep_definition(doc, r).map(|(d, _)| d.name.to_string());
            let shown: Vec<ecad_model::ConnectionPointId> = if r.form == ecad_model::Form::Symbol {
                doc.points_of_symbol(r).into_iter().map(|(t, _)| t).collect()
            } else {
                r.connection_points.keys().copied().collect()
            };
            let labels: Vec<String> = shown.iter().map(|t| crate::terminal_strips::terminal_blocks::connection_point_name(doc, *t)).collect();
            let points = labels.join("/");
            // A symbol's name is library data; one drawn with no symbol is said to be.
            let this = match name {
                Some(name) if points.is_empty() => Row::ro("symbol", "This symbol", name),
                Some(name) => Row::ro("symbol", "This symbol", format!("{name} {points}")),
                None => {
                    let said = if points.is_empty() { Sentence::new("drawn") } else { Sentence::new("drawn {points}").with("points", points) };
                    Row::ro("symbol", "This symbol", said.english()).saying(said)
                }
            };
            rows.push(Row { place: DevicePlace::Shown, ..this });
            // The symbol's part in its device, from its definition, in words.
            let rep_type = crate::symbols::reps::part_words(crate::symbols::reps::rep_type(doc, r)).to_string();
            rows.push(Row { place: DevicePlace::Drawn, ..Row::ro(REP_TYPE_KEY, "Symbol type", rep_type) });
            let book = Book::of(doc);
            let grid = ecad_model::document::sheet::Grid::of(doc, r.page);
            let at = r
                .items
                .first()
                .and_then(|i| doc.items().get(i))
                .and_then(|i| match &i.kind {
                    ecad_model::ItemKind::Symbol(s) => Some(s.placement.origin),
                    ecad_model::ItemKind::Primitive(_) => None,
                })
                .or_else(|| r.connection_points.values().next().copied());
            let (number, style) = (book.number(doc, r.page), doc.reference_style());
            let place = at
                .and_then(|p| ecad_model::connectivity::derive::place_on(&grid, &number, p))
                .map_or_else(|| ecad_model::connectivity::derive::page_place(style, &number), |pl| pl.text(style));
            rows.push(Row { place: DevicePlace::Shown, ..Row::ro("where", "Where", place) });
        }
        format!("ECAD · DEVICE {tag}")
    } else {
        format!("ECAD · {} DEVICES", devices.len())
    };
    // The Texts group of one device, and of one symbol when one is picked.
    if let (true, Some(c)) = (one, devices.iter().next().copied()) {
        text_rows(doc, registry, TextsAt::Device(c), &mut rows);
        if let Some(r) = symbol.filter(|r| doc.representations().get(r).is_some_and(|x| x.form == ecad_model::Form::Symbol)) {
            text_rows(doc, registry, TextsAt::Symbol(r, c), &mut rows);
        }
    }
    let mut buttons = Vec::new();
    match (one, devices.iter().next().copied()) {
        // A strip's offer, its counts and the PE row's part.
        (true, Some(c)) if crate::terminal_strips::strip_of(doc, c).is_some() => strip_rows(doc, c, symbol, &mut rows, &mut buttons),
        (true, Some(c)) => {
            rating_rows(doc, c, &mut rows);
            device_reference_rows(doc, c, symbol, &mut rows, &mut buttons);
            // Properties ▸ Slot and ▸ Node.
            crate::plc::props_rows(doc, c, &mut rows);
            crate::plc::channel_rows(doc, plc, c, symbol, &mut rows);
        }
        _ => {}
    }
    if let (true, Some(c)) = (one, devices.first().copied())
        && let Some(d) = doc.devices().get(&c)
    {
        rows.extend(power_rows(doc, c, d));
    }
    Section {
        title,
        kind: SectionKind::Device,
        target: Some(Target::Devices(devices.iter().copied().collect())),
        rows,
        note: if one { None } else { Some("Tags are one per device.".into()) },
        buttons,
    }
}

/// After a figure of a motor that is worked out from the others.
pub const WORKED_OUT: &str = " (worked out)";
/// After a motor's voltage that is not typed: its supply's.
pub const SUPPLIED: &str = " (its supply)";

/// A row per rating field device `c` takes (`rating.<word>`), the nameplate and design fields
/// first, then the datasheet's: a field this kind of device does not have is left out, and one
/// written only through the whole rating is read only and shown when set. A motor's empty Rated voltage offers its
/// supply's voltage as **Use 400 V**, which the person takes (never written by itself), and a figure it lacks that the
/// others give is shown faint, as inherited.
fn rating_rows(doc: &Document, c: DeviceId, rows: &mut Vec<Row>) {
    use ecad_model::objects::devices::{DeviceGroup, FieldSource, RATING_OF_PREFIX};
    let Some(d) = doc.devices().get(&c) else { return };
    let group = d.device_type.group();
    let mut fields: Vec<_> = d.device_type.rating_fields().collect();
    fields.sort_by_key(|f| f.source == FieldSource::Datasheet);
    // What a motor lacks and the rest of its plate gives.
    let figures = crate::circuits::motor_figures::of(&Paths::new(doc), c);
    let filled = figures.as_ref().map(|f| ecad_model::DeviceType::Motor(f.motor.clone()));
    for f in fields {
        let key = format!("{RATING_OF_PREFIX}{}", f.word);
        let value = (f.get)(&d.device_type).unwrap_or_default();
        // The label says the unit a bare number is in: "Rated current (A)".
        let label = match f.ty.unit() {
            "" => f.label.to_string(),
            unit => format!("{} ({unit})", f.label),
        };
        let mut r = Row { place: DevicePlace::Rating, ..Row::rw(&key, &label, value) };
        if group == DeviceGroup::Sensor {
            r.choices = shown_choices(f, &d.device_type);
        }
        if r.value.is_empty()
            && let Some(v) = filled.as_ref().and_then(|t| (f.get)(t))
        {
            let from = if f.word == "voltage" && figures.as_ref().is_some_and(|x| x.supplied) { SUPPLIED } else { WORKED_OUT };
            r.value = format!("{v}{from}");
            r.inherited = true;
        }
        if group == DeviceGroup::Motor && f.word == "voltage" {
            use crate::devices::supply;
            r.proposal = supply::motor_of(doc, c).and_then(|m| {
                supply::traced(&Paths::new(doc), c)
                    .fed
                    .and_then(|fed| supply::suggested_voltage(m, &fed).map(|v| (v.to_string(), fed.source_words())))
            });
        }
        rows.push(r);
    }
    serves_rows(&d.device_type, rows);
    rows.extend(crate::devices::timers::rows(doc, c));
}

/// What a fuse supplies, as typed: one row, or one for each output of a bank (`1: Supplies`).
fn serves_rows(t: &ecad_model::DeviceType, rows: &mut Vec<Row>) {
    use crate::reports::fuses::{SERVES_KEY, SERVES_PREFIX};
    use ecad_model::DeviceType::Protection;
    use ecad_model::objects::devices::Protection as P;
    const LABEL: &str = "Supplies";
    let mut row = |key: &str, label: &str, serves: Option<&ecad_model::objects::devices::protection::Serves>| {
        let value = serves.map(ToString::to_string).unwrap_or_default();
        rows.push(Row { place: DevicePlace::Rating, ..Row::rw(key, label, value) });
    };
    match t {
        Protection(P::Fuse(f) | P::FuseTerminalBlock(f)) => row(SERVES_KEY, LABEL, f.serves.as_ref()),
        Protection(P::FuseBank(b)) => {
            for n in 1..=b.ways {
                row(&format!("{SERVES_PREFIX}{n}"), &format!("{n}: {LABEL}"), b.serves.get(&n));
            }
        }
        _ => {}
    }
}

/// What the list of rating field `f` offers, each as it is shown once picked.
fn shown_choices(f: &ecad_model::objects::devices::RatingField, t: &ecad_model::DeviceType) -> Vec<String> {
    let shown = |c: &&'static str| {
        let mut t = t.clone();
        (f.set)(&mut t, Some(c)).ok().and_then(|()| (f.get)(&t))
    };
    f.ty.choices().iter().filter_map(shown).collect()
}

/// The proposal for an unset aspect `a`: the selected symbol's context.
fn proposal(doc: &Document, a: crate::locations::designations::Aspect, symbol: Option<ecad_model::RepresentationId>) -> Option<(String, String)> {
    let r = symbol.and_then(|s| doc.representations().get(&s))?;
    let ctx = crate::locations::rep_context_in(doc, a, r, &mut crate::locations::BoxCache::default());
    let tag = ctx.value?;
    let from = match ctx.source {
        crate::locations::Source::Box { page, .. } => format!("From the box on {}", ecad_model::document::book::page_number(doc, page)),
        crate::locations::Source::Page(p) => format!("From page {}", ecad_model::document::book::page_number(doc, p)),
        _ => "From the project".to_string(),
    };
    Some((tag, from))
}

/// The override rows of device `c`: **Location (socket)** and **Location
/// (plug)** for a connector; **Terminals in** for a device other than a strip with terminal
/// symbols. An unset override shows the device's value faint, `(device)`.
fn override_rows(doc: &Document, c: DeviceId, rows: &mut Vec<Row>) {
    let parts = doc.devices().get(&c).map(|x| &x.part_locations);
    let device = crate::locations::resolve(doc, c).value.unwrap_or_else(|| "?".into());
    let mut row = |key: &str, label: &str| {
        let own = crate::locations::designations::part_of_prop(key).and_then(|p| parts.and_then(|m| m.get(&p)));
        let mut r = match own {
            Some(id) => Row::rw(key, label, crate::locations::designations::display(doc, key, &id.hex())),
            None => Row { inherited: true, ..Row::rw(key, label, format!("{device} (device)")) },
        };
        (r.choices, r.entries) = tags(doc, LOCATION_KEY);
        r.place = DevicePlace::Identity;
        rows.push(r);
    };
    if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        row("location.socket", "Location (socket)");
        row("location.plug", "Location (plug)");
    } else if crate::terminal_strips::strip_of(doc, c).is_none()
        && doc.representations_of(Subject::Device(c)).any(|(_, r)| crate::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::TerminalBlock)
    {
        row("location.terminal_block", "Terminals in");
    }
}

/// Rows of the device section: Contacts offered, Contact table,
/// and read-only Coil (a contact selected) or Contacts (its coil selected), each with Go to
/// (`refgoto:<source>:<target>:<label>` buttons).
fn device_reference_rows(doc: &Document, c: DeviceId, symbol: Option<ecad_model::RepresentationId>, rows: &mut Vec<Row>, buttons: &mut Vec<Button>) {
    use crate::references::devices;
    // The parts' own list shows faint until one is typed here, which then wins.
    let parts = devices::parse::from_its_parts(doc, c);
    let inherited = parts.is_some();
    let offered = parts.or_else(|| devices::parse::contacts_of(doc, c).map(|s| s.to_string())).unwrap_or_default();
    rows.push(Row { place: DevicePlace::Drawn, inherited, ..Row::rw(devices::parse::CONTACTS_KEY, "Contacts offered", offered) });
    rows.extend(crate::devices::polarity::row(doc, c));
    let dev = devices::classify::device(doc, c);
    if devices::classify::takes_contact_table(doc, &dev) {
        let project = doc.settings().contact_mirror.word();
        let said = Sentence::new("Project default ({value})").with("value", Fill::Word(project));
        let default = said.english();
        let value = match devices::parse::placement_of(doc, c) {
            (_, false) => default.clone(),
            (devices::parse::Placement::At(_), true) => "Moved".into(),
            (p, true) => {
                let w = p.word();
                let mut ch = w.chars();
                ch.next().map(|f| f.to_uppercase().chain(ch).collect()).unwrap_or_default()
            }
        };
        let mut r = Row::rw(devices::parse::MIRROR_KEY, "Contact table", value);
        r.choices = vec![default, "Below".into(), "Right".into(), "Off".into()];
        rows.push(r.saying(said));
        // Whether the table prints the contacts' descriptions: shown, hidden, or the project's.
        let own = match doc.devices().get(&c).map(|d| &d.device_type) {
            Some(ecad_model::DeviceType::Switching(s)) => s.contact_table_descriptions,
            _ => None,
        };
        let value = own.map_or_else(|| "project".to_string(), |t| ecad_model::Word::word(t).to_string());
        let mut r = Row::rw(devices::parse::DESCRIPTIONS_KEY, "Contact descriptions", value);
        r.choices = vec!["project".into(), "shown".into(), "hidden".into()];
        rows.push(r);
        // Which contacts it lists: the used ones, all, or the project's choice.
        let value = match devices::parse::rows_listed(doc, c) {
            (own, true) => ecad_model::Word::word(own).to_string(),
            (_, false) => "project".to_string(),
        };
        let mut r = Row::rw(devices::parse::ROWS_KEY, "Contact table rows", value);
        r.choices = vec!["project".into(), "used".into(), "all".into()];
        rows.push(r);
    }
    let Some(sym) = symbol else { return };
    let mut places = devices::places::Places::new(doc);
    if dev.head == Some(sym) {
        let offer = devices::parse::offer_of(doc, c);
        let list = devices::table::rows(&mut places, &dev, offer.as_ref().map(|(_, o)| o.as_slice()));
        let text: Vec<String> = list
            .iter()
            .map(|r| {
                let state = match r.state {
                    devices::table::State::Drawn => "",
                    devices::table::State::Spare => " (spare)",
                    devices::table::State::Over => " (beyond the part)",
                };
                format!("{} {} {}{state}", r.label_pair(), r.kind_words(), r.place)
            })
            .collect();
        let text = if text.is_empty() { "none drawn".into() } else { text.join("; ") };
        rows.push(Row { place: DevicePlace::Shown, ..Row::ro("contactrows", "Contacts", text) });
        for r in list.iter().filter(|r| r.state != devices::table::State::Spare) {
            if let Some(t) = r.rep {
                buttons.push(Button::RefGoto { source: sym, target: Some(t), label: format!("Go to {}", r.label_pair()) });
            }
        }
    } else if let Some(lead) = dev.lead.filter(|_| dev.children.contains(&sym)) {
        // A switch worked by hand: its first block, where the others go.
        if lead != sym {
            let value = devices::read::also_places(doc, &[lead]).join(", ");
            rows.push(Row { place: DevicePlace::Shown, ..Row::ro("firstblock", "First block", value) });
            buttons.push(Button::RefGoto { source: sym, target: Some(lead), label: "Go to first block".into() });
        }
    } else if dev.children.contains(&sym) {
        let value = match dev.head.and_then(|h| doc.representations().get(&h)) {
            Some(h) => places.text(h.page, devices::classify::anchor(doc, h)),
            None => "not drawn".into(),
        };
        rows.push(Row { place: DevicePlace::Shown, ..Row::ro("coil", "Coil", value) });
        if dev.head.is_some() {
            buttons.push(Button::RefGoto { source: sym, target: None, label: "Go to coil".into() });
        }
    }
    // The device's other main symbols.
    if !dev.children.contains(&sym) {
        let also = devices::read::also_drawn(doc, c, sym);
        let at = devices::read::also_places(doc, &also);
        if !at.is_empty() {
            rows.push(Row { place: DevicePlace::Shown, ..Row::ro("alsodrawn", "Also drawn on", at.join(", ")) });
        }
        for (t, place) in also.into_iter().zip(at) {
            buttons.push(Button::RefGoto { source: sym, target: Some(t), label: format!("Go to {place}") });
        }
    }
}

/// Continuation arrows' section: **Name**, **Caption** (blank
/// when they differ), its **Symbol** (the word or key that picks it), and for one arrow its **Description**, what it is **Linked to** and its **Other ends** with Go to
/// (`refgoto:<source>:<target>:<label>`).
pub fn continuation_section(doc: &Document, arrows: &BTreeSet<ecad_model::AidId>, symbol: Option<ecad_model::RepresentationId>) -> Section {
    use crate::continuations as k;
    let names: BTreeSet<String> = arrows.iter().map(|a| k::typed_name(doc, *a)).collect();
    let one_name = (names.len() == 1).then(|| names.iter().next().cloned()).flatten();
    let mut rows = Vec::new();
    let mut buttons = Vec::new();
    let mut r = Row::rw(k::NAME_KEY, "Name", one_name.clone().unwrap_or_default());
    r.varies = one_name.is_none();
    r.choices = doc.continuation_names().map(|(_, a)| k::typed_name(doc, a)).collect::<BTreeSet<_>>().into_iter().collect();
    rows.push(r);
    let directions: BTreeSet<_> = arrows.iter().filter_map(|a| doc.aids().get(a)).map(|a| a.continuation_direction()).collect();
    let mut r = direction_row(directions.first().copied().flatten().filter(|_| directions.len() == 1));
    r.varies = directions.len() > 1;
    rows.push(r);
    continuation_rows(doc, arrows, symbol, &mut rows, &mut buttons);
    Section {
        title: format!("ECAD · CONTINUATION {}", one_name.unwrap_or_else(|| format!("({})", arrows.len()))),
        kind: SectionKind::Continuation,
        target: Some(Target::Aids(arrows.iter().copied().collect())),
        rows,
        note: None,
        buttons,
    }
}

fn continuation_rows(
    doc: &Document, arrows: &BTreeSet<ecad_model::AidId>, symbol: Option<ecad_model::RepresentationId>, rows: &mut Vec<Row>,
    buttons: &mut Vec<Button>,
) {
    use crate::continuations as k;
    let captions: BTreeSet<Option<&str>> = arrows.iter().map(|c| k::caption_of(doc, *c)).collect();
    let mut r = Row::rw(
        k::CAPTION_KEY,
        "Caption",
        if captions.len() == 1 { captions.into_iter().next().flatten().unwrap_or_default().to_string() } else { String::new() },
    );
    r.varies = arrows.iter().map(|c| k::caption_of(doc, *c)).collect::<BTreeSet<_>>().len() > 1;
    rows.push(r);
    let drawn: BTreeSet<Option<String>> = arrows.iter().map(|a| k::symbol_of(doc, *a)).collect();
    let varies = drawn.len() > 1;
    let mut r = Row::rw(k::SYMBOL_KEY, "Symbol", drawn.into_iter().next().flatten().filter(|_| !varies).unwrap_or_default());
    r.varies = varies;
    r.choices = k::arrow_symbols(doc).into_iter().map(|(_, key)| key).collect();
    rows.push(r);
    let Some((sym, arrow)) = symbol.and_then(|s| Some((s, k::arrow(doc, s)?))) else { return };
    rows.push(Row::rw(change::DESCRIPTION_KEY, "Description", k::description_of(doc, sym).unwrap_or_default().to_string()));
    let choices = change::arrow_choices(doc, arrow.aid);
    let now = doc.linked_arrow(arrow.aid).and_then(|_| choices.first()).map_or_else(|| change::NO_LINK.to_string(), |(w, _)| w.clone());
    let mut link = Row::rw(change::LINK_KEY, "Linked to", now);
    link.choices = std::iter::once(change::NO_LINK.to_string()).chain(choices.into_iter().map(|(w, _)| w)).collect();
    rows.push(link);
    let ends = k::other_ends(doc, sym);
    let words: Vec<String> = ends.iter().map(|e| k::end_words(doc, e)).collect();
    rows.push(Row::ro("otherends", "Other ends", if words.is_empty() { "none".into() } else { words.join("; ") }));
    for e in &ends {
        buttons.push(Button::RefGoto { source: sym, target: Some(e.rep), label: format!("Go to {}", e.text) });
    }
}

/// Rows of a strip: Terminals offered, the read-only counts with
/// **Show plan** (`showplan:<strip>`), its numbering (with the picked `symbol`, that terminal's own too), what is placed, and the part of each accessory and of each
/// terminal type it uses (a field the strip leaves blank shows the project's, marked as inherited). The rows' keys
/// are written by `strip` and `strippart` ([`crate::terminal_strips::parts::edit_line`]).
fn strip_rows(doc: &Document, c: DeviceId, symbol: Option<ecad_model::RepresentationId>, rows: &mut Vec<Row>, buttons: &mut Vec<Button>) {
    use crate::terminal_strips;
    use crate::terminal_strips::parts;
    let strip = terminal_strips::strip_of(doc, c);
    let offer = terminal_strips::offer_of(doc, c).map(|o| terminal_strips::terminal_blocks::counts_text(&o.counts)).unwrap_or_default();
    rows.push(Row::rw(parts::OFFER_ROW, "Terminals offered", offer));
    // A terminal with a point on each side of its circle counts once.
    let mut edged: BTreeSet<ecad_model::RepresentationId> = BTreeSet::new();
    let drawn = terminal_strips::drawn_connection_points(doc, c)
        .into_iter()
        .filter(|(t, rid, _)| !doc.connection_points().get(t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.edge().is_some()) || edged.insert(*rid))
        .count();
    let value = match terminal_strips::offer_of(doc, c) {
        Some(o) => {
            let labels: BTreeSet<String> = doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
            let spare = (1..=o.positions).filter(|n| !labels.contains(&n.to_string())).count();
            Sentence::new("{drawn} drawn, {spare} spare").with("drawn", drawn).with("spare", spare)
        }
        None => Sentence::new("{n} drawn").with("n", drawn),
    };
    rows.push(Row::ro("terminal_block_counts", "Terminals", value.english()).saying(value));
    // How its blocks number the wires through them.
    if let Some(s) = strip {
        use ecad_model::naming::words::Word;
        let choice = |key: &str, label: &str, value: &str, words: &[&str]| Row {
            choices: words.iter().map(|w| (*w).to_string()).collect(),
            ..Row::rw(key, label, value.to_string())
        };
        rows.push(choice(
            terminal_strips::numbering::NUMBERING_KEY,
            "Numbering",
            s.numbering.word(),
            <ecad_model::objects::devices::TerminalNumbering as Word>::WORDS,
        ));
        // The picked terminal's own; one that breaks the net has a number each side anyway.
        let point = symbol.and_then(|r| doc.representations().get(&r)).and_then(|r| r.connection_points.keys().next().copied());
        if let Some(t) = point.filter(|t| !terminal_strips::terminal_blocks::type_of_connection_point(doc, *t).breaks)
            && let Some(l) = doc.connection_points().get(&t).and_then(|x| x.label.as_ref())
        {
            let own = s.block(l.as_str()).and_then(|b| b.numbering).map(|n| n.word());
            let mut words = vec![terminal_strips::numbering::AS_STRIP];
            words.extend(<ecad_model::objects::devices::TerminalNumbering as Word>::WORDS);
            let key = format!("{}{}", terminal_strips::numbering::NUMBERING_PREFIX, l.as_str());
            rows.push(choice(&key, "This terminal's numbering", own.unwrap_or(terminal_strips::numbering::AS_STRIP), &words));
        }
    }
    rows.push(Row::ro("acc.placed", "Accessories placed", placed_words(strip)));
    // The parts: each accessory, then each terminal type the strip offers or draws (feed-through's is the main part), then
    // the picked terminal's own.
    let picked = symbol.and_then(|r| doc.representations().get(&r)).and_then(|r| r.connection_points.keys().next());
    let picked = picked
        .and_then(|t| doc.connection_points().get(t))
        .and_then(|t| t.label.as_ref())
        .filter(|l| strip.is_some_and(|s| s.block(l.as_str()).is_some()));
    for slot in parts::panel_slots(doc, c).into_iter().chain(picked.map(|l| parts::Slot::Terminal(l.as_str()))) {
        let line = parts::resolved(doc, c, &slot);
        let inherited = parts::inherited(doc, c, &slot);
        let words = slot.words();
        for (field, name, v) in [
            (ecad_model::objects::parts::PartField::ManufacturerPartNo, FieldId::ManufacturerPartNo, line.manufacturer_part_no()),
            (ecad_model::objects::parts::PartField::Manufacturer, FieldId::PartMaker, line.manufacturer()),
        ] {
            // The rows have no heading of their own: each names its item, then the field.
            let mut label = format!("{words}: {}", crate::required_fields::heading(doc, name, name.label()));
            if let Some(f) = label.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            let key = parts::part_row(&slot, field);
            rows.push(Row { inherited: inherited.contains(&field), ..Row::rw(&key, &label, v.unwrap_or_default().to_string()) });
        }
    }
    let defaults = &doc.settings().strips;
    for (key, label, own, project) in [
        (parts::MARKER_CARD_ROW, "Markers per card", strip.and_then(|s| s.marker_card), defaults.marker_card),
        (parts::BAR_LENGTH_ROW, "Jumper bar length", strip.and_then(|s| s.bar_length), defaults.bar_length),
    ] {
        let shown = own.or(project).map(|n| n.to_string()).unwrap_or_default();
        rows.push(Row { inherited: own.is_none() && project.is_some(), ..Row::rw(key, label, shown) });
    }
    buttons.push(Button::ShowPlan(c));
}

/// `start: end stop · after 4: partition · end: end plate, end stop · markers: 12`.
fn placed_words(strip: Option<&ecad_model::objects::devices::TerminalStrip>) -> String {
    let Some(s) = strip else { return String::new() };
    let mut parts: Vec<String> = Vec::new();
    // The accessories at one place follow each other.
    let mut place: Option<String> = None;
    let mut label: Option<&str> = None;
    for i in &s.items {
        let Some(a) = i.as_accessory() else {
            label = i.as_block().map(|b| b.label.as_str()).or(label);
            continue;
        };
        let here = match label {
            _ if a.closes => "end".to_string(),
            Some(l) => format!("after {l}"),
            None => "start".to_string(),
        };
        let words = a.item.words() + if a.by_rule { " (by rule)" } else { "" };
        match parts.last_mut().filter(|_| place.as_ref() == Some(&here)) {
            Some(p) => {
                p.push_str(", ");
                p.push_str(&words);
            }
            None => parts.push(format!("{here}: {words}")),
        }
        place = Some(here);
    }
    let markers = s.blocks().filter(|(_, b)| b.marker).count();
    if markers > 0 {
        parts.push(format!("markers: {markers}"));
    }
    if parts.is_empty() { "No accessories placed.".into() } else { parts.join(" \u{b7} ") }
}

fn end_words(doc: &Document, w: WireId, end: End) -> String {
    match doc.wires().get(&w).map(|c| c.end(end)) {
        // `-K01:A1`; a junction or continuation by what it is.
        Some(t) => crate::wires::words::point_words(doc, t),
        None => "not connected".into(),
    }
}

fn free_rows(props: Option<&ecad_model::Properties>, skip: &[&str]) -> Vec<Row> {
    props.into_iter().flatten().filter(|(k, _)| !skip.contains(&k.as_str())).map(|(k, v)| Row::rw(k, k, v.clone())).collect()
}

/// Rows of the wire section: Wire number, Fixed, Potential, Size, Colour, and the read-only Net block.
/// A wire in no net shows its own values, with no Net block.
fn wiring_rows(doc: &Document, w: WireId) -> (Vec<Row>, Vec<Row>) {
    use ecad_model::connectivity::wiring;
    let conn = doc.connectivity();
    let net = conn.net_of_conductor(w).and_then(|id| conn.net(id));
    let wire = doc.wires().get(&w);
    let fixed = wiring::wire_number_fixed(doc, w);
    let (name, from_continuation) = match net {
        Some(net) => {
            let pot = wiring::net_potential(doc, net);
            (pot.name, pot.from_continuation)
        }
        None => (wire.and_then(|x| x.potential).map(|p| doc.settings().wiring.potential_name(p)), false),
    };
    let mut top = vec![
        Row::rw(wiring::WIRE_NUMBER_KEY, "Wire number", wiring::wire_number(doc, w).unwrap_or_else(|| "?".into())),
        Row {
            choices: vec!["yes".into(), "no".into()],
            ..Row::rw(ecad_model::connectivity::WIRE_NUMBER_FIXED, "Fixed", if fixed { "yes" } else { "no" }.into())
        },
    ];
    let mut potential = Row::rw(wiring::POTENTIAL_KEY, "Potential", name.clone().unwrap_or_default());
    potential.choices = doc.settings().wiring.potentials.iter().map(|p| p.name.to_string()).collect();
    if from_continuation {
        let said = Sentence::new("{name} (reference)").with("name", name.unwrap_or_default());
        potential.value = said.english();
        potential.says.push((potential.value.clone(), said));
        potential.inherited = true;
    }
    top.push(potential);
    // What the wire has none of its own comes from its potential.
    let draw = crate::styles::wire::wire_draw(doc, w);
    let colours = doc.colour_writer();
    let size_default = draw.cross_section.map(|(s, from)| (s.to_string(), from));
    let colour_default = draw.colour.as_ref().map(|(c, from)| (colours.write(c), *from));
    let own_size = wire.and_then(|x| x.size).map(|s| s.to_string());
    let own_colours = wire.and_then(|x| x.colours.as_ref()).map(|c| colours.write(c));
    let rows = [
        (crate::properties::commands::wires::SIZE, FieldId::WireSize.label(), own_size, size_default),
        (crate::properties::commands::wires::COLOURS, "Colour", own_colours, colour_default),
    ];
    for (key, label, stored, default) in rows {
        let mut row = Row::rw(key, label, stored.clone().unwrap_or_default());
        if key == crate::properties::commands::wires::COLOURS {
            row.choices =
                ecad_model::geometry::colour::ConductorColour::ALL.iter().map(|c| colours.table.forms(*c).shown(colours.words).to_string()).collect();
        }
        row.by_hand = stored.is_some() && !wiring::is_core(doc, w);
        if stored.is_none()
            && let Some((value, from)) = default
        {
            let said = from.said(doc, value);
            row.value = said.english();
            row.says.push((row.value.clone(), said));
            row.inherited = true;
        }
        top.push(row);
    }
    let Some(net) = net else { return (top, Vec::new()) };
    let mut pages: Vec<String> = Vec::new();
    let mut seen = BTreeSet::new();
    let drawn: BTreeSet<PageId> = net.wires.iter().flat_map(|c| crate::wires::routes::wire_pages(doc, *c)).collect();
    for page in doc.page_order() {
        if drawn.contains(page) && seen.insert(*page) {
            pages.push(ecad_model::document::book::page_number(doc, *page));
        }
    }
    let points = crate::wires::words::net_points(doc, net);
    let n = net.wires.len();
    let wires = if n == 1 { Sentence::new("1 wire") } else { Sentence::new("{n} wires").with("n", n) };
    let at = match points.len() {
        1 => Sentence::new("1 connection point"),
        k => Sentence::new("{n} connection points").with("n", k),
    };
    let on = if pages.len() == 1 { Sentence::new("page {pages}") } else { Sentence::new("pages {pages}") }.with("pages", pages.join(" "));
    let summary = Sentence::new("{wires} \u{b7} {points} \u{b7} {pages}").with("wires", wires).with("points", at).with("pages", on);
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    for t in &net.connection_points {
        if let Some(a) = doc.connection_points().get(t).and_then(|x| x.owner.aid())
            && crate::continuations::continuation(doc, a).is_some()
        {
            *names.entry(crate::continuations::display_name(doc, a)).or_default() += 1;
        }
    }
    let mut block = vec![
        Row::ro("net", "Net", summary.english()).saying(summary),
        Row::ro("points", "Points", if points.is_empty() { "none".into() } else { crate::wires::words::first_words(&points, 8) }),
    ];
    if !names.is_empty() {
        let words: Vec<String> = names.iter().map(|(k, v)| format!("{k} \u{d7}{v}")).collect();
        block.push(Row::ro("continuations", "Reference arrows", words.join(", ")));
    }
    (top, block)
}

pub fn wire_section(doc: &Document, w: WireId) -> Section {
    let props = doc.wires().get(&w).map(|c| &c.display);
    let (wiring, net) = wiring_rows(doc, w);
    let mut rows = wiring;
    rows.push(Row::ro("from", "From", end_words(doc, w, End::A)));
    rows.push(Row::ro("to", "To", end_words(doc, w, End::B)));
    let cables: Vec<String> = doc.cables_of(w).into_iter().map(|k| crate::cables::cable_title(doc, k)).collect();
    rows.push(Row::ro("cables", "Cables", if cables.is_empty() { "none".into() } else { cables.join(", ") }));
    rows.extend(free_rows(props, &[]));
    rows.extend(user_rows(doc, Object::Wire, &doc.wires().get(&w).map(|c| &c.user).into_iter().collect::<Vec<_>>()));
    rows.extend(net);
    Section { title: "ECAD · WIRE".into(), kind: SectionKind::Wire, target: Some(Target::Wire(w)), rows, note: None, buttons: Vec::new() }
}

/// Properties ▸ Line: a drawn line with a free end, which carries no wire yet: the potential chosen for it (kept
/// until the wire it becomes takes it), what each end lands on, and how it becomes a wire.
pub fn line_section(doc: &Document, r: ecad_model::RouteId) -> Section {
    let route = doc.routes().get(&r);
    let mut potential = Row::rw(
        ecad_model::connectivity::wiring::POTENTIAL_KEY,
        "Potential",
        route.and_then(|x| x.potential).map(|p| doc.settings().wiring.potential_name(p)).unwrap_or_default(),
    );
    potential.choices = doc.settings().wiring.potentials.iter().map(|p| p.name.to_string()).collect();
    let end = |i: usize| match route.and_then(|x| x.ends.get(i)) {
        Some(ecad_model::RouteEnd::Point(t)) => crate::wires::words::point_words(doc, *t),
        Some(ecad_model::RouteEnd::On { .. }) => "on another line".into(),
        Some(ecad_model::RouteEnd::Free) | None => "open end".into(),
    };
    let rows = vec![potential, Row::ro("from", "From", end(0)), Row::ro("to", "To", end(1))];
    Section {
        title: "ECAD · LINE".into(),
        kind: SectionKind::Line,
        target: Some(Target::Line(r)),
        rows,
        note: Some("A line with an open end carries no wire yet. Draw on from the open end to a connection point, or place a symbol on it, and the wire forms with this potential.".into()),
        buttons: Vec::new(),
    }
}

pub fn cable_section(doc: &Document, k: CableId) -> Section {
    let cable = doc.cables().get(&k);
    let props = cable.map(|c| &c.properties);
    let mut tag = Row::rw("tag", "Tag", cable.and_then(|c| c.tag_shown()).unwrap_or_default());
    tag.tag_state = cable.and_then(|c| c.tag.state());
    let mut rows = vec![tag];
    rows.push(Row::rw(
        ecad_model::objects::devices::DESCRIPTION_KEY,
        "Description",
        cable.and_then(|c| c.description()).unwrap_or_default().to_string(),
    ));
    rows.extend(free_rows(props, &[crate::cables::cores::CORES_KEY]));
    // Cores (its own, else read from the type, shown faint) and the
    // read-only Used / Spare with Show cores.
    let count = crate::cables::cores::cable_cores(doc, k).unwrap_or_default();
    let own = crate::cables::cores_shown(doc, k).filter(|(_, from)| *from == crate::cables::Source::Here).map(|(text, _)| text);
    let mut cores = Row::rw(crate::cables::cores::CORES_KEY, "Cores", own.clone().unwrap_or_default());
    if own.is_none()
        && let Some(t) = &count.offer_text
    {
        cores.value = format!("from type: {t}");
        cores.inherited = true;
    }
    rows.push(cores);
    let members = cable.map_or(0, |c| c.cores.len());
    let used = match count.spare_text() {
        Some(s) => format!("{} / {s}", count.used()),
        None => format!("{members} / ? (set the cable's cores or type to count spares)"),
    };
    rows.push(Row::ro("usedspare", "Used / Spare", used));
    rows.extend(user_rows(doc, Object::Cable, &cable.map(|c| &c.user).into_iter().collect::<Vec<_>>()));
    Section {
        title: format!("ECAD · CABLE {}", crate::cables::cable_title(doc, k)),
        kind: SectionKind::Cable,
        target: Some(Target::Cable(k)),
        rows,
        note: None,
        buttons: vec![Button::ShowCores(k)],
    }
}

/// The key a clash box's button edits (`tag#swap`, `tag#merge`, `tag#next`): the tag, with that
/// way forward.
pub fn conflict_key(way: &str) -> String {
    format!("{}#{way}", ecad_model::naming::tag::TAG_KEY)
}

pub fn reference_section(doc: &Document, r: ecad_model::RepresentationId) -> Section {
    let Some(Subject::Cable(k)) = doc.representations().get(&r).map(|x| x.subject) else {
        return Section {
            title: "ECAD · CABLE REFERENCE".into(),
            kind: SectionKind::Reference,
            target: None,
            rows: Vec::new(),
            note: None,
            buttons: Vec::new(),
        };
    };
    let references = ecad_model::connectivity::derive::cable_references_of(doc, &BTreeSet::from([k]));
    let this = references.iter().find(|x| x.reference == r);
    let mut rows = vec![
        Row::ro("cable", "Cable", crate::cables::cable_title(doc, k)),
        Row::ro("this", "This end", this.map_or_else(|| "?".into(), |x| x.locator())),
        direction_row(this.map(|x| x.direction)),
    ];
    // The end it is linked to, by its place, and those waiting it may be linked to instead.
    let ends = change::link_choices(doc, r);
    let now = this.and_then(|x| x.partner()).and_then(|p| ends.iter().find(|(_, e)| *e == p)).map(|(w, _)| w.clone());
    let mut link = Row::rw(change::LINK_KEY, "Linked to", now.unwrap_or_else(|| change::NO_LINK.into()));
    link.choices = std::iter::once(change::NO_LINK.to_string()).chain(ends.into_iter().map(|(w, _)| w)).collect();
    rows.push(link);
    rows.push(Row::rw(change::DESCRIPTION_KEY, "Description", crate::continuations::description_of(doc, r).unwrap_or_default().to_string()));
    if let Some(x) = this.filter(|x| x.partner_count > 1) {
        rows.push(Row::ro("others", "Other ends", x.text.clone()));
    }
    Section {
        title: "ECAD · CABLE REFERENCE".into(),
        kind: SectionKind::Reference,
        target: Some(Target::Reference(r)),
        rows,
        note: None,
        buttons: vec![Button::GoTo(r)],
    }
}

/// A reference's To or From; blank for an arrow nobody said it of.
fn direction_row(d: Option<ReferenceDirection>) -> Row {
    let word = |d| crate::continuations::direction_word(d).to_string();
    let mut r = Row::rw(crate::continuations::DIRECTION_KEY, "Direction", d.map(word).unwrap_or_default());
    r.choices = [ReferenceDirection::To, ReferenceDirection::From].map(word).to_vec();
    r
}

// ---------------------------------------------------------------- Texts

/// Where a Texts group writes.
#[derive(Debug, Clone, Copy)]
enum TextsAt {
    Device(DeviceId),
    Symbol(ecad_model::RepresentationId, DeviceId),
    Page(PageId),
}

/// The words a Texts row shows for a stored visibility.
fn shown_words(w: &str) -> &'static str {
    <ecad_model::look::ShowAs as ecad_model::Word>::parse(w).unwrap_or(ecad_model::look::ShowAs::Yes).label()
}

/// The Texts rows of a device, a symbol or a page: one per kind of text, `Default (…)` when the
/// level has no value of its own. Row keys are `text.<kind>.show` (device, page) and
/// `text.<rep>.<kind>.show` (symbol); [`edit_line`] writes them with `showtext`.
fn text_rows(doc: &Document, registry: &ecad_model::registry::data::Registry, at: TextsAt, rows: &mut Vec<Row>) {
    use ecad_model::look::{ShowAs, ShownText};
    let name = matches!(at, TextsAt::Page(_)).then_some(ShownText::ContinuationName);
    let group = match at {
        TextsAt::Symbol(..) => "Texts on this symbol",
        _ => "Texts",
    };
    for kind in ShownText::AT_SYMBOL.into_iter().chain(name) {
        let Some(entry) = registry.find(&kind.show_key()) else { continue };
        let (key, own, inherited) = match at {
            TextsAt::Device(c) => {
                let own = doc.devices().get(&c).and_then(|x| x.properties.get(entry.key)).cloned();
                (entry.key.to_string(), own, ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project()).word())
            }
            TextsAt::Symbol(r, c) => {
                let key = ecad_model::registry::symbol_key(entry.key, r);
                let own = doc.devices().get(&c).and_then(|x| x.properties.get(&key)).cloned();
                let page = doc.representations().get(&r).map(|x| x.page);
                let scope = ecad_model::registry::Scope { page, component: Some(c), ..ecad_model::registry::Scope::project() };
                (key, own, ecad_model::registry::resolve(doc, entry, scope).word())
            }
            TextsAt::Page(p) => {
                let own = doc.pages().get(&p).and_then(|x| x.display.get(entry.key)).cloned();
                (entry.key.to_string(), own, ecad_model::registry::resolve(doc, entry, ecad_model::registry::Scope::project()).word())
            }
        };
        let own = own.filter(|v| entry.parse(v).is_some());
        let default = format!("Default ({})", shown_words(inherited).to_ascii_lowercase());
        let value = own.as_deref().map_or_else(|| default.clone(), |w| shown_words(w).to_string());
        let label = format!("{group}: {}", kind.words());
        let mut r = Row::rw(&key, &label, value);
        r.kind = RowKind::Text(
            kind,
            match at {
                TextsAt::Device(_) => TextLevel::Device,
                TextsAt::Symbol(..) => TextLevel::Symbol,
                TextsAt::Page(_) => TextLevel::Page,
            },
        );
        r.inherited = own.is_none();
        let words = <ShowAs as ecad_model::Word>::WORDS.iter().filter(|w| entry.parse(w).is_some());
        r.choices = std::iter::once(default).chain(words.map(|w| shown_words(w).to_string())).collect();
        rows.push(r);
    }
}

/// The `showtext` line of a Texts row edit, when `key` is a Texts row's key.
fn showtext_line(target: &Target, key: &str, value: Option<&str>) -> Option<String> {
    let rest = key.strip_prefix("text.")?.strip_suffix(".show")?;
    let (rep, kind) = match rest.split_once('.') {
        Some((rep, kind)) if rep.len() == 32 => (ecad_model::RepresentationId::parse(rep), kind),
        _ => (None, rest),
    };
    <ecad_model::look::ShownText as ecad_model::Word>::parse(kind)?;
    let show = value.and_then(ecad_model::look::ShowAs::from_input).map_or(serde_json::Value::Null, |s| serde_json::json!(s.word()));
    let mut j = serde_json::json!({"kind": kind, "show": show});
    match (rep, target) {
        (Some(r), _) => j["representation"] = r.hex().into(),
        (None, Target::Devices(cs)) => j["device"] = cs.first().map(|c| c.hex()).into(),
        (None, Target::Page(p)) => j["page"] = p.hex().into(),
        (None, _) => {}
    }
    Some(format!("showtext {j}"))
}

/// The command line (JSON form) that writes `value` to row `key` of `target`; `None` for `null`
/// (clear). Several devices are written in one `setprop` with `devices`.
pub fn edit_line(target: &Target, key: &str, value: Option<&str>) -> String {
    // A Texts row writes its visibility with `showtext`.
    if let Some(line) = showtext_line(target, key, value) {
        return line;
    }
    // A slot's Node and Slot rows write `plcslot`.
    if let Target::Devices(cs) = target
        && let [c] = cs.as_slice()
        && let Some(line) = crate::plc::edit_line(*c, key, value)
    {
        return line;
    }
    // A strip's offer, sizes and parts write `strip`, `strippart` and `jumperbar`.
    if let Target::Devices(cs) = target
        && let [c] = cs.as_slice()
        && let Some(line) = crate::terminal_strips::parts::edit_line(*c, key, value)
    {
        return line;
    }
    let v = value.map_or(serde_json::Value::Null, |s| serde_json::Value::String(s.to_string()));
    // A clash box's choice (`tag#swap`…), and Fixed `no` releasing the flag.
    if let Some(way) = key.strip_prefix("tag#") {
        let mut j = match target {
            Target::Devices(cs) => serde_json::json!({"device": cs.first().map(|c| c.hex())}),
            Target::Cable(k) => serde_json::json!({"cable": k.hex()}),
            _ => serde_json::json!({}),
        };
        j["key"] = "tag".into();
        j["value"] = v;
        j["conflict"] = way.into();
        return format!("setprop {j}");
    }
    let j = match target {
        Target::Page(p) => {
            let mut m = serde_json::Map::new();
            m.insert("page".into(), p.hex().into());
            let v = if key == ecad_model::document::sheet::SHEET_KEY
                && value.is_some_and(|s| s.starts_with("Project (") || s.eq_ignore_ascii_case("project"))
            {
                serde_json::Value::Null
            } else {
                v
            };
            match key.strip_prefix(crate::user_fields::PREFIX) {
                Some(n) => m.insert("user".into(), serde_json::json!({ n: v })),
                None => m.insert(key.into(), v),
            };
            ("pageprops", serde_json::Value::Object(m))
        }
        Target::Project => {
            let mut m = serde_json::Map::new();
            m.insert(key.into(), v);
            ("projectprops", serde_json::Value::Object(m))
        }
        Target::Devices(cs) if cs.len() == 1 => ("setprop", serde_json::json!({"device": cs.first().map(|c| c.hex()), "key": key, "value": v})),
        Target::Devices(cs) => ("setprop", serde_json::json!({"devices": cs.iter().map(|c| c.hex()).collect::<Vec<_>>(), "key": key, "value": v})),
        Target::Aids(cs) => ("setprop", serde_json::json!({"aids": cs.iter().map(|c| c.hex()).collect::<Vec<_>>(), "key": key, "value": v})),
        // The number and the potential belong to the whole net.
        Target::Wire(w) if key == ecad_model::connectivity::wiring::WIRE_NUMBER_KEY => {
            ("wirenumber", serde_json::json!({"wire": w.hex(), "value": v}))
        }
        Target::Wire(w) if key == ecad_model::connectivity::WIRE_NUMBER_FIXED => {
            let fixed = value.and_then(ecad_model::naming::words::flag) == Some(true);
            ("wirenumber", serde_json::json!({"wire": w.hex(), "fixed": fixed}))
        }
        Target::Wire(w) if key == ecad_model::connectivity::wiring::POTENTIAL_KEY => {
            let v = value
                .map(|s| s.trim().trim_end_matches("(reference)").trim().to_string())
                .filter(|s| !s.is_empty())
                .map_or(serde_json::Value::Null, serde_json::Value::String);
            ("potential", serde_json::json!({"wire": w.hex(), "value": v}))
        }
        Target::Wire(w) => ("setprop", serde_json::json!({"wire": w.hex(), "key": key, "value": v})),
        // A line's only value is its potential.
        Target::Line(r) => {
            let v = value.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map_or(serde_json::Value::Null, serde_json::Value::String);
            ("potential", serde_json::json!({"line": r.hex(), "value": v}))
        }
        Target::Cable(k) => ("setprop", serde_json::json!({"cable": k.hex(), "key": key, "value": v})),
        Target::Reference(r) => ("setprop", serde_json::json!({"reference": r.hex(), "key": key, "value": v})),
    };
    format!("{} {}", j.0, j.1)
}

/// Properties ▸ Jumper bar: a jumper bar's section: its positions, part and the bars it needs (`bars`, from the
/// strips' report model, when kept).
pub fn jumper_bar_section(doc: &Document, c: DeviceId, n: u32, bars: Option<usize>) -> Section {
    use crate::terminal_strips::parts::{self, Slot};
    use ecad_model::objects::parts::PartField;
    let positions = crate::terminal_strips::strip_of(doc, c).and_then(|s| Some(s.positions_of(s.jumper_bars.get(&n)?).text())).unwrap_or_default();
    let slot = Slot::Jumper(n);
    let line = parts::resolved(doc, c, &slot);
    let inherited = parts::inherited(doc, c, &slot);
    let part = |field: PartField, name: FieldId, v: Option<&str>| Row {
        inherited: inherited.contains(&field),
        ..Row::rw(&parts::part_row(&slot, field), &crate::required_fields::heading(doc, name, name.label()), v.unwrap_or_default().to_string())
    };
    let rows = vec![
        Row::rw(&parts::jumper_row(n), "Positions", positions.clone()),
        part(PartField::ManufacturerPartNo, FieldId::ManufacturerPartNo, line.manufacturer_part_no()),
        part(PartField::Manufacturer, FieldId::PartMaker, line.manufacturer()),
        Row::ro("jumper_bar.bars", "Bars", bars.map_or_else(String::new, |b| b.to_string())),
    ];
    Section {
        title: format!("ECAD \u{b7} JUMPER BAR {} {positions}", crate::devices::tags::tag_words(doc, c)),
        kind: SectionKind::JumperBar,
        target: Some(Target::Devices(vec![c])),
        rows,
        note: None,
        buttons: Vec::new(),
    }
}
