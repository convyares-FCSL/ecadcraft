//! A channel's points: which connection points one channel has for how it is wired, as data.
//!
//! # Semantics
//! - A [`Wiring`] lists one channel's points (roles), in the order its cell draws them: the built-in ones are
//!   `defaults/plc_slots.toml`, read as typed records.
//! - A channel is wired as its signal says ([`Wiring::of`]): each channel of a slot its own way.
//! - A channel cell draws exactly the points of the wiring it declares ([`cell_points`]), one step of the slot's grid
//!   apart ([`POINT_PITCH`]). A signal with no cell of its own (a position or a measurement) has no wiring here.
//! - Not here: pins (the slot's pin layout, [`crate::plc::channels::pins_for`]) and the cells'
//!   marks ([`crate::symbols`]).

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::objects::plc::{AnalogSensor, ChannelKind, Signal};
use ecad_model::{ChannelRole, DeviceId, Document};
use serde::Deserialize;

use crate::symbols::StarterKey;

/// The grid of every slot, mm: from one terminal to the next, a channel's, a common or a supply. It is a whole number of
/// snap steps, so the wires of every slot line up.
pub const POINT_PITCH: f64 = 20.0;

/// The built-in data's text.
pub const DATA_TEXT: &str = include_str!("../../defaults/plc_slots.toml");

/// How one channel is wired: which points it has, and so which cell draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Wiring {
    Di,
    Dq,
    /// A current or a voltage in.
    Ai,
    /// A resistance thermometer.
    Rtd,
    Thermocouple,
    Ao,
    Iol,
}

impl Wiring {
    pub const ALL: [Wiring; 7] = [Wiring::Di, Wiring::Dq, Wiring::Ai, Wiring::Rtd, Wiring::Thermocouple, Wiring::Ao, Wiring::Iol];

    /// How a channel that carries `signal` is wired; `None` for a signal no cell draws.
    pub fn of(signal: &Signal) -> Option<Wiring> {
        Some(match signal {
            Signal::DigitalIn(_) => Wiring::Di,
            Signal::DigitalOut(_) => Wiring::Dq,
            Signal::AnalogIn(s) => match s.sensor() {
                AnalogSensor::Electrical => Wiring::Ai,
                AnalogSensor::Rtd => Wiring::Rtd,
                AnalogSensor::Thermocouple => Wiring::Thermocouple,
            },
            Signal::AnalogOut(_) => Wiring::Ao,
            Signal::IoLink => Wiring::Iol,
            Signal::Position(_) | Signal::Measurement(_) => return None,
        })
    }

    /// Its word in the data.
    pub fn word(self) -> &'static str {
        match self {
            Wiring::Di => "di",
            Wiring::Dq => "dq",
            Wiring::Ai => "ai",
            Wiring::Rtd => "rtd",
            Wiring::Thermocouple => "thermocouple",
            Wiring::Ao => "ao",
            Wiring::Iol => "iol",
        }
    }

    /// Its channels, as a sentence says them (`an RTD channel`).
    pub fn noun(self) -> &'static str {
        match self {
            Wiring::Di => "a DI channel",
            Wiring::Dq => "a DQ channel",
            Wiring::Ai => "an AI channel",
            Wiring::Rtd => "an RTD channel",
            Wiring::Thermocouple => "a thermocouple channel",
            Wiring::Ao => "an AO channel",
            Wiring::Iol => "an IO-Link port",
        }
    }

    /// The cell that draws it, as a sentence says it (`an RTD cell`).
    pub fn cell_noun(self) -> &'static str {
        match self {
            Wiring::Di => "a DI cell",
            Wiring::Dq => "a DQ cell",
            Wiring::Ai => "an AI cell",
            Wiring::Rtd => "an RTD cell",
            Wiring::Thermocouple => "a thermocouple cell",
            Wiring::Ao => "an AO cell",
            Wiring::Iol => "an IO-Link cell",
        }
    }

    /// The kind of signal it is for.
    pub fn kind(self) -> ChannelKind {
        match self {
            Wiring::Di => ChannelKind::DigitalIn,
            Wiring::Dq => ChannelKind::DigitalOut,
            Wiring::Ai | Wiring::Rtd | Wiring::Thermocouple => ChannelKind::AnalogIn,
            Wiring::Ao => ChannelKind::AnalogOut,
            Wiring::Iol => ChannelKind::IoLink,
        }
    }

    /// One channel's points, in its cell's order.
    pub fn points(self) -> &'static [ChannelRole] {
        table().of(self)
    }

    /// The cell that draws it.
    pub fn cell(self) -> StarterKey {
        match self {
            Wiring::Di => StarterKey::Chdi,
            Wiring::Dq => StarterKey::Chdq,
            Wiring::Ai => StarterKey::Chai,
            Wiring::Rtd => StarterKey::Chrtd,
            Wiring::Thermocouple => StarterKey::Chtc,
            Wiring::Ao => StarterKey::Chao,
            Wiring::Iol => StarterKey::Chiol,
        }
    }
}

