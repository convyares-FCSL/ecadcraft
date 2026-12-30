//! A test as JSON.
//!
//! # Semantics
//! - A step is an object with `do`, `wait_ms` or `check`, and the words that go with it. Any other word is refused, with the
//!   number of the step: a word spelt wrong must not make a check that checks nothing.
//! - A thing is its name, and beside it under `id` what the project knows it by ([`Kept`]). Without that it is found by its name.
//! - A word that stands twice in one object is refused, with the number of its step: which of the two was meant cannot be known.
//! - A test written is the test read. What is as usual (no notes, once, no time) is left out.
//! - A test that is [`Given`] for a circuit is read and held against it in one go, so that whoever wrote it is told of every bad step
//!   and every bad name at once, of its setup too.

use std::borrow::Cow;

use ecad_model::naming::words::Word;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use super::super::held::{Held, Kept};
use super::super::model::Figures;
use super::super::run::Run;
use super::super::setup::{Basis, GivenSetup, Setup};
use super::plan::plan;
use super::strict;
use super::{Action, Check, Expect, Ground, Is, MOST_REPEATS, MOST_STEPS, Measure, Noted, Refusal, Runner, Script, Step, TestSet, Wrong, both, each};

#[derive(Serialize, Deserialize)]
enum Format {
    #[serde(rename = "ecad-test/1")]
    One,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Read {
    #[serde(rename = "format")]
    _format: Format,
    pub(super) test: String,
    notes: Option<String>,
    #[serde(default = "once")]
    repeat: u32,
    #[serde(default)]
    setup: GivenSetup,
    steps: Vec<Value>,
}

#[derive(Serialize)]
pub(super) struct Written<'s> {
    /// None in a file of several tests.
    #[serde(skip_serializing_if = "Option::is_none")]
    format: Option<Format>,
    test: &'s str,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'s str>,
    #[serde(skip_serializing_if = "is_once")]
    repeat: u32,
    #[serde(skip_serializing_if = "Setup::is_usual")]
    setup: &'s Setup,
    steps: &'s [Noted],
}

fn once() -> u32 {
    1
}

fn is_once(repeat: &u32) -> bool {
    *repeat == once()
}

impl Script {
    /// Reads a test.
    ///
    /// # Errors
    /// [`Refusal`] when it is no JSON of a test, or a step has something in it that is not known.
    pub fn from_json(text: &str) -> Result<Script, Refusal> {
        let whole = strict::read(text)?;
        let read = Read::deserialize(&whole.value).map_err(|e| Refusal::NotATest(e.to_string()))?;
        whole.refuse_twice()?;
        read.script()
    }

    /// The test as a person reads it.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(&self.written())
    }

    fn written(&self) -> Written<'_> {
        Written { format: Some(Format::One), ..self.written_in_a_set() }
    }

    pub(super) fn written_in_a_set(&self) -> Written<'_> {
        Written { format: None, test: &self.test, notes: self.notes.as_deref(), repeat: self.repeat, setup: &self.setup, steps: &self.steps }
    }

    pub(super) fn may_repeat(&self) -> Result<(), Refusal> {
        may_repeat(self.repeat, self.steps.len())
    }
}

fn may_repeat(repeat: u32, steps: usize) -> Result<(), Refusal> {
    if !(1..=MOST_REPEATS).contains(&repeat) {
        return Err(Refusal::Repeats(repeat));
    }
    let all = steps.saturating_mul(repeat as usize);
    if all > MOST_STEPS { Err(Refusal::TooMany(all)) } else { Ok(()) }
}

impl Read {
    /// One test of a file of several, which need not say its format.
    pub(super) fn of_a_set(test: &Value) -> Result<Read, Refusal> {
        let mut test = test.clone();
        if let Value::Object(words) = &mut test {
            words.entry("format").or_insert_with(|| Value::from("ecad-test/1"));
        }
        Read::deserialize(test).map_err(|e| Refusal::NotATest(e.to_string()))
    }

    /// The test as it is written, whatever circuit it is for.
    pub(super) fn script(&self) -> Result<Script, Refusal> {
        self.made(self.setup.read(), noted)
    }

    /// The test with this setup, each step made by `make`; or all that is wrong with either.
    fn made(&self, setup: Result<Setup, Refusal>, make: impl FnMut(&Value) -> Result<Noted, Wrong>) -> Result<Script, Refusal> {
        let steps = each(&self.steps, make).and_then(|steps| may_repeat(self.repeat, steps.len()).map(|()| steps));
        let (setup, steps) = both(setup, steps)?;
        Ok(Script { test: self.test.clone(), notes: self.notes.clone(), repeat: self.repeat, setup, steps })
    }

