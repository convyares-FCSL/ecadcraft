//! One update pipeline for every derived view: [`Views`].
//!
//! The project owns one [`Views`], built once with the engine's inputs ([`EngineInputs`]) on open,
//! reload and branch switch, and after that updated only by the three commit paths (command,
//! drawing commit, undo and redo), each in the same three calls:
//!
//! ```text
//! let pending = views.begin(before_doc, &ops);       // nothing changes yet
//! <the path's own commit>                            // refused: drop `pending`
//! let changes = views.finish(after_doc, tx_ops, pending);
//! ```
//!
//! # What a commit pays for
//! `finish` updates the indexes the next command and the shown page need. Everything else follows after the command:
//! - The Checks list, the rating results and the load tree only note what changed; [`Views::catch_up`] works that out, for
//!   what changed alone, in a later frame or before an agent's answer.
//! - The report models are no part of a commit. [`Views::reports`] brings them up to date when they are read, whole, so
//!   nobody can read old ones; [`Views::last_reports`] is what sheet counts and page numbers go by in between.
//!   A commit does not free the ones they replace either: that is done on a thread of its own.
//!
//! Every derived view has one way in: this set. Another document state (an
//! issued or finalised revision) is read through [`Views::detached`].
//!
//! This module excludes the engine: what the engine does with [`Changes`] (the change log, the
//! redraw) is ecad-engine's `Project::apply_changes`.
#![deny(clippy::wildcard_enum_match_arm)]

pub(crate) mod changes;

use std::sync::{Arc, OnceLock};

use ecad_model::document::effect::{Effect, Effects};
use ecad_model::document::view::{DerivedView, NoteCx, Outcome, PageSet, Phase};
use ecad_model::{Document, Op};

pub use crate::checks::view::ChecksView;
use crate::circuits::power_view::PowerScope;
pub use crate::circuits::power_view::PowerView;
pub use crate::circuits::view::RatingView;
pub use crate::connectors::view::{ConnectorsScope, ConnectorsView};
pub(crate) use crate::devices::view::{DevicesFeed, DevicesScope};
pub use crate::pages::frame_view::{FrameScope, FrameView};
pub use crate::pages::tree_view::{TreeFeed, TreeScope};
pub use crate::pages::view::{PagesScope, PagesView, points_pages};
pub use crate::properties::view::{PropsFeed, PropsScope};
pub use crate::references::view::{ReferencesScope, ReferencesView};
pub use changes::Changes;

use crate::checks::kept::{Checks, Moved};
use crate::plc::kept::Plc;
use crate::reports::kept::ReportModels;

use crate::circuits::kept::Touch;
use crate::wires::given::Given;
use ecad_model::look::Look;

/// What the engine supplies to the views: the text look, and any later
/// engine-made input. ecad-engine fills it in.
#[derive(Clone)]
pub struct EngineInputs {
    /// How a text is drawn on this machine, and how wide.
    pub look: Arc<dyn Look + Send + Sync>,
    /// Every crate's defaults and style catalogues.
    pub registry: &'static ecad_model::registry::data::Registry,
    /// The pictures whose bytes are lost, as far as the engine knows ([`Views::set_lost_images`]).
    pub lost_images: Arc<crate::checks::images::LostImages>,
}

impl std::fmt::Debug for EngineInputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EngineInputs").finish_non_exhaustive()
    }
}

/// What a view's update reads besides the document: the engine's inputs and the outcomes of
/// earlier stages.
#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub engine: &'a EngineInputs,
    /// The page whose frame is kept (`FrameView`), if any.
    pub frame_page: Option<ecad_model::PageId>,
}

/// A model worked out whole from the document when it is read, and kept until a change reaches it: reading it is what
/// brings it up to date.
#[derive(Debug)]
struct Whole<T> {
    now: OnceLock<T>,
    last: Option<T>,
}

impl<T> Default for Whole<T> {
    fn default() -> Self {
        Whole { now: OnceLock::new(), last: None }
    }
}

impl<T: Send + 'static> Whole<T> {
    /// The model as the document is.
    fn read(&self, build: impl FnOnce() -> T) -> &T {
        self.now.get_or_init(build)
    }

    /// The model as last worked out, which may be of an earlier state.
    fn last(&self) -> Option<&T> {
        self.now.get().or(self.last.as_ref())
    }

    /// The document changed. The model before the last is let go of here, but not at the edit's cost ([`free_apart`]).
    fn stale(&mut self) {
        if let Some(was) = self.now.take() {
            free_apart(self.last.replace(was));
        }
    }
}

