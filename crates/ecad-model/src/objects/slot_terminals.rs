//! A PLC slot's terminals as they are printed on the part: each one's text, its role and the channels it serves, and
//! the supply groups. It is what a library entry says of a part, and what a person sets on one slot.
//!
//! # Semantics
//! - A [`SlotTerminals`] is well formed by construction: [`SlotTerminals::new`] is the one check, and reading a file goes
//!   through it too.
//! - Channels are counted from 0 over the slot, whatever its first channel's number is.
//! - A signal terminal has one channel. Any other names every channel it serves, so the common of a channel is each
//!   [`TerminalRole::Common`] that lists it.
//! - [`SlotTerminal::point`] is the point of the channel's symbol the terminal is drawn at. A signal terminal with none is
//!   the symbol's first point; any other terminal with none is a point of its own on the slot's edge
//!   ([`crate::PointKey::Slot`]). A terminal of several channels has none: it is drawn once, not at each of them.
//! - A supply group is the channels one incoming supply feeds, with the terminals that supply is wired to.
//!
//! Which entry a slot has, and what its points are labelled, is `ecad-electrical`'s `plc::terminals`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::geometry::point::ChannelRole;
use crate::naming::text::Text;
use crate::objects::plc::MAX_CHANNELS;

/// The longest printed terminal text.
pub const MAX_TERMINAL_NAME: usize = 16;
/// The longest name of a supply group.
pub const MAX_GROUP_NAME: usize = 16;
/// The most terminals of one slot.
pub const MAX_TERMINALS: usize = 2_048;

/// A terminal's printed text (`1`, `X1.3`).
pub type TerminalName = Text<MAX_TERMINAL_NAME>;
/// A supply group's name.
pub type GroupName = Text<MAX_GROUP_NAME>;

crate::word_enum! {
    /// What a terminal of a slot is for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum TerminalRole {
        /// Carries a channel's signal.
        Signal,
        /// Gives the field device its supply, or a safety input its test pulse.
        SupplyOut,
        /// The return, or the shared side, of the channels it lists.
        Common,
        Shield,
        /// Where the supply of a group is wired in.
        SupplyIn,
    }
}

impl TerminalRole {
    /// The pole of the supply at a terminal of this role. A common has none of its own: it is the return of most channels
    /// and the feed of a relay's.
    pub fn polarity(self) -> Option<crate::Polarity> {
        match self {
            TerminalRole::SupplyOut | TerminalRole::SupplyIn => Some(crate::Polarity::Plus),
            TerminalRole::Signal | TerminalRole::Common | TerminalRole::Shield => None,
        }
    }
}

/// One terminal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SlotTerminal {
    pub name: TerminalName,
    pub role: TerminalRole,
    /// The channels it serves, in order; none for a supply in, whose group says them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<u16>,
    /// The point of the channel's symbol it is drawn at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<ChannelRole>,
}

/// The channels one incoming supply feeds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SupplyGroup {
    pub name: GroupName,
    /// The terminals its supply is wired to.
    pub terminals: Vec<TerminalName>,
    pub channels: Vec<u16>,
}

/// The terminals of a slot, in the part's order.
///
/// # Example
/// ```
/// use ecad_model::objects::slot_terminals::SlotTerminals;
/// let read = |t: &str| serde_json::from_str::<SlotTerminals>(t);
/// let one = r#"{"terminals":[{"name":"5","role":"signal","channels":[1]}]}"#;
/// assert_eq!(serde_json::to_string(&read(one).unwrap()).unwrap(), one);
/// assert!(read(r#"{"terminals":[{"name":"5","role":"signal"}]}"#).is_err(), "a signal with no channel");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(try_from = "Written")]
pub struct SlotTerminals {
    terminals: Vec<SlotTerminal>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    supply_groups: Vec<SupplyGroup>,
}

/// [`SlotTerminals`] as written, before it is checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    terminals: Vec<SlotTerminal>,
    #[serde(default)]
    supply_groups: Vec<SupplyGroup>,
}