    /// The test ready to run on `on`, with what is given `beside` it. What neither says is as `under` has it.
    pub(super) fn begin(&self, on: &mut dyn Ground, beside: &GivenSetup, under: &Setup) -> Result<Runner, Refusal> {
        // With a supply or a kind that is wrong, what the circuit is is not known, and so no name is held against it.
        let basis = match (beside.basis(on), self.setup.basis(on)) {
            (Some(first), Some(own)) => first.over(own).over(under.basis()),
            (None, _) | (_, None) => both(beside.read_on(on), self.made(self.setup.read_on(on), noted)).map(|_| Basis::default())?,
        };
        let (circuit, names) = on.with(basis.supply, &basis.kinds);
        let run = Run::new(circuit.clone(), Figures::default());
        let given = beside.read_for(&run, names);
        let script = self.made(self.setup.read_for(&run, names), |value| {
            let Noted { step, note } = noted(value)?;
            let step = step.held(names);
            plan(&step, &run, names).map(|_| Noted { step, note })
        });
        let (mut given, mut script) = both(given, script)?;
        script.setup = script.setup.over(under, names);
        // These have the ids of their devices.
        (given.kinds, script.setup.kinds) = (Vec::new(), basis.kinds.clone());
        Runner::new(circuit, &given, script, names)
    }
}

/// A test, or several, as it comes in, not read yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Given(pub(super) Value);

impl Given {
    /// `script` to be given to a command.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn of(script: &Script) -> serde_json::Result<Given> {
        serde_json::to_value(script.written()).map(Given)
    }

    /// Reads the test and makes it ready to run, with what is given `beside` it.
    ///
    /// # Errors
    /// [`Refusal`] when it is no test, or with everything in it and beside it that is not known, names nothing, or does not fit what it
    /// names.
    pub fn begin(&self, on: &mut dyn Ground, beside: &GivenSetup) -> Result<Runner, Refusal> {
        Read::deserialize(&self.0).map_err(|e| Refusal::NotATest(e.to_string()))?.begin(on, beside, &Setup::default())
    }
}

/// It takes what a [`Script`] or a [`TestSet`] is.
impl JsonSchema for Given {
    fn schema_name() -> Cow<'static, str> {
        "TestOrTests".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({"oneOf": [generator.subschema_for::<Script>(), generator.subschema_for::<TestSet>()]})
    }
}

ecad_model::word_enum! {
    /// The words of [`Action`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(super) enum Do {
        On,
        Off,
        Press,
        LetGo,
        Trip,
        Reset,
        Turn,
        Cut,
        Mend,
        Lose,
        GiveBack,
        Fail,
        Force,
        Set,
        Ramp,
    }
}

/// What an id is to be.
pub(in super::super) const ID: &str = "the id the program wrote, or left out: a thing with none is found by its name";

/// The words of a step that were not read yet.
pub(in super::super) struct Words(Map<String, Value>);

impl Words {
    /// The words of a step, or of something else that is one flat object.
    pub(in super::super) fn of(value: &Value) -> Result<Words, Wrong> {
        if let Value::Object(words) = value { Ok(Words(words.clone())) } else { Err(Wrong::NoObject(value.to_string())) }
    }

    pub(in super::super) fn has(&self, word: &str) -> bool {
        self.0.contains_key(word)
    }

    /// Refuses a word that nothing has asked for.
    pub(in super::super) fn end(self) -> Result<(), Wrong> {
        self.0.into_iter().next().map_or(Ok(()), |(word, _)| Err(Wrong::Stray(word)))
    }

    /// Refuses every word that nothing has asked for.
    pub(in super::super) fn strays(self) -> impl Iterator<Item = Wrong> {
        self.0.into_iter().map(|(word, _)| Wrong::Stray(word))
    }

    /// What stands under `word`, as it came in.
    pub(in super::super) fn take(&mut self, word: &str) -> Option<Value> {
        self.0.remove(word)
    }

    pub(in super::super) fn text(&mut self, word: &'static str, needs: &'static str) -> Result<String, Wrong> {
        match self.0.remove(word) {
            Some(Value::String(text)) => Ok(text),
            Some(other) => Err(Wrong::Unfit { word, needs, found: other.to_string() }),
            None => Err(Wrong::Missing { word, needs }),
        }
    }

