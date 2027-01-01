//! Settings ▸ Standard: which standard the project starts from, and at the foot one table of every default
//! with its value and the library or level it comes from ([`crate::settings::standards_list`]), filtered by group or by
//! "Overridden", and on the right the chosen default's chain, each layer of the standard by its name, the lowest first → project →
//! page → object, with the level in use marked. A level is listed only when it holds a value or
//! the entry allows it. The table and the chain are read only: a default is changed at its own place, which a double-click,
//! Enter or the button at the right opens ([`App::open_place`]). Page and object values are set in the inspector.
//!
//! The standard line is the **standard header** (make, rename, copy
//! from another project, back to the picked standard, each saying its consequence first, inline, with no dialog). Which standard it is is
//! picked there from the libraries of this computer, and what that changes is asked first ([`crate::library::standard_change`]).
//!
//! The tables of styles and types ([`CATALOGUES`]) stand on the page of their subject, where [`catalogue`] draws the one
//! that is open, with the shared style detail beside it ([`crate::settings::style_catalogues`]).

use ecad_electrical::libraries::says;
use ecad_electrical::styles::commands::styles::{Standard, StandardParams};
use ecad_engine::libraries::standard::Choice;
use ecad_model::LibraryId;
use ecad_model::registry::{Entry, Level, Scope, Source};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::table::{Changed, Table, TableEvent};
use eframe::egui::{self, RichText};

use crate::library::standard_change::Wanted;
use crate::settings::AuthorId as _;
use crate::settings::standards_list::{DefaultsSource, source_tone, source_word, value_text};
use crate::settings::style_catalogues::{self as sc, CatalogueSource, DetailState};
use crate::shell::app::App;
use crate::shell::bar;
use ecad_widgets::tokens::{space, ui_type};

/// Entry widths: a standard's name, a project's path.
const NAME_WIDTH: f32 = 200.0;
const PATH_WIDTH: f32 = 320.0;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const STANDARD_LINE: &str = "ecad.standards.standard";
/// Opens the place where the default shown is set.
pub const OPEN: &str = "ecad.standards.open";
pub const IN_USE: &str = "In use";
/// The detail's width.
pub(crate) const DETAIL_W: f32 = 420.0;
/// The detail's width in a short window.
const DETAIL_MIN_W: f32 = 300.0;
/// The standard header and its parts.
pub const HEADER: &str = "ecad.standards.header";
pub const MAKE: &str = "ecad.standards.header.make";
pub const RENAME: &str = "ecad.standards.header.rename";
pub(crate) const COPY_FROM: &str = "ecad.standards.header.copy_from";
pub const BACK: &str = "ecad.standards.header.back";
/// The libraries to pick the standard from, and the way to open another.
pub const PICK: &str = "ecad.standards.pick";
pub const OPEN_LIBRARY: &str = "ecad.standards.open_library";
/// What resting on a level of the chain reads: this, a point and the number of the layer, or the word of the level.
pub const CHAIN: &str = "ecad.standards.chain";
pub const HEADER_NAME: &str = "ecad.standards.header.name";
pub const HEADER_CONSEQUENCE: &str = "ecad.standards.header.consequence";
pub const HEADER_CONFIRM: &str = "ecad.standards.header.confirm";

/// The tables of styles and types, each with its table's id.
pub const CATALOGUES: &[(ecad_model::StyleCatalogue, &str)] = &[
    (ecad_model::StyleCatalogue::Text, "standards.text"),
    (ecad_model::StyleCatalogue::Location, "standards.location"),
    (ecad_model::StyleCatalogue::Cable, "standards.cable"),
    (ecad_model::StyleCatalogue::Connector, "standards.connector"),
    (ecad_model::StyleCatalogue::Gland, "standards.gland"),
    (ecad_model::StyleCatalogue::PartType, "standards.parttype"),
    (ecad_model::StyleCatalogue::PlcPart, "standards.plcpart"),
    (ecad_model::StyleCatalogue::RatingTable, "standards.ratingtable"),
    (ecad_model::StyleCatalogue::HeatTransfer, "standards.heattransfer"),
];

