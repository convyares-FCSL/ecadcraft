//! `simulate`: a drawn circuit tried, by a test or for some time, and what came of it.
//!
//! # Semantics
//! - It only reads. What is assumed, pressed, cut or broken for a trial is never stored in the project.
//! - Without a test the circuit runs as drawn, breakers on and nothing pressed, and each device is told. With one its steps are told
//!   instead. What nothing feeds, what is not known and what went wrong are told either way.
//! - The same project and parameters give the same answer, so a long one is read page by page with `after`.
//!
//! Excluded: the format of a test ([`super::script`]).

use ecad_model::Document;
use ecad_model::connectivity::supply::Supply;
use ecad_model::registry::data::Registry;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::model::{Figures, Kind, Part, Thing};
use super::names::Named;
use super::read::{Assumed, Read, read_with};
use super::run::Run;
use super::script::{Given, Measure, Refusal, Runner, Script, Step, StepResult, Told, Wrong, looks};
use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;

/// Most rows of one list in an answer.
const PAGE: usize = 200;
/// How long a circuit runs with no test, in milliseconds, when nothing is said.
const RUN_MS: u32 = 1_000;
/// The longest it may.
const LONGEST_MS: u32 = 60_000;

/// Tries the project's circuit without building it: what pulls in, turns and lights, what is dead, and what goes wrong. It changes
/// nothing. With `test` it runs a test and answers each step, and whether it passed. With no test the circuit runs as drawn for
/// `run_ms`, breakers on and nothing pressed, and each device is answered with its state, volts and amps. Either way it answers what
/// nothing feeds (`unfed`), what the drawing does not say and what follows from that (`unknown`), and what went wrong (`notices`: a
/// breaker that trips, a short circuit, a voltage too low, a phase missing). A good order: run it with no test, give `supply` when
/// `unfed` names lines, read `unknown`, then write a test with the names it answers.
///
/// A test is a list of steps. Do something: `{"do": "press", "what": "-S1"}`, with `on`, `off`, `press`, `let_go`, `trip`, `reset`,
/// `cut`, `mend`, `lose`, `give_back`, `turn` (`"to": 2`), `fail` (`"fault": "welded"`, `stuck`, `jammed`, `burnt_out`) or `force`
/// (`"to": 1`, 0 or null). A sensor with a signal and an analogue output have a value: `{"do": "set", "what": "-A2:AO0", "to": 5}`, or
/// `ramp` with `"over_ms": 3000`; `force` takes one on an analogue input. Wait: `{"wait_ms": 500}`. Check:
/// `{"check": "-K1", "is": "on", "within_ms": 200}`, with `on`, `off`, `tripped`, `broken`, `jammed`, `forward`, `backward` or
/// `no_notice`; or `{"check": "-M1", "above": 3.5, "of": "amps"}`, with `above` or `below` and `amps`, `volts` or `speed`, and with no `of`
/// the value of the thing. `within_ms` is how long it has to come true, `for_ms` how long it is to stay true. A contactor takes 20 ms and a
/// motor 1 s, so a check after a press needs `within_ms`.
///
/// Things are named as on the drawing: a device `-K1`, a part of one `-X1:4`, a channel of a PLC `%I0.0` or `-A1:DI0`, a wire by its two
/// ends `-Q1:2 to -K1:1` or its number, a mains by its first line `L1`. The program of a PLC does not run: a test sets its outputs.
///
/// Example, a pump that starts, holds itself and stops: `{"supply": "400/230 V 3~ 50 Hz", "test": {"format": "ecad-test/1", "test":
/// "The pump starts, holds and stops", "steps": [{"do": "press", "what": "-S02"}, {"check": "-K01", "is": "on", "within_ms": 200},
/// {"do": "let_go", "what": "-S02"}, {"check": "-M01", "above": 99, "of": "speed", "within_ms": 2000}, {"do": "press", "what":
/// "-S01"}, {"check": "-K01", "is": "off", "within_ms": 200}, {"do": "let_go", "what": "-S01"}, {"check": "-M01", "is": "off",
/// "within_ms": 2000, "for_ms": 500}]}}`
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct SimulateParams {
    /// The test to run. Its schema lists every step. All that is wrong with it (a name nothing has, a step that does not fit its
    /// thing) is refused at once, before anything runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub test: Option<Given>,
    /// The supply that comes in, for this trial only: `400/230 V 3~ 50 Hz`, `230 V 1~`, `24 V DC`. It stands for the project's incoming
    /// supply; when no line follows that, for the lines in `unfed`. Left out: what the project says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<String>,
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
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SimulateReply {
    /// What came of the test, when there was one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<TestOutcome>,
    /// Each device at the end, by name; empty with a test.
    pub devices: Vec<DeviceRow>,
    /// The line potentials that are drawn and that nothing feeds. All that is on them is dead: say what comes in with `supply`, or in
    /// the potentials table.
    pub unfed: Vec<String>,
    /// What the drawing does not say, by the device it is about.
    pub unknown: Vec<UnknownRow>,
    /// What went wrong, in the order it came up, also what was over by the end. With a test, without what its checks asked for.
    pub notices: Vec<Told>,
    /// How long the circuit ran, in milliseconds of its own time.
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
    pub steps: Vec<StepResult>,
}

/// How a device stands.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeviceRow {
    /// Its name, as a test takes it.
    pub device: String,
    /// In words: `on`, `off`, `pulled in`, `lit`, `turning forward at 100 %`, `tripped`…
    pub state: String,
    /// The volts it has between its points, or a supply gives; left out for what only passes a current on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volts: Option<f64>,
    /// The amps it draws, gives or carries; left out for what only joins its points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps: Option<f64>,
    /// Something it feeds does not say what it draws: `amps` is at least this.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub at_least: bool,
    /// The value a sensor with a signal gives, or of each analogue channel of a PLC card.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<ValueRow>,
}

