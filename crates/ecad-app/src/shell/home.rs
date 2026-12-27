//! Home: the start page, shown while no project is open and from the title bar's Home button.
//!
//! It is one floating panel in the style of the workspaces: over the bare backdrop while no project
//! is open, dimmed over the workspace otherwise (the cross or Esc goes back).
//!
//! - Head: Home, and a search of the recent projects.
//! - Side list: **New project**, **Open project…**; the views **Recent**, **Templates**
//!   and **Samples**; at the foot the recovery line and the standard a new project starts on.
//! - Recent: **Pick up where you left** (the project picked in the table, else the open one, else
//!   the newest: its page picture, page count, file, checks and what to do next) over the table of
//!   recent project files. A click picks a row, a double click opens it.
//!
//! New project asks a name and a folder first ([`NewDraft`]). The recent list is app state
//! ([`crate::shell::state::Views::recent`]), never part of a project file.
//!
//! Excluded: templates and a recovery list (drawn greyed). Save, Save As, Close and
//! Settings are in the title bar's File menu.

use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

use crate::pages::preview::Preview;
use crate::pages::project_panel::Action;
use crate::shell::app::{AfterClose, App};
use crate::shell::state::Recent;
use crate::shell::{bar, title_bar};

/// The floating panel: the part of the room under the title bar it takes, its largest size, its
/// head and its side list.
pub(crate) const PART: egui::Vec2 = vec2(0.86, 0.88);
pub(crate) const PANEL: egui::Vec2 = vec2(1800.0, 1100.0);
const HEAD_H: f32 = 48.0;
const SIDE: f32 = 216.0;
const SEARCH_W: f32 = 260.0;
/// The picked project's page picture, and a button row.
const PICTURE: egui::Vec2 = vec2(420.0, 296.0);
const STEP_H: f32 = 34.0;
/// A sample card.
const SAMPLE: egui::Vec2 = vec2(290.0, 252.0);
/// The recent table's columns, as parts of its width: name, folder, changed, pages, checks.
const COLUMNS: [f32; 5] = [0.0, 0.27, 0.56, 0.72, 0.84];
/// How strongly the accent tints a picked row.
const TINT: f32 = 0.14;

/// Stable ids (author ids).
pub const SEARCH: &str = "ecad.home.search";
pub const NEW_NAME: &str = "ecad.home.new.name";
pub const NEW_FOLDER: &str = "ecad.home.new.folder";
/// New project's standard choice, and the project whose standard it copies.
pub const NEW_STANDARD: &str = "ecad.home.new.standard";
pub const NEW_STANDARD_FROM: &str = "ecad.home.new.standard_from";
/// A project file, as a path field holds it.
const PROJECT_FILE: crate::shell::pick::PathSpec = crate::shell::pick::ECAD_FILE;
/// The sample project's file name in the folder for new projects.
const DEMO_FILE: &str = "demo.ecad";

/// Home's state.
#[derive(Default)]
pub struct Home {
    /// Shown over an open project (it always shows while none is open).
    pub open: bool,
    /// The New project dialog, while open.
    pub new: Option<NewDraft>,
    /// The picture of the open project's page.
    picture: Option<(ecad_model::PageId, Preview)>,
    /// The file and whether it had everything, as last recorded in the recent list.
    seen: Option<(String, bool)>,
    /// Whether the sample project's file is there, looked up once per showing.
    pub(crate) sample: Option<bool>,
    /// The view the side list chose.
    pub view: View,
    /// What the project search holds.
    pub search: String,
    /// What the guide search (Help) holds: its own, so a guide search never hides projects.
    pub guides: String,
    /// The recent file picked in the table; `None` is the open project, else the newest.
    pub selected: Option<String>,
    /// The guide Help shows, by its place in [`crate::shell::help::GUIDES`].
    pub guide: usize,
    /// The check, or group of checks, picked in Help's list: the guide shown is the one it is in.
    pub topic: Option<crate::shell::help::Topic>,
    /// ECAD was updated and its What's new has not been read or closed: Home says so.
    pub updated: bool,
    /// Help was just opened, or a topic picked: the next frame brings it into view.
    pub(crate) go_to: bool,
}

/// What Home's body shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Recent,
    Samples,
    /// What changed in this release.
    WhatsNew,
    /// Help: the guides, read here.
    Learn,
    /// The version and where things are kept.
    About,
}

/// What New project asks before it creates.
#[derive(Debug, Clone, Default)]
pub struct NewDraft {
    pub name: String,
    /// Where its file is made; empty is the folder for new projects.
    pub folder: String,
    /// The folder for new projects, when it is not there: another is asked for.
    pub missing: Option<String>,
    /// The standard it starts on: the built-in IEC, or a copy of another project's.
    pub standard: StartStandard,
    /// The project file whose standard is copied (with [`StartStandard::FromProject`]).
    pub standard_from: String,
    focused: bool,
}

/// The standard a new project starts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartStandard {
    /// The built-in IEC standard.
    #[default]
    Iec,
    /// A copy of another project's standard (`standard {"from": …}` once the project is made).
    FromProject,
}

/// What a click on Home asks for.
enum Do {
    Back,
    AskNew,
    /// The banner after an update was read or closed.
    NewsSeen,
    /// Create the project New project asked for.
    Create(NewDraft),
    CancelNew,
    Open,
    OpenFile(String),
    View(View),
    Select(String),
    Settings,
    /// Report a problem.
    Report,
    CarryOn,
    FixChecks,
    LayOut,
    Issue,
}

/// What the pick-up card shows.
struct PickUp {
    name: String,
    /// `41 pages · changed 30-Nov-2026`.
    facts: String,
    place: String,
    /// Errors and warnings, when known.
    checks: Option<(usize, usize)>,
    /// The page Carry on goes to, when a project is open.
    page: Option<String>,
    /// Its file, when it has one.
    path: Option<String>,
    open: bool,
}

