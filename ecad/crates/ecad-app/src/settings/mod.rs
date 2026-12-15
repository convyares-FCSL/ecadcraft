//! Settings, a place you visit: opened from the
//! project name menu, which shows as active while Settings is open, between the same top and
//! bottom bars as every other screen. A list on the left, the section's title and body on the
//! right. Esc or Back to Draw returns to where you were: the workspace, page and selection are
//! never touched while it is open; choosing a workspace in the top bar closes it too.
//!
//! The list: Back to Draw (Esc); for this project Project info, Standards, Pages and
//! sheets, Checks ([`checks`]: required fields and the names fields are shown by), Agent access; for this computer Appearance and Shortcuts. Sections: [`project`] (Project info, and Pages and sheets with the text styles),
//! [`standards`] (every default with its origin and chain), [`agent`] (the
//! Agent access), [`display`] (Appearance, with the developer switch from [`developer`]) and
//! [`later`] (Shortcuts: every key, changeable).

pub mod agent;
pub mod checks;
pub mod designations;
pub(crate) mod developer;
pub(crate) mod display;
pub(crate) mod later;
pub mod pages;
pub mod potentials;
pub(crate) mod project;
pub mod rev_scheme;
pub mod sheets;
pub(crate) mod sheets_window;
pub mod standards;
pub(crate) mod standards_list;
pub mod style_catalogues;
pub(crate) mod text_styles;

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::shell::app::App;
use crate::shell::{Workspace, bar};

/// The back arrow, the key cap beside it, and the scope pill's width.
const BACK_ARROW: f32 = 14.0;
const KEYCAP: egui::Vec2 = egui::vec2(28.0, 18.0);
const SCOPE_PILL_W: f32 = 118.0;

/// Accessible labels.
pub const TITLE: &str = "SETTINGS";
/// Back to Draw (Esc): closes Settings.
pub const CLOSE: &str = "Close Settings";
/// The standard, as shown everywhere until named standards.
pub const STANDARD: &str = "IEC (built in)";
/// The list's width at 1920 × 1080.
pub(crate) const LIST_W: f32 = 232.0;
/// The title row's height.
pub(crate) const HEAD_H: f32 = 64.0;

/// A section of Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Standards,
    /// Project info.
    Project,
    /// Pages and sheets: the sheet, references, tags, revisions, numbering and wires.
    Pages,
    /// Pages and sheets on its Text styles tab.
    TextStyles,
    /// Checks: required fields and the names fields are shown by.
    Checks,
    AgentAccess,
    /// Appearance.
    Display,
    /// Appearance, at its developer switch.
    Developer,
    Shortcuts,
}

impl Section {
    /// The list, in display order: for this project, then for this computer.
    pub const ALL: [Section; 7] =
        [Section::Project, Section::Standards, Section::Pages, Section::Checks, Section::AgentAccess, Section::Display, Section::Shortcuts];
    /// How many of [`Section::ALL`] are for this project.
    pub const PROJECT_COUNT: usize = 5;

    /// The list item this section is shown under.
    pub fn item(self) -> Section {
        match self {
            Section::TextStyles => Section::Pages,
            Section::Developer => Section::Display,
            s => s,
        }
    }

    /// The words in the list and the title.
    pub fn label(self) -> &'static str {
        match self {
            Section::Standards => tr!("settings.standards"),
            Section::Project => tr!("settings.project_info"),
            Section::Pages | Section::TextStyles => tr!("settings.pages_and_sheets"),
            Section::Checks => tr!("cables.list.checks"),
            Section::AgentAccess => tr!("developer.agent_access"),
            Section::Display | Section::Developer => tr!("settings.display.appearance"),
            Section::Shortcuts => tr!("settings.shortcuts"),
        }
    }

    /// The line beside the title: what the section is for.
    pub fn about(self) -> &'static str {
        match self {
            Section::Standards => tr!("settings.every_default_has_one_entry_here"),
            Section::Project => tr!("settings.what_the_project_is_and_who"),
            Section::Pages => crate::text::label(pages::ABOUT),
            Section::TextStyles => tr!("settings.the_sheet_and_its_grid_references"),
            Section::Checks => tr!("settings.checks.about"),
            Section::AgentAccess => tr!("settings.whether_an_agent_may_read_this"),
            Section::Display | Section::Developer => tr!("settings.how_ecadcraft_looks_on_this_computer"),
            Section::Shortcuts => tr!("settings.the_keys_on_this_computer"),
        }
    }

    /// The list item's stable id (its author id).
    pub fn name(self) -> &'static str {
        match self {
            Section::Standards => "settings.standards",
            Section::Project => "settings.project",
            Section::Pages => "settings.pages",
            Section::TextStyles => "settings.text_styles",
            Section::Checks => "settings.checks",
            Section::AgentAccess => "settings.agent_access",
            Section::Display => "settings.display",
            Section::Developer => "settings.developer",
            Section::Shortcuts => "settings.shortcuts",
        }
    }
}

