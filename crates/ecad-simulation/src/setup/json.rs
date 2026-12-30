//! A setup as JSON.
//!
//! # Semantics
//! - The start is steps as a test has them, without a note. The figures are one object, each by its name.
//! - A setup that comes in ([`GivenSetup`]) is read whole, so that all that is wrong with it is said at once.

use std::borrow::Cow;

use ecad_model::connectivity::supply::Supply;
use ecad_model::naming::words::Word;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use serde_json::{Map, Value, json};

use super::super::model::Names;
use super::super::run::{Run, Then};
use super::super::script::plan::plan;
use super::super::script::{Ground, Refusal, Words, Wrong, plain, read_step, schema, write_thing};
use super::kinds::{self, GivenKind};
use super::{Basis, Breakers, Follower, Place, Placed, Setting, Setup, is_a_start, refused};

/// The parts of a setup, by their words.
const PARTS: [&str; 6] = ["supply", "kinds", "breakers", "start", "figures", "sensors"];

ecad_model::word_enum! {
    /// Where a sensor with a contact or a switched output goes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Goes {
        On,
        Off,
    }
}

impl Setup {
    /// Reads a setup.
    ///
    /// # Errors
    /// [`Refusal`] when it is no JSON of a setup, or with all that has something in it that is not known.
    pub fn from_json(text: &str) -> Result<Setup, Refusal> {
        GivenSetup(serde_json::from_str(text).map_err(|e| Refusal::NotATest(e.to_string()))?).read()
    }

    /// The setup as a person reads it.
    ///
    /// # Errors
    /// None that a setup can cause; it is passed on as `serde_json` gives it.
    pub fn to_json(&self) -> serde_json::Result<String> {
        serde_json::to_string_pretty(self)
    }
}

/// Only what it says.
impl Serialize for Setup {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        if let Some(supply) = self.supply {
            map.serialize_entry("supply", &supply.to_string())?;
        }
        if !self.kinds.is_empty() {
            map.serialize_entry("kinds", &self.kinds.iter().map(GivenKind::to_value).collect::<Vec<_>>())?;
        }
        if let Some(breakers) = self.breakers {
            map.serialize_entry("breakers", &breakers)?;
        }
        if !self.start.is_empty() {
            map.serialize_entry("start", &self.start)?;
        }
        if !self.figures.is_empty() {
            let figures: Map<String, Value> = self.figures.iter().map(|(setting, value)| (setting.word().to_string(), plain(*value))).collect();
            map.serialize_entry("figures", &figures)?;
        }
        if !self.sensors.is_empty() {
            map.serialize_entry("sensors", &self.sensors)?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Setup {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Setup, D::Error> {
        GivenSetup::deserialize(from)?.read().map_err(de::Error::custom)
    }
}

impl Serialize for Follower {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(None)?;
        write_thing(&mut map, ("sensor", "sensor_id"), &self.sensor)?;
        write_thing(&mut map, ("follows", "follows_id"), &self.follows)?;
        map.serialize_entry("after_ms", &self.after_ms)?;
        match self.then {
            Then::On => map.serialize_entry("then", &Goes::On)?,
            Then::Off => map.serialize_entry("then", &Goes::Off)?,
            Then::To(to) => map.serialize_entry("to", &plain(to))?,
        }
        map.end()
    }
}

fn follower(value: &Value) -> Result<Follower, Wrong> {
    let mut words = Words::of(value)?;
    let sensor = words.thing("sensor", "the name of a sensor", "sensor_id")?;
    let follows = words.thing("follows", "the name of the device it follows", "follows_id")?;
    let after_ms =
        words.whole("after_ms")?.ok_or(Wrong::Missing { word: "after_ms", needs: "how long the device runs until the sensor has moved" })?;
    let then = if words.has("to") {
        Then::To(words.value()?)
    } else if words.has("then") {
        match words.one::<Goes>("then", "state")? {
            Goes::On => Then::On,
            Goes::Off => Then::Off,
        }
    } else {
        return Err(Wrong::Missing { word: "then", needs: "on or off, or for a sensor with a value \"to\" with that" });
    };
    words.end().map(|()| Follower { sensor, follows, after_ms, then })
}

/// A setup as it comes in, not read yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct GivenSetup(Value);

/// One that says nothing.
impl Default for GivenSetup {
    fn default() -> GivenSetup {
        GivenSetup(Value::Object(Map::new()))
    }
}

/// The circuit its names are held against.
type On<'r> = Option<(&'r Run, &'r dyn Names)>;

impl GivenSetup {
    /// `setup` to be given to a command.
    ///
    /// # Errors
    /// None that a setup can cause; it is passed on as `serde_json` gives it.
    pub fn of(setup: &Setup) -> serde_json::Result<GivenSetup> {
        serde_json::to_value(setup).map(GivenSetup)
    }

