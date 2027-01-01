//! Helpers shared by this crate's tests: the kittest harness around a [`App`], a
//! temporary folder, a pointer click, what a person does in the window (`drive`) and pictures of it (`picture`).
//!
//! [`harness`] takes [`Opts`]; the defaults are the window most tests used (1920×1200,
//! a fresh app with the hover delay off). Tests that need a different shape
//! say so in the options instead of copying the builder.

#![allow(dead_code)]

mod drive;
mod picture;

use std::path::PathBuf;

use ecad_app::shell::app::App;
use ecad_engine::cables::views::Settings;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2};
use egui_kittest::Harness;

pub(crate) use drive::*;
pub(crate) use picture::*;

/// The app in a test window.
pub(crate) type H = Harness<'static, App>;

/// What ecad-desktop's services hook does for Save As: the page view's file-name request raises the
/// app's flag, so the app opens its own dialog.
pub(crate) fn save_as_services(t: &mut App) {
    let requested = t.save_as_flag();
    t.cad.services.pick_save = Some(Box::new(move |name: &str| {
        let ext = std::path::Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase());
        if matches!(ext.as_deref(), None | Some("dwg" | "dxf" | "dwt" | ecad_file::binding::ENDING)) {
            requested.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        None
    }));
}

/// Where a harness's app keeps remembered cable views.
pub(crate) enum Views {
    /// Leave the app's own setting (tests install no host, so it has no settings folder).
    Untouched,
    /// Remember nothing.
    Nothing,
    /// Remember them in this folder.
    At(PathBuf),
}

/// What [`harness`] builds.
pub(crate) struct Opts {
    size: egui::Vec2,
    views: Views,
    deltas: Option<Deltas>,
    /// Boxed: an app is large, and each step that hands the options on would copy it on the test's stack.
    app: Option<Box<App>>,
    panels: bool,
    step: Option<f32>,
    clipped: bool,
}

impl Opts {
    pub(crate) fn new() -> Self {
        Opts { size: egui::vec2(1920.0, 1200.0), views: Views::Untouched, deltas: None, app: None, panels: false, step: None, clipped: false }
    }

    pub(crate) fn size(mut self, w: f32, h: f32) -> Self {
        self.size = egui::vec2(w, h);
        self
    }

    pub(crate) fn views_nothing(mut self) -> Self {
        self.views = Views::Nothing;
        self
    }

    pub(crate) fn views_at(mut self, dir: PathBuf) -> Self {
        self.views = Views::At(dir);
        self
    }

    /// Keep every texture delta, so a frame can be rendered later.
    pub(crate) fn deltas(mut self, deltas: Option<Deltas>) -> Self {
        self.deltas = deltas;
        self
    }

    /// Use this app instead of a fresh one.
    pub(crate) fn app(mut self, t: App) -> Self {
        self.app = Some(Box::new(t));
        self
    }

    /// Sixty frames a second, so that two clicks a few frames apart are a double click. Without it a frame is a quarter of a
    /// second.
    pub(crate) fn sixty(self) -> Self {
        self.step(1.0 / 60.0)
    }

    /// A frame of `seconds`.
    pub(crate) fn step(mut self, seconds: f32) -> Self {
        self.step = Some(seconds);
        self
    }

    /// Clip the app to the window, so that nothing drawn past its edge counts as shown.
    pub(crate) fn clipped(mut self) -> Self {
        self.clipped = true;
        self
    }

    /// Open both side panels first (`project_panel::open_panels`).
    pub(crate) fn panels(mut self) -> Self {
        self.panels = true;
        self
    }
}

/// A test window's context (`with_context_setup`): the interface runtime, and a context that goes with its harness.
/// What the runtime keeps in the context's memory holds the context itself,
/// so without this each such test would leave its context, fonts and all, in the test program.
pub(crate) fn context(ctx: &egui::Context) {
    /// Empties the context's memory when the harness is dropped.
    struct Release;
    impl egui::Plugin for Release {
        fn debug_name(&self) -> &'static str {
            "ecad test release"
        }
        fn on_exit(&mut self, ctx: &egui::Context) {
            // Dropped outside the lock: what it holds may use the context as it goes.
            let held = ctx.memory_mut(std::mem::take);
            drop(held);
        }
    }
    ecad_app::shell::runtime::install_headless(ctx);
    ctx.add_plugin(Release);
}

