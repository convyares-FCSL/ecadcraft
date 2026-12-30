//! Cable types: the `cable` catalogue's typed
//! record, and the named core colour schemes a type may take its core colours from.
//!
//! The schemes' colours are built-in data (`ecad-electrical`'s `defaults/core_schemes.toml`);
//! which colours a cable's cores get is worked out there (`styles::cable`).

#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::geometry::units::{Mm, Volts};
use crate::naming::text::Text;
use crate::objects::styles::wire::ConductorRating;
use crate::objects::wire::{Colours, WireSize};

crate::word_enum! {
    /// A cable's screen.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Shield {
        None,
        Overall,
        Pairs,
        #[strum(serialize = "overall+pairs")]
        OverallAndPairs,
    }
}

crate::word_enum! {
    /// A named core colour scheme: how a cable type's cores are coloured, by
    /// core count. The colours are built-in data.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum CoreScheme {
        /// Power cables: brown, black, grey, blue and green/yellow by core count (HD 308);
        /// numbered black cores from six cores up.
        Harmonised,
        /// Black cores printed with numbers, and a green/yellow earth core.
        Numbered,
        /// Data cables: DIN 47100's sequence without repeated colours.
        Din47100,
        /// Control cables: ICEA method 1, a base colour with a tracer.
        IceaK2,
    }
}

crate::word_enum! {
    /// How a cable is supplied, which says how the BOM counts it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
    pub enum Supplied {
        /// Cut from a reel: bought by the metre.
        #[default]
        Reel,
        /// Bought made up, one piece per cable.
        Premade,
    }
}

/// The most cores a type's explicit colour list names.
pub const MAX_CORES: usize = 64;

/// A cable type's explicit core colours, in core order: `BN,BK,GY,GN/YE`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreColours(Vec<Colours>);

impl CoreColours {
    /// A list of 1 to [`MAX_CORES`] cores.
    pub fn new(list: Vec<Colours>) -> Option<CoreColours> {
        (!list.is_empty() && list.len() <= MAX_CORES).then_some(CoreColours(list))
    }

    /// The cores `text` names, comma separated, each in any form [`Colours::parse`] reads.
    pub fn parse(text: &str) -> Option<CoreColours> {
        CoreColours::new(text.split(',').map(Colours::parse).collect::<Option<Vec<_>>>()?)
    }

    /// The cores' colours, in order.
    pub fn list(&self) -> &[Colours] {
        &self.0
    }
}

impl fmt::Display for CoreColours {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0.iter().map(ToString::to_string).collect::<Vec<_>>().join(","))
    }
}

impl Serialize for CoreColours {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for CoreColours {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        CoreColours::parse(&text)
            .filter(|c| c.to_string() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("{text:?} is not a list of core colours (BN,BK,GY,GN/YE)")))
    }
}

/// Most cores an offer names.
pub const MAX_OFFER_CORES: usize = 100;

crate::word_enum! {
    /// Whether a counted core offer says one of its cores is the earth core.
    ///
    /// # Semantics
    /// - `With` (`7G`): the last core is the green-yellow earth core.
    /// - `Without` (`7X`): no core is an earth core.
    /// - `Unsaid` (`7`, `3x2.5`): the offer does not say.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Earth {
        With,
        Without,
        #[default]
        Unsaid,
    }
}

impl Earth {
    /// Whether it is the default, unsaid.
    pub fn is_unsaid(&self) -> bool {
        *self == Earth::Unsaid
    }
}

/// The label of the earth core a `G` offer names.
pub const EARTH_LABEL: &str = "GNYE";

/// The names of the cores of a pair or a triple, after its number.
const IN_GROUP: [char; 3] = ['a', 'b', 'c'];

/// So many cores, pairs or triples of one size.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizedCores {
    /// How many cores, or how many pairs or triples.
    pub n: u16,
    /// How many cores are together: 1, or 2 in pairs and 3 in triples.
    #[serde(default = "alone", skip_serializing_if = "is_alone")]
    pub per_group: u8,
    #[serde(default, skip_serializing_if = "Earth::is_unsaid")]
    pub earth: Earth,
    pub size: WireSize,
}

