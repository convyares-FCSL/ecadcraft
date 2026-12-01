//! The developer debugger panel: read-only, opened from the
//! ECAD Dev tool set (Tool Sets), never shown by default.
//!
//! It follows one trail: **selected drawing objects → ECAD IDs → model objects → the transactions
//! that touched them, with before/after values → the saved record's offset and bytes**, and keeps
//! pending changes (in memory only) visibly apart from durably saved history.
//!
//! Everything shown comes from a [`DebugSnapshot`] copied under one short lock
//! (`ProjectHandle::debug_snapshot`), released before anything is drawn. The snapshot is rebuilt
//! only when the project, its saved position, its runtime events or the selection change, or on
//! Refresh; a busy project is never waited for (the previous snapshot stays, marked stale).
//! Replay, projection, file and index checks run only when their button is pressed: their inputs
//! are copied (the project locked only for the copy), the check runs on the background pool
//! ([`ecad_engine::background`]) and its result is taken on a later frame, or dropped if the project's
//! head moved meanwhile. History at an earlier transaction is rebuilt from the panel's own copy of
//! the log.

use crate::AppError;
use cadcraft_ui_egui::i18n;
use ecad_engine::ProjectError;
use std::collections::BTreeSet;
use std::path::Path;

use ecad_engine::ProjectHandle;
use ecad_engine::background::{At, Jobs};
use ecad_engine::cad::Session;
use ecad_engine::dev::checks::{self, Check, RecordBytes};
use ecad_engine::dev::debug::{DebugSnapshot, ObjectId, RecordState, TxCursor};
use ecad_engine::dev::objects::{self, Resolved, op_view, resolve};
use ecad_model::{Author, Document, ProjectId, Transaction};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Button, IconButton, Kind, ListRow, SectionHeader, Tone};
use ecad_widgets::tokens::{radius, size, space};
use eframe::egui::{self, RichText};
use {ecad_widgets::Icon, ecad_widgets::SHELL, ecad_widgets::color};

/// The ECAD Dev Debugger button's hover text.
pub(crate) const HOVER: &str = "Read-only developer debugger: selection → ECAD IDs → model → transactions → saved records";

/// Rows per page in long lists.
pub const PAGE: usize = 100;
/// Longest JSON text shown for one value.
const MAX_JSON: usize = 20_000;
/// Ops shown for one transaction.
const MAX_OPS: usize = 200;

/// The panel's views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Selection,
    Model,
    Definitions,
    History,
    Persistence,
    /// The version 2 file's tables and snapshots.
    Storage,
    /// The version 2 file's branches.
    Branches,
    Diagnostics,
    Checks,
}

impl View {
    pub const ALL: [View; 9] = [
        View::Selection,
        View::Model,
        View::Definitions,
        View::History,
        View::Persistence,
        View::Storage,
        View::Branches,
        View::Diagnostics,
        View::Checks,
    ];

    fn title(self) -> &'static str {
        match self {
            View::Selection => i18n::t("Selection"),
            View::Model => i18n::t("Model"),
            View::Definitions => i18n::t("Definitions"),
            View::History => i18n::t("History"),
            View::Persistence => i18n::t("Persistence"),
            View::Storage => i18n::t("Storage"),
            View::Branches => i18n::t("Branches"),
            View::Diagnostics => i18n::t("Diagnostics"),
            View::Checks => i18n::t("Checks"),
        }
    }
}

/// An explicit check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckKind {
    /// Replay the history and compare with the live document.
    Replay,
    /// Reproject the open pages and compare with their drawings.
    Projection,
    /// Re-read the file and check frames, checksums, hash chain and history.
    File,
    /// Rebuild the reference index and compare it with the kept one.
    Index,
}

/// What the panel asks the app to do after drawing (things that need the project).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Refresh,
    Close,
    Check(CheckKind),
    /// Read the file's table sizes and version rows (on request: it walks the tables).
    ReadStorage,
}

/// A check that ran, and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub check: Check,
    pub time: String,
}

/// The state rebuilt for "History at seq n".
#[derive(Debug, Clone)]
pub struct Historical {
    pub seq: u64,
    pub doc: Result<Document, AppError>,
    pub focus: Option<ObjectId>,
}

/// The debugger panel's state. Nothing in it refers to the live project: it holds copies.
pub struct Debugger {
    pub open: bool,
    pub view: View,
    /// The panel's copy of the history (transactions never change once recorded).
    log: Vec<Transaction>,
    snap: Option<DebugSnapshot>,
    /// When the shown snapshot was taken.
    taken: String,
    /// Why the shown snapshot may be out of date (the project was busy at the last attempt).
    stale: Option<String>,
    /// How many snapshots were taken (for tests and the heading).
    pub builds: u64,
    /// The objects the trail follows, and what they were reached from.
    focus: Vec<ObjectId>,
    focus_from: String,
    /// The transaction the trail shows.
    tx: Option<u64>,
    record: Option<Result<RecordBytes, AppError>>,
    query: String,
    list_page: usize,
    history_page: usize,
    events_page: usize,
    /// The `Cable references` diagnostics, derived once per snapshot.
    ref_lines: Vec<String>,
    references_page: usize,
    at_text: String,
    historical: Option<Historical>,
    checks: Vec<Ran>,
    /// Checks running on the background pool.
    jobs: Jobs<Check>,
    /// The Storage view's file read, on request.
    storage: Option<(Result<checks::StorageRead, AppError>, String)>,
    /// The Branches view's rows, read after each save (a few rows), and the saved position they
    /// were read at.
    branches: Option<Result<Vec<checks::BranchRow>, AppError>>,
    branches_at: Option<(ProjectId, u64)>,
}

impl Default for Debugger {
    fn default() -> Self {
        Self {
            open: false,
            view: View::Selection,
            log: Vec::new(),
            snap: None,
            taken: String::new(),
            stale: None,
            builds: 0,
            focus: Vec::new(),
            focus_from: String::new(),
            tx: None,
            record: None,
            query: String::new(),
            list_page: 0,
            history_page: 0,
            events_page: 0,
            ref_lines: Vec::new(),
            references_page: 0,
            at_text: String::new(),
            historical: None,
            checks: Vec::new(),
            jobs: Jobs::default(),
            storage: None,
            branches: None,
            branches_at: None,
        }
    }
}