/// One wiring as written.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotData {
    points: Vec<String>,
}

/// The points of one channel, by how it is wired.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct SlotPoints {
    by: BTreeMap<Wiring, Vec<ChannelRole>>,
}

impl SlotPoints {
    /// The points of one channel wired as `w`.
    pub fn of(&self, w: Wiring) -> &[ChannelRole] {
        self.by.get(&w).map_or(&[], Vec::as_slice)
    }
}

/// Why the slot types' data does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SlotDataError {
    #[error("{0}")]
    Syntax(String),
    #[error("`{0}` is not a way a channel is wired")]
    Slot(String),
    #[error("{slot}: `{word}` is not a channel point role")]
    Role { slot: String, word: String },
    #[error("{slot}: `{word}` is given twice")]
    Twice { slot: String, word: String },
    #[error("{0}: a channel has at least one point")]
    NoPoints(String),
}

/// Read the slot types' data.
///
/// # Errors
/// The first problem: TOML syntax, an unknown field, wiring or role, one with no points
/// or a point given twice.
pub fn read(text: &str) -> Result<SlotPoints, SlotDataError> {
    let raw: BTreeMap<String, SlotData> = toml::from_str(text).map_err(|e| SlotDataError::Syntax(e.to_string()))?;
    let roles = |slot: &str, words: &[String]| -> Result<Vec<ChannelRole>, SlotDataError> {
        let mut v: Vec<ChannelRole> = Vec::new();
        for w in words {
            let r = ChannelRole::exact(w).ok_or_else(|| SlotDataError::Role { slot: slot.into(), word: w.clone() })?;
            if v.contains(&r) {
                return Err(SlotDataError::Twice { slot: slot.into(), word: w.clone() });
            }
            v.push(r);
        }
        if v.is_empty() {
            return Err(SlotDataError::NoPoints(slot.into()));
        }
        Ok(v)
    };
    let mut by = BTreeMap::new();
    for (word, channel) in &raw {
        let w = Wiring::ALL.into_iter().find(|w| w.word() == word).ok_or_else(|| SlotDataError::Slot(word.clone()))?;
        by.insert(w, roles(word, &channel.points)?);
    }
    Ok(SlotPoints { by })
}

/// The built-in slot types' data, read once (empty if it does not read; the
/// `slot_points_data_reads` test keeps it reading).
pub fn table() -> &'static SlotPoints {
    static TABLE: OnceLock<SlotPoints> = OnceLock::new();
    TABLE.get_or_init(|| read(DATA_TEXT).unwrap_or_default())
}

/// How channel `i` of slot `c` is wired; `None` for one with no signal or a signal no cell draws.
pub fn wiring_of(doc: &Document, c: DeviceId, i: u32) -> Option<Wiring> {
    crate::plc::edit::slot_of(doc, c)?.signal_of(i).and_then(Wiring::of)
}

/// The wiring cell `key` declares; `None` for a symbol that is not a cell.
pub fn cell_of(key: StarterKey) -> Option<Wiring> {
    Wiring::ALL.into_iter().find(|w| w.cell() == key)
}

/// The points cell `key` draws, in order.
pub fn cell_points(key: StarterKey) -> &'static [ChannelRole] {
    cell_of(key).map_or(&[], Wiring::points)
}

/// A cell's width and its points' places along it (role, x from its centre): [`POINT_PITCH`] apart, and as wide as
/// [`POINT_PITCH`] for each point.
pub fn cell_shape(key: StarterKey) -> Option<(f64, Vec<(ChannelRole, f64)>)> {
    let points = cell_points(key);
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let w = n * POINT_PITCH;
    let x0 = -(n - 1.0) * POINT_PITCH / 2.0;
    Some((w, points.iter().enumerate().map(|(i, r)| (*r, x0 + i as f64 * POINT_PITCH)).collect()))
}
