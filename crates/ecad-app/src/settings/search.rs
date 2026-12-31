//! The search in Settings' list: a word finds the pages, their lines by name and by what they change, the tables of styles and
//! types, every default, every check, every field that can be required and every key. What is found opens at its line, a default with
//! its value ready to type in, or on Standard where no page has it.

use ecad_model::objects::checks::CheckKind;
use ecad_model::objects::fields::FieldId;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::lines::{self, LINES, Line, Own};
use crate::settings::{Section, standards_list};
use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::keymap;

/// The search box's stable id, and a result's, followed by its place in the list.
pub const BOX: &str = "settings.search";
pub const RESULT: &str = "settings.search.result";
/// The list of what the search found.
const FOUND: &str = "settings.search.found";

/// A result's height: what it is over where it is.
const ROW_H: f32 = 42.0;

/// A row of a page that is not made of lines, which the search goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A check, by its switch.
    Check(CheckKind),
    /// A field that can be required, by its switch.
    Field(FieldId),
    /// A key, by the word of what it does.
    Key(&'static str),
}

/// What a search found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The setting's words, or the page's.
    pub label: String,
    /// The page it is on.
    pub section: Section,
    /// The line it is, or is in.
    pub line: Option<&'static Line>,
    /// The default it is, by its registry key.
    pub key: Option<&'static str>,
    /// The table of styles or types it is.
    pub table: Option<ecad_model::StyleCatalogue>,
    /// The row it is, on Checks and on Keys.
    pub row: Option<Row>,
}

impl Found {
    fn on(section: Section, label: impl Into<String>) -> Found {
        Found { label: label.into(), section, line: None, key: None, table: None, row: None }
    }
}

/// The rows of the pages that are not made of lines, by their words.
fn own_rows() -> Vec<Found> {
    let mut rows: Vec<Found> =
        crate::settings::project::DETAILS.iter().map(|k| Found::on(Section::Project, crate::settings::project::detail_label(k))).collect();
    rows.extend(
        [
            (Section::Project, tr!("title_blocks.canvas.logo")),
            (Section::Project, tr!("settings.project.function")),
            (Section::Project, tr!("settings.project.location")),
            (Section::Project, tr!("settings.project.other_properties")),
            (Section::Look, tr!("settings.appearance.interface_language")),
            (Section::Look, tr!("settings.look.use_now")),
            (Section::Look, tr!("settings.look.themes")),
            (Section::Look, tr!("settings.appearance.long_lists")),
            (Section::Look, tr!("settings.appearance.auto_collapse")),
            (Section::Drawing, tr!("settings.line.up_to")),
            (Section::Drawing, tr!("settings.line.ask_cable")),
            (Section::Folders, tr!("shell.home.new_projects")),
            (Section::Folders, tr!("settings.projects.daily_copies")),
            (Section::Folders, tr!("settings.projects.days_kept")),
            (Section::Folders, tr!("panels.update_3d.link")),
        ]
        .map(|(section, label)| Found::on(section, label)),
    );
    // Each theme is found by its name.
    rows.extend(ecad_widgets::Theme::all().map(|theme| Found::on(Section::Look, crate::shell::theme::name(theme))));
    rows
}

/// The checks, the fields that can be required, the keys and the step of a simulation, each with the words it is found by. A key is found by what is
/// pressed too.
fn table_rows() -> impl Iterator<Item = (Found, String)> {
    let row = |section, label: String, row, more: String| {
        let words = format!("{label} {more}");
        (Found { row: Some(row), ..Found::on(section, label) }, words)
    };
    let checks = CheckKind::ALL.into_iter().map(move |k| row(Section::Checks, crate::checks::kind_words(k), Row::Check(k), k.name().into()));
    let fields = FieldId::ALL.into_iter().filter(|f| f.user_no().is_none()).map(move |f| {
        let words = format!("{} {}", tr!("settings.checks.required_fields"), f.word());
        row(Section::Checks, crate::settings::checks::field_words(f), Row::Field(f), words)
    });
    let keys = keymap::TABLE.iter().map(move |e| {
        let chords: Vec<String> = keymap::with(|k| k.chords(e.id)).iter().map(|c| c.words()).collect();
        row(Section::Keys, e.name(), Row::Key(e.id), chords.join(" "))
    });
    let step = Found::on(Section::Drawing, tr!("settings.line.calculation_step"));
    let words = format!("{} {} {}", step.label, tr!("settings.line.calculation_step.what"), tr!("settings.line.calculation_step.find"));
    checks.chain(fields).chain(keys).chain([(step, words)])
}

/// The default a line is, where it holds one and nothing else.
fn only_default(line: &Line) -> Option<&'static str> {
    match line.keys {
        [key] if line.own.is_none() => Some(key),
        _ => None,
    }
}

/// A line, with every word it is found by: its name, what it changes, and the name and key of the one default it is.
fn of_line(line: &'static Line) -> (Found, String) {
    let key = only_default(line);
    let table = match line.own {
        Some(Own::Catalogue(word)) => Some(word),
        _ => None,
    };
    let default = key.and_then(|k| ecad_drawing_style::REGISTRY.find(k)).map_or_else(String::new, standards_list::name_of);
    let words = format!("{} {} {default} {}", line.name(), line.what(), key.unwrap_or_default());
    (Found { line: Some(line), key, table, ..Found::on(line.section, line.name()) }, words)
}

