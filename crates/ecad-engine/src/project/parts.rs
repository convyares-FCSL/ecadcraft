//! The groups of a [`Project`](super::Project)'s session state, each a field of it: the file side,
//! the display, the change counts, the frame, the indexes read from the log, the prompts'
//! defaults, the desktop app's asks and the caller.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use ecad_canvas::doc::Drawing;
use ecad_model::{Author, CableId, PageId, Pt};

use super::{Change, MemoryStore, Persistence};

/// The project's file side: where it is saved and what opening reported.
pub struct Storage {
    /// The Save As under way; before the file for the same reason as the writes.
    pub(super) save_as: super::save_as::SaveAs,
    /// The writes that put the work in the file by themselves. Before it, so that it is dropped before the file's lock.
    pub(super) autosave: super::autosave::Autosave,
    /// The check of the file's history beside the open project; before the file for the same reason.
    pub(super) history_check: super::history_check::Running,
    /// The day's copy of the file; before the file for the same reason.
    pub(super) daily_copy: super::daily_copy::Copying,
    /// The test-only project file in memory (`Persistence::TestStore`).
    pub store: MemoryStore,
    /// The recovery journal's writer thread. Before the file: it writes what it was sent while the file's lock is held.
    pub(super) journal: super::journal::Link,
    /// The project's file on disk (`Persistence::File`).
    pub file: ecad_file::binding::Binding,
    /// What opening reported, when the project was opened from a file on disk or from the test
    /// store.
    pub open_report: Option<ecad_file::Report>,
    /// The file opened was one of an older release.
    pub updated: Option<ecad_file::disk::Updated>,
    /// How Save behaves; see [`Persistence`].
    pub persistence: Persistence,
    /// The head right after the project was created, opened or shown on another branch: with no persistence or a
    /// read-only file, only what came after it is in memory alone.
    pub(super) baseline: u64,
    /// Points `DocState::saved` away from the drawing while the project is unsaved.
    pub(super) unsaved_marker: Arc<Drawing>,
    /// The images its drawings hold.
    pub(crate) images: crate::images::draw::Held,
    /// This machine's exchange folder of the link to a 3D program, where the commands of [`crate::from_3d`] find a panel's drawing. The
    /// program that opens the project sets it; none when a project is made or opened, and those commands then say so.
    pub exchange_folder: Option<crate::underlay::exchange_folder::Folder>,
    /// What the window and the command that updates a panel from 3D pass each other.
    pub from_3d: crate::from_3d::Handover,
    /// Whether what opening found can be said in passing: changes put back from the journal, or another window that has
    /// the project open.
    pub open_plain: bool,
    /// The step each branch was at when this session first showed it.
    pub(super) started: std::collections::BTreeMap<ecad_file::schema::BranchId, u64>,
}

/// What a page can show beside the drawing itself.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Extras {
    /// Show Hidden Text: the hidden derived texts, dimmed. Never printed.
    pub hidden_text: bool,
    /// Wire order: the place of each device in the order its net is wired in. Printed while it is on.
    pub wire_order: bool,
    /// The page is for paper, a file or a picture, never edited: a line that turns at a T ends where it turns. A page in the
    /// window keeps the whole line, which edits read, with its last piece covered.
    pub finished: bool,
}