/// A value, as it stands.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ValueRow {
    /// The sensor or the channel, as a test takes it.
    pub what: String,
    /// With its unit (`5.2 bar`), or `no value`.
    pub value: String,
    /// The values it takes: `0..10 bar`.
    pub takes: String,
}

/// What is not known of a device.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UnknownRow {
    pub device: String,
    /// What is not known, what follows from it, and where to say it: a sentence or two for each.
    pub what: Vec<String>,
}

/// How many rows each list has.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    /// Of the test.
    pub steps: usize,
    pub devices: usize,
    pub unfed: usize,
    pub unknown: usize,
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
        supply(p)?;
        match p.run_ms {
            Some(_) if p.test.is_some() => Err(CmdError::input("`run_ms` is for a run with no test: a test says itself how long it waits.")),
            Some(ms) if ms > LONGEST_MS => Err(CmdError::input(format!("`run_ms` is at most {LONGEST_MS}."))),
            Some(_) | None => Ok(()),
        }
    }

    fn run(p: SimulateParams, cx: &mut Cx<'_>) -> Result<Outcome<SimulateReply>, CmdError> {
        let read = read_with(cx.doc, &Assumed { incoming: supply(&p)? });
        let names = Named::of(cx.doc, &read);
        let circuit = &read.circuit;
        let mut runner = match &p.test {
            Some(test) => test.begin(circuit, Figures::default(), &names),
            None => Runner::new(circuit, Figures::default(), wait(p.run_ms.unwrap_or(RUN_MS)), &names),
        }?;
        let came = runner.run_to_end();
        let tested = p.test.is_some();
        let devices = if tested { Vec::new() } else { devices(runner.run(), &names) };
        let steps = if tested { came.steps } else { Vec::new() };
        let (unfed, unknown) = (unfed(cx.doc, &read), unknown(&read, &names));
        let total = Totals { steps: steps.len(), devices: devices.len(), unfed: unfed.len(), unknown: unknown.len(), notices: came.notices.len() };

        let after = p.after.unwrap_or(0);
        let until = after.saturating_add(PAGE);
        let longest = [total.steps, total.devices, total.unfed, total.unknown, total.notices].into_iter().max();
        let outcome = tested.then(|| TestOutcome {
            test: came.test,
            passed: came.passed,
            failed: steps.iter().find(|s| s.ok == Some(false)).cloned(),
            steps: page(steps, after),
        });
        Ok(Outcome::answer(SimulateReply {
            outcome,
            devices: page(devices, after),
            unfed: page(unfed, after),
            unknown: page(unknown, after),
            notices: page(came.notices, after),
            took_ms: came.took_ms,
            total,
            next: longest.is_some_and(|longest| longest > until).then_some(until),
        }))
    }
}

