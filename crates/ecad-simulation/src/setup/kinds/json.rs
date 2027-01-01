//! A given kind as JSON: one flat object.
//!
//! # Semantics
//! - `symbol` or `device` says what it is for, `is` the kind. What the kind is told stands beside these, each under its word
//!   ([`FunctionKind::takes`]). What is left out is not there.
//! - Points are texts; a number is taken as one. A voltage is `24 V DC` or `230 V AC`.
//! - Reading one says all that is wrong with it, not the first thing alone.

use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
use ecad_model::naming::words::Word;
use ecad_model::objects::devices::reading::decimal;
use ecad_model::objects::devices::{PoleKind, TripCurve};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::objects::signal_range::SignalRange;
use schemars::Schema;
use serde_json::{Map, Value, json};

use super::super::super::held::{Held, Kept};
use super::super::super::script::{ID, Words, Wrong, plain, schema as steps};
use super::{Asks, FunctionKind, GivenKind, GivenWay, Of, PointUse, Resets, SIGNAL, Takes, Told, VOLTAGE, WayMoves, unfit};
use ecad_model::objects::behaviour::TimerFunction;

/// The form that `value` is.
///
/// # Errors
/// All that is wrong with it by itself.
pub(in super::super) fn read(value: &Value) -> Result<GivenKind, Vec<Wrong>> {
    let mut words = Words::of(value).map_err(|why| vec![why])?;
    let mut wrong: Vec<Wrong> = Vec::new();
    let of = keep(of(&mut words), &mut wrong).unwrap_or_else(|| Of::Device("".into()));
    let mut also: Vec<GivenKind> = Vec::new();
    match words.take(Told::Also.word()) {
        None => {}
        Some(Value::Array(all)) => {
            for (place, value) in all.iter().enumerate() {
                let (function, of_it) = match Words::of(value) {
                    Ok(words) => function(words, of.clone()),
                    Err(why) => (None, vec![why]),
                };
                also.extend(function);
                wrong.extend(of_it.into_iter().map(|why| Wrong::InAlso { place, why: Box::new(why) }));
            }
        }
        Some(other) => wrong.push(unfit(Told::Also.word(), Takes::Told(Told::Also).needs(), other)),
    }
    let (read, of_it) = function(words, of);
    wrong.extend(of_it);
    let read = read.map(|read| GivenKind { also, ..read });
    match read {
        // What it lacks is known only when all of it reads.
        Some(read) if wrong.is_empty() => {
            let wrong = read.wrong();
            if wrong.is_empty() { Ok(read) } else { Err(wrong) }
        }
        Some(_) | None => Err(wrong),
    }
}

/// The form `words` for `of`, which it does not name itself.
///
/// # Errors
/// All that is wrong with it by itself.
pub(in super::super::super) fn read_form(of: &Of, words: Map<String, Value>) -> Result<GivenKind, Vec<Wrong>> {
    read(&for_what(of, words)?)
}

/// The same of a device, which says a kind and figures alone: nothing is missing in it. One with no kind is read as one of kind `now`.
///
/// # Errors
/// All in it that does not read.
pub(in super::super::super) fn read_said(of: &Of, mut words: Map<String, Value>, now: FunctionKind) -> Result<GivenKind, Vec<Wrong>> {
    words.entry("is").or_insert_with(|| now.word().into());
    let mut words = Words::of(&for_what(of, words)?).map_err(|why| vec![why])?;
    let mut wrong: Vec<Wrong> = Vec::new();
    // What it is for was put there just now.
    _ = self::of(&mut words);
    let mut also: Vec<GivenKind> = Vec::new();
    match words.take(Told::Also.word()) {
        None => {}
        Some(Value::Array(all)) => {
            for (place, value) in all.iter().enumerate() {
                let (read, of_it) = Words::of(value).map_or_else(|why| (None, vec![why]), |words| function(words, of.clone()));
                also.extend(read);
                wrong.extend(of_it.into_iter().map(|why| Wrong::InAlso { place, why: Box::new(why) }));
            }
        }
        Some(other) => wrong.push(unfit(Told::Also.word(), Takes::Told(Told::Also).needs(), other)),
    }
    let (read, of_it) = function(words, of.clone());
    wrong.extend(of_it);
    match read {
        Some(read) if wrong.is_empty() => Ok(GivenKind { also, ..read }),
        Some(_) | None => Err(wrong),
    }
}