/// What a catalogue's table says when the project's standard has none of its kind (with no
/// project open every table says [`NO_PROJECT`]). Shown through the lookup, as table text is.
#[rustfmt::skip]
pub const EMPTY_TEXTS: &[(ecad_model::StyleCatalogue, &str)] = &[
    (ecad_model::StyleCatalogue::Cable, "No cable types in this standard yet."),
    (ecad_model::StyleCatalogue::Connector, "No connector types in this standard yet."),
    (ecad_model::StyleCatalogue::Gland, "No gland types in this standard yet."),
    (ecad_model::StyleCatalogue::Location, "No location boxes in this standard yet."),
    (ecad_model::StyleCatalogue::Page, "No page types in this standard yet."),
    (ecad_model::StyleCatalogue::PartType, "No part types in this standard yet."),
    (ecad_model::StyleCatalogue::PlcPart, "No PLC parts in this standard yet."),
    (ecad_model::StyleCatalogue::RatingTable, "No rating tables in this standard yet."),
    (ecad_model::StyleCatalogue::Text, "No text styles in this standard yet."),
];

/// A catalogue with no line in [`EMPTY_TEXTS`].
pub const EMPTY_TEXT: &str = "Nothing of this kind in this standard yet.";

/// [`EMPTY_TEXTS`]' line for `catalogue`, in the language shown.
pub fn empty_text(catalogue: ecad_model::StyleCatalogue) -> &'static str {
    match EMPTY_TEXTS.iter().find(|(c, _)| *c == catalogue) {
        Some((_, text)) => crate::text::label(text),
        None => crate::text::label(EMPTY_TEXT),
    }
}

/// What every table says with no project open.
pub const NO_PROJECT: &str = "No project is open.";

/// What the standard header is doing.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum HeaderMode {
    #[default]
    Idle,
    /// Make a standard…: its name.
    Make(String),
    Rename(String),
    /// Copy from project…: the file's path, and once read, what it holds (name, values, styles).
    Copy(String, Option<(String, usize, usize)>),
    /// Back to the picked standard: its consequence, then the confirm.
    Back,
}

/// The screen's state: the tables and the row shown in the detail.
#[derive(Debug)]
pub struct StandardsView {
    pub defaults: DefaultsSource,
    pub table: Table<u16>,
    /// One table per style catalogue, in [`CATALOGUES`] order.
    pub cats: Vec<(CatalogueSource, Table<u16>)>,
    /// The table drawn last, by its place in [`CATALOGUES`].
    pub catalogue: usize,
    /// The style row in the detail of that table.
    pub style_focus: Option<u16>,
    pub style_detail: DetailState,
    /// The standard header's state and its refusal.
    pub header: HeaderMode,
    pub header_error: Option<String>,
    /// The project and change count the rows were read at.
    seen: Option<(u64, u64)>,
    /// Full builds (first show, another project) and patches: the update map's counters.
    pub rebuilds: u64,
    pub patches: u64,
    /// The row in the detail.
    pub focus: Option<u16>,
    /// A key asked for before the rows were built (an origin badge).
    want: Option<String>,
}

impl Default for StandardsView {
    fn default() -> Self {
        let mut table = Table::new("standards", tr!("library.details.defaults"));
        table.empty = crate::text::label(NO_PROJECT);
        let cats = CATALOGUES
            .iter()
            .filter_map(|(w, id)| Some((ecad_drawing_style::REGISTRY.catalogue(*w)?, *id)))
            .map(|(c, id)| {
                let mut tb = Table::new(id, c.plural);
                tb.empty = crate::text::label(NO_PROJECT);
                (CatalogueSource::new(c), tb)
            })
            .collect();
        Self {
            defaults: DefaultsSource::default(),
            table,
            cats,
            catalogue: 0,
            style_focus: None,
            style_detail: DetailState::default(),
            header: HeaderMode::Idle,
            header_error: None,
            seen: None,
            rebuilds: 0,
            patches: 0,
            focus: None,
            want: None,
        }
    }
}

impl StandardsView {
    /// Show the row of registry key `key` in the detail (and select it in the table).
    pub fn focus_key(&mut self, key: &str) {
        match self.defaults.key_of(key) {
            Some(k) => self.focus_row(k),
            None => self.want = Some(key.to_string()),
        }
    }

    fn focus_row(&mut self, k: u16) {
        self.focus = Some(k);
        self.want = None;
        self.table.selection.set([k]);
    }
}

