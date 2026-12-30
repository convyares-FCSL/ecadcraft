//! What a test looks like, as a JSON schema: enough to write one from it alone.
//!
//! # Semantics
//! - Every kind of step is a shape of its own, with what it does. The words are those the reader takes
//!   ([`Word::WORDS`]), so that the two cannot differ.

use std::borrow::Cow;

use ecad_model::naming::words::Word;
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde_json::{Value, json};

use super::super::run::Fault;
use super::super::setup::GivenSetup;
use super::json::Do;
use super::{Is, MOST_REPEATS, MOST_TESTS, Measure, Script, TestSet};

/// What an action does, and to what.
fn does(action: Do) -> &'static str {
    match action {
        Do::On => {
            "Switches it on: a breaker (also one that tripped), a disconnect, a switch that stays, an output of a PLC (to 1). A button is held, \
             a sensor senses something, a supply is given back."
        }
        Do::Off => "Switches it off: the opposite of `on`.",
        Do::Press => "Presses a button and holds it until `let_go`. A switch that stays goes over to its other position.",
        Do::LetGo => "Lets a button go.",
        Do::Trip => "Trips a breaker, a fuse or an overload relay.",
        Do::Reset => "Resets what tripped. An overload relay is as before then; a breaker is off, and `on` switches it on.",
        Do::Turn => "Turns a switch that has positions.",
        Do::Cut => "Cuts a wire.",
        Do::Mend => "Mends a wire that was cut, or a device or an analogue output that failed or broke.",
        Do::Lose => "Takes away a mains or the output of a power supply.",
        Do::GiveBack => "Gives back what was lost, or a supply that shut down.",
        Do::Fail => "Makes a fault in a device, until `mend`.",
        Do::Force => {
            "Has an input of a PLC read 1 or 0, or an analogue one a value in the unit of its signal, whatever it has; null has it read what it \
             has again."
        }
        Do::Set => {
            "Sets what a sensor with a signal senses, in the unit of its measuring range (else of its signal), or an analogue output, in mA or V. \
             Both begin at their low end."
        }
        Do::Ramp => "As `set`, evenly from where it is to the value over some time.",
    }
}

fn fault(fault: Fault) -> &'static str {
    match fault {
        Fault::Welded => "Of a contactor or a relay: once pulled in, its contacts never let go.",
        Fault::CoilStuck => "Of a contactor or a relay: its contacts stay where they are.",
        Fault::Jammed => "Of a motor, which then draws six times its current, or a valve.",
        Fault::BurntOut => "Of a lamp, a motor or another load: it draws nothing any more.",
        Fault::Under => {
            "Of a sensor with a signal or an analogue output: 3.5 mA of 4 to 20. A thermometer is shorted. Not of a signal that begins at 0."
        }
        Fault::Over => "Of the same: 22 mA of 4 to 20, 11 V of 0 to 10. A thermometer is broken.",
    }
}

fn stands(is: Is) -> &'static str {
    match is {
        Is::On => "Switched on, pulled in, lit, working or turning; an output or an input is 1; a wire has a voltage; a mains is there.",
        Is::Off => "None of that, also when it tripped or broke.",
        Is::Tripped => "Of a breaker, a fuse, an overload relay, or a supply that shut down.",
        Is::Broken => "Broken or burnt out; of a wire: cut.",
        Is::Jammed => "Of a motor or a valve.",
        Is::Forward => "Of a motor.",
        Is::Backward => "Of a motor.",
        Is::UnderRange => "Of an analogue input: it reads less than its range has, or a thermometer that is shorted.",
        Is::OverRange => "Of an analogue input: it reads more than its range has, or a thermometer that is broken.",
        Is::NoNotice => "Nothing is wrong with it at that moment.",
    }
}

fn figure(of: Measure) -> &'static str {
    match of {
        Measure::Amps => "What it draws, gives or carries.",
        Measure::Volts => "Between its two points, the highest of three phases; of a wire or a mains, against the return.",
        Measure::Speed => "Of a motor, in percent of its full speed.",
        Measure::Value => {
            "What a sensor with a signal or an analogue output gives, or an analogue input reads, in the unit it has there. The same as no `of`."
        }
    }
}

/// The words of a closed set, each with what it means.
fn words<W: Word>(means: fn(W) -> &'static str, wanted: impl Fn(&W) -> bool) -> Value {
    let words: Vec<Value> = W::ALL.iter().filter(|w| wanted(w)).map(|w| json!({"const": w.word(), "description": means(*w)})).collect();
    json!({"type": "string", "oneOf": words})
}

/// A step with these words, `needed` ones and others.
fn step(says: &str, properties: Value, needed: &[&str]) -> Value {
    json!({"type": "object", "description": says, "properties": properties, "required": needed, "additionalProperties": false})
}

/// An action that takes more than the name of a thing.
fn action(of: Do, word: &str, takes: Value) -> Value {
    let properties = json!({"do": {"const": of.word()}, "what": thing(), "id": id(), word: takes});
    step(does(of), properties, &["do", "what", word])
}

pub(in super::super) fn thing() -> Value {
    json!({"type": "string", "description": "A thing by its name on the drawing: a device `-K1`, a part of one `-X1:4`, a channel of a PLC \
        `%I0.0` or `-A1:DI0`, a wire by its two ends `-Q1:2 to -K1:1` or by its number, a mains by its first line `L1`."})
}

