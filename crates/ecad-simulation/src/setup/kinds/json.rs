//! A given kind as JSON: one flat object.
//!
//! # Semantics
//! - `symbol` or `device` says what it is for, `is` the kind. What the kind is told stands beside these, each under its word
//!   ([`KindName::takes`]). What is left out is not there.
//! - Points are texts; a number is taken as one. A voltage is `24 V DC` or `230 V AC`.
//! - Reading one says all that is wrong with it, not the first thing alone.

use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
use ecad_model::naming::words::Word;
use ecad_model::objects::devices::reading::decimal;
use ecad_model::objects::devices::{PoleKind, TripCurve};
use ecad_model::objects::plc::AnalogSignal;
use ecad_model::objects::signal_range::SignalRange;
use serde_json::{Map, Value, json};

use super::super::super::held::{Held, Kept};
use super::super::super::model::TimerFunction;
use super::super::super::script::{ID, Words, Wrong, plain, schema as steps};
use super::{GivenKind, GivenWay, KindName, Of, Resets, Role, SIGNAL, Takes, Told, VOLTAGE, WayMoves, unfit};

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

/// One function for `of`, as far as it reads, and what in it does not.
fn function(mut words: Words, of: Of) -> (Option<GivenKind>, Vec<Wrong>) {
    let mut wrong: Vec<Wrong> = Vec::new();
    let is = keep(words.one::<KindName>("is", "kind"), &mut wrong);
    let mut read = GivenKind::new(of, is.unwrap_or(KindName::Passthrough));
    for role in Role::ALL {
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
fn means(is: KindName) -> &'static str {
    match is {
        KindName::Passthrough => "joins its points, always",
        KindName::Disconnect => "opened and closed by hand, never trips: a main switch",
        KindName::Breaker => "opens its own ways on too much current",
        KindName::Fuse => "as a breaker, without a curve",
        KindName::OverloadRelay => "its main poles never open (`moves` never), its trip contacts move `on_trip`",
        KindName::ResidualCurrentDevice => "trips when told, never by itself",
        KindName::Button => "springs back when let go",
        KindName::Switch => "stays until worked again: a selector of two positions, an emergency stop",
        KindName::Selector => "turns through `positions`; each way says what it is `closed_in`",
        KindName::Sensor => "contacts that a test switches",
        KindName::SwitchedSensor => "has a supply; its ways go from its plus (PNP) or its minus (NPN) to its output",
        KindName::Transmitter => "gives a value as a `signal`",
        KindName::Relay => "a coil with contacts",
        KindName::LatchingRelay => "two coils: one sets, one resets",
        KindName::PulseRelay => "changes over each time its coil comes on",
        KindName::Timer => "a coil with contacts that move after its time",
        KindName::SafetyRelay => "its outputs close when its channels and its feedback loop are made and its reset came",
        KindName::PowerSupply => "gives a voltage while it is fed",
        KindName::Lamp => "a load that lights",
        KindName::Motor => "a load that turns",
        KindName::Load => "a load that works: a valve, a heater",
        KindName::Drive => {
            "runs its motor while it is fed, enabled and its safe stop is closed; with no speed a soft starter. Its ways are its ready contacts, or \
             `on_trip` its fault contacts"
        }
        KindName::ShuntRelease => "only in `also` of a breaker: trips it when it has its voltage",
        KindName::UndervoltageRelease => "only in `also` of a breaker: trips it when it has no voltage",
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
    let kinds: Vec<Value> = KindName::ALL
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
    for role in Role::ALL {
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
            Told::Positions => json!({"type": "integer", "minimum": 2, "maximum": 64, "description": needs}),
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
                "items": {"type": "object", "properties": {"is": {"enum": KindName::WORDS}}, "required": ["is"]},
            }),
        };
        put(told.word(), value);
    }
    json!({"type": "object", "properties": properties, "required": ["is"], "additionalProperties": false})
}