impl App {
    /// Whether Home is shown.
    pub fn home_shown(&self) -> bool {
        self.shell.home.open || !self.project_open()
    }

    /// Show Home over the project at `view` (the Help menu's What's new and About ECAD).
    pub fn open_home_at(&mut self, view: View) {
        self.shell.home.view = view;
        self.shell.home.open = true;
    }

    /// Show Home over the open project, or go back to the project.
    pub fn set_home(&mut self, open: bool) {
        self.shell.home.open = open;
    }

    /// Open the New project dialog (Home, and File ▸ New project).
    /// New project's **Create**: the project the dialog asks for is made (the open one closed first).
    pub fn create_new_project(&mut self) {
        if let Some(d) = self.shell.home.new.clone() {
            self.home_do(Do::Create(d));
        }
    }

    pub fn ask_new_project(&mut self) {
        let missing = self.missing_projects_folder();
        self.shell.home.new = Some(NewDraft {
            name: crate::text::label(crate::shell::app::PROJECT_NAME).to_string(),
            folder: if missing.is_some() { String::new() } else { self.in_default_folder("") },
            missing,
            standard: StartStandard::Iec,
            standard_from: String::new(),
            focused: false,
        });
    }

    /// Keep the recent list: the project's file goes first when it is opened, saved under
    /// another name, or written.
    pub(crate) fn track_recent(&mut self) {
        let Some((st, path)) = self.status().and_then(|st| st.file.path.clone().map(|p| (st, p))) else {
            self.shell.home.seen = None;
            return;
        };
        let key = (path.clone(), st.unsaved == 0);
        if self.shell.home.seen.as_ref() == Some(&key) {
            return;
        }
        let was = self.shell.home.seen.replace(key);
        let other_file = was.as_ref().is_none_or(|(p, _)| *p != path);
        let saved = st.unsaved == 0 && was.is_some();
        if !(other_file || saved) {
            return;
        }
        let (all, errors) = self.checks_count();
        self.shell.views.note_recent(Recent {
            name: st.name,
            path,
            changed_ms: (crate::shell::host::host().now_ms)(),
            pages: st.pages,
            checks: saved.then_some((errors, all.saturating_sub(errors))),
        });
    }

    /// Open the project file `path` in place of the open one, which is closed first as **Close** does.
    pub(crate) fn open_in_place(&mut self, path: String) {
        self.shell.home.open = false;
        self.shell.home.selected = None;
        self.files.pending_open = Some(path);
        self.close_then(AfterClose::Open);
    }

    fn home_do(&mut self, d: Do) {
        match d {
            Do::Back => self.shell.home.open = false,
            Do::AskNew => self.ask_new_project(),
            Do::CancelNew => self.shell.home.new = None,
            Do::Create(d) => {
                let standard = (d.standard == StartStandard::FromProject).then(|| d.standard_from.trim().to_string()).filter(|s| !s.is_empty());
                self.shell.home.new = None;
                self.shell.home.open = false;
                self.files.pending_new = Some((d.name.trim().to_string(), d.folder.trim().to_string(), standard));
                self.close_then(AfterClose::New);
            }
            Do::Open => {
                self.shell.home.open = false;
                self.panel_action(Action::OpenProject);
            }
            Do::OpenFile(path) => self.open_in_place(path),
            Do::View(v) => self.shell.home.view = v,
            Do::NewsSeen => {
                self.shell.home.updated = false;
                self.shell.state.news_seen = crate::shell::whats_new::release().to_string();
            }
            Do::Select(path) => self.shell.home.selected = Some(path),
            Do::Settings => self.open_settings_where_chosen(),
            Do::Report => self.open_report_problem(),
            Do::CarryOn => {
                self.shell.home.open = false;
                self.set_workspace(crate::shell::Workspace::Draw);
            }
            Do::FixChecks => {
                self.shell.home.open = false;
                self.show_checks();
            }
            Do::LayOut => {
                self.shell.home.open = false;
                self.set_workspace(crate::shell::Workspace::Panels);
            }
            Do::Issue => {
                self.shell.home.open = false;
                self.set_workspace(crate::shell::Workspace::Release);
                self.shell.state.set_tab(crate::shell::Tab::Revisions);
            }
        }
    }

    /// What the card shows: the recent file picked in the table, else the open project, else the
    /// newest recent file.
    fn pick_up(&mut self) -> Option<PickUp> {
        let pages = |n: usize| tr!("library.review.n_page", n = n as u64).to_string();
        let picked = self.shell.home.selected.clone();
        let st = self.status();
        let own = st.as_ref().and_then(|s| s.file.path.clone());
        if let Some(st) = st.filter(|_| picked.as_ref().is_none_or(|p| own.as_ref().is_some_and(|o| o.eq_ignore_ascii_case(p)))) {
            let (all, errors) = self.checks_count();
            let page = self.panel.active.and_then(|a| self.panel.rows().iter().find(|r| r.id == a)).map(|r| format!("{} {}", r.number, r.title));
            return Some(PickUp {
                name: st.name,
                facts: pages(st.pages),
                place: own.clone().unwrap_or_else(|| tr!("shell.home.no_file_yet").to_string()),
                checks: Some((errors, all.saturating_sub(errors))),
                page,
                path: own,
                open: true,
            });
        }
        let recent = &self.shell.views.recent;
        let r = picked.and_then(|p| recent.iter().find(|r| r.path.eq_ignore_ascii_case(&p))).or_else(|| recent.first())?;
        Some(PickUp {
            name: r.name.clone(),
            facts: format!("{} · {}", pages(r.pages), tr!("shell.home.changed_on", date = changed_words(r.changed_ms))),
            place: r.path.clone(),
            checks: r.checks,
            page: None,
            path: Some(r.path.clone()),
            open: false,
        })
    }

