//! The project as the engine's document owner: drawing commits, undo and redo.

use crate::ProjectError;
use crate::project::*;

/// Commands refused on ECAD pages before they start: the
/// Block Editor and in-place reference editing swap or rewrite the page drawing and its blocks
/// outside the commit gate, and APPLOAD and LISP evaluate LISP (see [`LISP_REFUSED`]).
pub const REFUSED_COMMANDS: &[&str] = &["bedit", "bsave", "bsaveas", "bclose", "refedit", "refset", "refclose", "appload", "lisp"];

/// Why LISP is refused on ECAD pages: its built-ins change the drawing outside any command, and a
/// routine keeps an undo step of its own.
pub const LISP_REFUSED: &str = "LISP is not available on ECAD pages: it changes the drawing outside the commands ECAD records";

/// The commands that only change which object is drawn over another, by the part of their ID before any `.`.
const DRAW_ORDER_COMMANDS: &[&str] = &["draworder", "texttofront", "hatchtoback"];

/// Why they are refused: a page draws its objects in an order of its own and stores no other.
const DRAW_ORDER_REFUSED: &str = "A page keeps no draw order: nothing was moved in front or behind. Move or resize the objects that overlap";

impl DocumentOwner for Project {
    fn refuse_start(&self, _s: &Session, uid: u64, start: Start<'_>) -> Option<String> {
        self.page_of(uid)?;
        match start {
            Start::Lisp => Some(LISP_REFUSED.into()),
            Start::Command("appload" | "lisp") => Some(LISP_REFUSED.into()),
            Start::Command("oops") => self.page_of(uid).and_then(|page| self.oops.refuse_start(uid, page)),
            Start::Command(id) if id.split('.').next().is_some_and(|c| DRAW_ORDER_COMMANDS.contains(&c)) => Some(DRAW_ORDER_REFUSED.into()),
            Start::Command(id) if REFUSED_COMMANDS.contains(&id) => {
                Some(format!("{} is not available on ECAD pages: it edits blocks outside the commands ECAD records", id.to_ascii_uppercase()))
            }
            Start::Command(_) => None,
        }
    }