/// Bring the rows up to date (the update map, [`crate::settings::standards_list`]).
pub(crate) fn sync(t: &mut App) {
    let Some(p) = t.project.clone().filter(|p| p.is_attached(&t.cad.session)) else {
        let v = &mut t.settings.standards;
        if v.seen.is_some() {
            v.seen = None;
            v.table.empty = crate::text::label(NO_PROJECT);
            for (_, tb) in &mut v.cats {
                tb.empty = crate::text::label(NO_PROJECT);
            }
            v.defaults = DefaultsSource::default();
            v.table.update(&v.defaults, Changed::All);
            for (src, tb) in &mut v.cats {
                *src = CatalogueSource::new(src.catalogue);
                tb.update(src, Changed::All);
            }
        }
        return;
    };
    let serial = t.seen.project_serial;
    let v = &mut t.settings.standards;
    let seen = v.seen;
    let _ = p.read(&mut t.cad.session, |p, _| {
        let count = p.change_count();
        let doc = p.ledger.document();
        match seen {
            Some((s, n)) if s == serial && n == count => {}
            Some((s, n)) if s == serial => {
                let hit = p.props_changes_since(n).is_none_or(|o| o.contains(&ecad_model::ObjectRef::Project));
                if hit {
                    let a = v.defaults.patch(doc);
                    let mut any = a != Changed::Nothing;
                    v.table.update(&v.defaults, a);
                    for (src, tb) in &mut v.cats {
                        let b = src.patch(doc);
                        any |= b != Changed::Nothing;
                        tb.update(src, b);
                    }
                    if any {
                        v.patches += 1;
                    }
                }
                v.seen = Some((serial, count));
            }
            _ => {
                v.defaults.build(doc);
                v.table.reset();
                v.table.update(&v.defaults, Changed::All);
                for (src, tb) in &mut v.cats {
                    src.build(doc);
                    tb.reset();
                    tb.empty = empty_text(src.catalogue.catalogue);
                    tb.update(src, Changed::All);
                }
                v.rebuilds += 1;
                v.seen = Some((serial, count));
            }
        }
    });
    if let Some(k) = v.want.clone().and_then(|w| v.defaults.key_of(&w)) {
        v.focus_row(k);
    }
}

/// A level that a default can come from.
struct Step {
    source: Source,
    /// The library, where it is a layer of the standard.
    library: Option<String>,
    /// Its value there, as shown.
    value: Option<String>,
    in_use: bool,
}

/// What the detail shows of the focused entry, read in one go.
struct Detail {
    /// The broadest first.
    chain: Vec<Step>,
}

fn detail(t: &mut App, entry: &'static Entry) -> Option<Detail> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let unit = doc.settings().length_unit;
        let r = ecad_model::registry::resolve(doc, entry, Scope::project());
        let shown = |v: ecad_model::registry::Value<'_>| {
            let text = value_text(entry, &ecad_model::registry::Resolved { value: v, from: Source::Standard }, unit);
            crate::settings::standards_list::type_named(doc, entry, &text).unwrap_or(text)
        };
        // The standard is in use where no nearer level says it: then the nearest of its layers that has a value.
        let of_standard = matches!(r.from, Source::Builtin | Source::Standard);
        let layers: Vec<(String, Option<String>)> =
            says::levels(doc, entry.key).into_iter().map(|(l, v)| (l.name.to_string(), v.and_then(|v| entry.parse_in(doc, v)).map(shown))).collect();
        let nearest = layers.iter().rposition(|(_, v)| v.is_some());
        let mut chain = Vec::new();
        // The program's own, for what no layer has.
        if nearest.is_none() {
            chain.push(Step {
                source: Source::Builtin,
                library: None,
                value: Some(shown(ecad_model::registry::default_of(doc, entry))),
                in_use: of_standard,
            });
        }
        for (at, (name, value)) in layers.into_iter().enumerate() {
            chain.push(Step { source: Source::Standard, library: Some(name), value, in_use: of_standard && nearest == Some(at) });
        }
        let nearer = ecad_model::registry::chain(doc, entry, Scope::project()).into_iter();
        let nearer = nearer.filter(|(s, _)| !matches!(s, Source::Builtin | Source::Standard));
        chain.extend(nearer.map(|(s, v)| Step { source: s, library: None, value: v.map(shown), in_use: s == r.from }));
        Detail { chain }
    })
    .ok()
}

