//! Home: the start page, shown while no project is open and from the title bar's Home button.
//!
//! It is one floating panel in the style of the workspaces: over the bare backdrop while no project
//! is open, dimmed over the workspace otherwise (the cross or Esc goes back).
//!
//! - Head: Home, and a search of the projects on the list (of the guides, in Help).
//! - Side list: **New project**, **Open project…**; the views **Recent**, **Samples**, **What's new** and **Help**; at the
//!   foot Settings, Report a problem and About ECAD, and the standard a new project starts on.
//! - Recent ([`list`]): the projects worked on here, with the picked one beside them.
//! - Samples ([`samples`]): the projects that came with ECAD, to look round in or to start from.
//!
//! New project asks a name and a folder first ([`new_project`]). The list is app state
//! ([`crate::shell::state::Views::recent`]), never part of a project file; what stands behind it is in
//! [`crate::shell::recents`].

mod list;
pub(crate) use list::when_words;
mod new_project;
mod rename;
mod samples;

use std::path::PathBuf;

use ecad_engine::samples::{ListError, Sample};
use ecad_text_macros::tr;
use ecad_widgets::control::{self, TextEntry};
use ecad_widgets::prim;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Sense, Stroke, StrokeKind, pos2, vec2};

pub(crate) use new_project::new_dialog;
pub(crate) use rename::rename_dialog;

use crate::pages::preview::Preview;
use crate::pages::project_panel::Action;
use crate::shell::app::{AfterClose, App, NewProject};
use crate::shell::recents::OpensAt;
use crate::shell::{bar, title_bar};

/// The floating panel: the part of the room under the title bar it takes, its largest size, its
/// head and its side list.
pub(crate) const PART: egui::Vec2 = vec2(0.86, 0.88);
pub(crate) const PANEL: egui::Vec2 = vec2(1800.0, 1100.0);
const HEAD_H: f32 = 48.0;
const SIDE: f32 = 216.0;
const SEARCH_W: f32 = 260.0;
/// A button row.
const STEP_H: f32 = 34.0;

/// Stable ids (author ids).
pub const SEARCH: &str = "ecad.home.search";
pub const NEW_NAME: &str = "ecad.home.new.name";
pub const NEW_FOLDER: &str = "ecad.home.new.folder";
/// New project's standard choice, and the project whose standard it copies.
pub const NEW_STANDARD: &str = "ecad.home.new.standard";
pub const NEW_STANDARD_FROM: &str = "ecad.home.new.standard_from";
/// New project's language of the drawings, and **More**.
pub const NEW_LANGUAGE: &str = "ecad.home.new.language";
pub const NEW_MORE: &str = "ecad.home.new.more";
/// Before the word of one of [`NewFacts`]' fields: its box in New project.
pub const NEW_FACT: &str = "ecad.home.new.fact.";
/// What is done with a project on the list, and before a path the row it is in and its star.
pub const OPEN_PROJECT: &str = "ecad.home.open";
pub const AT_CHECKS: &str = "ecad.home.checks";
pub const SHOW_FOLDER: &str = "ecad.home.folder";
pub const TAKE_OFF: &str = "ecad.home.take_off";
pub const RENAME: &str = "ecad.home.rename";
pub const PROPERTIES: &str = "ecad.home.properties";
/// Take the projects whose files are not there off the list.
pub const TIDY: &str = "ecad.home.tidy";
/// Before one of the ids above, the same in the menu of a project's row.
pub const MENU: &str = "ecad.home.menu.";
/// Rename's name and its button.
pub const RENAME_NAME: &str = "ecad.home.rename.name";
pub const RENAME_DO: &str = "ecad.home.rename.do";
pub const FIND_FILE: &str = "ecad.home.find";
pub const DAILY_COPY: &str = "ecad.home.copy";
pub const ROW: &str = "ecad.home.row.";
pub const STAR: &str = "ecad.home.star.";
/// The strip after a crash, its words and its button.
pub const PUT_BACK: &str = "ecad.home.put_back";
pub const PUT_BACK_OPEN: &str = "ecad.home.put_back.open";
/// The notice about projects that never had a file, its cross, and one project's name and cross in it (with its place).
pub const UNFILED: &str = "ecad.home.unfiled";
pub const UNFILED_CLOSE: &str = "ecad.home.unfiled.close";
pub const UNFILED_OPEN: &str = "ecad.home.unfiled.open.";
pub const UNFILED_LET_GO: &str = "ecad.home.unfiled.let_go.";
/// A sample's two buttons, before its name.
pub const LOOK_ROUND: &str = "ecad.home.sample.open.";
pub const USE_SAMPLE: &str = "ecad.home.sample.use.";

