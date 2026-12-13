//! The title bar (34 px, the same on every screen), drawn by ECAD as the suite's apps draw theirs.
//!
//! - Left: the ECAD mark, Home (it shows [`crate::shell::home`]), the File menu, Save, Undo and Redo.
//! - Then the project and the page shown, `project › page`.
//! - Right: the agent icon (it opens and closes the Agent panel), Settings, Help, Report a bug, the
//!   version, and the window's minimize, maximize and close when ECAD draws the window frame
//!   ([`crate::shell::Shell::window_buttons`]).
//!
//! The free area of the bar moves the window, and a double click on it maximizes or restores it.
//! Search commands (Ctrl+K) is centred on the window; the
//! Checks counter and the revision are in the bottom bar ([`crate::shell::status_bar`]).

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::pages::project_panel::Action;
use crate::shell::app::App;
use crate::shell::{Workspace, bar};

/// Accessible labels.
/// The File menu's accessible name (its button shows "File").
pub const FILE_MENU: &str = "File menu";
const FILE: &str = "File";
/// The gear's name.
pub const PREFERENCES: &str = "Settings";
pub const HOME: &str = "Home";
/// The bottom bar's checks counter (opens the Checks screen, Publish ▸ Checks).
pub const CHECKS_PILL: &str = "Checks pill";
/// The bottom bar's revision (opens History).
pub(crate) const REVISION_PILL: &str = "Revision pill";
/// The agent icon's id in egui (its name is the state's words, which change).
pub const AGENT_ICON: &str = "ecad.bar.agent";
pub const HELP: &str = "Help";
pub const REPORT_BUG: &str = "Report a bug";
pub const MINIMIZE: &str = "Minimize";
pub const MAXIMIZE: &str = "Maximize";
pub const RESTORE: &str = "Restore";
pub const CLOSE_WINDOW: &str = "Close window";
/// The File menu's entries.
pub const NEW: &str = "New project";
pub const OPEN: &str = "Open project…";
pub const SAVE: &str = "Save";
pub const SAVE_AS: &str = "Save As…";
pub const CLOSE: &str = "Close project";

/// Why an item that is drawn in its place but not built is greyed.
pub const NOT_IN_RELEASE: &str = "Not in this release";

/// The ECAD mark's square and the icon buttons.
const MARK: f32 = 20.0;
const BUTTON: f32 = 28.0;
/// The window buttons: wider than tall, as the desktop's own.
const CAPTION_W: f32 = 46.0;
/// The room the search field takes in the title bar.
const SEARCH_ROOM: f32 = 320.0;
/// The Report a bug chip's height.
const CHIP_H: f32 = 24.0;