/// Draw the screen.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    sync(t);
    let writable = t.project_open() && !t.header().read_only;
    // The standard in use, its actions and the language of the drawings across the top, then the table and the detail at its right.
    let full = ui.max_rect();
    let pad = space::XL + space::S;
    let top = egui::Rect::from_min_max(egui::pos2(full.left() + pad, full.top() + space::L), egui::pos2(full.right() - pad, full.bottom()));
    let used = crate::settings::in_rect(ui, top, "ecad.standards.top", |ui| {
        header_ui(t, ui, writable);
        ui.add_space(space::M);
        if t.project_open() {
            for line in crate::settings::lines::of(crate::settings::Section::Standard) {
                crate::settings::page::show_line(t, ui, line);
            }
        }
        ui.min_rect().bottom()
    });
    let s = ecad_widgets::SHELL;
    let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line));
    let below = egui::Rect::from_min_max(egui::pos2(full.left(), used), full.max);
    ui.painter().hline(below.x_range(), below.top() + 0.5, line);
    let (left, right) = halves(ui, below);
    let events = crate::settings::in_rect(ui, left, "ecad.standards.table", |ui| {
        let v = &mut t.settings.standards;
        v.defaults.narrow = usize::from(left.width() < crate::settings::standards_list::NARROW)
            + usize::from(left.width() < crate::settings::standards_list::NARROWER);
        v.table.show(ui, &v.defaults)
    });
    for e in events {
        match e {
            TableEvent::Selected(keys) => t.settings.standards.focus = keys.first().copied(),
            TableEvent::Open(k) | TableEvent::GoTo { key: k, .. } => {
                t.settings.standards.focus = Some(k);
                if let Some(e) = t.settings.standards.defaults.entry(k) {
                    return t.open_place(e);
                }
            }
            TableEvent::Export(what) => crate::workspace::export(ui, what),
            _ => {}
        }
    }
    crate::settings::in_rect(ui, right, "ecad.standards.detail", |ui| detail_ui(t, ui));
}

/// `rest` as a table at the left and its detail at the right, a line between them. The detail takes less of a short window (a
/// laptop's), so the table keeps room for its columns.
fn halves(ui: &egui::Ui, rest: egui::Rect) -> (egui::Rect, egui::Rect) {
    let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line));
    let detail_w = (rest.width() * 0.36).clamp(DETAIL_MIN_W, DETAIL_W);
    let right = egui::Rect::from_min_max(egui::pos2(rest.right() - detail_w, rest.top()), rest.max);
    ui.painter().vline(right.left() + 0.5, right.y_range(), line);
    let left = egui::Rect::from_min_max(rest.min, egui::pos2(right.left(), rest.bottom())).shrink2(egui::vec2(space::S, 0.0));
    (left, right.shrink2(egui::vec2(space::L, space::L)))
}

/// Draw the table of the styles or types of `word`, and the detail of the one picked, in the room of `ui`.
pub(crate) fn catalogue(t: &mut App, ui: &mut egui::Ui, word: ecad_model::StyleCatalogue) {
    sync(t);
    let Some(i) = t.settings.standards.cats.iter().position(|(src, _)| src.catalogue.catalogue == word) else { return };
    let v = &mut t.settings.standards;
    if v.catalogue != i {
        v.catalogue = i;
        v.style_focus = None;
        v.style_detail = DetailState::default();
    }
    let writable = t.writable();
    let (left, right) = halves(ui, ui.max_rect());
    let events = crate::settings::in_rect(ui, left, "ecad.standards.styles", |ui| {
        t.settings.standards.cats.get_mut(i).map(|(src, tb)| tb.show(ui, src)).unwrap_or_default()
    });
    for e in events {
        match e {
            TableEvent::Selected(keys) => {
                let v = &mut t.settings.standards;
                if v.style_focus != keys.first().copied() {
                    v.style_focus = keys.first().copied();
                    v.style_detail = DetailState::default();
                }
            }
            TableEvent::Export(what) => crate::workspace::export(ui, what),
            _ => {}
        }
    }
    crate::settings::in_rect(ui, right, "ecad.standards.style", |ui| {
        egui::ScrollArea::vertical()
            .id_salt(("ecad.standards.style.scroll", i))
            .auto_shrink([false, false])
            .show(ui, |ui| style_detail_ui(t, ui, writable))
    });
}

