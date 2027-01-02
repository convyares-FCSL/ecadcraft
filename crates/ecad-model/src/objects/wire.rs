//! A wire: one physical conductor, and the typed values it carries.
//!
//! # Semantics
//! - [`Wire`] holds what a wire is in fields: its two ends, its size, its colours (an ordered list
//!   of [`ConductorColour`]s, `GN/YE`), its wire number with its fixed flag, its potential, its
//!   rating inputs ([`WireInputs`]), its load, its own wire type ([`StyleRef`]) and the busbar it is a run of. Only display
//!   choices (its label's text choices) stay in [`Wire::display`].
//! - Every value is checked when it is made ([`WireSize::parse`], [`Colours::parse`],
//!   [`WireInputs`]'s bounds) and again when it is read from a file: a stored value out of its
//!   bounds, in another form than the stored one, or an unknown word is a read error.
//! - The rating inputs are shared with cables: one struct, one set of bounds.
//!
//! This module excludes what the values mean for the drawing (labels, line looks) and for the
//! rating checks; ecad-electrical owns those.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Properties;
use crate::geometry::colour::ConductorColour;
use crate::geometry::units::{Amps, Celsius, Mm2, Percent, Volts};
use crate::naming::id::{ConductorId, ConnectionPointId, DeviceId, NetId};
use crate::naming::text::Text;
use crate::naming::words::{is_digits, uint};
use crate::objects::styles::StyleRef;

/// Most characters of a wire number, a potential, a size or a colour list as typed.
pub const MAX_VALUE_CHARS: usize = 24;

/// One end of a wire: `ends[0]` is end A, `ends[1]` end B.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum End {
    A,
    B,
}

impl End {
    pub const BOTH: [End; 2] = [End::A, End::B];

    /// The other end.
    pub fn other(self) -> End {
        match self {
            End::A => End::B,
            End::B => End::A,
        }
    }
}

/// A wire (stored intent): one conductor between two connection points of one net.
/// A loose end is a route's, never a wire's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Merge3)]
#[serde(deny_unknown_fields)]
pub struct Wire {
    /// The net it belongs to: stable through edits.
    pub net: NetId,
    /// This conductor's own identity in the project: given when the wire is made, never reused.
    #[merge(target)]
    pub conductor: ConductorId,
    /// Its place in its net's order, 1-based.
    #[merge(label = "place in its net")]
    pub net_order: u16,
    /// Its two connection points.
    #[merge(label = "connection points")]
    pub ends: [ConnectionPointId; 2],
    /// A person chose the order the net is wired in, which the rewrite then keeps: the end this wire is wired from. None:
    /// the order follows the lines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order_from: Option<End>,
    /// Its own wire type (a style of catalogue `wire`), over the one its net's
    /// potential or the registry gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wire_type: Option<StyleRef>,
    /// Its own size, over its wire type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<WireSize>,
    /// Its own colours, over its wire type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<Colours>,
    /// The wire number it shows, written by the numbering pass or fixed by hand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "wire number")]
    pub number: Option<WireNumber>,
    /// The potential its net carries (a row of the potentials table, `24V`), as the person chose it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::potential)]
    pub potential: Option<crate::naming::id::PotentialId>,
    /// Its rating inputs.
    #[serde(default, skip_serializing_if = "WireInputs::is_empty")]
    #[merge(label = "rating inputs")]
    pub rating: WireInputs,
    /// The current drawn through it, as typed (the design current, Ib).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_drawn: Option<Amps>,
    /// The device named as its protection (`rating {protected_by}`), over the trace's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_by: Option<ProtectedBy>,
    /// The busbar this wire is a run of: the bar joins its ends, so it is not a wire to cut and has no wire
    /// number. Left out when none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub busbar: Option<DeviceId>,
    /// Its run length in metres (thousandths, as a cable's): what a volt drop uses. Left out when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(show = crate::merge::shown::metres)]
    pub length: Option<crate::objects::loose_part::Qty>,
    /// Its values of a wire's user fields; left out while it has none.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    #[merge(with = crate::merge::fields::user)]
    pub user: crate::objects::user::UserValues,
    /// Display choices and defaults-registry values only.
    #[serde(default, skip_serializing_if = "Properties::is_empty")]
    #[merge(with = crate::merge::fields::props)]
    pub display: Properties,
}