fn now() -> String {
    let secs = (crate::shell::host::host().now_ms)() / 1000;
    ecad_store::disk::utc(secs)
}

fn json_text(v: &serde_json::Value) -> String {
    let mut s = serde_json::to_string_pretty(v).unwrap_or_else(|e| i18n::format("(cannot show: {e})", &[("e", e.to_string())]));
    if s.len() > MAX_JSON {
        let mut cut = MAX_JSON;
        while !s.is_char_boundary(cut) {
            cut -= 1;
        }
        s.truncate(cut);
        s.push_str("\n… (cut)");
    }
    s
}

fn author(a: &Author) -> String {
    match a {
        Author::User => "user".into(),
        Author::Agent(n) => i18n::format("agent {n}", &[("n", n.to_string())]),
    }
}

impl Debugger {
    /// Forget everything (another project was opened).
    pub fn reset(&mut self) {
        let open = self.open;
        *self = Self { open, ..Self::default() };
    }

    /// The shown snapshot.
    pub fn snapshot(&self) -> Option<&DebugSnapshot> {
        self.snap.as_ref()
    }

    /// The panel's copy of the history.
    pub fn log(&self) -> &[Transaction] {
        &self.log
    }

    /// Why the shown snapshot may be out of date.
    pub fn stale(&self) -> Option<&str> {
        self.stale.as_deref()
    }

    /// The objects the trail follows.
    pub fn focus(&self) -> &[ObjectId] {
        &self.focus
    }

    /// The transaction the trail shows.
    pub fn selected_tx(&self) -> Option<u64> {
        self.tx
    }

    /// The record bytes read for the trail's transaction.
    pub fn record(&self) -> Option<&Result<RecordBytes, AppError>> {
        self.record.as_ref()
    }

    /// Checks run so far, oldest first.
    pub fn checks(&self) -> &[Ran] {
        &self.checks
    }

    /// The rebuilt earlier state, if one is shown.
    pub fn historical(&self) -> Option<&Historical> {
        self.historical.as_ref()
    }

    /// Take a new snapshot if anything changed (always, with `force`). The project is locked only
    /// while it is copied; a busy project keeps the previous snapshot, marked stale.
    pub fn refresh(&mut self, project: &ProjectHandle, s: &mut Session, force: bool) {
        let known = if force { None } else { self.snap.as_ref().map(|x| x.key.clone()) };
        let have = TxCursor { len: self.log.len() as u64, last: self.log.last().map(|t| t.id) };
        match project.debug_snapshot(s, known.as_ref(), have) {
            Ok(None) => self.stale = None,
            Ok(Some(snap)) => self.take(snap),
            Err(e) => self.stale = Some(e.to_string()),
        }
        self.collect();
    }

    /// Take the checks that finished at the state shown; a result computed at an earlier head is
    /// dropped. Nothing is taken while the snapshot is stale (the head may have moved unseen).
    pub fn collect(&mut self) {
        let Some(snap) = self.snap.as_ref().filter(|_| self.stale.is_none()) else { return };
        let at = At { project: snap.project, head: snap.head };
        for r in self.jobs.take(at) {
            let check = r.unwrap_or_else(|e| Check { what: "check", at_seq: at.head, ok: false, lines: vec![e.to_string()] });
            self.checks.push(Ran { check, time: now() });
        }
    }

    /// Checks started and not yet taken.
    pub fn running_checks(&self) -> usize {
        self.jobs.running()
    }

    /// Check results dropped because the project's head moved while they ran.
    pub fn dropped_checks(&self) -> u64 {
        self.jobs.dropped()
    }

    /// Wait for the running checks, at most `timeout` (tests and headless runs; the app never
    /// waits); their results are taken by the next [`Debugger::refresh`]. Whether all finished.
    pub fn wait_for_checks(&mut self, timeout: std::time::Duration) -> bool {
        self.jobs.wait(timeout)
    }

    /// Install a new snapshot.
    pub fn take(&mut self, mut snap: DebugSnapshot) {
        let other = self.snap.as_ref().is_some_and(|old| old.project != snap.project || old.base != snap.base);
        if snap.log_from == 0 || other {
            self.log.clear();
        }
        if other {
            self.storage = None;
        }
        // The Branches view follows saves: its few rows are read again when the saved position
        // moves (outside the project lock: the snapshot is already a copy).
        let at = (snap.project, snap.persisted);
        if self.branches_at != Some(at) {
            self.branches = snap.store_arc().map(|s| checks::read_branches(&s).map_err(AppError::from));
            self.branches_at = Some(at);
        }
        self.log.truncate(usize::try_from(snap.log_from).unwrap_or(usize::MAX));
        self.log.append(&mut snap.new_transactions);
        if self.tx.is_some_and(|t| t > snap.head) {
            self.tx = None;
            self.record = None;
        }
        self.ref_lines = ecad_electrical::references::cables::diagnostics(&snap.doc);
        self.snap = Some(snap);
        self.taken = now();
        self.stale = None;
        self.builds += 1;
    }

    /// Follow selected object `i` of the snapshot into the model.
    pub fn follow_selection(&mut self, i: usize) {
        let Some(snap) = &self.snap else { return };
        let Some(sel) = snap.selection.get(i) else { return };
        match sel.mapped {
            Some(m) => {
                let r = resolve(&snap.doc, m);
                self.focus = r.ids;
                self.focus_from =
                    i18n::format("handle {handle} ({entity})", &[("handle", sel.handle.hex().to_string()), ("entity", sel.entity.to_string())]);
            }
            None => {
                self.focus.clear();
                self.focus_from = i18n::format(
                    "handle {handle} ({entity}) is not an ECAD object",
                    &[("handle", sel.handle.hex().to_string()), ("entity", sel.entity.to_string())],
                );
            }
        }
        self.select_tx(None);
    }

    /// Follow one model object.
    pub fn follow_object(&mut self, id: ObjectId) {
        self.focus = vec![id];
        self.focus_from = format!("{} {}", id.kind(), id.short());
        self.select_tx(None);
    }

