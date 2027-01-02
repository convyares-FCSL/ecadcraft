//! The commit paths' shared half: applying edits, the change log, and refreshing and redrawing pages.

use crate::ProjectError;
use crate::project::*;
use ecad_electrical::ErrorKind;

use ecad_electrical::views::Changes;

/// How many recent changes [`Project::changes_since`] can answer for.
pub(super) const CHANGE_LOG: usize = 64;

/// One change the project went through (a transaction, an undo or redo, a view switch): its
/// number and the pages whose drawing it could change (`None`: any page). Session only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub n: u64,
    pub pages: Option<BTreeSet<PageId>>,
    /// What it could change in the Devices list (the Devices feed, `ecad_electrical::views::DevicesFeed`).
    pub devices: ecad_electrical::devices::device_list::DeviceTouch,
    /// The objects whose Properties rows it could change (the Properties feed, `ecad_electrical::views::PropsFeed`); `None`: any.
    pub props: Option<BTreeSet<ecad_model::ObjectRef>>,
    /// Whether it could change the Pages tree (the tree feed, `ecad_electrical::views::TreeFeed`).
    pub tree: bool,
}

impl Project {
    /// A number that changes exactly when [`Project::page_rows`] could differ (update map of the
    /// Project panel's rows): a page added or removed, or given another page type (rename and move are a remove and
    /// an add, [`ecad_electrical::devices::device_list::DeviceTouch::pages`]), or a page becoming available or
    /// unavailable. Every other change (drawing edits, devices, undo or redo of those, view
    /// switches) leaves it alone, so the panel keeps its rows.
    pub fn page_list_version(&self) -> u64 {
        self.counts.page_list_version
    }

    /// The general reference index, kept by the views' pipeline
    /// (`ecad_electrical::views::ReferencesView`).
    pub fn reference(&self) -> &ecad_electrical::references::devices::index::RefIndex {
        self.derived.references()
    }

    /// The kept connector index, kept by the views' pipeline
    /// (`ecad_electrical::views::ConnectorsView`).
    pub fn connectors(&self) -> &ecad_electrical::connectors::Index {
        self.derived.connectors()
    }

    /// The derived views: another document state's are read through
    /// [`ecad_electrical::views::Views::detached`].
    pub fn derived(&self) -> &ecad_electrical::views::Views {
        &self.derived
    }

    /// The derived views, to put a kept view out of step on purpose (tests of verify mode only).
    #[cfg(feature = "test-support")]
    pub fn views_mut(&mut self) -> &mut ecad_electrical::views::Views {
        &mut self.derived
    }

    /// Whether the kept frame is marked to be drawn again (tests of the frame's map only).
    #[cfg(feature = "test-support")]
    pub fn frame_is_stale(&self) -> bool {
        self.frame.stale
    }

    /// Number of the last change the project went through (a transaction, an undo or redo, a view
    /// switch); 0 before the first. Cheap: callers compare it every frame.
    pub fn change_count(&self) -> u64 {
        self.counts.change_count
    }

    /// The state a background job copied from this project would be for.
    pub fn at(&self) -> crate::background::At {
        crate::background::At { project: self.id, head: self.ledger.head() }
    }

    /// The pages whose drawing the changes after change `n` could have changed: `Some(empty)`
    /// when none, `None` when any page could have changed or the changes are too old to tell.
    pub fn changes_since(&self, n: u64) -> Option<BTreeSet<PageId>> {
        if n >= self.counts.change_count {
            return Some(BTreeSet::new());
        }
        if self.counts.changes.front().is_none_or(|c| c.n > n + 1) {
            return None;
        }
        let mut out = BTreeSet::new();
        for c in self.counts.changes.iter().filter(|c| c.n > n) {
            out.extend(c.pages.as_ref()?.iter().copied());
        }
        Some(out)
    }

