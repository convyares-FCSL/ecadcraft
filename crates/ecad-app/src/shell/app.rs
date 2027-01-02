//! The `App` struct: the app's state around the page view's [`CadApp`], its start-up, per-frame logic and window
//! title, with the small types that belong to it (status, branch info, name box, file dialog, held close).

use crate::AppError;
use ecad_text_macros::tr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::developer::debugger::Debugger;
use crate::pages::preview::Preview;
use crate::pages::project_panel::{Header, ProjectPanel};
use crate::{agent, developer, library, publish, settings, shell};
use craft_ui::shell::embed::{self, CloseDecision};
use ecad_canvas::Session;
use ecad_canvas::doc::Handle;
use ecad_canvas::view::closing::Closing;
use ecad_canvas::view::{CadApp, Services};
use ecad_engine::ProjectHandle;
use ecad_file::binding::FileStatus;
use ecad_model::PageId;
use eframe::egui::{self};
use serde_json::json;

/// The start-up marks [`App::start`] sets as it goes; ecad-desktop's start-up timing implements
/// them (its steps Shell and Project).
pub trait StartMarks {
    /// the page view is built.
    fn shell_built(&mut self);
    /// The project is open.
    fn project_open(&mut self);
}

/// Window title.
pub const TITLE: &str = "ECAD";

/// The note at the top of the Project panel (one small line).
pub const NOTE: &str = "ECAD: keep .ecadproj files in a local folder.";
/// Said wherever snapshots are mentioned.
pub const SNAPSHOT_NOTE: &str =
    "Inspector snapshots are diagnostic files for the developer inspector, not saved ECAD projects; they cannot be reopened.";
/// Name of a new project until it is given one.
pub(crate) const PROJECT_NAME: &str = "Untitled";

/// The project's status line at the top of the Project panel, for example
/// `Project "demo": 2 pages, file C:\dev\ecad-projects\demo.ecadproj.`
pub fn status_line(s: &Status) -> String {
    let file = s.file.path.as_deref().map_or(tr!("shell.app.no_file_yet").to_string(), |p| tr!("shell.app.file_p", p = p.to_string()));
    let pages = tr!("library.review.n_page", n = s.pages as u64);
    tr!("shell.app.project_name_pages_file", name = s.name.to_string(), pages = pages, file = file)
}

/// Lines echoed at the command line when a project is created.
pub(crate) const INTRO: &[&str] = &[
    "ECAD: the PROJECT panel on the left lists the pages (click one to show it) and has \
New, Open and Save As. Your work goes into the project's file by itself.",
    "Wire, Connect, Disconnect, Place Symbol, Convert to Device and Add Connection Point work by clicking (follow the \
prompts; Enter finishes, Esc cancels).",
    "JSON forms go in the ECAD command field (PROJECT panel > Developer, at the top), for example:  wire {\"points\":[[0,0],[40,0]]}",
    "ECAD commands: convertcomponent, addconnectionpoint, wire, connect, disconnect, ecaddelete, setprop, cableadd, place, \
newpage, openpage, ecadinspect. Drawing commands work as usual.",
];

/// What the name box does on OK.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameBoxKind {
    /// `renamepage` of this page with the typed title.
    Rename(PageId),
    /// `pinlabel` of this connector pin with the typed name.
    Pin(ecad_model::ConnectionPointId),
    /// `cableedit` of this cable with the typed tag.
    CableTag(ecad_model::CableId),
    /// `cableadd` of the picked wires, to the cable of the typed tag or to a new one.
    IntoCable,
    /// `terminalblocklabel` of this terminal with the typed label.
    TerminalLabel(ecad_model::ConnectionPointId),
    /// `setprop` of this device with the typed tag.
    DeviceTag(ecad_model::DeviceId),
    /// `rail` or `trunking` of this item with the typed length.
    PanelLength(ecad_model::PanelItemId, &'static str),
    /// `cutout` or `fittedplate` of this item with the typed size.
    PanelSize(ecad_model::PanelItemId, &'static str),
    /// `setprop` of this reference with the typed name.
    ReferenceName(ecad_model::AidId),
    /// Release ▸ Revisions: a new column of the typed name, or another name for this one of the table.
    RevisionColumn(Option<ecad_widgets::table::ColumnId>),
}

/// The small name box opened by Rename Page and the wheel's edits of one text: prefilled, OK or Enter runs one command (one transaction,
/// one `u`), Cancel or Esc does nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameBox {
    pub kind: NameBoxKind,
    pub text: String,
    /// The command's refusal, shown in the box (which stays open).
    pub error: Option<String>,
    pub(crate) focused: bool,
}

/// The drawing height a Devices tab go to shows at least and at most, in drawing units (mm).
pub(crate) const GOTO_MIN_HEIGHT: f64 = 60.0;
/// See [`GOTO_MIN_HEIGHT`].
pub(crate) const GOTO_MAX_HEIGHT: f64 = 600.0;

/// Accessible label of the name box's field.
pub(crate) const NAME_BOX_FIELD: &str = "Page description";

/// The user's answer to the dialog of a close that would lose work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    SaveAs,
    /// Close without the changes.
    Close,
    Cancel,
}

/// Which file dialog is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogKind {
    Open,
    SaveAs,
    /// Home's Find the file: where a project on its list is now.
    FindProject,
    /// Where one's own settings are written.
    SaveOwnSettings,
    /// The file of one's own settings to take in.
    OpenOwnSettings,
}

/// The app's own file dialog: a path field, and for Open the project files in the typed folder.
pub(crate) struct FileDialog {
    pub(crate) kind: DialogKind,
    pub(crate) path: String,
    pub(crate) error: Option<String>,
    /// A close waiting for this Save As: it continues once the project is saved.
    pub(crate) then_close: Option<Closing>,
    /// The existing file the user was warned about; saving again replaces it.
    pub(crate) confirmed_replace: Option<String>,
    /// The path field has been given keyboard focus (once, when the dialog opens or fails).
    pub(crate) focused: bool,
    /// Open and Find the file: the folder last listed and its `.ecadproj` files (listed again when the folder changes).
    pub(crate) listed: Option<(PathBuf, Vec<String>)>,
}

/// A close of a project that would lose work, held until the user answers.
pub(crate) struct Held {
    /// The page view's close request, taken out of `CadApp` so its "Save changes?" prompt never shows.
    pub(crate) closing: Closing,
    pub(crate) title: String,
}

/// What the Project panel's header shows about the open project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub name: String,
    /// Pages of the Book (a report's every sheet is one).
    pub pages: usize,
    /// Changes the file does not have yet.
    pub unsaved: u64,
    /// How its work is kept now.
    pub saving: ecad_engine::Saving,
    /// It is a sample, open to look at only.
    pub sample: bool,
    pub file: FileStatus,
}

/// What the title, header and Revisions show about branches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchInfo {
    /// The branch shown.
    pub name: String,
    /// Branches in the file (open or not).
    pub count: usize,
    /// On a branch other than main: `Branch "Option B" · from Rev A`.
    pub bar: Option<String>,
    pub parent: Option<String>,
    /// Revisions may be issued here.
    pub release_line: bool,
}

