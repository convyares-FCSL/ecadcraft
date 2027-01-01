//! The **History** tab of the Project panel: the branches; the changes of all of them, with a line for each branch from
//! where it left to where it came back ([`crate::history::lines`]); checkpoints and issued revisions; the actions of a
//! selected point, Show, Branch from here and Restore; and
//! the branch actions with their dialogs. Every write runs its history command with typed parameters, so a click
//! records exactly what the command does.
//!
//! Update map, from the project's change count, its unsaved count and the
//! actions run here:
//! - a commit or undo/redo on the branch shown: the Now row's label only, unless it named or
//!   unnamed a version, or was a merge or the undo or redo of one (then the graph is read again:
//!   branch, version and merge rows, one step per row of the page);
//! - Save: the Now row's label; a branch action or switch: the graph is read again;
//! - the details box: computed when a row is selected, kept until another is (history is
//!   immutable), except Now's, refreshed with the Now row;
//! - the lines, the days and the rows of Changes: worked out again after any of these and when a new day starts; the
//!   rows alone when a day, a month, a merged branch or a session is opened or closed. Only steps not read before are
//!   read, and of a step under a folded heading only the time;
//! - every other change: nothing.
//!
//! - Merge into the parent and Update from the parent open the merge dialog
//!   ([`crate::history::merge_dialog`]). A merged branch is one row of Changes until it is opened.
//! - The steps of Changes stand under a heading for each day and each month past ([`crate::history::days`]). The day of
//!   the step the person is on opens by itself, and so does that of a step selected from elsewhere. What is open is kept
//!   while the window is, not in the project.
//! - The graph reads one page of rows; scrolling to its end reads the next page.
//! - F2 (or double-click on the Branch list's name) renames the branch shown; a Now row's
//!   right-click offers switch, merge, update, rename and archive.
//! - Authors: every row carries its author, "You" for the person or the
//!   agent's name in the `agent` colour. In Changes, consecutive transactions by one agent
//!   form a **session group** ([`ecad_file::history::sessions`]) that collapses to one row; while that
//!   agent's bridge session is live the group offers Undo session (Undo session's plan and
//!   confirmation); after it ended its steps undo one by one as any others. The
//!   groups are made with the rows (the update map above), never per frame.

use crate::AppError;
use ecad_engine::history;
use ecad_engine::history::branches::{ArchivebranchParams, BranchParams, RenamebranchParams, ReopenbranchParams, SwitchbranchParams};
use ecad_engine::history::checkpoints::CheckpointParams;
use ecad_engine::history::points::{PointQuery, RestoreParams};
use ecad_engine::history::replies::PointinfoReply;
use ecad_file::history::{BranchRow, Graph, Node, NodeKind, PAGE, STEPS_PAGE, SessionGroup, Show, author_text, sessions_split};
use ecad_file::schema::{BranchId, BranchStatus};
use ecad_model::{Op, RecordedTx, TxKind};
use ecad_text_macros::tr;
use eframe::egui::{self, RichText, Sense, Stroke, pos2, vec2};

use crate::agent::last_write::LiveSession;
use crate::history::days::{Clock, day_words, month_words};
use crate::history::lines::{Day, Days, MAX_COLUMNS, Open, Piece, Plan, Row, What};
use crate::history::merge_dialog::MergeTarget;
use crate::pages::project_panel::{Action, ROW_H};

/// The indent of a row under a branch, past its lane.
const INDENT: f32 = 20.0;
/// The indent of a step's details, past its chip.
const STEP_INDENT: f32 = 28.0;
/// A branch row's height.
const BRANCH_ROW_H: f32 = 29.0;
/// A history entry's height: two lines.
const ENTRY_ROW_H: f32 = 46.0;
/// The middle of the first line's column, from the panel's edge, and how far apart the columns are.
const LINES_X: f32 = 10.0;
const COLUMN_W: f32 = 12.0;
/// The height the panel keeps for what is over and under Changes, when it has room for more than [`FIRST_CHANGES`].
const AROUND_CHANGES: f32 = 420.0;
/// The most changes to a page.
const MOST_CHANGES: usize = 24;
/// The list of changes, as its page is kept.
const CHANGES: &str = "ecad.history.changes";
/// A chip's size (an author's initials, a badge's height).
const CHIP: f32 = 22.0;
/// The current branch's tick.
const TICK: f32 = 10.0;

/// Stable ids (author ids): a session group's row (`history.session: claude · 14 changes ·
/// 20:31–20:44`), its Undo session button, and an author chip (`history.author: You`).
pub const SESSION_GROUP: &str = "history.session";
pub const UNDO_SESSION: &str = "history.undo_session";
pub const AUTHOR: &str = "history.author";
/// The person's author chip.
pub const YOU: &str = "You";

/// What the History tab asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Make this write; a refusal is shown in the tab.
    Run(Write),
    /// Ask `restore {…, preview: true}` for this point and open the Restore dialog with its question.
    AskRestore(PointQuery),
    /// Show the bound file's Save As (branches need a file).
    SaveAs,
    /// Show this point (`showpoint`).
    ShowPoint(PointQuery),
    /// Open the merge dialog for this merge.
    AskMerge(MergeTarget),
    /// Compare this issued revision with the drawing as it stands.
    Compare(String),
}

/// A write the History tab asks for: one history command each, with its parameters.
#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    /// `switchbranch`.
    Switch(SwitchbranchParams),
    /// `reopenbranch`.
    Reopen(ReopenbranchParams),
    /// `version`.
    Checkpoint(CheckpointParams),
    /// `branch`.
    Branch(BranchParams),
    /// `renamebranch`.
    Rename(RenamebranchParams),
    /// `archivebranch`.
    Archive(ArchivebranchParams),
    /// `restore`.
    Restore(RestoreParams),
}

impl Write {
    /// Show branch `branch` (its ID or name).
    pub fn switch(branch: String) -> Write {
        Write::Switch(SwitchbranchParams { branch })
    }

    /// Reopen archived branch `branch` (its ID), under its own name or `name`.
    pub fn reopen(branch: String, name: Option<String>) -> Write {
        Write::Reopen(ReopenbranchParams { branch, name })
    }
}

pub(crate) const NEW_BRANCH: &str = "New branch";
pub const NAME_THIS: &str = "Mark a checkpoint";
pub const OLDER: &str = "Show older checkpoints";
/// The fewest changes to a page (about 8, so the checkpoints stay in view).
pub const FIRST_CHANGES: usize = 8;
/// Why a checkpoint's Compare is off.
pub(crate) const COMPARE_ISSUED: &str = "Only an issued revision can be compared";

/// A selected row: a node of the graph, or a step of Changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sel {
    pub branch: BranchId,
    pub seq: u64,
    pub kind: NodeKind,
    pub name: Option<String>,
}

impl Sel {
    /// The point as a command names it: its branch and version, revision or step.
    pub fn params(&self) -> PointQuery {
        let branch = Some(self.branch.hex());
        match (self.kind, &self.name) {
            (NodeKind::Version, Some(n)) => PointQuery { branch, checkpoint: Some(n.clone()), ..PointQuery::default() },
            (NodeKind::Revision, Some(n)) => PointQuery { branch, revision: Some(n.clone()), ..PointQuery::default() },
            _ => PointQuery { branch, seq: Some(self.seq), ..PointQuery::default() },
        }
    }
}

/// A dialog of the tab.
#[derive(Debug, Clone, PartialEq)]
pub enum Dialog {
    NewVersion {
        name: String,
        description: String,
        error: Option<String>,
    },
    NewBranch {
        name: String,
        /// The point it starts at; none for the branch shown now.
        from: Option<PointQuery>,
        from_text: String,
        switch: bool,
        error: Option<String>,
    },
    Rename {
        branch: String,
        name: String,
        error: Option<String>,
    },
    Archive {
        branch: String,
        name: String,
    },
    Restore {
        params: PointQuery,
        question: String,
    },
    /// Reopen an archived branch whose name another open branch took, under a new name.
    Reopen {
        branch: String,
        old: String,
        name: String,
        error: Option<String>,
    },
}

/// The author chip's text: "You" for the person, the agent's name otherwise (no name
/// is stored for a person).
pub(crate) fn author_chip(agent: Option<&str>) -> &str {
    agent.unwrap_or(crate::text::label(YOU))
}

