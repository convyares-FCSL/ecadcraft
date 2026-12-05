//! The **History** tab of the Project panel: the graph of the
//! main line, its versions and issued revisions, and the branches drawn from where they fork;
//! the details of a selected point with Show, Branch from here and Restore; the Steps list; and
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
//! - every other change: nothing.
//!
//! - Merge into the parent and Update from the parent open the merge dialog
//!   ([`crate::history::merge_dialog`]); merges are rows of the graph with a join from the source's line.
//! - The graph reads one page of rows; scrolling to its end reads the next page.
//! - F2 (or double-click on the Branch list's name) renames the branch shown; a Now row's
//!   right-click offers switch, merge, update, rename and archive.
//! - Authors: every row carries its author, "You" for the person or the
//!   agent's name in the `agent` colour. In the Steps list, consecutive transactions by one agent
//!   form a **session group** ([`ecad_file::history::sessions`]) that collapses to one row; while that
//!   agent's bridge session is live the group offers Undo session (the banner's plan and
//!   confirmation); after it ended its steps undo one by one as any others. The
//!   groups are made when the Steps list is read (its update map above), never per frame.

use crate::AppError;
use ecad_engine::history;
use ecad_engine::history::branches::{ArchivebranchParams, BranchParams, RenamebranchParams, ReopenbranchParams, SwitchbranchParams};
use ecad_engine::history::points::{PointQuery, RestoreParams};
use ecad_engine::history::replies::PointinfoReply;
use ecad_engine::history::versions::VersionParams;
use ecad_file::history::{BranchRow, Graph, Node, NodeKind, PAGE, STEPS_PAGE, SessionGroup, Show, author_text, sessions_split};
use ecad_file::schema::{BranchId, BranchStatus};
use ecad_model::Op;
use ecad_text_macros::tr;
use eframe::egui::{self, Color32, RichText, Sense, Stroke, pos2, vec2};

use crate::agent::BannerAction;
use crate::agent::last_write::LiveSession;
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
/// A chip's size (an author's initials, a badge's height).
const CHIP: f32 = 22.0;
/// The current branch's tick.
const TICK: f32 = 10.0;
/// The footer's padding.
const FOOTER_PAD: egui::Vec2 = egui::vec2(10.0, 5.0);

/// Accessible names: a session group's row (`history.session: claude · 14 changes ·
/// 20:31–20:44`), its Undo session button, and an author chip (`history.author: You`).
pub const SESSION_GROUP: &str = "history.session";
pub const UNDO_SESSION: &str = "history.undo_session";
pub const AUTHOR: &str = "history.author";
/// The person's author chip.
pub const YOU: &str = "You";

/// Accessible label of the tab.
pub const HISTORY_TAB: &str = "History";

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
    /// The agent card's Pause, Resume and disconnect, as the banner's.
    Agent(BannerAction),
}

/// A write the History tab asks for: one history command each, with its parameters.
#[derive(Debug, Clone, PartialEq)]
pub enum Write {
    /// `switchbranch`.
    Switch(SwitchbranchParams),
    /// `reopenbranch`.
    Reopen(ReopenbranchParams),
    /// `version`.
    Version(VersionParams),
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
    /// Show branch `branch` (its ID), with nothing unsaved or after saving (`save`).
    pub fn switch(branch: String, save: bool) -> Write {
        Write::Switch(SwitchbranchParams { branch, save: save.then_some(true) })
    }

    /// Reopen archived branch `branch` (its ID), under its own name or `name`.
    pub fn reopen(branch: String, name: Option<String>) -> Write {
        Write::Reopen(ReopenbranchParams { branch, name })
    }
}

/// The agent card's facts, copied from the banner when it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentCard {
    pub name: String,
    pub steps: usize,
    pub paused: bool,
}

/// The panel's texts.
pub(crate) const FOOTER: &str = "Selecting a change marks it on the page. Compare opens the full view with clouds.";
pub(crate) const NEW_BRANCH: &str = "New branch";
pub const NAME_THIS: &str = "Name this one";
pub const EARLIER: &str = "Show earlier changes";
pub const OLDER: &str = "Show older versions";
/// How many changes the panel shows before "Show n earlier changes" (about 8, so
/// Versions stays in view).
pub const FIRST_CHANGES: usize = 8;
pub(crate) const AGENT_DISCONNECT: &str = "Disconnect the agent";
/// The placeholders' reasons.
pub(crate) const COMPARE_LATER: &str = "Compare is not available yet";
pub(crate) const FILTER_LATER: &str = "Filtering the changes is not available yet";

/// A selected row: a node of the graph, or a step of the Steps list.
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
            (NodeKind::Version, Some(n)) => PointQuery { branch, version: Some(n.clone()), ..PointQuery::default() },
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
    Switch {
        branch: String,
        name: String,
    },
    /// Unsaved changes on a file that cannot be written: Save As or Cancel.
    SwitchReadOnly,
    /// Reopen an archived branch whose name another open branch took, under a new name.
    Reopen {
        branch: String,
        old: String,
        name: String,
        error: Option<String>,
    },
}