/// Draw the title bar in `rect`.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    crate::shell::fill(ui, rect, s.panel);
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    // The free area first, so the buttons drawn over it take their own clicks.
    if t.shell.window_buttons {
        let drag = ui.interact(rect, egui::Id::unique("ecad.title_bar.drag"), egui::Sense::click_and_drag());
        if drag.double_clicked() {
            let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
        } else if drag.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
        }
    }
    let header = t.header();
    let open = header.name.is_some();
    let writable = open && !header.read_only;
    let y = rect.center().y;
    let square = |x: f32, w: f32| Rect::from_min_size(pos2(x, y - BUTTON / 2.0), vec2(w, BUTTON));
    let mut actions = Vec::new();
    let mut settings = false;

    // The mark: a lettered square and the app's name.
    let mut x = rect.left() + space::M;
    let mark = Rect::from_min_size(pos2(x, y - MARK / 2.0), vec2(MARK, MARK));
    ui.painter().rect_filled(mark, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(s.accent));
    ui.painter().text(mark.center(), egui::Align2::CENTER_CENTER, "E", bar::font(ui, ui_type::CAPTION), ecad_widgets::color(s.on_accent));
    x = bar::text_at(ui, mark.right() + space::S, y, "ECAD", ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text)) + space::M;

    // Home shows the start page over the project, and goes back to the project.
    let home_shown = t.home_shown();
    let home = square(x, BUTTON);
    let mut set_home = None;
    if bar::icon_button(ui, home, Icon::Home, crate::text::label(HOME), size::ICON, open).on_hover_text(tr!("shell.title_bar.home_f12")).clicked() {
        set_home = Some(!home_shown);
    }
    x = home.right() + space::XS;

    // File and its menu.
    let file_text = crate::text::label(FILE);
    let file = square(x, bar::text_width(ui, file_text, ui_type::BODY) + 2.0 * space::S);
    let menu = bar::hit(ui, file, crate::text::label(FILE_MENU), false, false, true);
    ui.painter().text(file.center(), egui::Align2::CENTER_CENTER, file_text, bar::font(ui, ui_type::BODY), bar::ink(false, false, true));
    let mut ask_new = false;
    let mut publish = false;
    egui::Popup::menu(&menu).show(|ui| {
        if ui.button(crate::text::label(NEW)).clicked() {
            ask_new = true;
            ui.close();
        }
        let mut item = |ui: &mut egui::Ui, label: &str, enabled: bool, a: Action| {
            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                actions.push(a);
                ui.close();
            }
        };
        item(ui, crate::text::label(OPEN), true, Action::OpenProject);
        item(ui, crate::text::label(SAVE), open, Action::Save);
        item(ui, crate::text::label(SAVE_AS), open, Action::SaveAs);
        item(ui, crate::text::label(CLOSE), open, Action::CloseProject);
        ui.separator();
        if ui.add_enabled(open, egui::Button::new(Workspace::Publish.label())).clicked() {
            publish = true;
            ui.close();
        }
        if ui.button(crate::text::label(crate::shell::SETTINGS)).clicked() {
            settings = true;
            ui.close();
        }
    });
    x = file.right() + space::XS;

    // Save, Undo, Redo.
    let save = square(x, BUTTON);
    if bar::icon_button(ui, save, Icon::Save, tr!("shell.title_bar.save_ctrl_s"), size::ICON, open)
        .on_hover_text(tr!("shell.title_bar.save_ctrl_s"))
        .clicked()
    {
        actions.push(Action::Save);
    }
    let undo = square(save.right() + space::XXS, BUTTON);
    let undo_clicked = bar::icon_button(ui, undo, Icon::Undo, tr!("shell.title_bar.undo_ctrl_z"), size::ICON, writable)
        .on_hover_text(tr!("shell.title_bar.undo_ctrl_z"))
        .clicked();
    let redo = square(undo.right() + space::XXS, BUTTON);
    let redo_clicked = bar::icon_button(ui, redo, Icon::Redo, tr!("shell.title_bar.redo_ctrl_y"), size::ICON, writable)
        .on_hover_text(tr!("shell.title_bar.redo_ctrl_y"))
        .clicked();
    x = redo.right() + space::M;
    bar::vline(ui, x, rect.top(), rect.bottom());
    x += space::L;

    // Right, from the window's edge: the window buttons, Report a bug, Help (its menu says the version),
    // Settings, the agent icon.
    let mut right = rect.right();
    if t.shell.window_buttons {
        right = window_buttons(ui, rect);
    }
    right -= space::M;
    let bug_text = crate::text::label(REPORT_BUG);
    let bug_w = bar::text_width(ui, bug_text, ui_type::SMALL) + size::ICON + 3.0 * space::S;
    let bug = Rect::from_min_size(pos2(right - bug_w, y - CHIP_H / 2.0), vec2(bug_w, CHIP_H));
    report_bug(ui, bug, bug_text);
    right = bug.left() - space::S;
    let help = square(right - BUTTON, BUTTON);
    let help_menu = bar::icon_button(ui, help, Icon::Help, crate::text::label(HELP), size::ICON, true).on_hover_text(tr!("shell.title_bar.help_f1"));
    let mut help_clicked = false;
    egui::Popup::menu(&help_menu).show(|ui| {
        if ui.button(tr!("shell.title_bar.help_f1")).clicked() {
            help_clicked = true;
            ui.close();
        }
        ui.separator();
        // The build this is, read only.
        ui.label(quiet_line(ui, &build_line()));
    });
    let gear = square(help.left() - space::XXS - BUTTON, BUTTON);
    if bar::icon_button(ui, gear, Icon::Gear, crate::text::label(PREFERENCES), size::ICON, true)
        .on_hover_text(crate::text::label(PREFERENCES))
        .clicked()
    {
        settings = true;
    }
    // The light/dark switch: shows the theme it turns to (Settings ▸ Appearance chooses it too).
    let theme_rect = square(gear.left() - space::XXS - BUTTON, BUTTON);
    let dark = t.shell.state.theme == crate::shell::state::Theme::Dark;
    let (theme_icon, theme_words) = if dark { (Icon::Sun, tr!("shell.title_bar.to_light")) } else { (Icon::Moon, tr!("shell.title_bar.to_dark")) };
    if bar::icon_button(ui, theme_rect, theme_icon, theme_words, size::ICON, true).on_hover_text(theme_words).clicked() {
        t.shell.state.theme = if dark { crate::shell::state::Theme::Light } else { crate::shell::state::Theme::Dark };
    }
    let agent_rect = square(theme_rect.left() - space::XXS - BUTTON, BUTTON);
    // The agent icon: a button named by the state's words, in the state's colour with its status
    // mark; it opens and closes the Agent panel, and is lit (`expanded`) while the panel is open.
    let state = t.agent.state();
    let words = state.words();
    let panel_open = t.agent_panel_open();
    let r = bar::hit_with(ui, agent_rect, egui::Id::unique(AGENT_ICON), &words, panel_open, false, true).on_hover_text(format!("{words} (F10)"));
    ui.ctx().accesskit_node_builder(r.id, |n| {
        n.set_role(egui::accesskit::Role::Button);
        n.set_expanded(panel_open);
    });
    let icon_rect = Rect::from_center_size(agent_rect.center(), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), icon_rect, Icon::Agent, ecad_widgets::color(state.color()));
    crate::agent::controls::paint_mark(ui, icon_rect, &state, t.agent_mark_phase(ui.ctx()));
    let agent = r.clicked();
    if !panel_open {
        ecad_widgets::live::region(ui, crate::agent::controls::LIVE);
    }

    // Search commands (Ctrl+K), centred on the window, kept between the left buttons and the agent icon.
    let search_left = (rect.center().x - SEARCH_ROOM / 2.0).clamp(x, (agent_rect.left() - space::S - SEARCH_ROOM).max(x));
    let search_row = Rect::from_min_max(pos2(search_left, rect.top()), pos2(search_left + SEARCH_ROOM, rect.bottom()));
    crate::shell::ribbon::search(t, ui, search_row, search_left);
    // The project and the page shown, between the left buttons and the search.
    let room = (search_left - space::L - x).max(0.0);
    let name = header.name.clone().unwrap_or_else(|| tr!("shell.status_bar.no_project").into());
    // A report of several sheets is named by the sheet shown.
    let sheets = t.panel.sheets();
    let page = t.panel.active.filter(|_| open).and_then(|a| t.panel.rows().iter().find(|r| r.id == a)).map(|r| {
        let number = if sheets.page == Some(r.id) { sheets.numbers.get(sheets.shown).unwrap_or(&r.number) } else { &r.number };
        format!("{number} {}", r.title)
    });
    project_and_page(ui, x, y, room, &name, page.as_deref());

    if undo_clicked {
        t.run_title_bar_command("edit.undo");
    }
    if redo_clicked {
        t.run_title_bar_command("edit.redo");
    }
    if let Some(open) = set_home {
        t.set_home(open);
    }
    if ask_new {
        t.ask_new_project();
    }
    if help_clicked {
        t.open_help();
    }
    if publish {
        t.set_home(false);
        t.set_workspace(Workspace::Publish);
    }
    if settings {
        t.open_settings_where_chosen();
    }
    if agent {
        t.set_agent_panel(!panel_open);
    }
    for a in actions {
        t.panel_action(a);
    }
}