/// Settings' state, kept while it is closed (the section, the Standards screen's views) and the
/// inspector's rows ([`crate::inspector`]).
#[derive(Debug, Default)]
pub struct Settings {
    pub section: Section,
    /// Settings has been open this run, so `section` is the section used last.
    pub opened: bool,
    pub standards: standards::StandardsView,
    /// Pages and sheets' page type table.
    pub pages: pages::PagesView,
    /// The right panel's Page tab on a generated page.
    pub page_tab: crate::inspector::page::PageTab,
    /// The right panel on a panel layout page.
    pub panel_tab: crate::inspector::panel_page::PanelTab,
    /// The right panel's parts for a drawing from 3D.
    pub underlay_tab: crate::inspector::underlay_page::UnderlayTab,
    pub inspector: crate::inspector::Inspector,
    /// The workspace Settings was opened over: choosing another in the top bar closes it.
    pub over: Option<Workspace>,
    /// A list of Project info's Functions and locations to open its new row on, once: + Page ▸ Panel layout ▸
    /// **New location…** opens Settings with the location row ready to type in.
    pub adding: Option<ecad_electrical::locations::designations::Aspect>,
    /// Wiring ▸ Potentials' table.
    pub potentials: potentials::Potentials,
    /// Checks' field table.
    pub checks: checks::ChecksView,
}

impl App {
    /// Open Settings at `section`.
    pub fn open_settings(&mut self, section: Section) {
        self.settings.section = section;
        self.settings.opened = true;
        self.settings.over = Some(self.shell.state.workspace);
        self.shell.settings_open = true;
    }

    /// Open Settings from the title bar or Home: with a project open, at Project info or at the section used last, as
    /// the person chose in Appearance (`ui.settingsopens`); with none, at Appearance.
    pub fn open_settings_where_chosen(&mut self) {
        let section = match (self.project_open(), self.shell.state.settings_opens) {
            (false, _) => Section::Display,
            (true, crate::shell::state::SettingsOpens::LastUsed) if self.settings.opened => self.settings.section,
            (true, _) => Section::Project,
        };
        self.open_settings(section);
    }

    /// Open Settings ▸ Standards with the default `key` shown (an origin badge, the status bar).
    pub fn open_standards(&mut self, key: Option<&str>) {
        self.open_settings(Section::Standards);
        if let Some(k) = key {
            self.settings.standards.focus_key(k);
        }
    }

    /// Open Settings ▸ Standards at a style catalogue (a Checks row's Go to).
    pub fn open_standards_at(&mut self, catalogue: ecad_model::StyleCatalogue) {
        self.open_settings(Section::Standards);
        let v = &mut self.settings.standards;
        if let Some(i) = standards::CATALOGUES.iter().position(|(w, _, _)| *w == catalogue) {
            v.catalogue = i + 1;
            v.style_focus = None;
        }
    }

