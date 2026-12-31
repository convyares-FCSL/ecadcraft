//! A circuit tried in the open project: a [`Trial`], and its [`Picture`] of a page.
//!
//! # Semantics
//! - A trial belongs to what the session shows ([`crate::project::Project`]'s display): it is never in the ledger or the file, takes no
//!   undo step and never prints. It begins as the project is drawn at that moment.
//! - **The project does not change while it runs.** Every edit, undo and redo, of the person or an agent, is refused with [`REFUSAL`]
//!   but one that only says which variables of a PLC the channels are, as that is no part of the circuit. They are refused
//!   where a past state shown read-only refuses it too ([`Project::view_refusal`]).
//! - Closing the project, opening a revision or a point of the history, a merge and another branch end it.
//! - **A test** ([`tests`]) drives the trial while it runs: the circuit shown is the test's, and what a person does is refused
//!   ([`NotDone::TestRuns`]). When it is over the circuit stands as the test left it.
//! - Whoever shows it hands it the time that went by ([`Trial::advance`]). It looks at the clock only so as not to take longer over that than
//!   its slice of a frame, as [`batch`] does: what is not done by then is dropped, so that a circuit with much to work out goes slower than
//!   real time and never falls behind. It says so then ([`Trial::lags`]). Of a test no step is lost by it: its steps go by the time of the circuit.
//! - A page is read once, and what moves on it again when it moved: the lines when the volts and amps were worked out again, the symbols
//!   when time passed. While nothing changed the same [`Picture`] comes back.
//!
//! - A trial can be set up with what the drawing does not say ([`Setup`]): the supply that comes in, what a device is, how devices stand at
//!   the start, other figures, sensors that follow a device. What of it a project keeps is in [`in_project`].
//! - What the things of a [`graph`] do is recorded at every step, and so is what goes wrong ([`wrongs`]).
//! - A trial can be joined to a [`plc`], whose program then works the outputs of its cards.
//! - The same is asked of the circuit [`drawn`] while nothing runs: what is where on a page, its name, and how it is kept.
//!
//! What a line, a symbol or a click means is `ecad-simulation`'s
//! ([`ecad_simulation::page`]). Excluded: how it looks, and commands to work it.

pub mod batch;
pub mod beside;
pub mod drawn;
pub mod given;
pub mod graph;
pub mod in_project;
mod lag;
pub mod plc;
pub mod report;
pub mod results;
pub mod tests;
pub mod things;
pub mod wrongs;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ecad_canvas::doc::{Drawing, entity_bounds};
use ecad_model::{PageId, Pt, WireId};
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::names::Named;
use ecad_simulation::page::{self, Box2, Conductors, Index, Laid, Offer, Symbol};
use ecad_simulation::read::{Assumed, Read, read_given, wrong_kinds};
use ecad_simulation::record::Record;
use ecad_simulation::run::{Act, Begins, Fault, Refused, Run, Source};
use ecad_simulation::script::{Outcome, Refusal, Wrong};
use ecad_simulation::setup::Setup;
use ecad_simulation::setup::kinds::GivenKind;
use ecad_simulation::signals::Span;
use serde::{Deserialize, Serialize};

use beside::Beside;
use graph::GraphRow;

use crate::ProjectError;
use crate::pointer::kind::classify;
use crate::pointer::pick::{in_range, pt, v2};
use crate::project::Project;

/// Said to every change of the project while a trial runs.
pub const REFUSAL: &str = "The drawing can't be changed while the simulation runs.";
pub const PAST: &str = "An earlier state of the project is shown. Go back to the current one to simulate it.";

/// Why something was not done to a trial.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotDone {
    #[error("A test is running. Stop it to work the circuit by hand.")]
    TestRuns,
    /// Its program works this output of a card.
    #[error("The PLC works this output. Disconnect it to work the output by hand.")]
    PlcWorks,
    #[error(transparent)]
    Refused(#[from] Refused),
}

/// Why a trial did not begin.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum NotBegun {
    /// An earlier state of the project is shown.
    #[error("{}", PAST)]
    Past,
    #[error(transparent)]
    Refused(#[from] Refusal),
}