/// The version and the commit it is built at (`v0.2.6 · build 1a2b3c4d5`), or the version alone when the build
/// does not know its commit.
pub fn build_line() -> String {
    let version = tr!("shell.title_bar.version", version = env!("CARGO_PKG_VERSION").to_string());
    match env!("ECAD_BUILD") {
        "" => version.to_string(),
        commit => tr!("shell.title_bar.version_build", version = version.to_string(), commit = commit.to_string()).to_string(),
    }
}

/// A quiet small line for a menu (the build's version under Help).
fn quiet_line(ui: &egui::Ui, text: &str) -> egui::RichText {
    egui::RichText::new(text).font(bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ecad_widgets::SHELL.text_3))
}

/// The hover of a control drawn in place but not built: "Not in this release" and why.
pub(crate) fn not_in_release(why: &str) -> String {
    format!("{}: {why}", crate::text::label(NOT_IN_RELEASE))
}

/// `project › page`, the project in bold, cut to `room` with an ellipsis (the page goes first).
fn project_and_page(ui: &egui::Ui, x: f32, y: f32, room: f32, project: &str, page: Option<&str>) {
    let s = ecad_widgets::SHELL;
    let mut job = egui::text::LayoutJob::default();
    let bold = egui::TextFormat::simple(bar::font(ui, ui_type::BODY_EMPHASIS), ecad_widgets::color(s.text));
    let plain = egui::TextFormat::simple(bar::font(ui, ui_type::BODY), ecad_widgets::color(s.text_2));
    job.append(project, 0.0, bold);
    if let Some(p) = page {
        job.append(" › ", 0.0, plain);
        job.append(p, 0.0, egui::TextFormat::simple(bar::font(ui, ui_type::BODY_EMPHASIS), ecad_widgets::color(s.text)));
    }
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    let galley = ui.painter().layout_job(job);
    let at = pos2(x, y - galley.size().y / 2.0);
    ui.painter().galley(at, galley, ecad_widgets::color(s.text));
}