    /// Whether the sample project's file is in the folder for new projects.
    fn sample_there(&mut self) -> bool {
        if let Some(there) = self.shell.home.sample {
            return there;
        }
        let there = self.resolve(&self.in_default_folder("")).is_ok_and(|folder| (self.files.list_projects)(&folder).iter().any(|n| n == DEMO_FILE));
        self.shell.home.sample = Some(there);
        there
    }
}

/// A time as its date, `30-Nov-2026`.
fn changed_words(ms: u64) -> String {
    i64::try_from(ms).ok().and_then(chrono::DateTime::from_timestamp_millis).map(|t| t.format("%d-%b-%Y").to_string()).unwrap_or_default()
}

/// The folder of a file path, as typed.
fn folder_of(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or("", |i| &path[..i])
}

/// `1 error · 3 warnings`, or `no checks`.
fn checks_words(checks: Option<(usize, usize)>) -> String {
    match checks {
        None => "—".to_string(),
        Some((0, 0)) => tr!("shell.home.no_checks").to_string(),
        Some((e, w)) => [(e, tr!("cables.list.n_error", n = e as u64).to_string()), (w, tr!("shell.home.n_warning", n = w as u64).to_string())]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(_, t)| t)
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

/// Draw Home floating over `under` (everything below the title bar): dimmed over an open project,
/// on the bare backdrop when none is open.
pub(crate) fn show(t: &mut App, ctx: &egui::Context, under: Rect) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let over = t.project_open();
    let panel = Rect::from_center_size(under.center(), vec2(PANEL.x.min(under.width() * PART.x), PANEL.y.min(under.height() * PART.y)));
    let mut todo = Vec::new();
    egui::Area::new(egui::Id::unique("ecad.home")).fade_in(false).order(egui::Order::Middle).fixed_pos(under.min).show(ctx, |ui| {
        ui.set_min_size(under.size());
        ui.set_max_size(under.size());
        if over {
            ui.painter().rect_filled(under, 0.0, col(ecad_widgets::dialog::SCRIM));
        }
        // Nothing under Home answers a click or a hover.
        let _ = ui.interact(under, egui::Id::unique("ecad.home.ground"), Sense::click_and_drag());
        let round = ecad_widgets::style::corner(radius::CARD);
        ui.painter().add(ecad_widgets::style::shadow().as_shape(panel, round));
        ui.painter().rect(panel, round, col(s.panel), Stroke::new(line::HAIRLINE_PX, col(s.line)), StrokeKind::Inside);
        ui.interact(panel, egui::Id::unique("ecad.home.panel"), Sense::hover())
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Dialog, true, crate::text::label(title_bar::HOME)));
        let head = Rect::from_min_size(panel.min, vec2(panel.width(), HEAD_H));
        let side = Rect::from_min_max(pos2(panel.left(), head.bottom()), pos2(panel.left() + SIDE, panel.bottom()));
        let body = Rect::from_min_max(pos2(side.right(), head.bottom()), panel.max);
        let rule = Stroke::new(line::HAIRLINE_PX, col(s.line));
        ui.painter().hline(panel.x_range(), head.bottom(), rule);
        ui.painter().vline(side.right(), side.y_range(), rule);
        header(t, ui, head, over, &mut todo);
        side_list(t, ui, side, &mut todo);
        let inner = body.shrink2(vec2(space::XL, line::HAIRLINE_PX));
        let mut page =
            ui.new_child(egui::UiBuilder::new().id_salt("ecad.home.body").max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
        page.set_clip_rect(inner);
        // Help scrolls its list and its text each on its own; the other views scroll as a whole.
        if t.shell.home.view == View::Learn {
            crate::shell::help::view(t, &mut page);
        } else {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut page, |ui| match t.shell.home.view {
                View::Recent => recent_view(t, ui, &mut todo),
                View::Samples => samples_view(t, ui, &mut todo),
                View::WhatsNew => whats_new_view(ui),
                View::Learn => {}
                View::About => about_view(t, ui),
            });
        }
    });
    for d in todo {
        t.home_do(d);
    }
}

/// The panel's head: Home, the project search and the cross (over an open project).
fn header(t: &mut App, ui: &mut egui::Ui, rect: Rect, over: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let mark = Rect::from_center_size(pos2(rect.left() + space::XL + size::ICON / 2.0, rect.center().y), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), mark, Icon::Home, ecad_widgets::color(s.text_2));
    bar::text_at(ui, mark.right() + space::M, rect.center().y, crate::text::label(title_bar::HOME), ui_type::TITLE, ecad_widgets::color(s.text));
    let tools =
        Rect::from_min_max(pos2(rect.right() - SEARCH_W - size::CONTROL - 3.0 * space::L, rect.top()), pos2(rect.right() - space::L, rect.bottom()));
    let mut row =
        ui.new_child(egui::UiBuilder::new().id_salt("ecad.home.head").max_rect(tools).layout(egui::Layout::right_to_left(egui::Align::Center)));
    let back = tr!("shell.home.back_to_project");
    if over && row.add(prim::IconButton::new(Icon::Close, back)).on_hover_text(back).clicked() {
        todo.push(Do::Back);
    }
    // The one search box finds what the view lists: projects, or guides in Help. Each keeps its own text, so
    // what was typed for the guides never filters the projects.
    let learn = t.shell.home.view == View::Learn;
    let home = &mut t.shell.home;
    let (search, hint) = if learn { (&mut home.guides, tr!("shell.home.search_guides")) } else { (&mut home.search, tr!("shell.home.search")) };
    TextEntry::new(search, hint).author_id(SEARCH).placeholder(hint).width(SEARCH_W).show(&mut row);
}