/// `words` with what they are for.
fn for_what(of: &Of, mut words: Map<String, Value>) -> Result<Value, Vec<Wrong>> {
    if let Some(word) = ["symbol", "device", "id"].into_iter().find(|word| words.contains_key(*word)) {
        return Err(vec![Wrong::Stray(word.to_string())]);
    }
    let (word, name) = match of {
        Of::Symbol(name) => ("symbol", name),
        Of::Device(held) => ("device", &held.name),
    };
    words.insert(word.into(), name.as_str().into());
    Ok(Value::Object(words))
}

/// What a kind looks like where what it is for is said beside it.
pub(in super::super::super) fn form_schema() -> Schema {
    let mut schema = schema();
    if let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        ["symbol", "device", "id"].iter().for_each(|word| _ = properties.remove(*word));
    }
    if let Some(form) = schema.as_object_mut() {
        form.remove("required");
    }
    schema.try_into().unwrap_or_default()
}

/// One function for `of`, as far as it reads, and what in it does not.
fn function(mut words: Words, of: Of) -> (Option<GivenKind>, Vec<Wrong>) {
    let mut wrong: Vec<Wrong> = Vec::new();
    let is = keep(words.one::<FunctionKind>("is", "kind"), &mut wrong);
    let mut read = GivenKind::new(of, is.unwrap_or(FunctionKind::Passthrough));
    for role in PointUse::ALL {
        if let Some(value) = words.take(role.word()) {
            read.points.extend(keep(points(role.word(), &value), &mut wrong).map(|points| (*role, points)));
        }
    }
    // Of a further function `also` stays, and is refused as a word that does not belong there.
    for told in Told::ALL.iter().filter(|told| **told != Told::Also) {
        if let Some(value) = words.take(told.word()) {
            _ = keep(tell(&mut read, *told, &value), &mut wrong);
        }
    }
    wrong.extend(words.strays());
    (is.map(|_| read), wrong)
}

fn keep<T>(read: Result<T, Wrong>, wrong: &mut Vec<Wrong>) -> Option<T> {
    read.map_err(|why| wrong.push(why)).ok()
}

fn of(words: &mut Words) -> Result<Of, Wrong> {
    match (words.has("symbol"), words.has("device")) {
        (true, true) => {
            words.take("symbol");
            words.take("device");
            Err(Wrong::OneOf { one: "symbol", other: "device" })
        }
        (true, false) => words.text("symbol", "the name of a symbol").map(Of::Symbol),
        (false, _) => {
            let name = words.text("device", "the name of a device, or \"symbol\" with that of a symbol");
            let id = match words.take("id") {
                None => None,
                Some(value) => match Kept::of_value(&value) {
                    Some(Kept::Device { device, part: None }) => Some(device),
                    Some(Kept::Device { part: Some(_), .. } | Kept::Output { .. } | Kept::Input { .. } | Kept::Wire(_) | Kept::Mains(_)) | None => {
                        return Err(unfit("id", ID, value));
                    }
                },
            };
            Ok(Of::Device(Held { name: name?, id }))
        }
    }
}

fn point(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.trim().to_string()).filter(|t| !t.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    }
}

fn points(word: &'static str, value: &Value) -> Result<Vec<String>, Wrong> {
    let all = value.as_array().and_then(|all| all.iter().map(point).collect::<Option<Vec<String>>>());
    all.ok_or_else(|| unfit(word, "a list of points, as they are labelled", value))
}