    /// Go to Wiring ▸ Potentials, where the potentials table is (leaving Settings).
    pub fn open_potentials(&mut self) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Wiring);
        self.shell.state.set_tab(crate::shell::Tab::Potentials);
    }

    /// Close Settings: back to where you were. An unsent Project or Text styles copy is dropped,
    /// as the popout's Cancel did.
    pub fn close_settings(&mut self) {
        self.shell.settings_open = false;
        self.settings.over = None;
        self.dialogs.project_props = None;
    }

    /// Back's words: `Back to Draw, page 2`, or the workspace Settings was opened over.
    pub fn settings_back_words(&self) -> String {
        let ws = self.settings.over.unwrap_or(Workspace::Draw);
        let page = self.panel.active.and_then(|a| self.panel.rows().iter().find(|r| r.id == a)).map(|r| r.number.clone());
        match (ws, page) {
            (Workspace::Draw, Some(n)) => tr!("settings.back_to_draw_page_n", n = n.to_string()),
            (w, _) => tr!("settings.back_to_w", w = w.label().to_string()),
        }
    }
}

/// Draw Settings when it is open: between the top and bottom bars, in the foreground, so the page
/// under it answers no hover ([`App::over_shown_page`]). Called before the shell's keys: Esc
/// closes it, and every other key is taken once Settings has drawn, so no key reaches the hidden
/// page.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.shell.settings_open {
        return;
    }
    // A workspace chosen in the top bar (last frame) leaves Settings.
    if t.settings.over.is_some_and(|w| w != t.shell.state.workspace) {
        t.close_settings();
        return;
    }
    let ctx = ui.ctx().clone();
    if !later::capturing(&ctx) && crate::shell::keys::take_escape(&ctx) {
        t.close_settings();
        return;
    }
    // A floating panel over the workspace, the same size and frame as Home: the two screens that are
    // not a workspace look alike.
    let window = ctx.content_rect();
    let under = match t.shell.slots {
        Some(s) => Rect::from_min_max(pos2(window.left(), s.title_bar.bottom()), window.max),
        None => window,
    };
    let (part, most) = (crate::shell::home::PART, crate::shell::home::PANEL);
    let rect = Rect::from_center_size(under.center(), vec2(most.x.min(under.width() * part.x), most.y.min(under.height() * part.y)));
    let s = ecad_widgets::SHELL;
    let mut close = false;
    let back = t.settings_back_words();
    egui::Area::new(egui::Id::unique("ecad.settings")).fade_in(false).order(egui::Order::Foreground).fixed_pos(under.min).show(&ctx, |ui| {
        ui.set_min_size(under.size());
        ui.set_max_size(under.size());
        ui.painter().rect_filled(under, 0.0, ecad_widgets::color(ecad_widgets::dialog::SCRIM));
        // Swallow clicks and hovers on the ground: nothing under the overlay answers.
        let _ = ui.interact(under, egui::Id::unique("ecad.settings.ground"), egui::Sense::click_and_drag());
        let round = ecad_widgets::style::corner(ecad_widgets::tokens::radius::CARD);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, round));
        ui.painter().rect(
            rect,
            round,
            ecad_widgets::color(s.bg),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
            egui::StrokeKind::Inside,
        );
        ui.interact(rect, egui::Id::unique("ecad.settings.panel"), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Dialog, true, crate::text::label(TITLE)));
        // Everything inside stays clear of the rounded frame.
        let rect = rect.shrink(ecad_widgets::tokens::line::HAIRLINE_PX + 1.0);
        ui.set_clip_rect(rect);
        let list = Rect::from_min_size(rect.min, vec2(LIST_W, rect.height()));
        ui.painter().rect_filled(list, 0.0, ecad_widgets::color(s.panel));
        ui.painter().vline(
            list.right() - 0.5,
            list.y_range(),
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
        let (chosen, back_clicked) = list_ui(t, ui, list, &back);
        close |= back_clicked;
        if let Some(sec) = chosen {
            if sec.item() != t.settings.section.item() {
                t.dialogs.project_props = None;
            }
            t.settings.section = sec;
        }
        // The title and what the section is for, over a hairline.
        let head = Rect::from_min_max(pos2(list.right(), rect.top()), pos2(rect.right(), rect.top() + HEAD_H));
        let sec = t.settings.section;
        let x = head.left() + space::XL + space::S;
        let y = head.center().y;
        let g = ui.painter().layout_no_wrap(
            sec.label().to_string(),
            ecad_widgets::style::ui_font(ecad_widgets::tokens::ui_type::OBJECT.size),
            ecad_widgets::color(s.text),
        );
        let w = g.size().x;
        let h = g.size().y;
        ui.painter().galley(pos2(x, y - h / 2.0), g, ecad_widgets::color(s.text));
        ui.interact(Rect::from_min_size(pos2(x, y - h / 2.0), vec2(w, h)), egui::Id::unique("ecad.settings.title"), egui::Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, sec.label()));
        let about = Rect::from_min_max(pos2(x + w + space::L, head.top()), pos2(head.right() - space::XL, head.bottom()));
        // On two lines at most where a longer language does not fit one, the second ending in an ellipsis.
        let ink = ecad_widgets::color(s.text_2);
        let mut job = egui::text::LayoutJob::single_section(
            sec.about().to_string(),
            egui::text::TextFormat { font_id: bar::font(ui, ui_type::BODY), color: ink, ..Default::default() },
        );
        job.wrap = egui::text::TextWrapping { max_width: about.width(), max_rows: 2, break_anywhere: false, overflow_character: Some('\u{2026}') };
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(pos2(about.left(), y + 2.0 - galley.size().y / 2.0), galley, ink);
        ui.painter().hline(
            head.x_range(),
            head.bottom() - 0.5,
            egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        );
        // Standards lays out its own columns edge to edge; the others sit in a padded body.
        let body = if sec == Section::Standards {
            Rect::from_min_max(pos2(head.left(), head.bottom()), rect.max)
        } else {
            let pad = space::XL + space::S;
            Rect::from_min_max(pos2(head.left() + pad, head.bottom() + space::XL), pos2(rect.right() - pad, rect.bottom() - space::L))
        };
        // Standards, Project and Pages lay out to the body's height and scroll their own parts;
        // every other section scrolls as a whole, so its foot is reachable in a short window.
        let section = |t: &mut App, ui: &mut egui::Ui| match sec {
            Section::Standards => standards::show(t, ui),
            Section::Project => project::show(t, ui),
            Section::Pages | Section::TextStyles => project::pages(t, ui),
            Section::Checks => checks::show(t, ui),
            Section::AgentAccess => agent::show(t, ui),
            Section::Display | Section::Developer => display::show(t, ui),
            Section::Shortcuts => later::shortcuts(ui),
        };
        in_rect(ui, body, "ecad.settings.body", |ui| {
            if matches!(sec, Section::Standards | Section::Project | Section::Pages | Section::Checks) {
                section(t, ui);
            } else {
                egui::ScrollArea::vertical().id_salt(("ecad.settings.scroll", sec.name())).auto_shrink([false, false]).show(ui, |ui| section(t, ui));
            }
        });
    });
    // Settings' own fields and buttons have read this frame's keys. Take them now, so that the
    // shell's keys (Del, the tool letters, Ctrl+1–4…) and CADCraft, which run after this, never
    // act on the page hidden under Settings.
    ctx.input_mut(|i| {
        i.events
            .retain(|e| !matches!(e, egui::Event::Key { .. } | egui::Event::Text(_) | egui::Event::Copy | egui::Event::Cut | egui::Event::Paste(_)))
    });
    if close {
        t.close_settings();
    }
}