    fn commit(&mut self, s: &mut Session, c: &Commit<'_>) -> Verdict {
        let pg = &mut Pages(s);
        #[cfg(feature = "fault-injection")]
        if std::mem::take(&mut self.faults.panic_in_commit) {
            crate::fault_panic();
        }
        let head = self.ledger.head();
        let Some(page) = self.page_of(c.uid) else { return Verdict::Accept };
        if let Some(clip) = c.clipboard
            && clip.uid == c.uid
        {
            self.clips.insert(
                clip.serial,
                ClipSnapshot {
                    source: crate::translate::ClipPage::of(self.ledger.document(), page),
                    page,
                    map: self.pages.get(&page).map(|v| v.map.clone()).unwrap_or_default(),
                },
            );
            while self.clips.len() > 8 {
                self.clips.pop_first();
            }
            self.events.record(EventKind::ClipboardCaptured, Some(c.command), head, Some(page), format!("{} objects", clip.handles.len()));
        }
        let Some(st) = pg.doc(c.uid) else { return Verdict::Accept };
        let now = st.doc.clone();
        let Some(view) = self.pages.get(&page) else { return Verdict::Accept };
        let Some(last) = view.last.clone() else { return Verdict::Accept };
        if Arc::ptr_eq(&now, &last) {
            return Verdict::Accept;
        }
        if view.unavailable {
            self.restore(pg, c.uid, page);
            return Verdict::Refuse(crate::commands::UNAVAILABLE.into());
        }
        // OOPS brings back only the plain drawing the last erase on this page removed.
        if c.command == "oops" && !self.oops.allows(c.uid, page, &last, &now) {
            self.restore(pg, c.uid, page);
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), crate::translate::oops::REFUSED);
            return Verdict::Refuse(crate::translate::oops::REFUSED.into());
        }
        let stash = crate::translate::oops::STASH_COMMANDS.contains(&c.command);
        self.indexes.tag_high.catch_up(&self.ledger);
        let t = translate::translate(&mut translate::Ctx {
            tags: &mut self.indexes.tag_high,
            ledger: &mut self.ledger,
            page,
            map: &view.map,
            last: &last,
            now: &now,
            provenance: c.provenance,
            clips: &self.clips,
            ids: &mut self.ids,
            tol: self.tolerance,
        });
        let t = match t {
            Ok(t) => t,
            Err(m) => {
                self.restore(pg, c.uid, page);
                if stash {
                    self.oops.note_refused(c.uid);
                }
                let m = m.to_string();
                self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
                return Verdict::Refuse(m);
            }
        };
        if stash && !t.ops.is_empty() {
            self.oops.note_accepted(c.uid, page, self.ledger.document(), &view.map, &t.ops);
        }
        if t.ops.is_empty() {
            // Only differences that are not recorded (header variables such as the current layer).
            // A new order of the objects is not recorded either: the page is drawn in the projection's
            // order again (derived texts are on every page).
            let reordered = !now.model.iter().map(|e| e.handle).eq(last.model.iter().map(|e| e.handle));
            if let Some(v) = self.pages.get_mut(&page) {
                v.last = Some(now);
            }
            if reordered {
                self.refresh_page(pg, page, Some(c.command), None, false);
            }
            self.events.record(EventKind::NoChange, Some(c.command), head, Some(page), "");
            return Verdict::Accept;
        }
        // The step's label: the edit's own, else the command's name (a grip edit by what it did: MOVE, STRETCH).
        let label = t.label.map_or_else(|| c.command.trim_start_matches("grip.").to_ascii_uppercase(), str::to_string);
        // A past state shown read-only takes no drawing either: the drawing goes back as it was.
        if let Some(m) = self.view_refusal() {
            self.restore(pg, c.uid, page);
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
            return Verdict::Refuse(m);
        }
        // Nothing is drawn on a generated page.
        if let Some(m) = ecad_electrical::pages::generated::refusal(self.ledger.document(), &t.ops) {
            self.restore(pg, c.uid, page);
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
            return Verdict::Refuse(m);
        }
        // The moved device symbols' contexts before the move.
        let moved = ecad_electrical::symbols::proposals::before_move(self.ledger.document(), &t.ops);
        let pending = self.derived.begin(self.ledger.document(), &t.ops);
        let numbers = ecad_electrical::wires::kept_number::NumbersBefore::of(self.ledger.document(), &t.ops);
        // The passes extend the same transaction.
        let last = self.extending(true);
        if let Err(e) =
            self.ledger.commit_extended(self.caller.author.clone(), &label, t.ops, now_ms(), ecad_electrical::commands::run::passes(&last))
        {
            self.restore(pg, c.uid, page);
            let m = format!("not recorded: {e}");
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
            return Verdict::Refuse(m);
        }
        self.events.record(EventKind::Accepted, Some(c.command), self.ledger.head(), Some(page), t.summary);
        // Accepted: from here on consistency is restored by projecting the document.
        if let Some(v) = self.pages.get_mut(&page) {
            for (id, h) in &t.new_items {
                v.map.insert_item(*id, *h);
            }
            for ((r, term), h) in &t.new_markers {
                v.map.insert_marker(*r, *term, *h);
            }
        }
        self.refresh_page(pg, page, Some(c.command), Some((&now, &t.amended)), false);
        // A reference end on another page may be drawn from this page's objects. Only
        // the active page is drawn; the change log says which other pages changed,
        // for a preview of one of them.
        let changes = self.finish_derived(pending, self.ledger.nets_renewed());
        self.apply_changes(pg, c.command, changes, Path::Interactive { page, notes: &t.notes });
        if let Some(kept) = numbers.kept(self.ledger.document()) {
            pg.echo(kept.message);
        }
        self.say_moved_cores(pg);
        self.move_follow_up(pg, &moved, &label);
        self.sync_saved(pg);
        Verdict::Accept
    }

    fn undo(&mut self, s: &mut Session, _uid: u64) -> ecad_canvas::Result<Option<String>> {
        self.history(&mut Pages(s), true)
    }

    fn redo(&mut self, s: &mut Session, _uid: u64) -> ecad_canvas::Result<Option<String>> {
        self.history(&mut Pages(s), false)
    }

    fn save(&mut self, s: &mut Session, _uid: u64, path: Option<&str>, save_as: bool) -> ecad_canvas::Result<Value> {
        let pg = &mut Pages(s);
        let head = self.ledger.head();
        if self.storage.persistence == Persistence::File {
            if !save_as && path.is_none_or(|p| p.trim().is_empty()) {
                return self.say_saving();
            }
            return self.save_file(pg, path, save_as);
        }
        if self.storage.persistence == Persistence::Unavailable {
            // Nothing is recorded as saved: no path, no store, no clean state.
            let what = if save_as { "saveas" } else { "qsave" };
            self.events.record(EventKind::SaveUnavailable, Some(what), head, None, SAVE_UNAVAILABLE);
            self.sync_saved(pg);
            return Err(EngineError::Other(SAVE_UNAVAILABLE.into()));
        }
        // The test store is in memory; the path is only recorded (no file is written), and only
        // once the save succeeded, so a failed Save As keeps the previous binding.
        match self.storage.store.save(self.id, &mut self.ledger, &writer()) {
            Ok(n) => {
                if let Some(p) = path {
                    self.path = Some(p.to_string());
                    for v in self.pages.values() {
                        if let Some(st) = v.uid.and_then(|u| pg.doc_mut(u)) {
                            st.path = self.path.clone();
                        }
                    }
                }
                self.events.record(EventKind::Saved, Some("qsave"), head, None, format!("persisted through seq {n}"));
                self.sync_saved(pg);
                Ok(json!({"saved": true, "persisted": n}))
            }
            Err(e) => {
                self.events.record(EventKind::SaveFailed, Some("qsave"), head, None, e.to_string());
                self.sync_saved(pg);
                Err(EngineError::Other(format!("{} was not saved: {e}", self.name)))
            }
        }
    }

    fn is_unsaved(&self) -> bool {
        self.closing_loses_work()
    }

    fn close_needs_prompt(&self, _uid: u64) -> bool {
        // Closing the page window closes the project, which writes what is left and asks only when that would lose
        // work; with `keep_open` (the desktop app) it only hides the page and the project stays open.
        self.closing_loses_work() && self.open_pages() <= 1 && !self.display.keep_open
    }

    fn closed(&mut self, s: &mut Session, uid: u64) -> bool {
        self.oops.forget(uid);
        if let Some(page) = self.page_of(uid) {
            // The page's view is remembered for when it is shown again.
            if let Some(st) = s.docs.iter().find(|d| d.uid == uid) {
                self.display.page_views.insert(page, st.views.clone());
            }
            if let Some(v) = self.pages.get_mut(&page) {
                *v = PageView::default();
            }
            self.events.record(EventKind::PageClosed, Some("close"), self.ledger.head(), Some(page), "");
        }
        let done = self.open_pages() == 0 && !self.display.keep_open;
        if done {
            // What is left goes into the file; what the file does not take stays in the journal for the next open. Then
            // the file and its writer lock are let go.
            if let Err(e) = self.write_rest(&mut Pages(s)) {
                self.journal_flush();
                // A journal that could not be written beside the file goes to the settings folder now or not at all.
                self.journal_tend();
                s.echo(self.left_with(&e));
            }
            self.journal_close();
            self.say_journal_left(&mut Pages(s));
            self.storage.file.release();
        }
        done
    }

    fn drag_extra(&self, s: &Session, uid: u64, drag: &ecad_canvas::Drag) -> Vec<ecad_canvas::doc::EntityKind> {
        let Some(page) = self.page_of(uid) else { return Vec::new() };
        let Some(view) = self.pages.get(&page) else { return Vec::new() };
        if drag.clipboard {
            return Vec::new();
        }
        let doc = self.ledger.document();
        let dragged: BTreeSet<Handle> = drag.handles.iter().copied().collect();
        let mut moved: HashMap<ConnectionPointId, Pt> = HashMap::new();
        for (t, rep, at) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
            let carried = match doc.representations().get(&rep).map(|r| &r.form) {
                Some(Form::Drawn | Form::Slash { .. }) => view.map.marker(rep, t).is_some_and(|h| dragged.contains(&h)),
                Some(Form::Symbol) => doc
                    .representations()
                    .get(&rep)
                    .and_then(|r| r.items.first())
                    .and_then(|i| view.map.item(*i))
                    .is_some_and(|h| dragged.contains(&h)),
                Some(Form::Footprint(_)) | None => false,
            };
            if carried {
                let p = drag.matrix.apply(ecad_canvas::geom::Vec2::new(at.x, at.y));
                moved.insert(t, Pt::new(p.x, p.y));
            }
        }
        let _ = s;
        if moved.is_empty() {
            return Vec::new();
        }
        self.following_routes(page, &|t| moved.get(&t).copied())
    }

    /// Connection point rings and wire-end marks over an open page.
    /// Only while the Model tab is shown: the marks are at model positions, and a paper-space
    /// layout (also while working in one of its viewports) shows the page at another place and
    /// scale, or not at all.
    fn overlay(&self, s: &Session, uid: u64) -> Vec<ecad_canvas::ext::Mark> {
        if s.layout_space() != ecad_canvas::doc::Space::Model {
            return Vec::new();
        }
        crate::pointer::marks::overlay_marks(self, uid)
    }

    fn recover(&mut self, s: &mut Session) {
        let pg = &mut Pages(s);
        // Rebuild every open page from the authoritative document with fresh maps.
        for v in self.pages.values_mut() {
            v.map = HandleMap::default();
            v.last = None;
        }
        let pages: Vec<PageId> = self.pages.iter().filter(|(_, v)| v.uid.is_some()).map(|(p, _)| *p).collect();
        for page in pages {
            if let Some(uid) = self.pages.get(&page).and_then(|v| v.uid)
                && let Some(st) = pg.doc_mut(uid)
            {
                st.doc = Arc::new(base_drawing());
            }
            self.refresh_page(pg, page, None, None, true);
        }
        self.sync_saved(pg);
        self.events.record(EventKind::Recovered, None, self.ledger.head(), None, "owner callback failed; pages rebuilt from the document");
    }

    fn label(&self) -> String {
        self.name.clone()
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Project {
    /// One undo, as `u` does (used by `undoissue` after its confirmation).
    pub(crate) fn undo_step(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.history(pg, true).map(|_| ()).map_err(|e| ProjectError::refused(e.to_string()))
    }

    fn history(&mut self, pg: &mut Pages<'_>, undo: bool) -> ecad_canvas::Result<Option<String>> {
        let command = if undo { "undo" } else { "redo" };
        // An undo or redo is a write: none while a past state is shown read-only.
        if let Some(m) = self.view_refusal() {
            return Err(EngineError::Other(m));
        }
        self.oops.stale();
        // An undo or redo changes what the waiting
        // conflicts were about; they are left.
        self.conflicts.clear();
        if self.pages.values().any(|v| v.unavailable) {
            return Err(EngineError::Other("close and reopen the unavailable page first".into()));
        }
        // The ops the undo or redo will apply, scoped as a commit's are.
        let ops = if undo { self.ledger.undo_ops() } else { self.ledger.redo_ops() }.unwrap_or_default();
        // The project's creation stays: without its layer nothing can be drawn, and the file would not open again.
        if ops.iter().any(|o| matches!(o, Op::RemoveLayer { id, .. } if *id == self.default_layer)) {
            return Ok(None);
        }
        let order_before = self.ledger.document().page_order().to_vec();
        // Undoing an issued revision stops and asks first.
        if undo
            && let Some((rev, _)) = ecad_electrical::releases::revisions::issue_in(&ecad_electrical::releases::revisions::inverse(&ops))
            && !std::mem::take(&mut self.asks.confirm_issue_undo)
        {
            let row = ecad_electrical::releases::revisions::list(self.ledger.document()).into_iter().find(|r| r.rev_value == Some(rev));
            let date = row.as_ref().map(|r| r.get("date").to_string()).filter(|d| !d.is_empty());
            let rev = self.ledger.document().project().rev_scheme.show(rev);
            let mut q = crate::pages::commands::sheets::issue_undo_question(&rev, date.as_deref().unwrap_or_default());
            // Undo never deletes files.
            if row.as_ref().is_some_and(|r| r.released.is_some()) {
                q.push_str(" Its release folder stays on disk.");
            }
            self.asks.issue_undo_question = Some(q.clone());
            return Err(EngineError::Other(format!("{q} Use Undo Issue (`undoissue`) to confirm.")));
        }
        self.asks.issue_undo_question = None;
        // Undoing a merge stops and asks first.
        if undo
            && !std::mem::take(&mut self.asks.confirm_merge_undo)
            && let Some(q) = crate::history::merging::undo_question(self)
        {
            self.asks.merge_undo_question = Some(q.clone());
            return Err(EngineError::Other(format!("{} Use Undo Merge (`undomerge`) to confirm.", q.replace('\n', " "))));
        }
        self.asks.merge_undo_question = None;
        let pending = self.derived.begin(self.ledger.document(), &ops);
        let renewed = self.ledger.nets_renewed();
        let r =
            if undo { self.ledger.undo_at(self.caller.author.clone(), now_ms()) } else { self.ledger.redo_at(self.caller.author.clone(), now_ms()) };
        match r {
            Ok(_) => {
                let label = self.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default();
                let kind = if undo { EventKind::Undo } else { EventKind::Redo };
                self.events.record(kind, Some(command), self.ledger.head(), None, label.clone());
                if super::changes::writes_a_difference(&label) {
                    self.ledger.renew_nets(&label);
                }
                let changes = self.finish_derived(pending, renewed);
                self.apply_changes(pg, command, changes, Path::History { order_before: &order_before });
                Ok(Some(label))
            }
            Err(ecad_model::ModelError::NothingTo(_)) => Ok(None),
            Err(e) => Err(EngineError::Other(e.to_string())),
        }
    }

    /// After a move, the moved symbols whose context changed
    /// propose it. Unset devices take it in one follow-up transaction (`u` undoes it first, then
    /// the move); devices with another value wait in [`Project::conflicts`] (Leave by default).
    fn move_follow_up(&mut self, pg: &mut Pages<'_>, moved: &[ecad_electrical::symbols::proposals::Moved], label: &str) {
        if moved.is_empty() {
            return;
        }
        let doc = self.ledger.document();
        let planned = match ecad_electrical::symbols::proposals::after_move(doc, &mut self.ids, moved) {
            Ok(p) => p,
            Err(e) => {
                pg.echo(e);
                return;
            }
        };
        let words = ecad_electrical::symbols::proposals::conflict_words(doc, &planned.conflicts);
        let conflicts = planned.conflicts.clone();
        if !planned.ops.is_empty() {
            let follow = ecad_electrical::symbols::proposals::follow_up_label(&planned);
            let set: Vec<String> =
                planned.set.iter().map(|(c, _, v)| format!("{} is now in {v}", ecad_electrical::devices::tags::tag_words(doc, *c))).collect();
            match self.apply_edit(pg, "move", &follow, planned.ops) {
                Ok(_) => pg.echo(format!("{label}; {}.", set.join("; "))),
                Err(e) => pg.echo(format!("Not set ({e}).")),
            }
        }
        self.conflicts = conflicts;
        for w in words {
            pg.echo(w);
        }
    }
}