    /// The id under `word`, when there is one.
    pub(in super::super) fn id(&mut self, word: &'static str) -> Result<Option<Kept>, Wrong> {
        let Some(value) = self.0.remove(word) else { return Ok(None) };
        Kept::of_value(&value).map(Some).ok_or_else(|| Wrong::Unfit { word, needs: ID, found: value.to_string() })
    }

    /// A thing by its name under `word` and its id under `id`.
    pub(in super::super) fn thing(&mut self, word: &'static str, needs: &'static str, id: &'static str) -> Result<Held, Wrong> {
        Ok(Held { name: self.text(word, needs)?, id: self.id(id)? })
    }

    /// One of a closed set of words.
    pub(in super::super) fn one<W: Word>(&mut self, word: &'static str, what: &'static str) -> Result<W, Wrong> {
        let text = self.text(word, "a word")?;
        W::parse(&text).ok_or(Wrong::Unknown { word: text, what, allowed: W::WORDS })
    }

    pub(in super::super) fn whole(&mut self, word: &'static str) -> Result<Option<u32>, Wrong> {
        let Some(value) = self.0.remove(word) else { return Ok(None) };
        let number = value.as_u64().and_then(|n| u32::try_from(n).ok());
        number.map(Some).ok_or_else(|| Wrong::Unfit { word, needs: "a whole number from 0", found: value.to_string() })
    }

    fn number(&mut self, word: &'static str) -> Result<Option<f64>, Wrong> {
        let Some(value) = self.0.remove(word) else { return Ok(None) };
        value.as_f64().map(Some).ok_or_else(|| Wrong::Unfit { word, needs: "a number", found: value.to_string() })
    }

    fn forced(&mut self) -> Result<Option<f64>, Wrong> {
        let (word, needs) = ("to", "1, 0, a value or null");
        match self.0.remove(word) {
            Some(Value::Null) => Ok(None),
            Some(Value::Bool(to)) => Ok(Some(f64::from(u8::from(to)))),
            Some(other) => other.as_f64().map(Some).ok_or_else(|| Wrong::Unfit { word, needs, found: other.to_string() }),
            None => Err(Wrong::Missing { word, needs }),
        }
    }

    pub(in super::super) fn value(&mut self) -> Result<f64, Wrong> {
        self.number("to")?.ok_or(Wrong::Missing { word: "to", needs: "a value" })
    }

    /// The figure a check looks at: the value of the thing when it does not say.
    fn figure(&mut self) -> Result<Measure, Wrong> {
        if self.0.contains_key("of") { self.one("of", "figure") } else { Ok(Measure::Value) }
    }
}

/// A step with its note.
fn noted(value: &Value) -> Result<Noted, Wrong> {
    let mut words = Words::of(value)?;
    let note = if words.has("note") { Some(words.text("note", "a text")?) } else { None };
    Ok(Noted { step: step(words)?, note })
}

pub(in super::super) fn step(mut words: Words) -> Result<Step, Wrong> {
    let step = if words.has("do") {
        let action = action(&mut words)?;
        Step::Do { action, what: words.thing("what", "the name of a thing", "id")? }
    } else if let Some(ms) = words.whole("wait_ms")? {
        Step::Wait { ms }
    } else if words.has("check") {
        Step::Check(check(&mut words)?)
    } else {
        return Err(Wrong::NoStep);
    };
    words.end().map(|()| step)
}

fn action(words: &mut Words) -> Result<Action, Wrong> {
    Ok(match words.one::<Do>("do", "step")? {
        Do::On => Action::On,
        Do::Off => Action::Off,
        Do::Press => Action::Press,
        Do::LetGo => Action::LetGo,
        Do::Trip => Action::Trip,
        Do::Reset => Action::Reset,
        Do::Turn => Action::Turn { to: words.whole("to")?.ok_or(Wrong::Missing { word: "to", needs: "a position, counted from 0" })? },
        Do::Cut => Action::Cut,
        Do::Mend => Action::Mend,
        Do::Lose => Action::Lose,
        Do::GiveBack => Action::GiveBack,
        Do::Fail => Action::Fail { fault: words.one("fault", "fault")? },
        Do::Force => Action::Force { to: words.forced()? },
        Do::Set => Action::Set { to: words.value()? },
        Do::Ramp => {
            let to = words.value()?;
            let over_ms = words.whole("over_ms")?.ok_or(Wrong::Missing { word: "over_ms", needs: "how long it takes, in milliseconds" })?;
            Action::Ramp { to, over_ms }
        }
    })
}