/// A row of the side list: an icon, its name and, for a view of things, how many it holds.
fn nav_row(ui: &mut egui::Ui, rect: Rect, icon: Icon, text: &str, count: Option<usize>, on: bool, why: Option<&str>) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let enabled = why.is_none();
    let r = ui.interact(rect, egui::Id::unique(("ecad.home.nav", text)), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, on, count.map_or_else(|| text.to_string(), |n| format!("{text}, {n}"))));
    let round = ecad_widgets::style::corner(radius::BUTTON);
    if on {
        ui.painter().rect_filled(rect, round, col(s.active));
        ui.painter().vline(rect.left() + 1.0, rect.y_range(), Stroke::new(line::EMPHASIS_PX, col(s.accent)));
    } else if enabled && (r.hovered() || r.has_focus()) {
        ui.painter().rect_filled(rect, round, col(s.hover));
    }
    let ink = if !enabled {
        s.text_3
    } else if on {
        s.text
    } else {
        s.text_2
    };
    let mark = Rect::from_center_size(pos2(rect.left() + space::L + size::ICON / 2.0, rect.center().y), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), mark, icon, col(ink));
    bar::text_at(ui, mark.right() + space::M, rect.center().y, text, if on { ui_type::BODY_EMPHASIS } else { ui_type::BODY }, col(ink));
    if let Some(n) = count.map(|n| n.to_string()) {
        bar::text_at(ui, rect.right() - space::L - bar::text_width(ui, &n, ui_type::SMALL), rect.center().y, &n, ui_type::SMALL, col(s.text_3));
    }
    match why {
        Some(why) => {
            r.on_hover_text(title_bar::not_in_release(why));
            false
        }
        None => r.clicked(),
    }
}

/// The side list: what to start (New, Open), the views, and at its foot the recovery line
/// and the standard a new project starts on.
fn side_list(t: &mut App, ui: &mut egui::Ui, rect: Rect, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let mut y = rect.top() + space::L;
    let mut row = |h: f32, gap: f32| {
        let r = Rect::from_min_size(pos2(rect.left() + space::L, y), vec2(rect.width() - 2.0 * space::L, h));
        y = r.bottom() + gap;
        r
    };
    if next_step(ui, row(STEP_H, space::S), Icon::Plus, crate::text::label(title_bar::NEW), "", true, None) {
        todo.push(Do::AskNew);
    }
    if next_step(ui, row(STEP_H, space::L), Icon::Folder, crate::text::label(title_bar::OPEN), "", false, None) {
        todo.push(Do::Open);
    }
    let rule = row(0.0, space::L);
    ui.painter().hline(rule.x_range(), rule.top(), Stroke::new(line::HAIRLINE_PX, col(s.line)));
    let view = t.shell.home.view;
    let recent = t.shell.views.recent.len();
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::History, tr!("shell.home.recent_view"), Some(recent), view == View::Recent, None) {
        todo.push(Do::View(View::Recent));
    }
    nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Table, tr!("shell.home.templates"), Some(0), false, Some(tr!("shell.home.template_sub")));
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Pages, tr!("shell.home.samples_view"), Some(1), view == View::Samples, None) {
        todo.push(Do::View(View::Samples));
    }
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Cloud, tr!("shell.home.whats_new"), None, view == View::WhatsNew, None) {
        todo.push(Do::View(View::WhatsNew));
    }
    // The foot, and over it what is about ECAD itself.
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - ui_type::SMALL.line - 2.0 * space::M), rect.max);
    let step = size::ROW_GROUP + space::XXS;
    let mut y = foot.top() - space::M - 4.0 * step;
    ui.painter().hline(rect.left() + space::L..=rect.right() - space::L, y - space::M, Stroke::new(line::HAIRLINE_PX, col(s.line)));
    let mut low = || {
        let r = Rect::from_min_size(pos2(rect.left() + space::L, y), vec2(rect.width() - 2.0 * space::L, size::ROW_GROUP));
        y += step;
        r
    };
    if nav_row(ui, low(), Icon::Gear, crate::text::label(crate::shell::SETTINGS), None, false, None) {
        todo.push(Do::Settings);
    }
    if nav_row(ui, low(), Icon::Book, tr!("shell.top_bar.help"), None, view == View::Learn, None) {
        todo.push(Do::View(View::Learn));
    }
    if nav_row(ui, low(), Icon::Help, tr!("shell.home.about"), None, view == View::About, None) {
        todo.push(Do::View(View::About));
    }
    if nav_row(ui, low(), Icon::Bug, tr!("shell.report.menu"), None, false, None) {
        todo.push(Do::Report);
    }
    ui.painter().hline(foot.x_range(), foot.top(), Stroke::new(line::HAIRLINE_PX, col(s.line)));
    bar::text_at(
        ui,
        foot.left() + space::L,
        foot.top() + space::M + ui_type::SMALL.line / 2.0,
        tr!("shell.home.standard_iec"),
        ui_type::SMALL,
        col(s.text_3),
    );
}

/// A line of text in the content, read by screen readers.
fn words(ui: &mut egui::Ui, text: &str, style: ui_type::TypeStyle, ink: ecad_model::palette::Color) {
    ui.label(egui::RichText::new(text).font(bar::font(ui, style)).color(ecad_widgets::color(ink)));
}