/// The list: Back to Draw, then the sections in their two groups. Returns the section chosen and
/// whether Back was clicked.
fn list_ui(t: &App, ui: &mut egui::Ui, list: Rect, back: &str) -> (Option<Section>, bool) {
    let s = ecad_widgets::SHELL;
    let row_h = 28.0;
    let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line));
    // Back to Draw (Esc). Its words wrap in the room left of the key cap, and the row grows for them.
    let text_x = list.left() + space::L + 20.0;
    let room = (list.right() - space::L - KEYCAP.x - space::S - text_x).max(0.0);
    let words = ui.painter().layout(back.to_string(), bar::font(ui, ui_type::BODY), ecad_widgets::color(s.text), room);
    let back_h = (words.size().y + space::S).max(ecad_widgets::tokens::size::ROW_GROUP);
    let back_r = Rect::from_min_size(list.min + vec2(0.0, space::S), vec2(list.width(), back_h));
    let br = ui.interact(back_r, egui::Id::unique("ecad.settings.back"), egui::Sense::click());
    br.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CLOSE)));
    if br.hovered() {
        ui.painter().rect_filled(back_r.shrink2(vec2(space::XS, 0.0)), ecad_widgets::style::corner(4.0), ecad_widgets::color(s.hover));
    }
    let y = back_r.center().y;
    ecad_widgets::icons::paint(
        ui.painter(),
        Rect::from_center_size(pos2(list.left() + space::L + ecad_widgets::tokens::space::S, y), egui::Vec2::splat(BACK_ARROW)),
        Icon::ChevronLeft,
        ecad_widgets::color(s.text),
    );
    ui.painter().galley(pos2(text_x, y - words.size().y / 2.0), words, ecad_widgets::color(s.text));
    let cap = Rect::from_min_size(pos2(list.right() - space::L - KEYCAP.x, y - KEYCAP.y / 2.0), KEYCAP);
    ui.painter().rect_stroke(
        cap,
        ecad_widgets::style::corner(3.0),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        cap.center(),
        egui::Align2::CENTER_CENTER,
        tr!("commands.actions.esc"),
        bar::font(ui, ui_type::CAPTION),
        ecad_widgets::color(s.text_2),
    );
    let mut yy = back_r.bottom() + space::S;
    ui.painter().hline(list.x_range(), yy - 0.5, line);
    yy += space::M;
    let mut chosen = None;
    let current = t.settings.section.item();
    for (i, sec) in Section::ALL.iter().enumerate() {
        if i == 0 || i == Section::PROJECT_COUNT {
            if i > 0 {
                yy += space::L;
            }
            let group = if i == 0 { tr!("settings.settings_this_project") } else { tr!("settings.settings_this_computer") };
            bar::text_at(ui, list.left() + space::L, yy + 8.0, group, ui_type::CAPTION, ecad_widgets::color(s.text_3));
            yy += 24.0;
        }
        let r = Rect::from_min_size(pos2(list.left(), yy), vec2(list.width() - 1.0, row_h));
        let on = current == *sec;
        let resp = ui.interact(r, egui::Id::unique(("ecad.settings.item", sec.name())), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, sec.label()));
        ecad_widgets::prim::author_id(&resp, sec.name());
        if on {
            ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.accent_soft));
        } else if resp.hovered() {
            ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
        }
        bar::text_at(ui, list.left() + space::L, r.center().y, sec.label(), ui_type::BODY, ecad_widgets::color(if on { s.text } else { s.text_2 }));
        // Pages and sheets counts its page types.
        let count = match *sec {
            Section::Standards => Some(ecad_drawing_style::REGISTRY.entries().count()),
            Section::Pages => t.settings.pages.snapshot.as_ref().map(|s| s.rows.len()),
            Section::Checks => t.settings.checks.snapshot.as_ref().map(|s| s.rows.iter().filter(|r| r.row.required).count()),
            _ => None,
        };
        if let Some(n) = count {
            ui.painter().text(
                pos2(r.right() - space::L, r.center().y),
                egui::Align2::RIGHT_CENTER,
                n.to_string(),
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(s.text_3),
            );
        }
        if resp.clicked() {
            chosen = Some(*sec);
        }
        yy += row_h;
    }
    (chosen, br.clicked())
}