impl TryFrom<Written> for SlotTerminals {
    type Error = TerminalsError;

    fn try_from(w: Written) -> Result<Self, TerminalsError> {
        SlotTerminals::new(w.terminals, w.supply_groups)
    }
}

/// Why terminals are not well formed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TerminalsError {
    #[error("a slot has 1 to {MAX_TERMINALS} terminals")]
    Count,
    #[error("terminal {0} is given twice")]
    Twice(TerminalName),
    #[error("terminal {0} is a signal: it has one channel")]
    OneChannel(TerminalName),
    #[error("terminal {0} is a supply in: its supply group says its channels")]
    ByGroup(TerminalName),
    #[error("{0} names a channel twice, or one a slot cannot have")]
    Channels(String),
    #[error("terminals {0} and {1} are both the {point} point of one channel", point = crate::Word::word(*.2))]
    SamePoint(TerminalName, TerminalName, ChannelRole),
    #[error("terminal {0} serves several channels: it is drawn once, not at a point of each channel's symbol")]
    PointOfSeveral(TerminalName),
    #[error("supply group {0} is given twice")]
    GroupTwice(GroupName),
    #[error("supply group {group}: {terminal} is not a supply in of the slot, or is in another group")]
    GroupTerminal { group: GroupName, terminal: TerminalName },
    #[error("a channel is in two supply groups, {0} and another")]
    GroupChannel(GroupName),
}

impl SlotTerminals {
    /// `terminals` and `supply_groups`, checked.
    ///
    /// # Errors
    /// The first thing that is not well formed.
    pub fn new(mut terminals: Vec<SlotTerminal>, mut supply_groups: Vec<SupplyGroup>) -> Result<SlotTerminals, TerminalsError> {
        use TerminalsError as E;
        if terminals.is_empty() || terminals.len() > MAX_TERMINALS {
            return Err(E::Count);
        }
        let in_order = |channels: &mut Vec<u16>, who: &dyn Fn() -> String| {
            channels.sort_unstable();
            let twice = channels.windows(2).any(|w| w.first() == w.get(1));
            if twice || channels.last().is_some_and(|c| *c >= MAX_CHANNELS) { Err(E::Channels(who())) } else { Ok(()) }
        };
        let mut names = BTreeSet::new();
        let mut supplies = BTreeSet::new();
        let mut points = std::collections::BTreeMap::new();
        for t in &mut terminals {
            if !names.insert(t.name.clone()) {
                return Err(E::Twice(t.name.clone()));
            }
            let name = t.name.clone();
            in_order(&mut t.channels, &|| format!("terminal {name}"))?;
            match t.role {
                TerminalRole::Signal if t.channels.len() != 1 => return Err(E::OneChannel(t.name.clone())),
                TerminalRole::SupplyIn if !t.channels.is_empty() => return Err(E::ByGroup(t.name.clone())),
                TerminalRole::SupplyIn => {
                    supplies.insert(t.name.clone());
                }
                TerminalRole::Signal | TerminalRole::SupplyOut | TerminalRole::Common | TerminalRole::Shield => {}
            }
            if let Some(p) = t.point {
                if t.channels.len() > 1 {
                    return Err(E::PointOfSeveral(t.name.clone()));
                }
                for c in &t.channels {
                    if let Some(other) = points.insert((*c, p), t.name.clone()) {
                        return Err(E::SamePoint(other, t.name.clone(), p));
                    }
                }
            }
        }
        let mut groups = BTreeSet::new();
        let mut fed = BTreeSet::new();
        for g in &mut supply_groups {
            if !groups.insert(g.name.clone()) {
                return Err(E::GroupTwice(g.name.clone()));
            }
            // Taken from those left: a terminal is in one group.
            if let Some(t) = g.terminals.iter().find(|t| !supplies.remove(*t)) {
                return Err(E::GroupTerminal { group: g.name.clone(), terminal: t.clone() });
            }
            let name = g.name.clone();
            in_order(&mut g.channels, &|| format!("supply group {name}"))?;
            if !g.channels.iter().all(|c| fed.insert(*c)) {
                return Err(E::GroupChannel(g.name.clone()));
            }
        }
        Ok(SlotTerminals { terminals, supply_groups })
    }

