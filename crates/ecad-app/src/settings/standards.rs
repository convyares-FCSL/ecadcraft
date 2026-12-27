//! Settings ▸ Standards: one table of every default
//! with its value and an origin badge ([`crate::settings::standards_list`]), filtered by group or by
//! "Overridden", and on the right the chosen default's chain, built-in → standard → project →
//! page → object, with the level in use marked. A level is listed only when it holds a value or
//! the entry allows it (push-back 8). The project's value is changed or reset here through
//! `setdefault`; before applying, the detail says how many objects use the value and what
//! changes for them (computed by `defaults::users`, not by applying). Page and object values are
//! set in the inspector.
//!
//! The standard line is the **standard header** (make, rename, copy
//! from another project, back to IEC, each saying its consequence first, inline, with no dialog),
//! and the catalogue strip reads one list, [`CATALOGUES`]: Defaults, then one table per style
//! catalogue ([`crate::settings::style_catalogues`]) with the shared style detail on the right. A
//! later catalogue (wire types) adds one line there.

use ecad_electrical::defaults::{self};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_electrical::styles::commands::styles::{Standard, StandardParams};
use ecad_model::registry::{Entry, Level, Scope, Source};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::table::{Changed, Table, TableEvent};
use eframe::egui::{self, RichText};

use crate::settings::standards_list::{DefaultsSource, source_tone, source_word, typed_value, value_text};
use crate::settings::style_catalogues::{self as sc, CatalogueSource, DetailState};
use crate::shell::app::App;
use crate::shell::bar;
use ecad_widgets::tokens::{space, ui_type};

/// A standard's card, and the tag in its corner.
const CARD_H: f32 = 84.0;
const TAG: egui::Vec2 = egui::vec2(52.0, 20.0);

/// Entry widths: a value, a standard's name, a project's path.
const VALUE_WIDTH: f32 = 160.0;
const NAME_WIDTH: f32 = 200.0;
const PATH_WIDTH: f32 = 320.0;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const STANDARD_LINE: &str = "ecad.standards.standard";
/// `ecad.standards.catalogue.<word>`.
pub(crate) const CATALOGUE_DEFAULTS: &str = "ecad.standards.catalogue.defaults";
pub const CATALOGUE_STYLES: &str = "ecad.standards.catalogue.text";
/// The old ids of those two tabs, kept as aliases.
pub(crate) const ALIAS_DEFAULTS: &str = "ecad.standards.defaults";
pub(crate) const ALIAS_TEXT_STYLES: &str = "ecad.standards.text_styles";
pub const VALUE: &str = "ecad.standards.value";
pub const APPLY: &str = "ecad.standards.apply";
pub const RESET: &str = "ecad.standards.reset";
pub const CONSEQUENCE: &str = "ecad.standards.consequence";
pub(crate) const ERROR: &str = "ecad.standards.error";
pub const IN_USE: &str = "In use";
/// The catalogue list's width and the detail's.
pub(crate) const CATALOGUE_LIST_W: f32 = 232.0;
pub(crate) const DETAIL_W: f32 = 420.0;
/// The detail's width in a short window.
const DETAIL_MIN_W: f32 = 300.0;
/// The standards cards: IEC in use; US and another standard come later.
pub(crate) const CARD_IEC: &str = "ecad.standards.card.iec";
/// The standard header and its parts.
pub const HEADER: &str = "ecad.standards.header";
pub const MAKE: &str = "ecad.standards.header.make";
pub const RENAME: &str = "ecad.standards.header.rename";
/// Standards ▸ Frames, a frame's **Edit in Library**.
pub(crate) const EDIT_IN_LIBRARY: &str = "ecad.standards.frame.edit_in_library";
pub(crate) const COPY_FROM: &str = "ecad.standards.header.copy_from";
pub const BACK_TO_IEC: &str = "ecad.standards.header.back_to_iec";
pub const HEADER_NAME: &str = "ecad.standards.header.name";
pub const HEADER_CONSEQUENCE: &str = "ecad.standards.header.consequence";
pub const HEADER_CONFIRM: &str = "ecad.standards.header.confirm";