/// What has every word of `query` in its words, its page's or its key: the pages, then the rows whose own name has them,
/// then the rest.
pub fn find(query: &str) -> Vec<Found> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let has = |text: &str| {
        let text = text.to_lowercase();
        words.iter().all(|w| text.contains(w))
    };
    let mut found: Vec<Found> = Section::ALL.into_iter().filter(|s| has(s.label()) || has(s.about())).map(|s| Found::on(s, s.label())).collect();
    // A default beside others in its line, or that no page sets, by its own name.
    let defaults = standards_list::entries().filter_map(|e| {
        let line = lines::place(e.key);
        let label = standards_list::name_of(e);
        let f = Found { line, key: Some(e.key), ..Found::on(line.map_or(Section::Standard, |l| l.section), &label) };
        line.and_then(only_default).is_none().then(|| (f, format!("{label} {}", e.key)))
    });
    // Wire types are found too, and open in their own tab.
    let wire = ecad_model::StyleCatalogue::Wire;
    let wires =
        ecad_drawing_style::REGISTRY.catalogue(wire).map(|c| Found { table: Some(wire), ..Found::on(Section::Wires, crate::text::label(c.plural)) });
    let rows = own_rows().into_iter().chain(wires).map(|f| {
        let words = f.label.clone();
        (f, words)
    });
    let (first, rest): (Vec<Found>, Vec<Found>) = rows
        .chain(LINES.iter().map(of_line))
        .chain(defaults)
        .chain(table_rows())
        .filter(|(f, words)| has(&format!("{words} {}", f.section.label())))
        .map(|(f, _)| f)
        .partition(|f| has(&f.label));
    found.extend(first);
    found.extend(rest);
    found
}

impl App {
    /// Open what was found where it is set: a table unfolded, a line in view, a default ready to type in.
    pub fn open_found(&mut self, found: Found) {
        match found {
            Found { row: Some(Row::Key(id)), .. } => {
                self.open_settings(Section::Keys);
                self.settings.key_row = Some(id);
            }
            Found { row: Some(row), .. } => {
                self.open_settings(Section::Checks);
                self.settings.checks.go_to(row);
            }
            Found { table: Some(table), .. } => self.open_catalogue(table),
            Found { key: Some(key), .. } => self.open_setting(key),
            Found { line: Some(line), .. } => self.open_line(line, None),
            Found { section, .. } => self.open_settings(section),
        }
    }
}

/// The search box in `rect`. Enter takes the first result.
pub(crate) fn entry(t: &mut App, ui: &mut egui::Ui, rect: Rect) -> Option<Found> {
    let r = crate::settings::in_rect(ui, rect, "ecad.settings.search", |ui| {
        TextEntry::new(&mut t.settings.search, tr!("settings.search.name")).author_id(BOX).placeholder(tr!("settings.search.name")).show(ui)
    });
    if r.changed() {
        ecad_widgets::paging::set_page(ui.ctx(), egui::Id::unique(FOUND), 0);
    }
    let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    enter.then(|| find(&t.settings.search).into_iter().next()).flatten()
}

/// The results in `rect`, each a button with its words over its page's; the one clicked.
pub(crate) fn results(t: &App, ui: &mut egui::Ui, rect: Rect) -> Option<Found> {
    let s = ecad_widgets::SHELL;
    let found = find(&t.settings.search);
    let mut chosen = None;
    crate::settings::in_rect(ui, rect, "ecad.settings.found", |ui| {
        if found.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(space::L);
                ecad_widgets::prim::body(ui, tr!("settings.search.nothing"), true);
            });
            return;
        }
        ecad_widgets::paging::list(ui, egui::Id::unique(FOUND), found.len(), ROW_H, None, |ui, i| {
            let Some(f) = found.get(i) else { return };
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::click());
            let page = f.section.label();
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}, {page}", f.label)));
            ecad_widgets::prim::author_id(&resp, &format!("{RESULT}.{i}"));
            if resp.hovered() || resp.has_focus() {
                ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
            }
            let room = r.width() - 2.0 * space::L;
            let line = |text: &str, style: ui_type::TypeStyle, ink, y: f32| {
                let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), bar::font(ui, style), ecad_widgets::color(ink));
                job.wrap = egui::text::TextWrapping::truncate_at_width(room);
                let g = ui.painter().layout_job(job);
                ui.painter().galley(pos2(r.left() + space::L, y - g.size().y / 2.0), g, ecad_widgets::color(ink));
            };
            line(&f.label, ui_type::BODY, s.text, r.top() + ROW_H * 0.32);
            line(page, ui_type::SMALL, s.text_3, r.top() + ROW_H * 0.72);
            if resp.on_hover_text(&f.label).clicked() {
                chosen = Some(f.clone());
            }
        });
    });
    chosen
}

/// The room the search box takes in the list.
pub(crate) const HEIGHT: f32 = size::CONTROL;
