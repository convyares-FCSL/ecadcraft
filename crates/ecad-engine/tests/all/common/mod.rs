//! Shared harness for the integration experiment: a canvas session with one ECAD project, and
//! the harness checks (replay equals the live document, the drawing equals the projection) run after
//! every step.

#![allow(dead_code)]

use ecad_canvas::Session;
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_engine::{Mapped, PagesRef, Project, ProjectHandle};
use ecad_model::connectivity::derive::mismatches;
use ecad_model::{ConnectionPointId, DeviceId, Document, ItemKind, PageId, Pt, WireId};
use serde_json::{Value, json};
use std::path::PathBuf;

/// `doc` with `ops` applied (they must apply).
pub(crate) fn applied(doc: &Document, ops: &[ecad_model::Op]) -> Document {
    let mut d = doc.clone();
    for op in ops {
        op.apply(&mut d).unwrap();
    }
    d
}

/// What `ops`, taking `before` to `after`, could change in the Devices list: the Devices feed's
/// touch through the views' pipeline.
pub(crate) fn devices_touched(before: &Document, after: &Document, ops: &[ecad_model::Op]) -> ecad_electrical::devices::device_list::DeviceTouch {
    let metrics = std::sync::Arc::new(ecad_drawing_style::text::fonts::FontLook(ecad_model::look::FixedWidth));
    let mut views = ecad_electrical::views::Views::new(ecad_electrical::views::EngineInputs {
        lost_images: std::sync::Arc::default(),
        look: metrics,
        registry: &ecad_drawing_style::REGISTRY,
    });
    let pending = views.begin(before, ops);
    views.finish(after, ops, pending).devices
}

/// The cables whose references `ops` could change, effect by effect on `doc` before them (the
/// page-order case is the references view's, after the commit); `None` when any effect could reach
/// every cable.
pub(crate) fn cables_touched(doc: &Document, ops: &[ecad_model::Op]) -> Option<std::collections::BTreeSet<ecad_model::CableId>> {
    let effects = ecad_model::document::effect::Effects::of(ops);
    let mut out = std::collections::BTreeSet::new();
    for e in &effects {
        if let ecad_electrical::references::cables::Touch::All(_) = ecad_electrical::references::cables::cables_touched_by(doc, e, &mut out) {
            return None;
        }
    }
    Some(out)
}

/// What `before_ops` (the ops given) and the transaction `tx_ops` (with its extension), taking
/// `before` to `after`, could change in the Properties palette: the Properties feed's objects.
pub(crate) fn props_touched(
    before: &Document, after: &Document, before_ops: &[ecad_model::Op], tx_ops: &[ecad_model::Op],
) -> Option<std::collections::BTreeSet<ecad_model::ObjectRef>> {
    let metrics = std::sync::Arc::new(ecad_drawing_style::text::fonts::FontLook(ecad_model::look::FixedWidth));
    let mut views = ecad_electrical::views::Views::new(ecad_electrical::views::EngineInputs {
        lost_images: std::sync::Arc::default(),
        look: metrics,
        registry: &ecad_drawing_style::REGISTRY,
    });
    let pending = views.begin(before, before_ops);
    views.finish(after, tx_ops, pending).props
}

pub(crate) struct H {
    pub s: Session,
    /// The project, reachable only through the handle's lock boundary.
    pub project: ProjectHandle,
    /// The document after each effective edit, for undo/redo comparisons.
    pub trail: Vec<Document>,
}

pub(crate) fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_string()
}

pub(crate) fn id<T: From<u128>>(v: &Value, key: &str) -> T {
    T::from(u128::from_str_radix(v[key].as_str().unwrap(), 16).unwrap())
}

impl H {
    /// `change` made to the row of potential `name` in the potentials table (`wiresettings`); a null takes a value out.
    pub(crate) fn change_potential(&mut self, name: &str, change: &serde_json::Value) -> Result<serde_json::Value, String> {
        let mut rows = self.run("wiresettings", serde_json::json!({}))?["potentials"].clone();
        for r in rows.as_array_mut().into_iter().flatten().filter_map(serde_json::Value::as_object_mut) {
            if r["name"] == serde_json::json!(name) {
                r.extend(change.as_object().cloned().unwrap_or_default());
            }
            r.retain(|_, v| !v.is_null());
        }
        self.run("wiresettings", serde_json::json!({"potentials": rows}))
    }

    /// The panel wire of `size` given `amps`, continuous at 30 °C in a 70 °C wire: made-up figures.
    pub(crate) fn rate_panel_wire(&mut self, size: &str, amps: f64) {
        let fields = serde_json::json!({"amps_are": "continuous", "rated_at": "30", "max_temperature": "70"});
        self.run("setstyle", serde_json::json!({"catalogue": "wire", "id": "panel", "fields": fields})).unwrap();
        self.run("wiresize", serde_json::json!({"wire_type": "Panel wire", "size": size, "amps": amps})).unwrap();
    }

    pub(crate) fn new(seed: u64) -> H {
        ecad_engine::install();
        // A test project remembers no cable views: `Project::create` gives it no settings folder.
        let mut s = Session::empty();
        let project = Project::create(&mut s, "Demo", seed).unwrap();
        let mut h = H { s, project, trail: Vec::new() };
        let d = h.doc();
        h.trail.push(d);
        h.check();
        h
    }