/// A kittest harness around an app, run for five frames.
pub(crate) fn harness(opts: Opts) -> H {
    let mut h = built(opts);
    h.run_steps(5);
    h
}

/// A kittest harness around an app that has drawn nothing yet but what building it draws.
pub(crate) fn built(opts: Opts) -> H {
    ecad_engine::install();
    let mut t = match opts.app {
        Some(t) => t,
        None => {
            let mut t = Box::new(App::new(None).unwrap());
            t.hover.delay = 0.0;
            t
        }
    };
    if opts.panels {
        crate::pages::project_panel::open_panels(&mut t);
    }
    match opts.views {
        Views::Untouched => {}
        Views::Nothing => {
            let p = t.project().unwrap().clone();
            p.configure(&mut t.cad.session, |p| p.display.view_settings = Settings::none()).unwrap();
        }
        Views::At(dir) => {
            let p = t.project().unwrap().clone();
            p.configure(&mut t.cad.session, move |p| p.display.view_settings = Settings::at(dir)).unwrap();
        }
    }
    let mut b = Harness::builder().with_context_setup(context).with_size(opts.size);
    if let Some(d) = opts.deltas {
        b = b.renderer(Collect(d));
    }
    if let Some(step) = opts.step {
        b = b.with_step_dt(step);
    }
    let clipped = opts.clipped;
    b.build_ui_state(
        move |ui, t: &mut App| {
            let r = ui.ctx().content_rect();
            if clipped {
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            } else {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            }
        },
        *t,
    )
}

/// A dropped harness takes its context with it: the tests of a run share one program, and
/// a context holds the fonts it read.
#[test]
fn a_dropped_harness_leaves_no_context_behind() {
    struct Held(std::sync::Arc<()>);
    impl egui::Plugin for Held {
        fn debug_name(&self) -> &'static str {
            "ecad test held"
        }
    }
    let ours = std::sync::Arc::new(());
    let h = harness(Opts::new());
    h.ctx.add_plugin(Held(ours.clone()));
    drop(h);
    assert_eq!(std::sync::Arc::strong_count(&ours), 1, "the context, and the plugin in it, is gone");
}

/// Held while a picture is made. The system's graphics loader crashes when one thread opens a device while another opens or
/// closes one, and the tests of a run share one program.
pub(crate) fn graphics() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A temporary folder, removed when dropped.
pub(crate) struct Tmp(pub(crate) PathBuf);

impl Tmp {
    pub(crate) fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-ui-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }

    /// `name` in the folder, as text.
    pub(crate) fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Frames until the project that closes is in its file and the other one is read: on a slow disk the window says `Saving`