fn groups(word: &'static str, value: &Value) -> Result<Vec<Vec<String>>, Wrong> {
    let all = value.as_array().ok_or_else(|| unfit(word, "a list of lists of points", value))?;
    all.iter().map(|group| points(word, group)).collect()
}

fn way(value: &Value) -> Result<GivenWay, Wrong> {
    let mut words = Words::of(value)?;
    let pole = words.one::<PoleKind>("pole", "contact")?;
    let ends = words.take("points").ok_or(Wrong::Missing { word: "points", needs: "the points of the contact" })?;
    let power = match words.take("power") {
        None => false,
        Some(Value::Bool(power)) => power,
        Some(other) => return Err(unfit("power", "true or false", other)),
    };
    let moves = if words.has("moves") { words.one::<WayMoves>("moves", "movement")? } else { WayMoves::WithDevice };
    let closed_in = match words.take("closed_in") {
        None => Vec::new(),
        Some(value) => {
            let all = value.as_array().and_then(|all| all.iter().map(|n| u32::try_from(n.as_u64()?).ok()).collect());
            all.ok_or_else(|| unfit("closed_in", "a list of positions, counted from 0", &value))?
        }
    };
    let made = GivenWay { pole, points: points("points", &ends)?, power, moves, closed_in };
    words.end().map(|()| made)
}

/// A voltage as `24 V DC` or `230 V AC`.
fn voltage(text: &str) -> Option<RatedVoltage> {
    let text = text.trim().to_ascii_uppercase();
    let (size, current) = match (text.strip_suffix("DC"), text.strip_suffix("AC")) {
        (Some(size), _) => (size, Current::Dc),
        (None, Some(size)) => (size, Current::Ac),
        (None, None) => return None,
    };
    let size = size.trim_end();
    Some(RatedVoltage { volts: Volts(decimal(size.strip_suffix('V')?)?), current })
}

/// Puts what `value` says of `told` into `kind`.
fn tell(kind: &mut GivenKind, told: Told, value: &Value) -> Result<(), Wrong> {
    let no = || unfit(told.word(), Takes::Told(told).needs(), value);
    let text = || value.as_str().ok_or_else(no);
    let whole = || value.as_u64().and_then(|n| u32::try_from(n).ok()).ok_or_else(no);
    match told {
        Told::Ways => {
            // An empty list is as good as none.
            kind.ways = value.as_array().ok_or_else(no)?.iter().map(way).collect::<Result<_, _>>()?;
        }
        Told::Joins => kind.joins = groups(told.word(), value)?,
        Told::Channels => kind.channels = groups(told.word(), value)?,
        Told::Voltage => kind.voltage = Some(voltage(text()?).ok_or_else(|| unfit(told.word(), VOLTAGE, value))?),
        Told::Gives => kind.gives = Some(voltage(text()?).ok_or_else(|| unfit(told.word(), VOLTAGE, value))?),
        Told::Amps => kind.amps = Some(value.as_f64().ok_or_else(no)?),
        Told::Watts => kind.watts = Some(value.as_f64().ok_or_else(no)?),
        Told::RatedAmps => kind.rated_amps = Some(value.as_f64().ok_or_else(no)?),
        Told::Curve => kind.curve = Some(one_of::<TripCurve>(text()?, "curve")?),
        Told::Positions => kind.positions = Some(whole()?),
        Told::PositionNames => {
            let all = value.as_array().and_then(|all| all.iter().map(point).collect::<Option<Vec<String>>>());
            kind.position_names = all.ok_or_else(no)?;
            // As many as have names, where nothing else is said.
            kind.positions = kind.positions.or(u32::try_from(kind.position_names.len()).ok());
        }
        Told::Rest => kind.rest = Some(whole()?),
        Told::Springs => kind.springs = Some(serde_json::from_value(value.clone()).map_err(|_| no())?),
        Told::Timing => kind.timing = Some(one_of::<TimerFunction>(text()?, "timing")?),
        Told::TimeMs => kind.time_ms = Some(whole()?),
        Told::Resets => kind.resets = Some(one_of::<Resets>(text()?, "way to reset")?),
        Told::Signal => {
            let signal = AnalogSignal::parse(text()?).filter(|s| AnalogSignal::LISTED.contains(s));
            kind.signal = Some(signal.ok_or_else(|| unfit(told.word(), SIGNAL, value))?);
        }
        Told::Range => kind.range = Some(SignalRange::parse(text()?).map_err(|_| no())?),
        Told::SpeedPercent => kind.speed_percent = Some(value.as_f64().ok_or_else(no)?),
        Told::UpMs => kind.up_ms = Some(whole()?),
        Told::DownMs => kind.down_ms = Some(whole()?),
        Told::Also => return Err(no()),
    }
    Ok(())
}