    /// Show transaction `seq` in the trail.
    pub fn select_tx(&mut self, seq: Option<u64>) {
        self.tx = seq;
        self.record = None;
    }

    /// The transactions that touched the followed objects, oldest first.
    pub fn touching(&self) -> Vec<u64> {
        let ids: BTreeSet<ObjectId> = self.focus.iter().copied().collect();
        if ids.is_empty() {
            return Vec::new();
        }
        self.log.iter().filter(|t| objects::touches(t, &ids)).map(|t| t.seq).collect()
    }

    /// Read the trail transaction's row from the project file (no project lock).
    pub fn read_row(&mut self) {
        let (Some(snap), Some(seq)) = (&self.snap, self.tx) else { return };
        let Some(store) = snap.store_arc() else {
            self.record = Some(Err(AppError::refused("the project has no file yet")));
            return;
        };
        if !snap.record_state(seq).in_file() {
            self.record = Some(Err(AppError::refused(format!("transaction {seq} is not in the file yet"))));
            return;
        }
        self.record = Some(checks::read_row(&store, seq, snap.tx_in(&self.log, seq)).map_err(AppError::from));
    }

    /// Rebuild the document after transaction `seq` from the panel's copy of the history (and,
    /// before the snapshot the project was opened from, from the file).
    pub fn show_at(&mut self, seq: u64) {
        let Some(snap) = &self.snap else { return };
        let doc = checks::state_at_from(snap.base, snap.history.as_ref(), &self.log, seq);
        self.historical = Some(Historical { seq, doc: doc.map_err(AppError::from), focus: None });
    }

    /// Read the Storage view's table sizes and version rows (on request).
    pub fn read_storage(&mut self) {
        let Some(snap) = &self.snap else { return };
        let read = match snap.store_arc() {
            Some(st) => checks::read_storage(&st, snap.file.path.as_deref().map(Path::new)),
            None => Err(ProjectError::refused("the project has no file yet")),
        };
        self.storage = Some((read.map_err(AppError::from), now()));
    }

    /// Start a check (only ever on request): its inputs are copied now, under one short lock where
    /// the snapshot does not hold them, and it runs on the background pool.
    pub fn run_check(&mut self, kind: CheckKind, project: &ProjectHandle, s: &mut Session) {
        let Some(snap) = &self.snap else { return };
        let at = At { project: snap.project, head: snap.head };
        let failed = |what: &'static str, e: String| Check { what, at_seq: at.head, ok: false, lines: vec![e] };
        match kind {
            CheckKind::Replay => {
                let (base, history, log, doc) = (snap.base, snap.history.clone(), self.log.clone(), snap.doc.clone());
                self.jobs.spawn(at, move || checks::verify_replay_from(base, history.as_ref(), &log, &doc));
            }
            CheckKind::Projection => match project.debug_projection_inputs(s) {
                Ok(inputs) => {
                    let at = At { head: inputs.head, ..at };
                    self.jobs.spawn(at, move || checks::verify_projection(&inputs));
                }
                Err(e) => self.checks.push(Ran { check: failed("projection", e.to_string()), time: now() }),
            },
            CheckKind::File => match snap.store_arc() {
                Some(st) => {
                    let (base, log, persisted) = (snap.base, self.log.clone(), snap.persisted);
                    self.jobs.spawn(at, move || checks::verify_store(&st, base, &log, persisted));
                }
                None => self.checks.push(Ran { check: failed("file", i18n::t("the project has no file yet").into()), time: now() }),
            },
            CheckKind::Index => match project.read(s, |p, _| (p.ledger.document().clone(), p.reference().clone(), p.ledger.head())) {
                Ok((doc, idx, head)) => self.jobs.spawn(At { head, ..at }, move || checks::verify_index(&doc, &idx, head)),
                Err(e) => self.checks.push(Ran { check: failed("reference index", e.to_string()), time: now() }),
            },
        }
    }

    /// Apply a panel action that needs the project.
    pub fn apply(&mut self, a: Action, project: &ProjectHandle, s: &mut Session) {
        match a {
            Action::Refresh => self.refresh(project, s, true),
            Action::Close => self.open = false,
            Action::Check(k) => self.run_check(k, project, s),
            Action::ReadStorage => self.read_storage(),
        }
    }

    /// Draw the panel. Returns what needs the project.
    pub fn show(&mut self, ui: &mut egui::Ui) -> Option<Action> {
        let mut action = None;
        ui.horizontal(|ui| {
            prim::body(ui, i18n::t("ECAD debugger (read-only)"), false);
            if ui.add(Button::new(i18n::t("Refresh")).small()).on_hover_text(i18n::t("Take a new snapshot now")).clicked() {
                action = Some(Action::Refresh);
            }
            if ui.add(Button::new(i18n::t("Close")).kind(Kind::Quiet).small()).clicked() {
                action = Some(Action::Close);
            }
        });
        let Some(snap) = &self.snap else {
            let words = match &self.stale {
                Some(e) => i18n::format("No snapshot yet: {e}", &[("e", e.to_string())]),
                None => i18n::t("No snapshot yet.").to_string(),
            };
            prim::body(ui, &words, true);
            return action;
        };
        prim::body(
            ui,
            &i18n::format(
                "Snapshot: {snap} of \"{name}\", taken {taken} (#{builds}).",
                &[
                    ("snap", snap.label().to_string()),
                    ("name", snap.name.to_string()),
                    ("taken", self.taken.to_string()),
                    ("builds", self.builds.to_string()),
                ],
            ),
            false,
        );
        prim::body(ui, &saved_summary(snap), false);
        if let Some(e) = &self.stale {
            prim::note(ui, &i18n::format("Stale: {e}. Showing the snapshot above.", &[("e", e.to_string())]), Tone::Warning);
        }
        // Nine views: a selector rather than a segmented choice (more than about five).
        let titles = View::ALL.map(View::title);
        let mut chosen = View::ALL.iter().position(|v| *v == self.view).unwrap_or(0);
        prim::property_row(ui, i18n::t("View"), |ui| Select::new(&mut chosen, &titles, "ecad.debug.view").width(size::LABEL_COLUMN * 2.0).show(ui));
        if let Some(v) = View::ALL.get(chosen) {
            self.view = *v;
        }
        rule(ui);
        let trail_open = !self.focus.is_empty() || self.tx.is_some() || !self.focus_from.is_empty();
        let list_height = if trail_open { ui.available_height() * 0.45 } else { ui.available_height() };
        egui::ScrollArea::vertical().id_salt("dbg_view").max_height(list_height).auto_shrink([false, true]).show(ui, |ui| match self.view {
            View::Selection => self.selection_view(ui),
            View::Model => self.model_view(ui, false),
            View::Definitions => self.model_view(ui, true),
            View::History => self.history_view(ui),
            View::Persistence => self.persistence_view(ui),
            View::Storage => {
                if self.storage_view(ui) {
                    action = Some(Action::ReadStorage);
                }
            }
            View::Branches => self.branches_view(ui),
            View::Diagnostics => self.diagnostics_view(ui),
            View::Checks => {
                if let Some(k) = self.checks_view(ui) {
                    action = Some(Action::Check(k));
                }
            }
        });
        if trail_open {
            rule(ui);
            egui::ScrollArea::vertical().id_salt("dbg_trail").auto_shrink([false, false]).show(ui, |ui| {
                self.trail(ui);
            });
        }
        action
    }