impl Wire {
    /// A wire of net `net` between `a` and `b`, first in its net's order, with no values of its own.
    pub fn new(net: NetId, conductor: ConductorId, a: ConnectionPointId, b: ConnectionPointId) -> Self {
        Wire {
            net,
            conductor,
            net_order: 1,
            ends: [a, b],
            order_from: None,
            wire_type: None,
            size: None,
            colours: None,
            number: None,
            potential: None,
            rating: WireInputs::default(),
            current_drawn: None,
            protected_by: None,
            busbar: None,
            length: None,
            user: crate::objects::user::UserValues::new(),
            display: Properties::default(),
        }
    }

    /// The connection point at `end`.
    pub fn end(&self, end: End) -> ConnectionPointId {
        match end {
            End::A => self.ends[0],
            End::B => self.ends[1],
        }
    }

    /// The end at connection point `t`, if the wire ends there (end A first).
    pub fn end_at(&self, t: ConnectionPointId) -> Option<End> {
        End::BOTH.into_iter().find(|e| self.end(*e) == t)
    }

    /// Its values with `other`'s identity, net, order and ends: what a wire made in its place keeps.
    pub fn values_onto(&self, other: &Wire) -> Wire {
        Wire {
            net: other.net,
            conductor: other.conductor,
            net_order: other.net_order,
            ends: other.ends,
            order_from: other.order_from,
            ..self.clone()
        }
    }

    /// Whether `other` differs from it only in values (not in identity or ends): what
    /// [`crate::document::op::Op::ModifyWire`] may change, with the net and the order.
    pub(crate) fn same_wire(&self, other: &Wire) -> bool {
        self.conductor == other.conductor && self.ends == other.ends
    }

    /// Its wire number's text, if it has one.
    pub fn number_text(&self) -> Option<&str> {
        self.number.as_ref().map(|n| n.text.as_str())
    }

    /// Whether its wire number is fixed by hand.
    pub fn number_fixed(&self) -> bool {
        self.number.as_ref().is_some_and(WireNumber::fixed)
    }

    /// Its own values in words, in a fixed order (`("wire number", "24V-07")`), the ones it sets:
    /// for change lists, diffs and the inspector.
    pub fn values(&self) -> Vec<(&'static str, String)> {
        let mut out = vec![("net", self.net.to_string()), ("conductor", self.conductor.to_string()), ("net order", self.net_order.to_string())];
        if let Some(from) = self.order_from {
            out.push(("order chosen, wired from end", if from == End::A { "A".into() } else { "B".into() }));
        }
        if let Some(n) = &self.number {
            out.push(("wire number", n.text.to_string()));
            if n.fixed() {
                out.push(("wire number fixed", "yes".into()));
            }
        }
        out.extend(self.potential.as_ref().map(|p| ("potential", p.to_string())));
        out.extend(self.wire_type.as_ref().map(|t| ("wire type", t.text())));
        out.extend(self.size.map(|s| ("size", s.to_string())));
        out.extend(self.colours.as_ref().map(|c| ("colours", c.to_string())));
        out.extend(self.rating.values());
        out.extend(self.current_drawn.map(|a| ("current_drawn", a.to_string())));
        out.extend(self.protected_by.as_ref().map(|p| ("protected by", p.device.to_string())));
        out.extend(self.length.map(|q| ("length", format!("{q} m"))));
        out.extend(self.busbar.map(|d| ("busbar", d.to_string())));
        out
    }
}

/// A wire number and how it came to be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireNumber {
    pub text: Text<MAX_VALUE_CHARS>,
    /// Typed by a person, or written by the numbering pass (from the plain sequence or a potential's); left out
    /// when automatic from the plain sequence.
    #[serde(default, skip_serializing_if = "NumberKind::is_auto")]
    pub kind: NumberKind,
}

impl WireNumber {
    /// Whether a person fixed it.
    pub fn fixed(&self) -> bool {
        self.kind == NumberKind::Fixed
    }
}

/// How a wire number came to be: what a label reads to know whether the number already says its potential.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum NumberKind {
    /// Written by the numbering pass from the plain sequence (`01`).
    #[default]
    Auto,
    /// Written by the numbering pass from this potential's sequence (`24V-01`): the number says the potential.
    AutoFrom(Text<MAX_VALUE_CHARS>),
    /// Typed by a person and kept by renumbering.
    Fixed,
}