/// Free `old` on a thread of its own: a model of a large project is very many small pieces, and giving them back takes
/// far longer than what made it old. Where no thread can be started it is freed here.
pub fn free_apart<T: Send + 'static>(old: Option<T>) {
    if let Some(old) = old {
        let _ = std::thread::Builder::new().name("ecad-free".into()).spawn(move || drop(old));
    }
}

/// A view built on first show (the checks list, the rating results): skipped by the pipeline
/// until then, at no cost.
#[derive(Debug)]
pub struct Lazy<V>(Option<V>);

impl<V> Default for Lazy<V> {
    fn default() -> Self {
        Lazy(None)
    }
}

impl<V> Lazy<V> {
    /// The view, once built.
    pub fn get(&self) -> Option<&V> {
        self.0.as_ref()
    }

    /// The view, once built, to update.
    pub fn get_mut(&mut self) -> Option<&mut V> {
        self.0.as_mut()
    }

    /// The view, built by `build` the first time.
    pub fn get_or_build(&mut self, build: impl FnOnce() -> V) -> &mut V {
        self.0.get_or_insert_with(build)
    }

    /// Keep `view` as the built view.
    pub fn set(&mut self, view: V) {
        self.0 = Some(view);
    }

    /// Forget the view: it is built again on its next show.
    pub fn reset(&mut self) {
        self.0 = None;
    }
}

/// Each kept view's scope, noted on the document before the ops ([`Views::begin`]).
#[derive(Debug, Default)]
pub struct Pending {
    references: ReferencesScope,
    connectors: ConnectorsScope,
    pages: PagesScope,
    frame: FrameScope,
    after: Option<After>,
    plc: bool,
    tree: TreeScope,
    devices: DevicesScope,
    props: PropsScope,
    /// What reaches the potentials the wires take from.
    given: Touch,
}

/// What the changes since the Checks list, the rating results and the load tree were last caught up with reach, each noted
/// on the state before its commit and on the state after it.
#[derive(Debug, Clone, Default)]
struct After {
    rating: Touch,
    power: PowerScope,
    checks: crate::checks::Scope,
}

impl After {
    /// `plc`: whether the PLC model is among what they reach in `doc` ([`crate::plc::kept::touched`]).
    fn note(&mut self, doc: &Document, effects: &Effects<'_>, phase: Phase, plc: bool) {
        self.checks.note_plc(plc);
        for effect in effects {
            self.rating.note(doc, effect);
            self.power.note(doc, effect, phase == Phase::After);
            self.checks.note(doc, effect);
        }
    }

    fn extend(&mut self, other: After) {
        self.rating.extend(other.rating);
        self.power.extend(other.power);
        self.checks.extend(other.checks);
    }
}

/// The Checks list with the rating results and the load tree its rows read, built together: for a first build off the
/// thread ([`Views::start_checks`], [`Views::install_checks`]).
#[derive(Debug)]
pub struct ChecksBuild {
    rating: RatingView,
    power: PowerView,
    checks: ChecksView,
}

impl ChecksBuild {
    /// All three of `doc`, from scratch, with tolerance `tol`.
    pub fn of(doc: &Document, tol: f64, inputs: &EngineInputs) -> ChecksBuild {
        let look = &*inputs.look;
        let power = PowerView::build(doc);
        let rating = RatingView::build(doc, &power);
        let plc = Plc::build_with(doc, look);
        let checks = ChecksView::build(doc, tol, look, inputs.registry, rating.kept(), &power, &plc);
        ChecksBuild { rating, power, checks }
    }
}