/// The most milliseconds of the circuit that pass in one call, so that a slow frame never holds the window up. A frame at the highest
/// speed is within it.
pub const MOST_MS: u32 = 500;
/// The real time that one call may take for it.
const SLICE: Duration = Duration::from_millis(10);
/// The milliseconds of a single step when nothing else is said: what a contactor takes to pull in.
pub const STEP_MS: u32 = 20;
/// The shortest and the longest step.
pub const STEPS_MS: std::ops::RangeInclusive<u32> = 1..=MOST_MS;
/// The steps, in milliseconds, that the circuit on the screen can be worked out in. The first is what every test and every agent has.
pub const CALCULATED_IN_MS: [u32; 4] = [batch::STEP_MS, 10, 20, 50];
/// How slow and how fast it can go, as times real time.
pub const SPEEDS: std::ops::RangeInclusive<f64> = 0.01..=10.0;

/// What is shown of a trial over the page. The [`Picture`] has all of it whatever is chosen here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Shows {
    /// The way the current goes, moving along the lines.
    pub flow: bool,
    /// The colour of each potential on what is live.
    pub potentials: bool,
    /// Volts and amps on the lines.
    pub figures: bool,
}

impl Default for Shows {
    fn default() -> Shows {
        Shows { flow: true, potentials: true, figures: true }
    }
}

/// A page as the trial shows it now, in millimetres of the page.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Picture {
    /// The lines, the marks of cut wires and the figures: the same `Arc` as before while they did not change.
    pub conductors: Arc<Conductors>,
    pub symbols: Vec<Symbol>,
}

/// What a circuit that nobody tries has on a page.
pub struct DrawnPage {
    page: PageId,
    laid: Laid,
    /// Its symbols and its lines at rest.
    pub picture: Arc<Picture>,
}

/// A page that was asked for.
struct Kept {
    laid: Laid,
    /// Whether the page was drawn when it was read, so that the figures keep clear of its texts.
    was_drawn: bool,
    solved: u64,
    moved: u64,
    picture: Arc<Picture>,
}

/// A circuit being tried in the open project.
pub struct Trial {
    read: Read,
    index: Index,
    named: Named,
    /// The circuit as it stands while no test drives it: [`Trial::run`] is the one that is shown.
    run: Run,
    /// How it begins, also after a reset.
    begins: Begins,
    record: Record,
    /// The rows a person has on the graph.
    rows: Vec<GraphRow>,
    test: Option<Box<tests::Test>>,
    /// The PLC it is joined to.
    plc: Option<Box<plc::Link>>,
    /// The outputs that a PLC worked last and no person since.
    worked: BTreeSet<Thing>,
    /// What is kept beside the outcome of the last test.
    beside: Option<Beside>,
    /// What came of the test that runs, or that was the last thing done.
    outcome: Option<Arc<Outcome>>,
    /// Time passes. A paused one still takes what a person does.
    pub is_running: bool,
    speed: f64,
    /// The milliseconds of a single step, within [`STEPS_MS`].
    pub step_ms: u32,
    /// The step the circuit is worked out in while no test runs, one of [`CALCULATED_IN_MS`].
    calculated_in_ms: u32,
    /// Time that went by and was too short for a millisecond of the circuit, or for a step that is a whole one.
    left_ms: f64,
    /// Whether it keeps up with its speed.
    lag: lag::Lag,
    pub shows: Shows,
    /// The parts and the analogue outputs a person made a fault in.
    failed: BTreeSet<Thing>,
    /// The faults of those.
    faults: Vec<(Thing, Fault)>,
    wrongs: wrongs::Wrongs,
    /// The supplies a person took away.
    lost: Vec<Source>,
    /// The page each wire was cut on.
    cut_on: BTreeMap<WireId, PageId>,
    /// Counts what can have moved something: time and acts.
    moved: u64,
    pages: BTreeMap<PageId, Kept>,
}

impl Trial {
    fn of(doc: &ecad_model::Document, setup: &Setup) -> Result<Trial, Refusal> {
        let read = read_given(doc, &Assumed { incoming: setup.supply }, &setup.kinds);
        let named = Named::of(doc, &read);
        let (begins, run) = setup.begun(&read.circuit, &named)?;
        let mut trial = Trial::standing(doc, read, named, begins, run);
        trial.note_wrongs();
        Ok(trial)
    }