fn alone() -> u8 {
    1
}

fn is_alone(n: &u8) -> bool {
    *n == 1
}

/// `4G2.5`, `2x1.5`, `2x2x0.5`.
impl fmt::Display for SizedCores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (n, size) = (self.n, self.size);
        match (self.per_group, self.earth) {
            (1, Earth::With) => write!(f, "{n}G{size}"),
            (1, Earth::Without) => write!(f, "{n}X{size}"),
            (1, Earth::Unsaid) => write!(f, "{n}x{size}"),
            (per, _) => write!(f, "{n}x{per}x{size}"),
        }
    }
}

/// Why cores by size are not well formed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BySizeRefused {
    #[error("cores by size are two parts or more")]
    OnePart,
    #[error("each part has at least 1 core, alone, in pairs or in triples")]
    Part,
    #[error("a cable offers at most {MAX_OFFER_CORES} cores")]
    TooMany,
    #[error("a cable has one green-yellow core, which is in no pair")]
    Earth,
}

/// Cores of more than one size (`4G2.5+2x1.5`): two parts or more, each with one size.
///
/// # Semantics
/// - The cores are named as an offer of one size names them: `1`, `2`… over all the parts, the green-yellow one
///   [`EARTH_LABEL`], last; pairs `1a`, `1b`, `2a`….
/// - Each core has the size of its part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Vec<SizedCores>", into = "Vec<SizedCores>")]
pub struct CoresBySize(Vec<SizedCores>);

impl CoresBySize {
    /// The parts, in the order they are written.
    pub fn parts(&self) -> &[SizedCores] {
        &self.0
    }

    /// The cores, pairs and triples in the order they are named, each as its cores.
    pub fn units(&self) -> Vec<Vec<OfferedCore>> {
        let (mut groups, mut plain) = (0u16, 0u16);
        let mut out = Vec::new();
        for p in &self.0 {
            let size = Some(p.size);
            for _ in 0..p.n.saturating_sub(u16::from(p.earth == Earth::With)) {
                out.push(if p.per_group > 1 {
                    groups = groups.saturating_add(1);
                    let named = IN_GROUP.iter().take(usize::from(p.per_group));
                    named.map(|l| OfferedCore { label: format!("{groups}{l}"), earth: false, group: Some(groups), size }).collect()
                } else {
                    plain = plain.saturating_add(1);
                    vec![OfferedCore { label: plain.to_string(), earth: false, group: None, size }]
                });
            }
        }
        let earth = self.0.iter().find(|p| p.earth == Earth::With);
        out.extend(earth.map(|p| vec![OfferedCore { label: EARTH_LABEL.to_string(), earth: true, group: None, size: Some(p.size) }]));
        out
    }
}

impl TryFrom<Vec<SizedCores>> for CoresBySize {
    type Error = BySizeRefused;

    fn try_from(parts: Vec<SizedCores>) -> Result<CoresBySize, BySizeRefused> {
        if parts.len() < 2 {
            return Err(BySizeRefused::OnePart);
        }
        if parts.iter().any(|p| p.n == 0 || !(1..=3).contains(&p.per_group)) {
            return Err(BySizeRefused::Part);
        }
        if parts.iter().map(|p| usize::from(p.n) * usize::from(p.per_group)).sum::<usize>() > MAX_OFFER_CORES {
            return Err(BySizeRefused::TooMany);
        }
        let mut earth = parts.iter().filter(|p| p.earth == Earth::With);
        if earth.next().is_some_and(|p| p.per_group > 1) || earth.next().is_some() {
            return Err(BySizeRefused::Earth);
        }
        Ok(CoresBySize(parts))
    }
}

impl From<CoresBySize> for Vec<SizedCores> {
    fn from(c: CoresBySize) -> Vec<SizedCores> {
        c.0
    }
}

