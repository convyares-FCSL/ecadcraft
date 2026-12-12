//! A terminal strip's typed data: the rating of each of its fuse positions, and how its terminal blocks number the
//! wires through them.
//!
//! # Semantics
//! `fuses` holds a fuse's typed rating by position label (`ConnectionPoint.label`); a position not listed
//! has no rating. Nothing stores the shown text: [`TerminalStrip::fuse_rating`] builds it from the
//! fields (`6.3 A, T`). A stored fuse with no field set, or a value out of range, is not well formed
//! ([`TerminalStrip::problem`]).
//!
//! `numbering` is the strip's [`TerminalNumbering`], `numbering_at` a position's own over it; `inside` says which
//! side of its blocks faces into the panel, where a new-number block keeps the net's number.
//!
//! This module excludes reading a typed rating text ([`super::reading`]), which
//! positions are fuse positions (the strip's drawn symbols say that), and what a terminal accepts.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::objects::devices::protection::{Fuse, Protection};

/// Most characters of a position label that holds a fuse rating (`terminalblocklabel`'s bound).
pub(crate) const MAX_POSITION: usize = 16;

/// A strip position's label (`1`, `PE1`).
pub type PositionLabel = crate::naming::text::Text<MAX_POSITION>;

/// A strip of DIN-rail terminal blocks.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{Fuse, PositionLabel, TerminalStrip};
/// use ecad_model::geometry::units::Amps;
/// let mut s = TerminalStrip::default();
/// s.fuses.insert(PositionLabel::new("3").unwrap(), Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() });
/// assert_eq!(s.fuse_rating("3").as_deref(), Some("4 A"));
/// assert_eq!(serde_json::to_string(&s).unwrap(), r#"{"fuses":{"3":{"rated_current":4.0}}}"#);
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalStrip {
    /// Each fuse position's rating, by position label.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fuses: BTreeMap<PositionLabel, Fuse>,
    /// How its terminal blocks number the wires through them, unless a position says otherwise.
    #[serde(default, skip_serializing_if = "TerminalNumbering::is_pass_through")]
    pub numbering: TerminalNumbering,
    /// A position's own numbering, over the strip's.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub numbering_at: BTreeMap<PositionLabel, TerminalNumbering>,
    /// Which side of its terminal blocks faces into the panel: there the wire keeps its number.
    #[serde(default, skip_serializing_if = "TerminalSide::is_first")]
    pub inside: TerminalSide,
}

crate::word_enum! {
    /// How a terminal block numbers the wires through it.
    ///
    /// # Semantics
    /// - `PassThrough` (`pass_through`): the wires on both sides are one net and carry one number.
    /// - `NewNumber` (`new_number`): the wires on the outside side take a number of their own, from the
    ///   potential's sequence when the net carries one; the inside side keeps the net's number.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum TerminalNumbering {
        #[default]
        PassThrough,
        NewNumber,
    }
}

impl TerminalNumbering {
    /// Whether it is the default, pass-through.
    pub fn is_pass_through(&self) -> bool {
        *self == TerminalNumbering::PassThrough
    }
}

crate::word_enum! {
    /// One side of a terminal block, by its connection points ([`crate::geometry::point::Compass::first_side`]):
    /// `First` is its top and left (N, W), `Second` its bottom and right (S, E).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum TerminalSide {
        #[default]
        First,
        Second,
    }
}

impl TerminalSide {
    /// Whether it is the default, the first side.
    pub fn is_first(&self) -> bool {
        *self == TerminalSide::First
    }

    /// The side point `c` is on.
    pub fn of(c: crate::geometry::point::Compass) -> TerminalSide {
        if c.first_side() { TerminalSide::First } else { TerminalSide::Second }
    }
}

impl TerminalStrip {
    /// How position `position` numbers the wires through it: its own, else the strip's.
    pub fn numbering_of(&self, position: &str) -> TerminalNumbering {
        self.numbering_at.iter().find(|(l, _)| l.as_str() == position).map_or(self.numbering, |(_, n)| *n)
    }

    /// The fuse rating of position `position`, if it has one.
    pub fn fuse(&self, position: &str) -> Option<&Fuse> {
        self.fuses.iter().find(|(l, _)| l.as_str() == position).map(|(_, f)| f)
    }

    /// The fuse rating of position `position` as shown (`6.3 A, T`), if it has one.
    pub fn fuse_rating(&self, position: &str) -> Option<String> {
        self.fuse(position).map(ToString::to_string).filter(|t| !t.is_empty())
    }

    /// Why it is not well formed, if it is not: a fuse with no field set, or a value out of range.
    pub fn problem(&self) -> Option<String> {
        for (p, f) in &self.fuses {
            if *f == Fuse::default() {
                return Some(format!("fuse position {p} holds a rating with no value"));
            }
            if let Some(m) = Protection::Fuse(f.clone()).problem() {
                return Some(format!("fuse position {p}: {m}"));
            }
        }
        None
    }
}

impl fmt::Display for TerminalStrip {
    /// Each rated position: `1: 4 A; 2: 6.3 A, T`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.fuses.iter().map(|(p, x)| format!("{p}: {x}")).collect();
        f.write_str(&parts.join("; "))
    }
}