/// The style catalogues on the strip after Defaults, one line each: the
/// catalogue word, the tab's stable id (its author id) and the table's id.
/// `ecad.standards.text_styles` is an alias id of the text styles' tab.
#[rustfmt::skip]
pub const CATALOGUES: &[(ecad_model::StyleCatalogue, &str, &str)] = &[
    (ecad_model::StyleCatalogue::Text, CATALOGUE_STYLES, "standards.text"),
    (ecad_model::StyleCatalogue::Location, "ecad.standards.catalogue.location", "standards.location"),
    (ecad_model::StyleCatalogue::Frame, "ecad.standards.catalogue.frame", "standards.frame"),
    (ecad_model::StyleCatalogue::Wire, "ecad.standards.catalogue.wire", "standards.wire"),
    (ecad_model::StyleCatalogue::Cable, "ecad.standards.catalogue.cable", "standards.cable"),
    (ecad_model::StyleCatalogue::Connector, "ecad.standards.catalogue.connector", "standards.connector"),
    (ecad_model::StyleCatalogue::Gland, "ecad.standards.catalogue.gland", "standards.gland"),
    (ecad_model::StyleCatalogue::PartType, "ecad.standards.catalogue.parttype", "standards.parttype"),
    (ecad_model::StyleCatalogue::PlcPart, "ecad.standards.catalogue.plcpart", "standards.plcpart"),
    (ecad_model::StyleCatalogue::RatingTable, "ecad.standards.catalogue.ratingtable", "standards.ratingtable"),
    (ecad_model::StyleCatalogue::HeatTransfer, "ecad.standards.catalogue.heattransfer", "standards.heattransfer"),
];

/// What a catalogue's table says when the project's standard has none of its kind (with no
/// project open every table says [`NO_PROJECT`]). Shown through the lookup, as table text is.
#[rustfmt::skip]
pub const EMPTY_TEXTS: &[(ecad_model::StyleCatalogue, &str)] = &[
    (ecad_model::StyleCatalogue::Cable, "No cable types in this standard yet."),
    (ecad_model::StyleCatalogue::Connector, "No connector types in this standard yet."),
    (ecad_model::StyleCatalogue::Frame, "No frames in this standard yet."),
    (ecad_model::StyleCatalogue::Gland, "No gland types in this standard yet."),
    (ecad_model::StyleCatalogue::Location, "No location boxes in this standard yet."),
    (ecad_model::StyleCatalogue::Page, "No page types in this standard yet."),
    (ecad_model::StyleCatalogue::PartType, "No part types in this standard yet."),
    (ecad_model::StyleCatalogue::PlcPart, "No PLC parts in this standard yet."),
    (ecad_model::StyleCatalogue::RatingTable, "No rating tables in this standard yet."),
    (ecad_model::StyleCatalogue::Text, "No text styles in this standard yet."),
    (ecad_model::StyleCatalogue::Wire, "No wire types in this standard yet."),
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
    /// Back to IEC: its consequence, then the confirm.
    Back,
}

/// The screen's state: both tables, the row shown in the detail and the value being typed.
#[derive(Debug)]
pub struct StandardsView {
    pub defaults: DefaultsSource,
    pub table: Table<u16>,
    /// One table per style catalogue, in [`CATALOGUES`] order.
    pub cats: Vec<(CatalogueSource, Table<u16>)>,
    /// 0: Defaults, then 1 + the index into [`CATALOGUES`].
    pub catalogue: usize,
    /// The style row in the detail, per catalogue tab.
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
    /// The project value being typed, for the focused row.
    pub edit: String,
    /// The name being typed for a connector type of one's own.
    naming: Option<String>,
    edit_for: Option<u16>,
    pub error: Option<String>,
    /// `users` of the focused row at a change count: (row, count, users).
    users: Option<(u16, u64, usize)>,
}

impl Default for StandardsView {
    fn default() -> Self {
        let mut table = Table::new("standards", tr!("library.details.defaults"));
        table.empty = crate::text::label(NO_PROJECT);
        let cats = CATALOGUES
            .iter()
            .filter_map(|(w, _, id)| Some((ecad_drawing_style::REGISTRY.catalogue(*w)?, *id)))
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
            edit: String::new(),
            naming: None,
            edit_for: None,
            error: None,
            users: None,
        }
    }
}