/// What cores a cable offers, as typed: a count, a count of groups, cores by size, or a list of labels.
///
/// # Semantics
/// - `Counted { n, earth, size }` (`7`, `7G`, `5X`, `7G1.5`, `3x2.5`): cores `1`…`n`; with an
///   earth, the last is the green-yellow core [`EARTH_LABEL`].
/// - `Grouped { groups, per_group, size }` (`4x2x0.25`): pairs (2) or triples (3), cores `1a`,
///   `1b`, `2a`…, each core knowing its group.
/// - `BySize(parts)` (`4G2.5+2x1.5`): cores of more than one size, as a cable type has them ([`CoresBySize`]). A cable of its own
///   cores has their names as its offer, and on each core the size that is not the offer's.
/// - `Listed(labels)` (`BN, BK, GY`): one core per label, as typed. A label is a name, never read
///   for a colour.
///
/// `size` is the cores' cross-section the offer names; a core's own size wins over it, and it
/// wins over the cable type's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum CoreOffer {
    Counted {
        n: u16,
        #[serde(default, skip_serializing_if = "Earth::is_unsaid")]
        earth: Earth,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<WireSize>,
    },
    Grouped {
        groups: u16,
        per_group: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<WireSize>,
    },
    BySize(CoresBySize),
    Listed(Vec<crate::CoreLabel>),
}

/// One core an offer names.
#[derive(Debug, Clone, PartialEq)]
pub struct OfferedCore {
    pub label: String,
    /// The green-yellow earth core of a `G` offer.
    pub earth: bool,
    /// Its group (1, 2…) in a grouped offer.
    pub group: Option<u16>,
    /// The size the offer gives it.
    pub size: Option<WireSize>,
}

impl CoreOffer {
    /// The cores it names, in core order (at most [`MAX_OFFER_CORES`]).
    pub fn cores(&self) -> Vec<OfferedCore> {
        let size = self.size();
        let plain = |label: String| OfferedCore { label, earth: false, group: None, size };
        match self {
            CoreOffer::Counted { n, earth, .. } => {
                let n = usize::from(*n).min(MAX_OFFER_CORES);
                (1..=n)
                    .map(|i| match earth {
                        Earth::With if i == n => OfferedCore { label: EARTH_LABEL.to_string(), earth: true, group: None, size },
                        Earth::With | Earth::Without | Earth::Unsaid => plain(i.to_string()),
                    })
                    .collect()
            }
            CoreOffer::Grouped { groups, per_group, .. } => {
                let per = usize::from(*per_group);
                (1..=*groups)
                    .flat_map(|g| {
                        IN_GROUP.iter().take(per).map(move |l| OfferedCore { label: format!("{g}{l}"), earth: false, group: Some(g), size })
                    })
                    .take(MAX_OFFER_CORES)
                    .collect()
            }
            CoreOffer::BySize(by) => by.units().into_iter().flatten().collect(),
            CoreOffer::Listed(labels) => labels.iter().take(MAX_OFFER_CORES).map(|l| plain(l.to_string())).collect(),
        }
    }

    /// The labels of [`CoreOffer::cores`].
    pub fn labels(&self) -> Vec<String> {
        self.cores().into_iter().map(|c| c.label).collect()
    }

    /// The one cross-section it names for all its cores.
    pub fn size(&self) -> Option<WireSize> {
        match self {
            CoreOffer::Counted { size, .. } | CoreOffer::Grouped { size, .. } => *size,
            CoreOffer::BySize(_) | CoreOffer::Listed(_) => None,
        }
    }
}

/// As typed: `7G1.5`, `5X`, `3x2.5`, `4x2x0.25`, `4G2.5+2x1.5`, `BN, BK`.
impl fmt::Display for CoreOffer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let size = |s: &Option<WireSize>| s.map(|s| s.to_string()).unwrap_or_default();
        match self {
            CoreOffer::Counted { n, earth: Earth::With, size: s } => write!(f, "{n}G{}", size(s)),
            CoreOffer::Counted { n, earth: Earth::Without, size: s } => write!(f, "{n}X{}", size(s)),
            CoreOffer::Counted { n, earth: Earth::Unsaid, size: None } => write!(f, "{n}"),
            CoreOffer::Counted { n, earth: Earth::Unsaid, size: Some(s) } => write!(f, "{n}x{s}"),
            CoreOffer::Grouped { groups, per_group, size: None } => write!(f, "{groups}x{per_group}"),
            CoreOffer::Grouped { groups, per_group, size: Some(s) } => write!(f, "{groups}x{per_group}x{s}"),
            CoreOffer::BySize(by) => f.write_str(&by.parts().iter().map(ToString::to_string).collect::<Vec<_>>().join("+")),
            CoreOffer::Listed(l) => f.write_str(&l.iter().map(|c| c.as_str()).collect::<Vec<_>>().join(", ")),
        }
    }
}