/// How much was gone through to follow the changes, counted since the views were made: what a test holds against the size
/// of the project ([`Views::work`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Work {
    /// Objects and values whose check rows were read again.
    pub checks: u64,
    /// Wires whose own fields were read again for the required-field counts.
    pub wires: u64,
    /// Wires and cables whose rating was worked out again.
    pub rated: u64,
    /// Loads whose volt drop from the supply was added up again.
    pub loads: u64,
    /// Nets the devices protecting those were looked for from.
    pub traced: u64,
    /// Power sources whose circuits were walked again.
    pub walked: u64,
    /// PLC slots read again.
    pub slots: u64,
    /// Nets the potential that feeds them was looked for again.
    pub fed: u64,
    /// Wires read to say what another wire for their potential does to them.
    pub counted: u64,
    /// Pages whose texts were held against what they print over again.
    pub texts: u64,
}

impl std::ops::Sub for Work {
    type Output = Work;

    /// What was gone through since `before`.
    fn sub(self, before: Work) -> Work {
        Work {
            checks: self.checks - before.checks,
            wires: self.wires - before.wires,
            rated: self.rated - before.rated,
            loads: self.loads - before.loads,
            traced: self.traced - before.traced,
            walked: self.walked - before.walked,
            slots: self.slots - before.slots,
            fed: self.fed - before.fed,
            counted: self.counted - before.counted,
            texts: self.texts - before.texts,
        }
    }
}

/// The views worked out for another document state ([`Views::detached`]): not kept, not
/// updated, dropped after use.
#[derive(Debug)]
pub struct Detached {
    inputs: EngineInputs,
    reports: OnceLock<ReportModels>,
}

impl Detached {
    /// The views of a state, worked out with `inputs` ([`Views::inputs`]) as they are read, on any thread.
    pub fn new(inputs: EngineInputs) -> Detached {
        Detached { inputs, reports: OnceLock::new() }
    }

    /// The report models of that state, `doc`.
    pub fn reports(&self, doc: &Document) -> &ReportModels {
        self.reports.get_or_init(|| ReportModels::build_with(doc, &*self.inputs.look))
    }

    /// Every open row of that state `doc`, worked out from scratch with tolerance `tol`, in book order.
    pub fn checks(&self, doc: &Document, tol: f64) -> Vec<crate::checks::Check> {
        self.listed_checks(doc, tol).open
    }

    /// As [`Detached::checks`], with the ignored rows.
    pub fn listed_checks(&self, doc: &Document, tol: f64) -> crate::checks::Listed {
        crate::checks::listed(doc, tol, &*self.inputs.look, self.inputs.registry, &self.inputs.lost_images)
    }
}

/// Every derived view the project keeps, in stage order.
#[derive(Debug)]
pub struct Views {
    inputs: EngineInputs,
    // Stage 1: indexes that depend only on the document.
    references: ReferencesView,
    connectors: ConnectorsView,
    given: Given,
    // Stage 2: pages.
    pages: PagesView,
    frame: FrameView,
    // Worked out whole when read.
    reports: Whole<ReportModels>,
    plc: Whole<Plc>,
    // Followed after the command: the rating results, built on first show (the Wires and Cables tabs, or the Checks list),
    // and the load tree, built with them (their current from Power) and with the Checks list; then the Checks list, built
    // on first show (its rating rows follow the rating results, its Power and Heat rows the load tree).
    rating: Lazy<RatingView>,
    power: Lazy<PowerView>,
    checks: Lazy<ChecksView>,
    /// The mark of a Checks list forgotten while it was marked, for the one built next.
    checks_mark: Option<crate::checks::kept::Marked>,
    /// What changed since those three were last caught up with.
    after: After,
    /// Something changed since then.
    behind: bool,
    /// What changed since a first build of them was started off the thread.
    building: Option<After>,
    /// The rows about the generated pages may be of an earlier state.
    pages_stale: bool,
    work: Work,
    // Stage 3: feeds for the change log.
    tree: TreeFeed,
    devices: DevicesFeed,
    props: PropsFeed,
    /// Counts every [`Views::rebuild`]: a view built off the thread for an earlier count is not
    /// installed ([`Views::install_checks`]).
    epoch: u64,
}

impl Views {
    /// No view built yet; [`Views::rebuild`] builds the kept ones.
    pub fn new(inputs: EngineInputs) -> Self {
        let registry = inputs.registry;
        Views {
            inputs,
            references: ReferencesView::default(),
            connectors: ConnectorsView::default(),
            given: Given::default(),
            reports: Whole::default(),
            plc: Whole::default(),
            pages: PagesView::new(registry),
            frame: FrameView::default(),
            rating: Lazy::default(),
            power: Lazy::default(),
            checks: Lazy::default(),
            checks_mark: None,
            after: After::default(),
            behind: false,
            building: None,
            pages_stale: true,
            work: Work::default(),
            tree: TreeFeed,
            devices: DevicesFeed::default(),
            props: PropsFeed::default(),
            epoch: 0,
        }
    }