/// The Report a bug chip: drawn in its place, greyed, with its reason.
fn report_bug(ui: &mut egui::Ui, rect: Rect, text: &str) {
    let s = ecad_widgets::SHELL;
    let r = ui.interact(rect, egui::Id::unique("ecad.title_bar.report_bug"), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, false, text));
    r.on_hover_text(not_in_release(tr!("shell.title_bar.report_bug_why")));
    ui.painter().rect(
        rect,
        ecad_widgets::style::corner(radius::BUTTON),
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)),
        egui::StrokeKind::Inside,
    );
    let icon = Rect::from_center_size(pos2(rect.left() + space::S + size::ICON / 2.0, rect.center().y), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), icon, Icon::Bug, ecad_widgets::color(s.text_3));
    bar::text_at(ui, icon.right() + space::S, rect.center().y, text, ui_type::SMALL, ecad_widgets::color(s.text_3));
}

/// Minimize, maximize (or restore) and close at the bar's right end; returns their left edge.
fn window_buttons(ui: &mut egui::Ui, rect: Rect) -> f32 {
    let s = ecad_widgets::SHELL;
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let (max_icon, max_label) = if maximized { (Icon::Restore, crate::text::label(RESTORE)) } else { (Icon::Maximize, crate::text::label(MAXIMIZE)) };
    let mut x = rect.right();
    let buttons =
        [(Icon::Close, crate::text::label(CLOSE_WINDOW), true), (max_icon, max_label, false), (Icon::Minimize, crate::text::label(MINIMIZE), false)];
    for (icon, label, close) in buttons {
        let r = Rect::from_min_max(pos2(x - CAPTION_W, rect.top()), pos2(x, rect.bottom()));
        x = r.left();
        let resp = ui.interact(r, egui::Id::unique(("ecad.title_bar.window", label)), egui::Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let hot = resp.hovered();
        if hot {
            ui.painter().rect_filled(r, 0.0, ecad_widgets::color(if close { s.error } else { s.hover }));
        }
        let ink = if hot && close { s.on_accent } else { s.text_2 };
        ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(space::L, space::L)), icon, ecad_widgets::color(ink));
        if resp.on_hover_text(label).clicked() {
            let cmd = match icon {
                Icon::Close => egui::ViewportCommand::Close,
                Icon::Minimize => egui::ViewportCommand::Minimized(true),
                _ => egui::ViewportCommand::Maximized(!maximized),
            };
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
    x
}

impl App {
    /// The Checks count and how many are errors, from the kept Checks (the inspector's copy).
    pub fn checks_count(&self) -> (usize, usize) {
        (self.panel.checks.rows().len(), self.panel.checks.counts().0)
    }

    /// Run a title bar button's command (Undo, Redo) as its key does.
    fn run_title_bar_command(&mut self, id: &str) {
        if let Some(a) = crate::commands::actions::find(id) {
            self.cad.start(a.command);
            self.after_logic();
        }
    }
}