    /// [`H::new`] numbering wires as they are drawn (`wiring.number_auto` on; new projects start with it off), for
    /// tests of what the numbering pass does as wires are drawn. The trail starts after the setting.
    pub(crate) fn numbered(seed: u64) -> H {
        let mut h = H::new(seed);
        h.number_as_drawn();
        h
    }

    /// Turn automatic wire numbering on (`wiring.number_auto`), restarting the trail there.
    pub(crate) fn number_as_drawn(&mut self) {
        self.run("setdefault", serde_json::json!({"key": ecad_model::connectivity::wiring::NUMBER_AUTO_KEY, "value": "yes"})).unwrap();
        let d = self.doc();
        self.trail = vec![d];
    }

    /// Take over a project made by [`ecad_engine::dev::test_support::ProjectBuilder`], with its trail started
    /// at the built document and the harness checks run once.
    pub(crate) fn from_built(b: ecad_engine::dev::test_support::Built) -> H {
        let mut h = H { s: b.s, project: b.project, trail: Vec::new() };
        let d = h.doc();
        h.trail.push(d);
        h.check();
        h
    }

    /// Read the project. The session is borrowed for the call, so `f` cannot call it.
    pub(crate) fn p<R>(&mut self, f: impl FnOnce(&Project) -> R) -> R {
        self.project.read(&mut self.s, |p, _| f(p)).expect("project not busy")
    }

