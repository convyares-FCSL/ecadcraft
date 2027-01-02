//! A representation's role: a device symbol's part in its device, or one
//! of the fixed roles of the other representations.
//!
//! # Semantics
//! - A device's symbol carries only its part ([`PartRole`]); which symbol it is comes from its
//!   definition, never from the role. The part is set when the symbol is placed, from the
//!   declaring symbol ([`crate::Definition::part_role`]), and stored.
//! - Every role is stored as one word (`head`, `contact`, `route`, `box`, `fan-anchor`…); an
//!   unknown word is a read error.
//!
//! Excludes: which representation is a device's head or child (`ecad_electrical::symbols::reps`), and a
//! channel point's role ([`crate::ChannelRole`]).

use crate::naming::words::Word;

crate::word_enum! {
    /// A symbol's part in its device: stored, set from the declaring symbol when it is placed.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum PartRole {
        /// The device's exclusive symbol: coil, actuator, breaker body, PLC slot body.
        Head,
        /// A contact: NO, NC, change-over, the power pole sets.
        Contact,
        /// A further pole or part of a multi-part device.
        Pole,
        /// A strip position or level; a device's terminal.
        TerminalBlock,
        /// A PLC channel cell.
        Channel,
        /// A whole connector half (socket or plug).
        Half,
        /// A connector pin (socket pin, plug pin, pin pair).
        Pin,
        /// Anything else: a tagless symbol, no starter.
        #[default]
        Other,
        /// An additional main symbol: the device's main symbol drawn again elsewhere (a heater's
        /// sensor drawn apart, a CPU apart from its node, an earth bar at another point). Set when
        /// a main symbol joins a device that already has one; the main one keeps its own role, so
        /// which drawing is the main one is stored, never read from book order.
        Additional,
    }
}

impl PartRole {
    /// Whether this is [`PartRole::Other`] (left out of a definition's file form).
    pub fn is_other(&self) -> bool {
        *self == PartRole::Other
    }

    /// Whether a representation of this part hangs under its device's head.
    pub fn is_child(self) -> bool {
        matches!(self, PartRole::Contact | PartRole::Pole | PartRole::Channel)
    }

    /// The numbering rank: head 0, an additional main symbol 2, everything else 1. A device is
    /// numbered by its head's position, else by its first symbol in drawing order, never at an
    /// additional main symbol while it has another.
    pub fn numbering_rank(self) -> u8 {
        match self {
            PartRole::Head => 0,
            PartRole::Contact | PartRole::Pole | PartRole::TerminalBlock | PartRole::Channel | PartRole::Half | PartRole::Pin | PartRole::Other => 1,
            PartRole::Additional => 2,
        }
    }
}

/// What a representation is for its subject.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    /// A device's symbol: its part in the device.
    Part(PartRole),
    /// A wire's drawn route (`route`).
    Route,
    /// A cable's slash across its conductors (`slash`).
    Slash,
    /// A cable's reference end (`reference`).
    Reference,
    /// A location box (`box`).
    LocationBox,
    /// A device's outline on a page (`outline`).
    DeviceOutline,
    /// A revision cloud (`cloud`).
    RevisionCloud,
    /// A PLC node's overview (`overview`).
    NodeOverview,
    /// A cable's hidden fan anchor (`fan-anchor`).
    FanAnchor,
    /// A terminal level's fuse (`terminal_block_fuse`).
    TerminalBlockFuse,
    /// A converted drawing (`drawn`).
    Drawn,
    /// A device's outline on its enclosure's panel layout page (`footprint`).
    Footprint,
    /// A mark drawn on a cable's cores (`cable-mark`): one library symbol with no connection points, a twist or a
    /// screen, that never touches a net.
    CableMark,
    /// A symbol, a line or a busbar of a single-line page (`single-line`).
    SingleLine,
}

impl Default for Role {
    fn default() -> Self {
        Role::Part(PartRole::Other)
    }
}

impl Role {
    /// The part, for a device's symbol.
    pub fn part(self) -> Option<PartRole> {
        match self {
            Role::Part(p) => Some(p),
            Role::Route
            | Role::Slash
            | Role::Reference
            | Role::LocationBox
            | Role::DeviceOutline
            | Role::RevisionCloud
            | Role::NodeOverview
            | Role::FanAnchor
            | Role::TerminalBlockFuse
            | Role::Drawn
            | Role::Footprint
            | Role::CableMark
            | Role::SingleLine => None,
        }
    }
}