/// The tab's state.
#[derive(Debug, Default)]
pub struct HistoryPanel {
    pub show: Show,
    graph: Graph,
    /// Sections folded (every section folds).
    pub folded: std::collections::BTreeSet<&'static str>,
    /// Project serial, change count, unsaved count and head the copy was taken at.
    seen: Option<(u64, u64, u64, u64)>,
    /// Read the graph again on the next sync (after a branch action).
    dirty: bool,
    pub selected: Option<Sel>,
    details: Option<(Sel, Result<PointinfoReply, AppError>)>,
    /// The order and the columns of the lines, and the rows they stand beside.
    plan: Plan,
    rows: Vec<Row>,
    /// The columns the rows use.
    columns: usize,
    /// Work the rows out again on the next sync.
    rows_stale: bool,
    /// Steps read, without their ops, by branch and number: a step never changes.
    steps: std::collections::BTreeMap<(BranchId, u64), RecordedTx>,
    /// The day each step was made, by branch: read once, as a step never changes.
    days: Days,
    /// The project the steps are of.
    steps_of: Option<u64>,
    /// The person's clock and time zone.
    clock: Clock,
    /// The day the plan was made on.
    today: Day,
    /// The agents' sessions among the rows, by branch and newest step.
    sessions: std::collections::BTreeMap<(usize, u64), SessionGroup>,
    /// Sessions shown expanded, by branch and newest step.
    pub expanded: std::collections::BTreeSet<(BranchId, u64)>,
    /// The days, months and merged branches shown opened.
    pub open: Open,
    /// Where the person was when a day was last opened for it: the branch shown, the day of its newest step, and that
    /// step when it is a restore.
    here: Option<(BranchId, Day, Option<u64>)>,
    /// The step last selected whose day was opened for it.
    revealed: Option<Sel>,
    /// The row of the step selected, and the selection it was looked up for; `picked_stale` when the rows changed since.
    picked: Option<(Sel, Option<usize>)>,
    picked_stale: bool,
    /// The live agent session, kept from the Agent panel's record ([`crate::shell::app::App::history_agent_sync`]).
    pub live: Option<LiveSession>,
    /// Undo session was clicked on a group (run on the next frame).
    pub undo_session: bool,
    /// Where the window was clicked last: F2 is this panel's only while that is on it.
    pub(crate) clicked: Option<egui::Pos2>,
    pub dialog: Option<Dialog>,
    /// A refusal or note under the header.
    pub note: Option<String>,
    /// Defaults read with the graph: next version name, next branch name, the
    /// branch shown's name, whether the project has a version 2 file.
    defaults: (String, String, String, bool),
    /// Whether the branch shown has changed since this session first showed it.
    changed_since_open: bool,
    /// How many times the graph was read (tests: only when the update map says so).
    pub builds: u64,
    /// How many times the lines were worked out, and how many steps were read for them.
    pub lines_built: u64,
    pub steps_read: u64,
    /// How many steps only the time was read of.
    pub times_read: u64,
    /// Rows drawn in the last frame.
    pub rows_drawn: usize,
}