    /// Read the project together with its page drawings.
    pub(crate) fn pv<R>(&mut self, f: impl FnOnce(&Project, &PagesRef<'_>) -> R) -> R {
        self.project.read(&mut self.s, f).expect("project not busy")
    }

    /// Set up faults or the test medium. A transaction put straight into the ledger is a file made elsewhere: what is kept
    /// is built from it as an open does.
    pub(crate) fn cfg<R>(&mut self, f: impl FnOnce(&mut Project) -> R) -> R {
        let set = |p: &mut Project| {
            let before = (p.ledger.head(), p.change_count());
            let out = f(p);
            if p.ledger.head() != before.0 && p.change_count() == before.1 {
                let doc = p.ledger.document().clone();
                let shown = p.views_mut().frame().shown().map(|(page, input)| (page, input.clone()));
                p.views_mut().rebuild(&doc);
                if let Some((page, input)) = shown {
                    p.views_mut().frame_mut().show(page, input);
                }
            }
            out
        };
        self.project.configure(&mut self.s, set).expect("project not busy")
    }

    pub(crate) fn head(&mut self) -> u64 {
        self.p(|p| p.ledger.head())
    }

    pub(crate) fn doc(&mut self) -> Document {
        self.p(|p| p.ledger.document().clone())
    }

    /// Run a command's JSON form; record the trail when it appended an edit.
    pub(crate) fn run(&mut self, cmd: &str, params: Value) -> Result<Value, String> {
        let before = self.head();
        let r = self.s.execute(cmd, &params).map_err(|e| e.to_string());
        self.after(before);
        r
    }

    /// Type at the command line.
    pub(crate) fn cmdline(&mut self, text: &str) {
        let before = self.head();
        self.s.cmdline(text).unwrap();
        self.after(before);
    }

    /// As [`H::run`], for a long row of commands that only makes the drawing of a test: the consistency checks run once, by
    /// [`H::check`] after the last one. They replay the whole history, so after each command the time grows with the square of the row.
    pub(crate) fn run_in_a_row(&mut self, cmd: &str, params: Value) -> Result<Value, String> {
        let before = self.head();
        let r = self.s.execute(cmd, &params).map_err(|e| e.to_string());
        self.keep_trail(before);
        r
    }

    fn after(&mut self, before: u64) {
        if self.keep_trail(before) {
            self.check();
        }
    }

    /// Puts what a command did on the trail. `false` while the command is still running.
    fn keep_trail(&mut self, before: u64) -> bool {
        let head = self.head();
        // One command, one transaction. The one exception is the move follow-up: a move, then
        // `Set location …` (or function) as its own transaction, so `u` undoes the location first. The
        // state between the two goes on the trail too, so undo is checked step by step.
        let follow_up = head == before + 2
            && self.p(|p| p.ledger.log().last().is_some_and(|t| t.label.starts_with("Set location") || t.label.starts_with("Set function")));
        assert!(head <= before + 1 || follow_up, "one command appends at most one transaction");
        if self.s.running.is_some() {
            // Mid-command the drawing holds uncommitted work; it is checked at the commit.
            return false;
        }
        if follow_up {
            let mut mid = self.doc();
            let ops = self.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
            for op in ops.iter().rev() {
                op.inverse().apply(&mut mid).unwrap();
            }
            self.trail.push(mid);
        }
        if head > before {
            let d = self.doc();
            let last_kind = self.p(|p| p.ledger.log().last().map(|t| t.kind));
            match last_kind {
                Some(ecad_model::TxKind::Undo { .. }) => {
                    self.trail.pop();
                }
                _ => self.trail.push(d),
            }
        }
        true
    }

    pub(crate) fn page_index(&mut self, page: PageId) -> Option<usize> {
        self.pv(|p, pg| pg.index_of(p.pages.get(&page)?.uid?))
    }

    /// Make `page` the active page, as a click on its row in the desktop app's Project panel does
    /// (one page window, the page projected into it).
    pub(crate) fn activate(&mut self, page: PageId) {
        self.project.open_page(&mut self.s, page).expect("page shown");
    }

    /// [`Harness::activate`] (kept for the tests written when each page had its own tab).
    pub(crate) fn activate_tab_only(&mut self, page: PageId) {
        self.activate(page);
    }

    pub(crate) fn first_page(&mut self) -> PageId {
        self.doc().page_order()[0]
    }

    /// Handle of an item on `page`.
    pub(crate) fn handle_of(&mut self, page: PageId, item: ecad_model::ItemId) -> Handle {
        self.p(|p| p.pages[&page].map.item(item)).expect("item mapped")
    }

    /// Every handle (items and markers) of a drawn representation.
    pub(crate) fn rep_handles(&mut self, page: PageId, component: DeviceId) -> Vec<String> {
        let doc = self.doc();
        let map = self.p(|p| p.pages[&page].map.clone());
        let map = &map;
        let mut out = Vec::new();
        for (rid, r) in doc.representations_of(ecad_model::Subject::Device(component)).filter(|(_, r)| r.page == page) {
            out.extend(r.items.iter().filter_map(|i| map.item(*i)).map(|h| h.hex()));
            out.extend(r.connection_points.keys().filter_map(|t| map.marker(rid, *t)).map(|h| h.hex()));
        }
        out
    }

    /// The route drawing wire `c` on `page` (`wires::routes::route_of_wire_on`).
    pub(crate) fn route_of(&mut self, page: PageId, c: WireId) -> ecad_model::RouteId {
        ecad_electrical::wires::routes::route_of_wire_on(&self.doc(), c, page).expect("route")
    }

    /// The handle of wire `c`'s line on `page`.
    pub(crate) fn route_handle(&mut self, page: PageId, c: WireId) -> Handle {
        let r = self.route_of(page, c);
        self.line_handle(page, r)
    }

    /// The handle of route `r`'s line on `page`.
    pub(crate) fn line_handle(&mut self, page: PageId, r: ecad_model::RouteId) -> Handle {
        let doc = self.doc();
        let (_, item, _) = ecad_electrical::wires::routes::route_item(&doc, r).expect("route item");
        self.handle_of(page, item)
    }

    /// The first and last point of wire `c`'s line on `page`.
    pub(crate) fn route_ends(&mut self, page: PageId, c: WireId) -> (Pt, Pt) {
        let r = self.route_of(page, c);
        let [a, b] = self.doc().routes()[&r].end_points().expect("points");
        (a, b)
    }

    pub(crate) fn connection_point_pos(&mut self, page: PageId, t: ConnectionPointId) -> Pt {
        ecad_model::connectivity::derive::connection_point_positions(&self.doc(), page)
            .into_iter()
            .find(|(x, _, _)| *x == t)
            .map(|(_, _, p)| p)
            .expect("terminal shown")
    }

    pub(crate) fn lines_on(&mut self, page: PageId) -> Vec<Handle> {
        self.pv(|p, pg| pg.entities_of(p, page))
            .iter()
            .filter(|e| matches!(e.kind, EntityKind::Line(_) | EntityKind::LwPolyline(_)))
            .map(|e| e.handle)
            .collect()
    }

    /// The project consistency checks 1-6 of `check_project` (6 with `allow_mismatch` false).
    pub(crate) fn check(&mut self) {
        self.check_with(false);
    }

    pub(crate) fn check_with(&mut self, allow_mismatch: bool) {
        // Looked at, a page shows the reports as they are.
        self.p(|p| p.derived().page_reports(p.ledger.document()).is_some());
        self.project.follow_reports(&mut self.s, true);
        // Unsaved state as the engine reports it; the project is not locked here (and cannot be:
        // `pv` holds the session).
        let unsaved_per_doc: Vec<(u64, bool)> = self.s.docs.iter().enumerate().map(|(i, d)| (d.uid, self.s.doc_unsaved(i))).collect();
        self.pv(|p, pg| check_project(p, pg, &unsaved_per_doc, allow_mismatch));
    }

    /// The kept Checks list, which each change updated for what it touched alone, says what one built afresh says.
    pub(crate) fn checks_as_built(&mut self, what: &str) {
        let (kept, built) = self.cfg(|p| {
            let doc = p.ledger.document().clone();
            let kept = p.checks().sorted(&doc);
            (kept, ecad_engine::project::engine_views().checks(&doc, p.tolerance).sorted(&doc))
        });
        let extra = |a: &[ecad_electrical::checks::Check], b: &[ecad_electrical::checks::Check]| {
            a.iter().filter(|c| !b.contains(c)).map(|c| format!("{:?}: {}", c.kind, c.which())).collect::<Vec<_>>()
        };
        assert!(kept == built, "{what}: only kept {:#?}, only built {:#?}", extra(&kept, &built), extra(&built, &kept));
    }

    pub(crate) fn mapped(&mut self, page: PageId, h: Handle) -> Option<Mapped> {
        self.p(|p| p.pages[&page].map.get(h))
    }

    pub(crate) fn symbol_item(&mut self, c: DeviceId) -> ecad_model::ItemId {
        self.subject_item(ecad_model::Subject::Device(c))
    }

    /// The symbol item of `s`'s first representation (a device's, or a continuation aid's).
    pub(crate) fn subject_item(&mut self, s: ecad_model::Subject) -> ecad_model::ItemId {
        let doc = self.doc();
        let (_, r) = doc.representations_of(s).next().unwrap();
        let item = r.items[0];
        assert!(matches!(doc.items()[&item].kind, ItemKind::Symbol(_)));
        item
    }
}

fn check_project(p: &Project, pg: &PagesRef<'_>, unsaved_per_doc: &[(u64, bool)], allow_mismatch: bool) {
    {
        let doc = p.ledger.document();
        // 2. replay equals the document.
        assert!(p.ledger.replay_matches().unwrap(), "replay differs from the live document");
        let reports = ecad_engine::project::engine_views().report_models(doc);
        for (page, view) in &p.pages {
            let Some(uid) = view.uid else { continue };
            let Some(st) = pg.doc(uid) else { panic!("open page without a document") };
            if view.unavailable {
                continue;
            }
            // 1. projecting the document equals the engine drawing.
            let (d, map) = ecad_engine::project::project_page_pending(
                doc,
                *page,
                &st.doc,
                &view.map,
                &p.display.views,
                p.tolerance,
                p.display.extras,
                p.frame.as_of,
                p.shown_sheet(*page).0,
                reports.as_ref(),
                p.display.sheet,
            )
            .unwrap();
            assert!(d.model == st.doc.model, "page {page}: drawing differs from the projection");
            assert_eq!(map, view.map, "page {page}: handle map differs from a fresh projection");
            // 3. the map is one-to-one and every mapped handle exists (and every entity is mapped).
            assert!(view.map.is_consistent());
            let model = &st.doc.model;
            for h in view.map.handles() {
                assert!(model.contains(h), "mapped handle {h:?} missing from the drawing");
            }
            assert_eq!(model.len(), view.map.len(), "page {page}: unmapped entities in the drawing");
            // What is checked when a page is rebuilt (another branch is shown, a command failed) finds nothing wrong with
            // it: a page that fails there is unavailable.
            let v = ecad_engine::dev::verify::verify_page_pending(
                doc,
                *page,
                &st.doc,
                &view.map,
                &p.display.views,
                p.tolerance,
                p.display.extras,
                p.frame.as_of,
                p.shown_sheet(*page).0,
                reports.as_ref(),
                p.display.sheet,
            );
            assert!(v.ok(), "page {page}: {:?}", v.problems);
            // 4. the engine keeps no undo history for owned pages.
            assert!(st.undo.is_empty(), "engine undo stack is not empty");
            // 5. a page counts as unsaved only when closing would lose work, the same on every page tab.
            let shown = unsaved_per_doc.iter().find(|(u, _)| *u == uid).map(|(_, x)| *x);
            assert_eq!(shown, Some(p.closing_loses_work()), "page tab unsaved marker");
            assert_eq!(st.is_dirty(), p.closing_loses_work(), "the saved pointer is out of step");
        }
        // 6. no attached end away from its terminal.
        if !allow_mismatch {
            assert!(mismatches(doc, 1e-6).is_empty(), "mismatch: {:?}", mismatches(doc, 1e-6));
        }
        assert!(doc.check().is_ok());
    }
}

/// Close every document of `s`, as before reopening a saved project in a fresh session.
pub(crate) fn close_all(s: &mut Session) {
    while !s.docs.is_empty() {
        s.execute("close", &json!({"index": 0})).unwrap();
    }
}

/// A fresh temporary folder whose name has spaces and a non-ASCII letter, as on a Windows desktop
/// (`C:\Users\...\Schaltpläne 2026`). `tag` says which test made it.
pub(crate) fn tmp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ecad {tag} Schaltpl\u{e4}ne {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Open the project file at `path` in a fresh session, with its trail started at the opened document.
pub(crate) fn reopen(path: &str, seed: u64) -> H {
    // As `H::new`: run alone (as nextest runs every test), nothing else has installed ECAD's commands.
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, path, seed).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let d = h.doc();
    h.trail.push(d);
    h
}

impl H {
    /// Connection points at `at` on the active page (a wire runs between two connection points):
    /// one drawn device holding one point per place, committed straight to the ledger. Returns the
    /// points, in the order given.
    pub(crate) fn points_at(&mut self, at: &[(f64, f64)]) -> Vec<ConnectionPointId> {
        use ecad_model::{Author, ConnectionPoint, Device, Form, Op, Representation, Subject};
        self.cfg(|p| {
            let page = p.active_page().unwrap_or(p.ledger.document().page_order()[0]);
            let device: DeviceId = p.ids.fresh();
            let mut ops = vec![Op::CreateDevice { id: device, device: Device::default() }];
            let mut cps = std::collections::BTreeMap::new();
            let mut out = Vec::new();
            for (i, (x, y)) in at.iter().enumerate() {
                let t: ConnectionPointId = p.ids.fresh();
                ops.push(Op::AddConnectionPoint {
                    id: t,
                    connection_point: ConnectionPoint {
                        owner: device.into(),
                        label: Some((i + 1).to_string().parse().unwrap()),
                        key: None,
                        accepts: Default::default(),
                        polarity: None,
                        protective_earth: false,
                        not_used: false,
                        heading: None,
                        seat: None,
                        test_pulse: None,
                        role: None,
                    },
                });
                cps.insert(t, Pt::new(*x, *y));
                out.push(t);
            }
            let rep: ecad_model::RepresentationId = p.ids.fresh();
            ops.push(Op::LinkRepresentation {
                id: rep,
                rep: Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(device),
                    page,
                    form: Form::Drawn,
                    role: ecad_model::Role::Part(ecad_model::PartRole::Head),
                    items: Vec::new(),
                    connection_points: cps,
                    locked: false,
                    draws: Default::default(),
                },
            });
            p.ledger.commit(Author::User, "points", ops).unwrap();
            out
        })
    }