impl StandardsView {
    /// Show the row of registry key `key` in the detail (and select it in the table).
    pub fn focus_key(&mut self, key: &str) {
        self.catalogue = 0;
        match self.defaults.key_of(key) {
            Some(k) => self.focus_row(k),
            None => self.want = Some(key.to_string()),
        }
    }

    fn focus_row(&mut self, k: u16) {
        self.focus = Some(k);
        self.want = None;
        self.table.selection.set([k]);
        self.table.reveal(&[k]);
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

/// What the detail shows of the focused entry, read in one go.
struct Detail {
    /// (source, value as shown) broadest first.
    chain: Vec<(Source, Option<String>)>,
    from: Source,
    current: String,
}

fn detail(t: &mut App, entry: &'static Entry) -> Option<Detail> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let unit = doc.settings().length_unit;
        let r = ecad_model::registry::resolve(doc, entry, Scope::project());
        let shown = |v: ecad_model::registry::Value<'_>, from| {
            let text = value_text(entry, &ecad_model::registry::Resolved { value: v, from }, unit);
            crate::settings::standards_list::type_named(doc, entry, &text).unwrap_or(text)
        };
        let chain = ecad_model::registry::chain(doc, entry, Scope::project()).into_iter().map(|(s, v)| (s, v.map(|v| shown(v, s)))).collect();
        Detail { chain, from: r.from, current: value_text(entry, &r, unit) }
    })
    .ok()
}

/// How many objects use the project's value of the focused row, kept per change count.
fn users(t: &mut App, row: u16, entry: &'static Entry) -> usize {
    let p = t.project.clone();
    let count = p.as_ref().and_then(|p| p.read(&mut t.cad.session, |p, _| p.change_count()).ok()).unwrap_or(0);
    if let Some((r, n, u)) = t.settings.standards.users
        && r == row
        && n == count
    {
        return u;
    }
    let u = p.and_then(|p| p.read(&mut t.cad.session, |p, _| defaults::users(p.ledger.document(), entry)).ok()).unwrap_or(0);
    t.settings.standards.users = Some((row, count, u));
    u
}

/// The consequence line (push-back 2): what changes, said before applying.
pub fn consequence(entry: &Entry, n: usize, current: &str, new: &str) -> String {
    let noun = defaults::users_noun(entry);
    let (one, many) = match noun {
        "devices" => (tr!("settings.standards.device_uses"), tr!("settings.standards.devices_use")),
        "wires" => (tr!("settings.standards.wire_uses"), tr!("settings.standards.wires_use")),
        _ => (tr!("settings.standards.page_uses"), tr!("settings.standards.pages_use")),
    };
    let who = if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    if entry.key.ends_with(".prefix") {
        return tr!(
            "settings.standards.who_current_fixed_and_released_tags",
            who = who.to_string(),
            current = current.to_string(),
            new = new.to_string()
        );
    }
    tr!("settings.standards.who_current_after_the_change_they", who = who.to_string(), current = current.to_string(), new = new.to_string())
}

/// The words of a level in the chain.
fn level_words(s: Source) -> String {
    match s {
        Source::Standard => tr!("settings.standards.standard_name_2", name = crate::text::label(crate::settings::STANDARD).to_string()),
        other => source_word(other).to_string(),
    }
}