    /// The circuit `read` of `doc` as it `begins`, with a `run` of it that has begun so.
    fn standing(doc: &ecad_model::Document, read: Read, named: Named, begins: Begins, run: Run) -> Trial {
        Trial {
            index: Index::of(doc, &read),
            named,
            run,
            begins,
            record: Record::new(),
            rows: Vec::new(),
            test: None,
            plc: None,
            worked: BTreeSet::new(),
            beside: None,
            outcome: None,
            read,
            is_running: true,
            speed: 1.0,
            step_ms: STEP_MS,
            calculated_in_ms: batch::STEP_MS,
            left_ms: 0.0,
            lag: lag::Lag::default(),
            shows: Shows::default(),
            failed: BTreeSet::new(),
            faults: Vec::new(),
            wrongs: Default::default(),
            lost: Vec::new(),
            cut_on: BTreeMap::new(),
            moved: 0,
            pages: BTreeMap::new(),
        }
    }

    /// The drawing as a circuit.
    pub fn read(&self) -> &Read {
        &self.read
    }

    /// The circuit as it stands: its states, notices and why something is off.
    pub fn run(&self) -> &Run {
        self.test.as_ref().map_or(&self.run, |t| t.run())
    }

    /// Everything as it began, at time 0. It goes on running or stays paused, at the same speed. A test ends.
    pub fn reset(&mut self) {
        self.test = None;
        self.outcome = None;
        // A test that ran may have begun otherwise.
        self.run = Run::new(self.read.circuit.clone(), self.begins.clone());
        self.begin_anew();
    }

    /// Forgets what was done to the circuit and what was shown of it.
    fn begin_anew(&mut self) {
        self.left_ms = 0.0;
        self.lag = lag::Lag::default();
        // Another run counts its solutions for itself.
        self.pages.values_mut().for_each(|kept| kept.solved = 0);
        self.failed.clear();
        self.faults.clear();
        self.lost.clear();
        self.cut_on.clear();
        self.record_anew();
        self.wrongs_anew();
        self.moved += 1;
    }

    /// Counts what can have moved something: while it stays, so does all that a trial shows.
    pub fn moved(&self) -> u64 {
        self.moved
    }

    /// How many times real time it was set to go. It goes otherwise while it matches a PLC ([`Trial::goes_at`]).
    pub fn speed(&self) -> f64 {
        self.speed
    }

    /// Sets the speed, within [`SPEEDS`]. One that is no number changes nothing.
    pub fn set_speed(&mut self, speed: f64) {
        if !speed.is_nan() {
            self.speed = speed.clamp(*SPEEDS.start(), *SPEEDS.end());
            self.lag = lag::Lag::default();
        }
    }

    /// The step the circuit is worked out in now: a test has the first of [`CALCULATED_IN_MS`] whatever was set.
    pub fn calculated_in(&self) -> u32 {
        if self.is_testing() { batch::STEP_MS } else { self.calculated_in_ms }
    }

    /// Has the circuit worked out in steps of `ms`, from the next one on. One that is none of [`CALCULATED_IN_MS`] is the first of them.
    pub fn calculate_in(&mut self, ms: u32) {
        self.calculated_in_ms = if CALCULATED_IN_MS.contains(&ms) { ms } else { batch::STEP_MS };
    }

    /// How many times real time it goes while that is less than it was set to, because the computer does not keep up. `None`: it does, or the
    /// circuit stands.
    pub fn lags(&self) -> Option<f64> {
        self.lag.goes()
    }

    /// Lets `real_ms` go by, at its speed and at most [`MOST_MS`] of the circuit; what is over is dropped, and so is what is not done after
    /// a slice of real time that a frame can spare. Whether any time passed for the circuit: a paused one stands still.
    pub fn advance(&mut self, real_ms: f64) -> bool {
        self.advance_within(real_ms, SLICE)
    }