impl Word for Role {
    const ALL: &'static [Self] = &[
        Role::Part(PartRole::Head),
        Role::Part(PartRole::Contact),
        Role::Part(PartRole::Pole),
        Role::Part(PartRole::TerminalBlock),
        Role::Part(PartRole::Channel),
        Role::Part(PartRole::Half),
        Role::Part(PartRole::Pin),
        Role::Part(PartRole::Other),
        Role::Part(PartRole::Additional),
        Role::Route,
        Role::Slash,
        Role::Reference,
        Role::LocationBox,
        Role::DeviceOutline,
        Role::RevisionCloud,
        Role::NodeOverview,
        Role::FanAnchor,
        Role::TerminalBlockFuse,
        Role::Drawn,
        Role::Footprint,
        Role::CableMark,
        Role::SingleLine,
    ];
    const WORDS: &'static [&'static str] = &[
        "head",
        "contact",
        "pole",
        "terminal_block",
        "channel",
        "half",
        "pin",
        "other",
        "additional",
        "route",
        "slash",
        "reference",
        "box",
        "outline",
        "cloud",
        "overview",
        "fan-anchor",
        "terminal_block_fuse",
        "drawn",
        "footprint",
        "cable-mark",
        "single-line",
    ];

    fn word(self) -> &'static str {
        match self {
            Role::Part(p) => p.word(),
            Role::Route => "route",
            Role::Slash => "slash",
            Role::Reference => "reference",
            Role::LocationBox => "box",
            Role::DeviceOutline => "outline",
            Role::RevisionCloud => "cloud",
            Role::NodeOverview => "overview",
            Role::FanAnchor => "fan-anchor",
            Role::TerminalBlockFuse => "terminal_block_fuse",
            Role::Drawn => "drawn",
            Role::Footprint => "footprint",
            Role::CableMark => "cable-mark",
            Role::SingleLine => "single-line",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let t = text.trim();
        Self::ALL.iter().copied().find(|r| r.word().eq_ignore_ascii_case(t))
    }
}

impl std::fmt::Display for Role {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.word())
    }
}

impl serde::Serialize for Role {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> serde::Deserialize<'de> for Role {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Role::parse(&text)
            .ok_or_else(|| <D::Error as serde::de::Error>::custom(crate::naming::words::unknown_word_message(&text, "Role", Role::WORDS)))
    }
}

crate::__word_schema!(Role);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_role_reads_back_its_own_word() {
        assert_eq!(Role::ALL.len(), Role::WORDS.len());
        for (r, w) in Role::ALL.iter().zip(Role::WORDS) {
            assert_eq!(r.word(), *w);
            assert_eq!(Role::parse(w), Some(*r));
        }
        assert_eq!(Role::parse("coil"), None);
        assert_eq!(Role::parse("main"), None);
    }
}

/// Where one part of a device may be set apart from the device: a part role other than the head (`contact`,
/// `terminal_block`…), or one half of a connector (`socket`, `plug`). Stored as its word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PartPlace {
    Role(PartRole),
    Socket,
    Plug,
}

impl PartPlace {
    /// Its word: the role's, or `socket` / `plug`.
    pub fn word(self) -> &'static str {
        match self {
            PartPlace::Role(r) => crate::Word::word(r),
            PartPlace::Socket => "socket",
            PartPlace::Plug => "plug",
        }
    }

    /// The part a word names: `socket`, `plug`, or a role other than `head` (case ignored).
    pub fn parse(text: &str) -> Option<PartPlace> {
        match text.trim().to_ascii_lowercase().as_str() {
            "socket" => Some(PartPlace::Socket),
            "plug" => Some(PartPlace::Plug),
            t => <PartRole as crate::Word>::parse(t).filter(|r| *r != PartRole::Head).map(PartPlace::Role),
        }
    }
}

impl serde::Serialize for PartPlace {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> serde::Deserialize<'de> for PartPlace {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(d)?;
        PartPlace::parse(&text)
            .ok_or_else(|| <D::Error as serde::de::Error>::custom(format!("`{text}` is not socket, plug or a part role other than head")))
    }
}

/// A device's part locations in words, as a merge shows them (`2 part locations`).
pub(crate) fn part_locations_shown(m: &std::collections::BTreeMap<PartPlace, crate::naming::id::LocationId>, _: &[&crate::Document]) -> String {
    match m.len() {
        0 => "none".into(),
        1 => "1 part location".into(),
        n => format!("{n} part locations"),
    }
}