/// Home's state.
#[derive(Default)]
pub struct Home {
    /// Shown over an open project (it always shows while none is open).
    pub open: bool,
    /// The New project dialog, while open.
    pub new: Option<NewDraft>,
    /// The Rename dialog, while open.
    pub(crate) rename: Option<rename::Draft>,
    /// The picture of the open project's page.
    picture: Option<(ecad_model::PageId, Preview)>,
    /// The samples there are, looked up once per showing.
    pub(crate) samples: Option<Result<Vec<Sample>, ListError>>,
    /// The view the side list chose.
    pub view: View,
    /// What the project search holds.
    pub search: String,
    /// What the guide search (Help) holds: its own, so a guide search never hides projects.
    pub guides: String,
    /// The path of the project picked in the list; `None` is the open project, else the newest.
    pub selected: Option<String>,
    /// The guide Help shows, by its place in [`crate::shell::help::GUIDES`].
    pub guide: usize,
    /// The check, or group of checks, picked in Help's list: the guide shown is the one it is in.
    pub topic: Option<crate::shell::help::Topic>,
    /// ECAD was updated and its What's new has not been read or closed: Home says so.
    pub updated: bool,
    /// Where the guide is read, and the way back from its links.
    pub(crate) reading: crate::shell::help::Reading,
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
    /// The sample it starts from, which has its standard with it.
    pub sample: Option<Sample>,
    /// What its title block says of it.
    pub facts: NewFacts,
    /// The language its drawings print in; `None` is the one of the standard or the sample it starts from.
    pub language: Option<ecad_model::Language>,
    /// **More** is open.
    pub more: bool,
    focused: bool,
}

/// What New project may be told of the project for its title block. A blank one is left as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewFacts {
    pub project_number: String,
    pub customer: String,
    pub site: String,
    pub company: String,
    pub drawing_number: String,
    /// Who draws its first revision.
    pub drawn: String,
}

impl NewFacts {
    /// Whether none is given.
    pub(crate) fn is_blank(&self) -> bool {
        [&self.project_number, &self.customer, &self.site, &self.company, &self.drawing_number, &self.drawn].iter().all(|t| t.trim().is_empty())
    }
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
    Create(Box<NewDraft>),
    CancelNew,
    Open,
    OpenFile(String),
    View(View),
    Select(String),
    Settings,
    /// Report a problem.
    Report,
    /// Go back to the open project, to its page or to its checks.
    CarryOn,
    OwnChecks,
    /// Show the open project at its properties, or open the one at the path there.
    OwnProperties,
    OpenAt(String, OpensAt),
    /// Ask for another name of the project at the path, give it, or leave it.
    AskRename(String),
    Rename,
    CancelRename,
    /// Look for the projects whose files are not there.
    Tidy(egui::Context),
    ShowFolder(String),
    Star(String, bool),
    TakeOff(String),
    FindFile(String),
    DailyCopy(String),
    /// Open the kept work of a project that never had a file, let go of it, or close the notice about them.
    Unfiled(PathBuf),
    LetGo(PathBuf, String),
    CloseUnfiled,
    LookRound(Sample),
    UseSample(Sample),
    QuickStart,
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

    /// New project's **Create**: the project the dialog asks for is made (the open one closed first).
    pub fn create_new_project(&mut self) {
        if let Some(d) = self.shell.home.new.clone() {
            self.home_do(Do::Create(Box::new(d)));
        }
    }