    fn selection_view(&mut self, ui: &mut egui::Ui) {
        let Some(snap) = &self.snap else { return };
        if snap.active_page.is_none() {
            prim::body(ui, i18n::t("The active drawing is not a page of the ECAD project."), true);
            return;
        }
        if snap.selection.is_empty() {
            prim::body(ui, i18n::t("Nothing is selected. Click objects in the drawing; they are listed here with their ECAD IDs."), true);
            return;
        }
        let mut follow = None;
        for (i, sel) in snap.selection.iter().enumerate() {
            let text = match sel.mapped {
                Some(m) => {
                    let r = resolve(&snap.doc, m);
                    format!("{} {} → {}", sel.entity, sel.handle.hex(), describe(&snap.doc, &r))
                }
                None => i18n::format(
                    "{entity} {handle} → not an ECAD object",
                    &[("entity", sel.entity.to_string()), ("handle", sel.handle.hex().to_string())],
                ),
            };
            if ListRow::new(&text).show(ui).on_hover_text(i18n::t("Follow it into the model and the history")).clicked() {
                follow = Some(i);
            }
        }
        if snap.selection_total > snap.selection.len() {
            prim::body(
                ui,
                &i18n::format("… and {count} more selected.", &[("count", (snap.selection_total - snap.selection.len()).to_string())]),
                true,
            );
        }
        if let Some(i) = follow {
            self.follow_selection(i);
        }
    }