/// The Recent view: the picked project's card, then the table of recent project files.
fn recent_view(t: &mut App, ui: &mut egui::Ui, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let w = ui.available_width();
    ui.spacing_mut().item_spacing.y = space::XS;
    ui.add_space(space::L);
    if t.shell.home.updated {
        updated_banner(ui, w, todo);
    }
    // A project being read on the background pool: its name, until it opens.
    if let Some(path) = t.files.opening.clone() {
        let name = std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let text = tr!("shell.home.opening_name", name = name).to_string();
        ui.horizontal(|ui| {
            ui.add(egui::Spinner::new().size(ui_type::BODY.line));
            words(ui, &text, ui_type::BODY_EMPHASIS, s.text);
        })
        .response
        .on_hover_text(&path)
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, &text));
        ecad_widgets::live::announce_new(ui.ctx(), "ecad.home.opening", &text);
        ui.add_space(space::L);
    }
    let picked = t.pick_up();
    if let Some(p) = &picked {
        words(ui, tr!("shell.home.pick_up"), ui_type::CAPTION, s.text_2);
        ui.add_space(space::XS);
        pick_up_card(t, ui, w, p, todo);
        ui.add_space(space::L);
    }
    ui.allocate_ui_with_layout(vec2(w, ui_type::SMALL.line), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        words(ui, tr!("shell.home.recent"), ui_type::CAPTION, s.text_2);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| words(ui, tr!("shell.home.recent_how"), ui_type::SMALL, s.text_3));
    });
    ui.add_space(space::XS);
    recent_table(t, ui, w, picked.as_ref().and_then(|p| p.path.as_deref()), todo);
    ui.add_space(space::XL);
}

/// After an update, until it is pressed: the release ECAD is now, the way to its changes and a cross.
fn updated_banner(ui: &mut egui::Ui, w: f32, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let text = tr!("shell.home.updated_to", release = crate::shell::whats_new::release().to_string());
    let (rect, _) = ui.allocate_exact_size(vec2(w, size::CONTROL + 2.0 * space::M), Sense::hover());
    ui.painter().rect(
        rect,
        ecad_widgets::style::corner(radius::TILE),
        col(s.accent_soft),
        Stroke::new(line::HAIRLINE_PX, col(s.accent)),
        StrokeKind::Inside,
    );
    let inner = rect.shrink2(vec2(space::L, 0.0));
    let mut row = ui.new_child(egui::UiBuilder::new().id_salt(UPDATED).max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
    words(&mut row, &text, ui_type::BODY_EMPHASIS, s.text);
    row.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let close = ui.add(prim::IconButton::new(Icon::Close, tr!("shell.home.close_updated")));
        prim::author_id(&close, UPDATED_CLOSE);
        if close.clicked() {
            todo.push(Do::NewsSeen);
        }
        let read = ui.add(prim::Button::new(tr!("shell.home.whats_new")).kind(prim::Kind::Primary));
        prim::author_id(&read, UPDATED_READ);
        if read.clicked() {
            todo.push(Do::NewsSeen);
            todo.push(Do::View(View::WhatsNew));
        }
    });
    ui.add_space(space::L);
}

/// The banner after an update, and the stable ids of its two buttons.
const UPDATED: &str = "ecad.home.updated";
pub const UPDATED_READ: &str = "ecad.home.updated.read";
pub const UPDATED_CLOSE: &str = "ecad.home.updated.close";

/// One change: a bullet and its sentence, wrapped.
fn change(ui: &mut egui::Ui, text: &str) {
    let s = ecad_widgets::SHELL;
    ui.horizontal_top(|ui| {
        words(ui, "\u{2022}", ui_type::BODY, s.text_3);
        ui.add(egui::Label::new(egui::RichText::new(text).font(bar::font(ui, ui_type::BODY)).color(ecad_widgets::color(s.text))).wrap());
    });
}

/// The What's new view: this release's changes, area by area.
fn whats_new_view(ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    ui.spacing_mut().item_spacing.y = space::XS;
    ui.add_space(space::L);
    words(ui, &tr!("shell.home.whats_new_in", release = crate::shell::whats_new::release().to_string()), ui_type::CAPTION, s.text_2);
    let areas = crate::shell::whats_new::areas();
    if areas.is_empty() {
        ui.add_space(space::XS);
        words(ui, tr!("shell.home.nothing_new_yet"), ui_type::BODY, s.text_2);
    }
    for a in areas {
        ui.add_space(space::L);
        if !a.name.is_empty() {
            words(ui, &a.name, ui_type::OBJECT, s.text);
        }
        for c in &a.changes {
            change(ui, c);
        }
    }
    ui.add_space(space::XL);
}

/// The Samples view: one card per sample project.
fn samples_view(t: &mut App, ui: &mut egui::Ui, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::L);
    words(ui, tr!("shell.home.samples"), ui_type::CAPTION, s.text_2);
    ui.add_space(space::XS);
    let there = t.sample_there();
    let file = t.in_default_folder(DEMO_FILE);
    let missing = tr!("shell.home.sample_missing", path = file.to_string()).to_string();
    if sample(ui, tr!("shell.home.sample_demo"), tr!("shell.home.sample_demo_sub"), (!there).then_some(missing.as_str())) {
        todo.push(Do::OpenFile(file));
    }
}

/// The About view: the version, the language shown and where projects are kept.
fn about_view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::L);
    words(ui, tr!("shell.home.about"), ui_type::CAPTION, s.text_2);
    ui.add_space(space::XS);
    words(ui, "ECAD", ui_type::OBJECT, s.text);
    words(ui, tr!("shell.home.about_what"), ui_type::BODY, s.text_2);
    ui.add_space(space::L);
    let language =
        crate::languages::Language::parse(crate::text::current()).and_then(crate::languages::Language::native_name).unwrap_or(crate::text::current());
    let folder = t.in_default_folder("");
    let version = crate::shell::title_bar::build_line();
    for (name, value) in [
        (tr!("publish.version"), version.as_str()),
        (tr!("settings.appearance.language"), language),
        (tr!("library.browser.standard"), tr!("shell.home.standard_iec")),
        (tr!("shell.home.projects_folder"), folder.as_str()),
    ] {
        control::row(ui, name, |ui| words(ui, value, ui_type::BODY, s.text));
    }
}