    /// [`Project::changes_since`] for a picture of a page, with the pages drawn from the report models: any change may
    /// change what these show, and an edit does not work out whether it did.
    pub fn shown_changes_since(&self, n: u64) -> Option<BTreeSet<PageId>> {
        let mut out = self.changes_since(n)?;
        if n < self.counts.change_count {
            let doc = self.ledger.document();
            out.extend(doc.pages().keys().filter(|p| ecad_electrical::pages::generated::kind_of(doc, **p).is_some()));
            out.extend(doc.pages().keys().filter(|p| ecad_electrical::pages::generated::shows_reports(doc, **p)));
        }
        Some(out)
    }

    /// What the changes after change `n` could change in the Devices list, together; `None` when
    /// the changes are too old to tell (rebuild the list).
    pub fn device_changes_since(&self, n: u64) -> Option<ecad_electrical::devices::device_list::DeviceTouch> {
        let mut out = ecad_electrical::devices::device_list::DeviceTouch::default();
        if n >= self.counts.change_count {
            return Some(out);
        }
        if self.counts.changes.front().is_none_or(|c| c.n > n + 1) {
            return None;
        }
        for c in self.counts.changes.iter().filter(|c| c.n > n) {
            out.devices.extend(c.devices.devices.iter().copied());
            out.pages |= c.devices.pages;
            out.settings |= c.devices.settings;
        }
        Some(out)
    }

    /// The objects whose Properties rows the changes after change `n` could have changed, together;
    /// `None` when any could have, or the changes are too old to tell (rebuild the copy).
    pub fn props_changes_since(&self, n: u64) -> Option<BTreeSet<ecad_model::ObjectRef>> {
        if n >= self.counts.change_count {
            return Some(BTreeSet::new());
        }
        if self.counts.changes.front().is_none_or(|c| c.n > n + 1) {
            return None;
        }
        let mut out = BTreeSet::new();
        for c in self.counts.changes.iter().filter(|c| c.n > n) {
            out.extend(c.props.as_ref()?.iter().copied());
        }
        Some(out)
    }

    /// The images whose bytes the file lacks are now `lost`: the checks say it. No step, and no page changes.
    pub(crate) fn set_lost_images(&mut self, lost: ecad_electrical::checks::images::LostImages) {
        self.derived.set_lost_images(self.ledger.document(), lost);
        self.counts.change_count += 1;
        let n = self.counts.change_count;
        self.counts.changes.push_back(Change {
            n,
            pages: Some(BTreeSet::new()),
            devices: Default::default(),
            props: Some(BTreeSet::new()),
            tree: false,
        });
    }

    pub(super) fn record_change(
        &mut self, pages: Option<BTreeSet<PageId>>, devices: ecad_electrical::devices::device_list::DeviceTouch,
        props: Option<BTreeSet<ecad_model::ObjectRef>>, tree: bool,
    ) {
        self.display.goto_ring = None;
        self.refresh_pending();
        self.indexes.tag_high.catch_up(&self.ledger);
        if devices.pages || tree {
            self.counts.page_list_version += 1;
        }
        self.counts.change_count += 1;
        self.counts.changes.push_back(Change { n: self.counts.change_count, pages, devices, props, tree });
        while self.counts.changes.len() > CHANGE_LOG {
            self.counts.changes.pop_front();
        }
    }

    /// Bring every open page's drawing and map in line with the document (handles kept where
    /// objects remain). Pages that fail are rebuilt from scratch; if that fails too, the page view
    /// becomes unavailable.
    pub(crate) fn refresh_pages(&mut self, pg: &mut Pages<'_>, command: Option<&str>) {
        // An unavailable page stays a placeholder until it is closed and reopened.
        let pages: Vec<PageId> = self.pages.iter().filter(|(_, v)| v.uid.is_some() && !v.unavailable).map(|(p, _)| *p).collect();
        for page in pages {
            self.refresh_page(pg, page, command, None, false);
        }
        self.sync_saved(pg);
    }