impl HistoryPanel {
    /// Read everything again on the next sync.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.dirty = true;
        self.details = None;
    }

    /// Go by `clock` from now on: the days are worked out again.
    pub fn set_clock(&mut self, clock: Clock) {
        self.clock = clock;
        self.steps_of = None;
        self.invalidate();
    }

    /// The rows of Changes, with the lines beside them (tests).
    pub fn lines(&self) -> (&Plan, &[Row]) {
        (&self.plan, &self.rows)
    }

    /// The graph copy (tests).
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// The agents' sessions among the rows, the newest first (tests).
    pub fn sessions(&self) -> Vec<&SessionGroup> {
        self.rows.iter().filter_map(|r| if let What::Session { last, .. } = r.what { self.sessions.get(&(r.branch, last)) } else { None }).collect()
    }

    /// Bring the copy up to date (the update map above). Reads only.
    pub fn sync(&mut self, serial: u64, p: &ecad_engine::Project) {
        if self.steps_of != Some(serial) {
            self.steps.clear();
            self.days.clear();
            self.open = Open { page: STEPS_PAGE, ..Open::default() };
            self.here = None;
            self.revealed = None;
            self.steps_of = Some(serial);
            self.rows_stale = true;
        }
        let today = Some(self.clock.today());
        if self.today != today {
            self.today = today;
            let lines = std::mem::take(&mut self.plan).branches;
            self.replan(p, lines);
        }
        let key = (serial, p.change_count(), p.unsaved_transactions(), p.ledger.head());
        let Some(seen) = self.seen else {
            self.rebuild(p, key);
            return;
        };
        if seen != key || self.dirty {
            let versions_moved = self.dirty
                || seen.0 != key.0
                || (seen.3 < key.3
                    && (seen.3 + 1..=key.3).any(|s| {
                        p.ledger.transaction(s).is_some_and(|t| {
                            t.ops.iter().any(|o| matches!(o, Op::NameVersion { .. } | Op::UnnameVersion { .. }))
                                || matches!(p.ledger.first_kind(t), Ok(ecad_model::TxKind::Merge { .. }))
                        })
                    }));
            if versions_moved {
                self.rebuild(p, key);
            } else {
                self.refresh_now(p, key);
            }
        }
        self.changed_since_open = self.graph.current.and_then(|b| p.session_start(b)).is_some_and(|at| p.ledger.head() > at);
        self.sync_details(p);
        if self.revealed != self.selected {
            self.revealed.clone_from(&self.selected);
            if let Some(s) = self.selected.as_ref().filter(|s| s.kind == NodeKind::Fork) {
                self.rows_stale |= self.plan.reveal(s.branch, s.seq, &mut self.open);
            }
        }
        if std::mem::take(&mut self.rows_stale) {
            self.sync_rows(p);
        }
    }

    fn rebuild(&mut self, p: &ecad_engine::Project, key: (u64, u64, u64, u64)) {
        match history::graph(p, self.show) {
            Ok(g) => {
                self.graph = g;
                self.note = None;
            }
            Err(e) => self.unread(&e.to_string()),
        }
        match history::lines::lines(p, self.show.archived) {
            Ok(lines) => self.replan(p, lines),
            Err(e) => self.unread(&e.to_string()),
        }
        self.builds += 1;
        self.dirty = false;
        self.seen = Some(key);
        self.defaults = (
            history::checkpoints::default_checkpoint_name(p),
            history::checkpoints::default_branch_name(p),
            history::current_name(p),
            p.storage.file.project().is_some(),
        );
        // A selection that no longer exists is dropped.
        if let Some(s) = &self.selected
            && !self.graph.nodes.iter().any(|n| n.branch == s.branch && n.seq == s.seq && n.kind == s.kind)
            && !matches!(s.kind, NodeKind::Fork)
        {
            self.selected = None;
        }
        if self.details.as_ref().is_some_and(|(s, _)| s.kind == NodeKind::Now) {
            self.details = None;
        }
    }

    /// Say that the history, or a part of it, could not be read.
    fn unread(&mut self, why: &str) {
        self.note = Some(tr!("history.panel.could_not_be_read", why = why.to_string()));
    }

    /// Only the branch shown's Now row and the defaults change (one integer, a label).
    fn refresh_now(&mut self, p: &ecad_engine::Project, key: (u64, u64, u64, u64)) {
        let cur = self.graph.current;
        let head = p.ledger.head();
        let name = history::current_name(p);
        if let Some(n) = self.graph.nodes.iter_mut().find(|n| Some(n.branch) == cur && n.kind == NodeKind::Now) {
            n.seq = head;
            n.label = tr!("history.panel.now_name", name = name.to_string());
            if let Some(t) = p.ledger.transaction(head) {
                n.time_ms = t.time_ms;
                n.author = author_text(&t.author);
            }
        }
        if let Some(b) = self.graph.branches.iter_mut().find(|b| b.current) {
            b.head = head;
            b.unsaved = p.unsaved_transactions();
        }
        // A save moves no line.
        if self.plan.branches.iter().any(|b| b.current && b.head != head) {
            let mut lines = std::mem::take(&mut self.plan).branches;
            if let Some(b) = lines.iter_mut().find(|b| b.current) {
                b.head = head;
            }
            self.replan(p, lines);
        }
        self.seen = Some(key);
        if self.details.as_ref().is_some_and(|(s, _)| s.kind == NodeKind::Now) {
            self.details = None;
        }
        if let Some(s) = &mut self.selected
            && s.kind == NodeKind::Now
            && Some(s.branch) == cur
        {
            s.seq = head;
        }
    }

    /// Work out the order, the days and the columns of `lines`, and open the day of the step the person is on when they
    /// came to it.
    fn replan(&mut self, p: &ecad_engine::Project, lines: Vec<history::lines::BranchLine>) {
        for b in &lines {
            let known = self.days.entry(b.id).or_default();
            let from = known.len() as u64 + 1;
            if from > b.head {
                continue;
            }
            match history::times(p, b.id, from, b.head) {
                Ok(times) => {
                    self.times_read += times.len() as u64;
                    for (seq, ms) in times {
                        let at = usize::try_from(seq).unwrap_or(usize::MAX).saturating_sub(1);
                        // A step that is missing has no day of its own.
                        known.resize(at.max(known.len()), None);
                        known.push(ms.map(|ms| self.clock.day(ms)));
                    }
                }
                Err(e) => self.note = Some(tr!("history.panel.could_not_be_read", why = e.to_string())),
            }
        }
        self.plan = Plan::of(lines, &self.days, self.today);
        self.rows_stale = true;
        let Some(branch) = self.plan.branches.iter().find(|b| b.current).map(|b| b.id) else { return };
        let restored = p.ledger.transaction(p.ledger.head()).filter(|t| matches!(t.kind, TxKind::Restore)).map(|t| t.seq);
        let day = self.plan.day_of(branch).flatten();
        // The last day with steps is open from the start.
        let newest = self.here.is_none().then(|| self.plan.newest_day()).flatten();
        let came = self.here.is_none_or(|(b, d, r)| (b, d) != (branch, day) || (restored.is_some() && r != restored));
        self.here = Some((branch, day, restored));
        for day in newest.into_iter().chain(came.then_some(day)) {
            self.open.days.insert(day);
            self.open.months.extend(self.plan.month(day));
        }
        if came {
            self.plan.reveal(branch, p.ledger.head(), &mut self.open);
        }
    }

    fn sync_details(&mut self, p: &ecad_engine::Project) {
        let Some(sel) = self.selected.clone() else {
            self.details = None;
            return;
        };
        if self.details.as_ref().is_some_and(|(s, _)| *s == sel) {
            return;
        }
        let v = history::points::point(p, &sel.params()).map_err(AppError::from).and_then(|mut pt| {
            pt.kind = sel.kind;
            if let Some(n) = &sel.name {
                pt.title = if sel.kind == NodeKind::Version { tr!("history.panel.checkpoint_n", n = n.to_string()) } else { n.clone() };
            }
            history::points::point_info(p, &pt).map_err(AppError::from)
        });
        self.details = Some((sel, v));
    }

    /// Work out the rows of Changes, reading the steps they show that were not read before.
    fn sync_rows(&mut self, p: &ecad_engine::Project) {
        let plan = std::mem::take(&mut self.plan);
        let id = |b: usize| plan.branches.get(b).map(|x| x.id);
        let mut sessions = std::collections::BTreeMap::new();
        let open = std::mem::take(&mut self.open);
        let rows = plan.rows(&open, |b, hi, lo| {
            let Some(branch) = id(b) else { return Vec::new() };
            self.read_steps(p, branch, hi, lo);
            let log: Vec<RecordedTx> = (lo..=hi).rev().filter_map(|s| self.steps.get(&(branch, s)).cloned()).collect();
            let owned = self.live.as_ref().map(|l| &l.owned);
            let mut parts = Vec::new();
            for g in sessions_split(&log, |id| owned.is_some_and(|o| o.contains(id))) {
                let (Some(first), Some(last)) = (g.seqs.last().copied(), g.seqs.first().copied()) else { continue };
                let open = g.is_session().then(|| self.expanded.contains(&(branch, last)));
                if open.is_some() {
                    sessions.insert((b, last), g);
                }
                parts.push((last, first, open));
            }
            parts
        });
        // A merge's own step says who merged and when.
        for r in &rows {
            if let (Some(branch), What::Merge { seq, .. } | What::Step { seq }) = (id(r.branch), &r.what) {
                self.read_steps(p, branch, *seq, *seq);
            }
        }
        let columns = |r: &Row| r.pieces.iter().map(Piece::column).chain(r.column).chain(r.dots.iter().map(|d| d.0)).max();
        self.columns = rows.iter().filter_map(columns).max().map_or(1, |c| c + 1);
        self.open = open;
        self.sessions = sessions;
        self.plan = plan;
        self.rows = rows;
        self.picked_stale = true;
        self.lines_built += 1;
    }

    /// Read the steps `hi..=lo` of `branch` that were not read before.
    fn read_steps(&mut self, p: &ecad_engine::Project, branch: BranchId, hi: u64, lo: u64) {
        let mut missing = (lo..=hi).filter(|s| !self.steps.contains_key(&(branch, *s)));
        let Some(first) = missing.next() else { return };
        let last = missing.next_back().unwrap_or(first);
        match history::steps(p, branch, Some(last + 1), last + 1 - first) {
            Ok(read) => {
                self.steps_read += read.len() as u64;
                self.steps.extend(read.into_iter().map(|t| ((branch, t.seq), RecordedTx { ops: Vec::new(), ..t })));
            }
            Err(e) => self.unread(&e.to_string()),
        }
    }

    /// The panel's contents, top to bottom: the pending revision, the agent
    /// while one is connected, Branches, Changes and Versions, each folding, then a short footer.
    /// `writable`: a project that can be changed; `read_only`: its file cannot be written.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool, read_only: bool, header: &crate::pages::project_panel::Header) -> Vec<Action> {
        let mut out = Vec::new();
        let (_, next_branch, cur_name, has_file) = self.defaults.clone();
        let s = ecad_widgets::SHELL;
        let r = ui.max_rect();
        // F2 renames the branch shown, when the panel was clicked last.
        let f2 = self.clicked.is_some_and(|at| r.contains(at)) && ui.input(|i| i.key_pressed(egui::Key::F2)) && self.dialog.is_none();
        if writable
            && f2
            && let Some(b) = self.graph.branches.iter().find(|b| b.current && b.fork.is_some()).cloned()
        {
            self.dialog = Some(Dialog::Rename { branch: b.id.hex(), name: b.name.clone(), error: None });
        }
        if let Some(n) = self.note.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(n).small().color(ecad_widgets::color(s.text_2)));
                if header.sample {
                    if ui.small_button(tr!("shell.app.use_this_sample")).clicked() {
                        out.push(Action::UseSample);
                    }
                } else if (!has_file || read_only) && ui.small_button(tr!("history.panel.save_as")).clicked() {
                    out.push(Action::History(Do::SaveAs));
                }
            });
        }
        let body_h = ui.available_height().max(ROW_H * 4.0);
        let mut drawn = 0;
        egui::ScrollArea::vertical().id_salt("ecad.history.body").max_height(body_h).auto_shrink([false, false]).show(ui, |ui| {
            // Rows are as wide as the panel (the content never widens it).
            ui.set_max_width(r.width());
            ui.spacing_mut().item_spacing.y = 0.0;
            self.revision_card(ui, header, &mut out);
            drawn += self.branches(ui, writable, has_file, &cur_name, &next_branch, &mut out);
            drawn += self.changes(ui, writable, body_h, &mut out);
            drawn += self.checkpoints(ui, writable, &mut out);
        });
        self.rows_drawn = drawn;
        self.dialogs(ui, &cur_name, &mut out);
        out
    }

    /// Mark a checkpoint of now: asks for its name (the card's "…" menu).
    pub fn mark_checkpoint(&mut self) {
        let next = self.defaults.0.clone();
        self.dialog = Some(Dialog::NewVersion { name: next, description: String::new(), error: None });
    }

    /// What the History card's "…" menu offers for Compare: its words (with the last revision) and,
    /// with none issued, why it is off.
    pub fn compare_words(&self) -> (String, Option<&'static str>) {
        let last = self.graph.nodes.iter().find(|n| n.kind == NodeKind::Revision);
        let words = last.map_or_else(
            || tr!("history.panel.compare").to_string(),
            |l| tr!("history.panel.compare_with_label", label = crate::text::label(&l.label).to_string()),
        );
        (words, last.is_none().then_some(tr!("shell.compare.nothing_issued")))
    }

    /// The pending revision: `Rev D*` with a pending chip and Release, after which revision, and the
    /// checks' verdict. Compare is in the card's "…" menu.
    fn revision_card(&mut self, ui: &mut egui::Ui, header: &crate::pages::project_panel::Header, out: &mut Vec<Action>) {
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let last = self.graph.nodes.iter().find(|n| n.kind == NodeKind::Revision).cloned();
        egui::Frame::NONE.inner_margin(egui::Margin { left: 4, right: 4, top: 6, bottom: 10 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let Some((rev, checks)) = &header.release else {
                ui.label(RichText::new(tr!("history.panel.no_revision_pending")).color(c(s.text_2)));
                return;
            };
            // `Rev C*`, a pending chip, and Release at the right, on one row.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let title = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::TITLE);
                ui.label(RichText::new(tr!("history.panel.rev")).font(title.clone()).color(c(s.text)));
                ui.label(RichText::new(format!("{rev}*")).font(title).color(c(s.provisional)));
                ui.add_space(ecad_widgets::tokens::space::S);
                ui.add(ecad_widgets::prim::Chip::new(tr!("history.panel.pending")));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let release = tr!("history.panel.release_rev", rev = rev.to_string());
                    if ui.add(ecad_widgets::prim::Button::new(&release).kind(ecad_widgets::prim::Kind::Primary).small()).clicked() {
                        out.push(Action::Release);
                    }
                });
            });
            if let Some(l) = &last {
                let after =
                    tr!("history.panel.after_label_today", label = crate::text::label(&l.label).to_string(), today = self.clock.short(l.time_ms));
                ui.label(RichText::new(after).small().color(c(s.text_3)));
            }
            let verdict = match checks {
                None => tr!("history.panel.checks_run_at_release").to_string(),
                Some((0, 0)) => tr!("history.panel.no_problems_ready_to_release").to_string(),
                Some((0, w)) => tr!("history.panel.n_warning_to_look_at", n = *w as u64),
                Some((e, _)) => tr!("history.panel.n_error_stops_a_full_release", n = *e as u64),
            };
            ui.label(RichText::new(verdict).small().color(c(s.text_2)));
            // Compare is in the card's "…" menu ([`Self::compare_words`]).
        });
        separator(ui);
    }

    /// A folding section's header: chevron, title, and an action at the right (`None`: none).
    /// Returns (open, action clicked).
    fn section(&mut self, ui: &mut egui::Ui, key: &'static str, title: &str, action: Option<(&str, bool)>) -> (bool, bool) {
        let mut open = !self.folded.contains(key);
        let name = tr!("history.panel.section_title", title = title.to_string());
        let mut header = ecad_widgets::prim::SectionHeader::new(&mut open, title).name(&name);
        if let Some((label, enabled)) = action {
            header = header.action(label, enabled);
        }
        let r = header.show_with_action(ui);
        if r.header.clicked() && !r.action {
            if open {
                self.folded.remove(key);
            } else {
                self.folded.insert(key);
            }
        }
        (!self.folded.contains(key), r.action)
    }

    /// Branches: the branch shown first ("you are here"), the other open branches with how far
    /// ahead they are and Merge, merged and archived ones greyed. Double-click switches; a row's
    /// right-click offers switch, merge, update, rename and archive. Returns the rows drawn.
    #[allow(clippy::too_many_arguments)]
    fn branches(&mut self, ui: &mut egui::Ui, writable: bool, has_file: bool, cur_name: &str, next_branch: &str, out: &mut Vec<Action>) -> usize {
        let (open, new) =
            self.section(ui, "branches", tr!("developer.debugger.branches"), writable.then_some((crate::text::label(NEW_BRANCH), true)));
        if new {
            if has_file {
                self.dialog = Some(Dialog::NewBranch {
                    name: next_branch.to_string(),
                    from: None,
                    from_text: tr!("history.panel.cur_name_now", cur_name = cur_name.to_string()),
                    switch: true,
                    error: None,
                });
            } else {
                self.note = Some(tr!("history.panel.branches_live_in_the_project_file").into());
            }
        }
        if !open {
            separator(ui);
            return 0;
        }
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let mut rows = self.graph.branches.clone();
        rows.sort_by_key(|b| (!b.current, b.status != BranchStatus::Open, b.fork.is_some()));
        let mut menu: Option<Action> = None;
        for b in &rows {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), BRANCH_ROW_H), Sense::click());
            let p = ui.painter_at(rect);
            let y = rect.center().y;
            let live = b.status == BranchStatus::Open;
            if b.current {
                ecad_widgets::prim::picked(&p, rect, 0.0);
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, c(s.hover));
            }
            // The colour of its line in Changes.
            let lane = self.plan.branches.iter().position(|x| x.id == b.id).map_or(c(s.text_3), |i| self.colour(i));
            p.line_segment(
                [pos2(rect.left() + 10.0, y - 7.0), pos2(rect.left() + 10.0, y + 7.0)],
                Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, lane),
            );
            p.circle_filled(pos2(rect.left() + 10.0, y - 7.0), 2.0, lane);
            let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
            let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
            let ink = if live { c(s.text) } else { c(s.text_3) };
            let name = p.text(pos2(rect.left() + 24.0, y), egui::Align2::LEFT_CENTER, &b.name, font.clone(), ink);
            let sub = if b.current {
                tr!("history.panel.you_are_here").to_string()
            } else if !live {
                format!("{} {}", if b.status == BranchStatus::Merged { "merged" } else { "archived" }, self.clock.short(b.created_ms))
            } else {
                // A branch numbers its own steps from 1, so its head is how many it has made.
                let ahead = if b.fork.is_some() { b.head } else { 0 };
                tr!("history.panel.ahead_ahead", ahead = ahead.to_string())
            };
            p.text(pos2(name.right() + 8.0, y), egui::Align2::LEFT_CENTER, sub, small, c(s.text_3));
            let label = tr!("history.panel.branch_name", name = b.name.to_string());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, b.current, &label));
            if b.current {
                let tick = egui::Rect::from_center_size(pos2(rect.right() - 12.0, y), egui::Vec2::splat(TICK));
                crate::shell::glyphs::tick(&p, tick, c(s.accent_text));
            } else if live && writable {
                let r = egui::Rect::from_min_max(pos2(rect.right() - 54.0, rect.top() + 3.0), pos2(rect.right() - 2.0, rect.bottom() - 3.0));
                let merge_label = tr!("history.panel.merge_name", name = b.name.to_string());
                let m = crate::shell::bar::hit(ui, r, &merge_label, false, false, true);
                ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, tr!("agent.busy.merge"), font, c(s.text));
                if m.clicked() {
                    out.push(Action::History(Do::AskMerge(MergeTarget::new(b.id.hex(), None))));
                }
            }
            if resp.double_clicked() && !b.current && live {
                out.push(Action::History(Do::Run(Write::switch(b.id.hex()))));
            }
            resp.context_menu(|ui| {
                if let Some(a) = self.now_menu(ui, Some(b), writable) {
                    menu = Some(a);
                }
            });
        }
        if let Some(a) = menu {
            out.push(a);
        }
        // Merged and archived branches are listed on request.
        ui.horizontal(|ui| {
            ui.add_space(INDENT);
            if ecad_widgets::prim::Checkbox::new(&mut self.show.archived, tr!("history.panel.show_merged_and_archived")).show(ui).changed() {
                self.invalidate();
            }
        });
        separator(ui);
        rows.len()
    }

    /// Changes: the steps of every branch under their days, newest first, a page at a time, with the branches' lines down the left. A
    /// merged branch is one row until it is opened, and so is an agent's session. Selecting a change marks it on the page
    /// and offers Show, Branch from here and Restore. Returns the rows drawn.
    fn changes(&mut self, ui: &mut egui::Ui, writable: bool, body_h: f32, out: &mut Vec<Action>) -> usize {
        use ecad_widgets::paging::{self, LongLists, Pager};
        let (open, _) = self.section(ui, "changes", tr!("history.panel.changes"), None);
        if !open {
            separator(ui);
            return 0;
        }
        if writable && self.changed_since_open {
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                let b = ui.small_button(tr!("history.panel.back_to_the_start_of_this_session"));
                if b.on_hover_text(tr!("history.panel.a_new_step_that_undo_takes_back")).clicked() {
                    out.push(Action::History(Do::AskRestore(PointQuery { opened: Some(true), ..PointQuery::default() })));
                }
            });
            ui.add_space(ecad_widgets::tokens::space::XS);
        }
        let count = self.rows.len();
        let per = (((body_h - AROUND_CHANGES) / ENTRY_ROW_H).floor().max(0.0) as usize).clamp(FIRST_CHANGES, MOST_CHANGES);
        let id = egui::Id::unique(CHANGES);
        // A step selected elsewhere turns to its page.
        let jump = self.look_up_picked();
        let picked = self.picked.as_ref().and_then(|(_, row)| *row);
        let mut drawn = 0;
        if LongLists::shown(ui.ctx()) == LongLists::Scroll && count > per {
            let size = vec2(ui.available_width(), per as f32 * ENTRY_ROW_H);
            ui.allocate_ui(size, |ui| {
                ui.set_max_height(size.y);
                paging::list(ui, id, count, ENTRY_ROW_H, jump, |ui, i| {
                    drawn += 1;
                    self.change_row(ui, i, writable, out);
                });
            });
            if picked.is_some() {
                self.point_actions(ui, self.words_x(), writable, out);
            }
        } else {
            let mut pager = Pager::new(count, per, paging::page(ui.ctx(), id));
            if let Some(row) = jump {
                pager.page = pager.page_of(row);
            }
            let over = egui::Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), per as f32 * ENTRY_ROW_H));
            pager.page = pager.page.saturating_add_signed(paging::page_keys(ui, over, false)).min(pager.pages - 1);
            paging::set_page(ui.ctx(), id, pager.page);
            for i in pager.rows(count) {
                drawn += 1;
                self.change_row(ui, i, writable, out);
                if picked == Some(i) {
                    let top = ui.cursor().top();
                    self.point_actions(ui, self.words_x(), writable, out);
                    self.paint_past(ui, i, top..=ui.cursor().top());
                }
            }
            if pager.pages > 1 {
                paging::bar(ui, id, pager);
            }
        }
        if count == 0 {
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                ui.label(RichText::new(tr!("history.panel.no_changes_yet")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
            });
        }
        separator(ui);
        drawn
    }

    /// Find the row of the step selected, when the selection or the rows changed. Returns it when the selection is new.
    fn look_up_picked(&mut self) -> Option<usize> {
        let Some(sel) = self.selected.as_ref().filter(|s| s.kind == NodeKind::Fork) else {
            self.picked = None;
            return None;
        };
        let same = self.picked.as_ref().is_some_and(|(s, _)| s == sel);
        if same && !self.picked_stale {
            return None;
        }
        let row = self.rows.iter().position(|r| match r.what {
            What::Step { seq } | What::Merge { seq, .. } => seq == sel.seq && self.plan.branches.get(r.branch).is_some_and(|b| b.id == sel.branch),
            _ => false,
        });
        self.picked = Some((sel.clone(), row));
        self.picked_stale = false;
        // The rows moving under a selection leaves the page the person is on.
        row.filter(|_| !same)
    }

    /// The colour of branch `i`'s line: main's is the accent, the others go by their column, so two side by side differ.
    fn colour(&self, i: usize) -> egui::Color32 {
        let s = ecad_widgets::SHELL;
        let others = [s.warning, s.cable, s.connect, s.provisional, s.ok];
        let column = self.plan.columns.get(i).copied().unwrap_or(0);
        ecad_widgets::color(column.checked_sub(1).and_then(|c| others.get(c % others.len())).copied().unwrap_or(s.accent))
    }

    /// The lines of a row, then its dot, or the dots of what is folded into it: filled and ringed where the person is.
    fn paint_lines(&self, ui: &egui::Ui, rect: egui::Rect, row: &Row) {
        let p = &ui.painter_at(rect);
        let x = |column: usize| rect.left() + LINES_X + column as f32 * COLUMN_W;
        let (top, mid, foot) = (rect.top(), rect.center().y, rect.bottom());
        let dot = row.column.map(|c| pos2(x(c), mid));
        let bend = |from: egui::Pos2, to: egui::Pos2, branch: usize| {
            let h = (to.y - from.y) * 0.6;
            let points = [from, pos2(from.x, from.y + h), pos2(to.x, to.y - h), to];
            p.add(egui::epaint::CubicBezierShape::from_points_stroke(points, false, egui::Color32::TRANSPARENT, self.line_stroke(branch)));
        };
        for piece in &row.pieces {
            match *piece {
                Piece::Down { column, branch, upper, lower } => {
                    let (a, b) = (if upper { top } else { mid }, if lower { foot } else { mid });
                    p.line_segment([pos2(x(column), a), pos2(x(column), b)], self.line_stroke(branch));
                }
                Piece::Joins { column, branch, into } => {
                    if into < MAX_COLUMNS {
                        bend(pos2(x(into), mid), pos2(x(column), foot), branch);
                    }
                }
                Piece::Leaves { column, branch, to } => {
                    if to < MAX_COLUMNS {
                        bend(pos2(x(column), top), pos2(x(to), mid), branch);
                    }
                }
                Piece::Tip { column, branch, from } => {
                    if from < MAX_COLUMNS {
                        let end = pos2(x(column), top + (mid - top) * 0.4);
                        bend(end, pos2(x(from), mid), branch);
                        crate::shell::glyphs::lane_dot(p, end, self.colour(branch), ecad_widgets::color(ecad_widgets::SHELL.panel));
                    }
                }
                Piece::Loop { column, branch, from } => {
                    if from < MAX_COLUMNS {
                        let (from, out, half) = (x(from), pos2(x(column), mid), (mid - top) * 0.7);
                        bend(pos2(from, mid - half), out, branch);
                        bend(out, pos2(from, mid + half), branch);
                    }
                }
            }
        }
        let mark = |d: egui::Pos2, branch: usize, here: bool| {
            let panel = ecad_widgets::color(ecad_widgets::SHELL.panel);
            if here {
                p.circle_filled(d, 6.0, panel);
                p.circle_filled(d, 5.0, self.colour(branch));
            } else {
                crate::shell::glyphs::lane_dot(p, d, self.colour(branch), panel);
            }
        };
        if matches!(row.what, What::Month { .. } | What::Day { .. } | What::Earlier { .. }) {
            for (column, branch) in &row.dots {
                let current = self.plan.branches.get(*branch).is_some_and(|b| b.current);
                mark(pos2(x(*column), mid), *branch, row.here && current);
            }
            return;
        }
        let Some(d) = dot else {
            // Past the last column drawn: its branch has no line.
            let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
            p.text(pos2(x(MAX_COLUMNS), mid), egui::Align2::CENTER_CENTER, "\u{bb}", font, self.colour(row.branch));
            return;
        };
        mark(d, row.branch, row.here);
    }

    /// The heading of a day or a month, or the rest of a long day: a click opens or folds it, or shows more of the day.
    fn heading_row(&mut self, ui: &mut egui::Ui, row: &Row) {
        let (title, steps, open) = match row.what {
            What::Month { month, steps, open } => (month_words(month), steps, Some(open)),
            What::Day { day, steps, open } => (day_words(day, self.clock.today()), steps, Some(open)),
            What::Earlier { steps, .. } => (tr!("history.panel.show_earlier_changes").to_string(), steps, None),
            _ => return,
        };
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::click());
        let p = ui.painter_at(rect);
        if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, 0.0, c(s.hover));
        }
        self.paint_lines(ui, rect, row);
        let left = rect.left() + self.words_x() + CHIP / 2.0;
        if let Some(open) = open {
            let icon = if open { ecad_widgets::Icon::ChevronDown } else { ecad_widgets::Icon::ChevronRight };
            let at = egui::Rect::from_center_size(pos2(left, rect.center().y), egui::Vec2::splat(ecad_widgets::tokens::size::ICON));
            ecad_widgets::icons::paint(&p, at, icon, c(s.text_2));
        }
        let count = crate::text::plural_id("history.row.steps", steps, &[("n", steps.to_string())]);
        let label = format!("{title}, {count}");
        resp.widget_info(|| egui::WidgetInfo {
            current_text_value: open.map(|o| if o { tr!("history.row.opened") } else { tr!("history.row.folded") }.to_string()),
            ..egui::WidgetInfo::labeled(egui::Role::Button, true, &label)
        });
        let x = left + CHIP / 2.0 + 8.0;
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
        let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let title = crate::pages::project_panel::cut_text(ui, &title, &font, (rect.right() - x - 4.0).max(0.0));
        p.text(pos2(x, rect.top() + 14.0), egui::Align2::LEFT_CENTER, title, font, if open.is_some() { c(s.text) } else { c(s.accent_text) });
        let mut under = x;
        if row.here {
            let here = tr!("history.panel.you_are_here");
            under = p.text(pos2(x, rect.top() + 32.0), egui::Align2::LEFT_CENTER, here, small.clone(), c(s.accent_text)).right() + 6.0;
        }
        p.text(pos2(under, rect.top() + 32.0), egui::Align2::LEFT_CENTER, count, small, c(s.text_3));
        if !resp.clicked() {
            return;
        }
        match row.what {
            What::Month { month, .. } => {
                if !self.open.months.remove(&month) {
                    self.open.months.insert(month);
                }
            }
            What::Day { day, .. } => {
                if !self.open.days.remove(&day) {
                    self.open.days.insert(day);
                }
            }
            What::Earlier { day, .. } => {
                self.open.shown.insert(day, self.open.limit(day) + STEPS_PAGE);
            }
            _ => {}
        }
        self.rows_stale = true;
    }

    /// The words of a step: its label, as an undo or a redo where it is one (its step keeps the label of the change it
    /// takes back or makes again).
    fn step_words(t: &RecordedTx) -> String {
        let label = crate::history::words::step(&t.label);
        match t.kind {
            TxKind::Undo { .. } => tr!("history.panel.undo_label", label = label),
            TxKind::Redo { .. } => tr!("history.panel.redo_label", label = label),
            _ => label,
        }
    }

    /// Row `i` of Changes. A click selects its step; on a merged branch it opens or closes it as well. A branch's own row
    /// has the branch's menu, and a double-click switches to it.
    fn change_row(&mut self, ui: &mut egui::Ui, i: usize, writable: bool, out: &mut Vec<Action>) {
        let Some(row) = self.rows.get(i).cloned() else { return };
        if matches!(row.what, What::Month { .. } | What::Day { .. } | What::Earlier { .. }) {
            self.heading_row(ui, &row);
            return;
        }
        let Some((branch, name)) = self.plan.branches.get(row.branch).map(|b| (b.id, b.name.clone())) else { return };
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        if let What::Session { last, open, .. } = row.what {
            let Some(g) = self.sessions.get(&(row.branch, last)).cloned() else { return };
            let live = self.group_is_live(&g);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::hover());
            self.paint_lines(ui, rect, &row);
            let inner = rect.with_min_x(rect.left() + self.words_x());
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::left_to_right(egui::Align::Center)));
            let (toggle, undo) = group_row(&mut child, &g, open, live, &self.span_words(&g, row.day));
            if toggle {
                if !self.expanded.remove(&(branch, last)) {
                    self.expanded.insert((branch, last));
                }
                self.rows_stale = true;
            }
            self.undo_session |= undo;
            return;
        }
        let picked = self.picked.as_ref().is_some_and(|(_, r)| *r == Some(i));
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::click());
        let p = ui.painter_at(rect);
        if picked {
            ecad_widgets::prim::picked(&p, rect, 0.0);
        } else if resp.hovered() || resp.has_focus() {
            p.rect_filled(rect, 0.0, c(s.hover));
        }
        self.paint_lines(ui, rect, &row);
        let left = rect.left() + self.words_x() + CHIP / 2.0;
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
        let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let (title, under, ink, label, x) = match &row.what {
            What::Fork { child } => {
                let Some(b) = self.plan.branches.get(*child).cloned() else { return };
                let title = tr!("history.row.branch_starts_here", name = b.name.clone());
                let under = tr!("history.row.from_branch", name = name.clone());
                resp.context_menu(|ui| {
                    let at = self.graph.branches.iter().find(|x| x.id == b.id).cloned();
                    out.extend(self.now_menu(ui, at.as_ref(), writable));
                });
                if resp.double_clicked() && !b.current && b.status == BranchStatus::Open {
                    out.push(Action::History(Do::Run(Write::switch(b.id.hex()))));
                }
                (title.clone(), under, self.colour(*child), title, left - CHIP / 2.0)
            }
            What::Step { seq } | What::Merge { seq, .. } => {
                let t = self.steps.get(&(branch, *seq));
                let agent = t.and_then(|t| match &t.author {
                    ecad_model::Author::Agent(n) => Some(n.as_str()),
                    ecad_model::Author::User => None,
                });
                let chip = egui::Rect::from_center_size(pos2(left, rect.center().y), egui::Vec2::splat(CHIP));
                author_mark(ui, &p, chip, agent, (branch, *seq));
                let time = self.clock.under(t.and_then(|t| t.time_ms), row.day);
                let words = t.map(Self::step_words).unwrap_or_default();
                let (title, under) = match &row.what {
                    What::Merge { source, steps, open, .. } => {
                        let source = self.plan.branches.get(*source).map(|b| b.name.clone()).unwrap_or_default();
                        let icon = if *open { ecad_widgets::Icon::ChevronDown } else { ecad_widgets::Icon::ChevronRight };
                        let size = ecad_widgets::tokens::size::ICON;
                        let at = egui::Rect::from_center_size(pos2(rect.right() - size, rect.center().y), egui::Vec2::splat(size));
                        ecad_widgets::icons::paint(&p, at, icon, c(s.text_2));
                        let count = crate::text::plural_id("history.row.steps", *steps, &[("n", steps.to_string())]);
                        (tr!("history.row.merged_branch", name = source), format!("{count} \u{b7} {time}"))
                    }
                    _ => (words, format!("{time} \u{b7} {name}")),
                };
                let label = tr!("history.panel.step_seq_label", seq = seq.to_string(), label = title.clone());
                (title, under, c(s.text), label, chip.right() + 8.0)
            }
            _ => return,
        };
        let opened = match &row.what {
            What::Merge { open, .. } => Some(*open),
            _ => None,
        };
        resp.widget_info(|| {
            let info = egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label);
            egui::WidgetInfo {
                current_text_value: opened.map(|o| if o { tr!("history.row.opened") } else { tr!("history.row.folded") }.to_string()),
                ..info
            }
        });
        let resp = resp.on_hover_text(&title);
        let right = if opened.is_some() { ecad_widgets::tokens::size::ICON * 2.0 } else { 4.0 };
        let room = (rect.right() - x - right).max(0.0);
        let title = crate::pages::project_panel::cut_text(ui, &title, &font, room);
        p.text(pos2(x, rect.top() + 14.0), egui::Align2::LEFT_CENTER, title, font, ink);
        let mut under_x = x;
        if row.here {
            let here =
                p.text(pos2(x, rect.top() + 32.0), egui::Align2::LEFT_CENTER, tr!("history.panel.you_are_here"), small.clone(), c(s.accent_text));
            under_x = here.right() + 6.0;
        }
        let under = crate::pages::project_panel::cut_text(ui, &under, &small, (rect.right() - under_x - right).max(0.0));
        p.text(pos2(under_x, rect.top() + 32.0), egui::Align2::LEFT_CENTER, under, small, c(s.text_3));
        if !resp.clicked() {
            return;
        }
        let (What::Step { seq } | What::Merge { seq, .. }) = row.what else { return };
        let sel = Sel { branch, seq, kind: NodeKind::Fork, name: None };
        if opened.is_some() {
            if !self.open.merges.remove(&(branch, seq)) {
                self.open.merges.insert((branch, seq));
            }
            self.rows_stale = true;
            self.selected = Some(sel);
        } else {
            self.selected = if self.selected.as_ref() == Some(&sel) { None } else { Some(sel) };
        }
        self.details = None;
    }

    /// Revisions and checkpoints: named checkpoints and issued revisions, newest first, each with Compare (an
    /// issued revision's); Mark a checkpoint is in the card's "…" menu ([`Self::mark_checkpoint`]). Returns the
    /// rows drawn.
    fn checkpoints(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<Action>) -> usize {
        let (open, _) = self.section(ui, "versions", tr!("history.panel.checkpoints_title"), None);
        if !open {
            return 0;
        }
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let nodes: Vec<Node> = self.graph.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Version | NodeKind::Revision)).cloned().collect();
        let mut drawn = 0;
        for n in &nodes {
            drawn += 1;
            let sel = Sel { branch: n.branch, seq: n.seq, kind: n.kind, name: n.name.clone() };
            let picked = self.selected.as_ref() == Some(&sel);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::click());
            let p = ui.painter_at(rect);
            if picked {
                ecad_widgets::prim::picked(&p, rect, 0.0);
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, c(s.hover));
            }
            p.circle_filled(pos2(rect.left() + 10.0, rect.top() + 15.0), 3.5, c(s.accent_text));
            let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
            let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
            let title = match n.kind {
                NodeKind::Revision => tr!("history.panel.label_released", label = n.label.to_string()),
                _ => n.label.clone(),
            };
            let cmp = egui::Rect::from_min_max(pos2(rect.right() - 66.0, rect.top() + 6.0), pos2(rect.right() - 2.0, rect.top() + 26.0));
            let room = (cmp.left() - rect.left() - 28.0).max(0.0);
            let title = crate::pages::project_panel::cut_text(ui, &title, &font, room);
            p.text(pos2(rect.left() + 22.0, rect.top() + 15.0), egui::Align2::LEFT_CENTER, title, font.clone(), c(s.text));
            let mut when = self.clock.short(n.time_ms);
            if n.kind == NodeKind::Revision {
                when.push_str(" \u{b7} locked");
            }
            p.text(pos2(rect.left() + 22.0, rect.top() + 33.0), egui::Align2::LEFT_CENTER, when, small, c(s.text_3));
            let label = self.version_label(n);
            let resp = resp.on_hover_text(self.clock.full(n.time_ms));
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
            let issued = n.kind == NodeKind::Revision;
            let mut compare = crate::shell::bar::hit(ui, cmp, &tr!("history.panel.compare_label", label = n.label.to_string()), false, issued, false);
            if !issued {
                compare = compare.on_hover_text(crate::text::label(COMPARE_ISSUED));
            }
            if issued && compare.clicked() {
                let shown = n.name.as_deref().unwrap_or(&n.label);
                out.push(Action::History(Do::Compare(shown.strip_prefix("Rev ").unwrap_or(shown).to_string())));
            }
            ui.painter().text(
                cmp.center(),
                egui::Align2::CENTER_CENTER,
                tr!("history.panel.compare"),
                font,
                crate::shell::bar::ink(false, issued, false),
            );
            if resp.double_clicked() {
                out.push(Action::History(Do::ShowPoint(sel.params())));
            }
            if resp.clicked() {
                self.selected = Some(sel.clone());
            }
            if picked {
                self.point_actions(ui, STEP_INDENT, writable, out);
            }
        }
        // The graph is read a page at a time: the next page on request.
        if self.graph.more {
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                let more = ui.add(egui::Label::new(RichText::new(crate::text::label(OLDER)).color(c(s.accent_text))).sense(Sense::click()));
                more.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(OLDER)));
                if more.clicked() {
                    self.show.limit = self.graph.nodes.len() + PAGE;
                    self.invalidate();
                }
            });
        }
        if nodes.is_empty() {
            ui.horizontal_top(|ui| {
                ui.add_space(INDENT);
                let words = RichText::new(tr!("history.panel.mark_a_checkpoint_to_come_back")).small().color(c(s.text_3));
                ui.add(egui::Label::new(words).wrap());
            });
        }
        drawn
    }

    /// A version's or revision's accessible label (`Version Before change on main`).
    fn version_label(&self, n: &Node) -> String {
        let b = self.graph.branches.iter().find(|b| b.id == n.branch).map_or("main", |b| b.name.as_str());
        match n.kind {
            NodeKind::Revision => {
                tr!("history.panel.label_on_b_time_ms", label = n.label.to_string(), b = b.to_string(), time_ms = self.clock.full(n.time_ms))
            }
            _ => tr!("history.panel.checkpoint_label_on_b", label = n.label.to_string(), b = b.to_string()),
        }
    }

    /// How far from the panel's edge the words of a change without a chip start: past the lines.
    fn words_x(&self) -> f32 {
        LINES_X + self.columns.saturating_sub(1) as f32 * COLUMN_W + 24.0 - CHIP / 2.0
    }

    /// Carry the lines that leave the foot of row `i` on over the actions under it.
    fn paint_past(&self, ui: &egui::Ui, i: usize, y: std::ops::RangeInclusive<f32>) {
        for piece in self.rows.get(i).into_iter().flat_map(|r| &r.pieces) {
            if let Piece::Down { column, branch, lower: true, .. } | Piece::Joins { column, branch, .. } = *piece {
                let x = ui.max_rect().left() + LINES_X + column as f32 * COLUMN_W;
                ui.painter().line_segment([pos2(x, *y.start()), pos2(x, *y.end())], self.line_stroke(branch));
            }
        }
    }

    /// A branch's line: thicker for the branch shown.
    fn line_stroke(&self, branch: usize) -> Stroke {
        use ecad_widgets::tokens::line::{CURRENT_BAR_PX, EMPHASIS_PX};
        let current = self.plan.branches.get(branch).is_some_and(|b| b.current);
        Stroke::new(if current { CURRENT_BAR_PX } else { EMPHASIS_PX }, self.colour(branch))
    }

    /// The selected point's actions, under its row and `indent` in: Show, Branch from here, Restore, Reopen.
    fn point_actions(&mut self, ui: &mut egui::Ui, indent: f32, writable: bool, out: &mut Vec<Action>) {
        let Some((sel, v)) = self.details.clone() else { return };
        let info = match v {
            Ok(info) => info,
            Err(e) => {
                ui.label(RichText::new(e.to_string()).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_2)));
                return;
            }
        };
        let title = info.title;
        let restore_here = info.restore;
        let branch_row = self.graph.branches.iter().find(|b| b.id == sel.branch).cloned();
        let closed = branch_row.as_ref().is_some_and(|b| b.status != BranchStatus::Open);
        // Every line of buttons starts past the lines, also when they wrap.
        let room = egui::Rect::from_min_max(pos2(ui.max_rect().left() + indent, ui.cursor().top()), ui.max_rect().right_bottom());
        ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::Vec2::splat(ecad_widgets::tokens::space::XS);
                let show = ui.add(ecad_widgets::prim::Button::new(tr!("checks.panel.show_2")).small());
                ecad_widgets::prim::author_id(&show, "ecad.history.show");
                if show.clicked() {
                    out.push(Action::History(Do::ShowPoint(sel.params())));
                }
                if writable
                    && self.defaults.3
                    && with_id(ui.add(ecad_widgets::prim::Button::new(tr!("history.panel.branch_from_here")).small()), "ecad.history.branchfrom")
                        .clicked()
                {
                    let from_text = format!("{} · {}", branch_row.as_ref().map_or("main", |b| b.name.as_str()), title);
                    self.dialog =
                        Some(Dialog::NewBranch { name: self.defaults.1.clone(), from: Some(sel.params()), from_text, switch: true, error: None });
                }
                if writable
                    && restore_here
                    && sel.kind != NodeKind::Now
                    && with_id(ui.add(ecad_widgets::prim::Button::new(tr!("history.panel.restore")).small()), "ecad.history.restore").clicked()
                {
                    out.push(Action::History(Do::AskRestore(sel.params())));
                }
                if closed
                    && writable
                    && with_id(ui.add(ecad_widgets::prim::Button::new(tr!("history.panel.reopen_branch")).small()), "ecad.history.reopen").clicked()
                {
                    let name = branch_row.as_ref().map(|b| b.name.clone()).unwrap_or_default();
                    match self.free_name(sel.branch, &name) {
                        // Another open branch has its name: offer the next free one (never a dead end).
                        Some(free) => self.dialog = Some(Dialog::Reopen { branch: sel.branch.hex(), old: name, name: free, error: None }),
                        None => out.push(Action::History(Do::Run(Write::reopen(sel.branch.hex(), None)))),
                    }
                }
            });
        });
        ui.add_space(ecad_widgets::tokens::space::XS);
    }

    /// `None` when no other open branch has `name`; else the next free `name (n)`.
    fn free_name(&self, branch: BranchId, name: &str) -> Option<String> {
        let taken = |n: &str| self.graph.branches.iter().any(|b| b.id != branch && b.status == BranchStatus::Open && b.name.eq_ignore_ascii_case(n));
        if !taken(name) {
            return None;
        }
        (2..).map(|n| format!("{name} ({n})")).find(|n| !taken(n))
    }

    /// The right-click menu of a branch's Now row: switch, merge into the parent, update from
    /// the parent (the branch shown), rename and archive.
    fn now_menu(&mut self, ui: &mut egui::Ui, row: Option<&BranchRow>, writable: bool) -> Option<Action> {
        let b = row?;
        let mut out = None;
        if !b.current && b.status == BranchStatus::Open && ui.button(tr!("history.panel.switch_to_name", name = b.name.to_string())).clicked() {
            out = Some(Action::History(Do::Run(Write::switch(b.id.hex()))));
            ui.close();
        }
        if b.fork.is_none() || !writable {
            if b.fork.is_none() {
                ui.label(RichText::new(tr!("history.panel.main_is_the_release_line")).small());
            }
            return out;
        }
        let parent = self.parent_name(b);
        if b.status == BranchStatus::Open {
            if ui.button(tr!("history.panel.merge_into_parent", parent = parent.to_string())).clicked() {
                out = Some(Action::History(Do::AskMerge(MergeTarget::new(b.id.hex(), None))));
                ui.close();
            }
            if b.current && ui.button(tr!("history.panel.update_from_parent", parent = parent.to_string())).clicked() {
                out = Some(Action::History(Do::AskMerge(MergeTarget::new(parent, Some(b.id.hex())))));
                ui.close();
            }
            if ui.button(tr!("history.panel.rename_branch")).clicked() {
                self.dialog = Some(Dialog::Rename { branch: b.id.hex(), name: b.name.clone(), error: None });
                ui.close();
            }
            if ui.button(tr!("history.panel.archive_branch")).clicked() {
                self.dialog = Some(Dialog::Archive { branch: b.id.hex(), name: b.name.clone() });
                ui.close();
            }
        } else if ui.button(tr!("history.panel.reopen_branch")).clicked() {
            out = Some(Action::History(Do::Run(Write::reopen(b.id.hex(), None))));
            ui.close();
        }
        out
    }

    fn parent_name(&self, b: &BranchRow) -> String {
        b.fork.and_then(|(p, _)| self.graph.branches.iter().find(|x| x.id == p)).map_or_else(|| "main".into(), |x| x.name.clone())
    }

    /// The time `g` spans, with its date when it is not of `day`, the heading it stands under.
    fn span_words(&self, g: &SessionGroup, day: Day) -> String {
        let span = g.span_in(g.from_ms.and_then(|ms| (self.clock.offset)(ms))).1;
        match g.from_ms.filter(|ms| Some(self.clock.day(*ms)) != day) {
            Some(ms) => format!("{} {span}", self.clock.short(Some(ms)).split(' ').next().unwrap_or_default()),
            None => span,
        }
    }

    /// Whether `g` belongs to the live agent session (Undo session is offered on it).
    pub fn group_is_live(&self, g: &SessionGroup) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| matches!(&g.author, ecad_model::Author::Agent(n) if *n == l.agent) && g.ids.iter().any(|id| l.owned.contains(id)))
    }

    /// Work out the rows again: the live session's steps are a session of their own, apart from other sessions of the same
    /// agent (the ledger names the agent, not the session).
    pub fn regroup(&mut self) {
        self.rows_stale = true;
    }

    /// The step of the branch shown selected in Changes, if one is (its change is marked on the page).
    pub fn selected_step(&self) -> Option<u64> {
        self.selected.as_ref().filter(|s| s.kind == NodeKind::Fork && Some(s.branch) == self.graph.current).map(|s| s.seq)
    }

    fn dialogs(&mut self, ui: &mut egui::Ui, cur_name: &str, out: &mut Vec<Action>) {
        use ecad_widgets::control::TextEntry;
        use ecad_widgets::prim::{self, Kind, Tone};
        let Some(d) = self.dialog.clone() else { return };
        let ctx = ui.ctx().clone();
        let mut next = d.clone();
        let (title, id, ok_label) = match &d {
            Dialog::NewVersion { .. } => ("New checkpoint", "ecad.newversion", "Create"),
            Dialog::NewBranch { .. } => ("New branch", "ecad.newbranch", "Create"),
            Dialog::Rename { .. } => ("Rename branch", "ecad.renamebranch", "Rename"),
            Dialog::Archive { .. } => ("Archive branch", "ecad.archivebranch", "Archive"),
            Dialog::Reopen { .. } => ("Reopen branch", "ecad.reopenbranch", "Reopen"),
            Dialog::Restore { .. } => ("Restore", "ecad.restore", "Restore"),
        };
        let archive_shown = match &d {
            Dialog::Archive { branch, .. } => self.graph.branches.iter().any(|b| b.current && b.id.hex() == *branch),
            _ => false,
        };
        let shown = ecad_widgets::dialog::Dialog::new(egui::Id::unique(id), title, id).small().show(
            &ctx,
            |ui| {
                let error = |ui: &mut egui::Ui, e: &Option<String>| {
                    if let Some(e) = e {
                        prim::note(ui, e, Tone::Error);
                    }
                };
                match &mut next {
                    Dialog::NewVersion { name, description, error: e } => {
                        prim::PropertyGrid::new().show(ui, |g| {
                            let label = tr!("history.panel.name");
                            g.row(label, |ui| TextEntry::new(name, label).author_id("ecad.newversion.name").show(ui));
                            let label = tr!("cables.editor.description");
                            g.row(label, |ui| TextEntry::new(description, label).author_id("ecad.newversion.description").show(ui));
                        });
                        prim::note(ui, &tr!("history.panel.kept_on_cur_name_as_the", cur_name = cur_name.to_string()), Tone::Neutral);
                        error(ui, e);
                    }
                    Dialog::NewBranch { name, from_text, switch, error: e, .. } => {
                        prim::PropertyGrid::new().show(ui, |g| {
                            let label = tr!("history.panel.name");
                            g.row(label, |ui| TextEntry::new(name, label).author_id("ecad.newbranch.name").show(ui));
                            let label = tr!("cables.list.from");
                            g.row(label, |ui| {
                                let r = ecad_widgets::control::read_text(ui, from_text, Default::default(), label);
                                prim::author_id(&r, "ecad.newbranch.from");
                                r
                            });
                        });
                        let s = prim::Checkbox::new(switch, tr!("history.panel.switch_to_the_new_branch")).show(ui);
                        prim::author_id(&s, "ecad.newbranch.switch");
                        error(ui, e);
                    }
                    Dialog::Reopen { old, name, error: e, .. } => {
                        prim::body(ui, &tr!("history.panel.another_open_branch_is_called_old", old = old.to_string()), false);
                        TextEntry::new(name, tr!("history.panel.name")).author_id("ecad.reopenbranch.name").show(ui);
                        error(ui, e);
                    }
                    Dialog::Rename { name, error: e, .. } => {
                        let label = tr!("history.panel.name");
                        prim::property_row(ui, label, |ui| TextEntry::new(name, label).author_id("ecad.renamebranch.name").show(ui));
                        error(ui, e);
                    }
                    Dialog::Archive { name, .. } => {
                        let mut q = tr!("history.panel.archive_name_question", name = name.to_string());
                        if archive_shown {
                            q.push_str(tr!("history.panel.the_project_first_shows_its_parent"));
                        }
                        prim::body(ui, &q, false);
                    }
                    Dialog::Restore { question, .. } => {
                        prim::body(ui, question, false);
                    }
                }
            },
            |ui| {
                // Laid right to left: the primary first.
                let ok = ecad_widgets::dialog::action(ui, ok_label, Kind::Primary, &format!("{id}.ok"), None).clicked();
                let cancel = ecad_widgets::dialog::action(ui, "Cancel", Kind::Secondary, &format!("{id}.cancel"), None).clicked();
                (ok, cancel)
            },
        );
        let (ok, cancel) = shown.footer;
        let close = cancel || shown.closed;
        if ok {
            match &next {
                Dialog::NewVersion { name, description, .. } => {
                    let description = Some(description.trim().to_string()).filter(|d| !d.is_empty());
                    out.push(Action::History(Do::Run(Write::Checkpoint(CheckpointParams { name: name.trim().to_string(), description }))));
                }
                Dialog::NewBranch { name, from, switch, .. } => {
                    let params = BranchParams { name: name.trim().to_string(), from: from.clone(), switch: Some(*switch) };
                    out.push(Action::History(Do::Run(Write::Branch(params))));
                }
                Dialog::Reopen { branch, name, .. } => {
                    out.push(Action::History(Do::Run(Write::reopen(branch.clone(), Some(name.trim().to_string())))));
                }
                Dialog::Rename { branch, name, .. } => {
                    let params = RenamebranchParams { branch: branch.clone(), name: name.trim().to_string() };
                    out.push(Action::History(Do::Run(Write::Rename(params))));
                }
                Dialog::Archive { branch, .. } => out.push(Action::History(Do::Run(Write::Archive(ArchivebranchParams { branch: branch.clone() })))),
                Dialog::Restore { params, .. } => out.push(Action::History(Do::Run(Write::Restore(RestoreParams::of(params.clone(), false))))),
            }
        }
        if close {
            self.dialog = None;
        } else if self.dialog.is_some() {
            self.dialog = Some(next);
        }
    }

    /// A command run from the tab succeeded: close its dialog, read the graph again.
    pub fn done(&mut self) {
        self.dialog = None;
        self.note = None;
        self.invalidate();
    }

    /// A command run from the tab was refused: under the dialog's fields, or under the header.
    pub fn refused(&mut self, e: String) {
        match &mut self.dialog {
            Some(
                Dialog::NewVersion { error, .. } | Dialog::NewBranch { error, .. } | Dialog::Rename { error, .. } | Dialog::Reopen { error, .. },
            ) => *error = Some(e),
            _ => {
                self.dialog = None;
                self.note = Some(e);
            }
        }
    }
}

