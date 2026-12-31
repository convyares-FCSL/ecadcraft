//! `simulate`: a drawn circuit tried, by a test or for some time, and what came of it.
//!
//! # Semantics
//! - It only reads. What is assumed, pressed, cut or broken for a trial is never stored in the project.
//! - Without a test the circuit runs as its setup has it, breakers on and nothing pressed when that says nothing, and each device is told. With one its steps are told
//!   instead. What nothing feeds, what is not known and what went wrong are told either way.
//! - The same project and parameters give the same answer, so a long one is read page by page with `after`.
//!
//! Excluded: the format of a test ([`super::script`]).

use std::collections::BTreeSet;

use ecad_model::Document;
use ecad_model::registry::data::Registry;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::model::{Device, Kind, Moves, Names, Part, Thing, Unknown};
use super::names::{Named, device_names};
use super::read::{Behind, Is, Read, Supposed, TakenFor};
use super::run::{Open, Run, State};
use super::script::{Drawing, Given, Measure, Refusal, Script, SetOutcome, Step, StepResult, Told, looks};
use super::setup::kinds::{self, FunctionKind, Of};
use super::setup::{GivenSetup, Setup};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};

/// Most rows of one list in an answer.
const PAGE: usize = 200;
/// How long a circuit runs with no test, in milliseconds, when nothing is said.
const RUN_MS: u32 = 1_000;
/// The longest it may.
const LONGEST_MS: u32 = 60_000;
/// Most notices told of one of several tests.
const NOTICES: usize = 20;
/// Most devices told that are dead behind one.
const DEAD: usize = 20;
/// Most breakers named that are off.
const OFF: usize = 2;
/// How many of the kinds a device can be are told.
const LIKELIEST: usize = 5;