    /// Project one page; `committed` is the engine's drawing (with its new handles already in the
    /// map) after a canvas commit, used as the base and for the normal-path fidelity check.
    /// `recovery` marks a reprojection with fresh handles (a recovery); it and any rebuild are
    /// checked by [`verify_page`](crate::dev::verify::verify_page) instead, which does not rely on handle numbers.
    pub(crate) fn refresh_page(
        &mut self, pg: &mut Pages<'_>, page: PageId, command: Option<&str>, committed: Option<(&Arc<Drawing>, &BTreeSet<Handle>)>, recovery: bool,
    ) {
        let Some(view) = self.pages.get_mut(&page) else { return };
        let Some(uid) = view.uid else { return };
        let Some(current) = pg.doc(uid).map(|st| st.doc.clone()) else { return };
        let current = Some(current);
        let base = committed.map(|(d, _)| d.clone()).or(current).unwrap_or_else(|| Arc::new(page_base(self.ledger.document())));
        // The page gets a new map below, whatever becomes of the drawing.
        let prev = std::mem::take(&mut view.map);
        let head = self.ledger.head();
        self.counts.projections += 1;
        let first =
            if self.take_projection_fault() { Err(ProjectError::refused("injected projection failure")) } else { self.project(page, &base, &prev) };
        // Only a normal projection keeps the engine's handles, so only then is fidelity comparable.
        let normal = first.is_ok();
        let result = match first {
            Ok(r) => Ok(r),
            Err(e) => {
                self.events.record(EventKind::ProjectionFailed, command, head, Some(page), e.to_string());
                let rebuilt = if self.take_projection_fault() {
                    Err(ProjectError::refused("injected rebuild failure"))
                } else {
                    // Rebuild from scratch: fresh handles, nothing trusted from the failed state.
                    self.project(page, &page_base(self.ledger.document()), &HandleMap::default())
                };
                match &rebuilt {
                    Ok(_) => self.events.record(EventKind::ProjectionRebuilt, command, head, Some(page), "drawing and map rebuilt from the document"),
                    Err(e) => self.events.record(EventKind::PageUnavailable, command, head, Some(page), e.to_string()),
                }
                rebuilt
            }
        };
        // Recovery path: fresh handles, so the check is by content against the document.
        let result = match result {
            Ok((d, map)) if recovery || !normal => {
                let reports = self.drawn_from();
                let v = crate::dev::verify::verify_page_pending(
                    self.ledger.document(),
                    page,
                    &d,
                    &map,
                    &self.display.views,
                    self.tolerance,
                    self.display.extras,
                    self.frame.as_of,
                    self.sheet_index(page),
                    reports.as_ref(),
                    self.display.sheet,
                );
                if v.ok() {
                    self.events.record(EventKind::RecoveryVerified, command, head, Some(page), v.summary());
                    Ok((d, map))
                } else {
                    self.events.record(EventKind::RecoveryVerificationFailed, command, head, Some(page), v.summary());
                    self.events.record(EventKind::PageUnavailable, command, head, Some(page), "rebuilt page did not verify");
                    Err(ProjectError::refused(v.summary()))
                }
            }
            r => r,
        };
        let title = self.page_title(page);
        let Some(st) = pg.doc_mut(uid) else { return };
        match result {
            Ok((d, map)) => {
                if let Some((committed, amended)) = committed.filter(|_| normal) {
                    // Fan lines are recomputed from the document (a terminal moved by M2 moves
                    // them), so they are not compared with what the engine committed.
                    let mut amended = amended.clone();
                    amended.extend(prev.fan_handles().chain(map.fan_handles()));
                    // Reference texts are derived too: moving a reference point or a
                    // member route moves or rewrites them.
                    amended.extend(prev.ref_text_handles().chain(map.ref_text_handles()));
                    // Tag texts and terminal labels follow their symbols.
                    amended.extend(prev.tag_text_handles().chain(map.tag_text_handles()));
                    // Wire labels follow their routes and nets.
                    amended.extend(prev.label_handles().chain(map.label_handles()));
                    // Contact texts and mirror tables follow their device.
                    amended.extend(prev.device_reference_handles().chain(map.device_reference_handles()));
                    // The dots and strokes of the T's, which move with the lines that meet there.
                    amended.extend(prev.tee_handles().chain(map.tee_handles()));
                    // A panel layout is computed: a label moved or deleted moves the others and the lines they cut.
                    let panel = |h: Handle| [&prev, &map].iter().any(|m| matches!(m.get(h), Some(Mapped::Panel(_))));
                    let mismatched = fidelity_mismatches(committed, &d, |h| panel(h) || amended.contains(&h));
                    if !mismatched.is_empty() {
                        self.events.record(
                            EventKind::FidelityMismatch,
                            command,
                            head,
                            Some(page),
                            format!("{} objects differ from the projection; the projection was kept", mismatched.len()),
                        );
                    }
                }
                let changed = st.doc.model != d.model || st.doc.groups != d.groups || st.doc.blocks != d.blocks || st.doc.layers != d.layers;
                if changed {
                    st.selection.retain(|h| map.get(*h).is_some());
                    st.doc = Arc::new(d);
                    st.revision += 1;
                }
                st.title = title;
                if let Some(v) = self.pages.get_mut(&page) {
                    v.map = map;
                    v.last = Some(st.doc.clone());
                    if v.unavailable {
                        v.unavailable = false;
                        self.counts.page_list_version += 1;
                    }
                }
            }
            Err(_) => {
                st.doc = Arc::new(placeholder_drawing());
                st.title = format!("{title}{UNAVAILABLE_SUFFIX}");
                st.selection.clear();
                st.revision += 1;
                if let Some(v) = self.pages.get_mut(&page) {
                    v.map = HandleMap::default();
                    v.last = Some(st.doc.clone());
                    if !v.unavailable {
                        v.unavailable = true;
                        self.counts.page_list_version += 1;
                    }
                }
                pg.echo("This page could not be drawn; it is unavailable until it is closed and reopened. The project is intact and can be saved.");
            }
        }
    }