/// The window title: the open project's name (`Panel A – ECAD`), with the branch shown once
/// the project has more than one (`Panel A · Option B – ECAD`); the product name alone when no
/// project is open.
pub fn window_title(project: Option<&str>, info: Option<&BranchInfo>) -> String {
    match (project, info) {
        (Some(name), Some(b)) if b.count > 1 => {
            tr!("shell.app.project_branch_app", project = name.to_string(), branch = b.name.clone(), app = TITLE.to_string())
        }
        (Some(name), _) => tr!("shell.app.project_app", project = name.to_string(), app = TITLE.to_string()),
        (None, _) => TITLE.to_string(),
    }
}

/// What ECAD's style depends on: it is installed again when one changes.
type EcadStyleKey = (&'static str, Option<egui::Theme>, ecad_widgets::Theme);

/// The app's state around the page view's [`CadApp`].
///
/// The app is moved whole as it starts, and each step that hands it on has a copy of it on the stack, of which a program's main
/// thread has 1 MB on Windows. So its large parts are boxed.
pub struct App {
    pub cad: CadApp,
    pub(crate) project: Option<ProjectHandle>,
    /// The Project panel's Developer section: the command field's reply, the inline debugger and
    /// the project summary.
    pub developer: developer::Developer,
    /// The read-only debugger panel (closed until opened from ECAD Dev).
    pub debugger: Box<Debugger>,
    /// Lists are built on the calling thread, not on the background pool (headless runs).
    pub builds_inline: bool,
    /// Whether the computer is set to dark, as the program reads it each frame; `None` where the computer does not say.
    pub computer_dark: Option<bool>,
    /// The Release dialog's view, built on the background pool (its rev, `None` for the pending
    /// one, and tick), and the rev, tick and state it was asked for.
    pub release_build: ecad_engine::background::Jobs<(Option<String>, bool, ecad_engine::releases::release::View)>,
    pub release_asked: Option<(Option<String>, bool, ecad_engine::background::At)>,
    /// The Project panel.
    pub panel: Box<ProjectPanel>,
    /// The symbol search window, opened from the ECAD tab's Find Symbol.
    pub search: crate::library::search::SymbolSearch,
    /// The ribbon's open list and switcher.
    pub ribbon: crate::shell::ribbon::RibbonState,
    /// The Library workspace (the browser, or the symbol builder).
    pub library: Box<library::Library>,
    /// The Release workspace.
    pub publish: publish::Publish,
    /// What the inspector's property rows show and ask for.
    pub props: crate::settings::sheets::Shared,
    /// Settings, a place you visit (its section, the Standard page, the inspector's rows).
    pub settings: Box<settings::Settings>,
    /// Live agent access (preference, listener, bridge sessions, the session shown).
    pub agent: agent::Agent,
    /// The circuit being tried in Simulation, as the window shows it.
    pub simulation: Box<crate::simulation::Simulation>,
    /// The link to a person's own PLC, which the PLC workspace and Simulation share.
    pub(crate) plc_link: Box<crate::plc_link::PlcLink>,
    /// The shell around the drawing (workspaces, panels, the developer switch).
    pub shell: Box<shell::Shell>,
    /// The project's files: snapshots, the file dialog, Save As and closing.
    pub files: Files,
    /// What stands behind Home's list: pictures, looks at the files.
    pub(crate) recents: crate::shell::recents::Recents,
    /// The ECAD command field.
    pub command: CommandField,
    /// The hover description.
    pub hover: Hover,
    /// The lines of the report page shown.
    pub page_lines: crate::reports::page_lines::PageLines,
    /// The branch facts and the revision shown.
    pub(crate) branch: BranchView,
    /// What each copy the app keeps was built for.
    pub seen: Seen,
    /// The open dialogs and what they wait on.
    pub dialogs: Box<Dialogs>,
}

/// The project's files: snapshots, the file dialog, Save As and closing.
pub struct Files {
    pub(crate) snapshots: Option<PathBuf>,
    pub(crate) snapshot_count: u32,
    pub(crate) held: Option<Held>,
    pub(crate) dialog: Option<FileDialog>,
    /// Set by the page view's Save As (Ctrl+Shift+S).
    pub(crate) save_as_requested: Arc<AtomicBool>,
    /// A Save As that a close waits for is being confirmed (the close goes on after it).
    pub(crate) confirming_close: bool,
    /// The `keep_open` the app last gave the project: on, except while a close or quit asks.
    pub(crate) keep_open: Option<bool>,
    /// The home folder that `~` in typed paths stands for ([`crate::shell::host::Host::home`] by default).
    pub home: Option<PathBuf>,
    /// The exchange folder of the link to a 3D program: the one chosen in Settings, else the one in the home folder
    /// ([`App::use_link_folder`]); none until the program asks for it, and Panels ▸ 3D says so.
    pub exchange: Option<ecad_engine::underlay::exchange_folder::Folder>,
    /// The `.ecadproj` files in a folder ([`crate::shell::host::Host::list_projects`] by default).
    pub list_projects: fn(&std::path::Path) -> Vec<String>,
    /// Opens a web address in the person's browser ([`crate::shell::host::Host::open_web`] by default).
    pub open_web: fn(&ecad_model::naming::web::WebAddress) -> std::io::Result<()>,
    /// Opens a file in the program the system has for it ([`crate::shell::host::Host::open_file`] by default).
    pub open_file: fn(&std::path::Path) -> std::io::Result<()>,
    /// A close or quit that waits until the file has everything; the window says that it is saving.
    pub(crate) leaving: Option<Leaving>,
    /// The window's own Save As is under way beside the drawing ([`App::follow_copy`]).
    pub(crate) copying: bool,
    /// What waits until it has ended; the window says so.
    pub(crate) after_copy: Option<AfterCopy>,
    /// What the bottom bar is to say next.
    pub(crate) say: Option<String>,
    /// What New or Open asked for while a project was open: done once the project has closed,
    /// dropped when that close is cancelled.
    pub(crate) after_close: Option<AfterClose>,
    /// What Home's New project dialog asked for, taken by the next new project.
    pub(crate) pending_new: Option<NewProject>,
    /// The project being made from another one.
    pub(crate) making: Option<Box<crate::shell::making::Making>>,
    /// The file Home asked to open (a recent project or a sample), taken by the next Open.
    pub(crate) pending_open: Option<String>,
    /// The system's file pickers ([`crate::shell::pick`]): the program installs them; by default none, and Open
    /// and Save As show the app's path dialog.
    pub picker: std::sync::Arc<dyn craft_host::Files>,
    /// The picks waiting for their answer, and what each is for.
    pub(crate) picks: Vec<(craft_host::PickId, crate::shell::pick::PickFor)>,
    /// A close waiting for the Save As pick: it continues once the project is saved.
    pub(crate) pick_close: Option<Closing>,
    /// The system's picker could not be shown this session: paths are typed from then on.
    pub picker_failed: bool,
    /// The project file being read on the background pool, shown as "Opening…" until it is open.
    pub opening: Option<String>,
    /// What is being read is a sample, to look at only.
    pub(crate) opening_sample: bool,
    /// The folder of the sample projects ([`crate::shell::host::Host::samples`] by default).
    pub samples: Option<PathBuf>,
    /// Reads the licences of what the program holds from others ([`crate::shell::host::Host::licences`] by default).
    pub licences: fn() -> std::io::Result<String>,
    /// The read of [`Files::opening`], and which request it answers.
    pub(crate) open_job: ecad_engine::background::Jobs<Result<ecad_engine::project::Opening, ecad_engine::ProjectFileError>>,
    pub(crate) open_serial: u64,
    /// A project was opened whose day's copy is still to be asked for.
    pub(crate) copy_due: bool,
    /// A file that could not be read whole: its copies are looked for.
    pub(crate) unread: Option<crate::shell::copies::Unread>,
    /// The copies offered in its place.
    pub(crate) offer: Option<crate::shell::copies::Offer>,
}

/// What is done once the file has everything ([`App::leave`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Leaving {
    /// The project closes.
    Project,
    /// The window closes.
    Window,
    /// The wait is over and the window is on its way out.
    Ready,
}