/// One step row of the Steps list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepRow {
    pub seq: u64,
    pub label: String,
    pub author: String,
    pub time: String,
    /// The agent's name when an agent recorded it.
    pub agent: Option<String>,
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
    /// The agent card while an agent is connected.
    pub agent: Option<AgentCard>,
    /// Project serial, change count, unsaved count and head the copy was taken at.
    seen: Option<(u64, u64, u64, u64)>,
    /// Read the graph again on the next sync (after a branch action).
    dirty: bool,
    pub selected: Option<Sel>,
    details: Option<(Sel, Result<PointinfoReply, AppError>)>,
    pub steps_open: bool,
    steps: Vec<StepRow>,
    /// The Steps list's rows grouped by session, made with the rows and again when the
    /// live session changes (its steps are a group of their own).
    groups: Vec<SessionGroup>,
    /// The Steps list's transactions without their ops, to regroup without reading the project.
    step_txs: Vec<ecad_model::Transaction>,
    /// Session groups shown expanded, by their newest step.
    pub expanded: std::collections::BTreeSet<u64>,
    /// The live agent session, kept from the banner ([`crate::shell::app::App::history_agent_sync`]).
    pub live: Option<LiveSession>,
    /// Undo session was clicked on a group (run on the next frame).
    pub undo_session: bool,
    steps_for: Option<(Sel, u64)>,
    steps_more: u64,
    /// Changes shown past the first [`FIRST_CHANGES`] (Show n earlier changes).
    pub changes_more: usize,
    pub dialog: Option<Dialog>,
    /// A refusal or note under the header.
    pub note: Option<String>,
    /// Defaults read with the graph: next version name, next branch name, unsaved count, the
    /// branch shown's name, whether the project has a version 2 file.
    defaults: (String, String, u64, String, bool),
    /// How many times the graph was read (tests: only when the update map says so).
    pub builds: u64,
    pub rows_drawn: usize,
}