/// first, then what it opens. Whether a project is open.
pub(crate) fn saved_and_opened(h: &mut Harness<'static, App>) -> bool {
    let start = std::time::Instant::now();
    h.run_steps(4);
    while h.query_by_id("ecad.saving.cancel").is_some() || h.state().files.opening.is_some() {
        assert!(start.elapsed() < std::time::Duration::from_secs(300), "it says {:?} for ever", h.state().files.opening);
        let _ = h.state_mut().wait_opened(std::time::Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(4);
    h.state_mut().status().is_some_and(|s| s.file.path.is_some())
}

/// Start the tool labelled `label` ([`ecad_app::commands::tools::TOOLS`]) on the selection.
pub(crate) fn press(h: &mut Harness<'static, App>, label: &str) {
    let tool = ecad_app::commands::tools::TOOLS.iter().find(|t| t.label == label).unwrap_or_else(|| panic!("no tool {label}"));
    let _ = h.state_mut().tool(tool.id);
    h.run_steps(3);
}

/// Move the pointer to `at` and let two frames pass.
pub(crate) fn pointer_to(h: &mut Harness<'static, App>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
}

/// Press and release the primary button at `at`.
pub(crate) fn click(h: &mut Harness<'static, App>, at: Pos2) {
    pointer_to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(2);
}

/// Press at `from`, drag to `to` and release there, `modifiers` held: a selection window from an
/// empty spot, as a hand draws one.
pub(crate) fn drag_with(h: &mut Harness<'static, App>, from: Pos2, to: Pos2, modifiers: Modifiers) {
    pointer_to(h, from);
    h.event(Event::PointerButton { pos: from, button: PointerButton::Primary, pressed: true, modifiers });
    h.run_steps(2);
    for k in 1..=4 {
        pointer_to(h, from + (to - from) * (k as f32 / 4.0));
    }
    h.event(Event::PointerButton { pos: to, button: PointerButton::Primary, pressed: false, modifiers });
    h.run_steps(2);
}

/// [`drag_with`] with no key held.
pub(crate) fn drag(h: &mut Harness<'static, App>, from: Pos2, to: Pos2) {
    drag_with(h, from, to, Modifiers::NONE);
}

/// Connection points at `at` on the active page (a wire runs between two connection points): one drawn device holding
/// one point per place, committed straight to the ledger. Returns the points, in the order given.
pub(crate) fn points_at(t: &mut App, at: &[(f64, f64)]) -> Vec<ecad_model::ConnectionPointId> {
    use ecad_model::{Author, ConnectionPoint, ConnectionPointId, Device, DeviceId, Form, Op, Pt, Representation, RepresentationId, Subject};
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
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
        let rep: RepresentationId = p.ids.fresh();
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
    .unwrap()
}

/// `wire` through `points` (JSON form), first putting a connection point at each end that has
/// none (a line with a free end carries no wire). The command's JSON result.
pub(crate) fn wire_pp(t: &mut App, points: &[(f64, f64)]) -> serde_json::Value {
    let p = t.project().unwrap().clone();
    let shown: Vec<ecad_model::Pt> = p
        .read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            let page = p.active_page().unwrap_or(doc.page_order()[0]);
            ecad_model::connectivity::derive::connection_point_positions(doc, page).into_iter().map(|(_, _, at)| at).collect()
        })
        .unwrap();
    let ends: Vec<(f64, f64)> = [points.first(), points.last()]
        .into_iter()
        .flatten()
        .copied()
        .filter(|(x, y)| !shown.iter().any(|q| q.near(ecad_model::Pt::new(*x, *y), 1e-6)))
        .collect();
    if !ends.is_empty() {
        points_at(t, &ends);
    }
    let pts: Vec<[f64; 2]> = points.iter().map(|(x, y)| [*x, *y]).collect();
    t.cad.run("wire", serde_json::json!({ "points": pts })).unwrap()
}

/// The end cable `cable` arrives at on `page` at `at`, linked to its first end: `addreference` with no wires drawn, for tests
/// about what two ends say of each other (texts, previews, page panels). The page shown stays the one shown.
pub(crate) fn reference_end(t: &mut App, cable: ecad_model::CableId, page: ecad_model::PageId, at: (f64, f64)) {
    let p = t.project().unwrap().clone();
    let (shown, first) = p.read(&mut t.cad.session, |p, _| (p.active_page(), first_reference(p.ledger.document(), cable))).unwrap();
    p.open_page(&mut t.cad.session, page).unwrap();
    let end = serde_json::json!({ "cable": cable.hex(), "direction": "from", "link": first.hex(), "at": [at.0, at.1] });
    t.cad.run("addreference", end).unwrap();
    if let Some(shown) = shown {
        p.open_page(&mut t.cad.session, shown).unwrap();
    }
}

/// The first reference end of `cable`.
fn first_reference(doc: &ecad_model::Document, cable: ecad_model::CableId) -> ecad_model::RepresentationId {
    let mut ends = doc.representations_of(ecad_model::Subject::Cable(cable));
    ends.find(|(_, r)| r.role == ecad_model::Role::Reference).map(|(id, _)| id).expect("the cable has a reference to pair with")
}