    /// Open the New project dialog (Home, and File ▸ New project).
    pub fn ask_new_project(&mut self) {
        let name = crate::text::label(crate::shell::app::PROJECT_NAME).to_string();
        self.ask_new(name, None);
    }

    fn ask_new(&mut self, name: String, sample: Option<Sample>) {
        let missing = self.missing_projects_folder();
        self.shell.home.new = Some(NewDraft {
            name,
            folder: if missing.is_some() { String::new() } else { self.in_default_folder("") },
            missing,
            standard: StartStandard::Iec,
            standard_from: String::new(),
            sample,
            facts: NewFacts::default(),
            language: None,
            more: false,
            focused: false,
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
                self.files.pending_new = Some(NewProject {
                    name: d.name.trim().to_string(),
                    folder: d.folder.trim().to_string(),
                    standard: standard.filter(|_| d.sample.is_none()),
                    sample: d.sample.map(|s| s.path),
                    facts: d.facts,
                    language: d.language,
                });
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
            Do::OwnChecks => {
                self.shell.home.open = false;
                self.show_checks();
            }
            Do::OwnProperties => {
                self.shell.home.open = false;
                self.show_at(OpensAt::Properties);
            }
            Do::OpenAt(path, at) => self.open_at(path, at),
            Do::AskRename(path) => self.shell.home.rename = Some(rename::Draft::of(path)),
            Do::Rename => {
                let Some(mut d) = self.shell.home.rename.take() else { return };
                if let Err(why) = self.rename_project(&d.path, &d.name) {
                    d.refused = Some(why.to_string());
                    self.shell.home.rename = Some(d);
                }
            }
            Do::CancelRename => self.shell.home.rename = None,
            Do::Tidy(ctx) => self.tidy_list(&ctx),
            Do::ShowFolder(path) => {
                if let Some(folder) = std::path::Path::new(&path).parent()
                    && let Err(e) = crate::history::release_dialog::open_folder(folder)
                {
                    self.show_error(e.to_string());
                }
            }
            Do::Star(path, on) => self.set_star(&path, on),
            Do::TakeOff(path) => self.take_off_list(&path),
            Do::FindFile(path) => self.choose_file(crate::shell::pick::PickFor::FindProject(path)),
            Do::DailyCopy(path) => self.offer_copies_of(&path),
            Do::Unfiled(journal) => self.open_unfiled(journal),
            Do::LetGo(journal, name) => self.ask_sure(crate::shell::sure::Act::LetGo { journal, name }),
            Do::CloseUnfiled => self.recents.without_file_closed = true,
            Do::LookRound(sample) => {
                self.shell.home.open = false;
                self.files.pending_open = Some(sample.path.to_string_lossy().into_owned());
                self.close_then(AfterClose::Sample);
            }
            Do::UseSample(sample) => self.ask_new(sample.name.clone(), Some(sample)),
            Do::QuickStart => self.open_quick_start(),
        }
    }

    /// Ask for a project of one's own made from the sample open to look at.
    pub fn use_open_sample(&mut self) {
        let Some(st) = self.status().filter(|s| s.sample) else { return };
        let Some(path) = st.file.path.map(std::path::PathBuf::from) else { return };
        let listed = self.samples().ok().and_then(|all| all.into_iter().find(|s| s.path == path));
        let sample = listed.unwrap_or(Sample { path, name: st.name, about: String::new() });
        self.home_do(Do::UseSample(sample));
    }

    /// The samples on this computer.
    fn samples(&mut self) -> Result<Vec<Sample>, ListError> {
        let folder = self.files.samples.clone();
        let list = || folder.map_or_else(|| Ok(Vec::new()), |f| ecad_engine::samples::list(&f));
        self.shell.home.samples.get_or_insert_with(list).clone()
    }
}

/// The folder of a file path, as typed.
fn folder_of(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or("", |i| &path[..i])
}

/// `1 error · 3 warnings`, or `none left`; nothing when they are not known.
fn checks_words(checks: Option<(usize, usize)>) -> String {
    match checks {
        None => String::new(),
        Some((0, 0)) => tr!("shell.home.none_left").to_string(),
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
        ui.painter().rect(panel, round, col(s.panel), Stroke::new(line::HAIRLINE_PX, col(s.line_strong)), StrokeKind::Inside);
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
        // Help and the projects scroll their lists each on its own; the other views scroll as a whole.
        match t.shell.home.view {
            View::Learn => crate::shell::help::view(t, &mut page),
            View::Recent => list::view(t, &mut page, &mut todo),
            view => {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(&mut page, |ui| match view {
                    View::Samples => samples::view(t, ui, &mut todo),
                    View::WhatsNew => whats_new_view(ui),
                    View::About => about_view(t, ui),
                    View::Recent | View::Learn => {}
                });
            }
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
fn nav_row(ui: &mut egui::Ui, rect: Rect, icon: Icon, text: &str, count: Option<usize>, on: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let r = ui.interact(rect, egui::Id::unique(("ecad.home.nav", text)), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, count.map_or_else(|| text.to_string(), |n| format!("{text}, {n}"))));
    let round = ecad_widgets::style::corner(radius::BUTTON);
    if on {
        ui.painter().rect_filled(rect, round, col(s.active));
        ui.painter().vline(rect.left() + 1.0, rect.y_range(), Stroke::new(line::EMPHASIS_PX, col(s.accent)));
    } else if r.hovered() || r.has_focus() {
        ui.painter().rect_filled(rect, round, col(s.hover));
    }
    let ink = if on { s.text } else { s.text_2 };
    let mark = Rect::from_center_size(pos2(rect.left() + space::L + size::ICON / 2.0, rect.center().y), vec2(size::ICON, size::ICON));
    ecad_widgets::icons::paint(ui.painter(), mark, icon, col(ink));
    bar::text_at(ui, mark.right() + space::M, rect.center().y, text, if on { ui_type::BODY_EMPHASIS } else { ui_type::BODY }, col(ink));
    if let Some(n) = count.map(|n| n.to_string()) {
        bar::text_at(ui, rect.right() - space::L - bar::text_width(ui, &n, ui_type::SMALL), rect.center().y, &n, ui_type::SMALL, col(s.text_3));
    }
    r.clicked()
}

/// The side list: what to start (New, Open), the views, and at its foot what is about ECAD itself, About last, over the
/// standard a new project starts on.
fn side_list(t: &mut App, ui: &mut egui::Ui, rect: Rect, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let mut y = rect.top() + space::L;
    let mut row = |h: f32, gap: f32| {
        let r = Rect::from_min_size(pos2(rect.left() + space::L, y), vec2(rect.width() - 2.0 * space::L, h));
        y = r.bottom() + gap;
        r
    };
    if next_step(ui, row(STEP_H, space::S), &Step::new("ecad.home.new_project", Icon::Plus, crate::text::label(title_bar::NEW)).main()) {
        todo.push(Do::AskNew);
    }
    if next_step(ui, row(STEP_H, space::L), &Step::new("ecad.home.open_project", Icon::Folder, crate::text::label(title_bar::OPEN))) {
        todo.push(Do::Open);
    }
    let rule = row(0.0, space::L);
    ui.painter().hline(rule.x_range(), rule.top(), Stroke::new(line::HAIRLINE_PX, col(s.line)));
    let view = t.shell.home.view;
    let recent = t.shell.views.recent.len();
    let samples = t.samples().map_or(0, |s| s.len());
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::History, tr!("shell.home.recent_view"), Some(recent), view == View::Recent) {
        todo.push(Do::View(View::Recent));
    }
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Pages, tr!("shell.home.samples_view"), Some(samples), view == View::Samples) {
        todo.push(Do::View(View::Samples));
    }
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Cloud, tr!("shell.home.whats_new"), None, view == View::WhatsNew) {
        todo.push(Do::View(View::WhatsNew));
    }
    if nav_row(ui, row(size::ROW_GROUP, space::XXS), Icon::Book, tr!("shell.top_bar.help"), None, view == View::Learn) {
        todo.push(Do::View(View::Learn));
    }
    // The foot, and over it what is about ECAD itself.
    let foot = Rect::from_min_max(pos2(rect.left(), rect.bottom() - ui_type::SMALL.line - 2.0 * space::M), rect.max);
    let step = size::ROW_GROUP + space::XXS;
    let mut y = foot.top() - space::M - 3.0 * step;
    ui.painter().hline(rect.left() + space::L..=rect.right() - space::L, y - space::M, Stroke::new(line::HAIRLINE_PX, col(s.line)));
    let mut low = || {
        let r = Rect::from_min_size(pos2(rect.left() + space::L, y), vec2(rect.width() - 2.0 * space::L, size::ROW_GROUP));
        y += step;
        r
    };
    if nav_row(ui, low(), Icon::Gear, crate::text::label(crate::shell::SETTINGS), None, false) {
        todo.push(Do::Settings);
    }
    if nav_row(ui, low(), Icon::Bug, tr!("shell.report.menu"), None, false) {
        todo.push(Do::Report);
    }
    if nav_row(ui, low(), Icon::Help, tr!("shell.home.about"), None, view == View::About) {
        todo.push(Do::View(View::About));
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

/// The icon behind About: the widest it is, the room at the left it leaves to the words, and how strongly it shows
/// on a dark ground and on a light one.
const ABOUT_ICON: f32 = 720.0;
const ABOUT_WORDS: f32 = 420.0;
const ABOUT_STRENGTH: [f32; 2] = [0.18, 0.12];

/// The About view: the version, the language shown and where projects are kept.
fn about_view(t: &mut App, ui: &mut egui::Ui) {
    let s = ecad_widgets::SHELL;
    // The icon, large and faint, behind the right of the view.
    let room = ui.available_rect_before_wrap();
    let side = (room.width() - ABOUT_WORDS).min(room.height()).clamp(0.0, ABOUT_ICON);
    crate::shell::brand::large(
        ui,
        Rect::from_min_size(pos2(room.right() - side, room.top()), vec2(side, side)),
        ABOUT_STRENGTH[usize::from(!s.dark)],
    );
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

/// A button row: an icon, what it does and a fact at the right.
struct Step<'a> {
    /// Its stable id.
    id: &'a str,
    icon: Icon,
    text: &'a str,
    fact: &'a str,
    main: bool,
    why: Option<&'a str>,
}

impl<'a> Step<'a> {
    fn new(id: &'a str, icon: Icon, text: &'a str) -> Self {
        Step { id, icon, text, fact: "", main: false, why: None }
    }
    fn fact(self, fact: &'a str) -> Self {
        Step { fact, ..self }
    }
    /// The filled one.
    fn main(self) -> Self {
        Step { main: true, ..self }
    }
    /// Greyed, with this reason, when there is one.
    fn why(self, why: Option<&'a str>) -> Self {
        Step { why, ..self }
    }
}

/// Draw `step` in `rect`. Whether it was clicked.
fn next_step(ui: &mut egui::Ui, rect: Rect, step: &Step<'_>) -> bool {
    let s = ecad_widgets::SHELL;
    let col = ecad_widgets::color;
    let Step { id, icon, text, fact, main, why } = *step;
    let enabled = why.is_none();
    let r = ui.interact(rect, egui::Id::unique(id), if enabled { Sense::click() } else { Sense::hover() });
    r.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, if fact.is_empty() { text.to_string() } else { format!("{text}, {fact}") })
    });
    prim::author_id(&r, id);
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
    let (x, end) = (mark.right() + space::M, rect.right() - space::L);
    let fitted = |text: &str, style, ink, room: f32| ecad_widgets::table::cells::fitted(ui, text, style, col(ink), room);
    let words = fitted(text, ui_type::BODY_EMPHASIS, ink, end - x);
    let after = x + words.size().x + space::L;
    ui.painter().galley(pos2(x, rect.center().y - words.size().y / 2.0), words, col(ink));
    if !fact.is_empty() && end > after {
        let words = fitted(fact, ui_type::SMALL, ink_2, end - after);
        ui.painter().galley(pos2(end - words.size().x, rect.center().y - words.size().y / 2.0), words, col(ink_2));
    }
    match why {
        Some(why) => {
            r.on_hover_text(why);
            false
        }
        None => r.clicked(),
    }
}