/// Tries the project's circuit without building it: what pulls in, turns and lights, what is dead, and what goes wrong. It changes
/// nothing. With `test` it runs a test and answers each step, and whether it passed. With no test the circuit runs for `run_ms` with nothing
/// pressed, and each device is answered with its state, volts and amps. It begins in the default state, as drawn: breakers and disconnects are on. `"breakers":
/// "off"` in `setup` begins with all of them off, and `all_off` says so when that is why everything is dead. Either way it answers what
/// nothing feeds (`unfed`), which lines could be fed in more than one way (`supposed`), which may have no way back (`doubts`), what the drawing does not say and what follows from
/// that (`unknown`), and what went wrong (`notices`: a breaker that trips, a short circuit, a voltage too low, a phase missing). A good
/// order: run it with no test, give a `supply` in `setup` when `unfed` names lines, read `supposed`, `doubts`, `unknown` and `behind`, then write a test with the names it answers. What nothing says the
/// function of lets nothing through: `behind` has what is dead because of it, and `kinds` a proposal for each such symbol. Show it to your
/// person, complete it, and give it back in `kinds` of `setup`.
///
/// A test is a list of steps. Do something: `{"do": "press", "what": "-S1"}`, with `on`, `off`, `press`, `let_go`, `trip`, `reset`,
/// `cut`, `mend`, `lose`, `give_back`, `turn` (`"to": 2`), `fail` (`"fault": "welded"`, `stuck`, `jammed`, `burnt_out`, `under`, `over`) or `force`
/// (`"to": 1`, 0 or null). A sensor with a signal and an analogue output have a value: `{"do": "set", "what": "-A2:AO0", "to": 5}`, or
/// `ramp` with `"over_ms": 3000`; `force` takes one on an analogue input. Wait: `{"wait_ms": 500}`. Check:
/// `{"check": "-K1", "is": "on", "within_ms": 200}`, with `on`, `off`, `tripped`, `broken`, `jammed`, `forward`, `backward`, `under_range`, `over_range` or
/// `no_notice`; or `{"check": "-M1", "above": 3.5, "of": "amps"}`, with `above` or `below` and `amps`, `volts` or `speed`, and with no `of`
/// the value of the thing. `within_ms` is how long it has to come true, `for_ms` how long it is to stay true. A contactor takes 20 ms and a
/// motor 1 s, so a check after a press needs `within_ms`.
///
/// Things are named as on the drawing: a device `-K1`, a part of one `-X1:4`, a channel of a PLC `%I0.0` or `-A1:DI0`, a wire by its two
/// ends `-Q1:2 to -K1:1` or its number, a mains by its first line `L1`. Beside a name a test that was saved by the program has an `id`, which comes
/// before the name: leave it out in one you write. The program of a PLC does not run: a test sets its outputs.
///
/// `setup` says how the circuit begins: the supply that comes in, whether all breakers are off, how single devices stand, figures as the time a motor runs up, and sensors
/// that follow a device: `{"sensor": "-B2", "follows": "-M1", "after_ms": 2000, "then": "on"}` is a flow switch that goes on 2 s after
/// the pump runs. A test can have a `setup` too; where both say the same thing the one beside the test is heard. Several tests in one:
/// `{"format": "ecad-tests/1", "setup": {…}, "tests": [{"test": "a name", "steps": […]}, …]}`. Each begins anew, all are run, and
/// `tests` answers each.
///
/// Example, a pump that starts, holds itself and stops: `{"setup": {"supply": "400/230 V 3~ 50 Hz"}, "test": {"format": "ecad-test/1", "test":
/// "The pump starts, holds and stops", "steps": [{"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 200},
/// {"do": "let_go", "what": "-S02"}, {"check": "-M01", "above": 99, "of": "speed", "within_ms": 2000}, {"do": "press", "what":
/// "-S01"}, {"check": "-K01", "is": "off", "within_ms": 200}, {"do": "let_go", "what": "-S01"}, {"check": "-M01", "is": "off",
/// "within_ms": 2000, "for_ms": 500}]}}`
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SimulateParams {
    /// The test to run, or several. Its schema lists every step. All that is wrong with it (a name nothing has, a step that does not
    /// fit its thing) is refused at once, before anything runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<Given>,
    /// How the circuit begins, for this trial only: the supply that comes in, how devices stand, the figures that differ, and the
    /// sensors that follow a device. Left out: as drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<GivenSetup>,
    /// How long the circuit runs with no test, in milliseconds of its own time (default 1000, at most 60000). A test has its own
    /// times, so not with `test`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(max = 60_000))]
    pub run_ms: Option<u32>,
    /// Skip this many rows of each list (from the last answer's `next`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<usize>,
}

/// What `simulate` found. Each list has at most 200 rows, from `after` on.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
pub struct SimulateReply {
    /// Every breaker and disconnect is off at the end, so nothing behind them is live: which, and how to switch them on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub all_off: Option<String>,
    /// What came of the test, when there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<TestOutcome>,
    /// What came of several tests, when there were.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tests: Option<TestsOutcome>,
    /// Each device at the end, by name; empty with a test.
    pub devices: Vec<DeviceRow>,
    /// The line potentials that are drawn and that nothing feeds. All that is on them is dead: say what comes in with `supply` in
    /// `setup`, or in the potentials table.
    pub unfed: Vec<String>,
    /// The lines that the drawing lets be fed in more than one way, with what each was taken for. Ask the person when it matters: a wrong
    /// one makes something live that is dead, or dead that is live.
    pub supposed: Vec<SupposedRow>,
    /// The lines whose current may not come back as it seems: which 0 V belongs to which supply is not said, or a line meets earth and
    /// nothing leads back to its supply from there, so nothing trips.
    pub doubts: Vec<DoubtRow>,
    /// What the drawing does not say, by the device it is about.
    pub unknown: Vec<UnknownRow>,
    /// The devices that nothing says what they do, each with what is dead only because of it, from the supply on.
    pub behind: Vec<BehindRow>,
    /// One example of each symbol whose devices nothing says what they do, with a kind to look over, change and give back in `kinds` of
    /// `setup`. It is a proposal from the labels of the points: ask the person before you use it.
    pub kinds: Vec<KindRow>,
    /// What went wrong, in the order it came up, also what was over by the end. With a test, without what its checks asked for; of
    /// several tests each has its own.
    pub notices: Vec<Told>,
    /// How long the circuit ran, in milliseconds of its own time, over all tests.
    pub took_ms: u64,
    /// How many rows each list has in all.
    pub total: Totals,
    /// Pass as `after` for the next rows; left out when every list is at its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next: Option<usize>,
}
impl Reply for SimulateReply {}

