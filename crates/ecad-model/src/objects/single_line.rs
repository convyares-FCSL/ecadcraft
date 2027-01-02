//! What is drawn on a single-line page: a device's single-line symbol, the incoming supply, a way that leaves the page, a line from one
//! place to another, and a busbar.
//!
//! # Semantics
//! - Each is a drawing aid ([`crate::Aid::SingleLine`]) with role [`crate::Role::SingleLine`]. None has a connection point, so
//!   none is ever a wire or on a net.
//! - A [`SingleLineSymbol`] names its device and holds nothing of it: its tag, data and location are the device's. Its picture
//!   is a symbol instance; the points its lines end on are those of the symbol, by key.
//! - A [`SingleLineLine`] names what it ends on, so it follows where that goes. It may name a cable of the project, whose tag,
//!   type and size it shows. Where an end names nothing that is there, as after a merge, it stays where it was drawn.
//! - A [`SingleLineSupply`] is the project's incoming supply: its voltages are read from the project's settings, its name and its fault level
//!   are here, as a site may have more than one.
//! - A [`SingleLineWay`] is where a feeder leaves the page, or is spare: no device of the project, so its name and load are typed here. Both
//!   are drawn by a symbol instance, as a device's symbol is.
//! - A [`SingleLineBusbar`] has a name, and the supply and the rated current typed for it.
//!
//! Excludes: how they are drawn and edited (`ecad-electrical`, `ecad-engine`).

use serde::{Deserialize, Serialize};

use crate::PointKey;
use crate::connectivity::supply::Supply;
use crate::geometry::units::{Amps, KiloAmps, VoltAmps, Watts};
use crate::naming::id::{AidId, CableId, DeviceId};
use crate::naming::text::Text;
use crate::objects::devices::fields::FieldValue;

/// Most characters of a name typed on a single-line page.
pub const MAX_NAME: usize = 32;
/// The name of a busbar, of the incoming supply or of a way.
pub type SingleLineName = Text<MAX_NAME>;
/// The most a way or a busbar is said to carry, in watts and in amperes.
const MOST: (Watts, Amps) = (Watts(1e9), Amps(1e5));

/// Something drawn on a single-line page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SingleLine {
    /// A device's single-line symbol.
    Symbol(SingleLineSymbol),
    /// The project's incoming supply.
    Supply(SingleLineSupply),
    /// A way that leaves the page, or a spare one.
    Way(SingleLineWay),
    /// A line from one place to another.
    Line(SingleLineLine),
    /// A busbar.
    Busbar(SingleLineBusbar),
}

/// A device's single-line symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleLineSymbol {
    /// The device it stands for.
    pub device: DeviceId,
}

/// The project's incoming supply.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleLineSupply {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<SingleLineName>,
    /// The fault level where it comes in, as the network operator gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fault_level: Option<FaultLevel>,
}

/// A supply's fault level: as a current or as a power, whichever was typed.
///
/// # Example
/// ```
/// use ecad_model::objects::single_line::FaultLevel;
/// assert_eq!(FaultLevel::parse("25kA").unwrap().to_string(), "25 kA");
/// assert_eq!(FaultLevel::parse("500 MVA").unwrap().to_string(), "500 MVA");
/// assert_eq!(FaultLevel::parse("25"), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FaultLevel {
    Current(KiloAmps),
    Power(VoltAmps),
}

/// The highest fault level, in kiloamperes and in volt-amperes.
const MOST_FAULT: (KiloAmps, VoltAmps) = (KiloAmps(1000.0), VoltAmps(1e12));

impl FaultLevel {
    /// `25 kA` or `500 MVA`, with its unit; `None` for anything else.
    pub fn parse(text: &str) -> Option<FaultLevel> {
        let unit = text.trim_end().to_lowercase();
        let level = match unit.ends_with("va") {
            true => FaultLevel::Power(VoltAmps::parse(text).ok()?),
            false if unit.ends_with('a') => FaultLevel::Current(KiloAmps::parse(text).ok()?),
            false => return None,
        };
        level.is_valid().then_some(level)
    }

    fn is_valid(&self) -> bool {
        let (x, most) = match self {
            FaultLevel::Current(a) => (a.0, MOST_FAULT.0.0),
            FaultLevel::Power(s) => (s.0, MOST_FAULT.1.0),
        };
        x > 0.0 && x <= most
    }
}

impl std::fmt::Display for FaultLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FaultLevel::Current(a) => write!(f, "{a}"),
            FaultLevel::Power(s) => write!(f, "{} MVA", crate::geometry::units::decimal_text(s.0 / 1e6, 6)),
        }
    }
}