fn one_of<W: Word>(text: &str, what: &'static str) -> Result<W, Wrong> {
    W::parse(text).ok_or(Wrong::Unknown { word: text.to_string(), what, allowed: W::WORDS })
}

impl GivenWay {
    fn to_value(&self) -> Value {
        let mut out = Map::new();
        out.insert("pole".into(), self.pole.word().into());
        out.insert("points".into(), json!(self.points));
        if self.power {
            out.insert("power".into(), true.into());
        }
        if self.moves != WayMoves::WithDevice {
            out.insert("moves".into(), self.moves.word().into());
        }
        if !self.closed_in.is_empty() {
            out.insert("closed_in".into(), json!(self.closed_in));
        }
        Value::Object(out)
    }
}

impl GivenKind {
    /// It as JSON, without what is not filled in: as it is given back in the `kinds` of a setup.
    pub fn to_value(&self) -> Value {
        let mut out = Map::new();
        match &self.of {
            Of::Symbol(name) => _ = out.insert("symbol".into(), name.as_str().into()),
            Of::Device(held) => {
                out.insert("device".into(), held.name.as_str().into());
                out.extend(held.id.map(|device| ("id".to_string(), Kept::Device { device, part: None }.to_value())));
            }
        }
        out.extend(self.function());
        Value::Object(out)
    }

    /// Without what it is for.
    fn function(&self) -> Map<String, Value> {
        let mut out = Map::new();
        out.insert("is".into(), self.is.word().into());
        out.extend(self.points.iter().map(|(role, points)| (role.word().to_string(), json!(points))));
        for told in Told::ALL.iter().filter(|told| self.has(Takes::Told(**told))) {
            let value = match told {
                Told::Ways => self.ways.iter().map(GivenWay::to_value).collect(),
                Told::Joins => json!(self.joins),
                Told::Channels => json!(self.channels),
                Told::Voltage => self.voltage.map(|v| v.to_string()).into(),
                Told::Gives => self.gives.map(|v| v.to_string()).into(),
                Told::Amps => self.amps.map_or(Value::Null, plain),
                Told::Watts => self.watts.map_or(Value::Null, plain),
                Told::RatedAmps => self.rated_amps.map_or(Value::Null, plain),
                Told::Curve => self.curve.map(Word::word).into(),
                Told::Positions => self.positions.into(),
                Told::PositionNames => json!(self.position_names),
                Told::Rest => self.rest.into(),
                Told::Springs => json!(self.springs),
                Told::Timing => self.timing.map(Word::word).into(),
                Told::TimeMs => self.time_ms.into(),
                Told::Resets => self.resets.map(Word::word).into(),
                Told::Signal => self.signal.as_ref().map(|s| s.label().to_string()).into(),
                Told::Range => self.range.as_ref().map(SignalRange::text).into(),
                Told::SpeedPercent => self.speed_percent.map_or(Value::Null, plain),
                Told::UpMs => self.up_ms.into(),
                Told::DownMs => self.down_ms.into(),
                Told::Also => self.also.iter().map(|also| Value::Object(also.function())).collect(),
            };
            out.insert(told.word().into(), value);
        }
        out
    }
}

