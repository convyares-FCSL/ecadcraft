//! What a connection point is called on its device: [`PointKey`].
//!
//! A point's key says what kind of point it is as data: a definition key (`A1`), a connector side,
//! a strip level, a PLC channel point, a channel cell's role or a slot's terminal. The file stores its text form
//! (`A1`, `.s`, `.1.2`, `.3.in`, `.in`, `.slot.common`), read strictly: a key that starts with `.` must be one of
//! the structured forms, and a definition key never starts with `.`.
//!
//! Excludes: what a point means electrically (ecad-electrical) and where it sits (the symbol).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::words::{Side, Word};
use crate::objects::slot_terminals::TerminalRole;

/// Most characters in a definition key.
pub const MAX_DEF_KEY: usize = 32;

/// Highest PLC channel index a key may name.
pub(crate) const MAX_CHANNEL_INDEX: u16 = 9999;

crate::word_enum! {
    /// A PLC channel point's role, in the order a channel lists its points.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ChannelRole {
        In,
        Out,
        #[strum(serialize = "+")]
        Plus,
        #[strum(serialize = "-")]
        Minus,
        /// A voltage input.
        #[strum(serialize = "U+")]
        VoltagePlus,
        /// A voltage input's return.
        #[strum(serialize = "U-")]
        VoltageMinus,
        /// A sensor supply.
        #[strum(serialize = "Uv")]
        SensorSupply,
        #[strum(serialize = "I+")]
        CurrentPlus,
        #[strum(serialize = "S+")]
        SensePlus,
        #[strum(serialize = "S-")]
        SenseMinus,
        #[strum(serialize = "I-")]
        CurrentMinus,
        #[strum(serialize = "L+")]
        SupplyPlus,
        #[strum(serialize = "C/Q")]
        Cq,
        #[strum(serialize = "L-")]
        SupplyMinus,
        /// An IO-Link port's communication point.
        #[strum(serialize = "C")]
        Comm,
        /// A port's reserved point.
        #[strum(serialize = "RES")]
        Reserved,
        /// A port's sensor supply.
        #[strum(serialize = "US")]
        PortSupply,
        /// A port's ground.
        #[strum(serialize = "M")]
        Ground,
    }
}

impl ChannelRole {
    /// The pole of the supply a slot gives at this point (a port's `US` and `M`); `None` for a signal, whose `+` and `-`
    /// are its own.
    pub fn polarity(self) -> Option<crate::Polarity> {
        use ChannelRole as R;
        match self {
            R::SensorSupply | R::SupplyPlus | R::PortSupply => Some(crate::Polarity::Plus),
            R::SupplyMinus | R::Ground => Some(crate::Polarity::Minus),
            R::In
            | R::Out
            | R::Plus
            | R::Minus
            | R::VoltagePlus
            | R::VoltageMinus
            | R::CurrentPlus
            | R::SensePlus
            | R::SenseMinus
            | R::CurrentMinus
            | R::Cq
            | R::Comm
            | R::Reserved => None,
        }
    }

    /// The role written exactly (`in`, `C/Q`): unlike [`Word::parse`], case and spaces count.
    pub fn exact(text: &str) -> Option<ChannelRole> {
        ChannelRole::ALL.iter().copied().find(|r| r.word() == text)
    }
}

crate::word_enum! {
    /// Which side of a terminal's circle a connection point is on: north (top), east (right), south (bottom) or west
    /// (left), in the symbol's own frame.
    ///
    /// # Semantics
    /// A terminal's four points are one net, on two clamps: N and W are its clamp 1, S and E its clamp 2
    /// ([`Compass::clamp_number`]). A wire in from the top or the left lands on clamp 1, one out at the bottom or the right on
    /// clamp 2.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Compass {
        N,
        E,
        S,
        W,
    }
}

impl Compass {
    /// The clamp this point is on: 1 for N and W, 2 for S and E.
    pub fn clamp_number(self) -> u8 {
        if matches!(self, Compass::N | Compass::W) { 1 } else { 2 }
    }
}