    /// How many times the views were rebuilt whole (open, reload, branch switch).
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// Put in report models built elsewhere (off the window's thread) of the current document. Refused (`false`) when they
    /// are up to date already.
    pub fn install_reports(&mut self, models: ReportModels) -> bool {
        self.reports.now.set(models).is_ok()
    }

    /// A first build of the Checks list starts off the thread, on a copy of the document as it is now: what changes from
    /// here on is caught up with once it is put in ([`Views::install_checks`]).
    pub fn start_checks(&mut self) {
        self.building = Some(After::default());
    }

    /// Put in the Checks list, rating results and load tree of the document as it was at [`Views::start_checks`], when
    /// this set was built `epoch` times. Refused (`false`) when the list is there already or the views were built again.
    pub fn install_checks(&mut self, epoch: u64, built: ChecksBuild) -> bool {
        let Some(since) = self.building.take() else { return false };
        if epoch != self.epoch || self.checks.get().is_some() {
            return false;
        }
        let ChecksBuild { rating, power, checks } = built;
        self.rating.set(rating);
        self.power.set(power);
        self.put_checks(checks);
        self.after = since;
        self.behind = true;
        true
    }

    fn put_checks(&mut self, mut view: ChecksView) {
        if let Some(mark) = self.checks_mark.take() {
            view.model_mut().set_mark(mark);
        }
        self.pages_stale = true;
        self.checks.set(view);
    }

    /// The wires that the potentials' wires in `after` reach, as they are in `doc`, to say what the change does to them
    /// ([`crate::wires::followed`]).
    pub(crate) fn before_rewiring(&mut self, doc: &Document, after: &ecad_model::ProjectSettings) -> Option<crate::wires::followed::Before> {
        let before = self.given.before(doc, after)?;
        self.work.counted += before.wires() as u64;
        Some(before)
    }

    /// What following the changes has gone through so far.
    pub fn work(&self) -> Work {
        self.work
    }

    /// The text look the views are built with, to build one off the thread
    /// ([`ReportModels::build_with`]).
    pub fn look(&self) -> Arc<dyn Look + Send + Sync> {
        self.inputs.look.clone()
    }

    /// The engine's inputs the views are built with.
    pub fn inputs(&self) -> &EngineInputs {
        &self.inputs
    }

    /// The kept frame's view: what the active page's frame last showed.
    pub fn frame(&self) -> &FrameView {
        &self.frame
    }

    /// The kept frame's view, for the engine to record what it drew.
    pub fn frame_mut(&mut self) -> &mut FrameView {
        &mut self.frame
    }

    /// The kept reference index.
    pub fn references(&self) -> &crate::references::devices::index::RefIndex {
        self.references.index()
    }

    /// The references view, to put it out of step on purpose (tests of verify mode only).
    pub fn references_view_mut(&mut self) -> &mut ReferencesView {
        &mut self.references
    }

    /// The kept connector index.
    pub fn connectors(&self) -> &crate::connectors::Index {
        self.connectors.index()
    }

    /// The report models of `doc`, the current document: brought up to date by being read.
    pub fn reports(&self, doc: &Document) -> &ReportModels {
        self.reports.read(|| ReportModels::build_with(doc, &*self.inputs.look))
    }

    /// Whether the report models are up to date, so reading them costs nothing.
    pub fn reports_current(&self) -> bool {
        self.reports.now.get().is_some()
    }

    /// The report models as they were last brought up to date, if they ever were: what sheet counts and page numbers go by
    /// between those moments. Never for a value somebody reads: that is [`Views::reports`].
    pub fn last_reports(&self) -> Option<&ReportModels> {
        self.reports.last()
    }

    /// The report models, brought up to date, when a page of `doc` is drawn from them: what page numbers are checked with.
    pub fn page_reports(&self, doc: &Document) -> Option<&ReportModels> {
        crate::pages::generated::has_bom_page(doc).then(|| self.reports(doc))
    }