    /// The setup as it is written, whatever circuit it is for.
    ///
    /// # Errors
    /// [`Refusal::Setup`] with all that has something in it that is not known.
    pub fn read(&self) -> Result<Setup, Refusal> {
        self.held_against(None).map_err(refused)
    }

    /// The setup as it is written, with all that is wrong with its kinds on this drawing.
    pub(in super::super) fn read_on(&self, on: &dyn Ground) -> Result<Setup, Refusal> {
        let mut wrong = held(on, &self.kinds(&mut Vec::new()));
        match self.held_against(None) {
            Ok(setup) if wrong.is_empty() => return Ok(setup),
            Ok(_) => {}
            Err(more) => wrong.extend(more),
        }
        Err(refused(wrong))
    }

    /// What it says of what the circuit is, each kind with the id of its device. `None`: something in that is wrong, by itself or on this drawing.
    pub(in super::super) fn basis(&self, on: &dyn Ground) -> Option<Basis> {
        let mut wrong = Vec::new();
        let kinds = self.kinds(&mut wrong);
        let is_right = wrong.is_empty() && held(on, &kinds).is_empty();
        let kinds: Vec<GivenKind> = kinds.into_iter().map(|(_, kind)| kind).collect();
        is_right.then_some(Basis { supply: self.supply().ok()?, kinds: on.held_kinds(&kinds) })
    }

    /// The kinds that read, each with its place. What is wrong with the others goes to `wrong`.
    fn kinds(&self, wrong: &mut Vec<Placed>) -> Vec<(usize, GivenKind)> {
        let word = "kinds";
        let all = match self.0.get(word) {
            None => return Vec::new(),
            Some(Value::Array(all)) => all,
            Some(other) => {
                wrong.push((Place::Kinds, Wrong::Unfit { word, needs: "a list", found: other.to_string() }));
                return Vec::new();
            }
        };
        let mut out: Vec<(usize, GivenKind)> = Vec::new();
        for (i, value) in all.iter().enumerate() {
            match kinds::read(value) {
                Ok(kind) => out.push((i, kind)),
                Err(all) => wrong.extend(all.into_iter().map(|why| (Place::Kind(i), why))),
            }
        }
        out
    }

    /// The setup for this circuit, or all that is wrong with it there.
    pub(in super::super) fn read_for(&self, run: &Run, names: &dyn Names) -> Result<Setup, Refusal> {
        self.held_against(Some((run, names))).map_err(refused)
    }

    /// The supply it has come in.
    pub(in super::super) fn supply(&self) -> Result<Option<Supply>, Wrong> {
        match self.0.get("supply") {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(text)) => {
                ecad_electrical::devices::supply::read(text).map(Some).map_err(|e| Wrong::Supply(format!("it does not read: {e}")))
            }
            Some(other) => Err(Wrong::Unfit { word: "supply", needs: "a text", found: other.to_string() }),
        }
    }

    fn held_against(&self, on: On<'_>) -> Result<Setup, Vec<Placed>> {
        let mut setup = Setup::default();
        let mut wrong: Vec<Placed> = Vec::new();
        let Value::Object(parts) = &self.0 else {
            return Err(vec![(Place::All, Wrong::NoObject(self.0.to_string()))]);
        };
        let stray = parts.keys().filter(|k| !PARTS.contains(&k.as_str()));
        wrong.extend(stray.map(|word| (Place::All, Wrong::Stray(word.clone()))));
        match self.supply() {
            Ok(supply) => setup.supply = supply,
            Err(why) => wrong.push((Place::Supply, why)),
        }
        setup.kinds = self.kinds(&mut wrong).into_iter().map(|(_, kind)| kind).collect();
        match parts.get("breakers") {
            None => {}
            Some(Value::String(word)) => match Breakers::parse(word) {
                Some(breakers) => setup.breakers = Some(breakers),
                None => wrong.push((Place::Breakers, Wrong::Unknown { word: word.clone(), what: "breakers", allowed: Breakers::WORDS })),
            },
            Some(other) => wrong.push((Place::Breakers, Wrong::Unfit { word: "breakers", needs: "a word", found: other.to_string() })),
        }
        setup.start = listed(parts, "start", (Place::Starts, Place::Start), &mut wrong, |value| {
            let step = read_step(Words::of(value)?)?;
            is_a_start(&step)?;
            on.map_or(Ok(()), |(run, names)| plan(&step, run, names).map(|_| ()))?;
            Ok(step)
        });
        match parts.get("figures") {
            None => {}
            Some(Value::Object(figures)) => {
                for (word, value) in figures {
                    match figure(word, value) {
                        Ok((setting, value)) => _ = setup.figures.insert(setting, value),
                        Err(why) => wrong.push((Place::Figures, why)),
                    }
                }
            }
            Some(other) => wrong.push((Place::Figures, Wrong::NoObject(other.to_string()))),
        }
        setup.sensors = listed(parts, "sensors", (Place::Sensors, Place::Sensor), &mut wrong, |value| {
            let follower = follower(value)?;
            on.map_or(Ok(()), |(run, names)| follower.follow(run, names).map(|_| ()))?;
            Ok(follower)
        });
        if wrong.is_empty() { Ok(setup) } else { Err(wrong) }
    }
}