/// What this session shows: never in the ledger or the file, never a transaction.
pub struct Display {
    /// Cables shown in fan view; every other cable is traditional.
    pub views: BTreeSet<CableId>,
    /// The sheet the pages are shown on (paper or dark, `canvassheet`): the colours the page
    /// window is projected in and the overlay marks are drawn in. A viewing preference of this
    /// session, per project; a print is projected for paper whatever it is. Paper when a project
    /// is opened.
    pub sheet: &'static ecad_model::palette::Sheet,
    /// What the pages show beside the drawing. Not undoable. Nothing when a project is opened.
    pub extras: Extras,
    /// The connection points' rings over the page (View ▸ Points). Display only, never printed. On when a
    /// project is opened.
    pub show_points: bool,
    /// How far, in millimetres, a symbol placed by hand looks for points to be wired to in line; `None` when it joins
    /// nothing. The user's own setting, which the window hands over; `None` when a project is opened.
    pub join_in_line: Option<f64>,
    /// Where this user's cable views are remembered ([`crate::cables::views::Settings`]).
    pub view_settings: crate::cables::views::Settings,
    /// The libraries of this computer, to place from.
    pub libraries: std::sync::Arc<crate::libraries::Shelf>,
    /// Whether [`crate::cables::views::NOT_REMEMBERED`] was said in this session.
    pub(crate) said_not_remembered: bool,
    /// The page shown in the page window, if any.
    pub(super) active: Option<PageId>,
    /// Each page's view as the user left it.
    pub(super) page_views: HashMap<PageId, ecad_canvas::View>,
    /// The sheet (0-based) each generated page of several sheets shows in the page window; the
    /// first when not set. Display only, like the views; clamped to the page's sheets when drawn.
    pub(super) sheets: HashMap<PageId, usize>,
    /// The Checks tab's go-to ring: page, point and the row's severity, until the next change.
    pub goto_ring: Option<(PageId, Pt, ecad_electrical::checks::Severity)>,
    /// What Show has picked out over the pages (`showonpage`), until it is turned off. Display only, never printed.
    pub shown: Option<crate::pointer::shown::Shown>,
    /// The circuit being tried ([`crate::simulation`]), until it is stopped. While there is one nothing of the project changes.
    pub(crate) trial: Option<Box<crate::simulation::Trial>>,
    /// What the trials work a PLC through, which outlives each of them.
    pub(crate) plc: crate::simulation::plc::Line,
    /// The revision opened read-only. [`super::Project::show_past`] opens one.
    pub revision_view: Option<crate::pages::commands::sheets::RevisionView>,
    /// It is a sample, open to look at only ([`crate::samples`]).
    pub sample: bool,
    /// The revisions Compare holds, while it is open.
    pub comparison: Option<crate::history::compare::Comparison>,
    /// Closing the page window leaves the project open with no active page instead of closing the
    /// project. Off by default (tests, MCP); the desktop app turns it on and off again while it
    /// closes the project or quits, so work that closing would lose is always asked about.
    pub keep_open: bool,
}

/// The change log and the counts that say what could differ since a copy was read.
pub struct Counts {
    /// The last [`CHANGE_LOG`](super::changes::CHANGE_LOG) changes, oldest first.
    pub(super) changes: std::collections::VecDeque<Change>,
    /// Number of the last change (0: none yet).
    pub(super) change_count: u64,
    /// Bumped whenever a page row could differ ([`super::Project::page_list_version`]).
    pub(super) page_list_version: u64,
    /// Counts branch actions (create, rename, switch, archive, reopen), however they were run:
    /// what shows the branch (title, bar, Revisions, History) refreshes when it moves.
    pub(super) branch_gen: u64,
    /// How many times a frame was worked out again (tests and bench: only when it can differ).
    pub frame_builds: u64,
    /// Check rows gone through to say what the agent's last command left ([`Project::moved_checks`]).
    pub checks_compared: usize,
    /// How many times a page in the window was projected again after a change or a view switch
    /// ([`super::Project::refresh_page`]; tests: a commit that touched another page projects
    /// nothing).
    pub projections: u64,
    /// What the changes took so far, by part (the load benchmark prints them).
    pub spent: Spent,
}

/// The parts of what a change costs beyond the edit itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Spent {
    /// What each kept view noted and updated, in the command.
    pub views: std::time::Duration,
    /// The change handed to the journal's thread, in the command.
    pub journal: std::time::Duration,
    /// The page drawn again, in the command.
    pub page: std::time::Duration,
    /// Checks, rating and power caught up with, after the command.
    pub checks: std::time::Duration,
}