    /// [`Trial::advance`] with another `slice` of real time. However short it is, a little of the time passes.
    ///
    /// The time of a test passes in whole steps of a few milliseconds, as in a [`batch::Batch`], and what is too short for one is kept for the
    /// next call: what comes of it hangs neither on how long the frames are nor on how much of each was done. A longer step than the usual
    /// ([`Trial::calculate_in`]) passes whole too: cut to the length of a frame it would be no lighter.
    pub fn advance_within(&mut self, real_ms: f64, slice: Duration) -> bool {
        let since = Instant::now();
        self.hear_plc();
        if !self.is_running {
            self.lag = lag::Lag::default();
        }
        if !self.is_running || !real_ms.is_finite() || real_ms <= 0.0 {
            return false;
        }
        self.take_from_plc();
        let asked = real_ms * self.goes_at();
        let due = (self.left_ms + asked).min(f64::from(MOST_MS));
        let mut dropped = self.left_ms + asked - due;
        let is_testing = self.is_testing();
        // From 0 to `MOST_MS`.
        let whole = due as u32;
        let most = self.calculated_in();
        let ms = if is_testing || most > batch::STEP_MS { whole - whole % most } else { whole };
        self.left_ms = due - f64::from(ms);
        let mut left = ms;
        while left > 0 {
            let step = left.min(most);
            self.pass(step);
            left -= step;
            // The circuit stands as a test left it until the next call.
            if self.is_testing() != is_testing {
                break;
            }
            if since.elapsed() >= slice {
                dropped += f64::from(left);
                break;
            }
        }
        if asked > 0.0 {
            self.lag.take(real_ms, asked, dropped);
        } else {
            // It stands with the PLC.
            self.lag = lag::Lag::default();
        }
        if ms > 0 {
            self.passed();
        }
        self.give_to_plc();
        ms > 0
    }

    /// Pauses it, and lets a single step pass.
    pub fn step(&mut self) {
        self.is_running = false;
        self.hear_plc();
        self.take_from_plc();
        self.pass(self.step_ms.clamp(*STEPS_MS.start(), *STEPS_MS.end()));
        self.passed();
        self.give_to_plc();
    }

    /// Lets `ms` of the circuit pass, all of it.
    fn pass(&mut self, ms: u32) {
        if self.test.is_some() {
            self.advance_test(ms);
        } else {
            let Trial { run, record, wrongs, calculated_in_ms, .. } = self;
            let is_recorded = !record.rows().is_empty();
            run.advance_by(ms, *calculated_in_ms, |now| {
                if is_recorded {
                    record.take(now);
                }
                wrongs.take(now);
            });
        }
    }

    /// Notes that time passed.
    fn passed(&mut self) {
        self.note_wrongs();
        self.moved += 1;
    }

    /// Does something to the circuit, also while it is paused.
    ///
    /// # Errors
    /// As [`Run::act`], while a test runs, and for an output that a PLC works.
    pub fn act(&mut self, act: Act) -> Result<(), NotDone> {
        self.act_on(act, None)
    }

    /// [`Trial::act`] by a person on `page`, where a wire then shows that it is cut.
    ///
    /// # Errors
    /// As [`Trial::act`].
    pub fn act_on(&mut self, act: Act, page: Option<PageId>) -> Result<(), NotDone> {
        if self.test.is_some() {
            return Err(NotDone::TestRuns);
        }
        if let Act::Output { device: part, channel, .. } | Act::Set { thing: Thing::Output(part, channel), .. } = act
            && self.is_worked_by_plc(Thing::Output(part, channel))
        {
            return Err(NotDone::PlcWorks);
        }
        self.done(act, page)?;
        if let Act::Output { device: part, channel, .. } | Act::Set { thing: Thing::Output(part, channel), .. } = act {
            self.worked.remove(&Thing::Output(part, channel));
        }
        self.outcome = None;
        Ok(())
    }

    /// Does `act` on the circuit that no test drives, and notes what it did.
    fn done(&mut self, act: Act, page: Option<PageId>) -> Result<(), Refused> {
        self.run.act(act)?;
        match act {
            Act::Cut(w) => {
                self.cut_on.extend(page.map(|page| (w, page)));
            }
            Act::MendWire(w) => {
                self.cut_on.remove(&w);
            }
            Act::Fail { thing, fault } => self.note_failed(thing, fault),
            // What is set by hand is whole again.
            Act::Mend(thing) | Act::Set { thing, .. } => self.note_mended(thing),
            Act::Press(_)
            | Act::LetGo(_)
            | Act::Switch { .. }
            | Act::Trip(_)
            | Act::Reset(_)
            | Act::Sense { .. }
            | Act::Turn { .. }
            | Act::Output { .. }
            | Act::Force { .. }
            | Act::ForceValue { .. } => {}
            Act::Lose(source) => {
                if !self.lost.contains(&source) {
                    self.lost.push(source);
                }
            }
            Act::GiveBack(source) => self.lost.retain(|s| *s != source),
        }
        self.note();
        self.note_wrongs();
        self.moved += 1;
        Ok(())
    }