/// A child `Ui` filling `rect`.
pub(crate) fn in_rect<R>(ui: &mut egui::Ui, rect: Rect, id: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.scope_builder(egui::UiBuilder::new().id_salt(id).max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)), |ui| {
        ui.set_clip_rect(rect);
        add(ui)
    })
    .inner
}

/// A folding card's chevron.
const FOLD_CHEVRON: f32 = 12.0;

/// A card that starts folded: its title row alone, with `note` at its right, until it is clicked open. For a
/// block that is placed and not built yet, so it takes a row and not a third of the screen.
pub(crate) fn folding_card(ui: &mut egui::Ui, title: &str, note: &str, add: impl FnOnce(&mut egui::Ui)) {
    let s = ecad_widgets::SHELL;
    let id = egui::Id::unique(("ecad.settings.fold", title));
    let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)))
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ecad_widgets::tokens::size::PANEL_HEADER), egui::Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
            if resp.clicked() {
                open = !open;
            }
            let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
            ecad_widgets::icons::paint(
                ui.painter(),
                Rect::from_center_size(pos2(row.left() + space::L + FOLD_CHEVRON / 2.0, row.center().y), egui::Vec2::splat(FOLD_CHEVRON)),
                icon,
                ecad_widgets::color(s.text_2),
            );
            bar::text_at(ui, row.left() + space::L + 20.0, row.center().y, title, ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text));
            ui.painter().text(
                pos2(row.right() - space::L, row.center().y),
                egui::Align2::RIGHT_CENTER,
                note,
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(s.text_3),
            );
            if open {
                egui::Frame::new().inner_margin(egui::Margin { left: space::L as i8, right: space::L as i8, top: 0, bottom: space::L as i8 }).show(
                    ui,
                    |ui| {
                        ui.set_width(ui.available_width());
                        add(ui);
                    },
                );
            }
        });
    ui.data_mut(|d| d.insert_temp(id, open));
}

