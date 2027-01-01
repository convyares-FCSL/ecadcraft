//! The title bar (34 px, the same on every screen), drawn by ECAD as the suite's apps draw theirs.
//!
//! - Left: the ECAD mark, Home (it shows [`crate::shell::home`]), the File menu, Save, Undo and Redo.
//! - Then the project and the page shown, `project › page`.
//! - Right: who has control while an agent works ([`crate::agent::control_bar`]), the agent icon (it opens and closes the Agent panel), the light and dark switch, Settings,
//!   Help (its menu: Help, Keyboard shortcuts, What's new, About ECAD, Report a problem, Discord, the version), and the window's minimize, maximize and close when ECAD draws the window frame
//!   ([`crate::shell::Shell::window_buttons`]).
//!
//! The free area of the bar moves the window, and a double click on it maximizes or restores it.
//! Search commands (Ctrl+Space) is centred on the window; the
//! Checks counter and the revision are in the bottom bar ([`crate::shell::status_bar`]).

use ecad_text_macros::tr;
use ecad_widgets::tokens::{Icon, line, size, space, ui_type};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::pages::project_panel::Action;
use crate::shell::app::App;
use crate::shell::{ReleaseTab, Workspace, bar, web};

/// Accessible labels.
/// The File menu's accessible name (its button shows "File").
pub const FILE_MENU: &str = "File menu";
const FILE: &str = "File";
/// The gear's name.
pub const PREFERENCES: &str = "Settings";
pub const HOME: &str = "Home";
/// The bottom bar's checks counter (opens the Checks screen, Release ▸ Checks).
pub const CHECKS_PILL: &str = "Checks pill";
/// The bottom bar's revision (opens History).
pub(crate) const REVISION_PILL: &str = "Revision pill";
/// The agent icon's id in egui (its name is the state's words, which change).
pub const AGENT_ICON: &str = "ecad.bar.agent";
pub const HELP: &str = "Help";
pub const MINIMIZE: &str = "Minimize";
pub const MAXIMIZE: &str = "Maximize";
pub const RESTORE: &str = "Restore";
pub const CLOSE_WINDOW: &str = "Close window";
/// The File menu's entries.
pub const NEW: &str = "New project";
pub const OPEN: &str = "Open project…";
pub const SAVE_AS: &str = "Save As…";
pub const CLOSE: &str = "Close project";

/// The ECAD mark's square and the icon buttons.
const MARK: f32 = 20.0;
const BUTTON: f32 = 28.0;
/// The window buttons: wider than tall, as the desktop's own.
const CAPTION_W: f32 = 46.0;
/// The room the search field takes in the title bar.
const SEARCH_ROOM: f32 = 320.0;

/// What the Help menu opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HelpPick {
    /// The user guides, read on Home.
    Guides,
    /// Settings ▸ Keys.
    Shortcuts,
    /// Home ▸ What's new.
    WhatsNew,
    /// Home ▸ About ECAD.
    About,
    /// The Report a problem window.
    Report,
    /// The Discord server, in the browser.
    Discord,
}

/// The Undo or the Redo button: its tip names what it would undo or redo, and where. Whether it was clicked.
fn step_button(t: &App, ui: &mut egui::Ui, rect: Rect, undo: bool, enabled: bool) -> bool {
    let (icon, name) = if undo { (Icon::Undo, tr!("shell.title_bar.undo_ctrl_z")) } else { (Icon::Redo, tr!("shell.title_bar.redo_ctrl_y")) };
    // A draft in the Library has steps of its own, in a project that is read only too.
    let of_draft = crate::shell::keys::steps_a_draft(t);
    let enabled = enabled || of_draft;
    let what = if of_draft { None } else { t.shell.undoing.next_words(undo) };
    let button = bar::icon_button(ui, rect, icon, name, size::ICON, enabled);
    if let Some(what) = &what {
        ui.ctx().accesskit_node_builder(button.id, |n| n.set_description(what.clone()));
    }
    button.on_hover_text(what.map_or_else(|| name.to_string(), |what| format!("{name}\n{what}"))).clicked()
}