fn check(words: &mut Words) -> Result<Check, Wrong> {
    let what = words.thing("check", "the name of a thing", "id")?;
    let is = if words.0.contains_key("is") { Some(words.one::<Is>("is", "state")?) } else { None };
    let expect = match (is, words.number("above")?, words.number("below")?) {
        (Some(is), None, None) => Expect::Is(is),
        (None, Some(than), None) => Expect::Above { of: words.figure()?, than },
        (None, None, Some(than)) => Expect::Below { of: words.figure()?, than },
        _ => return Err(Wrong::NoExpectation),
    };
    Ok(Check { what, expect, within_ms: words.whole("within_ms")?, for_ms: words.whole("for_ms")? })
}

/// A value as a person writes it: `5`, and not `5.0`.
pub(in super::super) fn plain(value: f64) -> Value {
    // A whole number up to here is the same as either.
    if value.fract() == 0.0 && value.abs() < 1e15 { Value::from(value as i64) } else { Value::from(value) }
}

/// The figure a check looks at, when it has to be said.
fn said(of: Measure) -> Option<Measure> {
    Some(of).filter(|of| *of != Measure::Value)
}

/// Writes a thing under the words for its name and its id.
pub(in super::super) fn write_thing<M: SerializeMap>(map: &mut M, (word, id): (&str, &str), what: &Held) -> Result<(), M::Error> {
    map.serialize_entry(word, &what.name)?;
    what.id.as_ref().map_or(Ok(()), |held| map.serialize_entry(id, &held.to_value()))
}

impl Serialize for Step {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        match self {
            Step::Do { action, what } => {
                map.serialize_entry("do", &action.word())?;
                write_thing(&mut map, ("what", "id"), what)?;
                match action {
                    Action::Turn { to } => map.serialize_entry("to", to)?,
                    Action::Force { to } => map.serialize_entry("to", &to.map(plain))?,
                    Action::Set { to } => map.serialize_entry("to", &plain(*to))?,
                    Action::Ramp { to, over_ms } => {
                        map.serialize_entry("to", &plain(*to))?;
                        map.serialize_entry("over_ms", over_ms)?;
                    }
                    Action::Fail { fault } => map.serialize_entry("fault", fault)?,
                    Action::On
                    | Action::Off
                    | Action::Press
                    | Action::LetGo
                    | Action::Trip
                    | Action::Reset
                    | Action::Cut
                    | Action::Mend
                    | Action::Lose
                    | Action::GiveBack => {}
                }
            }
            Step::Wait { ms } => map.serialize_entry("wait_ms", ms)?,
            Step::Check(check) => {
                write_thing(&mut map, ("check", "id"), &check.what)?;
                match check.expect {
                    Expect::Is(is) => map.serialize_entry("is", &is)?,
                    Expect::Above { of, than } => {
                        map.serialize_entry("above", &than)?;
                        said(of).map_or(Ok(()), |of| map.serialize_entry("of", &of))?;
                    }
                    Expect::Below { of, than } => {
                        map.serialize_entry("below", &than)?;
                        said(of).map_or(Ok(()), |of| map.serialize_entry("of", &of))?;
                    }
                }
                for (word, ms) in [("within_ms", check.within_ms), ("for_ms", check.for_ms)] {
                    if let Some(ms) = ms {
                        map.serialize_entry(word, &ms)?;
                    }
                }
            }
        }
        map.end()
    }
}

impl Action {
    fn word(self) -> Do {
        match self {
            Action::On => Do::On,
            Action::Off => Do::Off,
            Action::Press => Do::Press,
            Action::LetGo => Do::LetGo,
            Action::Trip => Do::Trip,
            Action::Reset => Do::Reset,
            Action::Turn { .. } => Do::Turn,
            Action::Cut => Do::Cut,
            Action::Mend => Do::Mend,
            Action::Lose => Do::Lose,
            Action::GiveBack => Do::GiveBack,
            Action::Fail { .. } => Do::Fail,
            Action::Force { .. } => Do::Force,
            Action::Set { .. } => Do::Set,
            Action::Ramp { .. } => Do::Ramp,
        }
    }
}
