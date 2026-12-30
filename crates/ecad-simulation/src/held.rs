//! A thing as a test and a setup have it: by its name, and by what the project knows it by.
//!
//! # Semantics
//! - **The id counts** when there is one ([`Held::id`]): the thing is found whatever it is called now. An id that nothing in the drawing
//!   has is [`Wrong::Gone`], also where something else has the name.
//! - **Without an id the name is looked up.** Whoever writes a test by hand gives names alone.
//! - [`Held::held`] fills in the id, and the name the thing has now. A name that still leads to the thing stays as it was written: a
//!   wire's number, an address in another style.
//! - A channel is known by its place on its card, whatever number the card counts from.
//! - In a test the id is an object beside the name: `{"device": …}`, with `"part"` for one part of a device and `"input"` or `"output"` for
//!   a channel, `{"wire": …}`, or `{"potential": …}` for a mains.

use std::fmt;

use ecad_model::{DeviceId, PotentialId, WireId};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::model::{Names, Thing};
use super::script::Wrong;

/// A thing by what the project keeps of it, so that it is found again whatever it is called.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kept {
    Device {
        device: DeviceId,
        /// Which part of it, where it is several.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        part: Option<String>,
    },
    /// A channel of a PLC card, by its place there, counted from 0.
    Output {
        device: DeviceId,
        channel: u32,
    },
    Input {
        device: DeviceId,
        channel: u32,
    },
    Wire(WireId),
    /// By the potential of its first line.
    Mains(PotentialId),
}

impl Kept {
    /// The object that stands beside a name.
    pub(super) fn to_value(&self) -> Value {
        match self {
            Kept::Device { device, part: None } => json!({"device": device}),
            Kept::Device { device, part: Some(part) } => json!({"device": device, "part": part}),
            Kept::Output { device, channel } => json!({"device": device, "output": channel}),
            Kept::Input { device, channel } => json!({"device": device, "input": channel}),
            Kept::Wire(wire) => json!({"wire": wire}),
            Kept::Mains(potential) => json!({"potential": potential}),
        }
    }

    /// The id that `value` is. `None`: it is none, or has a word too many.
    pub(super) fn of_value(value: &Value) -> Option<Kept> {
        let words = value.as_object()?;
        let hex = |word: &str| words.get(word)?.as_str();
        let place = |word: &str| words.get(word)?.as_u64().and_then(|n| u32::try_from(n).ok());
        let mut names: Vec<&str> = words.keys().map(String::as_str).collect();
        names.sort_unstable();
        Some(match names.as_slice() {
            ["device"] => Kept::Device { device: DeviceId::parse(hex("device")?)?, part: None },
            ["device", "part"] => Kept::Device { device: DeviceId::parse(hex("device")?)?, part: Some(hex("part")?.to_string()) },
            ["device", "output"] => Kept::Output { device: DeviceId::parse(hex("device")?)?, channel: place("output")? },
            ["device", "input"] => Kept::Input { device: DeviceId::parse(hex("device")?)?, channel: place("input")? },
            ["wire"] => Kept::Wire(WireId::parse(hex("wire")?)?),
            ["potential"] => Kept::Mains(PotentialId::parse(hex("potential")?)?),
            _ => return None,
        })
    }
}

/// An id under a word of a result, as a test has it.
pub(super) mod beside {
    use serde::{Deserializer, Serializer, de};

    use super::*;

    pub(in super::super) fn serialize<S: Serializer>(id: &Option<Kept>, to: S) -> Result<S::Ok, S::Error> {
        id.as_ref().map(Kept::to_value).serialize(to)
    }

    pub(in super::super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Kept>, D::Error> {
        let Some(value) = Option::<Value>::deserialize(from)? else { return Ok(None) };
        Kept::of_value(&value).map(Some).ok_or_else(|| de::Error::custom("this is no id"))
    }
}

/// A name on the drawing, with the id of what it stands for once that is known. It reads as the name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Held<I = Kept> {
    pub name: String,
    /// `None`: it was written by its name alone.
    pub id: Option<I>,
}

/// Nothing was picked for it yet.
impl<I> Default for Held<I> {
    fn default() -> Held<I> {
        Held { name: String::new(), id: None }
    }
}

impl<I> From<&str> for Held<I> {
    fn from(name: &str) -> Held<I> {
        Held { name: name.to_string(), id: None }
    }
}

impl<I> From<String> for Held<I> {
    fn from(name: String) -> Held<I> {
        Held { name, id: None }
    }
}

impl<I> fmt::Display for Held<I> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}

impl<I: PartialEq> Held<I> {
    /// Whether both are written for one thing: by their ids where both have one, else by their names, in which capitals and the spaces
    /// around do not count.
    pub fn is_like(&self, other: &Held<I>) -> bool {
        match (&self.id, &other.id) {
            (Some(own), Some(id)) => own == id,
            (Some(_) | None, None) | (None, Some(_)) => self.name.trim().to_lowercase() == other.name.trim().to_lowercase(),
        }
    }
}

impl Held {
    /// `thing` by its name and its id.
    pub fn of(names: &dyn Names, thing: Thing) -> Held {
        Held { name: names.name(thing), id: names.id(thing) }
    }

    /// Whether nothing was picked for it yet.
    pub fn is_none(&self) -> bool {
        self.id.is_none() && self.name.trim().is_empty()
    }

    /// The thing it stands for.
    ///
    /// # Errors
    /// [`Wrong::NoThing`] when nothing was picked yet, [`Wrong::Gone`] for an id that nothing has, [`Wrong::Name`] for a name alone that nothing has, or more than one thing.
    pub fn thing(&self, names: &dyn Names) -> Result<Thing, Wrong> {
        match &self.id {
            Some(id) => names.with_id(id).ok_or_else(|| Wrong::Gone(self.name.clone())),
            None if self.is_none() => Err(Wrong::NoThing),
            None => names.find(&self.name).ok_or_else(|| Wrong::Name(self.name.clone())),
        }
    }

    /// It with its id, and the name the thing has now. One that stands for nothing stays as it is.
    #[must_use]
    pub fn held(&self, names: &dyn Names) -> Held {
        let Ok(thing) = self.thing(names) else { return self.clone() };
        let now = Held::of(names, thing);
        if names.find(&self.name) == Some(thing) { Held { name: self.name.clone(), ..now } } else { now }
    }
}