/// A card: a panel-coloured box with its title over a hairline and the contents
/// under it. `right` draws at the title row's right end.
pub(crate) fn card<R>(ui: &mut egui::Ui, title: &str, right: impl FnOnce(&mut egui::Ui), add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let s = ecad_widgets::SHELL;
    egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)))
        .corner_radius(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let top = ui.cursor().min.y;
            ui.allocate_ui_with_layout(
                vec2(ui.available_width(), ecad_widgets::tokens::size::PANEL_HEADER),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.add_space(space::L);
                    ui.label(egui::RichText::new(title).strong().color(ecad_widgets::color(s.text)));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add_space(space::L);
                        right(ui);
                    });
                },
            );
            ui.painter().hline(
                ui.max_rect().x_range(),
                top + 40.0,
                egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
            );
            ui.add_space(space::M);
            egui::Frame::new()
                .inner_margin(egui::Margin { left: space::L as i8, right: space::L as i8, top: 0, bottom: space::L as i8 })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    add(ui)
                })
                .inner
        })
        .inner
}

/// One labelled row in a card: the label at the left in grey, then the contents.
pub(crate) fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let s = ecad_widgets::SHELL;
    ui.horizontal(|ui| {
        // A longer label (another language) wraps onto more lines in its column, and the row grows to hold them.
        let room = SCOPE_PILL_W - space::S;
        let g = ui.painter().layout(label.to_string(), bar::font(ui, ui_type::SMALL), ecad_widgets::color(s.text_2), room);
        let (r, _) = ui.allocate_exact_size(vec2(SCOPE_PILL_W, g.size().y.max(ecad_widgets::tokens::size::CONTROL)), egui::Sense::hover());
        ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, ecad_widgets::color(s.text_2));
        add(ui)
    })
    .inner
}

/// A row whose value does not exist yet: a dashed box with its words in grey.
pub(crate) fn later_row(ui: &mut egui::Ui, label: &str, words: &str) {
    row(ui, label, |ui| later_box(ui, words, 28.0));
}

/// A dashed box with grey words: something that comes later.
pub(crate) fn later_box(ui: &mut egui::Ui, words: &str, h: f32) {
    let s = ecad_widgets::SHELL;
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), egui::Sense::hover());
    dashed_rect(ui.painter(), r.shrink(0.5), ecad_widgets::color(s.line_strong));
    ui.painter().text(
        pos2(r.left() + space::M, r.center().y),
        egui::Align2::LEFT_CENTER,
        words,
        bar::font(ui, ui_type::BODY),
        ecad_widgets::color(s.text_3),
    );
    resp.on_hover_text(tr!("inspector.device.not_available_yet"));
}

/// A dashed rectangle outline.
pub(crate) fn dashed_rect(p: &egui::Painter, r: Rect, c: egui::Color32) {
    let st = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    p.extend(egui::Shape::dashed_line(&pts, st, 4.0, 3.0));
}