/// The highest voltage a cable may be rated for, in volts.
const MAX_CABLE_VOLTS: f64 = 1_000_000.0;

/// The voltage a cable is made for: `300/500 V`, a conductor to earth and between conductors, or one voltage (`600 V`),
/// which is the one between conductors.
///
/// # Invariants
/// Each voltage is more than 0 and at most 1 MV, and the one to earth is not above the one between conductors.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, try_from = "RawVoltage")]
pub struct CableVoltage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to_earth: Option<Volts>,
    between: Volts,
}

/// A stored rated voltage that breaks [`CableVoltage`]'s rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a rated voltage is more than 0 V, to earth not above between conductors")]
pub struct NotACableVoltage;

/// A stored [`CableVoltage`], before its rule is checked.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVoltage {
    #[serde(default)]
    to_earth: Option<Volts>,
    between: Volts,
}

impl TryFrom<RawVoltage> for CableVoltage {
    type Error = NotACableVoltage;

    fn try_from(r: RawVoltage) -> Result<Self, NotACableVoltage> {
        CableVoltage::new(r.to_earth, r.between).ok_or(NotACableVoltage)
    }
}

impl CableVoltage {
    /// The rated voltage of these two; `None` when it breaks the rule.
    pub fn new(to_earth: Option<Volts>, between: Volts) -> Option<CableVoltage> {
        let ok = |v: Volts| v.0.is_finite() && v.0 > 0.0 && v.0 <= MAX_CABLE_VOLTS;
        (ok(between) && to_earth.is_none_or(|e| ok(e) && e.0 <= between.0)).then_some(CableVoltage { to_earth, between })
    }

    /// As people and datasheets write it: `300/500 V`, `450/750`, `0.6/1 kV`, `0,6/1 kV`, `600 V`.
    pub fn parse(text: &str) -> Option<CableVoltage> {
        let t = text.trim();
        let bare = t.strip_suffix(['V', 'v']).unwrap_or(t);
        let (body, times) = bare.strip_suffix(['k', 'K']).filter(|_| bare.len() < t.len()).map_or((bare, 1.0), |b| (b, 1000.0));
        // Thousandths of a volt, so that `0.6 kV` is 600 V and not nearly so.
        let volts = |s: &str| crate::objects::devices::reading::decimal(s).map(|v| Volts((v * times * 1000.0).round() / 1000.0));
        match body.split_once('/') {
            Some((earth, between)) => CableVoltage::new(Some(volts(earth)?), volts(between)?),
            None => CableVoltage::new(None, volts(body)?),
        }
    }

    /// The highest voltage of a conductor to earth, when it says one.
    pub fn to_earth(self) -> Option<Volts> {
        self.to_earth
    }

    /// The highest voltage between two conductors.
    pub fn between(self) -> Volts {
        self.between
    }

    /// Whether it is made for a circuit with `between` two conductors and `to_earth` from one to earth (`None`: not known).
    pub fn covers(self, between: Volts, to_earth: Option<Volts>) -> bool {
        between.0 <= self.between.0 && self.to_earth.zip(to_earth).is_none_or(|(rated, has)| has.0 <= rated.0)
    }
}

/// `300/500 V`, `600 V`.
impl fmt::Display for CableVoltage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let n = |v: Volts| crate::geometry::units::number_text(v.0, "");
        if let Some(e) = self.to_earth {
            write!(f, "{}/", n(e))?;
        }
        write!(f, "{} V", n(self.between))
    }
}