    fn model_view(&mut self, ui: &mut egui::Ui, definitions: bool) {
        let Some(snap) = &self.snap else { return };
        let counts = objects::counts(&snap.doc);
        prim::body(ui, &counts.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "), true);
        if prim::SearchField::new(&mut self.query, "ecad.debug.search").show(ui).changed() {
            self.list_page = 0;
        }
        let q = self.query.trim().to_lowercase();
        let rows: Vec<(ObjectId, String)> = objects::objects(&snap.doc)
            .into_iter()
            .filter(|id| matches!(id, ObjectId::Definition(_)) == definitions)
            .map(|id| (id, objects::object_label(&snap.doc, id)))
            .filter(|(id, label)| {
                q.is_empty() || label.to_lowercase().contains(&q) || id.short().contains(&q) || id.hex().contains(&q) || id.kind().contains(&q)
            })
            .collect();
        let mut follow = None;
        pager(ui, "objects", rows.len(), &mut self.list_page);
        for (id, label) in rows.iter().skip(self.list_page * PAGE).take(PAGE) {
            let chosen = self.focus.first() == Some(id);
            if ListRow::new(&format!("{} {}  {label}", id.kind(), id.short())).selected(chosen).show(ui).clicked() {
                follow = Some(*id);
            }
        }
        if rows.is_empty() {
            prim::body(ui, if definitions { i18n::t("No embedded definitions.") } else { i18n::t("Nothing matches.") }, true);
        }
        if let Some(id) = follow {
            self.follow_object(id);
        }
    }

    fn history_view(&mut self, ui: &mut egui::Ui) {
        let Some(snap) = &self.snap else { return };
        let head = snap.head;
        let where_ = match (&snap.file.path, snap.file.in_memory && snap.file.storage.is_some()) {
            (Some(p), _) => p.clone(),
            (None, true) => i18n::t("the test store, in memory").into(),
            (None, false) => i18n::t("no file yet").into(),
        };
        prim::note(
            ui,
            &i18n::format(
                "Saved durably ({place}): transactions 1–{persisted}.",
                &[("place", where_.to_string()), ("persisted", snap.persisted.to_string())],
            ),
            Tone::Ok,
        );
        let c = snap.state_counts();
        if c.unconfirmed > 0 {
            prim::note(
                ui,
                &i18n::format(
                    "Written but not confirmed durable (Save confirms them): transactions {saved}–{unconfirmed}.",
                    &[("saved", (c.saved + 1).to_string()), ("unconfirmed", (c.saved + c.unconfirmed).to_string())],
                ),
                Tone::Warning,
            );
        }
        if c.pending > 0 {
            prim::note(
                ui,
                &i18n::format(
                    "Pending (in memory only; lost unless saved): transactions {pending}–{head}.",
                    &[("pending", (head - c.pending + 1).to_string()), ("head", head.to_string())],
                ),
                Tone::Warning,
            );
        } else {
            prim::body(ui, i18n::t("Nothing pending."), true);
        }
        ui.horizontal(|ui| {
            prim::body(ui, i18n::t("State at transaction"), true);
            TextEntry::new(&mut self.at_text, "ecad.debug.at").width(size::LABEL_COLUMN * 0.75).show(ui);
            if ui
                .add(Button::new(i18n::t("Rebuild")).small())
                .on_hover_text(i18n::t("Rebuilt from a copy of the history; the live project is unchanged"))
                .clicked()
            {
                let seq = self.at_text.trim().parse::<u64>().unwrap_or(head);
                self.show_at(seq);
            }
            if self.historical.is_some() && ui.add(Button::new(i18n::t("Hide")).kind(Kind::Quiet).small()).clicked() {
                self.historical = None;
            }
        });
        self.historical_view(ui);
        rule(ui);
        let snap = match &self.snap {
            Some(s) => s,
            None => return,
        };
        let mut pick = None;
        pager(ui, "transactions", self.log.len(), &mut self.history_page);
        for tx in self.log.iter().rev().skip(self.history_page * PAGE).take(PAGE) {
            let state = snap.record_state(tx.seq);
            let text = i18n::format(
                "#{seq} {label} ({log}, {count} ops)",
                &[
                    ("seq", tx.seq.to_string()),
                    ("label", tx.label.to_string()),
                    ("log", (ecad_file::history::tx_kind(tx, &self.log)).to_string()),
                    ("count", tx.ops.len().to_string()),
                ],
            );
            if state_row(ui, &text, state, self.tx == Some(tx.seq)).clicked() {
                pick = Some(tx.seq);
            }
        }
        if let Some(seq) = pick {
            self.select_tx(Some(seq));
        }
    }

    fn historical_view(&mut self, ui: &mut egui::Ui) {
        let Some(h) = &mut self.historical else { return };
        card().show(ui, |ui| match &h.doc {
            Err(e) => {
                prim::note(ui, &i18n::format("History at seq {seq}: {e}", &[("seq", h.seq.to_string()), ("e", e.to_string())]), Tone::Warning);
            }
            Ok(doc) => {
                prim::caption(
                    ui,
                    &i18n::format(
                        "History at seq {seq} (rebuilt from a copy of the log; the live project is unchanged)",
                        &[("seq", h.seq.to_string())],
                    ),
                );
                let counts = objects::counts(doc);
                prim::body(ui, &counts.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "), true);
                let mut pick = None;
                for id in objects::objects(doc).into_iter().filter(|i| !matches!(i, ObjectId::Item(_))).take(PAGE) {
                    let text = format!("{} {}  {}", id.kind(), id.short(), objects::object_label(doc, id));
                    if ListRow::new(&text).selected(h.focus == Some(id)).show(ui).clicked() {
                        pick = Some(id);
                    }
                }
                if let Some(id) = pick {
                    h.focus = Some(id);
                }
                if let Some(v) = h.focus.and_then(|id| objects::object_json(doc, id)) {
                    mono(ui, json_text(&v));
                }
            }
        });
    }

    fn persistence_view(&mut self, ui: &mut egui::Ui) {
        let Some(snap) = &self.snap else { return };
        let f = &snap.file;
        // A grid rather than property rows: these labels are longer than the label column.
        egui::Grid::new("dbg_persistence").num_columns(2).striped(true).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                prim::body(ui, k, true);
                // Long paths wrap instead of widening the panel.
                prim::body(ui, &v, false);
                ui.end_row();
            };
            row(i18n::t("Persistence"), f.persistence.map_or_else(String::new, |p| format!("{p:?}")));
            let file = match (&f.path, f.in_memory) {
                (Some(p), _) => p.clone(),
                (None, true) if f.storage.is_some() => i18n::t("in memory (the test store)").into(),
                (None, _) => i18n::t("none yet (Save As writes one)").into(),
            };
            row(i18n::t("File"), file);
            row(i18n::t("Writer lock"), f.lock_file.clone().unwrap_or_else(|| i18n::t("not held").into()));
            row(
                i18n::t("Saved through (file / project)"),
                format!("{} / {}", f.writer_persisted.map_or_else(|| "-".into(), |v| v.to_string()), snap.persisted),
            );
            row(
                i18n::t("Opening found"),
                f.open_report.clone().unwrap_or_else(|| i18n::t("(created in this session, not opened from a file)").into()),
            );
        });
        if let Some(r) = &f.read_only {
            prim::note(ui, &i18n::format("Read-only: {r}", &[("r", r.to_string())]), Tone::Warning);
        }
        if f.unconfirmed {
            prim::note(ui, i18n::t("The last Save As is not confirmed durable; Save confirms it."), Tone::Warning);
        }
    }

    /// The project file's facts (live, from the snapshot) and, on request, its table sizes and
    /// version rows. Returns whether the read was asked for.
    fn storage_view(&mut self, ui: &mut egui::Ui) -> bool {
        let Some(snap) = &self.snap else { return false };
        let Some(st) = &snap.file.storage else {
            prim::body(ui, i18n::t("The project has no file yet (Save As writes one)."), true);
            return false;
        };
        // A grid rather than property rows: these labels are longer than the label column.
        egui::Grid::new("dbg_storage").num_columns(2).striped(true).show(ui, |ui| {
            let mut row = |k: &str, v: String| {
                prim::body(ui, k, true);
                prim::body(ui, &v, false);
                ui.end_row();
            };
            row(i18n::t("Container"), i18n::t("version 2 (redb), codec json/1, Zstandard").into());
            row(i18n::t("Branch"), st.branch.clone());
            row(i18n::t("Head in the file"), st.head.to_string());
            row(i18n::t("Opened from (base)"), i18n::format("the snapshot at {base}", &[("base", snap.base.to_string())]));
            row(
                i18n::t("Latest snapshot"),
                i18n::format(
                    "{snapshot_seq} (every {snapshot_every} transactions)",
                    &[("snapshot_seq", st.snapshot_seq.to_string()), ("snapshot_every", st.snapshot_every.to_string())],
                ),
            );
            row(
                i18n::t("Last save"),
                st.last_save.as_ref().map_or_else(
                    || i18n::t("none in this session").into(),
                    |l| {
                        i18n::format(
                            "transactions {first_seq}–{last_seq}, {bytes} bytes, {chunks_written} new chunks, {snapshots} snapshots",
                            &[
                                ("first_seq", l.first_seq.to_string()),
                                ("last_seq", l.last_seq.to_string()),
                                ("bytes", l.bytes.to_string()),
                                ("chunks_written", l.chunks_written.to_string()),
                                ("snapshots", l.snapshots.to_string()),
                            ],
                        )
                    },
                ),
            );
            row(i18n::t("Writable"), if st.writable { "yes".into() } else { i18n::t("no (read-only)").into() });
        });
        let ask = ui
            .add(Button::new(i18n::t("Read table sizes")).small())
            .on_hover_text(i18n::t("Reads the file's tables and version rows (on request; the project is not locked)"))
            .clicked();
        if let Some((read, when)) = &self.storage {
            prim::body(ui, &i18n::format("Read {when}:", &[("when", when.to_string())]), true);
            match read {
                Ok(r) => {
                    prim::body(ui, &i18n::format("File: {file_bytes} bytes", &[("file_bytes", r.file_bytes.to_string())]), false);
                    egui::Grid::new("dbg_tables").num_columns(5).striped(true).show(ui, |ui| {
                        for h in ["table", "rows", i18n::t("stored bytes"), "metadata", "fragmented"] {
                            prim::caption(ui, h);
                        }
                        ui.end_row();
                        for t in &r.tables {
                            prim::body(ui, t.name, false);
                            prim::body(ui, &t.rows.to_string(), false);
                            prim::body(ui, &t.stored_bytes.to_string(), false);
                            prim::body(ui, &t.metadata_bytes.to_string(), false);
                            prim::body(ui, &t.fragmented_bytes.to_string(), false);
                            ui.end_row();
                        }
                    });
                    prim::body(ui, &i18n::format("{count} version rows:", &[("count", r.versions.len().to_string())]), false);
                    for (b, kind, name, seq, chunks) in r.versions.iter().rev().take(PAGE) {
                        prim::body(
                            ui,
                            &i18n::format(
                                "{b}: {kind} {name} at {seq} ({chunks} chunks)",
                                &[
                                    ("b", b.to_string()),
                                    ("kind", kind.to_string()),
                                    ("name", format!("{:?}", name)),
                                    ("seq", seq.to_string()),
                                    ("chunks", chunks.to_string()),
                                ],
                            ),
                            true,
                        );
                    }
                }
                Err(e) => {
                    prim::note(ui, &e.to_string(), Tone::Warning);
                }
            }
        }
        ask
    }

    /// The version 2 file's branches: name, status, head, rows, fork point.
    fn branches_view(&mut self, ui: &mut egui::Ui) {
        match &self.branches {
            None => {
                prim::body(ui, i18n::t("The project has no version 2 file yet (Save As writes one)."), true);
            }
            Some(Err(e)) => {
                prim::note(ui, &e.to_string(), Tone::Warning);
            }
            Some(Ok(rows)) => {
                prim::body(ui, i18n::t("Each branch is its own append-only log; a branch starts after a transaction of its parent."), true);
                for b in rows {
                    let from = match &b.fork {
                        Some((p, seq)) => i18n::format("forked from {p} after transaction {seq}", &[("p", p.to_string()), ("seq", seq.to_string())]),
                        None => i18n::t("from the project root").into(),
                    };
                    card().show(ui, |ui| {
                        prim::body(ui, &format!("{} ({})", b.name, b.status), false);
                        prim::body(
                            ui,
                            &i18n::format(
                                "head {head}, {rows} rows, {from}{release_line}",
                                &[
                                    ("head", b.head.to_string()),
                                    ("rows", b.rows.to_string()),
                                    ("from", from.to_string()),
                                    ("release_line", (if b.release_line { i18n::t(", release line") } else { "" }).to_string()),
                                ],
                            ),
                            true,
                        );
                        mono(
                            ui,
                            i18n::format("ID {id}  head chain {head_chain}", &[("id", b.id.to_string()), ("head_chain", b.head_chain.to_string())]),
                        );
                    });
                    ui.add_space(space::XS);
                }
            }
        }
    }

    fn diagnostics_view(&mut self, ui: &mut egui::Ui) {
        let Some(snap) = &self.snap else { return };
        prim::caption(ui, i18n::t("Pages"));
        for p in &snap.pages {
            let line = i18n::format(
                "{title} {id}: {_}{unavailable}",
                &[
                    ("title", p.title.to_string()),
                    ("id", p.id.short().to_string()),
                    (
                        "_",
                        (match (p.uid, p.mapped, p.map_consistent) {
                            (Some(_), Some(n), Some(true)) => i18n::format("open, {n} mapped handles", &[("n", n.to_string())]),
                            (Some(_), Some(n), _) => i18n::format("open, {n} mapped handles, handle map NOT one-to-one", &[("n", n.to_string())]),
                            _ => "closed".to_string(),
                        })
                        .to_string(),
                    ),
                    ("unavailable", (if p.unavailable { i18n::t(", UNAVAILABLE (reopen it)") } else { "" }).to_string()),
                ],
            );
            prim::body(ui, &line, false);
        }
        rule(ui);
        // Derived once per snapshot from its copy of the document, never saved; paged.
        prim::caption(ui, i18n::t("Cable references"));
        pager(ui, "references", self.ref_lines.len(), &mut self.references_page);
        for line in self.ref_lines.iter().skip(self.references_page * PAGE).take(PAGE) {
            prim::body(ui, line, false);
        }
        rule(ui);
        prim::caption(ui, i18n::t("Runtime events (diagnostics; never saved in the project)"));
        pager(ui, "events", snap.events.len(), &mut self.events_page);
        for e in snap.events.iter().rev().skip(self.events_page * PAGE).take(PAGE) {
            let line = i18n::format(
                "#{n} {kind}{c} at seq {seq}: {message}",
                &[
                    ("n", e.n.to_string()),
                    ("kind", format!("{:?}", e.kind)),
                    ("c", (e.command.as_deref().map_or_else(String::new, |c| format!(" [{c}]"))).to_string()),
                    ("seq", e.seq.to_string()),
                    ("message", e.message.to_string()),
                ],
            );
            prim::body(ui, &line, false);
        }
    }

    fn checks_view(&mut self, ui: &mut egui::Ui) -> Option<CheckKind> {
        let mut run = None;
        prim::body(ui, i18n::t("Checks run only when asked, on copies, and never change the project."), true);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add(Button::new(i18n::t("Verify replay")).small())
                .on_hover_text(i18n::t("Replay the history and compare with the live document"))
                .clicked()
            {
                run = Some(CheckKind::Replay);
            }
            if ui
                .add(Button::new(i18n::t("Verify projection")).small())
                .on_hover_text(i18n::t("Reproject the open pages and compare with their drawings"))
                .clicked()
            {
                run = Some(CheckKind::Projection);
            }
            if ui.add(Button::new(i18n::t("Verify file")).small()).on_hover_text(i18n::t("Re-read the file: rows, hash chain, history")).clicked() {
                run = Some(CheckKind::File);
            }
            if ui
                .add(Button::new(i18n::t("Check index")).small())
                .on_hover_text(i18n::t("Rebuild the reference index from a copy and compare it with the kept one"))
                .accessible_name("ecad.debug.referencecheck")
                .clicked()
            {
                run = Some(CheckKind::Index);
            }
        });
        let running = self.jobs.running();
        if running > 0 {
            prim::note(
                ui,
                &i18n::format("Running {running}…", &[("running", i18n::count(running as u64, "{n} check", "{n} checks"))]),
                Tone::Neutral,
            );
            // The result arrives on the background pool's channel: look again shortly.
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
        let dropped = self.jobs.dropped();
        if dropped > 0 {
            prim::body(
                ui,
                &i18n::format(
                    "{dropped} dropped: the project changed while the check ran.",
                    &[("dropped", i18n::count(dropped, "{n} result", "{n} results"))],
                ),
                true,
            );
        }
        for r in self.checks.iter().rev() {
            let head = i18n::format(
                "{ok} {what} at seq {at_seq}, {time}",
                &[
                    ("ok", (if r.check.ok { "PASS" } else { "FAIL" }).to_string()),
                    ("what", r.check.what.to_string()),
                    ("at_seq", r.check.at_seq.to_string()),
                    ("time", r.time.to_string()),
                ],
            );
            prim::note(ui, &head, if r.check.ok { Tone::Ok } else { Tone::Warning });
            for l in &r.check.lines {
                prim::body(ui, &format!("  {l}"), true);
            }
        }
        run
    }

    fn trail(&mut self, ui: &mut egui::Ui) {
        let Some(snap) = &self.snap else { return };
        prim::caption(ui, &i18n::format("Trail from {focus_from}", &[("focus_from", self.focus_from.to_string())]));
        // ECAD IDs → model objects (live values).
        for id in &self.focus {
            let label = objects::object_label(&snap.doc, *id);
            fold(ui, ui.scope_id().with(("dbg_obj", id.hex(), id.kind())), &format!("{} {} {label}", id.kind(), id.short()), |ui| {
                mono(ui, i18n::format("ID {id}", &[("id", id.hex().to_string())]));
                let users = objects::used_by(&snap.doc, *id);
                if !users.is_empty() {
                    let shown: Vec<String> = users.iter().take(PAGE).map(|u| format!("{} {}", u.kind(), u.short())).collect();
                    prim::body(
                        ui,
                        &i18n::format(
                            "Used by: {shown}{users}",
                            &[("shown", shown.join(", ").to_string()), ("users", (if users.len() > PAGE { ", …" } else { "" }).to_string())],
                        ),
                        false,
                    );
                }
                match objects::object_json(&snap.doc, *id) {
                    Some(v) => mono(ui, json_text(&v)),
                    None => prim::body(ui, i18n::t("Not in the live model (deleted or never created)."), true),
                };
            });
        }
        // → the transactions that touched them.
        let touching = self.touching();
        if !self.focus.is_empty() {
            prim::body(ui, &i18n::format("Transactions that touched them: {count}", &[("count", touching.len().to_string())]), false);
        }
        let mut pick = None;
        for seq in touching.iter().rev().take(PAGE) {
            let Some(tx) = snap.tx_in(&self.log, *seq) else { continue };
            let state = snap.record_state(*seq);
            if state_row(ui, &format!("#{} {}", seq, tx.label), state, self.tx == Some(*seq)).clicked() {
                pick = Some(*seq);
            }
        }
        if let Some(seq) = pick {
            self.tx = Some(seq);
            self.record = None;
        }
        // → the transaction, its ops with before/after values, and its record.
        let Some(seq) = self.tx else { return };
        let Some(tx) = snap.tx_in(&self.log, seq) else { return };
        let state = snap.record_state(seq);
        rule(ui);
        prim::note(ui, &i18n::format("Transaction #{seq}: {label}", &[("seq", seq.to_string()), ("label", tx.label.to_string())]), state_tone(state));
        prim::body(
            ui,
            &i18n::format(
                "{log}, by {author}, {ms}, ID {id}",
                &[
                    ("log", (ecad_file::history::tx_kind(tx, &self.log)).to_string()),
                    ("author", author(&tx.author).to_string()),
                    ("ms", (tx.time_ms.map_or_else(|| i18n::t("time unknown").into(), |ms| ecad_store::disk::utc(ms / 1000))).to_string()),
                    ("id", tx.id.short().to_string()),
                ],
            ),
            true,
        );
        let command = snap.events.iter().find(|e| e.seq == seq && e.command.is_some());
        if let Some(e) = command {
            prim::body(
                ui,
                &i18n::format(
                    "Recorded by command {command} (event #{n} {kind})",
                    &[("command", (e.command.as_deref().unwrap_or("")).to_string()), ("n", e.n.to_string()), ("kind", format!("{:?}", e.kind))],
                ),
                true,
            );
        }
        let mut read_row = false;
        match state {
            RecordState::Saved | RecordState::Unconfirmed => {
                let what = if state.durable() { i18n::t("Saved") } else { i18n::t("Written but NOT confirmed durable") };
                ui.horizontal_wrapped(|ui| {
                    prim::body(ui, &i18n::format("{what}: a row of the file's transactions table.", &[("what", what.to_string())]), false);
                    read_row = ui.add(Button::new(i18n::t("Read row")).small()).clicked();
                });
            }
            RecordState::Pending => {
                prim::note(ui, i18n::t("Pending: only in memory, not in the file. Save writes it."), Tone::Warning);
            }
            RecordState::NotSaved => {
                prim::body(ui, i18n::t("This project has no persistence; nothing is saved."), false);
            }
        }
        match &self.record {
            Some(Ok(r)) => {
                match &r.check {
                    Ok(()) => prim::note(
                        ui,
                        &i18n::format("The row ({stored} bytes stored) holds exactly this transaction.", &[("stored", r.stored.to_string())]),
                        Tone::Ok,
                    ),
                    Err(e) => prim::note(ui, &format!("The bytes do NOT match: {e}"), Tone::Warning),
                };
                mono(ui, objects::printable(&r.shown));
                if r.truncated {
                    prim::body(ui, &i18n::format("… cut at {count} bytes", &[("count", r.shown.len().to_string())]), true);
                }
            }
            Some(Err(e)) => {
                prim::note(ui, &e.to_string(), Tone::Warning);
            }
            None => {}
        }
        prim::body(
            ui,
            &i18n::format("{count} ops, with the values they replaced (before) and set (after):", &[("count", tx.ops.len().to_string())]),
            false,
        );
        for (i, op) in tx.ops.iter().take(MAX_OPS).enumerate() {
            let v = op_view(op);
            let targets = v.targets.iter().map(|t| t.short()).collect::<Vec<_>>().join(", ");
            fold(ui, ui.scope_id().with(("dbg_op", seq, i)), &format!("{} {}  {targets}", i + 1, v.name), |ui| {
                prim::caption(ui, "before:");
                mono(ui, v.before.as_ref().map_or_else(|| "(none)".into(), json_text));
                prim::caption(ui, "after:");
                mono(ui, v.after.as_ref().map_or_else(|| "(none)".into(), json_text));
            });
        }
        if tx.ops.len() > MAX_OPS {
            prim::body(ui, &i18n::format("… {ops} more ops", &[("ops", (tx.ops.len() - MAX_OPS).to_string())]), true);
        }
        if read_row {
            self.read_row();
        }
    }
}