/// `p`, or the first point right of it that no card (header or open body, or the running tool's) covers: the cards float over the
/// page, and a click meant for the page must land on it.
pub(crate) fn off_cards(h: &Harness<'static, App>, p: Pos2) -> Pos2 {
    let Some(s) = h.state().shell.slots else { return p };
    let covers: Vec<egui::Rect> = s
        .card_heads
        .iter()
        .copied()
        .chain(s.bodies.iter().flatten().copied())
        .chain([s.right])
        .chain(h.state().shell.tools.card.rect)
        .filter(|r| r.width() > 0.0)
        .collect();
    let mut p = p;
    while let Some(r) = covers.iter().find(|r| r.contains(p)) {
        p.x = r.right() + 20.0;
    }
    p
}

/// The filter for the control whose stable id (AccessKit's author id) is `id`: tests find a control by it, as the
/// control channel does, while its accessible name is the translated words a screen reader says.
pub(crate) fn by_id<'a>(id: &str) -> egui_kittest::kittest::By<'a> {
    let id = id.to_string();
    egui_kittest::kittest::By::new().predicate(move |n| n.author_id() == Some(id.as_str()))
}

/// Finding controls by their stable id ([`by_id`]).
pub(crate) trait ById<'t, 'n, N: egui_kittest::kittest::NodeT<'t> + 't>: egui_kittest::kittest::Queryable<'t, 'n, N> {
    /// The control with stable id `id`, if one is shown.
    fn query_by_id(&'n self, id: &str) -> Option<N> {
        self.query(by_id(id))
    }
    /// The control with stable id `id`; panics, naming it and the caller's line, when none is shown.
    #[track_caller]
    fn get_by_id(&'n self, id: &str) -> N {
        match self.query(by_id(id)) {
            Some(n) => n,
            None => panic!("no control with stable id {id:?}"),
        }
    }
    /// Every control with stable id `id`.
    fn query_all_by_id(&'n self, id: &str) -> impl Iterator<Item = N> + 't {
        self.query_all(by_id(id))
    }
}

impl<'t, 'n, N: egui_kittest::kittest::NodeT<'t> + 't, Q: egui_kittest::kittest::Queryable<'t, 'n, N> + ?Sized> ById<'t, 'n, N> for Q {}

/// The control named by `key`: its stable id when one carries it, else its accessible name. For the helpers that
/// take either a control's id (`ecad.merge.ok`) or the words a person reads (`Cancel`): ids and words never coincide.
pub(crate) fn get_by_key<'n>(h: &'n Harness<'static, App>, key: &'n str) -> egui_kittest::Node<'n> {
    use egui_kittest::kittest::Queryable;
    h.query_by_id(key).unwrap_or_else(|| h.get_by_label(key))
}

/// Whether a control named by `key` ([`get_by_key`]) is shown.
pub(crate) fn has_key(h: &Harness<'static, App>, key: &str) -> bool {
    use egui_kittest::kittest::Queryable;
    h.query_by_id(key).is_some() || h.query_by_label(key).is_some()
}

/// Every control named by `key` ([`get_by_key`]).
pub(crate) fn all_by_key<'n>(h: &'n Harness<'static, App>, key: &'n str) -> Vec<egui_kittest::Node<'n>> {
    use egui_kittest::kittest::Queryable;
    let by_id: Vec<_> = h.query_all_by_id(key).collect();
    if by_id.is_empty() { h.query_all_by_label(key).collect() } else { by_id }
}

// ------------------------------------------------------------------ colours in a picture

/// The colour `meaning` has on the sheet the project is shown on: what the app draws it in, so a check of a picture
/// follows the sheet's palette.
pub(crate) fn sheet_colour(h: &mut Harness<'static, App>, meaning: ecad_model::palette::Meaning) -> egui::Color32 {
    ecad_widgets::color(shown_sheet(h).color(meaning))
}

/// The colour lines and texts with no colour of their own are drawn in on the sheet shown: the canvas's standard
/// colour, set against the sheet.
pub(crate) fn drawn_colour(h: &mut Harness<'static, App>) -> egui::Color32 {
    use ecad_canvas::doc::color::{aci_rgb, display_rgb};
    let c = display_rgb(aci_rgb(7), ecad_canvas::doc::color::Ground::Ink, ecad_engine::cables::draw::rgb(shown_sheet(h).sheet));
    egui::Color32::from_rgb(c.0, c.1, c.2)
}