/// What waits for a Save As under way.
pub(crate) enum AfterCopy {
    /// The close that asked for it goes on.
    Close(Closing),
    /// Another Save As is asked for, with the close that waits for that one.
    SaveAs(Option<Closing>),
}

/// What New project's dialog asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NewProject {
    pub(crate) name: String,
    /// The folder its file is made in.
    pub(crate) folder: String,
    /// The project file whose standard is copied.
    pub(crate) standard: Option<String>,
    /// The file of the project it starts from, a sample or one used as template.
    pub(crate) template: Option<String>,
    /// What its title block says of it, and the language its drawings print in when it is not that of the standard or project it starts from.
    pub(crate) facts: crate::shell::home::NewFacts,
    pub(crate) language: Option<ecad_model::Language>,
}

/// What follows the close that New or Open started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AfterClose {
    /// Create a new project.
    New,
    /// Show the Open dialog.
    Open,
    /// Open the sample asked for, to look at only.
    Sample,
    /// Open the kept work of a project that never had a file: its journal in the settings folder.
    Unfiled(PathBuf),
    /// Call the project in the file `path` `name`, and open it again.
    Rename { path: String, name: String },
}

/// The ECAD command field.
pub struct CommandField {
    /// The ECAD command field's field (whole lines, spaces included).
    pub text: String,
    /// What to fill in, after a tool put a template in the command field.
    pub(crate) hint: Option<&'static str>,
    /// Give the command field keyboard focus on the next frame.
    pub(crate) focus: bool,
    /// Give the drawing the keyboard on the next frame (after a tool started a prompt).
    pub(crate) focus_drawing: bool,
}

/// The hover description.
pub struct Hover {
    /// The ECAD object under the pointer and since when (egui time, seconds).
    pub(crate) under: Option<(Hovered, f64)>,
    /// The hover description shown now.
    pub(crate) lines: Option<Vec<ecad_engine::pointer::hover::HoverLine>>,
    /// How long the pointer rests on an object before its description shows, in seconds.
    pub delay: f64,
    /// The other page of the reference under the pointer, pictured under its description.
    pub(crate) other: Option<crate::pages::preview::Preview>,
    /// What a drag has just put down under the pointer.
    pub(crate) put_down: Option<PutDown>,
}

/// Where the things of a drag stand since it ended. Their description would cover their wires.
pub(crate) struct PutDown {
    pub(crate) on: Vec<ecad_canvas::geom::Bounds2>,
    /// Since when the pointer has been at rest there (egui time, seconds).
    pub(crate) still: f64,
}

/// The branch facts and the revision shown.
pub(crate) struct BranchView {
    /// The branch facts the title, header and Revisions show, with the project serial
    /// and branch-action count they were read at (read again only when either moves).
    pub(crate) info: Option<((u64, u64), Option<BranchInfo>)>,
    /// The project's branch-action count and the branch shown, as last seen ([`App::sync_branch`]).
    pub(crate) seen: Option<(u64, Option<String>)>,
    /// Counts branch actions run (rename, archive, a new branch): the branch facts are read again.
    pub(crate) rev: u64,
    /// The revision shown in the panel (its log point), when one is open.
    pub(crate) panel_revision: Option<u64>,
    /// The change count the Revisions dialog was filled at (it follows
    /// `SetProperty(Project, rev.*)` and Name/UnnameVersion, so undo and redo too).
    pub(crate) revisions_seen: u64,
}

/// What each copy the app keeps was built for.
pub struct Seen {
    /// Events of the project already reported.
    pub(crate) events: u64,
    /// Which project the panel's copy belongs to: counts projects attached in this session, and
    /// branch switches (every copy rebuilds once, as on open).
    pub(crate) project_serial: u64,
    /// The window title last sent.
    pub(crate) title_sent: String,
    /// The interface scale last applied or seen (`None` until the first frame applies the
    /// stored one).
    pub(crate) interface_scale: Option<f32>,
    /// What the section's copy was built for: project serial, change count, page, selection.
    pub(crate) props_seen: Option<(u64, u64, Option<PageId>, Vec<Handle>)>,
    /// The device picked in a list that copy was built for, instead of the selection.
    pub(crate) props_device: Option<ecad_model::DeviceId>,
    /// How many times the section's copy was built (tests: only when it can differ).
    pub props_rebuilds: u64,
    /// The selection last checked for frame objects.
    pub(crate) frame_checked: Vec<Handle>,
    /// What ECAD's fonts and style were last installed for (the page view's interface
    /// language, theme choice and the system theme), and whether the style is applied once more
    /// in the next pass, when ECAD's fonts are in.
    pub(crate) ecad_style: Option<EcadStyleKey>,
    pub(crate) ecad_style_again: bool,
    /// The lineweight display the app last set when it opened a project; `None` before the
    /// first. A different value now means the user chose Show/Hide Lineweight, which is kept.
    pub(crate) lwdisplay_set: Option<bool>,
    /// The project and change count when the lists were last followed ([`App::follow_edits`]).
    pub(crate) followed: Option<(u64, u64)>,
    /// The pages of the Book, and the project, change count and build of the reports they were counted at: a report's
    /// sheets are laid out to count them.
    pub(crate) book_pages: Option<((u64, u64, Option<u64>), usize)>,
    /// The pages show Wire order (the open project's view, read each frame).
    pub(crate) wire_order: bool,
    /// The pages show hidden text (the open project's view, read each frame).
    pub(crate) hidden_text: bool,
    /// The open project draws its T's as angles (its setting, read each frame).
    pub(crate) tee_angle: bool,
    /// The Labels card showed a device's BOM number in the last frame.
    pub(crate) bom_number_shown: bool,
}