fn detail_ui(t: &mut App, ui: &mut egui::Ui) {
    // The same head as Properties has beside every table.
    ui.label(
        RichText::new(tr!("commands.actions.properties"))
            .font(bar::font(ui, ui_type::BODY_EMPHASIS))
            .color(ecad_widgets::color(ecad_widgets::SHELL.text)),
    );
    ui.separator();
    let Some(row) = t.settings.standards.focus else {
        ecad_widgets::prim::read_value(ui, tr!("settings.standards.choose_a_default_to_see_where"));
        return;
    };
    let Some(entry) = t.settings.standards.defaults.entry(row) else { return };
    let Some(d) = detail(t, entry) else { return };
    ui.label(
        RichText::new(crate::settings::standards_list::name_of(entry))
            .font(bar::font(ui, ui_type::TITLE))
            .color(ecad_widgets::color(ecad_widgets::SHELL.text)),
    );
    ui.label(
        RichText::new(crate::workspace::detail::kind_line(tr!("devices.structure.default"), &[crate::text::label(entry.group), entry.key]))
            .font(bar::font(ui, ui_type::SMALL))
            .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
    );
    ui.add_space(ecad_widgets::tokens::space::M);
    ui.label(
        RichText::new(tr!("settings.standards.where_its_value_comes_from"))
            .font(bar::font(ui, ui_type::BODY_EMPHASIS))
            .color(ecad_widgets::color(ecad_widgets::SHELL.text)),
    );
    ui.add_space(ecad_widgets::tokens::space::S);
    // The chain, broadest first, the level in use marked.
    egui::Grid::new("ecad.standards.chain").num_columns(3).spacing([12.0, 6.0]).show(ui, |ui| {
        for (at, Step { source, library, value: val, in_use }) in d.chain.iter().enumerate() {
            let used = *in_use;
            let words = library.clone().unwrap_or_else(|| source_word(*source).to_string());
            let name = if library.is_some() { format!("{CHAIN}.{at}") } else { format!("{CHAIN}.{}", source.as_str()) };
            let label = if used { RichText::new(&words).strong() } else { RichText::new(&words) };
            let r = ui.label(label);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Label, true, used, &words));
            ecad_widgets::prim::author_id(&r, &name);
            let shown = match (source, val) {
                (_, Some(x)) => crate::settings::standards_list::value_shown(entry, x),
                (Source::Standard, None) => tr!("settings.standards.no_value_of_its_own").into(),
                (Source::Page, None) => tr!("settings.standards.set_on_a_page_in_the").into(),
                (Source::Object | Source::Symbol, None) => tr!("settings.standards.set_on_a_device_in_the").into(),
                _ => "—".into(),
            };
            ui.label(if val.is_some() { RichText::new(shown) } else { RichText::new(shown).weak() });
            if used {
                ecad_widgets::prim::badge(ui, crate::text::label(IN_USE), source_tone(*source));
            } else {
                ui.label("");
            }
            ui.end_row();
        }
    });
    ui.add_space(ecad_widgets::tokens::space::M);
    let place = place_name(entry);
    if !entry.allows(Level::Project) {
        ecad_widgets::prim::read_value(ui, tr!("settings.standards.this_default_is_not_set_for"));
    }
    if let Some(place) = place {
        let words = tr!("settings.standards.open_place", place = place.to_string());
        if ui.add(ecad_widgets::prim::Button::new(&words).small()).with_author_id(OPEN).clicked() {
            t.open_place(entry);
        }
    }
}

/// Where a default that no line of Settings holds is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Elsewhere {
    Potentials,
    WireTypes,
    PageTypes,
    Publish,
}

fn elsewhere(e: &Entry) -> Option<Elsewhere> {
    use ecad_electrical::defaults::{pages, print, wires};
    if e.key == ecad_model::connectivity::wiring::WIRE_TYPE {
        Some(Elsewhere::WireTypes)
    } else if e.key == pages::PAGE_TYPE.key {
        Some(Elsewhere::PageTypes)
    } else if [wires::INCOMING_SUPPLY.key, wires::INCOMING_PROTECTED_AT.key].contains(&e.key) {
        Some(Elsewhere::Potentials)
    } else if e.key == print::CURRENT_CLOUDS.key {
        Some(Elsewhere::Publish)
    } else {
        None
    }
}

