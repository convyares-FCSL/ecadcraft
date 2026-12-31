//! Running a test, and what comes of it.
//!
//! # Semantics
//! - Steps that need no time are done at once; a wait and a check with a time let the circuit go on, at most 5 ms between two looks.
//! - Every notice that comes up is kept, also one that is gone by the end. One that a check asked for (tripped, broken) is not
//!   listed, and none of them fails the test by itself.
//! - Its texts are English, and beside each is the sentence it was made from ([`Said`]). The outcome as a file has the texts alone.
//! - The test can be followed on the screen by [`Runner::advance`] and gives the same result as [`Runner::run_to_end`].

use std::collections::BTreeMap;

use ecad_model::WireId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::super::held::Kept;
use super::super::model::{Circuit, Figures, Names, Part, Thing};
use super::super::run::{About, Act, EVENLY_MS, Notice, Refused, Run, What};
use super::super::said::Said;
use super::super::setup::Setup;
use super::looks::{Seen, look};
use super::plan::{Planned, is_put, plan};
use super::{Expect, Is, Refusal, Script, both, each};
use ecad_electrical::checks::{Fill, Sentence};

/// The most time a test may take in [`Runner::run_to_end`], in milliseconds of its own time: ten minutes.
pub const LIMIT_MS: u64 = 600_000;
/// The longest time between two looks.
const LOOK_MS: u32 = 5;

/// A test being run.
#[derive(Debug, Clone)]
pub struct Runner {
    /// Its setup is all that the circuit began with.
    script: Script,
    /// Each step of it in words.
    steps: Vec<Sentence>,
    planned: Vec<Planned>,
    run: Run,
    called: Called,
    limit_ms: u64,
    /// How many steps are done, over all its repeats.
    done: usize,
    failed: bool,
    began_ms: u64,
    /// Since when the check has been true.
    true_since: Option<u64>,
    /// Of a value that moves, where it began and how long it had moved when it was set last.
    ramp: Option<(f64, u64)>,
    results: Vec<StepResult>,
    told: Vec<Notice>,
}

/// Why a step failed.
#[derive(Debug, Clone, PartialEq)]
enum Failure {
    Refused(Refused),
    NotSo { expect: Expect, found: Sentence },
    NotInTime { expect: Expect, found: Sentence, within_ms: u32 },
    DidNotStay { expect: Expect, for_ms: u32, found: Sentence, after_ms: u64 },
    TooLong { seconds: f64 },
}

impl Failure {
    fn sentence(self) -> Sentence {
        match self {
            Failure::Refused(why) => why.sentence(),
            Failure::NotSo { expect, found } => {
                Sentence::new("expected that it {expect}, found {found}").with("expect", expect.sentence()).with("found", found)
            }
            Failure::NotInTime { expect, found, within_ms } => Sentence::new("expected that it {expect}, found {found} after {within_ms} ms")
                .with("expect", expect.sentence())
                .with("found", found)
                .with("within_ms", within_ms),
            Failure::DidNotStay { expect, for_ms, found, after_ms } => {
                Sentence::new("expected that it {expect} for {for_ms} ms, found {found} after {after_ms} ms")
                    .with("expect", expect.sentence())
                    .with("for_ms", for_ms)
                    .with("found", found)
                    .with("after_ms", after_ms)
            }
            Failure::TooLong { seconds } => {
                Sentence::new("stopped: a test may take {seconds} s, and this one takes longer").with("seconds", Fill::number(seconds))
            }
        }
    }
}

/// The names of what a notice can be about.
#[derive(Debug, Clone)]
struct Called {
    parts: Vec<String>,
    wires: BTreeMap<WireId, String>,
    mains: Vec<String>,
}

/// What came of a test.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome {
    pub format: OutcomeFormat,
    pub test: String,
    /// Every step was done and every check was true.
    pub passed: bool,
    /// Of the circuit's own time.
    pub took_ms: u64,
    /// How the circuit began, with what was given beside the test. Left out: as drawn, or of one of several tests as the setup of them
    /// all has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setup: Option<Setup>,
    /// The steps in order, of a repeated test once for each time.
    pub steps: Vec<StepResult>,
    /// What went wrong in the circuit without a check asking for it.
    pub notices: Vec<Told>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutcomeFormat {
    #[serde(rename = "ecad-test-result/1")]
    One,
}