    /// After a transaction that is not a drawing commit (an ECAD command's JSON form, undo, redo)
    /// or a view switch: redraw the active page, the only page drawn. Other pages are
    /// projected when they become active, so nothing else is marked or redrawn.
    pub(crate) fn redraw_window(&mut self, pg: &mut Pages<'_>, command: Option<&str>) {
        if let Some(page) = self.active_page().filter(|p| self.pages.get(p).is_some_and(|v| !v.unavailable)) {
            self.refresh_page(pg, page, command, None, false);
        }
        self.sync_saved(pg);
    }

    /// The page to show when the last transaction deleted the page shown with its fitted plate: the overview of the plate's enclosure.
    /// A command that deletes pages by name opens another itself.
    fn instead_of_deleted(&self) -> Option<PageId> {
        let doc = self.ledger.document();
        let active = self.active_page().filter(|p| !doc.pages().contains_key(p))?;
        let kind = self.ledger.log().last()?.ops.iter().find_map(|op| match op {
            Op::RemovePage { id, page, .. } if *id == active => Some(page.kind),
            _ => None,
        })?;
        kind.plate()?;
        ecad_electrical::panel::page_of(doc, kind.enclosure()?).or_else(|| doc.page_order().first().copied())
    }

    /// After a commit, undo or redo whose touched pages are `pages` (`None`: any page): redraw the
    /// active page only when the change could alter it. The touched set names the page's own objects, its
    /// references and its numbered wires; a page drawn from the report models follows them
    /// ([`Project::follow_reports`]); the kept frame
    /// (title block, Total, the pending Rev box) has its own update map, `frame_stale`. A frame
    /// kept for another page means the active page's frame is not kept, so it is drawn.
    pub(super) fn redraw_touched(&mut self, pg: &mut Pages<'_>, command: Option<&str>, pages: Option<&BTreeSet<PageId>>) {
        let active = self.active_page();
        let frame_other = self.frame.drawn.as_ref().is_none_or(|(p, _, _)| Some(*p) != active);
        let touched = match (pages, active) {
            (Some(set), Some(a)) => set.contains(&a),
            _ => true,
        };
        if touched || self.frame.stale || frame_other {
            self.redraw_window(pg, command);
        } else {
            self.sync_saved(pg);
        }
    }