/// Draw the title bar in `rect`.
pub fn show(t: &mut App, ui: &mut egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    crate::shell::fill(ui, rect, s.panel);
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    // The free area first, so the buttons drawn over it take their own clicks.
    // While a dialog is open they lie over it: a dialog stops the program's work, not its window.
    let mut over = ui.ctx().memory(|m| m.top_modal_layer()).is_some().then(|| {
        ui.new_child(
            egui::UiBuilder::new().layer_id(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("ecad.title_bar.over"))).max_rect(rect),
        )
    });
    if t.shell.window_buttons {
        let drag = over.as_mut().unwrap_or(ui).interact(rect, egui::Id::unique("ecad.title_bar.drag"), egui::Sense::click_and_drag());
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

    // The mark: the app's icon and its name.
    let mut x = rect.left() + space::M;
    let mark = Rect::from_min_size(pos2(x, y - MARK / 2.0), vec2(MARK, MARK));
    crate::shell::brand::mark(ui, mark);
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
    let mut release = false;
    let mut print = false;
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
        item(ui, crate::text::label(SAVE_AS), open, Action::SaveAs);
        // A project with no file yet has nothing to start another one from.
        let has_file = open && t.status().is_some_and(|s| s.file.path.is_some());
        item(ui, tr!("shell.home.use_as_template"), has_file, Action::UseAsTemplate);
        item(ui, crate::text::label(CLOSE), open, Action::CloseProject);
        ui.separator();
        if ui.add_enabled(open, egui::Button::new(tr!("publish.print"))).clicked() {
            print = true;
            ui.close();
        }
        if ui.add_enabled(open, egui::Button::new(Workspace::Release.label())).clicked() {
            release = true;
            ui.close();
        }
        if ui.button(crate::text::label(crate::shell::SETTINGS)).clicked() {
            settings = true;
            ui.close();
        }
    });
    x = file.right() + space::XS;

    // Undo, Redo.
    let undo = square(x, BUTTON);
    let undo_clicked = step_button(t, ui, undo, true, writable);
    let redo = square(undo.right() + space::XXS, BUTTON);
    let redo_clicked = step_button(t, ui, redo, false, writable);
    t.shell.undoing.passive[0] = Some(undo.union(redo));
    x = redo.right() + space::M;
    bar::vline(ui, x, rect.top(), rect.bottom());
    x += space::L;

    // Right, from the window's edge: the window buttons, Help (its menu: the guides, the keys, what's new,
    // About, Report a problem, Discord, the version), Settings, the agent icon.
    let mut right = rect.right();
    if t.shell.window_buttons {
        right = window_buttons(over.as_mut().unwrap_or(ui), rect);
    }
    right -= space::M;
    let help = square(right - BUTTON, BUTTON);
    let help_menu = bar::icon_button(ui, help, Icon::Help, crate::text::label(HELP), size::ICON, true).on_hover_text(tr!("shell.title_bar.help_f1"));
    let mut help_pick = None;
    egui::Popup::menu(&help_menu).show(|ui| {
        let mut item = |ui: &mut egui::Ui, label: &str, pick: HelpPick| {
            if ui.button(label).clicked() {
                help_pick = Some(pick);
                ui.close();
            }
        };
        item(ui, tr!("shell.title_bar.help_f1"), HelpPick::Guides);
        item(ui, tr!("shell.title_bar.keyboard_shortcuts"), HelpPick::Shortcuts);
        item(ui, tr!("shell.home.whats_new"), HelpPick::WhatsNew);
        ui.separator();
        item(ui, tr!("shell.home.about"), HelpPick::About);
        item(ui, tr!("shell.report.menu"), HelpPick::Report);
        let chat = ui.button(crate::text::label(web::DISCORD_NAME));
        ecad_widgets::prim::author_id(&chat, "ecad.help.discord");
        let at = Rect::from_center_size(
            pos2(chat.rect.right() - ui.spacing().button_padding.x - size::ICON / 2.0, chat.rect.center().y),
            vec2(size::ICON, size::ICON),
        );
        ecad_widgets::icons::paint(ui.painter(), at, Icon::Chat, ecad_widgets::color(ecad_widgets::SHELL.text_2));
        if chat.on_hover_text(web::DISCORD).clicked() {
            help_pick = Some(HelpPick::Discord);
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
    // The light/dark button: shows what it turns to, the default light theme or the default dark one.
    let theme_rect = square(gear.left() - space::XXS - BUTTON, BUTTON);
    let to_dark = t.shell.state.turns_to_dark(t.computer_dark);
    let to = crate::shell::theme::name(t.shell.state.default_theme(to_dark)).to_string();
    // A click on Auto leaves it, so the tip says so.
    let theme_words = match t.shell.state.theme {
        crate::shell::theme::Choice::Auto => tr!("shell.title_bar.to_theme_from_auto", theme = to),
        crate::shell::theme::Choice::One(_) => tr!("shell.title_bar.to_theme", theme = to),
    };
    let theme_icon = if to_dark { Icon::Moon } else { Icon::Sun };
    if bar::icon_button(ui, theme_rect, theme_icon, &theme_words, size::ICON, true).on_hover_text(&theme_words).clicked() {
        t.switch_light_dark();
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

    // Who has control of the project, left of the agent icon.
    let control_left = crate::agent::control_bar::show(t, ui, x + SEARCH_ROOM + space::S, agent_rect.left() - space::S, rect);

    // Search commands (Ctrl+Space), centred on the window, kept between the left buttons and the agent icon.
    let search_left = (rect.center().x - SEARCH_ROOM / 2.0).clamp(x, (control_left - space::S - SEARCH_ROOM).max(x));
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
        t.press_step(true);
    }
    if redo_clicked {
        t.press_step(false);
    }
    if let Some(open) = set_home {
        t.set_home(open);
    }
    if ask_new {
        t.ask_new_project();
    }
    match help_pick {
        Some(HelpPick::Guides) => t.open_help(),
        Some(HelpPick::Shortcuts) => t.open_settings(crate::settings::Section::Keys),
        Some(HelpPick::WhatsNew) => t.open_home_at(crate::shell::home::View::WhatsNew),
        Some(HelpPick::About) => t.open_home_at(crate::shell::home::View::About),
        Some(HelpPick::Report) => t.open_report_problem(),
        Some(HelpPick::Discord) => web::open(ui.ctx(), web::DISCORD),
        None => {}
    }
    if print {
        t.set_home(false);
        t.release_view(ReleaseTab::Publish);
    }
    if release {
        t.open_revisions_tab();
    }
    if settings {
        t.open_settings_where_left();
    }
    if agent {
        t.set_agent_panel(!panel_open);
    }
    for a in actions {
        t.panel_action(a);
    }
}

/// The version and the commit it is built at (`0.2.6 (1a2b3c4d5)`), or the version alone when the build does not know its
/// commit: what the program answers `--version` with, and a reported problem names.
pub const VERSION: &str = env!("ECAD_VERSION");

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
}