/// What came of a step. One that was not run has no time and is neither good nor bad.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StepResult {
    /// As a sentence.
    pub step: String,
    /// The name of what it is about. Left out: it waits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<String>,
    /// What the project knows that by.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "super::super::held::beside")]
    #[schemars(schema_with = "id_schema")]
    pub id: Option<Kept>,
    /// When it was over, in milliseconds from the beginning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_ms: Option<u64>,
    /// Whether it was done, and a check was true. Left out: it was not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ok: Option<bool>,
    /// What was expected and what was found instead, or that it was not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub found: Option<String>,
    /// The note on it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// What `step` says, and `found`, for a screen in another language.
    #[serde(skip)]
    pub step_said: Said,
    #[serde(skip)]
    pub found_said: Said,
}

fn id_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({"type": "object", "description": "The `id` of that, as a step of a test can have it."})
}

/// A notice that came up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Told {
    /// In milliseconds from the beginning.
    pub at_ms: u64,
    /// The device, the wire or the mains, by its name.
    pub about: String,
    pub what: String,
    /// What `what` says, for a screen in another language.
    #[serde(skip)]
    pub said: Said,
}

impl Called {
    fn new(circuit: &Circuit, names: &dyn Names) -> Called {
        Called {
            parts: (0..circuit.devices.len()).map(|i| names.name(Thing::Part(Part(i)))).collect(),
            wires: circuit.wires.iter().map(|w| (w.id, names.name(Thing::Wire(w.id)))).collect(),
            mains: (0..circuit.mains.len()).map(|i| names.name(Thing::Mains(i))).collect(),
        }
    }

    fn of(&self, about: About) -> String {
        let name = match about {
            About::Device(part) => self.parts.get(part.0),
            About::Wire(id) => self.wires.get(&id),
            About::Mains(mains) => self.mains.get(mains),
        };
        name.cloned().unwrap_or_default()
    }
}

impl Runner {
    /// A test ready to run on `circuit`, that begins as `beside` and the test's own setup have it. Whoever read the circuit saw to the
    /// supply that comes in and to the kinds. What came of it has every thing by the name it has now.
    ///
    /// # Errors
    /// [`Refusal`] with everything of the setup and every step that names nothing or does not fit what it names.
    pub fn new(circuit: &Circuit, beside: &Setup, mut script: Script, names: &dyn Names) -> Result<Runner, Refusal> {
        script.may_repeat()?;
        script.setup = beside.over(&script.setup, names);
        script = script.held(names);
        let begins = script.setup.begins(circuit, names);
        let plain = Run::new(circuit.clone(), Figures::default());
        let planned = each(&script.steps, |noted| plan(&noted.step, &plain, names));
        let (begins, planned) = both(begins, planned)?;
        let run = Run::new(circuit.clone(), begins);
        let mut runner = Runner {
            steps: script.steps.iter().map(|noted| noted.step.sentence_in(names)).collect(),
            script,
            planned,
            run,
            called: Called::new(circuit, names),
            limit_ms: LIMIT_MS,
            done: 0,
            failed: false,
            began_ms: 0,
            true_since: None,
            ramp: None,
            results: Vec::new(),
            told: Vec::new(),
        };
        runner.listen();
        Ok(runner)
    }

    /// With another limit than [`LIMIT_MS`].
    #[must_use]
    pub fn with_limit(mut self, limit_ms: u64) -> Runner {
        self.limit_ms = limit_ms;
        self
    }

    /// The circuit as it stands.
    pub fn run(&self) -> &Run {
        &self.run
    }

    /// The step it is at, by its place in the script. `None`: it is over.
    pub fn at_step(&self) -> Option<usize> {
        if self.is_over() { None } else { self.done.checked_rem(self.planned.len()) }
    }

    /// Whether every step is done or one failed.
    pub fn is_over(&self) -> bool {
        self.failed || self.done >= self.all()
    }