/// The open dialogs and what they wait on.
pub struct Dialogs {
    /// A message waiting in a dialog.
    pub(crate) notice: Option<String>,
    /// The last error shown, for a report of a problem, and the window that makes one, when open.
    pub(crate) last_error: Option<crate::shell::report_problem::LastError>,
    pub report: Option<Box<crate::shell::report_problem::ReportProblem>>,
    /// The question before a command that changes a lot at once, while it is open.
    pub(crate) sure: Option<crate::shell::sure::Question>,
    /// The page name box (Rename Page), when open.
    pub name_box: Option<NameBox>,
    /// The New page box, when open.
    pub new_page: Option<crate::pages::new_page::NewPage>,
    /// The read-only preview of another page, when open.
    pub preview: Option<Preview>,
    /// What the lists of the workspaces show, and the Print Book dialog, while open.
    pub reports: Option<crate::reports::panel::Reports>,
    pub print_book: Option<crate::reports::panel::PrintBook>,
    /// The Release dialog.
    pub release: Option<crate::history::release_dialog::ReleaseDialog>,
    /// The Project Properties and Revisions dialogs, when open.
    pub project_props: Option<crate::settings::sheets::ProjectProps>,
    pub revisions: Option<crate::settings::sheets::Revisions>,
    /// The merge dialog, when open.
    pub merge: Option<crate::history::merge_dialog::MergeDialog>,
    /// Add to project (a generated page), when open.
    pub add_page: Option<crate::pages::add_page::AddPage>,
    /// Which PLC slots go on pages, while it is asked.
    pub add_slots: Option<crate::plc::add_slots::AddSlots>,
    /// Add to project or Update page from a list whose choices a report page takes, when open.
    pub to_page: Option<crate::reports::to_page::ToPage>,
    /// The Renumber dialog, also Finalise numbering, when open.
    pub renumber: Option<crate::devices::renumber_dialog::RenumberDialog>,
    /// Take numbers off, when open.
    pub take_off: Option<crate::wires::numbers::TakeOff>,
    /// Find and replace, when open.
    pub find_text: Option<crate::pages::find_text::FindText>,
    /// The Print window, when open.
    pub print: Option<crate::publish::to_printer::PrintDialog>,
    /// The Save as Excel dialog, when open.
    pub excel: Option<crate::lists::excel_dialog::ExcelDialog>,
    /// The Import a list dialog, when open.
    pub import_list: Option<crate::lists::import_dialog::ImportDialog>,
    /// The issue line waiting on the provisional question, and its text.
    pub issue_prompt: Option<(String, String)>,
    /// The issue line to run once Finalise numbering is applied (Finalise numbering now).
    pub(crate) issue_after_finalise: Option<String>,
}

/// What the pointer rests on, for the hover tooltip.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Hovered {
    /// A terminal within the capture aperture (drawn or symbol, free or connected).
    ConnectionPoint(ecad_model::ConnectionPointId),
    /// A cable reference end (its point or its text) within the pick box.
    Reference(ecad_model::RepresentationId),
    /// The object the page view's rollover highlights.
    Object(Handle),
}

/// The hover tooltip's egui id (and element name).
pub const HOVER_ID: &str = "ecad.hover";
/// The default hover delay ([`App::hover`]).
pub(crate) const HOVER_DELAY: f64 = 0.5;

/// [`App::zoom_to_drawing`] of `cad`.
pub(crate) fn zoom_to_drawn(cad: &mut ecad_canvas::view::CadApp) -> bool {
    let Ok(d) = cad.session.doc() else { return false };
    let mut b = ecad_canvas::geom::Bounds2::default();
    for e in d.model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER) {
        b = b.union(&ecad_canvas::doc::entity_bounds(d, e, 0));
    }
    if b.is_empty() {
        return false;
    }
    let m = ((b.max.x - b.min.x).max(b.max.y - b.min.y) * 0.1).max(5.0);
    let (p1, p2) = ([b.min.x - m, b.min.y - m], [b.max.x + m, b.max.y + m]);
    cad.run("zoom", json!({"mode": "window", "p1": p1, "p2": p2})).is_ok()
}

impl App {
    /// The app with one new ECAD project. `snapshots`: where exported snapshots go (none when
    /// `None`).
    ///
    /// # Errors
    /// The project could not be created.
    pub fn new(snapshots: Option<PathBuf>) -> Result<Self, AppError> {
        // Headless: the kept views' first builds run on the calling thread, as the tests that read
        // them at once need (the desktop builds them on the background pool: `App::start`).
        let mut t = Self::start::<dyn StartMarks>(snapshots, None, None)?;
        t.builds_inline = true;
        if !t.project_open() {
            t.new_project()?;
        }
        Ok(t)
    }

    /// The app opening the project file at `path`. If it cannot be opened, Home shows with the reason.
    ///
    /// # Errors
    /// None today; a start that fails says why.
    pub fn with_file(snapshots: Option<PathBuf>, path: &str) -> Result<Self, AppError> {
        let mut t = Self::start::<dyn StartMarks>(snapshots, Some(path), None)?;
        t.builds_inline = true;
        Ok(t)
    }

    /// [`App::with_file`] when `project` is given; otherwise no project is open and Home shows,
    /// which offers the work a session left in a project that had no file yet. Marks
    /// [`StartMarks::shell_built`] after the page view is built and [`StartMarks::project_open`]
    /// after the project is open when `timing` is given (ecad-desktop's start-up timing).
    ///
    /// # Errors
    /// None today; a start that fails says why.
    pub fn start<M: StartMarks + ?Sized>(snapshots: Option<PathBuf>, project: Option<&str>, mut timing: Option<&mut M>) -> Result<Self, AppError> {
        let mut t = Self::empty(snapshots);
        if let Some(timing) = timing.as_deref_mut() {
            timing.shell_built();
        }
        // With none named, work left with no file is offered on Home, and none of it is read here.
        if let Some(path) = project
            && let Err(e) = t.open_project(path)
        {
            t.show_error(tr!("shell.app.the_project_file_could_not_be", e = crate::shell::file_versions::why_not_open(&e, path)));
        }
        if let Some(timing) = timing {
            timing.project_open();
        }
        Ok(t)
    }