/// `r` with the stable id (author id) `id`, for a test or the control channel to find it by.
fn with_id(r: egui::Response, id: &str) -> egui::Response {
    ecad_widgets::prim::author_id(&r, id);
    r
}

/// An author chip: "You", or the agent's name in the `agent` tone. Its accessible name is its words, its stable
/// id `history.author: <name>`.
fn author_pill(ui: &mut egui::Ui, agent: Option<&str>) {
    let name = author_chip(agent);
    let tone = if agent.is_some() { ecad_widgets::prim::Tone::Agent } else { ecad_widgets::prim::Tone::Neutral };
    let r = ecad_widgets::prim::pill(ui, name, tone);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, name));
    ecad_widgets::prim::author_id(&r, &format!("{AUTHOR}: {name}"));
}

/// Who made a step, in `r`: AI for an agent; a neutral person for a person, since a person's change
/// records no name (the login's initials would mislabel someone else's changes).
fn author_mark(ui: &egui::Ui, p: &egui::Painter, r: egui::Rect, agent: Option<&str>, step: (BranchId, u64)) {
    let s = ecad_widgets::SHELL;
    let c = ecad_widgets::color;
    match agent {
        Some(_) => {
            p.rect_filled(r, 5.0, c(s.agent));
            let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
            p.text(r.center(), egui::Align2::CENTER_CENTER, "AI", font, c(s.ai_ink));
        }
        None => {
            p.rect_filled(r, 5.0, c(s.active));
            crate::shell::glyphs::person(p, r.shrink(5.0), c(s.text_2));
        }
    }
    let name = author_chip(agent).to_string();
    let chip = ui.interact(r, ui.scope_id().with(("ecad.history.author", step)), Sense::hover());
    chip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    ecad_widgets::prim::author_id(&chip, &format!("{AUTHOR}: {name}"));
}