/// The active page's frame as last drawn, and whether the drawing is pending a revision.
pub struct FrameCache {
    /// The page, the sheet shown and their frame's parts. What it showed is the frame view's
    /// (`ecad_electrical::views::FrameView`), whose update map sets `stale`.
    pub(super) drawn: Option<(PageId, usize, Arc<Vec<crate::pages::frame::Part>>)>,
    /// An effect of the frame's update map was committed since the frame was drawn.
    pub(super) stale: bool,
    /// Which build of the report models, and for a cover which change, the page was drawn with
    /// ([`super::Project::follow_reports`]).
    pub(super) models: (Option<u64>, u64),
    /// Whether the drawing changed since the newest issued revision, and the day, as the frame shows them; worked
    /// out on first use and after every change.
    pub as_of: ecad_electrical::pages::frames::AsOf,
    pub(super) pending_known: bool,
}

/// What is read from the log as it grows; rebuilt on a branch switch.
pub(crate) struct Indexes {
    /// The highest number each tag prefix has had.
    pub(crate) tag_high: ecad_electrical::devices::tags::TagHigh,
    /// The use index of the project's list of functions and locations.
    pub(crate) designation_uses: ecad_electrical::locations::designations::Uses,
    /// The page a symbol is being placed on, filed by where its things are.
    pub(crate) facing: crate::wires::in_line::KeptPage<ecad_electrical::wires::facing::Around>,
    /// The page a wire is being drawn on: what it keeps clear of.
    pub(crate) obstacles: crate::wires::in_line::KeptPage<ecad_electrical::wires::router::Obstacles>,
}

/// What a connector being built is given besides the answers to the prompts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectorChoice {
    /// What its pins carry, by pin name.
    pub descriptions: std::collections::BTreeMap<String, String>,
    /// The pieces to buy with each half.
    pub parts: std::collections::BTreeSet<(ecad_model::objects::parts::Half, ecad_electrical::defaults::connectors::ConnectorPiece)>,
    /// The saved type it starts from.
    pub from: Option<SavedType>,
    /// That type's pieces not wanted, by their number from 1.
    pub leave_out: BTreeSet<usize>,
    /// The name to save it under as a type, and whether it takes the place of the one of that name: what the form's
    /// [`SAVE_TYPE`] asks for.
    pub save: Option<(String, bool)>,
}

/// The answer that saves the connector being built as a type ([`ConnectorChoice::save`]) and leaves the form where it is. It is
/// the builder's, not one of the words the prompt offers: a running form commits its own edits, and nothing beside it may.
pub const SAVE_TYPE: &str = "SaveType";

/// The saved connector type a connector is built from, as the builder shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedType {
    pub id: ecad_model::StyleRef,
    pub name: String,
    pub pins: Vec<String>,
    /// The pieces it brings, in order.
    pub pieces: Vec<SavedPiece>,
}

/// One piece a saved connector type brings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedPiece {
    /// The half it is for; none: the connector as a whole.
    pub half: Option<ecad_model::objects::parts::Half>,
    /// Its description, manufacturer and number.
    pub name: String,
    /// The piece the builder ticks that it is, if it is one.
    pub piece: Option<ecad_electrical::defaults::connectors::ConnectorPiece>,
}