    /// What an answer about `page` reads: the report models brought up to date when the page is drawn from them, as last
    /// brought up to date for any other.
    pub fn reports_of(&self, doc: &Document, page: ecad_model::PageId) -> Option<&ReportModels> {
        if crate::pages::generated::shows_reports(doc, page) { self.page_reports(doc) } else { self.last_reports() }
    }

    /// The PLC model of `doc`, the current document.
    pub fn plc(&self, doc: &Document) -> &Plc {
        self.plc.read(|| Plc::build_with(doc, &*self.inputs.look))
    }

    /// Work out what changed since the load tree, the rating results and the Checks list were last caught up with: for the
    /// objects that changed alone. The rows about the generated pages wait for the reports ([`Views::checks`]).
    pub fn catch_up(&mut self, doc: &Document) {
        if !std::mem::take(&mut self.behind) {
            return;
        }
        let After { rating, power, checks } = std::mem::take(&mut self.after);
        let Some(tree) = self.power.get_mut() else { return };
        if let Some(results) = self.rating.get_mut() {
            results.let_go_of_currents();
        }
        tree.update(doc, power);
        self.work.walked += tree.rewalked() as u64;
        let Some(results) = self.rating.get_mut() else { return };
        results.update(doc, &rating, tree);
        self.work.rated += results.kept().evaluated as u64;
        self.work.traced += results.kept().retraced as u64;
        if self.checks.get().is_none() {
            return;
        }
        let slots = &mut self.work.slots;
        let plc = self.plc.read(|| {
            let plc = Plc::build_with(doc, &*self.inputs.look);
            *slots += plc.slots.len() as u64;
            plc
        });
        if let Some(view) = self.checks.get_mut() {
            let before = (view.model().read_again(), view.model().wires_read(), view.model().load_drops_read());
            view.update(doc, checks, &self.inputs, results, tree, plc);
            self.work.checks += view.model().read_again() - before.0;
            self.work.wires += view.model().wires_read() - before.1;
            self.work.loads += view.model().load_drops_read() - before.2;
            view.set_lost_images(doc, &self.inputs.lost_images);
        }
    }

    /// Bring the Checks rows about what a page's texts print over up to date, for at most `most` of the pages behind. Whether
    /// none is behind now.
    pub fn catch_up_texts(&mut self, doc: &Document, most: usize) -> bool {
        let Some(view) = self.checks.get_mut() else { return true };
        let before = view.model().texts_read();
        let done = view.read_texts(doc, &self.inputs, most);
        self.work.texts += view.model().texts_read() - before;
        done
    }

    /// The rating results, built on their first show (with the load tree their current from Power
    /// comes from, if not kept yet) and kept after that.
    pub fn rating(&mut self, doc: &Document) -> &crate::circuits::kept::Kept {
        self.follow_rating(doc);
        self.rating.get_or_build(RatingView::default).kept()
    }

    /// The volt drop added up from the supply to the far end of `s`, from the kept rating results and load tree.
    pub fn from_supply(&mut self, doc: &Document, s: crate::circuits::RatedSubject) -> Option<crate::circuits::from_supply::Dropped> {
        self.follow_rating(doc);
        self.rating.get()?.kept().from_supply(doc, self.power.get()?.tree(), s)
    }

    fn follow_rating(&mut self, doc: &Document) {
        self.catch_up(doc);
        let power = self.power.get_or_build(|| PowerView::build(doc));
        self.rating.get_or_build(|| RatingView::build(doc, power));
    }

    /// The Checks list as the document is, the rows about the generated pages too: built on its first show with tolerance
    /// `tol` (with the rating results and the load tree, if not kept yet) and kept after that.
    pub fn checks(&mut self, doc: &Document, tol: f64) -> &Checks {
        if self.checks.get().is_none() {
            self.follow_rating(doc);
            let plc = self.plc.read(|| Plc::build_with(doc, &*self.inputs.look));
            if let (Some(rating), Some(power)) = (self.rating.get(), self.power.get()) {
                let mut view = ChecksView::build(doc, tol, &*self.inputs.look, self.inputs.registry, rating.kept(), power, plc);
                view.set_lost_images(doc, &self.inputs.lost_images);
                self.put_checks(view);
            }
        }
        self.catch_up(doc);
        self.catch_up_texts(doc, usize::MAX);
        self.check_pages(doc);
        static NONE: std::sync::LazyLock<Checks> = std::sync::LazyLock::new(Checks::default);
        self.checks.get().map_or(&NONE, ChecksView::model)
    }