impl NumberKind {
    /// Whether it is [`NumberKind::Auto`] (left out of the record).
    pub fn is_auto(&self) -> bool {
        *self == NumberKind::Auto
    }
}

/// A conductor size: a cross-section in mm², an American wire gauge, or above `4/0 AWG` an area in kcmil.
///
/// Stored as its words: `2.5` (mm²), `18 AWG`, `2/0 AWG`, `250 kcmil`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WireSize {
    Mm2(Mm2),
    Awg(Awg),
    Kcmil(Kcmil),
}

/// The smallest and largest cross-section stored, in mm².
pub(crate) const MM2_RANGE: std::ops::RangeInclusive<f64> = 0.05..=1000.0;

impl WireSize {
    /// The size `text` names: `2.5`, `2.5 mm²`, `2.5mm2`, `18 AWG`, `AWG 18`, `4/0 AWG`, `250 kcmil`, `250 MCM`.
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::wire::WireSize;
    /// assert_eq!(WireSize::parse("2.5 mm²").map(|s| s.to_string()), Some("2.5".into()));
    /// assert_eq!(WireSize::parse("awg18").map(|s| s.to_string()), Some("18 AWG".into()));
    /// assert_eq!(WireSize::parse("2/0 AWG").map(|s| s.to_string()), Some("2/0 AWG".into()));
    /// assert_eq!(WireSize::parse("250 MCM").map(|s| s.to_string()), Some("250 kcmil".into()));
    /// assert_eq!(WireSize::parse("thick"), None);
    /// ```
    pub fn parse(text: &str) -> Option<WireSize> {
        let t = text.trim();
        if t.chars().count() > MAX_VALUE_CHARS {
            return None;
        }
        let lower = t.to_ascii_lowercase();
        if let Some(g) = lower.strip_suffix("awg").or_else(|| lower.strip_prefix("awg")) {
            return Awg::parse(g.trim()).map(WireSize::Awg);
        }
        if let Some(n) = lower.strip_suffix("kcmil").or_else(|| lower.strip_suffix("mcm")) {
            return Kcmil::parse(n.trim()).map(WireSize::Kcmil);
        }
        let n = ["mm\u{b2}", "mm2", "mm^2", "mm"].iter().find_map(|u| lower.strip_suffix(u)).unwrap_or(&lower).trim();
        let n = n.replace(',', ".");
        let (whole, frac) = n.split_once('.').unwrap_or((&n, "0"));
        if !is_digits(whole) || !is_digits(frac) {
            return None;
        }
        let x: f64 = n.parse().ok()?;
        (x.is_finite() && MM2_RANGE.contains(&x)).then_some(WireSize::Mm2(Mm2(x)))
    }

    /// The cross-section in mm², when it is given in mm².
    pub fn mm2(self) -> Option<f64> {
        match self {
            WireSize::Mm2(x) => Some(x.0),
            WireSize::Awg(_) | WireSize::Kcmil(_) => None,
        }
    }

    /// Its area in mm², for a calculation: of 250 kcmil it is 126.7, which is no mm² size. `None` for a gauge, whose area is not worked out.
    pub fn area(self) -> Option<f64> {
        match self {
            WireSize::Mm2(x) => Some(x.0),
            WireSize::Awg(_) => None,
            WireSize::Kcmil(k) => Some(f64::from(k.0) * MM2_PER_KCMIL),
        }
    }

    /// The order sizes are listed in: mm², then AWG, then kcmil, each the thinnest first. It does not say that a size in mm² is
    /// thinner than one in AWG or kcmil.
    pub fn listed(&self, other: &WireSize) -> std::cmp::Ordering {
        match (self, other) {
            (WireSize::Mm2(a), WireSize::Mm2(b)) => a.0.total_cmp(&b.0),
            // A larger gauge is a thinner wire.
            (WireSize::Awg(a), WireSize::Awg(b)) => b.cmp(a),
            (WireSize::Kcmil(a), WireSize::Kcmil(b)) => a.cmp(b),
            (WireSize::Mm2(_), _) | (WireSize::Awg(_), WireSize::Kcmil(_)) => std::cmp::Ordering::Less,
            (_, WireSize::Mm2(_)) | (WireSize::Kcmil(_), WireSize::Awg(_)) => std::cmp::Ordering::Greater,
        }
    }