/// What this session's prompts offer as their defaults, per project (a window and an agent
/// session in one process keep their own).
#[derive(Default)]
pub struct Defaults {
    /// What the last placement placed (starter, device).
    pub(crate) last_placed: Option<ecad_electrical::commands::run::LastPlaced>,
    /// The last continuation name placed.
    pub(crate) last_continuation: Option<String>,
    /// The last caption given, Caption Continuations' default.
    pub(crate) last_caption: Option<String>,
    /// The Wire tool's potential for new wires; `None` is `auto`. A name the project has no potential of is added with the
    /// wire.
    pub wire_potential: Option<String>,
    /// The type, colour and size the Wire tool gives new wires by hand.
    pub wire_by_hand: ecad_electrical::wires::by_hand::ByHand,
    /// What Multi-wire draws next.
    pub multi: crate::wires::multi::Choice,
    /// The potentials picked for its wires, and what they are given by hand.
    pub multi_given: crate::wires::multi::Given,
    /// The spacing the set begun takes from what it starts on.
    pub multi_taken: Option<f64>,
    /// What the connector builder's table and ticks say of the connector being placed; taken by the first placement.
    pub connector: ConnectorChoice,
    /// What the PLC tool puts down next.
    pub plc: crate::plc::next::Choice,
    /// What the single-line tools put down next.
    pub single_line: crate::single_line::next::Choice,
    /// What Terminal places next.
    pub terminals: crate::terminal_strips::next::Choice,
    /// What Add Reference makes next, and its first end while the other is chosen.
    pub reference: crate::references::next::Choice,
    /// What the Location Box tool asks of the box drawn.
    pub location_box: crate::locations::next::Choice,
    /// What Cable Slash asks of the cable drawn.
    pub cable: crate::cables::next::Choice,
    /// The Location Box tool draws a closed polyline (`true`) or a rectangle
    /// (`false`, the default): the drawing mode last chosen.
    pub(crate) box_polyline: bool,
}

/// What [`AppAsks::before_step`] is: the step on top, and whether it is to be undone.
pub type BeforeStep = Box<dyn FnMut(&ecad_model::Transaction, bool) -> Option<String> + Send>;

/// What a command asks of the desktop app, and the app's answers.
pub struct AppAsks {
    /// `reports` asked for the parts list (the desktop app shows it and clears this).
    pub open_reports: bool,
    /// `agentaccess` asked for this agent access preference (the desktop app applies it and
    /// clears this).
    pub agent_access_request: Option<crate::agent::access::Preference>,
    /// The desktop app's agent access state as `agentaccess` reports it (set by the desktop app).
    pub agent_access_status: Option<crate::agent::access::Status>,
    /// `agentsession` asked for this (the desktop app applies it and clears this).
    pub agent_session_request: Option<crate::agent::session::SessionRequest>,
    /// The agent session the desktop app shows, as `agentsession` reports it (set by the desktop app).
    pub agent_session_status: Option<crate::agent::session::SessionStatus>,
    /// Plain `u` across an issued revision stops and asks: set by the desktop app's
    /// confirmation, used by the next undo only.
    pub confirm_issue_undo: bool,
    /// The question an undo across an issue is waiting on, for the desktop app's popup.
    pub issue_undo_question: Option<String>,
    /// Plain `u` across a merge stops and asks: set by `undomerge`, used by the next undo only.
    pub confirm_merge_undo: bool,
    /// The question an undo across a merge is waiting on, for the desktop app's popup.
    pub merge_undo_question: Option<String>,
    /// Asked before a step is undone (`true`) or done again: its words refuse that, and nothing changes. The desktop app asks the
    /// person here about a step made on another screen; steps with a question of their own are not put to it.
    pub before_step: Option<BeforeStep>,
    /// The core the last edit to move one moved away from its cable, for the desktop app to say (it clears this).
    pub core_apart: Option<ecad_electrical::cables::apart::Apart>,
}

/// Who is calling, and what the call may record.
pub struct Caller {
    /// Who the project's edits, undos and redos are recorded as: [`Author::User`] by default,
    /// `Author::Agent(<client name>)` when an agent drives the session. A session setting, not
    /// part of the design: set it through [`crate::access::ProjectHandle::configure`].
    pub author: Author,
    /// How many transactions the command now running may record, when its caller caps them (an
    /// agent's call through MCP); `None` for no cap. Commands that write files check it before
    /// they write (a release), so nothing reaches the disk that the cap would take back.
    pub tx_budget: Option<usize>,
    /// Whether the generic command now running is a dry run: it answers what it would record and
    /// records nothing (an agent's `execute` with `dry_run`). Off by default.
    pub dry_run: bool,
    /// With `dry_run`: only the command's reply is wanted, not the ops nor what they change ([`crate::commands::would_answer`]).
    pub reply_only: bool,
    /// Who may change the project now, the person or an agent; whoever hosts the agents shares it.
    pub control: crate::agent::control::Control,
}