/// The heading's line on saved, unconfirmed and pending transactions.
pub fn saved_summary(snap: &DebugSnapshot) -> String {
    let c = snap.state_counts();
    let mut s = i18n::format("Saved through transaction {saved}", &[("saved", c.saved.to_string())]);
    if c.unconfirmed > 0 {
        s.push_str(&i18n::format(
            "; {unconfirmed} written but not confirmed durable (Save confirms them)",
            &[("unconfirmed", c.unconfirmed.to_string())],
        ));
    }
    s.push_str(&i18n::format("; {pending} pending (in memory only).", &[("pending", c.pending.to_string())]));
    let pending = c.unconfirmed + c.pending;
    if pending != snap.unsaved {
        s.push_str(&i18n::format(
            " The Project panel counts {unsaved}: a new project's own setup is not counted as a change until the project has a file.",
            &[("unsaved", snap.unsaved.to_string())],
        ));
    }
    s
}

/// Durable records in the ok tone, everything else (pending, unconfirmed) as a warning.
fn state_tone(state: RecordState) -> Tone {
    if state.durable() { Tone::Ok } else { Tone::Warning }
}

/// A transaction's list row: its text, and its record state at the right in the state's tone.
fn state_row(ui: &mut egui::Ui, text: &str, state: RecordState, chosen: bool) -> egui::Response {
    ListRow::new(text).selected(chosen).show_with(ui, |ui| {
        prim::note(ui, &format!("[{}]", state.label()), state_tone(state));
    })
}