    /// Whether it is thinner than `other`: every gauge is thinner than any size in kcmil. `None` for one in mm² and one that is not,
    /// which are not compared.
    pub fn thinner_than(&self, other: &WireSize) -> Option<bool> {
        (self.mm2().is_some() == other.mm2().is_some()).then(|| self.listed(other).is_lt())
    }
}

impl WireSize {
    /// With its unit: `2.5 mm²`, `18 AWG`, `250 kcmil`.
    pub fn shown(&self) -> String {
        match self {
            WireSize::Mm2(_) => format!("{self} mm\u{b2}"),
            WireSize::Awg(_) | WireSize::Kcmil(_) => self.to_string(),
        }
    }
}

impl fmt::Display for WireSize {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireSize::Mm2(x) => write!(f, "{}", x.0),
            WireSize::Awg(g) => write!(f, "{g} AWG"),
            WireSize::Kcmil(k) => write!(f, "{k} kcmil"),
        }
    }
}

impl Serialize for WireSize {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// Strict: only the stored form reads.
impl<'de> Deserialize<'de> for WireSize {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        WireSize::parse(&text)
            .filter(|s| s.to_string() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("`{}` is not a wire size (`2.5`, `18 AWG`, `250 kcmil`)", text.escape_debug())))
    }
}

impl schemars::JsonSchema for WireSize {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "WireSize".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "maxLength": MAX_VALUE_CHARS})
    }
}

/// An American wire gauge: 40 (thinnest) to 1, then `1/0` to `4/0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Awg(i8);

impl Awg {
    /// Gauge `n` (1 to 40).
    pub fn gauge(n: u8) -> Option<Awg> {
        i8::try_from(n).ok().filter(|g| (1..=40).contains(g)).map(Awg)
    }

    /// Gauge `n/0` (1 to 4).
    pub(crate) fn aught(n: u8) -> Option<Awg> {
        i8::try_from(n).ok().filter(|g| (1..=4).contains(g)).map(|g| Awg(1 - g))
    }

    fn parse(t: &str) -> Option<Awg> {
        let small = |s: &str| uint(s, 40).and_then(|n| u8::try_from(n).ok());
        if let Some(n) = t.strip_suffix("/0") {
            return small(n).and_then(Awg::aught);
        }
        if t.len() > 1 && t.chars().all(|c| c == '0') {
            return u8::try_from(t.len()).ok().and_then(Awg::aught);
        }
        small(t).and_then(|n| if n == 0 { Awg::aught(1) } else { Awg::gauge(n) })
    }
}

impl fmt::Display for Awg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.0 >= 1 { write!(f, "{}", self.0) } else { write!(f, "{}/0", 1 - self.0) }
    }
}

/// An area in thousands of circular mils, as American wire thicker than `4/0 AWG` is sized: a whole number from 250 to 2000.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kcmil(u16);

/// One kcmil in mm²: a thousand circles of a thousandth of an inch across.
const MM2_PER_KCMIL: f64 = 0.506_707_479;

impl Kcmil {
    fn parse(t: &str) -> Option<Kcmil> {
        uint(t, 2000).and_then(|n| u16::try_from(n).ok()).filter(|n| *n >= 250).map(Kcmil)
    }
}