/// The name of the place where `e` is set: a page of Settings, a list of the Wiring workspace or Publish.
pub fn place_name(e: &Entry) -> Option<&'static str> {
    if let Some(line) = crate::settings::lines::place(e.key) {
        return Some(line.section.label());
    }
    Some(match elsewhere(e)? {
        Elsewhere::Potentials => tr!("shell.workspace.potentials"),
        Elsewhere::WireTypes => tr!("generated.wire_types"),
        Elsewhere::PageTypes => tr!("settings.pages.page_types"),
        Elsewhere::Publish => crate::shell::Tab::Publish.label(),
    })
}

impl App {
    /// Open the place where the default `e` is set, with the keyboard on it where it is a line of Settings.
    pub(crate) fn open_place(&mut self, e: &Entry) {
        if crate::settings::lines::place(e.key).is_some() {
            return self.open_setting(e.key);
        }
        match elsewhere(e) {
            Some(Elsewhere::Potentials) => self.open_potentials(),
            Some(Elsewhere::WireTypes) => self.open_wire_types(),
            Some(Elsewhere::PageTypes) => self.open_page_types(),
            Some(Elsewhere::Publish) => {
                self.close_settings();
                self.set_home(false);
                self.set_workspace(crate::shell::Workspace::Release);
                self.shell.state.set_tab(crate::shell::Tab::Publish);
            }
            None => {}
        }
    }
}