/// A data line (JSON, record bytes, IDs) in the code font.
fn mono(ui: &mut egui::Ui, text: String) -> egui::Response {
    ui.label(RichText::new(text).monospace().color(color(SHELL.text)))
}

/// A hairline between parts of the panel, across its width.
fn rule(ui: &mut egui::Ui) {
    let full = ui.max_rect().x_range();
    ecad_widgets::panel::rule(ui, full);
}

/// The inset card a rebuilt state or a branch is shown in.
fn card() -> egui::Frame {
    egui::Frame::new().fill(color(SHELL.raised)).corner_radius(ecad_widgets::style::corner(radius::INSET_CARD)).inner_margin(space::M)
}

/// A folding section (closed at first), its open state kept under `id`; `add` draws its body.
fn fold(ui: &mut egui::Ui, id: egui::Id, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    let mut open = ui.data_mut(|d| d.get_temp::<bool>(id)).unwrap_or(false);
    SectionHeader::new(&mut open, title).show(ui);
    ui.data_mut(|d| d.insert_temp(id, open));
    if open {
        ui.indent(id, add);
    }
}

/// A resolved selection in words.
fn describe(doc: &Document, r: &Resolved) -> String {
    let mut chunks = Vec::new();
    if let Some(i) = r.item {
        chunks.push(i18n::format("item {i}", &[("i", i.short().to_string())]));
    }
    if let Some(t) = r.connection_point {
        chunks.push(i18n::format(
            "connection point {t} {t2}",
            &[("t", t.short().to_string()), ("t2", (objects::object_label(doc, ObjectId::ConnectionPoint(t))).to_string())],
        ));
    }
    if let Some(rep) = r.representation {
        chunks.push(format!("{} {}", rep.short(), objects::object_label(doc, ObjectId::Representation(rep))));
    }
    if let Some(s) = r.subject {
        let id = ObjectId::from(s);
        chunks.push(format!("{} {} {}", id.kind(), id.short(), objects::object_label(doc, id)));
    }
    if chunks.is_empty() { i18n::t("not found in the model").into() } else { chunks.join(" → ") }
}

/// Previous/next buttons for a list of `n` rows.
fn pager(ui: &mut egui::Ui, what: &str, n: usize, page: &mut usize) {
    let pages = n.div_ceil(PAGE).max(1);
    *page = (*page).min(pages - 1);
    if pages <= 1 {
        return;
    }
    ui.horizontal(|ui| {
        if ui.add_enabled(*page > 0, IconButton::new(Icon::ChevronLeft, i18n::t("Previous page"))).clicked() {
            *page -= 1;
        }
        prim::body(
            ui,
            &i18n::format(
                "{what} page {page} of {pages} ({n})",
                &[("what", what.to_string()), ("page", (*page + 1).to_string()), ("pages", pages.to_string()), ("n", n.to_string())],
            ),
            true,
        );
        if ui.add_enabled(*page + 1 < pages, IconButton::new(Icon::ChevronRight, i18n::t("Next page"))).clicked() {
            *page += 1;
        }
    });
}