    /// Every terminal, in the part's order.
    pub fn terminals(&self) -> &[SlotTerminal] {
        &self.terminals
    }

    pub fn supply_groups(&self) -> &[SupplyGroup] {
        &self.supply_groups
    }

    /// The terminals that serve channel `i`, in the part's order.
    pub fn of_channel(&self, i: u32) -> impl Iterator<Item = &SlotTerminal> {
        self.terminals.iter().filter(move |t| t.channels.iter().any(|c| u32::from(*c) == i))
    }

    /// The terminal of channel `i` drawn at point `role` of its symbol, whose first point is `first`.
    pub fn at_point(&self, i: u32, role: ChannelRole, first: Option<ChannelRole>) -> Option<&SlotTerminal> {
        let unsaid = |t: &&SlotTerminal| t.point.is_none() && t.role == TerminalRole::Signal && first == Some(role);
        self.of_channel(i).find(|t| t.point == Some(role)).or_else(|| self.of_channel(i).find(unsaid))
    }

    /// The channels terminal `t` serves: its own, or for a supply in its group's.
    pub fn served<'a>(&'a self, t: &'a SlotTerminal) -> &'a [u16] {
        match t.role {
            TerminalRole::SupplyIn => self.supply_groups.iter().find(|g| g.terminals.contains(&t.name)).map_or(&[], |g| g.channels.as_slice()),
            TerminalRole::Signal | TerminalRole::SupplyOut | TerminalRole::Common | TerminalRole::Shield => &t.channels,
        }
    }

    /// The supply group channel `i` is in.
    pub fn group_of(&self, i: u32) -> Option<&SupplyGroup> {
        self.supply_groups.iter().find(|g| g.channels.iter().any(|c| u32::from(*c) == i))
    }
}

/// What the project keeps of a PLC part, from its library entry: its terminals. The record's name is the part's
/// Manufacturer Part No.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlcPart {
    /// Who makes it; with none, the part number alone names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<crate::objects::devices::PartText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminals: Option<SlotTerminals>,
}

impl PlcPart {
    /// The fields it sets, as `(key, stored text)`.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let terminals = self.terminals.as_ref();
        let names = terminals.map(|t| t.terminals().iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
        let groups = terminals.map(|t| t.supply_groups().iter().map(|g| g.name.as_str()).collect::<Vec<_>>().join(", ")).filter(|g| !g.is_empty());
        [("manufacturer", self.manufacturer.as_ref().map(ToString::to_string)), ("terminals", names), ("supply_groups", groups)]
            .into_iter()
            .filter_map(|(k, v)| Some((k, v?)))
            .collect()
    }
}

impl crate::Document {
    /// What the project keeps of the PLC part numbered `part_no` of `manufacturer`, the project's own over its standard's. A
    /// manufacturer said on one side only does not tell two parts apart.
    pub fn plc_part(&self, part_no: &str, manufacturer: Option<&str>) -> Option<&PlcPart> {
        self.plc_part_record(part_no, manufacturer).map(|(_, _, p)| p)
    }

    /// [`Self::plc_part`], with where its record is.
    pub fn plc_part_record(&self, part_no: &str, manufacturer: Option<&str>) -> Option<(crate::StyleLayer, &crate::StyleRef, &PlcPart)> {
        let same = |p: &PlcPart| match (p.manufacturer.as_ref(), manufacturer) {
            (Some(a), Some(b)) => a.as_str().eq_ignore_ascii_case(b.trim()),
            _ => true,
        };
        let records = self.index.plc_parts.get(&part_no.trim().to_lowercase())?;
        records.keys().rev().find_map(|(layer, id)| {
            let part = crate::objects::styles::record(self, *layer, crate::StyleCatalogue::PlcPart, id)?.body.plc_part()?;
            same(part).then_some((*layer, id, part))
        })
    }
}