    /// Read the rows about the generated pages again if the document changed since: this brings the reports up to date when
    /// a page or an order needs them.
    pub fn check_pages(&mut self, doc: &Document) {
        if self.checks.get().is_none() || !std::mem::take(&mut self.pages_stale) {
            return;
        }
        let reports = crate::checks::follow_reports(doc).then(|| self.reports(doc));
        let rows = crate::checks::page_rows(doc, reports, &*self.inputs.look);
        if let Some(view) = self.checks.get_mut() {
            view.model_mut().set_pages(rows);
        }
    }

    /// Whether the rows about the generated pages are of the document as it is.
    pub fn pages_checked(&self) -> bool {
        !self.pages_stale
    }

    /// Mark the check rows as they are on `doc`: [`Views::moved_checks`] tells what changed after it. `false` when the list
    /// is not built yet, and nothing is marked.
    pub fn mark_checks(&mut self, doc: &Document) -> bool {
        self.checks_mark = None;
        self.catch_up(doc);
        self.catch_up_texts(doc, usize::MAX);
        let Some(view) = self.checks.get_mut() else { return false };
        view.model_mut().mark();
        true
    }

    /// The open check rows, before and now, of what changed since [`Views::mark_checks`]: only the changed objects are
    /// read, so it costs what the change did, whatever the size of the project. `None` when the list is not built.
    pub fn moved_checks(&mut self, doc: &Document) -> Option<Moved> {
        self.catch_up(doc);
        self.catch_up_texts(doc, usize::MAX);
        self.checks.get_mut().map(|v| v.model_mut().moved())
    }

    /// What changed in the Checks list since this was last asked ([`Checks::follow`]).
    pub fn follow_checks(&mut self) -> Option<crate::checks::kept::Followed> {
        self.checks.get_mut().and_then(|v| v.model_mut().follow())
    }

    /// Say which pictures of the project are lost: the kept Checks list names their images.
    pub fn set_lost_images(&mut self, doc: &Document, lost: crate::checks::images::LostImages) {
        self.inputs.lost_images = Arc::new(lost);
        if let Some(view) = self.checks.get_mut() {
            view.set_lost_images(doc, &self.inputs.lost_images);
        }
    }

    /// The load tree, built on its first show and kept after that (Project ▸ Power reads it).
    pub fn power(&mut self, doc: &Document) -> &PowerView {
        self.catch_up(doc);
        self.power.get_or_build(|| PowerView::build(doc))
    }

    /// The load tree, if kept (with the Checks list) and caught up with every change.
    pub fn kept_power(&self) -> Option<&PowerView> {
        self.power.get().filter(|_| !self.behind)
    }

    /// The load tree as last caught up with ([`Views::catch_up`]), if kept: for a list that follows in the frame the window
    /// catches up in.
    pub fn last_power(&self) -> Option<&PowerView> {
        self.power.get()
    }

    /// The Checks list as last caught up with ([`Views::catch_up`]), if built.
    pub fn kept_checks(&self) -> Option<&crate::checks::kept::Checks> {
        self.checks.get().map(ChecksView::model)
    }

    /// Before phase: every kept view notes `ops` on the document before them. Changes nothing.
    pub fn begin(&self, before: &Document, ops: &[Op]) -> Pending {
        let effects = Effects::of(ops);
        let cx = NoteCx { doc: before, phase: Phase::Before, effects: &effects };
        let mut pending = Pending::default();
        note_view::<_, Inputs<'_>>(&self.references, &cx, &mut pending.references);
        // The end of the references' Before phase: what they show before the ops.
        self.references.take(before, &mut pending.references, &*self.inputs.look);
        note_view::<_, Inputs<'_>>(&self.connectors, &cx, &mut pending.connectors);
        note_view::<_, Inputs<'_>>(&self.pages, &cx, &mut pending.pages);
        note_view::<_, Inputs<'_>>(&self.frame, &cx, &mut pending.frame);
        pending.plc = crate::plc::kept::touched(before, &effects);
        if self.follows() {
            pending.after.get_or_insert_default().note(before, &effects, Phase::Before, pending.plc);
        }
        note_view::<_, Inputs<'_>>(&self.tree, &cx, &mut pending.tree);
        note_view::<_, Inputs<'_>>(&self.devices, &cx, &mut pending.devices);
        note_view::<_, Inputs<'_>>(&self.props, &cx, &mut pending.props);
        for effect in &effects {
            pending.given.note(before, effect);
        }
        pending
    }

