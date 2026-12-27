//! What a device looks like on its panel beyond its size: where each connection point is printed on its front ([`Seat`]).
//!
//! # Semantics
//! - All of it is typed from the datasheet's drawing or read off the device, and says nothing of its circuit.
//! - A device reads as it stands on a level rail: its top, left and right are its own, and turn with it.
//!
//! This module excludes working out where a point with no seat goes, and drawing.

use serde::{Deserialize, Serialize};

crate::word_enum! {
    /// An edge of a device's front.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum DeviceEdge {
        Top,
        Bottom,
        Left,
        Right,
    }
}

/// Where a connection point is printed on its device's front: the edge, the row inwards from it and the place along it, from
/// the left or from the top, each counted from 1.
///
/// # Example
/// ```
/// use ecad_model::objects::device_front::{DeviceEdge, Seat};
/// let s = Seat::new(DeviceEdge::Top, 2, 4).unwrap();
/// let json = serde_json::to_string(&s).unwrap();
/// assert_eq!(json, r#"{"edge":"top","row":2,"place":4}"#);
/// assert_eq!(serde_json::from_str::<Seat>(&json).unwrap(), s);
/// assert!(serde_json::from_str::<Seat>(&json.replace('4', "0")).is_err());
/// assert!(Seat::new(DeviceEdge::Top, 9, 1).is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "Unchecked")]
pub struct Seat {
    edge: DeviceEdge,
    row: u8,
    place: u16,
}

/// A seat as it is read, before its row and place are checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Unchecked {
    edge: DeviceEdge,
    row: u8,
    place: u16,
}

impl TryFrom<Unchecked> for Seat {
    type Error = String;

    fn try_from(s: Unchecked) -> Result<Seat, String> {
        Seat::new(s.edge, s.row, s.place).ok_or_else(|| format!("a seat's row is 1 to {} and its place 1 to {}", Seat::MAX_ROW, Seat::MAX_PLACE))
    }
}

impl Seat {
    /// The most rows an edge has.
    pub const MAX_ROW: u8 = 8;
    /// The most places a row has.
    pub const MAX_PLACE: u16 = 200;

    /// `None` for a row or a place out of range.
    pub fn new(edge: DeviceEdge, row: u8, place: u16) -> Option<Seat> {
        ((1..=Self::MAX_ROW).contains(&row) && (1..=Self::MAX_PLACE).contains(&place)).then_some(Seat { edge, row, place })
    }

    pub fn edge(self) -> DeviceEdge {
        self.edge
    }

    pub fn row(self) -> u8 {
        self.row
    }

    pub fn place(self) -> u16 {
        self.place
    }
}
