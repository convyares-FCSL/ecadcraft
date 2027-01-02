//! The project as the engine's document owner: drawing commits, undo and redo.

use crate::ProjectError;
use crate::project::*;
use crate::wires::in_line::Meets;
use ecad_electrical::wires::in_line::Body;
use ecad_model::objects::panel::FacePt;

impl DocumentOwner for Project {
    fn refuse_start(&self, _s: &Session, uid: u64, start: Start<'_>) -> Option<String> {
        let Start::Command { id, params } = start;
        if crate::agent::policy::edits(id, params)
            && let Some(why) = self.person_refusal()
        {
            return Some(why);
        }
        let page = self.page_of(uid)?;
        if id == "oops" { self.oops.refuse_start(uid, page) } else { None }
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
            let symbols = self.symbols_of(page, &clip.handles).into_iter().map(|(_, b)| b).collect();
            self.clips.insert(
                clip.serial,
                ClipSnapshot {
                    source: crate::translate::ClipPage::of(self.ledger.document(), page),
                    page,
                    map: self.pages.get(&page).map(|v| v.map.clone()).unwrap_or_default(),
                    symbols,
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
            grab: matches!(c.command, "grab" | "lineup"),
            before: Vec::new(),
            map: &view.map,
            last: &last,
            now: &now,
            provenance: c.provenance,
            clips: &self.clips,
            ids: &mut self.ids,
            tol: self.tolerance,
            command: c.command,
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
        // The step's label: the edit's own, else the command's words (a grip edit by what it did: Move, Stretch).
        let label = t.label.map_or_else(|| ecad_electrical::commands::step_words::drawing(c.command), str::to_string);
        // No drawing while an agent has control, or a past state or a sample is shown read-only: the drawing goes back as it was.
        if let Some((kind, m)) = self.write_refusal(&t.ops) {
            self.restore(pg, c.uid, page);
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
            self.last_refusal = Some(ecad_electrical::CmdError::Of { kind, said: m.clone().into() });
            return Verdict::Refuse(m);
        }
        // Nothing is drawn on a generated page.
        if let Some(m) = ecad_electrical::pages::generated::refusal(self.ledger.document(), &t.ops) {
            self.restore(pg, c.uid, page);
            self.events.record(EventKind::Refused, Some(c.command), head, Some(page), m.clone());
            return Verdict::Refuse(m);
        }
        // The moved device symbols' contexts before the move.
        let mut moved = ecad_electrical::symbols::proposals::before_move(self.ledger.document(), &t.ops);
        // A symbol pasted from another page is proposed this page's, as one placed here is.
        moved.extend(t.arrived.iter().map(|(device, rep)| ecad_electrical::symbols::proposals::Moved {
            device: *device,
            rep: *rep,
            before: [None, None],
        }));
        let recorded = ecad_electrical::commands::step_words::with_what(self.ledger.document(), &label, &t.ops);
        let pending = self.note_views(&t.ops);
        let numbers = ecad_electrical::wires::kept_number::NumbersBefore::of(self.ledger.document(), &t.ops);
        // The passes extend the same transaction.
        let last = self.extending(true);
        if let Err(e) =
            self.ledger.commit_extended(self.caller.author.clone(), &recorded, t.ops, now_ms(), ecad_electrical::commands::run::passes(&last))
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
            for (id, h) in &t.new_images {
                v.map.insert_image(*id, *h);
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
                self.display.page_views.extend(st.shown.map(|v| (page, v)));
            }
            if let Some(v) = self.pages.get_mut(&page) {
                *v = PageView::default();
            }
            self.events.record(EventKind::PageClosed, Some("close"), self.ledger.head(), Some(page), "");
        }
        let done = self.open_pages() == 0 && !self.display.keep_open;
        if done {
            self.disconnect_plc();
            self.display.trial = None;
            // What is left goes into the file; what the file does not take stays in the journal for the next open. Then
            // the file and its writer lock are let go.
            if let Err(e) = self.write_last(&mut Pages(s)) {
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

    fn drag_shown(&self, s: &Session, uid: u64, drag: &ecad_canvas::Drag) -> Vec<ecad_canvas::doc::Entity> {
        self.drag_meets(uid, drag).map(|m| m.shown(s)).unwrap_or_default()
    }

    fn drag_says(&self, _s: &Session, uid: u64, drag: &ecad_canvas::Drag) -> Option<ecad_canvas::Says> {
        self.drag_meets(uid, drag)?.says()
    }

    fn drag_on_grid(&self, uid: u64, drag: &ecad_canvas::Drag) -> Vec<ecad_canvas::geom::Vec2> {
        let bodies: Vec<Body> = if drag.clipboard {
            self.clips.last_key_value().map(|(_, c)| c.symbols.clone()).unwrap_or_default()
        } else {
            self.page_of(uid).map(|page| self.symbols_of(page, &drag.handles).into_iter().map(|(_, b)| b).collect()).unwrap_or_default()
        };
        bodies.iter().filter_map(Body::stands).map(|p| ecad_canvas::geom::Vec2::new(p.x, p.y)).collect()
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
        let mut carried = ecad_electrical::wires::grab::Carried::default();
        let to = |at: Pt| {
            let p = drag.matrix.apply(ecad_canvas::geom::Vec2::new(at.x, at.y));
            Pt::new(p.x, p.y)
        };
        let origin = to(Pt::default());
        for (t, rep, at) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
            let form = doc.representations().get(&rep).map(|r| &r.form);
            let goes = match form {
                Some(Form::Drawn | Form::Slash { .. } | Form::CableEnd { .. }) => view.map.marker(rep, t).is_some_and(|h| dragged.contains(&h)),
                Some(Form::Symbol) => doc
                    .representations()
                    .get(&rep)
                    .and_then(|r| r.items.first())
                    .and_then(|i| view.map.item(*i))
                    .is_some_and(|h| dragged.contains(&h)),
                Some(Form::Footprint(_)) | None => false,
            };
            if goes {
                moved.insert(t, to(at));
                if drag.joined {
                    carried.points.insert(t, origin);
                    carried.symbols.insert(rep, origin);
                }
            }
        }
        let _ = s;
        if moved.is_empty() {
            return Vec::new();
        }
        if drag.joined {
            let after = ecad_electrical::wires::grab::plan(doc, page, &carried);
            return after.into_values().map(|r| piece_kind(r.points)).collect();
        }
        self.following_routes(page, &|t| moved.get(&t).copied())
    }

    /// The lines of wires, and what is drawn along them.
    fn follow(&self, uid: u64, shapes: &[Handle]) -> Vec<Handle> {
        let Some(view) = self.page_of(uid).and_then(|p| self.pages.get(&p)) else { return Vec::new() };
        let doc = self.ledger.document();
        let follows = |h: &Handle| match view.map.get(*h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).is_some_and(|(_, r)| matches!(r.subject, Subject::Route(_))),
            Some(Mapped::Label(_) | Mapped::Tee(_) | Mapped::EndName(_) | Mapped::WireOrder(_) | Mapped::Fan(_)) => true,
            _ => false,
        };
        shapes.iter().copied().filter(follows).collect()
    }

    /// A device's symbol or drawn box, with all that is drawn of it, stands where it was placed.
    fn standing(&self, uid: u64, shapes: &[Handle]) -> Option<Vec<Standing>> {
        let view = self.page_of(uid).and_then(|p| self.pages.get(&p))?;
        let doc = self.ledger.document();
        let mut symbols: BTreeSet<ecad_model::RepresentationId> = BTreeSet::new();
        let mut out = Vec::new();
        for h in shapes {
            match view.map.get(*h) {
                Some(Mapped::Item(i)) => match doc.representation_of_item(i) {
                    Some((_, r)) if matches!(r.subject, Subject::Route(_)) => {}
                    Some((id, _)) => drop(symbols.insert(id)),
                    None => out.push(Standing { shapes: vec![*h], at: None }),
                },
                Some(Mapped::Marker(id, _)) => drop(symbols.insert(id)),
                Some(Mapped::Image(_)) => out.push(Standing { shapes: vec![*h], at: None }),
                _ => {}
            }
        }
        out.extend(symbols.into_iter().filter_map(|id| {
            let r = doc.representations().get(&id)?;
            let items = r.items.iter().filter_map(|i| view.map.item(*i));
            let points = r.connection_points.keys().filter_map(|t| view.map.marker(id, *t));
            let at = r.items.iter().find_map(|i| match &doc.items().get(i)?.kind {
                ecad_model::ItemKind::Symbol(s) => Some(ecad_canvas::geom::Vec2::new(s.placement.origin.x, s.placement.origin.y)),
                ecad_model::ItemKind::Primitive(_) => None,
            });
            Some(Standing { shapes: items.chain(points).collect(), at })
        }));
        Some(out)
    }

    /// What is written and marked along wires and beside symbols.
    fn marks_only(&self, uid: u64) -> Vec<Handle> {
        let Some(view) = self.page_of(uid).and_then(|p| self.pages.get(&p)) else { return Vec::new() };
        let marks = |h: &Handle| {
            matches!(
                view.map.get(*h),
                Some(
                    Mapped::Label(_)
                        | Mapped::Tee(_)
                        | Mapped::EndName(_)
                        | Mapped::WireOrder(_)
                        | Mapped::Tag(_)
                        | Mapped::DeviceReference(_)
                        | Mapped::Marker(..)
                )
            )
        };
        view.map.handles().filter(marks).collect()
    }

    /// Connection point rings and wire-end marks over an open page.
    fn overlay(&self, s: &Session, uid: u64) -> Vec<ecad_canvas::ext::Mark> {
        crate::pointer::marks::overlay_shown(self, s, uid)
    }

    /// A panel page reads in true size, whatever its scale.
    fn read_in(&self, uid: u64) -> ecad_canvas::ReadIn {
        let doc = self.ledger.document();
        let kind = self.page_of(uid).and_then(|page| doc.pages().get(&page)).map(|p| &p.kind);
        let scale = if let Some(ecad_model::PageKind::PanelLayout { scale, .. }) = kind { scale.n() } else { 1.0 };
        ecad_canvas::ReadIn { unit: doc.settings().length_unit.sign(), scale }
    }

    /// A new text is as high as the project's Free text style.
    fn text_height(&self, _uid: u64) -> Option<f64> {
        Some(ecad_drawing_style::text::text_style(self.ledger.document(), ecad_model::look::TextKind::Free).height)
    }

    /// The panel tools take a typed point as millimetres on the view under the pointer, else on the plate or the first view shown.
    fn typed_from(&self, uid: u64, command: &str, prompt: &ecad_canvas::Prompt, cursor: ecad_canvas::geom::Vec2) -> Option<ecad_canvas::TypedFrom> {
        // A dimension's ends are picked on the drawing, and only its line is placed on the plate.
        let on_the_plate = match command {
            "rail" | "trunking" | "cutout" | "fittedplate" | "placefootprint" | "panelmove" | "panelrotate" | "panelcopy" | "panelarray"
            | "removefootprint" | "deletepanelitem" => true,
            "dimension" => prompt.message == "Dimension line position",
            _ => false,
        };
        let doc = self.ledger.document();
        let page = self.page_of(uid).filter(|_| on_the_plate)?;
        let ecad_model::PageKind::PanelLayout { enclosure, .. } = doc.pages().get(&page)?.kind else { return None };
        let enclosure = doc.enclosures().get(&enclosure)?;
        let layout = ecad_electrical::panel::layout::layout(doc, page, enclosure)?;
        let face = layout.from_page(enclosure, crate::pointer::pick::pt(cursor)).map(|(face, _)| face).or_else(|| layout.main_face())?;
        // On the page of a fitted plate, from the plate's own corner.
        let own = layout.window.filter(|_| layout.view.plate().is_some()).map_or(FacePt::new(0.0, 0.0), |w| w.lo);
        let zero = layout.to_page(face, own)?;
        Some(ecad_canvas::TypedFrom { zero: ecad_canvas::geom::Vec2::new(zero.x, zero.y), scale: 1.0 / layout.face(1.0) })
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
                st.doc = Arc::new(page_base(self.ledger.document()));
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
    /// The devices' symbols on `page` among the shapes `handles`.
    fn symbols_of(&self, page: PageId, handles: &[Handle]) -> Vec<(ecad_model::RepresentationId, Body)> {
        let Some(view) = self.pages.get(&page) else { return Vec::new() };
        let doc = self.ledger.document();
        let reps: BTreeSet<_> = handles
            .iter()
            .filter_map(|h| match view.map.get(*h)? {
                Mapped::Item(i) => doc.representation_of_item(i).map(|(id, _)| id),
                Mapped::Marker(id, _) => Some(id),
                _ => None,
            })
            .collect();
        reps.into_iter().filter_map(|id| Some((id, Body::of(doc, doc.representations().get(&id)?)?.0))).collect()
    }

    /// What the symbols that follow the cursor would be wired into. The lines that go along with them are left out.
    fn drag_meets(&self, uid: u64, drag: &ecad_canvas::Drag) -> Option<Meets> {
        let page = self.page_of(uid)?;
        let doc = self.ledger.document();
        let symbols = if drag.clipboard { Vec::new() } else { self.symbols_of(page, &drag.handles) };
        let mut along: BTreeSet<ecad_model::RouteId> = BTreeSet::new();
        if !drag.copies {
            let shown = symbols.iter().filter_map(|(id, _)| doc.representations().get(id));
            let points = shown.flat_map(|r| ecad_model::connectivity::derive::shown_by(doc, r));
            along.extend(points.flat_map(|(t, _)| doc.routes_at(t)));
            let view = self.pages.get(&page)?;
            along.extend(drag.handles.iter().filter_map(|h| match view.map.get(*h)? {
                Mapped::Item(i) => match doc.representation_of_item(i)?.1.subject {
                    Subject::Route(r) => Some(r),
                    _ => None,
                },
                _ => None,
            }));
        }
        let to = |p: Pt| {
            let q = drag.matrix.apply(ecad_canvas::geom::Vec2::new(p.x, p.y));
            Pt::new(q.x, q.y)
        };
        let bodies: Vec<Body> = if drag.clipboard {
            self.clips.last_key_value()?.1.symbols.iter().map(|b| b.taken(to)).collect()
        } else {
            symbols.iter().map(|(_, b)| b.taken(to)).collect()
        };
        (!bodies.is_empty()).then(|| Meets::on_page(doc, page, &bodies, |r| along.contains(&r)))
    }

    /// One undo, as `u` does (used by `undoissue` after its confirmation).
    pub(crate) fn undo_step(&mut self, pg: &mut Pages<'_>) -> Result<(), ProjectError> {
        self.history(pg, true).map(|_| ()).map_err(|e| ProjectError::refused(e.to_string()))
    }

    /// The step the next undo, or redo, takes; none when there is nothing to take.
    pub fn next_step(&self, undo: bool) -> Option<&ecad_model::Transaction> {
        let (step, ops) = if undo { (self.ledger.undo_top()?, self.ledger.undo_ops()?) } else { (self.ledger.redo_top()?, self.ledger.redo_ops()?) };
        (!self.ends_the_project(&ops)).then_some(step)
    }

    /// What [`parts::AppAsks::before_step`] says of the next undo or redo. An issue and a merge ask in their own words.
    ///
    /// [`parts::AppAsks::before_step`]: super::parts::AppAsks::before_step
    pub fn step_asked(&mut self, undo: bool) -> Option<String> {
        let mut ask = self.asks.before_step.take()?;
        let asks_itself = undo
            && (crate::history::merging::is_merge_on_top(self)
                || self.ledger.undo_ops().is_some_and(|ops| {
                    ecad_electrical::releases::revisions::issue_in(&ecad_electrical::releases::revisions::inverse(&ops)).is_some()
                }));
        let question = self.next_step(undo).filter(|_| !asks_itself).and_then(|step| ask(step, undo));
        self.asks.before_step = Some(ask);
        question
    }

    /// Whether `ops` take back the project's creation. It stays: without its layer nothing can be drawn, and the file would not
    /// open again.
    fn ends_the_project(&self, ops: &[Op]) -> bool {
        ops.iter().any(|o| matches!(o, Op::RemoveLayer { id, .. } if *id == self.default_layer))
    }

    fn history(&mut self, pg: &mut Pages<'_>, undo: bool) -> ecad_canvas::Result<Option<String>> {
        let command = if undo { "undo" } else { "redo" };
        // The ops the undo or redo will apply, scoped as a commit's are.
        let ops = if undo { self.ledger.undo_ops() } else { self.ledger.redo_ops() }.unwrap_or_default();
        // An undo or redo is a write.
        if let Some((kind, m)) = self.write_refusal(&ops) {
            self.last_refusal = Some(ecad_electrical::CmdError::Of { kind, said: m.clone().into() });
            return Err(EngineError::Other(m));
        }
        if let Some(question) = self.step_asked(undo) {
            return Err(EngineError::Other(question));
        }
        self.oops.stale();
        // An undo or redo changes what the waiting
        // conflicts were about; they are left.
        self.conflicts.clear();
        if self.pages.values().any(|v| v.unavailable) {
            return Err(EngineError::Other("close and reopen the unavailable page first".into()));
        }
        if self.ends_the_project(&ops) {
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
        let pending = self.note_views(&ops);
        let renewed = self.ledger.nets_renewed();
        let r =
            if undo { self.ledger.undo_at(self.caller.author.clone(), now_ms()) } else { self.ledger.redo_at(self.caller.author.clone(), now_ms()) };
        match r {
            Ok(_) => {
                let label = self.ledger.log().last().map(|t| t.label.to_string()).unwrap_or_default();
                let kind = if undo { EventKind::Undo } else { EventKind::Redo };
                self.events.record(kind, Some(command), self.ledger.head(), None, label.clone());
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