/// A card's frame: the sunk ground and a hairline (the accent when `picked`).
fn frame(ui: &egui::Ui, rect: Rect, picked: bool, hot: bool) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    ui.painter().rect(
        rect,
        ecad_widgets::style::corner(radius::TILE),
        col(if hot { s.hover } else { s.bg }),
        Stroke::new(line::HAIRLINE_PX, col(if picked { s.accent } else { s.line })),
        StrokeKind::Inside,
    );
}

/// A sheet with nothing to show of it: its frame and title block in outline.
fn placeholder(ui: &egui::Ui, rect: Rect) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let rule = Stroke::new(line::HAIRLINE_PX, col(s.line_strong));
    ui.painter().rect(rect, 0.0, col(s.panel), Stroke::new(line::HAIRLINE_PX, col(s.line)), StrokeKind::Inside);
    let sheet = rect.shrink(space::L);
    ui.painter().rect_stroke(sheet, 0.0, rule, StrokeKind::Inside);
    let block = Rect::from_min_max(pos2(sheet.right() - sheet.width() * 0.42, sheet.bottom() - sheet.height() * 0.2), sheet.max);
    ui.painter().rect_stroke(block, 0.0, rule, StrokeKind::Inside);
    ui.painter().hline(block.x_range(), block.center().y, rule);
    ui.painter().vline(block.left() + block.width() * 0.6, block.y_range(), rule);
    let mark =
        Rect::from_center_size(pos2(sheet.center().x, sheet.top() + (block.top() - sheet.top()) / 2.0), vec2(size::TOOL_ICON, size::TOOL_ICON));
    ecad_widgets::icons::paint(ui.painter(), mark, Icon::Pages, col(s.text_3));
}

fn pick_up_card(t: &mut App, ui: &mut egui::Ui, w: f32, p: &PickUp, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let pad = space::XL;
    let (card, _) = ui.allocate_exact_size(vec2(w, PICTURE.y + 2.0 * pad), Sense::hover());
    frame(ui, card, false, false);

    // The page picture: the page shown of the open project, else a sheet in outline.
    let picture = Rect::from_min_size(card.min + vec2(pad, pad), PICTURE);
    match (t.panel.active.filter(|_| p.open), t.project.clone()) {
        (Some(page), Some(project)) => {
            ui.painter().rect_filled(picture, 0.0, col(ecad_model::palette::sheet::PAPER.sheet));
            let mut kept = t.shell.home.picture.take().filter(|(shown, _)| *shown == page).unwrap_or_else(|| (page, Preview::new(page, None, None)));
            kept.1.update(&project, &mut t.cad.session);
            kept.1.paint_in(ui, picture.shrink(1.0));
            t.shell.home.picture = Some(kept);
            ui.painter().rect_stroke(picture, 0.0, Stroke::new(line::HAIRLINE_PX, col(s.line)), StrokeKind::Inside);
        }
        _ => placeholder(ui, picture),
    }

    // The project: name, facts, where it is, its checks.
    let x = picture.right() + pad;
    let room = (card.right() - pad - x).max(0.0);
    let mut y = picture.top() + ui_type::OBJECT.line / 2.0 - space::XS;
    let line_of = |ui: &egui::Ui, y: f32, text: &str, style, ink| {
        let g = ecad_widgets::table::cells::fitted(ui, text, style, col(ink), room);
        ui.painter().galley(pos2(x, y - g.size().y / 2.0), g, col(ink));
    };
    line_of(ui, y, &p.name, ui_type::OBJECT, s.text);
    y += ui_type::OBJECT.line - space::XXS;
    line_of(ui, y, &p.facts, ui_type::BODY, s.text_2);
    y += ui_type::BODY.line;
    line_of(ui, y, &p.place, ui_type::SMALL, s.text_3);
    y += ui_type::BODY.line / 2.0 + space::XS;
    let chips = Rect::from_min_size(pos2(x, y), vec2(room, size::CONTROL_SMALL));
    // A child that takes no room in the card's column.
    let mut chip_ui =
        ui.new_child(egui::UiBuilder::new().id_salt("ecad.home.chips").max_rect(chips).layout(egui::Layout::left_to_right(egui::Align::Center)));
    match p.checks {
        None => {}
        Some((0, 0)) => {
            prim::pill(&mut chip_ui, tr!("shell.home.no_checks"), Tone::Ok);
        }
        Some((e, w)) => {
            if e > 0 {
                prim::pill(&mut chip_ui, &tr!("cables.list.n_error", n = e as u64), Tone::Error);
            }
            if w > 0 {
                prim::pill(&mut chip_ui, &tr!("shell.home.n_warning", n = w as u64), Tone::Warning);
            }
        }
    }

    // What to do next, at the foot of the card.
    let gap = space::XS;
    let mut top = picture.bottom() - 4.0 * STEP_H - 3.0 * gap;
    let mut step = || {
        let r = Rect::from_min_size(pos2(x, top), vec2(room, STEP_H));
        top = r.bottom() + gap;
        r
    };
    let checks = checks_words(p.checks);
    if next_step(ui, step(), Icon::Pencil, tr!("shell.home.carry_on"), p.page.as_deref().unwrap_or_default(), true, None) {
        todo.push(match (&p.path, p.open) {
            (Some(path), false) => Do::OpenFile(path.clone()),
            _ => Do::CarryOn,
        });
    }
    let no_checks = (!p.open || p.checks.is_none_or(|c| c == (0, 0))).then_some(tr!("shell.home.why_fix"));
    if next_step(ui, step(), Icon::Checks, tr!("shell.home.fix_checks"), &checks, false, no_checks) {
        todo.push(Do::FixChecks);
    }
    let needs_open = (!p.open).then_some(tr!("shell.home.why_open"));
    if next_step(ui, step(), Icon::Cube, tr!("shell.home.lay_out"), "", false, needs_open) {
        todo.push(Do::LayOut);
    }
    if next_step(ui, step(), Icon::Share, tr!("shell.home.issue"), "", false, needs_open) {
        todo.push(Do::Issue);
    }
}