    pub(crate) fn empty(snapshots: Option<PathBuf>) -> Self {
        let requested = Arc::new(AtomicBool::new(false));
        // CadApp's own control channel is fed only by the app's agent drain, with
        // the allowlisted reads; the port's requests never reach it directly.
        let (cad_tx, cad_rx) = std::sync::mpsc::sync_channel(64);
        let cad = CadApp::new(Session::empty(), Services::default()).with_control(cad_rx);
        let mut agent = agent::Agent::from_settings(shell::host::host().settings.clone());
        agent.set_cad_channel(cad_tx);
        // ECAD's translations for the words the page view draws (prompts, command labels).
        crate::text::install();
        let props: crate::settings::sheets::Shared = Arc::default();
        let mut shell = Box::new(shell::Shell::new(Arc::clone(&props)));
        shell.notes.extend(shell::keymap::load(&shell::host::host().settings));
        App {
            cad,
            project: None,
            developer: developer::Developer::default(),
            debugger: Box::default(),
            builds_inline: false,
            computer_dark: None,
            release_build: Default::default(),
            release_asked: None,
            panel: Box::default(),
            search: crate::library::search::SymbolSearch::default(),
            ribbon: crate::shell::ribbon::RibbonState::default(),
            library: Box::default(),
            publish: publish::Publish::default(),
            props,
            settings: Box::default(),
            agent,
            shell,
            files: Files {
                snapshots,
                held: None,
                dialog: None,
                save_as_requested: requested,
                snapshot_count: 0,
                keep_open: None,
                confirming_close: false,
                home: crate::shell::host::host().home.clone(),
                exchange: None,
                list_projects: crate::shell::host::host().list_projects,
                open_web: crate::shell::host::host().open_web,
                open_file: crate::shell::host::host().open_file,
                leaving: None,
                copying: false,
                after_copy: None,
                say: None,
                after_close: None,
                pending_new: None,
                making: None,
                pending_open: None,
                picker: std::sync::Arc::new(craft_host::NoPickFiles::default()),
                picks: Vec::new(),
                pick_close: None,
                picker_failed: false,
                opening: None,
                opening_sample: false,
                samples: crate::shell::host::host().samples.clone(),
                licences: crate::shell::host::host().licences,
                open_job: Default::default(),
                open_serial: 0,
                copy_due: false,
                unread: None,
                offer: None,
            },
            recents: Default::default(),
            command: CommandField { text: String::new(), hint: None, focus: false, focus_drawing: false },
            hover: Hover { under: None, lines: None, delay: HOVER_DELAY, other: None, put_down: None },
            page_lines: Default::default(),
            branch: BranchView { info: None, seen: None, rev: 0, panel_revision: None, revisions_seen: 0 },
            seen: Seen {
                events: 0,
                ecad_style: None,
                ecad_style_again: false,
                project_serial: 0,
                title_sent: TITLE.to_string(),
                interface_scale: None,
                lwdisplay_set: None,
                followed: None,
                book_pages: None,
                wire_order: false,
                hidden_text: false,
                tee_angle: false,
                bom_number_shown: false,
                props_seen: None,
                props_device: None,
                props_rebuilds: 0,
                frame_checked: Vec::new(),
            },
            simulation: Default::default(),
            plc_link: Default::default(),
            dialogs: Box::new(Dialogs {
                sure: None,
                notice: None,
                last_error: None,
                report: None,
                preview: None,
                name_box: None,
                reports: None,
                print_book: None,
                release: None,
                project_props: None,
                revisions: None,
                merge: None,
                renumber: None,
                take_off: None,
                find_text: None,
                print: None,
                excel: None,
                import_list: None,
                add_page: None,
                add_slots: None,
                to_page: None,
                issue_prompt: None,
                issue_after_finalise: None,
                new_page: None,
            }),
        }
    }

