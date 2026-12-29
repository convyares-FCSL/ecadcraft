//! A test as JSON.
//!
//! # Semantics
//! - A step is an object with `do`, `wait_ms` or `check`, and the words that go with it. Any other word is refused, with the
//!   number of the step: a word spelt wrong must not make a check that checks nothing.
//! - A test written is the test read. What is as usual (no notes, once, no time) is left out.
//! - A test that is [`Given`] for a circuit is read and held against it in one go, so that whoever wrote it is told of every bad step
//!   and every bad name at once.

use std::borrow::Cow;

use ecad_model::naming::words::Word;
use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value};

use super::super::model::{Circuit, Figures, Names};
use super::super::run::Run;
use super::plan::plan;
use super::{Action, Check, Expect, Is, MOST_REPEATS, MOST_STEPS, Refusal, Runner, Script, Step, Wrong, each};

#[derive(Serialize, Deserialize)]
enum Format {
    #[serde(rename = "ecad-test/1")]
    One,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    #[serde(rename = "format")]
    _format: Format,
    test: String,
    notes: Option<String>,
    #[serde(default = "once")]
    repeat: u32,
    steps: Vec<Value>,
}

#[derive(Serialize)]
struct Written<'s> {
    format: Format,
    test: &'s str,
    #[serde(skip_serializing_if = "Option::is_none")]
    notes: Option<&'s str>,
    #[serde(skip_serializing_if = "is_once")]
    repeat: u32,
    steps: &'s [Step],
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
        let read: Read = serde_json::from_str(text).map_err(|e| Refusal::NotATest(e.to_string()))?;
        read.made(step)
    }

    /// The test as a person reads it.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(&self.written())
    }

    fn written(&self) -> Written<'_> {
        Written { format: Format::One, test: &self.test, notes: self.notes.as_deref(), repeat: self.repeat, steps: &self.steps }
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
    /// The test, each step made by `make`.
    fn made(self, make: impl FnMut(&Value) -> Result<Step, Wrong>) -> Result<Script, Refusal> {
        let steps = each(&self.steps, make)?;
        may_repeat(self.repeat, steps.len())?;
        Ok(Script { test: self.test, notes: self.notes, repeat: self.repeat, steps })
    }
}

/// A test as it comes in, not read yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Given(Value);

impl Given {
    /// `script` to be given to a command.
    ///
    /// # Errors
    /// None that a test can cause; it is passed on as `serde_json` gives it.
    pub fn of(script: &Script) -> serde_json::Result<Given> {
        serde_json::to_value(script.written()).map(Given)
    }

    /// Reads the test and makes it ready to run on a circuit as drawn.
    ///
    /// # Errors
    /// [`Refusal`] when it is no test, or with every step that has something in it that is not known, names nothing, or does not fit
    /// what it names.
    pub fn begin(&self, circuit: &Circuit, figures: Figures, names: &dyn Names) -> Result<Runner, Refusal> {
        let read = Read::deserialize(&self.0).map_err(|e| Refusal::NotATest(e.to_string()))?;
        let run = Run::new(circuit.clone(), figures);
        let script = read.made(|value| {
            let step = step(value)?;
            plan(&step, &run, names).map(|_| step)
        })?;
        Runner::new(circuit, figures, script, names)
    }
}

/// It takes what a [`Script`] is.
impl JsonSchema for Given {
    fn inline_schema() -> bool {
        Script::inline_schema()
    }

    fn schema_name() -> Cow<'static, str> {
        Script::schema_name()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        Script::json_schema(generator)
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
    }
}

/// What a person may ask for and cannot have yet.
const ANALOGUE: [&str; 2] = ["set", "ramp"];

/// The words of a step that were not read yet.
struct Words(Map<String, Value>);

impl Words {
    fn text(&mut self, word: &'static str, needs: &'static str) -> Result<String, Wrong> {
        match self.0.remove(word) {
            Some(Value::String(text)) => Ok(text),
            Some(other) => Err(Wrong::Unfit { word, needs, found: other.to_string() }),
            None => Err(Wrong::Missing { word, needs }),
        }
    }