    /// `wire` through `points`, first putting a connection point at each end that has none (a line
    /// with a free end carries no wire). The command's JSON result.
    pub(crate) fn wire_pp(&mut self, points: &[(f64, f64)]) -> Result<Value, String> {
        let doc = self.doc();
        let page = self.p(|p| p.active_page()).unwrap_or(doc.page_order()[0]);
        let ends = unlanded_ends(&doc, page, points);
        if !ends.is_empty() {
            self.points_at(&ends);
        }
        self.run("wire", json!({"points": pts(points)}))
    }

    /// The end cable `cable` arrives at on `page` at `at`, linked to its first end: `addreference` with no wires drawn, for
    /// tests about what two ends say of each other (texts, zones, markers, checks). The page shown stays the one shown.
    pub(crate) fn reference_end(&mut self, cable: ecad_model::CableId, page: PageId, at: (f64, f64)) -> ecad_model::RepresentationId {
        let doc = self.doc();
        let mut ends = doc.representations_of(ecad_model::Subject::Cable(cable));
        let first = ends.find(|(_, r)| r.role == ecad_model::Role::Reference).map(|(id, _)| id).expect("the cable has a reference to pair with");
        let shown = self.p(|p| p.active_page());
        self.activate(page);
        let end = json!({"cable": cable.hex(), "direction": "from", "link": first.hex(), "at": [at.0, at.1]});
        let made = self.run("addreference", end).unwrap();
        if let Some(shown) = shown {
            self.activate(shown);
        }
        id(&made, "reference")
    }
}