/// Draw the screen.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    sync(t);
    let writable = t.project_open() && !t.header().read_only;
    // The standards as cards across the top, the standard header's actions
    // under them, then the catalogues as a list at the left, the table, and the detail at the
    // right.
    let full = ui.max_rect();
    let pad = space::XL + space::S;
    let top = egui::Rect::from_min_max(egui::pos2(full.left() + pad, full.top() + space::L), egui::pos2(full.right() - pad, full.bottom()));
    let used = crate::settings::in_rect(ui, top, "ecad.standards.top", |ui| {
        standard_cards(ui);
        ui.add_space(space::S);
        header_ui(t, ui, writable);
        ui.add_space(space::M);
        ui.min_rect().bottom()
    });
    let s = ecad_widgets::SHELL;
    let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line));
    let below = egui::Rect::from_min_max(egui::pos2(full.left(), used), full.max);
    ui.painter().hline(below.x_range(), below.top() + 0.5, line);
    let list = egui::Rect::from_min_max(below.min, egui::pos2(below.left() + CATALOGUE_LIST_W, below.bottom()));
    ui.painter().vline(list.right() - 0.5, list.y_range(), line);
    let mut tabs: Vec<(String, &str)> = vec![(tr!("settings.standards.all_defaults").into(), CATALOGUE_DEFAULTS)];
    for (w, name, _) in CATALOGUES {
        if let Some(c) = ecad_drawing_style::REGISTRY.catalogue(*w) {
            tabs.push((crate::text::label(c.plural).to_string(), name));
        }
    }
    let defaults_n = crate::settings::standards_list::entries().count();
    let mut choose = None;
    let mut y = list.top() + space::S;
    for (i, (label, name)) in tabs.into_iter().enumerate() {
        let r = egui::Rect::from_min_size(
            egui::pos2(list.left(), y),
            egui::vec2(list.width() - ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::tokens::size::ROW_TABLE),
        );
        y += 30.0;
        let on = t.settings.standards.catalogue == i;
        let resp = ui.interact(r, egui::Id::unique(("ecad.standards.catalogue", name)), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
        ecad_widgets::prim::author_id(&resp, name);
        // The old ids stay as aliases over the same tab.
        let alias = [(CATALOGUE_DEFAULTS, ALIAS_DEFAULTS), (CATALOGUE_STYLES, ALIAS_TEXT_STYLES)].iter().find(|(n, _)| *n == name).map(|(_, a)| *a);
        let mut clicked = resp.clicked();
        if let Some(a) = alias {
            let ar = ui.interact(r, egui::Id::unique(("ecad.standards.alias", a)), egui::Sense::click());
            ar.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, &label));
            ecad_widgets::prim::author_id(&ar, a);
            clicked |= ar.clicked();
        }
        if on {
            ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.accent_soft));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
        }
        bar::text_at(ui, r.left() + space::L, r.center().y, &label, ui_type::BODY, ecad_widgets::color(if on { s.text } else { s.text_2 }));
        if i == 0 {
            ui.painter().text(
                egui::pos2(r.right() - space::L, r.center().y),
                egui::Align2::RIGHT_CENTER,
                defaults_n.to_string(),
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(s.text_3),
            );
        }
        if clicked && !on {
            choose = Some(i);
        }
    }
    if let Some(i) = choose {
        t.settings.standards.catalogue = i;
        t.settings.standards.style_focus = None;
        t.settings.standards.style_detail = DetailState::default();
    }
    let rest = egui::Rect::from_min_max(egui::pos2(list.right(), below.top()), below.max);
    // The detail takes less of a short window (a laptop's), so the table keeps room for its columns.
    let detail_w = (rest.width() * 0.36).clamp(DETAIL_MIN_W, DETAIL_W);
    let right = egui::Rect::from_min_max(egui::pos2(rest.right() - detail_w, rest.top()), rest.max);
    ui.painter().vline(right.left() + 0.5, right.y_range(), line);
    let left = egui::Rect::from_min_max(rest.min, egui::pos2(right.left(), rest.bottom())).shrink2(egui::vec2(space::S, 0.0));
    let right = right.shrink2(egui::vec2(space::L, space::L));
    let catalogue = t.settings.standards.catalogue;
    let events = crate::settings::in_rect(ui, left, "ecad.standards.table", |ui| {
        let v = &mut t.settings.standards;
        match catalogue.checked_sub(1).and_then(|i| v.cats.get_mut(i)) {
            None => {
                v.defaults.narrow = usize::from(left.width() < crate::settings::standards_list::NARROW)
                    + usize::from(left.width() < crate::settings::standards_list::NARROWER);
                v.table.show(ui, &v.defaults)
            }
            Some((src, tb)) => tb.show(ui, src),
        }
    });
    for e in events {
        match (catalogue, e) {
            (0, TableEvent::Selected(keys)) => t.settings.standards.focus = keys.first().copied(),
            (0, TableEvent::Open(k) | TableEvent::GoTo { key: k, .. }) => t.settings.standards.focus = Some(k),
            (_, TableEvent::Selected(keys)) => {
                let v = &mut t.settings.standards;
                if v.style_focus != keys.first().copied() {
                    v.style_focus = keys.first().copied();
                    v.style_detail = DetailState::default();
                }
            }
            (_, TableEvent::Export(what)) => crate::workspace::export(ui, what),
            _ => {}
        }
    }
    if catalogue > 0 {
        crate::settings::in_rect(ui, right, "ecad.standards.detail", |ui| style_detail_ui(t, ui, writable));
        return;
    }
    crate::settings::in_rect(ui, right, "ecad.standards.detail", |ui| detail_ui(t, ui, writable));
}