/// What a kind is, for whoever picks one.
fn means(is: FunctionKind) -> &'static str {
    match is {
        FunctionKind::Passthrough => "joins its points, always",
        FunctionKind::Disconnect => "opened and closed by hand, never trips: a main switch",
        FunctionKind::Breaker => "opens its own ways on too much current",
        FunctionKind::Fuse => "as a breaker, without a curve",
        FunctionKind::OverloadRelay => "its main poles never open (`moves` never), its trip contacts move `on_trip`",
        FunctionKind::ResidualCurrentDevice => "trips when told, never by itself",
        FunctionKind::Button => "springs back when let go",
        FunctionKind::Switch => "stays until worked again: a selector of two positions, an emergency stop",
        FunctionKind::Selector => "turns through `positions`; each way says what it is `closed_in`, and `springs` where it goes back by itself",
        FunctionKind::Sensor => "contacts that a test switches",
        FunctionKind::SwitchedSensor => "has a supply; its ways go from its plus (PNP) or its minus (NPN) to its output",
        FunctionKind::Transmitter => "gives a value as a `signal`",
        FunctionKind::Relay => "a coil with contacts",
        FunctionKind::LatchingRelay => "two coils: one sets, one resets",
        FunctionKind::PulseRelay => "changes over each time its coil comes on",
        FunctionKind::Timer => "a coil with contacts that move after its time",
        FunctionKind::SafetyRelay => "its outputs close when its channels and its feedback loop are made and its reset came",
        FunctionKind::PowerSupply => "gives a voltage while it is fed",
        FunctionKind::Lamp => "a load that lights",
        FunctionKind::Motor => "a load that turns",
        FunctionKind::Load => "a load that works: a valve, a heater",
        FunctionKind::Drive => {
            "runs its motor while it is fed, enabled and its safe stop is closed; with no speed a soft starter. Its ways are its ready contacts, or \
             `on_trip` its fault contacts"
        }
        FunctionKind::ShuntRelease => "only in `also` of a breaker: trips it when it has its voltage",
        FunctionKind::UndervoltageRelease => "only in `also` of a breaker: trips it when it has no voltage",
    }
}