impl HistoryPanel {
    /// Read everything again on the next sync.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.dirty = true;
        self.details = None;
        self.steps_for = None;
    }

    /// The graph copy (tests).
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Bring the copy up to date (the update map above). Reads only.
    pub fn sync(&mut self, serial: u64, p: &ecad_engine::Project) {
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
                            t.ops.iter().any(|o| matches!(o, Op::NameVersion { .. } | Op::UnnameVersion { .. })) || changes_merges(&p.ledger, t)
                        })
                    }));
            if versions_moved {
                self.rebuild(p, key);
            } else {
                self.refresh_now(p, key);
            }
        }
        self.sync_details(p);
        self.sync_steps(p);
    }

    fn rebuild(&mut self, p: &ecad_engine::Project, key: (u64, u64, u64, u64)) {
        match history::graph(p, self.show) {
            Ok(g) => {
                self.graph = g;
                self.note = None;
            }
            Err(e) => self.note = Some(format!("The history could not be read: {e}")),
        }
        self.builds += 1;
        self.dirty = false;
        self.seen = Some(key);
        self.defaults = (
            history::versions::default_version_name(p),
            history::versions::default_branch_name(p),
            p.unsaved_transactions(),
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

    /// Only the branch shown's Now row and the defaults change (one integer, a label).
    fn refresh_now(&mut self, p: &ecad_engine::Project, key: (u64, u64, u64, u64)) {
        let cur = self.graph.current;
        let unsaved = p.unsaved_transactions();
        let head = p.ledger.head();
        let name = history::current_name(p);
        if let Some(n) = self.graph.nodes.iter_mut().find(|n| Some(n.branch) == cur && n.kind == NodeKind::Now) {
            n.seq = head;
            n.label = if unsaved > 0 {
                tr!("history.panel.now_name_unsaved_unsaved", name = name.to_string(), unsaved = unsaved.to_string())
            } else {
                tr!("history.panel.now_name", name = name.to_string())
            };
            if let Some(t) = p.ledger.transaction(head) {
                n.time_ms = t.time_ms;
                n.author = author_text(&t.author);
            }
        }
        if let Some(b) = self.graph.branches.iter_mut().find(|b| b.current) {
            b.head = head;
            b.unsaved = unsaved;
        }
        self.defaults.2 = unsaved;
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
                pt.title = if sel.kind == NodeKind::Version { tr!("history.panel.version_n", n = n.to_string()) } else { n.clone() };
            }
            history::points::point_info(p, &pt).map_err(AppError::from)
        });
        self.details = Some((sel, v));
    }

    fn sync_steps(&mut self, p: &ecad_engine::Project) {
        // The Changes list always shows the branch shown's steps back from Now.
        let Some(sel) = self.anchor() else { return };
        let want = (sel.clone(), self.steps_more);
        if self.steps_for.as_ref() == Some(&want) {
            return;
        }
        let limit = STEPS_PAGE * (self.steps_more + 1);
        let rows = history::steps(p, sel.branch, Some(sel.seq + 1), limit).unwrap_or_default();
        let today = Some((crate::shell::host::host().now_ms)());
        self.steps = rows
            .iter()
            .map(|t| StepRow {
                seq: t.seq,
                label: t.label.to_string(),
                author: author_text(&t.author),
                time: history::short_time(t.time_ms, today),
                agent: match &t.author {
                    ecad_model::Author::Agent(n) => Some(n.clone()),
                    ecad_model::Author::User => None,
                },
            })
            .collect();
        self.step_txs = rows.into_iter().map(|t| ecad_model::Transaction { ops: Vec::new(), ..t }).collect();
        self.regroup();
        self.steps_for = Some(want);
    }

    /// The panel's contents, top to bottom: the pending revision, the agent
    /// while one is connected, Branches, Changes and Versions, each folding, then a short footer.
    /// `writable`: a project that can be changed; `read_only`: its file cannot be written.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool, read_only: bool, header: &crate::pages::project_panel::Header) -> Vec<Action> {
        let mut out = Vec::new();
        let (next_version, next_branch, unsaved, cur_name, has_file) = self.defaults.clone();
        let s = ecad_widgets::SHELL;
        let r = ui.max_rect();
        // F2 renames the branch shown.
        let f2 = ui.input(|i| i.key_pressed(egui::Key::F2)) && self.dialog.is_none();
        if writable
            && f2
            && let Some(b) = self.graph.branches.iter().find(|b| b.current && b.fork.is_some()).cloned()
        {
            self.dialog = Some(Dialog::Rename { branch: b.id.hex(), name: b.name.clone(), error: None });
        }
        if let Some(n) = self.note.clone() {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(n).small().color(ecad_widgets::color(s.text_2)));
                if !has_file && ui.small_button(tr!("history.panel.save_as")).clicked() {
                    out.push(Action::History(Do::SaveAs));
                }
            });
        }
        let footer_h = 40.0;
        let body_h = (ui.available_height() - footer_h).max(ROW_H * 4.0);
        let mut drawn = 0;
        egui::ScrollArea::vertical().id_salt("ecad.history.body").max_height(body_h).auto_shrink([false, false]).show(ui, |ui| {
            // Rows are as wide as the panel (the content never widens it).
            ui.set_max_width(r.width());
            ui.spacing_mut().item_spacing.y = 0.0;
            self.revision_card(ui, header, &mut out);
            self.agent_card(ui, &cur_name, &mut out);
            drawn += self.branches(ui, writable, unsaved, read_only, has_file, &cur_name, &next_branch, &mut out);
            drawn += self.changes(ui, writable, &cur_name, &mut out);
            drawn += self.versions(ui, writable, &next_version, &mut out);
        });
        self.rows_drawn = drawn;
        // The footer.
        let foot = egui::Rect::from_min_max(pos2(r.left() - 8.0, (r.bottom() - footer_h).max(r.top())), pos2(r.right() + 8.0, r.bottom()));
        ui.painter().hline(foot.x_range(), foot.top() + 0.5, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        crate::shell::in_rect(ui, foot.shrink2(FOOTER_PAD), "ecad.history.footer", |ui| {
            ui.add(egui::Label::new(RichText::new(crate::text::label(FOOTER)).small().color(ecad_widgets::color(s.text_3))).wrap());
        });
        self.dialogs(ui, unsaved, &cur_name, &mut out);
        out
    }

    /// The pending revision: `Rev D* pending`, after which revision, the checks' verdict, Release
    /// and Compare (a placeholder until Compare comes).
    fn revision_card(&mut self, ui: &mut egui::Ui, header: &crate::pages::project_panel::Header, out: &mut Vec<Action>) {
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let last = self.graph.nodes.iter().find(|n| n.kind == NodeKind::Revision).cloned();
        let today = now_ms();
        egui::Frame::NONE.inner_margin(egui::Margin { left: 4, right: 4, top: 6, bottom: 10 }).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            let Some((rev, checks)) = &header.release else {
                ui.label(RichText::new(tr!("history.panel.no_revision_pending")).color(c(s.text_2)));
                return;
            };
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let title = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::TITLE);
                ui.label(RichText::new(tr!("history.panel.rev")).font(title.clone()).color(c(s.text)));
                ui.label(RichText::new(format!("{rev}*")).font(title.clone()).color(c(s.provisional)));
                ui.label(RichText::new(" pending").font(title).color(c(s.text)));
                if let Some(l) = &last {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let after = tr!(
                            "history.panel.after_label_today",
                            label = l.label.to_string(),
                            today = (history::short_time(l.time_ms, today)).to_string()
                        );
                        ui.label(RichText::new(after).small().color(c(s.text_3)));
                    });
                }
            });
            let verdict = match checks {
                None => tr!("history.panel.checks_run_at_release").to_string(),
                Some((0, 0)) => tr!("history.panel.no_problems_ready_to_release").to_string(),
                Some((0, w)) => tr!("history.panel.n_warning_to_look_at", n = *w as u64),
                Some((e, _)) => tr!("history.panel.n_error_stops_a_full_release", n = *e as u64),
            };
            ui.label(RichText::new(verdict).small().color(c(s.text_2)));
            ui.add_space(ecad_widgets::tokens::space::XXS);
            ui.horizontal(|ui| {
                let release = tr!("history.panel.release_rev", rev = rev.to_string());
                if ui.add(ecad_widgets::prim::Button::new(&release).kind(ecad_widgets::prim::Kind::Primary).small()).clicked() {
                    out.push(Action::Release);
                }
                let compare = last.as_ref().map_or_else(
                    || tr!("history.panel.compare").to_string(),
                    |l| tr!("history.panel.compare_with_label", label = l.label.to_string()),
                );
                ui.add(ecad_widgets::prim::Button::new(&compare).small().disabled(crate::text::label(COMPARE_LATER)));
            });
        });
        separator(ui);
    }

    /// The agent while one is connected (it writes on the branch shown, not on a branch of its
    /// own): who, where, how many changes; Pause or Resume, and disconnect.
    fn agent_card(&mut self, ui: &mut egui::Ui, cur_name: &str, out: &mut Vec<Action>) {
        let Some(a) = self.agent.clone() else { return };
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let lime = c(s.agent);
        let shown = egui::Frame::NONE.fill(lime.gamma_multiply(0.08)).inner_margin(egui::Margin::symmetric(6, 8)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.horizontal(|ui| {
                chip(ui, "AI", lime, c(s.ai_ink));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    let state = if a.paused { tr!("history.panel.is_paused") } else { tr!("history.panel.is_writing") };
                    ui.label(RichText::new(format!("{} {state}", a.name)).strong().color(c(s.text)));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(RichText::new(tr!("history.panel.on_branch")).small().color(c(s.text_2)));
                        ui.label(RichText::new(cur_name).small().color(lime));
                        let n = a.steps;
                        ui.label(RichText::new(tr!("history.panel.n", n = tr!("history.panel.n_change", n = n as u64))).small().color(c(s.text_2)));
                    });
                });
            });
            ui.horizontal(|ui| {
                let (label, act) =
                    if a.paused { (tr!("agent.banner.resume"), BannerAction::Resume) } else { (tr!("agent.banner.pause"), BannerAction::Pause) };
                if ui.add(ecad_widgets::prim::Button::new(label).small()).clicked() {
                    out.push(Action::History(Do::Agent(act)));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Close, crate::text::label(AGENT_DISCONNECT))).clicked()
                    {
                        out.push(Action::History(Do::Agent(BannerAction::Disconnect)));
                    }
                });
            });
        });
        let r = shown.response.rect;
        ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(ecad_widgets::tokens::line::CURRENT_BAR_PX, r.height())), 0.0, lime);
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
    fn branches(
        &mut self, ui: &mut egui::Ui, writable: bool, unsaved: u64, read_only: bool, has_file: bool, cur_name: &str, next_branch: &str,
        out: &mut Vec<Action>,
    ) -> usize {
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
                p.rect_filled(rect, 0.0, c(s.accent_soft));
            } else if resp.hovered() {
                p.rect_filled(rect, 0.0, c(s.hover));
            }
            let lane = if b.fork.is_none() {
                c(s.accent)
            } else if live {
                c(s.agent)
            } else {
                c(s.text_3)
            };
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
                format!("{} {}", if b.status == BranchStatus::Merged { "merged" } else { "archived" }, history::short_time(b.created_ms, now_ms()))
            } else {
                let ahead = b.fork.map_or(0, |(_, at)| b.head.saturating_sub(at));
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
                if unsaved > 0 && read_only {
                    self.dialog = Some(Dialog::SwitchReadOnly);
                } else if unsaved > 0 {
                    self.dialog = Some(Dialog::Switch { branch: b.id.hex(), name: b.name.clone() });
                } else {
                    out.push(Action::History(Do::Run(Write::switch(b.id.hex(), false))));
                }
            }
            resp.context_menu(|ui| {
                if let Some(a) = self.now_menu(ui, Some(b), writable, unsaved, read_only) {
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
            if ui.checkbox(&mut self.show.archived, RichText::new(tr!("history.panel.show_merged_and_archived")).small()).changed() {
                self.invalidate();
            }
        });
        separator(ui);
        rows.len()
    }

    /// Changes: the branch shown's steps, newest first, with their branch line down the left; an
    /// agent's session folds to one row. Selecting a change marks it on the page and
    /// offers Show, Branch from here and Restore. Returns the rows drawn.
    fn changes(&mut self, ui: &mut egui::Ui, writable: bool, cur_name: &str, out: &mut Vec<Action>) -> usize {
        let (open, _) = self.section(ui, "changes", tr!("history.panel.changes"), None);
        if !open {
            separator(ui);
            return 0;
        }
        // The filter: All for now; by branch and This page are placeholders.
        ui.horizontal(|ui| {
            ui.add_space(INDENT);
            ui.spacing_mut().item_spacing.x = 2.0;
            for (name, on) in [(tr!("devices.renumber_dialog.all"), true), (cur_name, false), (tr!("history.panel.this_page"), false)] {
                let w = crate::shell::bar::text_width(ui, name, ecad_widgets::tokens::ui_type::SMALL) + 14.0;
                let (r, _) = ui.allocate_exact_size(vec2(w, CHIP), Sense::hover());
                let label = tr!("history.panel.changes_name", name = name.to_string());
                let enabled = on;
                let b = crate::shell::bar::hit(ui, r, &label, on, false, enabled);
                let b = if enabled { b } else { b.on_hover_text(crate::text::label(FILTER_LATER)) };
                let _ = b;
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    name,
                    crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL),
                    crate::shell::bar::ink(on, false, enabled),
                );
            }
        });
        ui.add_space(ecad_widgets::tokens::space::XS);
        let Some(sel) = self.anchor() else {
            separator(ui);
            return 0;
        };
        let groups = self.groups.clone();
        let mut i = 0;
        let mut drawn = 0;
        // A few changes first, so Versions stays in view; a session group is one
        // row however many steps it folds (its expanded steps don't count).
        let cap = FIRST_CHANGES + self.changes_more;
        let mut shown = 0;
        let mut hidden = 0;
        let top = ui.cursor().top();
        for g in &groups {
            let rows: Vec<StepRow> = self.steps.get(i..i + g.seqs.len()).map(<[StepRow]>::to_vec).unwrap_or_default();
            i += g.seqs.len();
            let key = g.seqs.first().copied().unwrap_or(0);
            if shown >= cap {
                hidden += if g.is_session() { 1 } else { rows.len() };
                continue;
            }
            if g.is_session() {
                shown += 1;
                let open = self.expanded.contains(&key);
                let live = self.group_is_live(g);
                ui.horizontal(|ui| {
                    ui.add_space(INDENT);
                    let (toggle, undo) = group_row(ui, g, open, live);
                    if toggle && !self.expanded.remove(&key) {
                        self.expanded.insert(key);
                    }
                    if undo {
                        self.undo_session = true;
                    }
                });
                drawn += 1;
                if !open {
                    continue;
                }
            }
            for r in rows {
                if !g.is_session() {
                    if shown >= cap {
                        hidden += 1;
                        continue;
                    }
                    shown += 1;
                }
                drawn += 1;
                if self.step_row(ui, &sel, &r, cur_name) {
                    let s = Sel { branch: sel.branch, seq: r.seq, kind: NodeKind::Fork, name: None };
                    self.selected = if self.selected.as_ref() == Some(&s) { None } else { Some(s) };
                    self.details = None;
                }
                if self.selected.as_ref().is_some_and(|s| s.kind == NodeKind::Fork && s.seq == r.seq) {
                    self.point_actions(ui, writable, out);
                }
            }
        }
        // The branch line down the left edge.
        let bottom = ui.cursor().top();
        if bottom > top {
            let x = ui.max_rect().left() + 10.0;
            ui.painter().line_segment(
                [pos2(x, top), pos2(x, bottom)],
                Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent).gamma_multiply(0.7)),
            );
        }
        // Show the rows already read first; past them, read the next page.
        let more_to_read = self.steps.len() as u64 >= STEPS_PAGE * (self.steps_more + 1);
        if hidden > 0 || more_to_read {
            let text =
                if hidden > 0 { tr!("history.panel.show_n_earlier_change", n = hidden as u64) } else { crate::text::label(EARLIER).to_string() };
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                let b =
                    ui.add(egui::Label::new(RichText::new(text).color(ecad_widgets::color(ecad_widgets::SHELL.accent_text))).sense(Sense::click()));
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(EARLIER)));
                if b.clicked() {
                    if hidden > 0 {
                        self.changes_more += STEPS_PAGE as usize;
                    } else {
                        self.steps_more += 1;
                    }
                }
            });
        }
        if self.steps.is_empty() {
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                ui.label(RichText::new(tr!("history.panel.no_changes_yet")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
            });
        }
        separator(ui);
        drawn
    }

    /// One change: the line's dot, the author's chip, what it did, and when on which branch.
    /// Returns whether it was clicked.
    fn step_row(&self, ui: &mut egui::Ui, sel: &Sel, r: &StepRow, branch: &str) -> bool {
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let picked = self.selected.as_ref().is_some_and(|x| x.branch == sel.branch && x.seq == r.seq && x.kind == NodeKind::Fork);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::click());
        let p = ui.painter_at(rect);
        if picked {
            p.rect_filled(rect, 0.0, c(s.accent_soft));
            p.rect_filled(egui::Rect::from_min_size(rect.min, vec2(ecad_widgets::tokens::line::CURRENT_BAR_PX, rect.height())), 0.0, c(s.accent));
        } else if resp.hovered() {
            p.rect_filled(rect, 0.0, c(s.hover));
        }
        let lane = if r.agent.is_some() { c(s.agent) } else { c(s.accent) };
        crate::shell::glyphs::lane_dot(&p, pos2(rect.left() + 10.0, rect.center().y), lane, c(s.panel));
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::Button,
                true,
                picked,
                tr!("history.panel.step_seq_label", seq = r.seq.to_string(), label = r.label.to_string()),
            )
        });
        // The chip: AI for an agent; a neutral person for a person, since a person's change
        // records no name (the login's initials would mislabel someone else's changes).
        let chip_r = egui::Rect::from_center_size(pos2(rect.left() + 34.0, rect.center().y), egui::Vec2::splat(CHIP));
        match &r.agent {
            Some(_) => {
                p.rect_filled(chip_r, 5.0, c(s.agent));
                let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
                p.text(chip_r.center(), egui::Align2::CENTER_CENTER, "AI", font, c(s.ai_ink));
            }
            None => {
                p.rect_filled(chip_r, 5.0, c(s.active));
                crate::shell::glyphs::person(&p, chip_r.shrink(5.0), c(s.text_2));
            }
        }
        let name = author_chip(r.agent.as_deref()).to_string();
        let chip = ui.interact(chip_r, ui.scope_id().with(("ecad.history.author", r.seq)), Sense::hover());
        chip.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{AUTHOR}: {name}")));
        let x = chip_r.right() + 8.0;
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::BODY);
        let small = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let room = (rect.right() - x - 4.0).max(0.0);
        let label = crate::pages::project_panel::cut_text(ui, &r.label, &font, room);
        p.text(pos2(x, rect.top() + 14.0), egui::Align2::LEFT_CENTER, label, font, c(s.text));
        let when = format!("{} \u{b7} {branch}", r.time);
        p.text(pos2(x, rect.top() + 32.0), egui::Align2::LEFT_CENTER, when, small, c(s.text_3));
        resp.clicked()
    }

    /// Versions: named versions and issued revisions, newest first, each with Compare (a
    /// placeholder); Name this one makes a version of now. Returns the rows drawn.
    fn versions(&mut self, ui: &mut egui::Ui, writable: bool, next_version: &str, out: &mut Vec<Action>) -> usize {
        let (open, name) = self.section(ui, "versions", tr!("history.panel.versions"), writable.then_some((crate::text::label(NAME_THIS), true)));
        if name {
            self.dialog = Some(Dialog::NewVersion { name: next_version.to_string(), description: String::new(), error: None });
        }
        if !open {
            return 0;
        }
        let s = ecad_widgets::SHELL;
        let c = ecad_widgets::color;
        let nodes: Vec<Node> = self.graph.nodes.iter().filter(|n| matches!(n.kind, NodeKind::Version | NodeKind::Revision)).cloned().collect();
        let today = now_ms();
        let mut drawn = 0;
        for n in &nodes {
            drawn += 1;
            let sel = Sel { branch: n.branch, seq: n.seq, kind: n.kind, name: n.name.clone() };
            let picked = self.selected.as_ref() == Some(&sel);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ENTRY_ROW_H), Sense::click());
            let p = ui.painter_at(rect);
            if picked {
                p.rect_filled(rect, 0.0, c(s.accent_soft));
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
            let mut when = history::short_time(n.time_ms, today);
            if n.kind == NodeKind::Revision {
                when.push_str(" \u{b7} locked");
            }
            p.text(pos2(rect.left() + 22.0, rect.top() + 33.0), egui::Align2::LEFT_CENTER, when, small, c(s.text_3));
            let label = self.version_label(n);
            let resp = resp.on_hover_text(history::full_time(n.time_ms));
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &label));
            let compare = crate::shell::bar::hit(ui, cmp, &tr!("history.panel.compare_label", label = n.label.to_string()), false, false, false)
                .on_hover_text(crate::text::label(COMPARE_LATER));
            let _ = compare;
            ui.painter().text(
                cmp.center(),
                egui::Align2::CENTER_CENTER,
                tr!("history.panel.compare"),
                font,
                crate::shell::bar::ink(false, false, false),
            );
            if resp.double_clicked() {
                out.push(Action::History(Do::ShowPoint(sel.params())));
            }
            if resp.clicked() {
                if self.selected.as_ref() != Some(&sel) {
                    self.steps_more = 0;
                }
                self.selected = Some(sel.clone());
            }
            if picked {
                self.point_actions(ui, writable, out);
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
            ui.horizontal(|ui| {
                ui.add_space(INDENT);
                ui.label(RichText::new(tr!("history.panel.name_a_version_to_keep_this")).small().color(c(s.text_3)));
            });
        }
        drawn
    }

    /// A version's or revision's accessible label (`Version Before change on main`).
    fn version_label(&self, n: &Node) -> String {
        let b = self.graph.branches.iter().find(|b| b.id == n.branch).map_or("main", |b| b.name.as_str());
        match n.kind {
            NodeKind::Revision => tr!(
                "history.panel.label_on_b_time_ms",
                label = n.label.to_string(),
                b = b.to_string(),
                time_ms = (history::full_time(n.time_ms)).to_string()
            ),
            _ => tr!("history.panel.version_label_on_b", label = n.label.to_string(), b = b.to_string()),
        }
    }

    /// The selected point's actions, under its row: Show, Branch from here, Restore, Reopen.
    fn point_actions(&mut self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<Action>) {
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
        ui.horizontal_wrapped(|ui| {
            ui.add_space(STEP_INDENT);
            ui.spacing_mut().item_spacing = egui::Vec2::splat(ecad_widgets::tokens::space::XS);
            if ui.add(ecad_widgets::prim::Button::new(tr!("checks.panel.show_2")).small()).accessible_name("ecad.history.show").clicked() {
                out.push(Action::History(Do::ShowPoint(sel.params())));
            }
            if writable
                && self.defaults.4
                && ui
                    .add(ecad_widgets::prim::Button::new(tr!("history.panel.branch_from_here")).small())
                    .accessible_name("ecad.history.branchfrom")
                    .clicked()
            {
                let from_text = format!("{} · {}", branch_row.as_ref().map_or("main", |b| b.name.as_str()), title);
                self.dialog =
                    Some(Dialog::NewBranch { name: self.defaults.1.clone(), from: Some(sel.params()), from_text, switch: true, error: None });
            }
            if writable
                && restore_here
                && sel.kind != NodeKind::Now
                && ui.add(ecad_widgets::prim::Button::new(tr!("history.panel.restore")).small()).accessible_name("ecad.history.restore").clicked()
            {
                out.push(Action::History(Do::AskRestore(sel.params())));
            }
            if closed
                && writable
                && ui
                    .add(ecad_widgets::prim::Button::new(tr!("history.panel.reopen_branch")).small())
                    .accessible_name("ecad.history.reopen")
                    .clicked()
            {
                let name = branch_row.as_ref().map(|b| b.name.clone()).unwrap_or_default();
                match self.free_name(sel.branch, &name) {
                    // Another open branch has its name: offer the next free one (never a dead end).
                    Some(free) => self.dialog = Some(Dialog::Reopen { branch: sel.branch.hex(), old: name, name: free, error: None }),
                    None => out.push(Action::History(Do::Run(Write::reopen(sel.branch.hex(), None)))),
                }
            }
        });
        ui.add_space(ecad_widgets::tokens::space::XS);
    }

    /// The point the Changes list counts back from: the branch shown's Now.
    fn anchor(&self) -> Option<Sel> {
        let n = self.graph.nodes.iter().find(|n| n.kind == NodeKind::Now && Some(n.branch) == self.graph.current)?;
        Some(Sel { branch: n.branch, seq: n.seq, kind: n.kind, name: None })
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
    fn now_menu(&mut self, ui: &mut egui::Ui, row: Option<&BranchRow>, writable: bool, unsaved: u64, read_only: bool) -> Option<Action> {
        let b = row?;
        let mut out = None;
        if !b.current && b.status == BranchStatus::Open && ui.button(tr!("history.panel.switch_to_name", name = b.name.to_string())).clicked() {
            if unsaved > 0 && read_only {
                self.dialog = Some(Dialog::SwitchReadOnly);
            } else if unsaved > 0 {
                self.dialog = Some(Dialog::Switch { branch: b.id.hex(), name: b.name.clone() });
            } else {
                out = Some(Action::History(Do::Run(Write::switch(b.id.hex(), false))));
            }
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

    /// Whether `g` belongs to the live agent session (Undo session is offered on it).
    pub fn group_is_live(&self, g: &SessionGroup) -> bool {
        self.live
            .as_ref()
            .is_some_and(|l| matches!(&g.author, ecad_model::Author::Agent(n) if *n == l.agent) && g.ids.iter().any(|id| l.owned.contains(id)))
    }

    /// Group the Steps list's rows by session, keeping the live session's steps apart from other
    /// sessions of the same agent (the ledger names the agent, not the session).
    pub fn regroup(&mut self) {
        let owned = self.live.as_ref().map(|l| &l.owned);
        self.groups = sessions_split(&self.step_txs, |id| owned.is_some_and(|o| o.contains(id)));
    }

    /// The Steps list's rows as read, grouped (tests).
    pub fn groups(&self) -> &[SessionGroup] {
        &self.groups
    }

    /// The step selected in the Steps list, if one is (its change is marked on the page).
    pub fn selected_step(&self) -> Option<u64> {
        self.selected.as_ref().filter(|s| s.kind == NodeKind::Fork).map(|s| s.seq)
    }

    fn dialogs(&mut self, ui: &mut egui::Ui, unsaved: u64, cur_name: &str, out: &mut Vec<Action>) {
        use ecad_widgets::control::TextEntry;
        use ecad_widgets::prim::{self, Kind, Tone};
        let Some(d) = self.dialog.clone() else { return };
        let ctx = ui.ctx().clone();
        let mut next = d.clone();
        let (title, id, ok_label) = match &d {
            Dialog::NewVersion { .. } => ("New version", "ecad.newversion", "Create"),
            Dialog::NewBranch { .. } => ("New branch", "ecad.newbranch", "Create"),
            Dialog::Rename { .. } => ("Rename branch", "ecad.renamebranch", "Rename"),
            Dialog::Archive { .. } => ("Archive branch", "ecad.archivebranch", "Archive"),
            Dialog::Reopen { .. } => ("Reopen branch", "ecad.reopenbranch", "Reopen"),
            Dialog::Restore { .. } => ("Restore", "ecad.restore", "Restore"),
            Dialog::Switch { .. } => ("Switch branch", "ecad.switchbranch", "Save and switch"),
            Dialog::SwitchReadOnly => ("Switch branch", "ecad.switchbranch", "Save As\u{2026}"),
        };
        let changes = |n: u64| tr!("history.panel.n_unsaved_change", n = n);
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
                            g.row(tr!("history.panel.name"), |ui| TextEntry::new(name, "ecad.newversion.name").show(ui));
                            g.row(tr!("cables.editor.description"), |ui| TextEntry::new(description, "ecad.newversion.description").show(ui));
                        });
                        prim::note(ui, &tr!("history.panel.kept_on_cur_name_as_the", cur_name = cur_name.to_string()), Tone::Neutral);
                        error(ui, e);
                    }
                    Dialog::NewBranch { name, from_text, switch, error: e, .. } => {
                        prim::PropertyGrid::new().show(ui, |g| {
                            g.row(tr!("history.panel.name"), |ui| TextEntry::new(name, "ecad.newbranch.name").show(ui));
                            g.row(tr!("cables.list.from"), |ui| {
                                ecad_widgets::control::read_text(ui, from_text, Default::default(), "ecad.newbranch.from")
                            });
                        });
                        prim::Checkbox::new(switch, tr!("history.panel.switch_to_the_new_branch")).show(ui).accessible_name("ecad.newbranch.switch");
                        if unsaved > 0 {
                            prim::note(
                                ui,
                                &tr!(
                                    "history.panel.cur_name_has_unsaved_they_are",
                                    cur_name = cur_name.to_string(),
                                    unsaved = changes(unsaved).to_string()
                                ),
                                Tone::Neutral,
                            );
                        }
                        error(ui, e);
                    }
                    Dialog::Reopen { old, name, error: e, .. } => {
                        prim::body(ui, &tr!("history.panel.another_open_branch_is_called_old", old = old.to_string()), false);
                        TextEntry::new(name, "ecad.reopenbranch.name").show(ui);
                        error(ui, e);
                    }
                    Dialog::Rename { name, error: e, .. } => {
                        prim::property_row(ui, tr!("history.panel.name"), |ui| TextEntry::new(name, "ecad.renamebranch.name").show(ui));
                        error(ui, e);
                    }
                    Dialog::Archive { name, .. } => {
                        let mut q = tr!("history.panel.archive_name_it_is_hidden_from", name = name.to_string());
                        if archive_shown {
                            q.push_str(tr!("history.panel.the_project_first_shows_its_parent"));
                        }
                        prim::body(ui, &q, false);
                    }
                    Dialog::Restore { question, .. } => {
                        prim::body(ui, question, false);
                    }
                    Dialog::SwitchReadOnly => {
                        prim::body(
                            ui,
                            &tr!(
                                "history.panel.cur_name_has_unsaved_and_the",
                                cur_name = cur_name.to_string(),
                                unsaved = changes(unsaved).to_string()
                            ),
                            false,
                        );
                    }
                    Dialog::Switch { name, .. } => {
                        prim::body(
                            ui,
                            &tr!(
                                "history.panel.cur_name_has_unsaved_they_are_2",
                                cur_name = cur_name.to_string(),
                                unsaved = changes(unsaved).to_string(),
                                name = name.to_string()
                            ),
                            false,
                        );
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
        let mut close = cancel || shown.closed;
        if ok {
            match &next {
                Dialog::NewVersion { name, description, .. } => {
                    let description = Some(description.trim().to_string()).filter(|d| !d.is_empty());
                    out.push(Action::History(Do::Run(Write::Version(VersionParams { name: name.trim().to_string(), description }))));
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
                Dialog::SwitchReadOnly => {
                    out.push(Action::History(Do::SaveAs));
                    close = true;
                }
                Dialog::Switch { branch, .. } => {
                    out.push(Action::History(Do::Run(Write::switch(branch.clone(), true))));
                }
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

/// Whether `t` adds or removes a merge row: a merge, or the undo or redo of one, followed back
/// through the transactions it inverts.
fn changes_merges(ledger: &ecad_model::Ledger, t: &ecad_model::Transaction) -> bool {
    let mut t = t;
    loop {
        match t.kind {
            ecad_model::TxKind::Merge { .. } => return true,
            ecad_model::TxKind::Edit => return false,
            ecad_model::TxKind::Undo { of } | ecad_model::TxKind::Redo { of } => {
                let Some(inverted) = (1..t.seq).rev().filter_map(|s| ledger.transaction(s)).find(|x| x.id == of) else { return false };
                t = inverted;
            }
        }
    }
}

/// An author chip: "You", or the agent's name in the `agent` tone. Its accessible name is
/// `history.author: <name>`.
fn author_pill(ui: &mut egui::Ui, agent: Option<&str>) {
    let name = author_chip(agent);
    let tone = if agent.is_some() { ecad_widgets::prim::Tone::Agent } else { ecad_widgets::prim::Tone::Neutral };
    let r = ecad_widgets::prim::pill(ui, name, tone);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{AUTHOR}: {name}")));
}

/// A session group's row: chevron, the agent's chip, `14 changes · 20:31–20:44`, and Undo session
/// while `live`. Returns (expand or collapse clicked, Undo session clicked).
fn group_row(ui: &mut egui::Ui, g: &SessionGroup, open: bool, live: bool) -> (bool, bool) {
    let shell = ecad_widgets::SHELL;
    let text = history::group_text(g);
    let agent = match &g.author {
        ecad_model::Author::Agent(n) => n.clone(),
        ecad_model::Author::User => String::new(),
    };
    let rest = text.strip_prefix(agent.as_str()).map_or(text.as_str(), |r| r.trim_start_matches(" \u{b7} ")).to_string();
    let mut undo = false;
    let row = ui.horizontal(|ui| {
        let chevron = if open { ecad_widgets::Icon::ChevronDown } else { ecad_widgets::Icon::ChevronRight };
        let (icon, _) = ui.allocate_exact_size(vec2(ecad_widgets::tokens::size::ICON, ecad_widgets::tokens::size::ICON), Sense::hover());
        ecad_widgets::icons::paint(ui.painter(), icon, chevron, ecad_widgets::color(shell.text_2));
        author_pill(ui, Some(&agent));
        ui.label(RichText::new(rest).small().color(ecad_widgets::color(shell.text_2)));
        let end = ui.min_rect().right();
        if live {
            let b = ui.add(ecad_widgets::prim::Button::new(tr!("agent.banner.undo_session")).kind(ecad_widgets::prim::Kind::Danger).small());
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, UNDO_SESSION));
            undo = b.clicked();
        }
        end
    });
    // The row up to the button expands or collapses the group.
    let r = row.response.rect;
    let hit = egui::Rect::from_min_max(r.min, egui::pos2(row.inner.min(r.right()), r.bottom()));
    let click = ui.interact(hit, egui::Id::unique(("ecad.history.session", g.seqs.first().copied().unwrap_or(0))), Sense::click());
    click.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{SESSION_GROUP}: {text}")));
    (click.clicked() && !undo, undo)
}

impl crate::shell::app::App {
    /// History's side of the agent, once per frame: run an Undo session clicked on a
    /// group (the banner's own plan and confirmation), and keep the live session for the groups
    /// (copied only when the banner's session, steps or last change moved).
    pub(crate) fn history_agent_sync(&mut self) {
        if std::mem::take(&mut self.panel.history.undo_session) {
            self.agent_action(crate::agent::BannerAction::UndoSession);
        }
        let card = self
            .agent
            .banner
            .as_ref()
            .filter(|b| !matches!(b.state, crate::agent::BannerState::Finished | crate::agent::BannerState::Error))
            .map(|b| AgentCard { name: b.agent.clone(), steps: b.steps, paused: b.state == crate::agent::BannerState::Paused });
        if self.panel.history.agent != card {
            self.panel.history.agent = card;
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

/// A small square chip with `text` (the agent card's AI).
fn chip(ui: &mut egui::Ui, text: &str, fill: Color32, ink: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::Vec2::splat(CHIP), Sense::hover());
    ui.painter().rect_filled(r, 5.0, fill);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, text, crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL), ink);
}

/// Now, in milliseconds since 1970 (for the short times).
fn now_ms() -> Option<u64> {
    Some((crate::shell::host::host().now_ms)())
}