impl fmt::Display for Kcmil {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A wire's or a core's colours: an ordered list of base colours (green/yellow is
/// `[Green, Yellow]`), written `GN/YE`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Colours(Vec<ConductorColour>);

/// Most base colours in one list.
pub const MAX_COLOURS: usize = 3;

impl Colours {
    /// A list of 1 to [`MAX_COLOURS`] colours.
    pub fn new(list: Vec<ConductorColour>) -> Option<Colours> {
        (!list.is_empty() && list.len() <= MAX_COLOURS).then_some(Colours(list))
    }

    /// The colours `text` names, in any form and case, separated by `/`, `-`, `+`, spaces or
    /// commas; two- or three-letter codes may run together (`GNYE`, `GRNYEL`).
    ///
    /// # Example
    /// ```
    /// use ecad_model::objects::wire::Colours;
    /// assert_eq!(Colours::parse("GNYE").map(|c| c.to_string()), Some("GN/YE".into()));
    /// assert_eq!(Colours::parse("green / yellow").map(|c| c.to_string()), Some("GN/YE".into()));
    /// assert_eq!(Colours::parse("blu").map(|c| c.to_string()), Some("BU".into()));
    /// assert_eq!(Colours::parse("GRNYEL").map(|c| c.to_string()), Some("GN/YE".into()));
    /// assert_eq!(Colours::parse("tartan"), None);
    /// ```
    pub fn parse(text: &str) -> Option<Colours> {
        let t = text.trim();
        if t.is_empty() || t.chars().count() > MAX_VALUE_CHARS {
            return None;
        }
        let mut list = Vec::new();
        for part in t.split(['/', '-', '+', ' ', ',']).filter(|p| !p.is_empty()) {
            if let Some(c) = ConductorColour::parse(part) {
                list.push(c);
                continue;
            }
            // Codes of one length run together (`GNYE`, `GRNYEL`).
            let chars: Vec<char> = part.chars().collect();
            let run = |n: usize| -> Option<Vec<ConductorColour>> {
                if !chars.len().is_multiple_of(n) {
                    return None;
                }
                chars
                    .chunks(n)
                    .map(|code| {
                        let code: String = code.iter().collect();
                        let form = |c: &ConductorColour| if n == 2 { &c.forms().code2 } else { &c.forms().code3 };
                        ConductorColour::ALL.iter().copied().find(|c| form(c).eq_ignore_ascii_case(&code))
                    })
                    .collect()
            };
            list.extend(run(2).or_else(|| run(3))?);
        }
        Colours::new(list)
    }

    /// The colours, in order.
    pub fn list(&self) -> &[ConductorColour] {
        &self.0
    }
}

impl fmt::Display for Colours {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, c) in self.0.iter().enumerate() {
            f.write_str(if i == 0 { "" } else { "/" })?;
            f.write_str(&c.forms().code2)?;
        }
        Ok(())
    }
}

impl Serialize for Colours {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// Strict: only the stored form (2-letter codes joined by `/`) reads.
impl<'de> Deserialize<'de> for Colours {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Colours::parse(&text)
            .filter(|c| c.to_string() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("`{}` is not a colour list (`BU`, `GN/YE`)", text.escape_debug())))
    }
}

impl schemars::JsonSchema for Colours {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Colours".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "pattern": "^[A-Z]{2}(/[A-Z]{2}){0,2}$"})
    }
}

crate::word_enum! {
    /// How a wire's or cable's current capacity Iz is found.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Basis {
        /// The wire type's or cable type's rated current, derated.
        Datasheet,
        /// The project's rating table.
        Table,
        /// A value typed on the wire or cable ([`WireInputs::manual`]).
        Manual,
    }
}

crate::word_enum! {
    /// A cable's installation method (IEC 60364-5-52 reference methods).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum InstallMethod {
        #[strum(serialize = "A1")]
        A1,
        #[strum(serialize = "A2")]
        A2,
        #[strum(serialize = "B1")]
        B1,
        #[strum(serialize = "B2")]
        B2,
        #[strum(serialize = "C")]
        C,
        #[strum(serialize = "D1")]
        D1,
        #[strum(serialize = "D2")]
        D2,
        #[strum(serialize = "E")]
        E,
        #[strum(serialize = "F")]
        F,
        #[strum(serialize = "G")]
        G,
    }
}

crate::word_enum! {
    /// The supply a circuit is on, for the volt drop and the loaded conductors.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum SupplySystem {
        /// Single-phase AC: two loaded conductors.
        Ac1,
        /// Three-phase AC: three loaded conductors.
        Ac3,
        /// DC: two loaded conductors.
        Dc,
    }
}

impl SupplySystem {
    /// The loaded conductors of the circuit.
    pub fn loaded(self) -> u8 {
        match self {
            SupplySystem::Ac3 => 3,
            SupplySystem::Ac1 | SupplySystem::Dc => 2,
        }
    }
}

/// A wire's bundling or a cable's grouping: a factor, or a circuit count the
/// rating table turns into one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Bundling {
    Factor(f64),
    Circuits(u8),
}

/// The bounds of every rating input.
pub(crate) mod bounds {
    use std::ops::RangeInclusive;