/// The name of the standard the project uses.
pub(crate) fn name_in_use(t: &mut App) -> String {
    let own = t.read_doc(|d| d.standard().map(|s| s.header.name.to_string())).flatten();
    own.unwrap_or_else(|| crate::text::label(crate::settings::STANDARD).to_string())
}

/// The standards as three cards: IEC, in use; US and another standard, which come
/// with named standards.
fn standard_cards(ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    let gap = space::L;
    let w = ((ui.available_width() - 2.0 * gap) / 3.0).max(120.0);
    let cards = [
        ("IEC", tr!("settings.standards.tags_k01_cab1_pump_connection_points")),
        ("US", tr!("settings.standards.tags_cr1_m1_tb1_nfpa_79")),
        (tr!("settings.standards.another_standard"), tr!("settings.standards.open_a_standard_from_an_ecadlib")),
    ];
    // A longer description (another language) makes every card taller, so the words stay inside the frame.
    let tall = cards
        .iter()
        .map(|(_, body)| ui.painter().layout(body.to_string(), bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2), w - 32.0).size().y)
        .fold(0.0_f32, f32::max);
    let card_h = CARD_H.max(40.0 + tall + space::M);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, (title, body)) in cards.iter().enumerate() {
            let on = i == 0;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(w, card_h), egui::Sense::hover());
            if on {
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, true, *title));
                ecad_widgets::prim::author_id(&resp, CARD_IEC);
            } else {
                resp.on_hover_text(tr!("settings.standards.named_standards_come_later"));
            }
            let p = ui.painter();
            let corner = ecad_widgets::style::corner(8.0);
            p.rect_filled(r, corner, ecad_widgets::color(if on { s.accent_soft } else { s.panel }));
            let edge = egui::Stroke::new(if on { 1.5 } else { 1.0 }, ecad_widgets::color(if on { s.accent } else { s.line }));
            p.rect_stroke(r, corner, edge, egui::StrokeKind::Inside);
            let dot = egui::pos2(r.left() + 20.0, r.top() + 22.0);
            p.circle_stroke(
                dot,
                7.0,
                egui::Stroke::new(ecad_widgets::tokens::line::SELECTED_PX, ecad_widgets::color(if on { s.accent } else { s.text_3 })),
            );
            if on {
                p.circle_filled(dot, 3.5, ecad_widgets::color(s.accent));
            }
            let ink = ecad_widgets::color(if on { s.text } else { s.text_2 });
            p.text(
                egui::pos2(dot.x + 14.0, dot.y),
                egui::Align2::LEFT_CENTER,
                *title,
                ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::TITLE.size),
                ink,
            );
            if on {
                let tag = egui::Rect::from_min_size(
                    egui::pos2(r.right() - TAG.x - ecad_widgets::tokens::space::L, r.top() + ecad_widgets::tokens::space::L),
                    TAG,
                );
                p.rect_stroke(
                    tag,
                    ecad_widgets::style::corner(4.0),
                    egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.accent)),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    tag.center(),
                    egui::Align2::CENTER_CENTER,
                    tr!("plc.list.in_use"),
                    bar::font(ui, ui_type::SMALL),
                    ecad_widgets::color(s.accent_text),
                );
            }
            let g = p.layout(body.to_string(), bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2), r.width() - 32.0);
            p.with_clip_rect(r.shrink(2.0)).galley(egui::pos2(r.left() + 16.0, r.top() + 40.0), g, ecad_widgets::color(s.text_2));
        }
    });
}