/// What a connection point is called on its device.
///
/// # Semantics
/// - `Def`: a symbol's own key (`A1`, `13`, `1U1`); never empty, never starts with `.`.
/// - `Side`: one half of a connector pin (`.s` socket, `.p` plug).
/// - `Level`: clamp `clamp` of terminal level `level` (`.1.2`: level 1, clamp 2); both from 1. A level's clamps are
///   numbered 1… in its symbol's order, and a level normally has two.
/// - `Channel`: a point of PLC channel `index` (`.3.in`).
/// - `Role`: a channel cell's point before it joins a slot (`.in`).
/// - `Slot`: a terminal of a PLC slot that is no channel's point, by what it is for (`.slot.common`); its label names it.
/// - `Edge`: a terminal's point on one side of its circle (`.edge.n`, `.edge.e`, `.edge.s`, `.edge.w`).
///
/// # Example
/// ```
/// use ecad_model::geometry::point::{ChannelRole, PointKey};
/// let k = PointKey::parse(".3.in").unwrap();
/// assert_eq!(k, PointKey::Channel { index: 3, role: ChannelRole::In });
/// assert_eq!(k.to_string(), ".3.in");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointKey {
    Def(String),
    Side(Side),
    Level { level: u8, clamp: u8 },
    Channel { index: u16, role: ChannelRole },
    Role(ChannelRole),
    Slot(TerminalRole),
    Edge(Compass),
}

/// A text that is not a point key, with the reason in words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PointKeyError(pub String);

impl fmt::Display for PointKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PointKeyError {}

/// The side key letter of `side`: `s` or `p`.
fn side_letter(side: Side) -> char {
    match side {
        Side::Socket => 's',
        Side::Plug => 'p',
    }
}

impl PointKey {
    /// A definition key from code, for keys known to be valid (`A1`).
    pub fn def(key: &str) -> PointKey {
        PointKey::Def(key.to_string())
    }

    /// A point key from its text form.
    ///
    /// # Errors
    /// Empty text, a hidden character, a definition key over [`MAX_DEF_KEY`] characters, or a
    /// `.` form that is none of the structured ones (`.x`, `.0`, `.3.nope`, `.99999.in`).
    pub fn parse(text: &str) -> Result<PointKey, PointKeyError> {
        let bad = || PointKeyError(format!("`{text}` is not a connection point key"));
        if text.is_empty() || crate::naming::text::has_hidden(text) {
            return Err(bad());
        }
        let Some(rest) = text.strip_prefix('.') else {
            if text.chars().count() > MAX_DEF_KEY {
                return Err(PointKeyError(format!("`{text}` is longer than {MAX_DEF_KEY} characters")));
            }
            return Ok(PointKey::Def(text.to_string()));
        };
        match rest {
            "s" => return Ok(PointKey::Side(Side::Socket)),
            "p" => return Ok(PointKey::Side(Side::Plug)),
            _ => {}
        }
        if let Some(role) = ChannelRole::exact(rest) {
            return Ok(PointKey::Role(role));
        }
        if let Some(side) = rest.strip_prefix("edge.") {
            let c = <Compass as crate::naming::words::Word>::ALL.iter().copied().find(|c| crate::naming::words::Word::word(*c) == side);
            return c.map(PointKey::Edge).ok_or_else(bad);
        }
        if let Some(role) = rest.strip_prefix("slot.") {
            let r = <TerminalRole as Word>::ALL.iter().copied().find(|r| r.word() == role);
            return r.map(PointKey::Slot).ok_or_else(bad);
        }
        let (i, tail) = rest.split_once('.').ok_or_else(bad)?;
        if let Some(role) = ChannelRole::exact(tail) {
            let index = digits(i).filter(|n| *n <= u32::from(MAX_CHANNEL_INDEX)).ok_or_else(bad)?;
            return Ok(PointKey::Channel { index: u16::try_from(index).map_err(|_| bad())?, role });
        }
        let number = |s: &str| digits(s).and_then(|n| u8::try_from(n).ok()).filter(|n| *n >= 1).ok_or_else(bad);
        Ok(PointKey::Level { level: number(i)?, clamp: number(tail)? })
    }

    /// The definition key, for a `Def` key.
    pub fn as_def(&self) -> Option<&str> {
        match self {
            PointKey::Def(k) => Some(k),
            _ => None,
        }
    }

    /// The connector side, for a `Side` key.
    pub fn side(&self) -> Option<Side> {
        match self {
            PointKey::Side(s) => Some(*s),
            _ => None,
        }
    }

    /// The channel index and role, for a `Channel` key.
    pub fn channel(&self) -> Option<(u16, ChannelRole)> {
        match self {
            PointKey::Channel { index, role } => Some((*index, *role)),
            _ => None,
        }
    }

    /// The role of a `Channel` or `Role` key.
    pub fn role(&self) -> Option<ChannelRole> {
        match self {
            PointKey::Channel { role, .. } | PointKey::Role(role) => Some(*role),
            _ => None,
        }
    }

    /// What the terminal is for, for a `Slot` key.
    pub fn slot(&self) -> Option<TerminalRole> {
        match self {
            PointKey::Slot(r) => Some(*r),
            _ => None,
        }
    }