    /// Iz typed by hand, and a load, in amperes (0 is refused).
    pub(crate) const AMPS: RangeInclusive<f64> = 0.0..=6300.0;
    /// A bundling or grouping factor.
    pub(crate) const FACTOR: RangeInclusive<f64> = 0.30..=1.00;
    /// A circuit count.
    pub(crate) const CIRCUITS: RangeInclusive<u8> = 1..=20;
    /// An ambient temperature, °C.
    pub(crate) const AMBIENT: RangeInclusive<f64> = -40.0..=90.0;
    /// A supply voltage.
    pub(crate) const VOLTS: RangeInclusive<f64> = 1.0..=1000.0;
    /// A volt-drop limit, %.
    pub(crate) const VD_LIMIT: RangeInclusive<f64> = 0.5..=20.0;
}

/// Whether `a` is a current within [`bounds::AMPS`] (above 0).
pub(crate) fn amps_ok(a: Amps) -> bool {
    a.0.is_finite() && a.0 > 0.0 && bounds::AMPS.contains(&a.0)
}

impl Bundling {
    /// Whether it is within its bounds.
    pub fn ok(self) -> bool {
        match self {
            Bundling::Factor(f) => f.is_finite() && bounds::FACTOR.contains(&f),
            Bundling::Circuits(n) => bounds::CIRCUITS.contains(&n),
        }
    }
}

/// The protective device a wire or a cable names, and which of its fuses when it has several. Deleting the device, or the
/// terminal, clears every `protected_by` that names it in the same transaction; one read from a file that names nothing
/// is a check row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProtectedBy {
    pub device: DeviceId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuse: Option<FuseOf>,
}

/// One fuse of a device that has several.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FuseOf {
    /// A fuse bank's, by the number of its output (`-F01:3`).
    Output(std::num::NonZeroU8),
    /// A strip's fuse terminal, which it stays when the terminal is numbered again.
    Terminal(crate::naming::id::StripItemId),
}

impl FuseOf {
    /// The fuse of `device` that `label` names: a bank's output by its number, a strip's fuse terminal by its label.
    pub fn named(device: &crate::Device, label: &str) -> Option<FuseOf> {
        let Some(strip) = device.device_type.as_strip() else { return label.parse().ok().map(FuseOf::Output) };
        let is_it = |b: &crate::objects::devices::TerminalBlock| {
            b.label.as_str() == label && matches!(b.function, crate::objects::devices::BlockFunction::Fuse(_))
        };
        strip.blocks().find(|(_, b)| is_it(b)).map(|(id, _)| FuseOf::Terminal(id))
    }

    /// What it is called on `device`; none when it has no such fuse.
    pub fn label(self, device: &crate::Device) -> Option<String> {
        match (self, &device.device_type) {
            (FuseOf::Terminal(id), crate::DeviceType::TerminalStrip(s)) => s.blocks().find(|(i, _)| *i == id).map(|(_, b)| b.label.to_string()),
            (FuseOf::Output(n), crate::DeviceType::Protection(_)) => Some(n.to_string()),
            _ => None,
        }
    }
}

/// The first of `of` that is out of its bounds.
fn first_out(of: &[(&'static str, bool)]) -> Result<(), OutOfBounds> {
    of.iter().find(|(_, ok)| !ok).map_or(Ok(()), |(name, _)| Err(OutOfBounds(name)))
}

/// Whether `x`, when given, is within `r`.
fn within(x: Option<f64>, r: &std::ops::RangeInclusive<f64>) -> bool {
    x.is_none_or(|x| x.is_finite() && r.contains(&x))
}

/// The rating inputs a panel wire holds of its own: each overrides the project default.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "RawWireInputs")]
pub struct WireInputs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// Iz typed by hand, for [`Basis::Manual`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundling: Option<Bundling>,
}

impl WireInputs {
    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        *self == WireInputs::default()
    }

    /// The inputs it sets, in words (`("rating basis", "manual")`), in a fixed order.
    pub fn values(&self) -> Vec<(&'static str, String)> {
        use crate::naming::words::Word;
        let bundling = |b| match b {
            Bundling::Factor(f) => format!("{f:.2}"),
            Bundling::Circuits(n) => format!("{n} circuits"),
        };
        let all = [
            ("rating basis", self.basis.map(|b| b.word().to_string())),
            ("rating manual", self.manual.map(|a| a.to_string())),
            ("rating bundling", self.bundling.map(bundling)),
        ];
        all.into_iter().filter_map(|(name, v)| Some((name, v?))).collect()
    }

    fn in_bounds(&self) -> Result<(), OutOfBounds> {
        first_out(&[("manual", self.manual.is_none_or(amps_ok)), ("bundling", self.bundling.is_none_or(Bundling::ok))])
    }
}