/// The standard header: the standard's name, what it holds, and its buttons;
/// each action states its consequence inline before anything is written. Esc writes nothing.
fn header_ui(t: &mut App, ui: &mut egui::Ui, writable: bool) {
    if !t.project_open() {
        return;
    }
    let read = t.project.clone().and_then(|p| {
        p.read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let (v, n) = ecad_electrical::styles::commands::styles::standard_counts(doc);
            let named = |(id, l): (LibraryId, &ecad_model::Library)| (id, l.name.to_string());
            let layers: Vec<String> = doc.standard_layers().map(|(_, l)| l.named()).collect();
            (doc.company_library().map(|(_, l)| l.name.to_string()), v, n, doc.picked_standard().map(named), layers)
        })
        .ok()
    });
    let Some((name, values, styles, picked, layers)) = read else { return };
    let under = picked.as_ref().map(|(_, n)| n.clone()).unwrap_or_default();
    let mut line: Option<StandardParams> = None;
    let mode = t.settings.standards.header.clone();
    let esc = crate::shell::keys::escape_pressed(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("settings.standards.standard_caption")).small().strong()).with_author_id(HEADER);
        pick_ui(t, ui, writable, picked.as_ref());
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let h = &mut t.settings.standards.header;
            match name {
                None => {
                    if ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.make_a_standard"))).with_author_id(MAKE).clicked() {
                        *h = HeaderMode::Make(String::new());
                    }
                }
                Some(ref n) => {
                    if ui
                        .add_enabled(writable, egui::Button::new(tr!("settings.standards.back_to", name = under.clone())))
                        .with_author_id(BACK)
                        .clicked()
                    {
                        *h = HeaderMode::Back;
                    }
                    if ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.copy_from_project"))).with_author_id(COPY_FROM).clicked() {
                        *h = HeaderMode::Copy(String::new(), None);
                    }
                    if ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.rename"))).with_author_id(RENAME).clicked() {
                        *h = HeaderMode::Rename(n.clone());
                    }
                }
            }
        });
    });
    // What the project goes by, the nearest first, and how much its own layer says.
    let mut stands = tr!("settings.standards.the_first_counts", layers = layers.join(" ▸ "));
    if let Some(n) = &name {
        let own = tr!("settings.standards.own_layer_says", name = n.clone(), values = values.to_string(), styles = styles.to_string());
        stands = format!("{stands} {own}");
    }
    let stands = RichText::new(&stands).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
    ecad_widgets::prim::author_id(&ui.label(stands), STANDARD_LINE);
    if !writable {
        if mode != HeaderMode::Idle {
            t.settings.standards.header = HeaderMode::Idle;
        }
        return;
    }
    match mode {
        HeaderMode::Idle => {}
        HeaderMode::Make(mut text) | HeaderMode::Rename(mut text) => {
            let making = matches!(t.settings.standards.header, HeaderMode::Make(_));
            let mut go = false;
            ui.horizontal(|ui| {
                let r = TextEntry::new(&mut text, tr!("settings.standards.standard_name"))
                    .author_id(HEADER_NAME)
                    .placeholder(tr!("settings.standards.standard_name"))
                    .width(NAME_WIDTH)
                    .show(ui);
                go = ui
                    .button(if making { tr!("settings.standards.make") } else { tr!("commands.actions.rename") })
                    .with_author_id(HEADER_CONFIRM)
                    .clicked()
                    || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if ui.button(tr!("agent.undo_session.cancel")).clicked() {
                    t.settings.standards.header = HeaderMode::Idle;
                }
            });
            if esc {
                t.settings.standards.header = HeaderMode::Idle;
            } else if go && text.trim().is_empty() {
                t.settings.standards.header_error = Some(tr!("settings.standards.a_standard_needs_a_name").into());
            } else if go {
                let name = Some(text.trim().to_string());
                line = Some(if making { StandardParams { new: name, ..Default::default() } } else { StandardParams { name, ..Default::default() } });
            } else if t.settings.standards.header != HeaderMode::Idle {
                t.settings.standards.header = if making { HeaderMode::Make(text) } else { HeaderMode::Rename(text) };
            }
        }
        HeaderMode::Copy(mut path, read) => {
            let mut look = false;
            let mut copy = false;
            ui.horizontal(|ui| {
                let r = crate::shell::pick::path_field(ui, &mut path, HEADER_NAME, crate::shell::pick::ECAD_FILE, Some(PATH_WIDTH));
                look = ui.button(tr!("settings.standards.read")).clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                if read.is_some() {
                    copy = ui.button(tr!("commands.actions.copy")).with_author_id(HEADER_CONFIRM).clicked();
                }
                if ui.button(tr!("agent.undo_session.cancel")).clicked() {
                    t.settings.standards.header = HeaderMode::Idle;
                }
            });
            if let Some((other, v, n)) = &read {
                let current = name.clone().unwrap_or_else(|| under.clone());
                let words = tr!(
                    "settings.standards.replace_current_with_other_v_values",
                    current = current.to_string(),
                    other = other.to_string(),
                    v = v.to_string(),
                    n = n.to_string()
                );
                ui.label(RichText::new(words).small()).with_author_id(HEADER_CONSEQUENCE);
            }
            if esc {
                t.settings.standards.header = HeaderMode::Idle;
            } else if copy {
                line = Some(StandardParams { from: Some(path.trim().to_string()), ..Default::default() });
            } else if t.settings.standards.header != HeaderMode::Idle {
                let fresh = if look {
                    match ecad_engine::file::read_standard(path.trim()) {
                        Ok(layers) => layers.first().map(|(_, l)| {
                            let of = l.copy.as_ref();
                            let styles = of.map_or(0, |c| c.styles.values().map(|m| m.len()).sum());
                            (l.name.to_string(), of.map_or(0, |c| c.values.len()), styles)
                        }),
                        Err(e) => {
                            t.settings.standards.header_error = Some(e.to_string());
                            None
                        }
                    }
                } else {
                    read
                };
                t.settings.standards.header = HeaderMode::Copy(path, fresh);
            }
        }
        HeaderMode::Back => {
            let words =
                tr!("settings.standards.values_and_styles_go", values = values.to_string(), styles = styles.to_string(), name = under.clone());
            let mut go = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(words).small()).with_author_id(HEADER_CONSEQUENCE);
                go = ui.button(tr!("settings.standards.back_to", name = under.clone())).with_author_id(HEADER_CONFIRM).clicked();
                if ui.button(tr!("agent.undo_session.cancel")).clicked() || esc {
                    t.settings.standards.header = HeaderMode::Idle;
                }
            });
            if go {
                line = Some(StandardParams { remove: Some(true), ..Default::default() });
            }
        }
    }
    if let Some(e) = &t.settings.standards.header_error {
        ui.label(RichText::new(e).small().color(ui.visuals().error_fg_color));
    }
    if let Some(line) = line {
        let r = t.run_typed::<Standard>(&line);
        let v = &mut t.settings.standards;
        if r.is_none() {
            v.header = HeaderMode::Idle;
        }
        v.header_error = r;
    }
}