    /// The side of the circle, for an `Edge` key.
    pub fn edge(&self) -> Option<Compass> {
        match self {
            PointKey::Edge(c) => Some(*c),
            _ => None,
        }
    }

    /// The level and the clamp, for a `Level` key.
    pub fn level(&self) -> Option<(u8, u8)> {
        match self {
            PointKey::Level { level, clamp } => Some((*level, *clamp)),
            _ => None,
        }
    }

    /// The terminal clamp this point is: a `Level` key's own, or an `Edge` key's ([`Compass::clamp_number`]); `None` for any
    /// other key.
    pub fn clamp_number(&self) -> Option<u8> {
        match self {
            PointKey::Level { clamp, .. } => Some(*clamp),
            PointKey::Edge(c) => Some(c.clamp_number()),
            _ => None,
        }
    }
}

/// Up to four ASCII digits as a number.
fn digits(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 4 || !crate::naming::words::is_digits(s) {
        return None;
    }
    s.parse().ok()
}

impl fmt::Display for PointKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PointKey::Def(k) => f.write_str(k),
            PointKey::Side(s) => write!(f, ".{}", side_letter(*s)),
            PointKey::Level { level, clamp } => write!(f, ".{level}.{clamp}"),
            PointKey::Channel { index, role } => write!(f, ".{index}.{}", role.word()),
            PointKey::Role(role) => write!(f, ".{}", role.word()),
            PointKey::Slot(r) => write!(f, ".slot.{}", r.word()),
            PointKey::Edge(c) => write!(f, ".edge.{}", crate::naming::words::Word::word(*c)),
        }
    }
}

impl PartialEq<str> for PointKey {
    fn eq(&self, other: &str) -> bool {
        match self {
            PointKey::Def(k) => k == other,
            _ => PointKey::parse(other).is_ok_and(|k| k == *self),
        }
    }
}

impl PartialEq<&str> for PointKey {
    fn eq(&self, other: &&str) -> bool {
        self == *other
    }
}

impl std::str::FromStr for PointKey {
    type Err = PointKeyError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        PointKey::parse(s)
    }
}

impl Serialize for PointKey {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for PointKey {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        PointKey::parse(&text).map_err(serde::de::Error::custom)
    }
}

impl schemars::JsonSchema for PointKey {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PointKey".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "minLength": 1})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_form_reads_back_as_written() {
        let rows: &[(&str, PointKey)] = &[
            ("A1", PointKey::def("A1")),
            ("I0.0", PointKey::def("I0.0")),
            (".s", PointKey::Side(Side::Socket)),
            (".p", PointKey::Side(Side::Plug)),
            (".1.1", PointKey::Level { level: 1, clamp: 1 }),
            (".2.2", PointKey::Level { level: 2, clamp: 2 }),
            (".3.in", PointKey::Channel { index: 3, role: ChannelRole::In }),
            (".0.C/Q", PointKey::Channel { index: 0, role: ChannelRole::Cq }),
            (".L+", PointKey::Role(ChannelRole::SupplyPlus)),
            (".-", PointKey::Role(ChannelRole::Minus)),
            (".slot.common", PointKey::Slot(TerminalRole::Common)),
            (".slot.supply_out", PointKey::Slot(TerminalRole::SupplyOut)),
            (".edge.n", PointKey::Edge(Compass::N)),
            (".edge.e", PointKey::Edge(Compass::E)),
            (".edge.s", PointKey::Edge(Compass::S)),
            (".edge.w", PointKey::Edge(Compass::W)),
        ];
        for (text, key) in rows {
            assert_eq!(PointKey::parse(text).as_ref(), Ok(key), "{text}");
            assert_eq!(key.to_string(), *text);
        }
    }

    #[test]
    fn a_terminals_clamp_1_is_north_and_west() {
        assert_eq!([Compass::N, Compass::W].map(Compass::clamp_number), [1, 1]);
        assert_eq!([Compass::S, Compass::E].map(Compass::clamp_number), [2, 2]);
    }

    #[test]
    fn malformed_keys_are_refused() {
        for text in [
            "",
            ".",
            ".x",
            ".0",
            ".1",
            ".1i",
            ".0.1",
            ".1.0",
            ".256.1",
            ".3.nope",
            ".99999.in",
            ".-1.in",
            ".S",
            ".IN",
            "a\u{200b}",
            ".edge",
            ".edge.",
            ".edge.x",
            ".slot",
            ".slot.",
            ".slot.Common",
            ".edge.N",
        ] {
            assert!(PointKey::parse(text).is_err(), "{text:?}");
        }
        assert!(PointKey::parse(&"x".repeat(MAX_DEF_KEY + 1)).is_err());
    }
}