/// The supply a person gives for the trial.
fn supply(p: &SimulateParams) -> Result<Option<Supply>, CmdError> {
    let read = |text: &String| crate::devices::supply::read(text).map_err(|e| CmdError::input(format!("`supply` does not read: {e}")));
    p.supply.as_ref().map(read).transpose()
}

/// A run with no test is one that only waits.
fn wait(ms: u32) -> Script {
    Script { test: String::new(), notes: None, repeat: 1, steps: vec![Step::Wait { ms }] }
}

fn page<T>(all: Vec<T>, after: usize) -> Vec<T> {
    all.into_iter().skip(after).take(PAGE).collect()
}

/// The name of each part of the circuit, in the order a person reads them.
fn by_name(names: &Named, parts: usize) -> Vec<(String, Part)> {
    use super::model::Names;
    let mut all: Vec<(String, Part)> = (0..parts).map(|i| (names.name(Thing::Part(Part(i))), Part(i))).collect();
    all.sort_by_cached_key(|(name, part)| (crate::locations::natural_key(name), *part));
    all
}

fn devices(run: &Run, names: &Named) -> Vec<DeviceRow> {
    let row = |(device, part): (String, Part)| {
        let figure = |of| looks::measured(run, Thing::Part(part), of);
        let amps = figure(Measure::Amps);
        Some(DeviceRow {
            device,
            state: looks::said(run.state(part)?),
            volts: figure(Measure::Volts).map(|(volts, _)| rounded(volts, 10.0)),
            amps: amps.map(|(amps, _)| rounded(amps, 1_000.0)),
            at_least: amps.is_some_and(|(_, complete)| !complete),
            values: values(run, names, part),
        })
    };
    by_name(names, run.circuit().devices.len()).into_iter().filter_map(row).collect()
}

/// The values of a sensor, or of the channels of a card.
fn values(run: &Run, names: &Named, part: Part) -> Vec<ValueRow> {
    use super::model::Names;
    let mut things = vec![Thing::Part(part)];
    if let Some(Kind::Card(card)) = run.circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()) {
        things.extend(card.value_inputs.iter().map(|x| Thing::Input(part, x.channel)));
        things.extend(card.value_outputs.iter().map(|x| Thing::Output(part, x.channel)));
    }
    let row = |thing: Thing| {
        let (value, takes) = (run.value(thing)?, run.circuit().takes(thing)?);
        Some(ValueRow { what: names.name(thing), value: value.to_string(), takes: takes.to_string() })
    };
    things.into_iter().filter_map(row).collect()
}

/// To so many parts of one.
fn rounded(value: f64, parts: f64) -> f64 {
    (value * parts).round() / parts
}

fn unknown(read: &Read, names: &Named) -> Vec<UnknownRow> {
    let devices = &read.circuit.devices;
    let row = |(device, part): (String, Part)| {
        let what: Vec<String> = devices.get(part.0)?.unknown.iter().map(ToString::to_string).collect();
        (!what.is_empty()).then_some(UnknownRow { device, what })
    };
    by_name(names, devices.len()).into_iter().filter_map(row).collect()
}

fn unfed(doc: &Document, read: &Read) -> Vec<String> {
    read.unfed.iter().map(|p| doc.settings().wiring.potential_name(*p)).collect()
}

impl From<Refusal> for CmdError {
    fn from(refusal: Refusal) -> CmdError {
        let said = format!("The test was not run: {refusal}.");
        match refusal {
            // Only names are wrong: whoever wrote it looks for the right ones.
            Refusal::Steps(wrong) if wrong.iter().all(|w| matches!(w.why, Wrong::Name(_))) => CmdError::not_found("thing", said),
            Refusal::NotATest(_) | Refusal::Repeats(_) | Refusal::TooMany(_) | Refusal::Steps(_) => CmdError::input(said),
        }
    }
}