/// All that does not fit the drawing in `kinds`, each told by its place in the setup.
fn held(on: &dyn Ground, kinds: &[(usize, GivenKind)]) -> Vec<Placed> {
    let plain: Vec<GivenKind> = kinds.iter().map(|(_, kind)| kind.clone()).collect();
    let place = |i: usize| kinds.get(i).map_or(i, |(place, _)| *place);
    on.wrong_kinds(&plain).into_iter().map(|(i, why)| (Place::Kind(place(i)), why)).collect()
}

/// Each of a list made by `make`. What is wrong goes to `wrong`, with the place of the list or of the one in it.
fn listed<T>(
    parts: &Map<String, Value>, word: &'static str, (whole, one): (Place, fn(usize) -> Place), wrong: &mut Vec<Placed>,
    make: impl Fn(&Value) -> Result<T, Wrong>,
) -> Vec<T> {
    let all = match parts.get(word) {
        None => return Vec::new(),
        Some(Value::Array(all)) => all,
        Some(other) => {
            wrong.push((whole, Wrong::Unfit { word, needs: "a list", found: other.to_string() }));
            return Vec::new();
        }
    };
    let mut out = Vec::new();
    for (i, value) in all.iter().enumerate() {
        match make(value) {
            Ok(made) => out.push(made),
            Err(why) => wrong.push((one(i), why)),
        }
    }
    out
}

fn figure(word: &str, value: &Value) -> Result<(Setting, f64), Wrong> {
    let setting = Setting::parse(word).ok_or_else(|| Wrong::Unknown { word: word.to_string(), what: "figure", allowed: Setting::WORDS })?;
    let number = value.as_f64().ok_or_else(|| Wrong::Unfit { word: setting.word(), needs: "a number", found: value.to_string() })?;
    Ok((setting, setting.check(number)?))
}

impl JsonSchema for GivenSetup {
    fn schema_name() -> Cow<'static, str> {
        "Setup".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let figure = |setting: &Setting| {
            let (takes, says) = (setting.takes(), format!("{} (as usual: {} {})", setting.means(), plain(setting.usual()), setting.unit()));
            (setting.word().to_string(), json!({"type": "number", "minimum": takes.start(), "maximum": takes.end(), "description": says}))
        };
        let figures: Map<String, Value> = Setting::ALL.iter().map(figure).collect();
        let sensor = |goes: &str, needs: Value| {
            let mut properties = json!({
                "sensor": schema::thing(),
                "sensor_id": schema::id(),
                "follows": schema::thing(),
                "follows_id": schema::id(),
                "after_ms": schema::ms("How long the device runs until the sensor has moved."),
            });
            properties[goes] = needs;
            json!({"type": "object", "properties": properties, "required": ["sensor", "follows", "after_ms", goes], "additionalProperties": false})
        };
        let then = json!({"enum": Goes::WORDS, "description": "Where a sensor with a contact or a switched output goes. When the device stops it goes back at once."});
        let to = json!({"type": "number", "description": "The value a sensor with a signal goes to evenly. When the device stops it goes back to its low end as fast."});
        json_schema!({
            "type": "object",
            "description": "How the circuit begins, beside what is drawn. Leave out what is as usual.",
            "properties": {
                "supply": {
                    "type": "string",
                    "description": "The supply that comes in: `400/230 V 3~ 50 Hz`, `230 V 1~`, `24 V DC`. It stands for the project's incoming \
                        supply; when no line follows that, for the lines that nothing feeds. Left out: what the project says.",
                },
                "kinds": {
                    "type": "array",
                    "description": "What devices are where the drawing does not say it (`unknown` names them), or says it wrong. It comes before \
                        what is drawn. Points are named by their labels on the drawing.",
                    "items": kinds::schema(),
                },
                "breakers": {
                    "enum": Breakers::WORDS,
                    "description": "How every breaker, motor breaker, residual-current device and disconnect stands before `start`. Left out: \
                        on, their default state, as drawn. Fuses are in either way, and buttons and switches at rest.",
                },
                "start": {
                    "type": "array",
                    "description": "How devices stand at the start, as steps that take no time: a breaker `off`, a switch `on` or at a position, \
                        an output `on`, a sensor `set` to a value.",
                    "items": {"oneOf": schema::deeds()},
                },
                "figures": {"type": "object", "properties": figures, "additionalProperties": false},
                "sensors": {
                    "type": "array",
                    "description": "Sensors that follow a device: a flow switch that goes on 2 s after a pump runs, and off when it stands.",
                    "items": {"oneOf": [sensor("then", then), sensor("to", to)]},
                },
            },
            "additionalProperties": false,
        })
    }
}