/// A button row: an icon, what it does and a fact at the right. `main` is the filled one; `why`
/// greys it and says why.
fn next_step(ui: &mut egui::Ui, rect: Rect, icon: Icon, text: &str, fact: &str, main: bool, why: Option<&str>) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let enabled = why.is_none();
    let r = ui.interact(rect, egui::Id::unique(("ecad.home.step", text)), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, if fact.is_empty() { text.to_string() } else { format!("{text}, {fact}") })
    });
    let hot = enabled && (r.hovered() || r.has_focus());
    let (ground, edge, ink, ink_2) = match (main && enabled, enabled) {
        (true, _) => (s.accent, s.accent, s.on_accent, s.on_accent),
        (false, true) => (if hot { s.hover } else { s.panel }, s.line, s.text, s.text_2),
        (false, false) => (s.panel, s.line, s.text_3, s.text_3),
    };
    let round = ecad_widgets::style::corner(radius::BUTTON);
    ui.painter().rect(rect, round, col(ground), Stroke::new(line::HAIRLINE_PX, col(edge)), StrokeKind::Inside);
    if r.has_focus() {
        ui.painter().rect_stroke(rect.expand(2.0), round, Stroke::new(line::EMPHASIS_PX, col(s.accent)), StrokeKind::Outside);
    }
    let mark = Rect::from_center_size(pos2(rect.left() + space::L + size::ICON / 2.0, rect.center().y), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), mark, icon, col(ink));
    bar::text_at(ui, mark.right() + space::M, rect.center().y, text, ui_type::BODY_EMPHASIS, col(ink));
    if !fact.is_empty() {
        let w = bar::text_width(ui, fact, ui_type::SMALL);
        bar::text_at(ui, rect.right() - space::L - w, rect.center().y, fact, ui_type::SMALL, col(ink_2));
    }
    match why {
        Some(why) => {
            r.on_hover_text(why);
            false
        }
        None => r.clicked(),
    }
}

/// The recent projects: a header and one row per file that matches the search. A click picks a
/// row (the card above shows it), a double click opens it.
fn recent_table(t: &mut App, ui: &mut egui::Ui, w: f32, picked: Option<&str>, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let at = |rect: Rect, i: usize| rect.left() + space::M + COLUMNS.get(i).copied().unwrap_or(0.0) * rect.width();
    let room = |rect: Rect, i: usize| COLUMNS.get(i + 1).map_or(rect.right(), |_| at(rect, i + 1)) - at(rect, i) - space::M;
    let cell = |ui: &egui::Ui, rect: Rect, i: usize, text: &str, style, ink| {
        let g = ecad_widgets::table::cells::fitted(ui, text, style, col(ink), room(rect, i));
        ui.painter().galley(pos2(at(rect, i), rect.center().y - g.size().y / 2.0), g, col(ink));
    };
    let (head, _) = ui.allocate_exact_size(vec2(w, size::ROW_LIST), Sense::hover());
    ui.painter().hline(head.x_range(), head.bottom(), Stroke::new(line::HAIRLINE_PX, col(s.line_strong)));
    let titles = [
        tr!("history.panel.name"),
        tr!("devices.renumber_dialog.folder"),
        tr!("shell.home.changed"),
        tr!("developer.debugger.pages"),
        tr!("cables.list.checks"),
    ];
    for (i, title) in titles.iter().enumerate() {
        cell(ui, head, i, title, ui_type::CAPTION, s.text_2);
    }
    let find = t.shell.home.search.trim().to_lowercase();
    let recent: Vec<Recent> = t
        .shell
        .views
        .recent
        .iter()
        .filter(|r| find.is_empty() || r.name.to_lowercase().contains(&find) || r.path.to_lowercase().contains(&find))
        .cloned()
        .collect();
    if recent.is_empty() {
        ui.add_space(space::S);
        words(ui, if find.is_empty() { tr!("shell.home.no_recent") } else { tr!("shell.home.no_match") }, ui_type::BODY, s.text_2);
        return;
    }
    // The open project's row counts its pages and checks now, not as they were last saved: the same counts as the
    // card above it.
    let open = t.status().and_then(|st| st.file.path.clone().map(|p| (p, st.pages)));
    let live_checks = open.is_some().then(|| {
        let (all, errors) = t.checks_count();
        (errors, all.saturating_sub(errors))
    });
    ui.spacing_mut().item_spacing.y = 0.0;
    for r in &recent {
        let this = open.as_ref().filter(|(p, _)| p.eq_ignore_ascii_case(&r.path));
        let page_count = this.map_or(r.pages, |(_, n)| *n);
        let row_checks = if this.is_some() { live_checks } else { r.checks };
        let (row, _) = ui.allocate_exact_size(vec2(w, size::ROW_TABLE), Sense::hover());
        let on = picked.is_some_and(|p| p.eq_ignore_ascii_case(&r.path));
        let folder = folder_of(&r.path);
        let (changed, pages, checks) =
            (changed_words(r.changed_ms), tr!("library.review.n_page", n = page_count as u64).to_string(), checks_words(row_checks));
        let resp = ui.interact(row, egui::Id::unique(("ecad.home.recent", r.path.as_str())), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, format!("{}, {folder}, {changed}, {pages}, {checks}", r.name)));
        if on {
            ui.painter().rect_filled(row, 0.0, col(s.accent).gamma_multiply(TINT));
            ui.painter().rect_stroke(row, 0.0, Stroke::new(line::HAIRLINE_PX, col(s.accent)), StrokeKind::Inside);
        } else if resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(row, 0.0, col(s.hover));
        }
        ui.painter().hline(row.x_range(), row.bottom(), Stroke::new(line::HAIRLINE_PX, col(s.line)));
        cell(ui, row, 0, &r.name, ui_type::BODY_EMPHASIS, s.text);
        cell(ui, row, 1, folder, ui_type::SMALL, s.text_2);
        cell(ui, row, 2, &changed, ui_type::BODY, s.text);
        cell(ui, row, 3, &pages, ui_type::BODY, s.text);
        cell(ui, row, 4, &checks, ui_type::BODY, s.text);
        let resp = resp.on_hover_text(&r.path);
        if resp.double_clicked() {
            todo.push(Do::OpenFile(r.path.clone()));
        } else if resp.clicked() {
            todo.push(Do::Select(r.path.clone()));
        }
    }
    ui.spacing_mut().item_spacing.y = space::XS;
}