/// The rating inputs a cable holds of its own: each overrides the project default.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "RawCableInputs")]
pub struct CableInputs {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basis: Option<Basis>,
    /// Iz typed by hand, for [`Basis::Manual`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual: Option<Amps>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<InstallMethod>,
    /// The temperature around it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Celsius>,
    /// How many circuits are grouped, itself among them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grouped: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<Volts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<SupplySystem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vd_limit: Option<Percent>,
}

impl CableInputs {
    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        *self == CableInputs::default()
    }

    /// The inputs it sets, in words, in a fixed order.
    pub fn values(&self) -> Vec<(&'static str, String)> {
        use crate::naming::words::Word;
        let all = [
            ("rating basis", self.basis.map(|b| b.word().to_string())),
            ("rating manual", self.manual.map(|a| a.to_string())),
            ("rating method", self.method.map(|m| m.word().to_string())),
            ("rating ambient", self.ambient.map(|c| c.to_string())),
            ("rating grouped", self.grouped.map(|n| n.to_string())),
            ("rating voltage", self.voltage.map(|v| v.to_string())),
            ("rating system", self.system.map(|s| s.word().to_string())),
            ("rating volt-drop limit", self.vd_limit.map(|p| p.to_string())),
        ];
        all.into_iter().filter_map(|(name, v)| Some((name, v?))).collect()
    }

    fn in_bounds(&self) -> Result<(), OutOfBounds> {
        first_out(&[
            ("manual", self.manual.is_none_or(amps_ok)),
            ("ambient", within(self.ambient.map(|c| c.0), &bounds::AMBIENT)),
            ("grouped", self.grouped.is_none_or(|n| bounds::CIRCUITS.contains(&n))),
            ("voltage", within(self.voltage.map(|v| v.0), &bounds::VOLTS)),
            ("vd_limit", within(self.vd_limit.map(|p| p.0), &bounds::VD_LIMIT)),
        ])
    }
}

/// [`WireInputs`] as written, checked against the bounds on reading.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWireInputs {
    #[serde(default)]
    basis: Option<Basis>,
    #[serde(default)]
    manual: Option<Amps>,
    #[serde(default)]
    bundling: Option<Bundling>,
}

/// [`CableInputs`] as written, checked against the bounds on reading.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCableInputs {
    #[serde(default)]
    basis: Option<Basis>,
    #[serde(default)]
    manual: Option<Amps>,
    #[serde(default)]
    method: Option<InstallMethod>,
    #[serde(default)]
    ambient: Option<Celsius>,
    #[serde(default)]
    grouped: Option<u8>,
    #[serde(default)]
    voltage: Option<Volts>,
    #[serde(default)]
    system: Option<SupplySystem>,
    #[serde(default)]
    vd_limit: Option<Percent>,
}

/// A stored rating input out of its bounds: the input's name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("rating input `{0}` is out of its bounds")]
pub(crate) struct OutOfBounds(pub &'static str);

impl TryFrom<RawWireInputs> for WireInputs {
    type Error = OutOfBounds;

    fn try_from(r: RawWireInputs) -> Result<Self, OutOfBounds> {
        let RawWireInputs { basis, manual, bundling } = r;
        let c = WireInputs { basis, manual, bundling };
        c.in_bounds().map(|()| c)
    }
}

impl TryFrom<RawCableInputs> for CableInputs {
    type Error = OutOfBounds;

    fn try_from(r: RawCableInputs) -> Result<Self, OutOfBounds> {
        let RawCableInputs { basis, manual, method, ambient, grouped, voltage, system, vd_limit } = r;
        let c = CableInputs { basis, manual, method, ambient, grouped, voltage, system, vd_limit };
        c.in_bounds().map(|()| c)
    }
}