    /// One of a closed set of words.
    fn one<W: Word>(&mut self, word: &'static str, what: &'static str) -> Result<W, Wrong> {
        let text = self.text(word, "a word")?;
        W::parse(&text).ok_or(Wrong::Unknown { word: text, what, allowed: W::WORDS })
    }

    fn whole(&mut self, word: &'static str) -> Result<Option<u32>, Wrong> {
        let Some(value) = self.0.remove(word) else { return Ok(None) };
        let number = value.as_u64().and_then(|n| u32::try_from(n).ok());
        number.map(Some).ok_or_else(|| Wrong::Unfit { word, needs: "a whole number from 0", found: value.to_string() })
    }

    fn number(&mut self, word: &'static str) -> Result<Option<f64>, Wrong> {
        let Some(value) = self.0.remove(word) else { return Ok(None) };
        value.as_f64().map(Some).ok_or_else(|| Wrong::Unfit { word, needs: "a number", found: value.to_string() })
    }

    fn forced(&mut self) -> Result<Option<bool>, Wrong> {
        let (word, needs) = ("to", "1, 0 or null");
        match self.0.remove(word) {
            Some(Value::Null) => Ok(None),
            Some(Value::Bool(to)) => Ok(Some(to)),
            Some(Value::Number(n)) if n.as_u64() == Some(0) => Ok(Some(false)),
            Some(Value::Number(n)) if n.as_u64() == Some(1) => Ok(Some(true)),
            Some(other) => Err(Wrong::Unfit { word, needs, found: other.to_string() }),
            None => Err(Wrong::Missing { word, needs }),
        }
    }
}

fn step(value: &Value) -> Result<Step, Wrong> {
    let Value::Object(words) = value else { return Err(Wrong::NoObject(value.to_string())) };
    let mut words = Words(words.clone());
    let step = if words.0.contains_key("do") {
        let action = action(&mut words)?;
        Step::Do { action, what: words.text("what", "the name of a thing")? }
    } else if let Some(ms) = words.whole("wait_ms")? {
        Step::Wait { ms }
    } else if words.0.contains_key("check") {
        Step::Check(check(&mut words)?)
    } else {
        return Err(Wrong::NoStep);
    };
    match words.0.keys().next() {
        Some(word) => Err(Wrong::Stray(word.clone())),
        None => Ok(step),
    }
}

fn action(words: &mut Words) -> Result<Action, Wrong> {
    if let Some(Value::String(word)) = words.0.get("do")
        && ANALOGUE.contains(&word.as_str())
    {
        return Err(Wrong::Analogue(word.clone()));
    }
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
    })
}

fn check(words: &mut Words) -> Result<Check, Wrong> {
    let what = words.text("check", "the name of a thing")?;
    let is = if words.0.contains_key("is") { Some(words.one::<Is>("is", "state")?) } else { None };
    let expect = match (is, words.number("above")?, words.number("below")?) {
        (Some(is), None, None) => Expect::Is(is),
        (None, Some(than), None) => Expect::Above { of: words.one("of", "figure")?, than },
        (None, None, Some(than)) => Expect::Below { of: words.one("of", "figure")?, than },
        _ => return Err(Wrong::NoExpectation),
    };
    Ok(Check { what, expect, within_ms: words.whole("within_ms")?, for_ms: words.whole("for_ms")? })
}

impl Serialize for Step {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        match self {
            Step::Do { action, what } => {
                map.serialize_entry("do", &action.word())?;
                map.serialize_entry("what", what)?;
                match action {
                    Action::Turn { to } => map.serialize_entry("to", to)?,
                    Action::Force { to } => map.serialize_entry("to", &to.map(u8::from))?,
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
                map.serialize_entry("check", &check.what)?;
                match check.expect {
                    Expect::Is(is) => map.serialize_entry("is", &is)?,
                    Expect::Above { of, than } => {
                        map.serialize_entry("above", &than)?;
                        map.serialize_entry("of", &of)?;
                    }
                    Expect::Below { of, than } => {
                        map.serialize_entry("below", &than)?;
                        map.serialize_entry("of", &of)?;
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
        }
    }
}
