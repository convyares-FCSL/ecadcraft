//! What a symbol says of the device it draws on a panel ([`PanelSide`]), and which drawing a symbol is made for ([`DrawnFor`]).
//!
//! # Semantics
//! - The values are those of a device's datasheet, in its types: a device says its own first, and its symbol what it leaves blank
//!   ([`crate::Document::sheet_of`]). Nothing of a symbol is copied onto a device.
//! - Each is blank until a person says it: a size is never made up.
//!
//! This module excludes drawing a front, and which symbol of a device is asked.

use std::borrow::Cow;
use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::geometry::point::PointKey;
use crate::geometry::units::Mm;
use crate::objects::device_front::Seat;
use crate::objects::panel::{CutOutShape, Datasheet, DeviceSize, Mounting};

crate::word_enum! {
    /// The kind of drawing a symbol is made for. Said by whoever draws it, and never worked out from its group or its name.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum DrawnFor {
        /// A wiring diagram with every wire. Left out of the file.
        #[default]
        Schematic,
        /// A drawing where one line stands for a whole circuit.
        SingleLine,
        /// The layout of a panel.
        Panel,
    }
}

impl DrawnFor {
    pub fn is_schematic(&self) -> bool {
        *self == DrawnFor::Schematic
    }
}

/// How the device a symbol draws stands on a panel: each value is left out while nobody has said it.
///
/// # Example
/// ```
/// use ecad_model::objects::panel::{DeviceSize, Mounting};
/// use ecad_model::objects::panel_side::PanelSide;
/// let side = PanelSide { size: Some(DeviceSize::new(45.0, 90.0, None)), mounting: Some(Mounting::Rail), ..PanelSide::default() };
/// assert_eq!(serde_json::to_string(&side).unwrap(), r#"{"size":{"width":45.0,"height":90.0},"mounting":"rail"}"#);
/// assert!(PanelSide::default().is_empty());
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanelSide {
    /// The whole device, front width × height as mounted, and how far it stands out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<DeviceSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mounting: Option<Mounting>,
    /// The hole it needs in a door or a wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_out: Option<CutOutShape>,
    /// How far it reaches behind that door or wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub behind: Option<Mm>,
    /// Where each of its connection points is printed on the front.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub seats: BTreeMap<PointKey, Seat>,
}

impl PanelSide {
    /// Whether it says nothing (left out of the symbol's record).
    pub fn is_empty(&self) -> bool {
        *self == PanelSide::default()
    }

    fn says_a_value(&self) -> bool {
        self.size.is_some() || self.mounting.is_some() || self.cut_out.is_some() || self.behind.is_some()
    }

    /// Why it is not well formed for a symbol with the connection points `keys`, if it is not.
    pub fn problem(&self, keys: &[PointKey]) -> Option<String> {
        if let Some(why) = self.with(&Datasheet::default()).problem() {
            return Some(why);
        }
        if let Some(k) = self.seats.keys().find(|k| !keys.contains(k)) {
            return Some(format!("it gives terminal {k} a place, and the symbol has no such terminal"));
        }
        let mut taken: BTreeMap<Seat, &PointKey> = BTreeMap::new();
        for (k, s) in &self.seats {
            if let Some(other) = taken.insert(*s, k) {
                return Some(format!("terminals {other} and {k} have one place"));
            }
        }
        None
    }

    /// `own` with what it leaves blank as this says it.
    pub fn with<'a>(&self, own: &'a Datasheet) -> Cow<'a, Datasheet> {
        let is_said = (own.size.is_some() || self.size.is_none())
            && (own.mounting.is_some() || self.mounting.is_none())
            && (own.cut_out.is_some() || self.cut_out.is_none())
            && (own.behind.is_some() || self.behind.is_none());
        if is_said {
            return Cow::Borrowed(own);
        }
        Cow::Owned(Datasheet {
            size: own.size.or(self.size),
            mounting: own.mounting.or(self.mounting),
            cut_out: own.cut_out.or(self.cut_out),
            behind: own.behind.or(self.behind),
            ..own.clone()
        })
    }
}

impl crate::Document {
    /// What the symbols of device `d` say of it on a panel: its own symbol, else the first one placed of it that says a value. `None` where none
    /// does, and for a terminal strip, which is as long as its positions: one terminal's size says nothing of it.
    pub fn panel_side_of(&self, d: crate::DeviceId) -> Option<&PanelSide> {
        let device = self.devices().get(&d)?;
        if matches!(device.device_type, crate::DeviceType::TerminalStrip(_)) {
            return None;
        }
        let own = device.definition.and_then(|id| self.definitions().get(&id));
        let placed = self.representations_of(crate::Subject::Device(d)).filter_map(|(_, r)| self.rep_definition(r));
        own.into_iter().chain(placed).map(|def| &*def.panel).find(|side| side.says_a_value())
    }

    /// The datasheet values of device `d` as a panel uses them: what it says itself, and where that is blank what its symbol says.
    pub fn sheet_of(&self, d: crate::DeviceId) -> Option<Cow<'_, Datasheet>> {
        let own = &*self.devices().get(&d)?.datasheet;
        Some(self.panel_side_of(d).map_or(Cow::Borrowed(own), |side| side.with(own)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::device_front::DeviceEdge;

    fn key(k: &str) -> PointKey {
        PointKey::Def(k.to_string())
    }

    #[test]
    fn a_device_says_its_own_first() {
        let side = PanelSide { size: Some(DeviceSize::new(45.0, 90.0, None)), mounting: Some(Mounting::Rail), ..PanelSide::default() };
        let own = Datasheet { size: Some(DeviceSize::new(54.0, 80.0, None)), ..Datasheet::default() };
        let both = side.with(&own);
        assert_eq!((both.size, both.mounting), (own.size, Some(Mounting::Rail)));
        let all = Datasheet { mounting: Some(Mounting::Plate), ..own };
        assert!(matches!(side.with(&all), Cow::Borrowed(_)), "nothing is blank, so nothing is copied");
    }

    #[test]
    fn a_place_is_for_one_terminal_that_is_there() {
        let seat = Seat::new(DeviceEdge::Top, 1, 1).unwrap();
        let of = |keys: &[&str]| PanelSide { seats: keys.iter().map(|k| (key(k), seat)).collect(), ..PanelSide::default() };
        let points = [key("1"), key("2")];
        assert_eq!(of(&["1"]).problem(&points), None);
        assert!(of(&["3"]).problem(&points).unwrap().contains("no such terminal"));
        assert!(of(&["1", "2"]).problem(&points).unwrap().contains("one place"));
    }
}