/// What came of a test.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TestOutcome {
    /// Its name.
    pub test: String,
    /// Every step was done and every check was true.
    pub passed: bool,
    /// The step that failed: the test stopped there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<StepResult>,
    /// The steps in order, of a repeated test once for each time.
    pub steps: Vec<StepRow>,
}

/// What came of a step, with the number of a position beside its name.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct StepRow {
    #[serde(flatten)]
    pub came: StepResult,
    /// The position it turns a selector to, as `to` of that step has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
}

/// What came of several tests.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TestsOutcome {
    /// How many passed.
    pub passed: usize,
    pub failed: usize,
    /// Each test, in order.
    pub tests: Vec<TestRow>,
}

/// What came of one of several tests. Run it alone for all its steps.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TestRow {
    /// Its name.
    pub test: String,
    pub passed: bool,
    /// The step that failed: the test stopped there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<StepResult>,
    /// How many steps it has, of a repeated test over all repeats.
    pub steps: usize,
    /// In milliseconds of the circuit's own time.
    pub took_ms: u64,
    /// What went wrong without a check asking for it, the first 20.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notices: Vec<Told>,
}

/// How a device stands.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceRow {
    /// Its name, as a test takes it.
    pub device: String,
    /// In words: `on`, `off`, `pulled in`, `lit`, `turning forward at 100 %`, `tripped`… A selector stands `at Hand`, as the
    /// drawing calls its position, or `in position 2`.
    pub state: String,
    /// The position a selector stands in, counted from 0 as a step that turns it counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    /// The volts it has between its points, or a supply gives; left out for what only passes a current on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volts: Option<f64>,
    /// The amps it draws, gives or carries; left out for what only joins its points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps: Option<f64>,
    /// Something it feeds does not say what it draws: `amps` is at least this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_least: bool,
    /// Why it has no supply, when that is a breaker or a disconnect that is off, the first on its way, or a device that nothing says what it
    /// does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// The value a sensor with a signal gives, or of each channel of a PLC slot.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ValueRow>,
}

/// A value, as it stands.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ValueRow {
    /// The sensor or the channel, as a test takes it.
    pub what: String,
    /// With its unit (`5.2 bar`), or `no value`. Of a digital channel `1` or `0`: whether an input reads 1 and an output gives it.
    pub value: String,
    /// The values it takes: `0..10 bar`, or `0 or 1`.
    pub takes: String,
}

/// What a line was taken for, where the drawing could mean something else as well.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SupposedRow {
    /// The potential.
    pub line: String,
    /// `led_to`: it has what comes through a contact, and nothing else. `its_own`: it is a supply of its own. `behind_itself`: its name is
    /// drawn again behind a contact that it feeds itself. `fed_here`: it comes in at one side of a breaker or a switch, and could at the
    /// other. `past_it`: its name is drawn at both sides of one and leads past it.
    pub taken: TakenFor,
    /// The device whose contact leads to it, or could; the breaker or the switch it is at both sides of.
    pub by: String,
    /// Why that is not certain, and how to say it: with `fed_by` of the potential in `wiresettings`.
    pub what: String,
}

/// What the drawing leaves open of the way back to a supply; a name that stands behind two breakers; lines of one phase each with something
/// between them.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DoubtRow {
    /// The potential, or the point of a line that has none.
    pub line: String,
    /// What is open, what follows from it, and how to settle it.
    pub what: String,
}

/// What is not known of a device.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnknownRow {
    pub device: String,
    /// What is not known, what follows from it, and where to say it: a sentence or two for each.
    pub what: Vec<String>,
}