    /// Commit ECAD-made ops (Path A) and refresh the open pages.
    ///
    /// # Errors
    /// Validation failure; nothing changes.
    pub(crate) fn apply_edit(&mut self, pg: &mut Pages<'_>, command: &str, label: &str, ops: Vec<Op>) -> Result<ecad_model::TxId, CmdError> {
        self.apply_tx(pg, command, label, ops, ecad_model::TxKind::Edit).map_err(CmdError::from)
    }

    /// Commit a Restore: `ops` as one transaction of its own kind. It records exactly the state it returns to, wire
    /// numbers included.
    ///
    /// # Errors
    /// As [`Project::apply_edit`].
    pub(crate) fn apply_restore(&mut self, pg: &mut Pages<'_>, label: &str, ops: Vec<Op>) -> Result<ecad_model::TxId, CmdError> {
        self.apply_tx(pg, "restore", label, ops, ecad_model::TxKind::Restore).map_err(CmdError::from)
    }

    /// Commit a merge: `ops` as one transaction of `kind` (a merge), updated in the
    /// views as any commit (their update maps; no special path).
    ///
    /// # Errors
    /// As [`Project::apply_edit`].
    pub(crate) fn apply_merge(
        &mut self, pg: &mut Pages<'_>, label: &str, kind: ecad_model::TxKind, ops: Vec<Op>,
    ) -> Result<ecad_model::TxId, ProjectError> {
        // It brings other work into the drawing, so it ends a trial. One that is refused leaves it.
        let trial = self.display.trial.take();
        let merged = self.apply_tx(pg, "merge", label, ops, kind);
        if merged.is_err() {
            self.display.trial = trial;
        }
        merged
    }

    /// Shows a past state read-only in place of the current one, which ends a trial of that.
    pub(crate) fn show_past(&mut self, view: crate::pages::commands::sheets::RevisionView) {
        self.display.trial = None;
        self.display.revision_view = Some(view);
    }

    /// What extends a transaction on the project as it is: the wire numbers of the nets it touched, and the titles of strip
    /// pages whose strip has a new tag, and of the pages ECAD titled when the drawing language is another; with
    /// `numbering` only (a Restore and a merge record exactly the state they bring back).
    pub(super) fn extending(&self, numbering: bool) -> impl Fn(&ecad_model::Document, &[Op]) -> Vec<Op> + use<> {
        let titled = ecad_electrical::terminal_strips::pages::titled_by_strip(self.ledger.document());
        let in_language = ecad_electrical::language::titled(self.ledger.document());
        move |d: &ecad_model::Document, o: &[Op]| {
            if !numbering {
                return Vec::new();
            }
            let mut more = ecad_model::connectivity::wiring::assign(d, o);
            more.extend(ecad_electrical::terminal_strips::pages::titles_followed(d, &titled));
            more.extend(ecad_electrical::language::titles_followed(d, &in_language));
            more
        }
    }

    /// What committing `ops` as command `command`'s edit (labelled `label`) would record, without
    /// recording it: the same refusals in the same words, the same ops added (the commit's own
    /// passes and the numbering pass), and `read` on the document as it would then be, given every
    /// op the transaction would hold. Returns those ops and what `read` gave.
    ///
    /// # Semantics
    /// Nothing changes: not the document, the history, the views, the drawing or the conflicts
    /// waiting.
    ///
    /// # Errors
    /// As [`Project::apply_edit`].
    pub(crate) fn trial_edit<R>(
        &mut self, pg: &Pages<'_>, label: &str, ops: Vec<Op>, read: impl FnOnce(&ecad_model::Document, &[Op]) -> R,
    ) -> Result<(Vec<Op>, R), CmdError> {
        let ops = self.prepared(pg, ops)?;
        let last = self.extending(true);
        let label = ecad_electrical::commands::step_words::with_what(self.ledger.document(), label, &ops);
        self.ledger.trial(&label, &ops, ecad_electrical::commands::run::passes(&last), read).map_err(|e| CmdError::refused(e.to_string()))
    }