/// Give device `c` (hex id) the tag state `state` (`automatic`, `fixed` or `provisional`), keeping its
/// bare tag: the `tag` key takes the state and the tag as one value.
pub(crate) fn set_tag_state(h: &mut H, c: &str, state: &str) -> Result<Value, String> {
    let props = h.run("deviceprops", json!({"device": c}))?;
    let value = json!({"state": state, "tag": props["tag"]["tag"]}).to_string();
    h.run("setprop", json!({"device": c, "key": "tag", "value": value}))
}

/// `place` a symbol at `at`; the command's JSON result (`component`, ...).
pub(crate) fn place(h: &mut H, symbol: &str, at: (f64, f64)) -> Value {
    h.run("place", json!({"symbol": symbol, "at": [at.0, at.1]})).unwrap()
}

impl H {
    /// Close every document of this session ([`close_all`]).
    /// Put everything in the project's file (or the test store) now.
    pub(crate) fn write(&mut self) -> Result<(), String> {
        ecad_engine::write_project(&mut self.s).map_err(|e| e.to_string())?;
        self.check();
        Ok(())
    }

    pub(crate) fn close_all(&mut self) {
        close_all(&mut self.s);
    }
}

pub(crate) fn pts(v: &[(f64, f64)]) -> Value {
    json!(v.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>())
}

/// A small project: a drawn component with a terminal, a placed symbol, a wire between them.
pub(crate) fn small_project(seed: u64) -> (H, DeviceId, DeviceId, WireId) {
    let mut h = H::new(seed);
    h.cmdline("line 0,0 40,0 40,20 0,20 c");
    let first = h.first_page();
    let lines = h.lines_on(first);
    let c1: DeviceId = id(&h.run("convertcomponent", json!({"handles": lines.iter().map(|x| x.hex()).collect::<Vec<_>>()})).unwrap(), "device");
    h.run("addconnectionpoint", json!({"handle": lines[1].hex(), "at": [40, 10]})).unwrap();
    let c2: DeviceId = id(&h.run("place", json!({"at": [100, 0], "rotation": 90})).unwrap(), "device");
    // Wire to the rotated symbol's first terminal, wherever the placement puts it.
    let doc = h.doc();
    let (rid, _) = doc.representations_of(ecad_model::Subject::Device(c2)).next().unwrap();
    let to = ecad_model::connectivity::derive::connection_point_positions(&doc, first).into_iter().find(|(_, r, _)| *r == rid).unwrap().2;
    let w: WireId = id(&h.run("wire", json!({"points": pts(&[(40.0, 10.0), (to.x, to.y)])})).unwrap(), "wire");
    assert!(doc.wires().is_empty());
    assert!(h.doc().wires().contains_key(&w), "the wire between the two points");
    (h, c1, c2, w)
}

