//! A channel's points: which connection points one channel has for how it is wired, as data.
//!
//! # Semantics
//! - A [`Wiring`] lists one channel's points (roles), in the order its cell draws them: those are the
//!   rows of `library/base/channel_points.csv`, or of the project's own copy of them.
//! - A channel is wired as its signal says ([`Wiring::of`]): each channel of a slot its own way.
//! - A channel cell draws exactly the points of the wiring it declares ([`cell_points`]), one step of the slot's grid
//!   apart ([`POINT_PITCH`]). A signal with no cell of its own (a position or a measurement) has no wiring here.
//! - Not here: pins (the slot's pin layout, [`crate::plc::channels::pins_for`]) and the cells'
//!   marks ([`crate::symbols`]).

use ecad_library::lists::ChannelPoints;
use ecad_model::objects::plc::{AnalogSensor, ChannelKind, Signal};
use ecad_model::{ChannelRole, Document, LayerList};

use crate::symbols::StarterKey;

pub use crate::plc::channels::wiring_of;

/// The grid of every slot, mm: from one terminal to the next, a channel's, a common or a supply. It is a whole number of
/// snap steps, so the wires of every slot line up.
pub const POINT_PITCH: f64 = 20.0;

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

    /// Its key in the library.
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

    /// One channel's points, in its cell's order, as the libraries of `doc` have them.
    pub fn points(self, doc: &Document) -> &[ChannelRole] {
        let own = doc.said_list(LayerList::ChannelPoints, ecad_library::file::copied_channel_points);
        self.among(own.map_or_else(|| ecad_iso::channel_points(), |own| own.as_slice()))
    }

    fn among(self, all: &[ChannelPoints]) -> &[ChannelRole] {
        all.iter().find(|p| p.row.key == self.word()).map_or(&[], |p| &p.points)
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

/// The wiring cell `key` declares; `None` for a symbol that is not a cell.
pub fn cell_of(key: StarterKey) -> Option<Wiring> {
    Wiring::ALL.into_iter().find(|w| w.cell() == key)
}

/// The points cell `key` draws, in order, as the symbol in the program does.
pub fn cell_points(key: StarterKey) -> &'static [ChannelRole] {
    cell_of(key).map_or(&[], |w| w.among(ecad_iso::channel_points()))
}

/// A cell's width and its points' places along it (role, x from its centre): [`POINT_PITCH`] apart, and as wide as
/// [`POINT_PITCH`] for each point. The cell is the symbol in the program; one on a page is as [`cell_shape_in`] says.
pub fn cell_shape(key: StarterKey) -> Option<Shape> {
    shape(cell_points(key))
}

/// [`cell_shape`] by the points that the libraries of `doc` give a channel.
pub fn cell_shape_in(doc: &Document, key: StarterKey) -> Option<Shape> {
    shape(cell_of(key)?.points(doc))
}

/// A cell's width, and its points: role, x from its centre.
pub type Shape = (f64, Vec<(ChannelRole, f64)>);

fn shape(points: &[ChannelRole]) -> Option<Shape> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let w = n * POINT_PITCH;
    let x0 = -(n - 1.0) * POINT_PITCH / 2.0;
    Some((w, points.iter().enumerate().map(|(i, r)| (*r, x0 + i as f64 * POINT_PITCH)).collect()))
}