/// What is dead because of a device that nothing says what it does.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct BehindRow {
    /// Nothing says what this one does.
    pub device: String,
    /// So these, which it stands before, have no supply or no way back: the first 20.
    pub dead: Vec<String>,
    /// How many there are beyond those.
    #[serde(default, skip_serializing_if = "is_none")]
    pub more: usize,
}

fn is_none(more: &usize) -> bool {
    *more == 0
}

/// A symbol that nothing says anything of, and what its devices can be.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct KindRow {
    /// Its name, as `symbol` of a kind takes it. Left out: a device to be told by itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    /// One device that is drawn with it, and how many there are.
    pub device: String,
    pub devices: usize,
    /// The labels of its points.
    pub points: Vec<String>,
    /// What it can be, the likeliest first.
    pub can_be: Vec<FunctionKind>,
    /// The likeliest one as far as the labels say it. What they do not say is not in it: add that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<serde_json::Value>,
}

/// How many rows each list has.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    /// Of the test.
    pub steps: usize,
    pub tests: usize,
    pub devices: usize,
    pub unfed: usize,
    pub supposed: usize,
    pub doubts: usize,
    pub unknown: usize,
    pub behind: usize,
    pub kinds: usize,
    pub notices: usize,
}

/// `simulate`: try the circuit.
pub enum Simulate {}
impl Request for Simulate {
    const ID: &'static str = "simulate";
    type Params = SimulateParams;
    type Reply = SimulateReply;
}

impl Generic for Simulate {
    const TITLE: &'static str = "Simulate the circuit";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn check(p: &SimulateParams, _: &Registry) -> Result<(), CmdError> {
        match p.run_ms {
            Some(_) if p.test.is_some() => Err(CmdError::input("`run_ms` is for a run with no test: a test says itself how long it waits.")),
            Some(ms) if ms > LONGEST_MS => Err(CmdError::input(format!("`run_ms` is at most {LONGEST_MS}."))),
            Some(_) | None => Ok(()),
        }
    }

    fn run(p: SimulateParams, cx: &mut Cx<'_>) -> Result<Outcome<SimulateReply>, CmdError> {
        let setup = p.setup.unwrap_or_default();
        let after = p.after.unwrap_or(0);
        let mut on = Drawing::new(cx.doc, setup.supply().ok().flatten());
        let mut reply = match &p.test {
            Some(test) if test.is_set() => {
                let mut set = test.begin_set(&mut on, &setup)?;
                let mut off = None;
                while let Some(mut runner) = set.begin_next(&mut on)? {
                    let came = runner.run_to_end();
                    off = off.or_else(|| all_off(runner.run(), on.names()));
                    set.done(came);
                }
                let came = set.outcome();
                on.assume(came.setup.supply, &came.setup.kinds);
                SimulateReply { all_off: off, ..of_several(came) }
            }
            Some(test) => {
                let mut runner = test.begin(&mut on, &setup)?;
                let came = runner.run_to_end();
                let all_off = all_off(runner.run(), on.names());
                let failed = came.steps.iter().find(|s| s.ok == Some(false)).cloned();
                let steps: Vec<StepRow> =
                    came.steps.into_iter().enumerate().map(|(i, came)| StepRow { came, position: runner.turned_to(i) }).collect();
                let total = Totals { steps: steps.len(), ..Totals::default() };
                let outcome = TestOutcome { test: came.test, passed: came.passed, failed, steps };
                SimulateReply { all_off, outcome: Some(outcome), notices: came.notices, took_ms: came.took_ms, total, ..SimulateReply::default() }
            }
            None => {
                let wait = Given::of(&wait(p.run_ms.unwrap_or(RUN_MS))).map_err(|e| CmdError::input(e.to_string()))?;
                let mut runner = wait.begin(&mut on, &setup)?;
                let came = runner.run_to_end();
                let devices = devices(runner.run(), on.names());
                let all_off = all_off(runner.run(), on.names());
                SimulateReply { all_off, devices, notices: came.notices, took_ms: came.took_ms, ..SimulateReply::default() }
            }
        };
        (reply.unfed, reply.unknown) = (unfed(cx.doc, on.read()), unknown(on.read(), on.names()));
        (reply.supposed, reply.doubts) = (supposed(cx.doc, on.read()), doubts(cx.doc, on.read()));
        (reply.behind, reply.kinds) = (behind(on.read(), on.names()), kinds_asked(cx.doc, on.read(), on.names()));
        Ok(Outcome::answer(reply.page(after)))
    }
}