    fn note_failed(&mut self, thing: Thing, fault: Fault) {
        self.failed.insert(thing);
        // Of a signal one takes the place of the other.
        let is_same = |made: Fault| made == fault || matches!((made, fault), (Fault::Under | Fault::Over, Fault::Under | Fault::Over));
        self.faults.retain(|(of, made)| *of != thing || !is_same(*made));
        self.faults.push((thing, fault));
    }

    fn note_mended(&mut self, thing: Thing) {
        self.failed.remove(&thing);
        self.faults.retain(|(of, _)| *of != thing);
    }

    /// What a person can do to `thing` now, with what a plain click does first ([`Offer::on_click`]).
    pub fn offers(&self, thing: Thing) -> Vec<Offer> {
        page::offers(self.run(), thing, &self.failed)
    }

    /// The values `thing` can be set or forced to. `None`: it takes none.
    pub fn takes(&self, thing: Thing) -> Option<Span> {
        self.run().circuit().takes(thing)
    }
}

impl Project {
    /// Begins to try the circuit as it is drawn, in place of a trial there is.
    ///
    /// # Errors
    /// An earlier state of the project is shown.
    pub fn start_trial(&mut self) -> Result<&mut Trial, ProjectError> {
        self.start_trial_with(&Setup::default()).map_err(|why| ProjectError::refused(why.to_string()))
    }

    /// [`Project::start_trial`] set up as `setup` says.
    ///
    /// # Errors
    /// [`NotBegun`]: an earlier state of the project is shown, or the setup names or does something that the circuit does not have or take. A
    /// kind with something wrong ([`Project::wrong_kinds`]) is left out.
    pub fn start_trial_with(&mut self, setup: &Setup) -> Result<&mut Trial, NotBegun> {
        if self.display.revision_view.is_some() {
            return Err(NotBegun::Past);
        }
        let trial = Trial::of(self.ledger.document(), setup)?;
        Ok(self.display.trial.insert(Box::new(trial)))
    }

    /// All that is wrong with `kinds` for this drawing, each with the place of its kind among them.
    pub fn wrong_kinds(&self, kinds: &[GivenKind]) -> Vec<(usize, Wrong)> {
        wrong_kinds(self.ledger.document(), kinds)
    }

    /// Ends the trial. Nothing of it stays.
    pub fn stop_trial(&mut self) {
        self.display.trial = None;
    }

    pub fn trial(&self) -> Option<&Trial> {
        self.display.trial.as_deref()
    }

    pub fn trial_mut(&mut self) -> Option<&mut Trial> {
        self.display.trial.as_deref_mut()
    }

    /// What the trial shows on `page` now. `None`: none runs, or the project has no such page.
    pub fn trial_picture(&mut self, page: PageId) -> Option<Arc<Picture>> {
        self.kept(page).map(|(_, kept)| kept.picture.clone())
    }

    /// The part, the PLC channel, the wire or the mains a click at `at` on `page` means, with the pick box `tolerance` round it: what
    /// the page's own pick takes there, else the symbol the point is inside. Inside a symbol it is that one, also where the text of another
    /// prints over it. `None`: nothing of the circuit.
    pub fn trial_thing_at(&mut self, page: PageId, at: Pt, tolerance: f64) -> Option<Thing> {
        let cursor = v2(at);
        if !in_range(cursor) || !(tolerance.is_finite() && tolerance > 0.0) {
            return None;
        }
        self.kept(page)?;
        let trial = self.trial()?;
        self.means(trial, &trial.pages.get(&page)?.laid, page, at, tolerance)
    }