    /// Lets so much time pass, and does the steps that come up. Once it is over, no time passes any more.
    pub fn advance(&mut self, ms: u32) {
        self.advance_with(ms, |_| {});
    }

    /// As [`Runner::advance`], and shows how the circuit stands after the steps of each moment and after each step of time.
    pub fn advance_with(&mut self, ms: u32, mut see: impl FnMut(&Run)) {
        let mut left = ms;
        loop {
            while !self.is_over() && self.step() {}
            see(&self.run);
            if left == 0 || self.is_over() {
                return;
            }
            let pass = left.min(LOOK_MS).min(self.still_ms());
            self.run.advance(pass);
            self.listen();
            left -= pass;
        }
    }

    /// Runs the rest of it. A test that takes longer than its limit is stopped there, and fails.
    pub fn run_to_end(&mut self) -> Outcome {
        while !self.is_over() {
            let left = self.limit_ms.saturating_sub(self.run.now_ms());
            if left == 0 {
                self.advance(0);
                if !self.is_over() {
                    self.over(Err(Failure::TooLong { seconds: self.limit_ms as f64 / 1_000.0 }));
                }
                break;
            }
            self.advance(u32::try_from(left).unwrap_or(u32::MAX).min(1_000));
        }
        self.outcome()
    }

    /// What came of the steps that are over, from the one at place `from` on, over all repeats. Whoever follows a long test asks from where the
    /// last answer ended, and copies nothing twice.
    pub fn results_since(&self, from: usize) -> &[StepResult] {
        self.results.get(from..).unwrap_or_default()
    }

    /// The position that a step turns a selector to, by its number over all repeats. `None`: it does something else.
    pub(in super::super) fn turned_to(&self, step: usize) -> Option<u32> {
        let planned = self.planned.get(step.checked_rem(self.planned.len())?)?;
        if let Planned::Act(Act::Turn { position, .. }) = planned { Some(*position) } else { None }
    }

    /// What came of it so far.
    pub fn outcome(&self) -> Outcome {
        let not_run = |step: usize| self.result(step, None, None, Some(Sentence::new("not run")));
        let mut steps = self.results.clone();
        steps.extend((self.results.len()..self.all()).map(not_run));
        let told = self.told.iter().filter(|n| !self.is_asked_for(n));
        Outcome {
            format: OutcomeFormat::One,
            test: self.script.test.clone(),
            passed: !self.failed && self.is_over(),
            took_ms: self.run.now_ms(),
            setup: (!self.script.setup.is_usual()).then(|| self.script.setup.clone()),
            steps,
            notices: told.map(|n| self.told(n)).collect(),
        }
    }

    fn told(&self, notice: &Notice) -> Told {
        let what = notice.what.sentence();
        Told { at_ms: notice.at_ms, about: self.called.of(notice.about), what: what.english(), said: what.into() }
    }

    /// What came of a step, by its number over all repeats.
    fn result(&self, step: usize, at_ms: Option<u64>, ok: Option<bool>, found: Option<Sentence>) -> StepResult {
        let place = step.checked_rem(self.planned.len()).unwrap_or_default();
        let step = self.steps.get(place).cloned().unwrap_or_else(Sentence::none);
        let what = self.script.steps.get(place).and_then(|noted| noted.step.what());
        StepResult {
            step: step.english(),
            what: what.map(|what| what.name.clone()),
            id: what.and_then(|what| what.id.clone()),
            at_ms,
            ok,
            found: found.as_ref().map(Sentence::english),
            note: self.script.steps.get(place).and_then(|n| n.note.clone()),
            step_said: step.into(),
            found_said: found.map(Said::from).unwrap_or_default(),
        }
    }

    /// How many steps there are with every repeat.
    fn all(&self) -> usize {
        self.planned.len() * self.script.repeat as usize
    }

    fn now(&self) -> Option<Planned> {
        self.planned.get(self.done.checked_rem(self.planned.len())?).copied()
    }