/// The answer of several tests.
fn of_several(came: SetOutcome) -> SimulateReply {
    let took_ms = came.tests.iter().map(|t| t.took_ms).sum();
    let row = |t: super::script::Outcome| TestRow {
        failed: t.steps.iter().find(|s| s.ok == Some(false)).cloned(),
        steps: t.steps.len(),
        test: t.test,
        passed: t.passed,
        took_ms: t.took_ms,
        notices: t.notices.into_iter().take(NOTICES).collect(),
    };
    let tests: Vec<TestRow> = came.tests.into_iter().map(row).collect();
    let total = Totals { tests: tests.len(), ..Totals::default() };
    let tests = TestsOutcome { passed: came.passed, failed: tests.len() - came.passed, tests };
    SimulateReply { tests: Some(tests), took_ms, total, ..SimulateReply::default() }
}

impl SimulateReply {
    /// The rows of each list from `after` on, with how many there are in all.
    fn page(mut self, after: usize) -> SimulateReply {
        let Totals { steps, tests, .. } = self.total;
        self.total = Totals {
            steps,
            tests,
            devices: self.devices.len(),
            unfed: self.unfed.len(),
            supposed: self.supposed.len(),
            doubts: self.doubts.len(),
            unknown: self.unknown.len(),
            behind: self.behind.len(),
            kinds: self.kinds.len(),
            notices: self.notices.len(),
        };
        let until = after.saturating_add(PAGE);
        let total = self.total;
        let Totals { devices, unfed, supposed, doubts, unknown, behind, kinds, notices, .. } = total;
        let longest = [steps, tests, devices, unfed, supposed, doubts, unknown, behind, kinds, notices].into_iter().max();
        self.next = longest.is_some_and(|longest| longest > until).then_some(until);
        if let Some(outcome) = &mut self.outcome {
            page(&mut outcome.steps, after);
        }
        if let Some(several) = &mut self.tests {
            page(&mut several.tests, after);
        }
        page(&mut self.devices, after);
        page(&mut self.unfed, after);
        page(&mut self.supposed, after);
        page(&mut self.doubts, after);
        page(&mut self.unknown, after);
        page(&mut self.behind, after);
        page(&mut self.kinds, after);
        page(&mut self.notices, after);
        self
    }
}

/// A run with no test is one that only waits.
fn wait(ms: u32) -> Script {
    Script { test: String::new(), notes: None, repeat: 1, setup: Setup::default(), steps: vec![Step::Wait { ms }.into()] }
}

fn page<T>(all: &mut Vec<T>, after: usize) {
    all.drain(..after.min(all.len()));
    all.truncate(PAGE);
}

/// The name of each part of the circuit, in the order a person reads them.
fn by_name(names: &Named, parts: usize) -> Vec<(String, Part)> {
    let mut all: Vec<(String, Part)> = (0..parts).map(|i| (names.name(Thing::Part(Part(i))), Part(i))).collect();
    all.sort_by_cached_key(|(name, part)| (ecad_electrical::locations::natural_key(name), *part));
    all
}