    /// What of the circuit `of`, laid out on `page` as `laid` has it, a click at `at` means.
    fn means(&self, of: &Trial, laid: &Laid, page: PageId, at: Pt, tolerance: f64) -> Option<Thing> {
        let cursor = v2(at);
        let view = self.pages.get(&page).filter(|v| !v.unavailable);
        let target = view.and_then(|v| Some((v.uid?, v.last.as_ref()?))).map(|(uid, drawing)| {
            let picked = ecad_canvas::pick::pick(drawing, cursor, tolerance);
            classify(self, uid, cursor, tolerance, picked, &[], false)
        });
        let inside = || laid.part_at(at);
        let Some(target) = target else { return inside() };
        if let Some(route) = target.route {
            return laid.wire_at(of.run(), route, at, target.conductor).map(Thing::Wire);
        }
        if let Some(wire) = target.conductor {
            return of.run().wire(wire).map(|_| Thing::Wire(wire));
        }
        if let Some(device) = target.component {
            let drawn = target.representation.and_then(|rep| laid.meant_at(rep, at)).or_else(inside);
            // A reference to it, or a text of it, where it has no symbol.
            return drawn.or_else(|| of.read.devices_of(device).first().map(|i| Thing::Part(Part(*i))));
        }
        if let Some(arrow) = target.arrow {
            return of.index.mains_of_arrow(self.ledger.document(), &of.read, arrow);
        }
        inside()
    }

    /// What the circuit `of`, that nobody tries, has on `page`. `None`: the project has no such page.
    pub fn drawn_page(&self, of: &drawn::Drawn, page: PageId) -> Option<DrawnPage> {
        let (doc, of) = (self.ledger.document(), of.rest());
        doc.pages().contains_key(&page).then(|| {
            let laid = Laid::of(doc, &of.read, &of.index, page, &[]);
            let conductors = Arc::new(laid.conductors(&of.index, of.run(), &BTreeMap::new()));
            DrawnPage { picture: Arc::new(Picture { conductors, symbols: laid.symbols(of.run()) }), laid, page }
        })
    }

    /// [`Project::trial_thing_at`], of the circuit `of` that nobody tries.
    pub fn drawn_thing_at(&self, of: &drawn::Drawn, on: &DrawnPage, at: Pt, tolerance: f64) -> Option<Thing> {
        if !in_range(v2(at)) || !(tolerance.is_finite() && tolerance > 0.0) {
            return None;
        }
        self.means(of.rest(), &on.laid, on.page, at, tolerance)
    }

    /// The trial with `page` as it stands now.
    fn kept(&mut self, page: PageId) -> Option<(&Trial, &Kept)> {
        let doc = self.ledger.document();
        let trial = self.display.trial.as_deref_mut()?;
        if !doc.pages().contains_key(&page) {
            return None;
        }
        let drawing = self.pages.get(&page).and_then(|v| v.last.as_deref());
        let was = trial.pages.remove(&page).filter(|k| k.was_drawn || drawing.is_none());
        let is_new = was.is_none();
        let mut kept = was.unwrap_or_else(|| Kept {
            laid: Laid::of(doc, &trial.read, &trial.index, page, &drawing.map(texts).unwrap_or_default()),
            was_drawn: drawing.is_some(),
            solved: 0,
            moved: 0,
            picture: Arc::default(),
        });
        if is_new || kept.moved != trial.moved {
            let mut conductors = kept.picture.conductors.clone();
            if is_new || kept.solved != trial.run().solved() {
                let now = kept.laid.conductors(&trial.index, trial.run(), &trial.cut_on);
                if *conductors != now {
                    conductors = Arc::new(now);
                }
            }
            let now = Picture { conductors, symbols: kept.laid.symbols(trial.run()) };
            if *kept.picture != now {
                kept.picture = Arc::new(now);
            }
            (kept.solved, kept.moved) = (trial.run().solved(), trial.moved);
        }
        trial.pages.insert(page, kept);
        let trial = self.display.trial.as_deref()?;
        Some((trial, trial.pages.get(&page)?))
    }
}

/// The boxes of the texts a page shows.
fn texts(drawing: &Drawing) -> Vec<Box2> {
    let of = drawing.model.iter().filter(|e| e.kind.text().is_some()).map(|e| entity_bounds(drawing, e, 0));
    of.filter(|b| !b.is_empty()).map(|b| Box2 { lo: pt(b.min), hi: pt(b.max) }).collect()
}