    /// Whether something here is followed after the command.
    fn follows(&self) -> bool {
        self.power.get().is_some() || self.building.is_some()
    }

    /// After phase on the committed transaction's ops, then update every kept view, stage by
    /// stage, and merge their outcomes.
    pub fn finish(&mut self, after: &Document, tx_ops: &[Op], pending: Pending) -> Changes {
        let Pending { mut references, mut connectors, mut pages, mut frame, after: noted, plc, mut tree, mut devices, mut props, mut given } =
            pending;
        let effects = Effects::of(tx_ops);
        let cx = NoteCx { doc: after, phase: Phase::After, effects: &effects };
        note_view::<_, Inputs<'_>>(&self.references, &cx, &mut references);
        note_view::<_, Inputs<'_>>(&self.connectors, &cx, &mut connectors);
        note_view::<_, Inputs<'_>>(&self.pages, &cx, &mut pages);
        note_view::<_, Inputs<'_>>(&self.frame, &cx, &mut frame);
        let plc = plc || crate::plc::kept::touched(after, &effects);
        if let Some(mut noted) = noted {
            noted.note(after, &effects, Phase::After, plc);
            if let Some(building) = &mut self.building {
                building.extend(noted.clone());
            }
            self.after.extend(noted);
            self.behind = true;
        }
        self.reports.stale();
        self.pages_stale = true;
        if plc {
            self.plc.stale();
        }
        note_view::<_, Inputs<'_>>(&self.tree, &cx, &mut tree);
        note_view::<_, Inputs<'_>>(&self.devices, &cx, &mut devices);
        note_view::<_, Inputs<'_>>(&self.props, &cx, &mut props);
        let inputs = Inputs { engine: &self.inputs, frame_page: self.frame.shown().map(|(p, _)| p) };
        let mut changes = Changes::default();
        // Stage 1: the indexes.
        let (mut references, connectors) = (self.references.update(after, references, &inputs), self.connectors.update(after, connectors, &inputs));
        if self.follows() {
            references.pages.union(connectors.pages.clone());
            for noted in std::iter::once(&mut self.after).chain(&mut self.building) {
                noted.checks.note_references(&references.pages);
            }
        }
        merge(&mut changes, references);
        merge(&mut changes, connectors);
        // Stage 2: pages.
        merge(&mut changes, self.pages.update(after, pages, &inputs));
        changes.named = self.pages.take_named();
        merge(&mut changes, self.frame.update(after, frame, &inputs));
        // Stage 3: the feeds, merged in field order.
        merge(&mut changes, self.tree.update(after, tree, &inputs));
        merge(&mut changes, self.devices.update(after, devices, &inputs));
        changes.devices = self.devices.take();
        merge(&mut changes, self.props.update(after, props, &inputs));
        changes.props = self.props.take();
        // Another drawing language: every word ECAD writes on a page is another.
        if crate::language::touched(&effects) {
            self.rebuild(after);
            changes.pages.union(PageSet::All);
            changes.frame_stale = true;
            changes.list = true;
        }
        // The wire of a potential reaches the wires past its contacts too, on any page.
        for effect in &effects {
            given.note(after, effect);
        }
        let read = self.given.read();
        let rewired = self.given.update(after, &given);
        self.work.fed += self.given.read() - read;
        if self.follows() && !rewired.wires.is_empty() {
            for noted in std::iter::once(&mut self.after).chain(&mut self.building) {
                noted.checks.note_rewired(after, &rewired);
                noted.rating.rewired.extend(&rewired.wires);
            }
        }
        changes.pages.union(PageSet::Only(rewired.pages));
        if ecad_model::document::ledger::verify_mode() {
            changes.problems.extend(self.verify(after));
        }
        changes
    }