    /// The ops a transaction starts from, checked: refused while a command is running or when they
    /// draw on a generated page. No page is ever added here: a generated page is added only when
    /// the person (or an agent) adds it.
    fn prepared(&mut self, pg: &Pages<'_>, ops: Vec<Op>) -> Result<Vec<Op>, ProjectError> {
        if let Some(m) = pg.running_refusal() {
            return Err(ProjectError::refused(m));
        }
        // A past state or a sample shown read-only, or a circuit being tried, takes no edit, from the person or an agent.
        if let Some(m) = self.refusal_of(&ops) {
            return Err(ProjectError::of(ErrorKind::ReadOnly, m));
        }
        // Nothing is drawn on a generated page.
        if let Some(m) = ecad_electrical::pages::generated::refusal(self.ledger.document(), &ops) {
            return Err(ProjectError::refused(m));
        }
        Ok(ops)
    }

    /// The refusal of every write while a revision or a point of the history is open read-only
    /// ([`crate::pages::commands::sheets::RevisionView::refusal`]), a circuit is being tried ([`crate::simulation`]), or a sample is open
    /// ([`crate::samples`]); `None` otherwise.
    pub fn view_refusal(&self) -> Option<String> {
        self.past_refusal().or_else(|| self.display.trial.is_some().then(|| crate::simulation::REFUSAL.to_string()))
    }

    /// Why the variables of the PLC channels may not be changed now: as [`Self::view_refusal`], but that a circuit being tried
    /// takes that change while it is not joined to a PLC.
    pub fn names_refusal(&self) -> Option<String> {
        let is_live = self.display.trial.as_ref().is_some_and(|trial| trial.is_plc_live());
        self.past_refusal().or_else(|| is_live.then(|| crate::simulation::plc::NAMES_REFUSAL.to_string()))
    }

    /// The refusal of a past state and of a sample.
    fn past_refusal(&self) -> Option<String> {
        let past = self.display.revision_view.as_ref().map(crate::pages::commands::sheets::RevisionView::refusal);
        past.or_else(|| self.display.sample.then(|| crate::samples::REFUSAL.to_string()))
    }

    /// Why the view shown refuses these `ops`.
    fn refusal_of(&self, ops: &[Op]) -> Option<String> {
        if ecad_electrical::plc::variables_only::changes_only_variables(ops) { self.names_refusal() } else { self.view_refusal() }
    }

    /// Why the person's edit may not go ahead now: an agent has control of the project. `None` in an agent's own call.
    pub(crate) fn person_refusal(&self) -> Option<String> {
        let why = self.caller.control.person_refusal().filter(|_| self.caller.author == ecad_model::Author::User)?;
        self.caller.control.note_refused();
        Some(why)
    }

    /// Why `ops` may not be written now: [`Self::person_refusal`], else what the view shown says to them.
    pub(crate) fn write_refusal(&self, ops: &[Op]) -> Option<(ErrorKind, String)> {
        let view = || self.refusal_of(ops).map(|m| (ErrorKind::ReadOnly, m));
        self.person_refusal().map(|m| (ErrorKind::Busy, m)).or_else(view)
    }