    /// Does the step it is at, if it needs no more time. Whether it is over.
    fn step(&mut self) -> bool {
        let Some(planned) = self.now() else { return false };
        let ran = self.run.now_ms() - self.began_ms;
        let over = match planned {
            Planned::Act(act) => self.act(act),
            Planned::Put { device, on } => {
                if is_put(&self.run, device, on) {
                    Ok(())
                } else {
                    self.act(Act::Press(device))
                }
            }
            Planned::Ramp { thing, to, over_ms } => {
                let over = u64::from(over_ms);
                let (from, last) = *self.ramp.get_or_insert((self.run.set_to(thing).unwrap_or(to), 0));
                if ran < over {
                    if ran < last + u64::from(EVENLY_MS) {
                        return false;
                    }
                    self.ramp = Some((from, ran));
                    let now = from + (to - from) * (ran as f64 / over as f64);
                    let set = self.act(Act::Set { thing, to: now });
                    if set.is_ok() {
                        self.listen();
                        return false;
                    }
                    set
                } else {
                    self.act(Act::Set { thing, to })
                }
            }
            Planned::Wait { ms } => {
                if ran < u64::from(ms) {
                    return false;
                }
                Ok(())
            }
            Planned::Look { thing, expect, within_ms, for_ms } => {
                let Seen { holds, found } = look(&self.run, thing, expect);
                let now = self.run.now_ms();
                match (holds, self.true_since) {
                    (true, since) => {
                        let since = *self.true_since.insert(since.unwrap_or(now));
                        if now - since < u64::from(for_ms) {
                            return false;
                        }
                        Ok(())
                    }
                    (false, Some(since)) => Err(Failure::DidNotStay { expect, for_ms, found, after_ms: now - since }),
                    (false, None) if ran < u64::from(within_ms) => return false,
                    (false, None) if within_ms > 0 => Err(Failure::NotInTime { expect, found, within_ms }),
                    (false, None) => Err(Failure::NotSo { expect, found }),
                }
            }
        };
        self.over(over);
        true
    }

    fn act(&mut self, act: Act) -> Result<(), Failure> {
        self.run.act(act).map_err(Failure::Refused)
    }

    /// The step it is at is over.
    fn over(&mut self, how: Result<(), Failure>) {
        self.listen();
        self.failed = how.is_err();
        let result = self.result(self.done, Some(self.run.now_ms()), Some(how.is_ok()), how.err().map(Failure::sentence));
        self.results.push(result);
        self.done += 1;
        self.began_ms = self.run.now_ms();
        self.true_since = None;
        self.ramp = None;
    }

    /// How long the step it is at can still take, at least 1 ms.
    fn still_ms(&self) -> u32 {
        let (since, ms) = match self.now() {
            Some(Planned::Wait { ms } | Planned::Ramp { over_ms: ms, .. }) => (self.began_ms, ms),
            Some(Planned::Look { within_ms, for_ms, .. }) => self.true_since.map_or((self.began_ms, within_ms), |since| (since, for_ms)),
            Some(Planned::Act(_) | Planned::Put { .. }) | None => (self.began_ms, 0),
        };
        let ran = u32::try_from(self.run.now_ms() - since).unwrap_or(u32::MAX);
        ms.saturating_sub(ran).max(1)
    }

    /// Keeps the notices that are new.
    fn listen(&mut self) {
        for notice in self.run.notices() {
            let known = self.told.iter().rev().any(|n| n.at_ms == notice.at_ms && n.about == notice.about && n.what.is_like(&notice.what));
            if !known {
                self.told.push(notice.clone());
            }
        }
    }

    /// Whether a check that was made expects this very thing.
    fn is_asked_for(&self, notice: &Notice) -> bool {
        self.planned.iter().take(self.done).any(|planned| {
            let Planned::Look { thing: Thing::Part(part), expect: Expect::Is(is), .. } = planned else { return false };
            let expected = match is {
                Is::Tripped => matches!(notice.what, What::Tripped(_) | What::Overloaded { .. } | What::Shorted { .. }),
                Is::Broken => matches!(notice.what, What::Broken { .. }),
                Is::On | Is::Off | Is::Jammed | Is::Forward | Is::Backward | Is::UnderRange | Is::OverRange | Is::NoNotice => false,
            };
            expected && notice.about == About::Device(*part)
        })
    }
}