    /// Verify mode: every kept view against a fresh build; one line per disagreement (the view
    /// is rebuilt).
    pub fn verify(&mut self, doc: &Document) -> Vec<String> {
        self.catch_up(doc);
        let power = self.power.get().and_then(|v| v.verify(doc));
        if let Some(tree) = self.power.get_mut().filter(|_| power.is_some()) {
            tree.build_again(doc);
            if let Some(results) = self.rating.get_mut() {
                results.update(doc, &Touch::default(), tree);
            }
        }
        let given = (!self.given.as_built(doc)).then(|| "the potentials the wires take from, as kept, are not the document's".to_string());
        if given.is_some() {
            self.given = Given::build(doc);
        }
        self.references.check(doc).into_iter().chain(self.connectors.check(doc)).chain(power).chain(given).collect()
    }

    /// Open, reload, branch switch: rebuild every kept view from `doc`.
    pub fn rebuild(&mut self, doc: &Document) {
        self.epoch += 1;
        self.references = ReferencesView::build(doc);
        self.connectors = ConnectorsView::build(doc);
        self.given = Given::build(doc);
        self.reports = Whole::default();
        self.plc = Whole::default();
        self.after = After::default();
        self.behind = false;
        self.building = None;
        self.pages_stale = true;
        self.rating.reset();
        self.power.reset();
        if let Some(mark) = self.checks.get_mut().and_then(|v| v.model_mut().take_mark()) {
            self.checks_mark = Some(mark);
        }
        self.checks.reset();
        self.frame.forget();
    }

    /// The views of another document state (an issued or finalised revision), worked out with the
    /// same engine inputs.
    pub fn detached(&self) -> Detached {
        Detached::new(self.inputs.clone())
    }

    /// The report models of another state `doc`, worked out from scratch, when it has a page drawn
    /// from them ([`crate::pages::generated::has_bom_page`]); `None` otherwise. For drawing a state the
    /// project does not keep (debugger, verification, a revision, tests): the project passes its
    /// kept models instead.
    pub fn report_models(&self, doc: &Document) -> Option<ReportModels> {
        crate::pages::generated::has_bom_page(doc).then(|| ReportModels::build_with(doc, &*self.inputs.look))
    }
}

/// Add one view's outcome to `changes`.
fn merge(changes: &mut Changes, outcome: Outcome) {
    let Outcome { pages, frame_stale, list, echo, problems } = outcome;
    changes.pages.union(pages);
    changes.frame_stale |= frame_stale;
    changes.list |= list;
    changes.echo.extend(echo);
    changes.problems.extend(problems);
}

/// Note every effect of `cx.effects` for `view`, dropping a property write outside the view's
/// areas. A view that is not kept notes nothing.
pub fn note_view<V, Cx>(view: &V, cx: &NoteCx<'_>, scope: &mut V::Scope)
where
    V: DerivedView<Cx>,
    Cx: ?Sized,
{
    if !view.kept() {
        return;
    }
    for effect in cx.effects {
        if let Effect::Prop { key, .. } = effect
            && !V::AREAS.contains(key.area)
        {
            continue;
        }
        view.note(cx, effect, scope);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{Sender, channel};
    use std::thread::{ThreadId, current};

    use super::Whole;

    /// A model that says which it is and on which thread it is freed.
    struct Model(u32, Sender<(u32, ThreadId)>);

    impl Drop for Model {
        fn drop(&mut self) {
            let _ = self.1.send((self.0, current().id()));
        }
    }

    /// An edit works no model out and frees none itself, however large; the last one stays for what goes by it.
    #[test]
    fn an_edit_neither_builds_nor_frees_a_model() {
        let (tx, freed) = channel();
        let mut kept = Whole::default();
        for edit in 1..=3 {
            kept.read(|| Model(edit, tx.clone()));
            assert_eq!(kept.read(|| Model(0, tx.clone())).0, edit, "it is up to date, so none is built");
            kept.stale();
            // Another edit with nothing read between.
            kept.stale();
            assert_eq!(kept.last().map(|m| m.0), Some(edit), "the last one read is still there");
            if edit > 1 {
                let (which, on) = freed.recv().unwrap();
                assert_eq!(which, edit - 1);
                assert_ne!(on, current().id(), "the edit's own thread freed it");
            }
            assert!(freed.try_recv().is_err(), "nothing else is freed");
        }
    }
}