/// Ops drawing `n` wires on `page` straight to the ledger (fixtures too large to draw one by one):
/// one drawn device holding two connection points per wire, a route between them landing on both
/// with its line, and the wire. `line(i)` gives wire `i`'s two end points. Returns the ops and, in
/// order, each wire with its route and its line's item.
pub(crate) fn wired_lines(
    ids: &mut ecad_model::IdAllocator, page: PageId, style: ecad_model::Style, n: usize, line: impl Fn(usize) -> (Pt, Pt),
) -> (Vec<ecad_model::Op>, Vec<(WireId, ecad_model::RouteId, ecad_model::ItemId)>) {
    use ecad_model::{ConnectionPoint, Device, Form, Op, Representation, RouteEnd, Subject, Wire};
    let device: DeviceId = ids.fresh();
    let mut ops = vec![Op::CreateDevice { id: device, device: Device::default() }];
    let mut cps = std::collections::BTreeMap::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = line(i);
        let (ta, tb): (ConnectionPointId, ConnectionPointId) = (ids.fresh(), ids.fresh());
        for (t, at, k) in [(ta, a, 2 * i), (tb, b, 2 * i + 1)] {
            ops.push(Op::AddConnectionPoint {
                id: t,
                connection_point: ConnectionPoint {
                    owner: device.into(),
                    label: Some(k.to_string().parse().unwrap()),
                    key: None,
                    accepts: Default::default(),
                    polarity: None,
                    protective_earth: false,
                    not_used: false,
                    heading: None,
                    seat: None,
                    test_pulse: None,
                    role: None,
                },
            });
            cps.insert(t, at);
        }
        let (r, item, add) =
            ecad_electrical::wires::routes::add_route(ids, page, style.clone(), vec![a, b], [RouteEnd::Point(ta), RouteEnd::Point(tb)]);
        ops.extend(add);
        let w: WireId = ids.fresh();
        ops.push(Op::CreateWire { id: w, wire: Wire::new(ids.fresh(), ids.fresh(), ta, tb) });
        out.push((w, r, item));
    }
    let rep: ecad_model::RepresentationId = ids.fresh();
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(device),
            page,
            form: Form::Drawn,
            role: ecad_model::Role::Part(ecad_model::PartRole::Head),
            items: Vec::new(),
            connection_points: cps,
            locked: false,
            draws: Default::default(),
        },
    });
    (ops, out)
}