/// The standard picked, from the libraries of this computer. One that can't be picked says why under the pointer.
fn pick_ui(t: &mut App, ui: &mut egui::Ui, writable: bool, picked: Option<&(LibraryId, String)>) {
    let libraries = &mut t.library.libraries;
    libraries.read_once();
    let mut all = libraries.shelf.standards();
    // The project has its copy, whether this computer has the library or not.
    if let Some((id, name)) = picked.filter(|(id, _)| all.iter().all(|c| c.id != *id)) {
        all.insert(0, Choice { id: *id, name: name.clone(), version: String::new(), why_not: None });
    }
    let was = all.iter().position(|c| Some(c.id) == picked.map(|(id, _)| *id)).unwrap_or(usize::MAX);
    let names: Vec<&str> = all.iter().map(|c| c.name.as_str()).collect();
    let off: Vec<Option<&str>> = all.iter().map(|c| c.why_not.as_deref()).collect();
    let mut at = was;
    Select::new(&mut at, &names, tr!("library.browser.standard")).author_id(PICK).off(&off).read_only(!writable).width(NAME_WIDTH).show(ui);
    if at != was
        && let Some(c) = all.get(at)
    {
        libraries.wanted = Some(Wanted::Standard(c.id));
    }
    let other = ecad_widgets::control::link(ui, tr!("libraries.open_a_library"));
    ecad_widgets::prim::author_id(&other, OPEN_LIBRARY);
    if other.clicked() {
        t.close_settings();
        t.set_home(false);
        t.library.libraries.in_project = false;
        t.set_workspace(crate::shell::Workspace::Library);
        t.shell.state.set_tab(crate::shell::Tab::Libraries);
    }
}

/// The shared style detail of the focused style row.
fn style_detail_ui(t: &mut App, ui: &mut egui::Ui, writable: bool) {
    let i = t.settings.standards.catalogue;
    // Cable types, rating tables and heat-transfer entries have no built-in style to start
    // from, and a gland type is made new; rating tables show their rows, Import CSV… and Export CSV.
    if let Some(word) = t.settings.standards.cats.get(i).map(|c| c.0.catalogue.catalogue).filter(|w| {
        matches!(
            w,
            ecad_model::StyleCatalogue::Cable
                | ecad_model::StyleCatalogue::Gland
                | ecad_model::StyleCatalogue::RatingTable
                | ecad_model::StyleCatalogue::HeatTransfer
        )
    }) {
        let focus =
            t.settings.standards.style_focus.and_then(|row| t.settings.standards.cats.get(i).and_then(|c| c.0.row(row)).map(|r| r.id.clone()));
        if crate::wires::rating::catalogue_ui(t, ui, writable, word, focus) {
            return;
        }
    }
    let (Some(cat), Some(row)) = (t.settings.standards.cats.get(i).map(|c| c.0.catalogue), t.settings.standards.style_focus) else {
        ecad_widgets::prim::read_value(ui, tr!("settings.standards.choose_a_style_to_see_its"));
        return;
    };
    let Some(id) = t.settings.standards.cats.get(i).and_then(|c| c.0.row(row)).map(|r| r.id.clone()) else { return };
    let Some(p) = t.project.clone() else { return };
    let read = p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let d = sc::detail(doc, cat, &id);
        let others: Vec<(String, String)> =
            ecad_model::registry::styles::rows(doc, cat).into_iter().filter(|r| r.id != id).map(|r| (r.id.text(), r.name)).collect();
        (d, others)
    });
    let Ok((d, others)) = read else { return };
    // Used by in the table, for this row only.
    if let Some((src, tb)) = t.settings.standards.cats.get_mut(i)
        && src.used.as_ref().is_none_or(|(k, _)| *k != row)
    {
        src.used = Some((row, d.users.0.to_string()));
        tb.update(src, Changed::Keys(vec![row]));
    }
    let actions = sc::show_detail(ui, cat, &d, &mut t.settings.standards.style_detail, writable, &others);
    for a in actions {
        let sc::DetailAction::Run(line) = a;
        let r = match line {
            Ok(line) => t.run_line(&line),
            Err(e) => Some(e).map(|e| e.to_string()),
        };
        t.settings.standards.style_detail.error = r;
    }
}