fn detail_ui(t: &mut App, ui: &mut egui::Ui, writable: bool) {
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
    let v = &mut t.settings.standards;
    if v.edit_for != Some(row) {
        v.edit = d.current.clone();
        v.edit_for = Some(row);
        v.naming = None;
        v.error = None;
    }
    ui.label(RichText::new(crate::text::label(entry.label)).font(bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(ecad_widgets::SHELL.text)));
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
        for (s, val) in &d.chain {
            let used = *s == d.from;
            let words = level_words(*s);
            let name = format!("ecad.standards.chain.{}", s.as_str());
            let label = if used { RichText::new(&words).strong() } else { RichText::new(&words) };
            let r = ui.label(label);
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Label, true, used, &words));
            ecad_widgets::prim::author_id(&r, &name);
            let shown = match (s, val) {
                (_, Some(x)) => crate::settings::standards_list::value_shown(entry, x),
                (Source::Standard, None) => tr!("settings.standards.no_value_of_its_own").into(),
                (Source::Page, None) => tr!("settings.standards.set_on_a_page_in_the").into(),
                (Source::Object | Source::Symbol, None) => tr!("settings.standards.set_on_a_device_in_the").into(),
                _ => "—".into(),
            };
            ui.label(if val.is_some() { RichText::new(shown) } else { RichText::new(shown).weak() });
            if used {
                ecad_widgets::prim::badge(ui, crate::text::label(IN_USE), source_tone(*s));
            } else {
                ui.label("");
            }
            ui.end_row();
        }
    });
    ui.add_space(ecad_widgets::tokens::space::M);
    if !entry.allows(Level::Project) {
        ecad_widgets::prim::read_value(ui, tr!("settings.standards.this_default_is_not_set_for"));
        return;
    }
    ui.label(RichText::new(tr!("settings.standards.project_value")).small().strong());
    let mut apply = false;
    let mut reset = false;
    let v = &mut t.settings.standards;
    let mut picked = None;
    ui.horizontal(|ui| {
        if crate::settings::standards_list::is_connector_type(entry) {
            let own = v.defaults.connector_types.clone();
            let label = tr!("settings.standards.project_value");
            let pick = |ui: &mut egui::Ui| crate::settings::connector_types::pick(ui, VALUE, label, VALUE_WIDTH, &own, &d.current, &mut v.naming);
            picked = ui.add_enabled_ui(writable, pick).inner.1;
            if d.from == Source::Project {
                reset = ui.add_enabled(writable, egui::Button::new(tr!("inspector.reset"))).with_author_id(RESET).clicked();
            }
            return;
        }
        let r = ui
            .add_enabled_ui(writable, |ui| {
                TextEntry::new(&mut v.edit, tr!("settings.standards.project_value")).author_id(VALUE).width(VALUE_WIDTH).show(ui)
            })
            .inner;
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        apply = ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.apply"))).with_author_id(APPLY).clicked() || (enter && writable);
        if d.from == Source::Project {
            reset = ui.add_enabled(writable, egui::Button::new(tr!("inspector.reset"))).with_author_id(RESET).clicked();
        }
    });
    if !writable {
        ui.label(RichText::new(tr!("inspector.checks_tab.the_project_is_read_only")).small().weak());
    }
    if let Some(p) = picked {
        v.edit = p;
        apply = true;
    }
    let typed = v.edit.trim().to_string();
    let unit = t.settings.standards.defaults.unit;
    let parsed = typed_value(entry, &typed, unit)
        .and_then(|v| ecad_electrical::styles::commands::defaults::json_stored_text(entry, &serde_json::Value::String(v)));
    let changes = match &parsed {
        Ok(s) => entry
            .parse(s)
            .map(|x| value_text(entry, &ecad_model::registry::Resolved { value: x, from: Source::Project }, unit))
            .filter(|n| *n != d.current),
        Err(_) => None,
    };
    if let (Err(e), false) = (&parsed, typed.is_empty() || typed == d.current) {
        ui.label(RichText::new(e.to_string()).small().color(ui.visuals().warn_fg_color));
    }
    if let Some(new) = &changes {
        let n = users(t, row, entry);
        let line = consequence(entry, n, &d.current, new);
        ui.label(RichText::new(&line).small()).with_author_id(CONSEQUENCE);
    }
    if let Some(e) = &t.settings.standards.error {
        ui.label(RichText::new(e).small().color(ui.visuals().error_fg_color)).with_author_id(ERROR);
    }
    let call = if reset {
        Some(default_cmds::call(entry.key, Level::Project, Target::Project, None))
    } else if apply && changes.is_some() {
        parsed.ok().map(|s| default_cmds::call(entry.key, Level::Project, Target::Project, Some(&s)))
    } else {
        None
    };
    if let Some(call) = call {
        let r = t.run_typed::<default_cmds::Setdefault>(&call);
        let v = &mut t.settings.standards;
        v.error = r;
        if v.error.is_none() {
            v.edit_for = None;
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
            (doc.standard().map(|s| s.header.name.to_string()), v, n)
        })
        .ok()
    });
    let Some((name, values, styles)) = read else { return };
    let mut line: Option<StandardParams> = None;
    let mode = t.settings.standards.header.clone();
    let esc = crate::shell::keys::escape_pressed(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr!("settings.standards.standard_caption")).small().strong()).with_author_id(HEADER);
        let words = match &name {
            None => crate::text::label(crate::settings::STANDARD).to_string(),
            Some(n) => {
                tr!("settings.standards.n_based_on_iec_values_values", n = n.to_string(), values = values.to_string(), styles = styles.to_string())
            }
        };
        // A label, not the read value's link: it goes nowhere.
        let line = ecad_widgets::prim::read_value(ui, &words);
        line.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
        ecad_widgets::prim::author_id(&line, STANDARD_LINE);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let h = &mut t.settings.standards.header;
            match name {
                None => {
                    if ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.make_a_standard"))).with_author_id(MAKE).clicked() {
                        *h = HeaderMode::Make(String::new());
                    }
                }
                Some(ref n) => {
                    if ui.add_enabled(writable, egui::Button::new(tr!("settings.standards.back_to_iec"))).with_author_id(BACK_TO_IEC).clicked() {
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
                let current = name.clone().unwrap_or_else(|| crate::text::label(crate::settings::STANDARD).to_string());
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
                        Ok(s) => Some((s.header.name.to_string(), s.values.len(), s.styles.values().map(|m| m.len()).sum())),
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
            let words = tr!("settings.standards.values_values_and_styles_styles_go", values = values.to_string(), styles = styles.to_string());
            let mut go = false;
            ui.horizontal(|ui| {
                ui.label(RichText::new(words).small()).with_author_id(HEADER_CONSEQUENCE);
                go = ui.button(tr!("settings.standards.back_to_iec")).with_author_id(HEADER_CONFIRM).clicked();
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

/// The shared style detail of the focused style row.
fn style_detail_ui(t: &mut App, ui: &mut egui::Ui, writable: bool) {
    let catalogue = t.settings.standards.catalogue;
    let Some(i) = catalogue.checked_sub(1) else { return };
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
    // A frame's block is edited in Library ▸ Title blocks.
    if cat.catalogue == ecad_model::StyleCatalogue::Frame
        && ui.button(tr!("settings.standards.edit_in_library")).with_author_id(EDIT_IN_LIBRARY).clicked()
    {
        t.open_title_blocks(None);
        t.tb_refresh();
        t.tb_open(&id.text());
        return;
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

/// A button's stable id (its author id), chained; the button is named by its own words.
trait AuthorId {
    fn with_author_id(self, id: &str) -> Self;
}

impl AuthorId for egui::Response {
    fn with_author_id(self, id: &str) -> Self {
        ecad_widgets::prim::author_id(&self, id);
        self
    }
}