/// Ops drawing `n` loose lines on `page` straight to the ledger (fixtures too large to draw one
/// by one): one drawn device holding one connection point per line, where the line's first end
/// lands; its other end is free, so it carries no wire. `line(i)` gives line `i`'s two end points.
/// Returns the ops and, in order, each line's route with the connection point it landed on.
pub(crate) fn loose_lines(
    ids: &mut ecad_model::IdAllocator, page: PageId, style: ecad_model::Style, n: usize, line: impl Fn(usize) -> (Pt, Pt),
) -> (Vec<ecad_model::Op>, Vec<(ecad_model::RouteId, ConnectionPointId)>) {
    use ecad_model::{ConnectionPoint, Device, Form, Op, Representation, RouteEnd, Subject};
    let device: DeviceId = ids.fresh();
    let mut ops = vec![Op::CreateDevice { id: device, device: Device::default() }];
    let mut cps = std::collections::BTreeMap::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let (a, b) = line(i);
        let ta: ConnectionPointId = ids.fresh();
        ops.push(Op::AddConnectionPoint {
            id: ta,
            connection_point: ConnectionPoint {
                owner: device.into(),
                label: Some(i.to_string().parse().unwrap()),
                key: None,
                accepts: Default::default(),
                polarity: None,
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
        cps.insert(ta, a);
        let (r, _, add) = ecad_electrical::wires::routes::add_route(ids, page, style.clone(), vec![a, b], [RouteEnd::Point(ta), RouteEnd::Free]);
        ops.extend(add);
        out.push((r, ta));
    }
    let rep: ecad_model::RepresentationId = ids.fresh();
    ops.push(Op::LinkRepresentation {
        id: rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(device),
            page,
            form: Form::Drawn,
            role: ecad_model::Role::Part(ecad_model::PartRole::Head),
            items: Vec::new(),
            connection_points: cps,
            locked: false,
            draws: Default::default(),
        },
    });
    (ops, out)
}

/// Wire `w`'s line on `page`: the item drawing its route there (`wires::routes::route_of_wire_on`) and
/// the item's path.
pub(crate) fn wire_line(doc: &Document, w: WireId, page: PageId) -> Option<(ecad_model::ItemId, ecad_model::Primitive)> {
    let r = ecad_electrical::wires::routes::route_of_wire_on(doc, w, page)?;
    let (_, item, it) = ecad_electrical::wires::routes::route_item(doc, r)?;
    match &it.kind {
        ItemKind::Primitive(p) => Some((item, p.clone())),
        ItemKind::Symbol(_) => None,
    }
}

/// The ends of a line through `points` on `page` that land on no connection point shown there: a terminal takes an end
/// at its centre or on any side of its circle, as the `wire` command lands it.
pub(crate) fn unlanded_ends(doc: &Document, page: PageId, points: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let pt = |(x, y): (f64, f64)| Pt::new(x, y);
    let n = points.len();
    let mut ends = Vec::new();
    for (end, toward) in [(points.first(), points.get(1)), (points.last(), n.checked_sub(2).and_then(|i| points.get(i)))] {
        let Some(end) = end.copied() else { continue };
        let toward = toward.copied().unwrap_or(end);
        let mut shown = ecad_electrical::wires::label_rule::ShownOnce::new(doc, page);
        if shown.landing(pt(end), pt(toward), 1e-6).is_none() {
            ends.push(end);
        }
    }
    ends
}

/// The terminal `t` is a side of, named by its first point: for a point on a side of a terminal's circle
/// (`PointKey::Edge`), the north point of the same owner with the same label (what a reply's `connection_point`
/// gives); any other point is itself.
pub(crate) fn terminal_of(doc: &Document, t: ConnectionPointId) -> ConnectionPointId {
    let Some(x) = doc.connection_points().get(&t).filter(|x| x.key.as_ref().is_some_and(|k| k.edge().is_some())) else { return t };
    doc.connection_points()
        .iter()
        .find(|(_, y)| y.owner == x.owner && y.label == x.label && y.key == Some(ecad_model::PointKey::Edge(ecad_model::Compass::N)))
        .map_or(t, |(id, _)| *id)
}

/// The points of the terminal `t` is a side of, in id order: its four sides for a terminal drawn with a point on each
/// side of its circle, else `t` alone.
pub(crate) fn sides_of(doc: &Document, t: ConnectionPointId) -> Vec<ConnectionPointId> {
    let first = terminal_of(doc, t);
    let sides: Vec<ConnectionPointId> = doc.connection_points().keys().copied().filter(|x| terminal_of(doc, *x) == first).collect();
    if sides.is_empty() { vec![t] } else { sides }
}

/// A route's two ends, each on a side of a terminal's circle named by its terminal ([`terminal_of`]).
pub(crate) fn ends_by_terminal(doc: &Document, ends: [ecad_model::RouteEnd; 2]) -> [ecad_model::RouteEnd; 2] {
    ends.map(|e| match e {
        ecad_model::RouteEnd::Point(t) => ecad_model::RouteEnd::Point(terminal_of(doc, t)),
        other => other,
    })
}

/// Whether `a` and `b` are the same terminal: the same point, or two sides of one terminal's circle.
pub(crate) fn same_terminal(doc: &Document, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    terminal_of(doc, a) == terminal_of(doc, b)
}

/// A device's values as the `setprop` keys name them: its property bag, with a PLC module's and
/// node's typed fields under their keys (`plc.node` as the node's ID, `plc.slot_number`,
/// `plc.addr.start.input|output`, `plc.addr.size`, `plc.ch.<i>.text|address|tag|safe`).
pub(crate) fn plc_view(doc: &Document, c: DeviceId) -> std::collections::BTreeMap<String, String> {
    let Some(d) = doc.devices().get(&c) else { return Default::default() };
    let mut out = d.properties.clone();
    if let ecad_model::DeviceType::PlcSlot(m) = &d.device_type {
        let mut put = |k: String, v: Option<String>| {
            if let Some(v) = v {
                out.insert(k, v);
            }
        };
        put("plc.node".into(), m.node.map(|r| r.hex()));
        put("plc.slot_number".into(), m.slot_number.map(|s| s.to_string()));
        put("plc.addr.start.input".into(), m.address.start.input.map(|s| s.to_string()));
        put("plc.addr.start.output".into(), m.address.start.output.map(|s| s.to_string()));
        put("plc.addr.size".into(), m.address.size.map(|s| s.to_string()));
        put("plc.channel.first".into(), m.first_channel.map(|s| ecad_model::Word::word(s).to_string()));
        put("plc.pins".into(), m.pins.map(|s| ecad_model::Word::word(s).to_string()));
        put("plc.channel_bytes".into(), m.channel_bytes.map(|s| s.to_string()));
        for (i, ch) in m.channels() {
            put(format!("plc.ch.{i}.text"), ch.text.as_ref().map(ToString::to_string));
            put(format!("plc.ch.{i}.address"), ch.address.as_ref().map(ToString::to_string));
            put(format!("plc.ch.{i}.plc_variable"), ch.plc_variable.as_ref().map(ToString::to_string));
            put(format!("plc.ch.{i}.safe"), ch.safe.as_ref().map(ToString::to_string));
        }
    }
    if let ecad_model::DeviceType::PlcNode(r) = &d.device_type {
        let mut put = |k: &str, v: Option<String>| {
            if let Some(v) = v {
                out.insert(k.to_string(), v);
            }
        };
        put("plc.slots", r.slots.map(|s| s.to_string()));
        put("plc.slot.first", r.first_slot.map(|s| ecad_model::Word::word(s).to_string()));
        put("plc.address.start.input", r.start.input.map(|s| s.to_string()));
        put("plc.address.start.output", r.start.output.map(|s| s.to_string()));
    }
    out
}

/// A device's value of `setprop` key `k` ([`plc_view`], else [`ecad_model::Device::value`]);
/// `plc.channels` is a module's count.
pub(crate) fn plc_value(doc: &Document, c: DeviceId, k: &str) -> Option<String> {
    if k == "plc.channels" {
        return match &doc.devices().get(&c)?.device_type {
            ecad_model::DeviceType::PlcSlot(m) => Some(m.channel_count().to_string()),
            _ => None,
        };
    }
    plc_view(doc, c).remove(k).or_else(|| doc.devices().get(&c)?.value(k))
}

/// A hand-made op setting a PLC module's field named by `setprop` key `k` (as a file or a merge
/// might hold it, bypassing the commands): one `ModifyDevice`. `plc.node` takes any ID.
pub(crate) fn plc_raw(doc: &Document, c: DeviceId, k: &str, value: Option<&str>) -> ecad_model::Op {
    let before = doc.devices()[&c].clone();
    let mut after = before.clone();
    let num = |v: Option<&str>| v.map(|t| t.parse::<u32>().unwrap());
    if let ecad_model::DeviceType::PlcNode(r) = &mut after.device_type {
        match k {
            "plc.slots" => r.slots = num(value).map(|n| u16::try_from(n).unwrap()),
            "plc.slot.first" => r.first_slot = value.map(|t| <ecad_model::objects::plc::FirstNumber as ecad_model::Word>::parse(t).unwrap()),
            "plc.address.start.input" => r.start.input = num(value),
            "plc.address.start.output" => r.start.output = num(value),
            _ => panic!("not a node field: {k}"),
        }
        return ecad_model::Op::ModifyDevice { id: c, before, after };
    }
    let ecad_model::DeviceType::PlcSlot(m) = &mut after.device_type else { panic!("{c:?} is not a module") };
    match k {
        "plc.node" => m.node = value.map(|t| DeviceId::parse(t).unwrap()),
        "plc.slot_number" => m.slot_number = num(value).map(|n| u16::try_from(n).unwrap()),
        "plc.addr.start.input" => m.address.start.input = num(value),
        "plc.addr.start.output" => m.address.start.output = num(value),
        "plc.addr.size" => m.address.size = num(value),
        "plc.channels" => m.groups[0].count = u16::try_from(num(value).unwrap_or(0)).unwrap(),
        _ => {
            let rest = k.strip_prefix("plc.ch.").unwrap_or_else(|| panic!("not a module field: {k}"));
            let (i, what) = rest.split_once('.').unwrap();
            let v = value.map(str::to_string);
            m.edit_channel(i.parse().unwrap(), |ch| match what {
                "text" => ch.text = v.as_deref().map(|t| ecad_model::naming::text::Text::new(t).unwrap()),
                "address" => ch.address = v.as_deref().map(|t| ecad_model::naming::text::Text::new(t).unwrap()),
                "tag" => ch.plc_variable = v.as_deref().map(|t| ecad_model::naming::text::Text::new(t).unwrap()),
                "safe" => ch.safe = v.as_deref().map(|t| ecad_model::objects::plc::SafeState::parse(t).unwrap()),
                other => panic!("no channel field {other}"),
            });
        }
    }
    ecad_model::Op::ModifyDevice { id: c, before, after }
}

/// Device `c`'s node data; panics when it is not a node.
pub(crate) fn plc_node(doc: &Document, c: DeviceId) -> ecad_model::objects::plc::PlcNode {
    match &doc.devices()[&c].device_type {
        ecad_model::DeviceType::PlcNode(r) => r.clone(),
        other => panic!("{c:?} is not a node: {other:?}"),
    }
}

/// Strip `c`'s typed data read back as the short text tests compare: `offer` (`12+2PE`), `jumper_bar.<n>` (its
/// positions), `start`, `end`, `after.<label>` (the gap's items, `end_plate,end_stop`), `on.<label>` (`marker`),
/// `level_label.<position>.<level>`, else the device's own value.
pub(crate) fn strip_value(doc: &Document, c: DeviceId, key: &str) -> Option<String> {
    let d = doc.devices().get(&c)?;
    let Some(s) = d.device_type.as_strip() else { return d.value(key) };
    use ecad_electrical::terminal_strips::accessories::{Spot, positions};
    let at =
        |spot: Spot| Some(spot.items(s, &positions(doc, c)).iter().map(|a| a.to_string()).collect::<Vec<_>>().join(",")).filter(|t| !t.is_empty());
    if key == "offer" {
        return ecad_electrical::terminal_strips::offer_of(doc, c).map(|o| o.text());
    }
    if let Some(rest) = key.strip_prefix("jumper_bar.") {
        let (n, field) = rest.split_once('.').map_or((rest, None), |(n, f)| (n, Some(f)));
        let j = s.jumper_bars.get(&n.parse::<u32>().ok()?)?;
        let part = j.part.as_ref();
        return match field {
            None => Some(s.positions_of(j).text()),
            Some("manufacturer_part_no") => part?.manufacturer_part_no().map(str::to_string),
            Some("manufacturer") => part?.manufacturer().map(str::to_string),
            Some("supplier_part_no") => part?.supplier_part_no().map(str::to_string),
            Some(_) => None,
        };
    }
    match key {
        "start" => return at(Spot::Start),
        "end" => return at(Spot::End),
        _ => {}
    }
    if let Some(l) = key.strip_prefix("after.") {
        return at(Spot::After(l.to_string()));
    }
    if let Some(l) = key.strip_prefix("on.") {
        return at(Spot::On(l.to_string()));
    }
    if let Some((p, n)) = key.strip_prefix("level_label.").and_then(|r| r.rsplit_once('.')) {
        return s.level_label(p, n.parse().ok()?).map(|l| l.as_str().to_string());
    }
    d.value(key)
}

/// A strip's data read as [`strip_value`] reads it, by key.
pub(crate) struct StripView(pub Document, pub DeviceId);

impl StripView {
    pub(crate) fn get(&self, key: &str) -> Option<String> {
        strip_value(&self.0, self.1, key)
    }
}

/// `report` that gives the parts list its shipped columns with `more` after them.
pub(crate) fn parts_list_with(more: &[&str]) -> serde_json::Value {
    let shipped = ["item", "tags", "description", "qty", "order_qty", "manufacturer", "manufacturer_part_no"];
    let columns: Vec<_> = shipped.iter().chain(more).map(|c| serde_json::json!({"field": c})).collect();
    serde_json::json!({"report": "Parts list", "columns": columns})
}