/// Most characters of a cable type's sheath and of its approvals.
pub const MAX_WORDS: usize = 64;

/// A cable type: what a standard or a project says about one. `None` inherits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CableType {
    /// The cores' size, where its core offer names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<WireSize>,
    /// The current its cores carry at the temperature it is given at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<crate::geometry::units::Amps>,
    #[serde(default, skip_serializing_if = "ConductorRating::is_empty")]
    pub rating: ConductorRating,
    /// The cores' colours, in core order; when set, the scheme is not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_colours: Option<CoreColours>,
    /// The scheme the cores' colours come from, by core count.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub core_scheme: Option<CoreScheme>,
    /// What a cable of this type is bought as: manufacturer and part number, supplier and supplier part number, description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<crate::objects::parts::PartLine>,
    /// The core offer a cable of this type gets when it has none of its own (`4G`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cores: Option<CoreOffer>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shield: Option<Shield>,
    /// Whether it has armour (steel wire or tape): its glands clamp it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub armoured: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outer_diameter: Option<Mm>,
    /// The voltage it is made for (`300/500 V`), checked against the supply of a cable's cores.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_voltage: Option<CableVoltage>,
    /// What its sheath is made of, as its datasheet says (`PVC`, `PUR`, `LSZH`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sheath: Option<Text<MAX_WORDS>>,
    /// The approvals it has, as its datasheet says (`VDE, UL/CSA`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approval: Option<Text<MAX_WORDS>>,
    /// How it is supplied; blank: cut from a reel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplied: Option<Supplied>,
}

impl CableType {
    /// The fields it sets, as `(key, stored text)`, in field order.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let r = &self.rating;
        let word = |w: &dyn Fn() -> &'static str| w().to_string();
        let mut out: Vec<(&'static str, String)> = Vec::new();
        let mut put = |k: &'static str, v: Option<String>| {
            if let Some(v) = v {
                out.push((k, v));
            }
        };
        put("size", self.size.map(|v| v.to_string()));
        put("material", r.material.map(|v| word(&|| crate::naming::words::Word::word(v))));
        put("max_temperature", r.max_temperature.map(|v| v.0.to_string()));
        put("conductor_class", r.conductor_class.map(|v| word(&|| crate::naming::words::Word::word(v))));
        put("rated_current", self.rated_current.map(|v| v.0.to_string()));
        put("rated_at", r.rated_at.map(|v| v.0.to_string()));
        put("core_colours", self.core_colours.as_ref().map(ToString::to_string));
        put("core_scheme", self.core_scheme.map(|v| word(&|| crate::naming::words::Word::word(v))));
        let part = self.part.as_ref();
        put("manufacturer_part_no", part.and_then(|p| p.manufacturer_part_no()).map(str::to_string));
        put("manufacturer", part.and_then(|p| p.manufacturer()).map(str::to_string));
        put("description", part.and_then(|p| p.description.as_ref()).map(ToString::to_string));
        put("supplier", part.and_then(|p| p.supplier()).map(str::to_string));
        put("supplier_part_no", part.and_then(|p| p.supplier_part_no()).map(str::to_string));
        put("pack_size", part.filter(|p| !p.pack_size.is_empty()).map(|p| p.pack_size.to_string()));
        put("on_bom", part.and_then(|p| p.on_bom).map(|v| crate::naming::words::flag_word(v != crate::objects::parts::OnBom::LeftOut).to_string()));
        put("supplied", self.supplied.map(|v| word(&|| crate::naming::words::Word::word(v))));
        put("cores", self.cores.as_ref().map(ToString::to_string));
        put("shield", self.shield.map(|v| word(&|| crate::naming::words::Word::word(v))));
        put("armoured", self.armoured.map(|v| word(&|| crate::naming::words::flag_word(v))));
        put("outer_diameter", self.outer_diameter.map(|v| v.0.to_string()));
        put("rated_voltage", self.rated_voltage.map(|v| v.to_string()));
        put("sheath", self.sheath.as_ref().map(ToString::to_string));
        put("approval", self.approval.as_ref().map(ToString::to_string));
        out
    }
}