    /// The flag the page view's Save As request sets; ecad-desktop's services hook raises it.
    pub fn save_as_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.files.save_as_requested)
    }

    /// The current project (open or already closed).
    pub fn project(&self) -> Option<&ProjectHandle> {
        self.project.as_ref()
    }

    /// Whether a project is open (with or without its page window).
    pub fn project_open(&self) -> bool {
        self.project.as_ref().is_some_and(|p| p.is_attached(&self.cad.session))
    }

    /// Whether the project's page window is open.
    pub fn page_window_open(&self) -> bool {
        self.cad.session.docs.iter().any(|d| self.cad.session.ext.owner_of(d.uid).is_some())
    }

    /// The message waiting in the notice dialog.
    pub fn notice(&self) -> Option<&str> {
        self.dialogs.notice.as_deref()
    }

    /// Dismiss the notice dialog.
    pub fn dismiss_notice(&mut self) {
        self.dialogs.notice = None;
    }

    /// The open project's name, pages, file and how its work is kept.
    pub fn status(&mut self) -> Option<Status> {
        if !self.project_open() {
            return None;
        }
        let p = self.project.as_ref()?;
        let (serial, counted) = (self.seen.project_serial, &mut self.seen.book_pages);
        p.read(&mut self.cad.session, |p, _| {
            // Pages of the Book: a report's every sheet is one.
            let key = (serial, p.change_count(), p.last_reports().map(|o| o.rows.build_id));
            let count = || ecad_electrical::pages::generated::book_sheets_of(p.ledger.document(), p.last_reports());
            let pages = counted.take().filter(|(k, _)| *k == key).map_or_else(count, |(_, n)| n);
            *counted = Some((key, pages));
            Status {
                name: p.name.clone(),
                pages,
                unsaved: p.unsaved_transactions(),
                saving: p.saving(),
                sample: p.display.sample,
                file: p.file_status(),
            }
        })
        .ok()
    }

    /// The app's own work after the page view's logic, each frame and after every command the app runs
    /// (so it may run more than once in a frame; each step does nothing when nothing waits): drop a
    /// selection that is only the sheet frame, hold a close that would lose work for the app's dialog
    /// and follow it, keep the keep-open flag in step, open the
    /// Save As dialog when the page view asked for a file name, and report saves.
    pub fn after_logic(&mut self) {
        self.drop_frame_selection();
        self.hold_close();
        self.sync_keep_open();
        self.follow_close();
        if self.files.save_as_requested.swap(false, Ordering::Relaxed) {
            let owned = self.cad.session.state().is_ok_and(|st| self.cad.session.ext.owner_of(st.uid).is_some());
            if owned {
                if self.files.dialog.is_none() {
                    self.request_save_as();
                }
            } else {
                self.cad.session.echo(tr!("shell.app.a_drawing_without_a_project_cannot_be_saved"));
            }
        }
        self.report_saves();
    }

    /// Zoom the drawing shown to what is drawn, without the sheet frame (Zoom Extents fits
    /// the whole sheet). Returns `false` when there is no drawing to zoom to.
    pub fn zoom_to_drawing(&mut self) -> bool {
        self.canvas_shown_mut().is_some_and(zoom_to_drawn)
    }

    /// The sheet frame is never selected: a selection that held only the frame
    /// says why it is empty.
    pub(crate) fn drop_frame_selection(&mut self) {
        // Only when the selection changed: no work on a frame where nothing was picked.
        let sel = self.cad.session.selection();
        if sel == self.seen.frame_checked {
            return;
        }
        let only_frame = ecad_engine::pages::frame::drop_from_selection(&mut self.cad.session);
        self.seen.frame_checked = self.cad.session.selection();
        if only_frame {
            self.cad.session.echo(ecad_electrical::pages::frames::DERIVED);
        }
    }

    pub(crate) fn event_count(&mut self) -> u64 {
        let Some(p) = self.project.as_ref() else { return 0 };
        p.read(&mut self.cad.session, |p, _| p.events.last().map_or(0, |e| e.n + 1)).unwrap_or(0)
    }

    /// The language chosen in the shell state, resolved against the computer's languages and handed to
    /// the page view, so its chrome and ECAD's panels show the same language.
    pub(crate) fn sync_language(&mut self) {
        let shown = self.shell.state.language.resolve(&self.cad.system_languages);
        self.cad.ui.language = shown.preference();
    }

    /// Per-frame logic (before layout), in the interface language: text made here (notices, replies)
    /// is looked up in the language shown. It ends with the window's close path: the close button (or the
    /// system's quit) writes what is left into the file, and holds the window open only while a question waits.
    pub fn logic(&mut self, ctx: &egui::Context) {
        self.sync_language();
        let language = self.cad.language();
        crate::text::scope(language, || self.logic_in(ctx));
    }

    fn logic_in(&mut self, ctx: &egui::Context) {
        // The author check and the agent's calls, before any input of this frame.
        self.agent_frame(ctx);
        self.cad.logic(ctx);
        self.ecad_clicks(ctx);
        self.sync_cursor_tooltip();
        self.sync_interface_scale();
        // The system's file pickers that answered since the last frame.
        self.take_picks(ctx);
        // A project read on the background pool, once it is ready.
        self.take_opened();
        if self.files.opening.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        self.follow_making(ctx);
        self.follow_libraries(ctx);
        self.poll_from_3d(ctx);
        self.after_logic();
        self.tend_copies();
        self.autosave(ctx);
        self.follow_copy();
        self.go_on_leaving(ctx);
        self.plc_goes_on_closing(ctx);
        if let Some(words) = self.files.say.take() {
            crate::shell::status_bar::say(ctx, &words);
        }
        if std::mem::take(&mut self.cad.quit_requested) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // The UI runtime keeps the close request out of egui's input and asks here: the app's quit (the project
        // closes with its window) decides whether the window waits.
        let mut holds = || self.leave(Leaving::Window) || self.request_quit() || self.plc_holds_the_close();
        embed::logic(ctx, || if holds() { CloseDecision::Hold } else { CloseDecision::Close });
    }

    /// Files dropped on the window are taken before the page view's frame, which would open a drawing in place of the
    /// page shown. The first project file among them opens in place of the open project, unless it is that one; with none
    /// the command line says that nothing was opened.
    fn take_drops(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input_mut(|i| std::mem::take(&mut i.raw.dropped_files));
        if dropped.is_empty() {
            return;
        }
        let is_project = |p: &std::path::Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ecad_file::binding::ENDING));
        let Some(path) = dropped.iter().map(|f| f.path()).find(|p| is_project(p)).map(std::path::Path::to_path_buf) else {
            self.cad.session.echo(tr!("shell.app.no_project_file_dropped"));
            return;
        };
        let own = self.status().and_then(|s| s.file.path);
        if own.is_some_and(|own| ecad_store::disk::same_path(&path, std::path::Path::new(&own))) {
            self.set_home(false);
            return;
        }
        self.open_in_place(path.to_string_lossy().into_owned());
    }

    /// Lay out the app's dialogs, the debugger (when open), the shell with
    /// the page view's drawing in its main view, the floating windows and the hover tooltip.
    ///
    /// Everything is drawn in the interface language ([`App::sync_language`]); the page view's own
    /// lookup sets it only around its drawing area.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.sync_language();
        let language = self.cad.language();
        crate::text::scope(language, || self.ui_in(ui));
    }

    fn ui_in(&mut self, ui: &mut egui::Ui) {
        // ECAD's fonts and style first: on the first frame nothing is laid out yet, so egui takes
        // the fonts at once.
        self.ecad_style(ui.ctx());
        self.sync_branch();
        self.sync_colours();
        self.note_steps();
        self.watch_actions(ui.ctx());
        self.dialogs(ui.ctx());
        self.plc_closing_dialog(ui.ctx());
        self.wheel_escape(ui.ctx());
        self.take_drops(ui.ctx());
        self.sync_title(&ui.ctx().clone());
        if self.debugger.open && self.developer.open && self.developer.body == developer::Body::Debugger {
            // The snapshot is taken (and the project released) before anything is drawn.
            self.refresh_debugger(false);
        }
        self.shell_ui(ui);
        self.agent_undo_window(ui.ctx());
        self.drop_frame_selection();
        self.sheet_windows(ui.ctx());
        self.host_windows();
        self.report_windows(ui.ctx());
        self.merge_windows(ui.ctx());
        self.renumber_window(ui.ctx());
        self.take_off_window(ui.ctx());
        self.find_text_window(ui.ctx());
        self.window_from_3d(ui.ctx());
        self.delete_enclosure_window(ui.ctx());
        self.sure_window(ui.ctx());
        self.import_list_window(ui.ctx());
        self.print_to_paper_window(ui.ctx());
        self.excel_window(ui.ctx());
        self.add_page_window(ui.ctx());
        self.add_slots_window(ui.ctx());
        self.tell_plc_menus();
        self.show_to_page(ui.ctx());
        self.issue_prompt_window(ui.ctx());
        self.preview_window(ui.ctx());
        self.symbol_search(ui.ctx());
        self.open_asked_address(ui.ctx());
        // In Settings the field that Tab went to keeps the keyboard: a value written there ran a command.
        if std::mem::take(&mut self.command.focus_drawing) && !self.shell.settings_open {
            // Keys go to the command line when no text field has the keyboard.
            ui.ctx().memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
        }
        self.hover_tooltip(ui.ctx());
    }

    /// ECAD's fonts (IBM Plex Sans for the interface, Barlow Semi Condensed for the
    /// sheet) on top of the shared font set, the widgets' translator, and ECAD's style from the tokens. The style
    /// is applied again in the next pass, once ECAD's font families exist.
    pub(crate) fn ecad_style(&mut self, ctx: &egui::Context) {
        // The theme in use, read by every `ecad_widgets::SHELL` colour drawn on this thread from here on, the page's among them.
        let theme = self.shell.state.theme_shown(self.computer_dark);
        ecad_widgets::set_theme(theme);
        self.shell.state.long_lists.widget().install(ctx);
        let key = (self.cad.language(), ctx.system_theme(), theme);
        if self.seen.ecad_style != Some(key) {
            ecad_widgets::fonts::install_with(ctx, ecad_canvas::view::theme::font_definitions(), ecad_canvas::view::theme::load_fonts);
            // The widgets' words (their own, and the column titles the app hands them) through ECAD's
            // catalog alone, held in this context: a word already in the language shown is not taken for
            // an English word of the page view's.
            ecad_widgets::i18n::install(ctx, crate::text::label, crate::text::count_label);
            // The widgets' Escape as the shell reads it: egui's key or the window's cancel.
            ecad_widgets::keys::install(ctx, crate::shell::keys::escape_pressed, crate::shell::keys::take_escape);
            ecad_widgets::style::apply(ctx);
            self.seen.ecad_style = Some(key);
            self.seen.ecad_style_again = true;
            ctx.request_repaint();
        } else if std::mem::take(&mut self.seen.ecad_style_again) {
            ecad_widgets::style::apply(ctx);
            // The first frame is shown: reading every font file of the computer no longer keeps it waiting.
            ecad_canvas::fonts::ttf::list_installed_ahead();
        }
    }

    /// The app is exiting normally: put what is left in the file, export a final snapshot if enabled and a project is open.
    pub fn on_exit(&mut self) {
        let _ = self.write_last();
        self.agent_reply_last();
        if self.files.snapshots.is_some() && self.project_open() {
            let _ = self.export_snapshot("exit");
        }
        // Lets go of the file as closing the project does. The window has asked already when that would lose work.
        self.close_project();
        self.wait_for_plc();
        self.settle_pictures();
        self.settle_results();
        self.agent.shut_down();
    }

    /// Open History with `seq` selected (the Agent panel's "Older changes are in History").
    pub fn open_history_at(&mut self, seq: u64) {
        let Some(p) = self.project.clone() else { return };
        let Ok(branch) = p.read(&mut self.cad.session, |p, _| ecad_engine::history::current(p)) else { return };
        self.open_card(crate::shell::cards::Card::History);
        self.panel.history.selected = Some(crate::history::panel::Sel { branch, seq, kind: ecad_file::history::NodeKind::Fork, name: None });
    }

    /// Bring the Project panel's copy up to date: one change-count comparison per frame, the rows
    /// read again only when it moved (or the project changed). A busy project keeps the copy.
    pub fn refresh_panel(&mut self) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            if self.panel.rows().is_empty() && self.panel.active.is_none() {
                return;
            }
            self.panel.clear();
            self.dialogs.preview = None;
            return;
        };
        let serial = self.seen.project_serial;
        // Terminals' Properties edits a picked strip as a device, so the device list is kept there too.
        // So do Connectors, Terminal list and I/O list for the device of a row, and PLC for a picked node and its head device;
        // Calculations names loads by tag.
        let terminals = self.table_shown().is_some()
            && matches!(
                self.shell.lists,
                crate::shell::ListsView::TerminalBlocks
                    | crate::shell::ListsView::Connectors
                    | crate::shell::ListsView::TerminalList
                    | crate::shell::ListsView::IoList
                    | crate::shell::ListsView::Plc
                    | crate::shell::ListsView::Power
            );
        let devices_shown = self.panel.tab == crate::pages::project_panel::Tab::Devices || self.lists_shows_devices() || terminals;
        let selection = if devices_shown { self.cad.session.selection() } else { Vec::new() };
        let panel = &mut self.panel;
        let panel_revision = &mut self.branch.panel_revision;
        let _ = p.read(&mut self.cad.session, |p, _| {
            panel.active = p.active_page();
            // An issued revision opened read-only: its pages, under its bar.
            match &p.display.revision_view {
                Some(rv) => {
                    if *panel_revision != Some(rv.id) {
                        panel.set_tree(ecad_engine::tree_rows(&rv.doc, |_| false));
                        panel.revision = Some(rv.bar.clone().unwrap_or_else(|| crate::settings::sheets::revision_bar(&rv.rev, &rv.date)));
                        *panel_revision = Some(rv.id);
                    }
                    if panel.tab == crate::pages::project_panel::Tab::History {
                        panel.history.sync(serial, p);
                    }
                    return;
                }
                None if panel_revision.is_some() => {
                    *panel_revision = None;
                    panel.revision = None;
                    panel.set_tree(p.tree_rows());
                }
                None => {}
            }
            // Update map: the tree is re-read only when its version moved (pages added, removed,
            // renamed or moved, page properties, folder ops, a page becoming (un)available).
            panel.sync(serial, p.page_list_version(), || Some(p.tree_rows()));
            // Folder start numbers and the panel layout pages, when anything changed.
            if panel.starts_at != Some(p.change_count()) {
                let doc = p.ledger.document();
                panel.starts = ecad_electrical::pages::page_types::starts(doc);
                // The page of a fitted plate is deleted by itself, like a drawn page.
                let layouts = doc.pages().iter().filter(|(_, x)| x.kind.plate().is_none());
                panel.layouts = layouts.filter_map(|(pg, x)| Some((*pg, x.kind.enclosure()?))).collect();
                panel.starts_at = Some(p.change_count());
            }
            // Every report's sheets (each a row of the Book) and the one shown, when the project, the page list, the shown
            // sheet or the report models move. Page numbers go by the reports as they were last brought up to date.
            let models = p.last_reports().map(|o| o.rows.build_id);
            let key = (p.change_count(), p.page_list_version(), p.active_page(), p.active_page().map_or(0, |pg| p.shown_sheet(pg).0), models);
            if panel.sheets_at != Some(key) {
                let doc = p.ledger.document();
                let book = ecad_model::document::book::Book::of(doc);
                let reports = doc
                    .page_order()
                    .iter()
                    .filter(|pg| ecad_electrical::pages::generated::kind_of(doc, **pg).is_some())
                    .map(|pg| (*pg, ecad_electrical::pages::generated::sheet_numbers(doc, book, *pg, p.last_reports())))
                    .filter(|(_, n)| n.len() > 1)
                    .collect();
                panel.set_reports(reports);
                let sheets = match p.active_page() {
                    Some(pg) if ecad_electrical::pages::generated::kind_of(doc, pg).is_some() => {
                        let book = ecad_model::document::book::Book::of(doc);
                        let numbers = ecad_electrical::pages::generated::sheet_numbers(doc, book, pg, p.last_reports());
                        crate::pages::project_panel::Sheets { page: Some(pg), shown: p.shown_sheet(pg).0, numbers }
                    }
                    _ => crate::pages::project_panel::Sheets::default(),
                };
                panel.set_sheets(sheets);
                panel.sheets_at = Some(key);
            }
            // The Devices tab's copy, only while it is shown: rebuilt once, then refreshed only for
            // the devices a change touched.
            if devices_shown {
                panel.devices.sync(serial, p);
                panel.devices.sync_panel(serial, p);
                // Symbols selected on the page select their rows.
                panel.devices.follow(p, &selection);
            }
            // The History tab's copy, only while it is shown (its own update map).
            if panel.tab == crate::pages::project_panel::Tab::History {
                panel.history.sync(serial, p);
            }
        });
        if self.builds_inline {
            self.follow_lists();
        }
        self.panel.previewed = self.dialogs.preview.as_ref().map(|v| v.page);
    }

    /// What follows an edit, once a frame and in a frame after it: the edit's own frame draws its page and no more.
    pub(crate) fn follow_edits(&mut self, ctx: &egui::Context) {
        if self.builds_inline {
            return;
        }
        let Some(p) = self.project.clone() else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let now = Some((self.seen.project_serial, count));
        if self.seen.followed != now {
            self.seen.followed = now;
            ctx.request_repaint();
            return;
        }
        self.follow_lists();
        // A build off the thread is looked at again shortly.
        if p.read(&mut self.cad.session, |p, _| p.warm.running()).is_ok_and(|n| n > 0) {
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
        if p.read(&mut self.cad.session, |p, _| p.texts_are_behind()).unwrap_or(false) {
            ctx.request_repaint();
        }
    }

    /// Bring what is shown up to date with the project: the Checks list and its count take in the rows that changed (its
    /// first build runs on the background pool), and a page, a preview or a list drawn from the reports on screen has them
    /// worked out again there. A list of Lists follows in [`App::refresh_reports`].
    pub fn follow_lists(&mut self) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else { return };
        let (inline, serial) = (self.builds_inline, self.seen.project_serial);
        let previewed = self.dialogs.preview.as_ref().map(|v| v.page);
        let number = std::mem::take(&mut self.seen.bom_number_shown);
        let checks = &mut self.panel.checks;
        let _ = p.configure(&mut self.cad.session, |p| {
            p.warm.inline = inline;
            checks.building = !p.pump_checks();
            let listed = std::mem::take(&mut checks.on_screen) && ecad_electrical::checks::follow_reports(p.ledger.document());
            let behind = |page: Option<PageId>| page.is_some_and(|page| p.page_behind(page));
            if number || listed || behind(p.active_page()) || behind(previewed) {
                p.pump_reports();
            }
            p.catch_up();
            while inline && p.texts_are_behind() {
                p.catch_up();
            }
            if !checks.building {
                checks.sync(serial, p);
            }
        });
        p.follow_reports(&mut self.cad.session, false);
    }

    /// What the panel's header shows.
    pub(crate) fn header(&mut self) -> Header {
        match self.status() {
            Some(s) => {
                let mut warnings = Vec::new();
                if s.sample {
                    warnings.push(tr!("shell.app.sample_open_to_look").to_string());
                } else if let Some(r) = &s.file.read_only {
                    warnings.push(tr!("shell.app.read_only_r_use_save_as", r = r.to_string()));
                }
                if s.file.unconfirmed {
                    warnings.push(tr!("shell.app.last_save_not_confirmed_durable_save").to_string());
                }
                let info = self.branch_info();
                let mut status = status_line(&s);
                let branch = info.as_ref().filter(|b| b.count > 1).map(|b| b.name.clone());
                if let Some(b) = &branch {
                    status = tr!("shell.app.branch_b_status", b = b.to_string(), status = status.to_string());
                }
                Header {
                    snapshots: self.files.snapshots.is_some(),
                    name: Some(s.name.clone()),
                    status,
                    read_only: s.file.read_only.is_some(),
                    sample: s.sample,
                    warnings,
                    note: NOTE,
                    branch,
                    branch_bar: info.as_ref().and_then(|b| b.bar.clone()),
                    parent: info.as_ref().and_then(|b| b.parent.clone()),
                    release: self.release_badge(),
                }
            }
            None => Header { note: NOTE, snapshots: self.files.snapshots.is_some(), ..Header::default() },
        }
    }

    /// The branch facts, read again only after a switch or a branch action.
    pub fn branch_info(&mut self) -> Option<BranchInfo> {
        let key = (self.seen.project_serial, self.branch.rev);
        if let Some((k, v)) = &self.branch.info
            && *k == key
        {
            return v.clone();
        }
        let p = self.project.clone()?;
        let info = p
            .read(&mut self.cad.session, |p, _| {
                use ecad_engine::history;
                let Some(v) = p.storage.file.project() else {
                    return BranchInfo { name: "main".into(), count: 1, bar: None, parent: None, release_line: true };
                };
                let rec = v.branch_record().clone();
                let rows = history::branch_rows(p).unwrap_or_default();
                let parent = rec.parent;
                let parent_name = parent.and_then(|id| rows.iter().find(|(i, _)| *i == id)).map(|(_, b)| b.name.clone());
                let bar = parent.zip(rec.fork_point.as_ref()).map(|(pid, f)| {
                    let named = history::named_points(p, pid).unwrap_or_default();
                    let from = named.iter().find(|n| n.branch == pid && n.seq == f.seq).map_or_else(
                        || {
                            tr!(
                                "shell.app.parent_name_step_seq",
                                parent_name = (parent_name.clone().unwrap_or_default()).to_string(),
                                seq = f.seq.to_string()
                            )
                        },
                        |n| n.name.clone(),
                    );
                    tr!("shell.app.branch_name_from_from", name = rec.name.to_string(), from = from.to_string())
                });
                BranchInfo { name: rec.name.clone(), count: rows.len(), bar, parent: parent_name, release_line: rec.release_line }
            })
            .ok();
        self.branch.info = Some((key, info.clone()));
        info
    }

    /// The one refresh path for branch actions, clicked or typed: when the
    /// project's branch-action count or the branch shown moved, the title, branch bar, Revisions
    /// and History are read again; after a switch, every copy rebuilds once as on open and a
    /// preview closes. One integer and one ID compared per frame otherwise.
    pub fn sync_branch(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let Ok(now) = p.read(&mut self.cad.session, |p, _| (p.branch_gen(), p.storage.file.project().map(|v| v.branch().hex()))) else { return };
        let Some(seen) = self.branch.seen.replace(now.clone()) else { return };
        if seen == now {
            return;
        }
        self.branch.rev += 1;
        self.panel.history.invalidate();
        if seen.1 != now.1 {
            self.seen.project_serial += 1;
            self.dialogs.preview = None;
            self.panel.devices.invalidate();
            self.panel.checks.invalidate();
            self.panel.history.selected = None;
        }
        if self.dialogs.revisions.is_some() {
            self.open_revisions();
        }
    }

    /// Shows the colours of wires as the open project's libraries have them.
    fn sync_colours(&mut self) {
        if let Some(p) = self.project.as_ref() {
            // A project that is not read keeps the colours of the frame before.
            let _ = p.read(&mut self.cad.session, |p, _| crate::wires::colour::follow(p.ledger.document()));
        } else {
            crate::wires::colour::follow(ecad_engine::project::no_project());
        }
    }

    /// Keep the interface scale with the shell's remembered state: the first frame applies the
    /// stored scale through the page view's option, which the UI runtime applies; after
    /// that a change made with Ctrl+= or Ctrl+- (its keyboard zoom)
    /// is stored.
    fn sync_interface_scale(&mut self) {
        let stored = crate::shell::state::usable_scale(self.shell.state.interface_scale);
        let scale = match self.seen.interface_scale {
            None => stored,
            Some(seen) => {
                let now = self.cad.options.interface_scale;
                if (now - seen).abs() < f32::EPSILON {
                    return;
                }
                crate::shell::state::usable_scale(now)
            }
        };
        self.shell.state.interface_scale = scale;
        self.cad.options.interface_scale = scale;
        self.seen.interface_scale = Some(scale);
    }

    /// The window title now ([`window_title`]).
    pub fn window_title(&mut self) -> String {
        let name = self.status().map(|s| s.name);
        let info = if name.is_some() { self.branch_info() } else { None };
        window_title(name.as_deref(), info.as_ref())
    }

    /// Keep the window title in step with the project's name and the branch shown; sent only
    /// when it changes.
    pub(crate) fn sync_title(&mut self, ctx: &egui::Context) {
        let title = self.window_title();
        if title != self.seen.title_sent {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.seen.title_sent = title;
        }
    }
}