/// A way that leaves the page: what it goes to, and the load it carries.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleLineWay {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<SingleLineName>,
    /// The power it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Watts>,
    /// The current it is for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<Amps>,
    /// Nothing is on it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub spare: bool,
}

/// A line of a single-line page: a cable, or a plain feed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleLineLine {
    /// What it ends on.
    pub ends: [SingleLineEnd; 2],
    /// The cable it stands for; `None`: a feed with no cable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
    /// The conductors its marker shows, as picked. A cable whose type says them shows those.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductors: Option<Conductors>,
}

/// What an end of a line is on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum SingleLineEnd {
    /// A point of a symbol: a device's, the supply's or a way's.
    Symbol {
        symbol: AidId,
        /// The key of the point in the symbol.
        point: PointKey,
    },
    /// A busbar.
    Busbar {
        busbar: AidId,
        /// How far along it, in mm from where it starts.
        along: f64,
    },
}

/// The conductors one line stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Conductors {
    /// Its line conductors, 1 to 3.
    pub lines: u8,
    /// It has a neutral.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral: bool,
    /// It has a protective earth.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub earth: bool,
}

/// A busbar of a single-line page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SingleLineBusbar {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<SingleLineName>,
    /// What feeds it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supply: Option<Supply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<Amps>,
}

impl SingleLineEnd {
    /// The symbol or the busbar it is on.
    pub fn on(&self) -> AidId {
        match self {
            SingleLineEnd::Symbol { symbol, .. } => *symbol,
            SingleLineEnd::Busbar { busbar, .. } => *busbar,
        }
    }
}

impl SingleLine {
    /// The device it stands for, when it is a symbol.
    pub fn device(&self) -> Option<DeviceId> {
        match self {
            SingleLine::Symbol(s) => Some(s.device),
            SingleLine::Supply(_) | SingleLine::Way(_) | SingleLine::Line(_) | SingleLine::Busbar(_) => None,
        }
    }

    /// Whether a symbol draws it, and not a line.
    pub fn is_symbol(&self) -> bool {
        match self {
            SingleLine::Symbol(_) | SingleLine::Supply(_) | SingleLine::Way(_) => true,
            SingleLine::Line(_) | SingleLine::Busbar(_) => false,
        }
    }

    /// What it says as a line, when it is one.
    pub fn as_line(&self) -> Option<&SingleLineLine> {
        match self {
            SingleLine::Line(l) => Some(l),
            SingleLine::Symbol(_) | SingleLine::Supply(_) | SingleLine::Way(_) | SingleLine::Busbar(_) => None,
        }
    }

    /// What it says as a busbar, when it is one.
    pub fn as_busbar(&self) -> Option<&SingleLineBusbar> {
        match self {
            SingleLine::Busbar(b) => Some(b),
            SingleLine::Symbol(_) | SingleLine::Supply(_) | SingleLine::Way(_) | SingleLine::Line(_) => None,
        }
    }

    /// Why it is not well formed, if it is not.
    pub(crate) fn problem(&self) -> Option<String> {
        let carries = |a: Option<Amps>| a.is_none_or(|a| a.0 > 0.0 && a.0 <= MOST.1.0);
        match self {
            SingleLine::Symbol(_) => None,
            SingleLine::Supply(s) => s.fault_level.filter(|l| !l.is_valid()).map(|_| "a fault level is out of range".into()),
            SingleLine::Way(w) => {
                let fine = carries(w.current) && w.power.is_none_or(|p| p.0 > 0.0 && p.0 <= MOST.0.0);
                (!fine).then(|| format!("a single-line way carries more than 0 and at most {} and {}", MOST.0, MOST.1))
            }
            SingleLine::Line(l) => {
                let off = |e: &SingleLineEnd| matches!(e, SingleLineEnd::Busbar { along, .. } if !along.is_finite() || *along < 0.0);
                if l.ends.iter().any(off) {
                    return Some("a single-line end is not on its busbar".into());
                }
                if l.ends[0] == l.ends[1] {
                    return Some("a single-line feed starts where it ends".into());
                }
                l.conductors.filter(|c| !(1..=3).contains(&c.lines)).map(|_| "a single-line feed has 1 to 3 line conductors".into())
            }
            SingleLine::Busbar(b) if !carries(b.rated_current) => Some(format!("a single-line busbar is rated more than 0 and at most {}", MOST.1)),
            SingleLine::Busbar(b) => b.supply.as_ref().and_then(Supply::problem),
        }
    }
}