    fn apply_tx(
        &mut self, pg: &mut Pages<'_>, command: &str, label: &str, ops: Vec<Op>, kind: ecad_model::TxKind,
    ) -> Result<ecad_model::TxId, ProjectError> {
        if let Some(m) = pg.running_refusal() {
            return Err(ProjectError::refused(m));
        }
        if let Some(m) = self.person_refusal() {
            return Err(ProjectError::of(ErrorKind::Busy, m));
        }
        // Any other edit is a Leave of the conflicts waiting.
        self.conflicts.clear();
        let ops = self.prepared(pg, ops)?;
        // A Restore and a merge say what they are.
        let label = match kind {
            ecad_model::TxKind::Edit => ecad_electrical::commands::step_words::with_what(self.ledger.document(), label, &ops),
            _ => label.to_string(),
        };
        let label = label.as_str();
        #[cfg(feature = "fault-injection")]
        if std::mem::take(&mut self.faults.panic_in_command) {
            crate::fault_panic();
        }
        // The passes extend the same transaction.
        let last = self.extending(kind == ecad_model::TxKind::Edit);
        let passes = ecad_electrical::commands::run::passes(&last);
        let pending = self.note_views(&ops);
        let numbers = ecad_electrical::wires::kept_number::NumbersBefore::of(self.ledger.document(), &ops);
        let renewed = self.ledger.nets_renewed();
        let author = self.caller.author.clone();
        let committed = match kind {
            ecad_model::TxKind::Edit => self.ledger.commit_extended(author, label, ops, now_ms(), passes),
            ecad_model::TxKind::Restore => self.ledger.commit_restore(author, label, ops, now_ms(), passes),
            merge => self.ledger.commit_merge(author, label, merge, ops, now_ms(), passes),
        };
        let tx = committed
            .map_err(|e| {
                self.events.record(EventKind::Refused, Some(command), self.ledger.head(), None, e.to_string());
                e.to_string()
            })
            .map_err(ProjectError::refused)?;
        self.events.record(EventKind::Accepted, Some(command), self.ledger.head(), None, label);
        let changes = self.finish_derived(pending, renewed);
        self.apply_changes(pg, command, changes, Path::Command);
        if let Some(kept) = numbers.kept(self.ledger.document()) {
            pg.echo(kept.message);
        }
        self.say_moved_cores(pg);
        Ok(tx)
    }

    /// Says on the command line, and to the desktop app, which cores the transaction just committed moved away from the rest of their cable.
    pub(super) fn say_moved_cores(&mut self, pg: &mut Pages<'_>) {
        let ops = self.ledger.log().last().map(|t| t.ops.as_slice()).unwrap_or_default();
        let moved = ecad_electrical::cables::apart::moved(self.ledger.document(), ops);
        for core in &moved {
            pg.echo(core.said.english());
        }
        if let Some(core) = moved.into_iter().next() {
            self.asks.core_apart = Some(core);
        }
    }

    /// The After phase and the views' updates on the transaction just committed. `renewed` is
    /// [`Ledger::nets_renewed`] before it: when the kept nets were found wrong, what the views keep by net is built
    /// again.
    pub(super) fn finish_derived(&mut self, pending: ecad_electrical::views::Pending, renewed: u32) -> Changes {
        let start = std::time::Instant::now();
        let ops = self.ledger.log().last().map(|t| t.ops.as_slice()).unwrap_or_default();
        #[cfg(feature = "test-ops")]
        crate::dev::held_checks::finish(self, ops, self.ledger.nets_renewed() != renewed);
        let changes = self.derived.finish(self.ledger.document(), ops, pending);
        if self.ledger.nets_renewed() != renewed {
            self.derived.rebuild(self.ledger.document());
        }
        self.counts.spent.views += start.elapsed();
        changes
    }

    /// The Before phase: what `ops` reach is noted by the kept views, on the document before them.
    pub(super) fn note_views(&mut self, ops: &[Op]) -> ecad_electrical::views::Pending {
        #[cfg(feature = "test-ops")]
        crate::dev::held_checks::begin(self, ops);
        let start = std::time::Instant::now();
        let pending = self.derived.begin(self.ledger.document(), ops);
        self.counts.spent.views += start.elapsed();
        pending
    }

