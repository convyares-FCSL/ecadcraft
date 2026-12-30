//! The search in Settings' list: a word finds the pages, the project's own rows, the tables of Standards and every default,
//! whichever part of the list is open. A default opens on its topic page with its value ready to type in, or in Standards where no topic has it.

use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::{Section, standards, standards_list, topic};
use crate::shell::app::App;
use crate::shell::bar;

/// The search box's stable id, and a result's, followed by its place in the list.
pub const BOX: &str = "settings.search";
pub const RESULT: &str = "settings.search.result";
/// The list of what the search found.
const FOUND: &str = "settings.search.found";

/// A result's height: what it is over where it is.
const ROW_H: f32 = 42.0;

/// What a search found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    /// The setting's words, or the page's.
    pub label: &'static str,
    /// The page it is on.
    pub section: Section,
    /// The default it is, by its registry key.
    pub key: Option<&'static str>,
    /// The table of Standards it is.
    pub table: Option<ecad_model::StyleCatalogue>,
}

/// The rows of the pages that are no default, by their words.
fn own_rows() -> Vec<(&'static str, Section)> {
    let mut rows: Vec<(&'static str, Section)> =
        crate::settings::project::DETAILS.iter().map(|k| (crate::settings::project::detail_label(k), Section::Project)).collect();
    rows.extend([
        (tr!("title_blocks.canvas.logo"), Section::Project),
        (tr!("settings.project.function"), Section::Project),
        (tr!("settings.project.location"), Section::Project),
        (tr!("settings.project.other_properties"), Section::Project),
        (tr!("settings.everyday.paper"), Section::Sheet),
        (tr!("cables.list.size"), Section::Sheet),
        (tr!("reports.detail.columns"), Section::Sheet),
        (tr!("inspector.layout_tab.rows"), Section::Sheet),
        (tr!("settings.text_styles.font"), Section::TextStyles),
        (tr!("settings.sheets.page_step"), Section::Tags),
        (tr!("settings.sheets.digits"), Section::Tags),
        (tr!("settings.sheets.case"), Section::Tags),
        (tr!("settings.sheets.leading_on_tags"), Section::Tags),
        (tr!("settings.sheets.prefixes"), Section::Tags),
        (tr!("settings.sheets.type_letters"), Section::Tags),
        (tr!("settings.sheets.provisional_tags_until_finalise"), Section::Tags),
        (tr!("settings.sheets.references_caption"), Section::References),
        (tr!("settings.sheets.contact_tables"), Section::References),
        (tr!("settings.sheets.colours"), Section::Wires),
        (tr!("settings.sheets.label_height"), Section::Wires),
        (tr!("settings.sheets.labels"), Section::Wires),
        (tr!("settings.sheets.shortest_wire"), Section::Wires),
        (tr!("settings.sheets.wire_numbers"), Section::Wires),
        (tr!("heat.groups"), Section::Panel),
        (tr!("settings.sheets.pending_changes"), Section::Revisions),
        (tr!("settings.sheets.page_columns"), Section::Revisions),
        (tr!("settings.appearance.interface_language"), Section::Display),
        (tr!("settings.display.theme"), Section::Display),
        (tr!("settings.display.default_light"), Section::Display),
        (tr!("settings.display.default_dark"), Section::Display),
        (tr!("settings.appearance.join_in_line_distance"), Section::Display),
        (tr!("settings.appearance.ask_cable"), Section::Display),
        (tr!("settings.appearance.settings_opens"), Section::Display),
        (tr!("settings.appearance.long_lists"), Section::Display),
        (tr!("settings.appearance.auto_collapse"), Section::Display),
        (tr!("commands.tools.developer"), Section::Display),
        (tr!("shell.home.new_projects"), Section::Projects),
        (tr!("settings.projects.daily_copies"), Section::Projects),
        (tr!("settings.projects.days_kept"), Section::Projects),
    ]);
    // Each theme is found by its name.
    rows.extend(ecad_widgets::Theme::all().map(|theme| (crate::shell::theme::name(theme), Section::Display)));
    rows
}

/// What has every word of `query` in its words, its page's or its key: the pages, then the rows whose own words have them,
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
    let mut found: Vec<Found> = std::iter::once(Section::Everyday)
        .chain(Section::ALL)
        .filter(|s| has(s.label()) || has(s.about()))
        .map(|s| Found { label: s.label(), section: s, key: None, table: None })
        .collect();
    let defaults = standards_list::entries().map(|e| Found {
        label: crate::text::label(e.label),
        section: topic::topic_of(e).unwrap_or(Section::Standards),
        key: Some(e.key),
        table: None,
    });
    // Wire types are found too, and open in their own tab.
    let tables = standards::CATALOGUES.iter().map(|(w, ..)| *w).chain([ecad_model::StyleCatalogue::Wire]).filter_map(|w| {
        let c = ecad_drawing_style::REGISTRY.catalogue(w)?;
        Some(Found { label: crate::text::label(c.plural), section: Section::Standards, key: None, table: Some(w) })
    });
    let rows = own_rows().into_iter().map(|(label, section)| Found { label, section, key: None, table: None });
    let (first, rest): (Vec<Found>, Vec<Found>) = rows
        .chain(tables)
        .chain(defaults)
        .filter(|f| has(&format!("{} {} {}", f.label, f.section.label(), f.key.unwrap_or_default())))
        .partition(|f| has(f.label));
    found.extend(first);
    found.extend(rest);
    found
}

impl App {
    /// Open the page `found` is on, at its row where it is a default.
    pub fn open_found(&mut self, found: Found) {
        if let Some(table) = found.table {
            return self.open_standards_at(table);
        }
        match found.key {
            Some(key) if found.section == Section::Standards => self.open_standards(Some(key)),
            key => {
                self.open_settings(found.section);
                self.settings.topic.go = key;
            }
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
            line(f.label, ui_type::BODY, s.text, r.top() + ROW_H * 0.32);
            line(page, ui_type::SMALL, s.text_3, r.top() + ROW_H * 0.72);
            if resp.on_hover_text(f.label).clicked() {
                chosen = Some(*f);
            }
        });
    });
    chosen
}

/// The room the search box takes in the list.
pub(crate) const HEIGHT: f32 = size::CONTROL;