/// A session group's row: chevron, the agent's chip, `14 changes · 20:31–20:44` with the time in `span`, and Undo session
/// while `live`. Returns (expand or collapse clicked, Undo session clicked).
fn group_row(ui: &mut egui::Ui, g: &SessionGroup, open: bool, live: bool, span: &str) -> (bool, bool) {
    let shell = ecad_widgets::SHELL;
    let agent = match &g.author {
        ecad_model::Author::Agent(n) => n.clone(),
        ecad_model::Author::User => String::new(),
    };
    // The count in the language shown, then the time it spans.
    let n = g.seqs.len();
    let changes = crate::text::plural_id("history.group.changes", crate::text::count_of(&n), &[("n", n.to_string())]);
    let rest = if span.is_empty() { changes.clone() } else { format!("{changes} \u{b7} {span}") };
    let label = format!("{} \u{b7} {rest}", author_chip(if agent.is_empty() { None } else { Some(agent.as_str()) }));
    let mut undo = false;
    let row = ui.horizontal(|ui| {
        let chevron = if open { ecad_widgets::Icon::ChevronDown } else { ecad_widgets::Icon::ChevronRight };
        let (icon, _) = ui.allocate_exact_size(vec2(ecad_widgets::tokens::size::ICON, ecad_widgets::tokens::size::ICON), Sense::hover());
        ecad_widgets::icons::paint(ui.painter(), icon, chevron, ecad_widgets::color(shell.text_2));
        author_pill(ui, Some(&agent));
        // Without room for both, the time stands under the count.
        let words = RichText::new(rest).small().color(ecad_widgets::color(shell.text_2));
        let wide = egui::WidgetText::from(words.clone()).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Small);
        let under = !span.is_empty() && wide.size().x > ui.available_width();
        ui.label(if under { RichText::new(format!("{changes}\n{span}")).small().color(ecad_widgets::color(shell.text_2)) } else { words });
        let end = ui.min_rect().right();
        if live {
            let b = ui.add(ecad_widgets::prim::Button::new(tr!("agent.banner.undo_session")).kind(ecad_widgets::prim::Kind::Danger).small());
            ecad_widgets::prim::author_id(&b, UNDO_SESSION);
            undo = b.clicked();
        }
        end
    });
    // The row up to the button expands or collapses the group.
    let r = row.response.rect;
    let hit = egui::Rect::from_min_max(r.min, egui::pos2(row.inner.min(r.right()), r.bottom()));
    let click = ui.interact(hit, egui::Id::unique(("ecad.history.session", g.seqs.first().copied().unwrap_or(0))), Sense::click());
    click.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    ecad_widgets::prim::author_id(&click, &format!("{SESSION_GROUP}: {label}"));
    (click.clicked() && !undo, undo)
}

impl crate::shell::app::App {
    /// History's side of the agent, once per frame: run an Undo session clicked on a
    /// group (`agentsession {"do":"undo"}`, its plan and confirmation), and keep the live session for
    /// the groups (copied only when the session, its steps or its newest change moved).
    pub(crate) fn history_agent_sync(&mut self) {
        if std::mem::take(&mut self.panel.history.undo_session) {
            self.agent_run_session(crate::agent::SessionDo::Undo, None);
        }
        let kept = self.panel.history.live.take();
        let was = kept.as_ref().map(|l| l.key.clone());
        self.panel.history.live = crate::agent::last_write::live_session(self, kept);
        // The live session's steps split the groups: regroup when it changed.
        if self.panel.history.live.as_ref().map(|l| l.key.clone()) != was {
            self.panel.history.regroup();
        }
    }
}

/// A thin line between sections.
fn separator(ui: &mut egui::Ui) {
    let r = ui.max_rect();
    let y = ui.cursor().top() + 0.5;
    ui.painter().hline(r.x_range(), y, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line)));
    ui.add_space(ecad_widgets::tokens::line::HAIRLINE_PX);
}