/// What a given kind looks like.
pub(in super::super) fn schema() -> Value {
    let points = |says: &str| json!({"type": "array", "items": {"type": "string"}, "description": says});
    let mut properties = Map::new();
    let mut put = |word: &str, value: Value| _ = properties.insert(word.to_string(), value);
    put("symbol", json!({"type": "string", "description": "For every device drawn with this symbol, by its name in `kinds` of the answer."}));
    put(
        "device",
        json!({"type": "string", "description": "For one device, by its name `-K3`; it comes before its symbol. One of the two is given."}),
    );
    put("id", steps::id());
    let kinds: Vec<Value> = FunctionKind::ALL
        .iter()
        .map(|is| {
            let takes = is.takes();
            let listed = |all: &[Takes]| all.iter().map(|t| format!("`{}`", t.word())).collect::<Vec<_>>().join(", ");
            let must = if takes.must.is_empty() { String::new() } else { format!(" Needs {}.", listed(takes.must)) };
            let may = if takes.may.is_empty() { String::new() } else { format!(" Takes {}.", listed(takes.may)) };
            json!({"const": is.word(), "description": format!("{}.{must}{may}", means(*is))})
        })
        .collect();
    put("is", json!({"type": "string", "oneOf": kinds}));
    for role in PointUse::ALL {
        put(role.word(), points(&format!("By their labels: {}.", Takes::Points(*role).needs())));
    }
    let above = |says: &str| json!({"type": "number", "exclusiveMinimum": 0, "description": says});
    for told in Told::ALL {
        let needs = Takes::Told(*told).needs();
        let groups = || json!({"type": "array", "items": {"type": "array", "items": {"type": "string"}}, "description": needs});
        let value = match told {
            Told::Ways => json!({
                "type": "array",
                "description": "Its contacts and poles. Left out: those the drawing shows with built-in symbols.",
                "items": {
                    "type": "object",
                    "properties": {
                        "pole": {"enum": PoleKind::WORDS, "description": "Open at rest, closed at rest, or a change-over."},
                        "points": points("Its two points; of a change-over the common, the closed side and the open side."),
                        "power": {"type": "boolean", "description": "A main pole (default false)."},
                        "moves": {"enum": WayMoves::WORDS, "description": "Left out: with its device, at once."},
                        "closed_in": {"type": "array", "items": {"type": "integer", "minimum": 0}, "description": "Of a selector: its positions, from 0."},
                    },
                    "required": ["pole", "points"],
                    "additionalProperties": false,
                },
            }),
            Told::Joins | Told::Channels => groups(),
            Told::Voltage => json!({"type": "string", "description": "What it is made for: `24 V DC` or `230 V AC`. Left out: any."}),
            Told::Gives => json!({"type": "string", "description": "What it gives: `24 V DC` or `230 V AC`."}),
            Told::Amps => above("What it draws, in A. Or give `watts`."),
            Told::Watts => above("What it draws, in W. Or give `amps`."),
            Told::RatedAmps => above("What a breaker is made or set for, or the most a power supply gives, in A."),
            Told::Curve => json!({"enum": TripCurve::WORDS, "description": "Left out: it trips only after a time."}),
            Told::Positions => {
                json!({"type": "integer", "minimum": 2, "maximum": 64, "description": "How many positions it has. Left out: as many as have names."})
            }
            Told::PositionNames => json!({"type": "array", "items": {"type": "string", "maxLength": 12}, "description": needs}),
            Told::Rest => json!({"type": "integer", "minimum": 0, "description": format!("{needs}. Left out: the lowest it stays in.")}),
            Told::Springs => json!({
                "description": "Of a selector: the positions it goes back from when it is let go, each `to` one it stays in, or `all_stay` over a \
                    symbol that springs. Left out: as its symbol, its part and the device say.",
                "oneOf": [
                    {"const": "all_stay"},
                    {
                        "type": "array",
                        "minItems": 1,
                        "items": {
                            "type": "object",
                            "properties": {"from": {"type": "integer", "minimum": 0}, "to": {"type": "integer", "minimum": 0}},
                            "required": ["from", "to"],
                            "additionalProperties": false,
                        },
                    },
                ],
            }),
            Told::Timing => json!({"enum": TimerFunction::WORDS}),
            Told::TimeMs => steps::ms("Of a timer, or of the delayed outputs of a safety relay."),
            Told::Resets => json!({"enum": Resets::WORDS, "description": "Left out: by_hand_let_go."}),
            Told::Signal | Told::Range => json!({"type": "string", "description": needs}),
            Told::SpeedPercent => json!({
                "type": "number", "exclusiveMinimum": 0, "maximum": 100, "description": "Of a drive with no signal for its speed. Left out: 100.",
            }),
            Told::UpMs => steps::ms("Of a drive, to its full speed."),
            Told::DownMs => steps::ms("Of a drive, from its full speed to a stand."),
            Told::Also => json!({
                "type": "array",
                "description": "The further functions of the same device: the lamp in a button, the release in a breaker, the lock of a guard \
                    switch. Each is a kind as this one, with its own points and ways, without `symbol`, `device` and `also`.",
                "items": {"type": "object", "properties": {"is": {"enum": FunctionKind::WORDS}}, "required": ["is"]},
            }),
        };
        put(told.word(), value);
    }
    json!({"type": "object", "properties": properties, "required": ["is"], "additionalProperties": false})
}