/// Where the text `text` stands on the page shown (its middle), and the colour it is drawn in. The frame's own texts
/// are not looked at.
pub(crate) fn drawn_text(h: &mut Harness<'static, App>, text: &str) -> (Pos2, egui::Color32) {
    use ecad_canvas::doc::{EntityKind, color::Color};
    let d = h.state().cad.session.doc().unwrap();
    let e = (d.model.iter())
        .filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER)
        .find(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == text))
        .unwrap_or_else(|| panic!("{text} is not drawn"));
    let b = ecad_canvas::doc::entity_bounds(d, e, 0);
    let own = match e.common.color {
        Color::ByLayer | Color::ByBlock | Color::Index(7) => None,
        c => Some(c.resolve(Color::Index(7), Color::Index(7))),
    };
    let middle = ecad_canvas::geom::Vec2::new((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0);
    let at = h.state().cad.canvas.xf.expect("the canvas was laid out").to_screen(middle);
    (at, own.map_or_else(|| drawn_colour(h), |c| egui::Color32::from_rgb(c.0, c.1, c.2)))
}

fn shown_sheet(h: &mut Harness<'static, App>) -> &'static ecad_model::palette::Sheet {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.display.sheet).unwrap()
}

/// Whether two colours of a picture are the same but for smoothing. Close enough to tell a line in the drawing's ink
/// from the title block's lighter lines and from the backdrop around the sheet.
fn same_colour(c: egui::Color32, want: egui::Color32) -> bool {
    [(c.r(), want.r()), (c.g(), want.g()), (c.b(), want.b())].iter().all(|(a, b)| a.abs_diff(*b) <= 30)
}

fn pixel_at(img: &egui::ColorImage, x: i32, y: i32) -> Option<egui::Color32> {
    let (x, y) = (usize::try_from(x).ok()?, usize::try_from(y).ok()?);
    (x < img.size[0]).then(|| img.pixels.get(y * img.size[0] + x).copied()).flatten()
}

/// Whether `want` is painted within `r` pixels of `at`.
pub(crate) fn colour_near(img: &egui::ColorImage, at: Pos2, r: i32, want: egui::Color32) -> bool {
    let (x, y) = (at.x.round() as i32, at.y.round() as i32);
    (-r..=r).any(|dx| (-r..=r).any(|dy| pixel_at(img, x + dx, y + dy).is_some_and(|c| same_colour(c, want))))
}

/// How thick the line through `at` is, in pixels, measured up and down within `r`: what is nearer to `want` than to
/// the sheet's own colour, so a thick line's smoothed edges count.
pub(crate) fn thickness(img: &egui::ColorImage, at: Pos2, r: i32, want: egui::Color32, sheet: egui::Color32) -> usize {
    let far =
        |a: egui::Color32, b: egui::Color32| u32::from(a.r().abs_diff(b.r())) + u32::from(a.g().abs_diff(b.g())) + u32::from(a.b().abs_diff(b.b()));
    let (x, y) = (at.x.round() as i32, at.y.round() as i32);
    (-r..=r).filter_map(|dy| pixel_at(img, x, y + dy)).filter(|c| far(*c, want) < far(*c, sheet)).count()
}

/// `report` that gives the parts list its shipped columns with `more` after them.
pub(crate) fn parts_list_with(more: &[&str]) -> serde_json::Value {
    let shipped = ["item", "tags", "description", "qty", "order_qty", "manufacturer", "manufacturer_part_no"];
    let columns: Vec<_> = shipped.iter().chain(more).map(|c| serde_json::json!({"field": c})).collect();
    serde_json::json!({"report": "Parts list", "columns": columns})
}

/// Go to Panels as the person does: the panel layout page opened last is shown there, with its own tools.
pub(crate) fn to_panels(h: &mut Harness<'static, App>) {
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Panels);
    h.run_steps(4);
}