/// A sample project's card: a sheet, its name and what it holds; `why` greys it and says why.
fn sample(ui: &mut egui::Ui, name: &str, sub: &str, why: Option<&str>) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let enabled = why.is_none();
    let (rect, _) = ui.allocate_exact_size(SAMPLE, Sense::hover());
    let r = ui.interact(rect, egui::Id::unique(("ecad.home.sample", name)), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{name}, {sub}")));
    frame(ui, rect, r.has_focus(), enabled && r.hovered());
    let sheet =
        Rect::from_min_max(rect.min + vec2(space::L, space::L), pos2(rect.right() - space::L, rect.bottom() - 2.0 * ui_type::BODY.line - space::XL));
    placeholder(ui, sheet);
    let ink = if enabled { s.text } else { s.text_3 };
    bar::text_at(ui, sheet.left(), sheet.bottom() + space::M + ui_type::BODY.line / 2.0, name, ui_type::BODY_EMPHASIS, col(ink));
    bar::text_at(
        ui,
        sheet.left(),
        sheet.bottom() + space::M + ui_type::BODY.line * 1.5,
        sub,
        ui_type::SMALL,
        col(if enabled { s.text_2 } else { s.text_3 }),
    );
    match why {
        Some(why) => {
            r.on_hover_text(why);
            false
        }
        None => r.clicked(),
    }
}

/// The New project dialog: name, folder, the standard and the language in use.
pub(crate) fn new_dialog(t: &mut App, ctx: &egui::Context) {
    // A new project starts on the built-in standard, in the language shown.
    let language =
        crate::languages::Language::parse(crate::text::current()).and_then(crate::languages::Language::native_name).unwrap_or(crate::text::current());
    let Some(d) = &mut t.shell.home.new else { return };
    let no_folder = d.folder.trim().is_empty().then_some(tr!("shell.home.choose_a_folder"));
    let not_yet = d.name.trim().is_empty().then_some(tr!("history.panel.name")).or(no_folder);
    let title = crate::text::label(title_bar::NEW);
    let mut enter = false;
    let shown = Dialog::new(egui::Id::unique("ecad.home.new"), title, "ecad.home.new").medium().show(
        ctx,
        |ui| {
            prim::heading(ui, tr!("inspector.checks_tab.project"));
            let name =
                control::row(ui, tr!("history.panel.name"), |ui| TextEntry::new(&mut d.name, tr!("history.panel.name")).author_id(NEW_NAME).show(ui));
            if name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                enter = not_yet.is_none();
            }
            if !d.focused {
                name.request_focus();
                d.focused = true;
            }
            control::row(ui, tr!("devices.renumber_dialog.folder"), |ui| {
                crate::shell::pick::path_field(
                    ui,
                    &mut d.folder,
                    NEW_FOLDER,
                    crate::shell::pick::PathSpec::folder(crate::shell::pick::PROJECTS),
                    None,
                )
            });
            match &d.missing {
                Some(folder) if d.folder.trim().is_empty() => prim::note(ui, &tr!("shell.home.folder_gone", folder = folder), Tone::Warning),
                _ => prim::note(ui, tr!("shell.home.folder_hint"), Tone::Neutral),
            };
            let fixed = tr!("shell.home.why_fixed");
            let mut which = usize::from(d.standard == StartStandard::FromProject);
            control::row(ui, tr!("library.browser.standard"), |ui| {
                Select::new(&mut which, &[tr!("shell.home.standard_iec"), tr!("shell.home.standard_from_project")], tr!("library.browser.standard"))
                    .author_id(NEW_STANDARD)
                    .show(ui)
            });
            d.standard = if which == 1 { StartStandard::FromProject } else { StartStandard::Iec };
            if d.standard == StartStandard::FromProject {
                control::row(ui, tr!("shell.home.standard_project"), |ui| {
                    crate::shell::pick::path_field(ui, &mut d.standard_from, NEW_STANDARD_FROM, PROJECT_FILE, None)
                });
            }
            control::row(ui, tr!("settings.appearance.language"), |ui| {
                Select::new(&mut 0, &[language], tr!("settings.appearance.language"))
                    .author_id("ecad.home.new.language")
                    .read_only(true)
                    .show(ui)
                    .on_hover_text(fixed)
            });
        },
        |ui| {
            let create = action(ui, tr!("shell.home.create"), Kind::Primary, tr!("shell.home.create"), not_yet).clicked();
            let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, tr!("agent.undo_session.cancel"), None).clicked();
            (create, cancel)
        },
    );
    let step = if shown.footer.0 || enter { Some(Do::Create(d.clone())) } else { (shown.footer.1 || shown.closed).then_some(Do::CancelNew) };
    if let Some(step) = step {
        t.home_do(step);
    }
}