fn devices(run: &Run, names: &Named) -> Vec<DeviceRow> {
    let row = |(device, part): (String, Part)| {
        let figure = |of| looks::measured(run, Thing::Part(part), of);
        let amps = figure(Measure::Amps);
        let state = run.state(part)?;
        Some(DeviceRow {
            device,
            state: state.sentence_at(names.positions(part)).english(),
            position: if let State::At { position } = state { Some(position) } else { None },
            volts: figure(Measure::Volts).map(|(volts, _)| rounded(volts, 10.0)),
            amps: amps.map(|(amps, _)| rounded(amps, 1_000.0)),
            at_least: amps.is_some_and(|(_, complete)| !complete),
            why: why(run, names, part),
            values: values(run, names, part),
        })
    };
    by_name(names, run.circuit().devices.len()).into_iter().filter_map(row).collect()
}

/// Which breakers are off, when that is all of them, and how to switch them on.
fn all_off(run: &Run, names: &Named) -> Option<String> {
    let mut all: Vec<String> = run.all_off()?.into_iter().map(|part| names.name(Thing::Part(part))).collect();
    all.sort_by_cached_key(|name| ecad_electrical::locations::natural_key(name));
    let first = all.first()?.clone();
    let more = all.len().saturating_sub(OFF);
    all.truncate(OFF);
    let named = all.join(", ") + &if more > 0 { format!(" and {more} more") } else { String::new() };
    Some(format!(
        "Every breaker is off: {named}. Leave \"breakers\" out of setup to begin with all of them on, or switch on one after the other with \
         {{\"do\": \"on\", \"what\": \"{first}\"}}, in start of setup or as a step of a test"
    ))
}

/// The first breaker that is off on the way to `part`, or what nothing is known of there, when that is why it has no supply. With its supply, what
/// is wrong with the test pulses that come to it.
fn why(run: &Run, names: &Named, part: Part) -> Option<String> {
    let Some(why) = run.why_off(part) else {
        let wrong = run.wrong_pulses(Thing::Part(part)).iter().map(ToString::to_string).collect::<Vec<_>>().join("; ");
        return (!wrong.is_empty()).then_some(wrong);
    };
    if let Some(breaker) = run.first_breaker_off(part) {
        let how = if run.state(breaker) == Some(State::Tripped) { "tripped" } else { "is off" };
        return Some(format!("{} {how}, and its supply comes through that", names.name(Thing::Part(breaker))));
    }
    let through = why.open().iter().filter_map(|open| if let Open::NotKnown(device) = open { Some(names.name(Thing::Part(*device))) } else { None });
    let through: Vec<String> = through.collect();
    (!through.is_empty()).then(|| format!("the way goes through {}, and nothing says what that does", through.join(" and ")))
}

/// The value of a sensor, or of each channel of a card in the order of their numbers, the inputs first.
fn values(run: &Run, names: &Named, part: Part) -> Vec<ValueRow> {
    let mut things = vec![Thing::Part(part)];
    if let Some((device, Kind::Card(card))) = run.circuit().devices.get(part.0).and_then(|d| Some((d, d.kind.as_ref()?))) {
        let given = device.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some(n) } else { None });
        let read = card.inputs.iter().map(|x| x.channel).chain(card.value_inputs.iter().map(|x| x.channel));
        // An output can have several ways.
        let given: BTreeSet<u32> = given.chain(card.value_outputs.iter().map(|x| x.channel)).collect();
        things.extend(read.collect::<BTreeSet<u32>>().into_iter().map(|n| Thing::Input(part, n)));
        things.extend(given.into_iter().map(|n| Thing::Output(part, n)));
    }
    let row = |thing: Thing| {
        let what = names.name(thing);
        if let (Some(value), Some(takes)) = (run.value(thing), run.circuit().takes(thing)) {
            return Some(ValueRow { what, value: value.to_string(), takes: takes.to_string() });
        }
        let on = if thing == Thing::Part(part) { return None } else { looks::is_on(run, thing)? };
        Some(ValueRow { what, value: u8::from(on).to_string(), takes: "0 or 1".to_string() })
    };
    things.into_iter().filter_map(row).collect()
}

/// To so many parts of one.
fn rounded(value: f64, parts: f64) -> f64 {
    (value * parts).round() / parts
}