/// The id beside a name.
pub(in super::super) fn id() -> Value {
    let hex = |of: &str| json!({"type": "string", "pattern": "^[0-9a-fA-F]{32}$", "description": of});
    let place = |of: &str| json!({"type": "integer", "minimum": 0, "description": format!("Of {of} of a PLC card, its place there, from 0.")});
    json!({
        "type": "object",
        "description": "What the project knows the thing by, as the program writes it: it is found by that, whatever it is called now. Leave it \
            out in a test you write, and the thing is found by its name. An id that is not in the drawing is refused.",
        "properties": {
            "device": hex("A device."),
            "part": {"type": "string", "description": "One part of it."},
            "input": place("an input"),
            "output": place("an output"),
            "wire": hex("A wire."),
            "potential": hex("A mains, by its first line."),
        },
        "additionalProperties": false,
    })
}

pub(in super::super) fn ms(says: &str) -> Value {
    json!({"type": "integer", "minimum": 0, "maximum": u32::MAX, "description": says})
}

/// What a figure is in.
const FIGURE: &str = "In A, V or percent, as `of` says; without `of` in the unit of the thing's value.";

/// A check that expects what `properties` say.
fn check(says: &str, properties: [(&str, Value); 2], needed: &[&str]) -> Value {
    let mut all = json!({
        "check": thing(),
        "id": id(),
        "within_ms": ms("It has so many milliseconds to come true. Left out: it is to be true at once."),
        "for_ms": ms("It is to stay true for so many milliseconds."),
    });
    for (word, value) in properties {
        if !value.is_null() {
            all[word] = value;
        }
    }
    step(says, all, needed)
}

fn value() -> Value {
    json!({"type": "number", "description": "The value, in the unit it has on the drawing."})
}

/// Every step that does something and takes no time.
pub(in super::super) fn deeds() -> Vec<Value> {
    let plain = |action: &Do| !matches!(action, Do::Turn | Do::Fail | Do::Force | Do::Set | Do::Ramp);
    vec![
        step("Does something to a thing.", json!({"do": words(does, plain), "what": thing(), "id": id()}), &["do", "what"]),
        action(Do::Turn, "to", json!({"type": "integer", "minimum": 0, "description": "The position, counted from 0."})),
        action(Do::Fail, "fault", words(fault, |_| true)),
        action(Do::Force, "to", json!({"oneOf": [value(), {"const": null}]})),
        action(Do::Set, "to", value()),
    ]
}

/// Every step of a test.
fn steps() -> Vec<Value> {
    let ramp =
        json!({"do": {"const": Do::Ramp.word()}, "what": thing(), "id": id(), "to": value(), "over_ms": ms("How long it takes, in milliseconds.")});
    let of = || ("of", words(figure, |_| true));
    let than = |says: &str| json!({"type": "number", "description": says});
    let mut steps = deeds();
    steps.extend([
        step(does(Do::Ramp), ramp, &["do", "what", "to", "over_ms"]),
        step("Lets time pass.", json!({"wait_ms": ms("In milliseconds of the circuit's own time.")}), &["wait_ms"]),
        check("Looks how a thing stands.", [("is", words(stands, |_| true)), ("of", Value::Null)], &["check", "is"]),
        check("Looks whether a figure is above a value.", [("above", than(FIGURE)), of()], &["check", "above"]),
        check("Looks whether a figure is below a value.", [("below", than(FIGURE)), of()], &["check", "below"]),
    ]);
    for step in &mut steps {
        step["properties"]["note"] = json!({"type": "string", "description": "What it is for: given back with what came of it."});
    }
    steps
}

/// The words of a test but for its format.
fn test(generator: &mut SchemaGenerator) -> Value {
    json!({
        "test": {"type": "string", "description": "The name of the test."},
        "notes": {"type": ["string", "null"], "description": "What it is for."},
        "repeat": {
            "type": "integer",
            "minimum": 1,
            "maximum": MOST_REPEATS,
            "description": "How many times the steps are gone through (default 1). The circuit goes on from where it stands.",
        },
        "setup": generator.subschema_for::<GivenSetup>(),
        "steps": {"type": "array", "items": {"oneOf": steps()}},
    })
}

impl JsonSchema for Script {
    fn schema_name() -> Cow<'static, str> {
        "Test".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut properties = test(generator);
        properties["format"] = json!({"const": "ecad-test/1"});
        json_schema!({
            "type": "object",
            "description": "A test of a circuit: steps that do something, wait or check, one after the other. It begins with the circuit as \
                drawn, breakers on and nothing pressed, or as its setup has it, and stops at the first step that fails.",
            "properties": properties,
            "required": ["format", "test", "steps"],
            "additionalProperties": false,
        })
    }
}

impl JsonSchema for TestSet {
    fn schema_name() -> Cow<'static, str> {
        "Tests".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "object",
            "description": "Several tests of a circuit. Each begins anew, and one that fails does not stop the rest.",
            "properties": {
                "format": {"const": "ecad-tests/1"},
                "setup": generator.subschema_for::<GivenSetup>(),
                "tests": {
                    "type": "array",
                    "maxItems": MOST_TESTS,
                    "description": "Each as a test of its own, but for the format. No two have the same name. What the setup of one says \
                        comes before that of them all.",
                    "items": {"allOf": [generator.subschema_for::<Script>()]},
                },
            },
            "required": ["format", "tests"],
            "additionalProperties": false,
        })
    }
}