    /// What follows every commit, on all three paths: the change log entry, the
    /// redraw the path calls for, and the lines for the command line.
    pub(super) fn apply_changes(&mut self, pg: &mut Pages<'_>, command: &str, changes: Changes, path: Path<'_>) {
        // The transaction goes to the recovery journal's thread (a copy over a channel; written there).
        let start = std::time::Instant::now();
        self.journal_sync();
        self.counts.spent.journal += start.elapsed();
        let Changes { mut pages, named, devices, props, list, frame_stale, echo, problems } = changes;
        // Verify mode: a kept view that differed from a fresh build (it was rebuilt).
        let head = self.ledger.head();
        for line in problems {
            self.events.record(EventKind::IndexRebuilt, None, head, None, line);
        }
        if let Path::Interactive { page, .. } = path {
            // The edited page was drawn by the commit itself.
            pages.insert(page);
        }
        if frame_stale {
            self.frame.stale = true;
        }
        let pages = pages.into_option();
        // Which page an undo or redo brings to the front is read before the change is recorded.
        let front = match path {
            Path::History { order_before } => {
                let was_active = self.pages.iter().find(|(_, v)| v.uid.is_some()).map(|(p, _)| *p);
                let target = ecad_electrical::pages::undo::front_after_history(
                    order_before,
                    self.ledger.document().page_order(),
                    Some(&named),
                    self.active_page(),
                );
                Some((was_active, target))
            }
            Path::Command | Path::Interactive { .. } => None,
        };
        self.record_change(pages.clone(), devices, props, list);
        let start = std::time::Instant::now();
        match (path, front) {
            // The page shown went with its fitted plate.
            (Path::Command, _) => match self.instead_of_deleted() {
                Some(page) if self.open_page(pg, page).is_ok() => {}
                _ => self.redraw_touched(pg, Some(command), pages.as_ref()),
            },
            // The edit drew its page before its frame was known to change: the first change after an issue, a revision cloud.
            (Path::Interactive { .. }, _) if self.frame.stale => self.redraw_window(pg, Some(command)),
            (Path::Interactive { .. }, _) => {}
            (Path::History { .. }, Some((was_active, Some(page)))) if self.open_page(pg, page).is_ok() => {
                // The page the undo or redo changed comes to the front, so the change is seen
                // (AC8). A page that cannot be shown leaves the active page as it is.
                // A page already in the window was only brought to the front: draw it.
                if was_active == Some(page) {
                    self.redraw_window(pg, Some(command));
                }
                let words = ecad_electrical::references::cables::page_words(self.ledger.document(), page);
                pg.echo(format!("{} brought to the front.", words.replacen("page", "Page", 1)));
            }
            (Path::History { .. }, _) => self.redraw_touched(pg, Some(command), pages.as_ref()),
        }
        self.counts.spent.page += start.elapsed();
        for line in echo {
            pg.echo(line);
        }
        if let Path::Interactive { notes, .. } = path {
            for line in notes {
                pg.echo(line.clone());
            }
        }
    }
}

/// Which commit path a change came from: what [`Project::apply_changes`] redraws.
#[derive(Debug, Clone, Copy)]
pub(super) enum Path<'a> {
    /// A command's transaction, a merge or a Restore: the touched pages on screen are drawn.
    Command,
    /// A drawing commit on `page`, which the commit drew itself. `notes` are the lines its
    /// translation wrote for the command line, echoed after the views' own.
    Interactive { page: PageId, notes: &'a [String] },
    /// An undo or redo: a page it changed may come to the front. `order_before` is the page order
    /// before it.
    History { order_before: &'a [PageId] },
}

/// Handles whose entity differs between the engine's committed drawing and the projection, other
/// than those the owner amended on purpose.
fn fidelity_mismatches(committed: &Drawing, projected: &Drawing, amended: impl Fn(Handle) -> bool) -> Vec<Handle> {
    let of =
        |d: &'_ Drawing| -> HashMap<Handle, Arc<Entity>> { d.model.iter().filter(|e| !amended(e.handle)).map(|e| (e.handle, e.clone())).collect() };
    let (a, b) = (of(committed), of(projected));
    let mut out: Vec<Handle> = a.iter().filter(|(h, e)| b.get(h).is_none_or(|x| x != *e)).map(|(h, _)| *h).collect();
    out.extend(b.keys().filter(|h| !a.contains_key(h)));
    out.sort();
    out
}