fn supposed(doc: &Document, read: &Read) -> Vec<SupposedRow> {
    let row = |s: &Supposed| {
        let line = doc.settings().wiring.potential_name(s.line);
        let by = read.circuit.devices.get(s.by.0).map_or_else(String::new, |d| device_names(doc, d.id).into_iter().next().unwrap_or_default());
        let at = s.at.map_or_else(String::new, |at| at.words(|t| ecad_electrical::wires::words::point_words(doc, t)));
        SupposedRow { what: s.sentence(&line, &by, &at).english(), taken: s.taken, line, by }
    };
    read.supposed.iter().map(row).collect()
}

fn doubts(doc: &Document, read: &Read) -> Vec<DoubtRow> {
    let name = |is: Is| match is {
        Is::Point(t) => ecad_electrical::wires::words::point_words(doc, t),
        Is::Potential(p) => doc.settings().wiring.potential_name(p),
    };
    read.doubts.iter().map(|doubt| DoubtRow { line: name(doubt.line()), what: doubt.sentence(name).english() }).collect()
}

fn unknown(read: &Read, names: &Named) -> Vec<UnknownRow> {
    let devices = &read.circuit.devices;
    let row = |(device, part): (String, Part)| {
        let what: Vec<String> = devices.get(part.0)?.unknown.iter().map(ToString::to_string).collect();
        (!what.is_empty()).then_some(UnknownRow { device, what })
    };
    by_name(names, devices.len()).into_iter().filter_map(row).collect()
}

fn behind(read: &Read, names: &Named) -> Vec<BehindRow> {
    let name = |part: &Part| names.name(Thing::Part(*part));
    let row = |b: &Behind| {
        let mut dead: Vec<String> = b.dead.iter().map(name).collect();
        dead.sort_by_cached_key(|name| ecad_electrical::locations::natural_key(name));
        let more = dead.len().saturating_sub(DEAD);
        dead.truncate(DEAD);
        BehindRow { device: name(&b.device), dead, more }
    };
    read.behind.iter().map(row).collect()
}

/// One row for each symbol with devices that have no kind, by the first of these.
fn kinds_asked(doc: &Document, read: &Read, names: &Named) -> Vec<KindRow> {
    let mut out: Vec<(Of, KindRow)> = Vec::new();
    for (device, part) in by_name(names, read.circuit.devices.len()) {
        // A release in a breaker is no device to be given a kind by itself.
        let is_asked = |d: &&Device| d.kind.is_none() && !d.unknown.contains(&Unknown::Release);
        let Some(c) = read.circuit.devices.get(part.0).filter(is_asked).map(|d| d.id) else { continue };
        let can_be = kinds::can_be(doc, c);
        let (Some(likeliest), Some(of)) = (can_be.first(), kinds::named(doc, c)) else { continue };
        if let Some((_, row)) = out.iter_mut().find(|(met, _)| met.is(&of)) {
            row.devices += 1;
            continue;
        }
        let symbol = if let Of::Symbol(name) = &of { Some(name.clone()) } else { None };
        let mut points: Vec<String> = doc.connection_points_of(c).filter_map(|(_, x)| Some(x.label.as_ref()?.to_string())).collect();
        points.sort_by_cached_key(|label| ecad_electrical::locations::natural_key(label));
        let proposal = kinds::proposal(doc, c, *likeliest).map(|kind| kind.to_value());
        out.push((of, KindRow { symbol, device, devices: 1, points, can_be: can_be.into_iter().take(LIKELIEST).collect(), proposal }));
    }
    out.into_iter().map(|(_, row)| row).collect()
}

fn unfed(doc: &Document, read: &Read) -> Vec<String> {
    read.unfed.iter().map(|p| doc.settings().wiring.potential_name(*p)).collect()
}

impl From<Refusal> for CmdError {
    fn from(refusal: Refusal) -> CmdError {
        let said = format!("Nothing was run: {refusal}.");
        // When only names are wrong, whoever wrote it looks for the right ones.
        if refusal.is_of_names() { CmdError::not_found("thing", said) } else { CmdError::input(said) }
    }
}
