//! What Power stores: the project's diversity groups, a device's typed power values (part of its
//! datasheet values) and an enclosure's heat conditions.
//!
//! Every number here is typed by the user from a datasheet or a manufacturer's data; nothing is built in.
//! The load tree, the sums and the heat budget are derived from these and the drawing, never stored.
//!
//! This module excludes the calculations (`ecad-electrical`'s `circuits` and `panel` folders) and
//! the heat-transfer catalogue (a style catalogue).
#![deny(clippy::wildcard_enum_match_arm)]

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::geometry::units::{Amps, Celsius, Percent, Watts};

/// Most characters of a diversity group's name.
pub const MAX_GROUP_NAME: usize = 32;
/// A diversity group's name (`Valves`).
pub type GroupName = crate::naming::text::Text<MAX_GROUP_NAME>;
/// Most diversity groups a project has.
pub const MAX_GROUPS: usize = 200;
/// The largest count of a group's members on at once.
pub const MAX_ON_AT_ONCE: u32 = 10_000;

/// The project's power settings: its diversity groups.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerSettings {
    /// Loads that are not all on at once, by name; empty by default.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<DiversityGroup>,
}

impl PowerSettings {
    /// Whether nothing is set (left out of the file).
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// The group named `name` (case does not matter).
    pub fn group(&self, name: &str) -> Option<&DiversityGroup> {
        self.groups.iter().find(|g| g.name.as_str().eq_ignore_ascii_case(name.trim()))
    }

    /// Why it is not well formed, if it is not: too many groups, a name twice, or a group whose
    /// count or factor is out of range.
    pub fn problem(&self) -> Option<String> {
        if self.groups.len() > MAX_GROUPS {
            return Some(format!("a project has at most {MAX_GROUPS} diversity groups"));
        }
        let mut seen = std::collections::BTreeSet::new();
        for g in &self.groups {
            if g.name.as_str().trim().is_empty() || !seen.insert(g.name.as_str().to_lowercase()) {
                return Some(format!("diversity group \"{}\" is empty or listed twice", g.name));
            }
            if let Some(p) = g.on.problem() {
                return Some(format!("diversity group {}: {p}", g.name));
            }
        }
        None
    }
}

/// Loads that are not all on at once, named by the designer (`4 of 6 valves`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiversityGroup {
    pub name: GroupName,
    /// How many of its members count.
    pub on: OnAtOnce,
}

/// How much of a diversity group counts.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OnAtOnce {
    /// At most this many members on at once: the largest ones count.
    Count(u32),
    /// The members' sum times this share.
    Factor(Percent),
}

impl OnAtOnce {
    /// Why it is out of range, if it is: a count of 1 to 10 000, a factor of more than 0 to 100 %.
    pub fn problem(&self) -> Option<String> {
        match *self {
            OnAtOnce::Count(n) if !(1..=MAX_ON_AT_ONCE).contains(&n) => Some(format!("on at once must be 1 to {MAX_ON_AT_ONCE}")),
            OnAtOnce::Factor(Percent(f)) if !(f.is_finite() && f > 0.0 && f <= 100.0) => {
                Some("a factor must be more than 0 and at most 100 %".into())
            }
            OnAtOnce::Count(_) | OnAtOnce::Factor(_) => None,
        }
    }

    /// As people write it: `4` or `70 %`.
    pub fn shown(&self) -> String {
        match self {
            OnAtOnce::Count(n) => n.to_string(),
            OnAtOnce::Factor(Percent(f)) => format!("{f} %"),
        }
    }
}

/// How a source's capacity falls with the temperature around it: from `from`, `slope` percent per
/// kelvin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Derating {
    pub from: Celsius,
    /// Percent of the rated current lost per kelvin above `from`.
    pub slope: Percent,
}

/// What a device does to an enclosure's air, from its datasheet.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Climate {
    /// A fan moving this much air, cubic metres per hour.
    Fan { airflow: f64 },
    /// A heater of this power.
    Heater { power: Watts },
}

/// The power values typed from a device's datasheet. Part of
/// [`crate::objects::panel::Datasheet`]; every field is left out while not typed. A power supply's
/// efficiency and input current are its own rating fields, not repeated here.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Merge3)]
#[serde(default, deny_unknown_fields)]
pub struct PowerValues {
    /// The heat it gives off at its rated load.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat_loss: Option<Watts>,
    /// The current it draws when running, for a device whose group has no current field of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_drawn: Option<Amps>,
    /// The current it takes for a short time at switch-on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inrush: Option<Amps>,
    /// The current a source gives for a short time, above its rating.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boost: Option<Amps>,
    /// How a source's capacity falls with temperature.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub derating: Option<Derating>,
    /// A fan or a heater.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[merge(label = "cooling or heating")]
    pub climate: Option<Climate>,
    /// The diversity group it belongs to, by name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diversity_group: Option<GroupName>,
}

/// The highest heat loss or heater power typed.
pub const MAX_WATTS: f64 = 10_000.0;
/// The highest fan airflow typed, cubic metres per hour.
pub const MAX_AIRFLOW: f64 = 10_000.0;
/// The lowest current typed, amperes.
pub const MIN_AMPS: f64 = 0.001;
/// The highest current typed, amperes.
pub const MAX_AMPS: f64 = 6_300.0;
/// The range of a derating's start temperature.
pub const DERATING_FROM: std::ops::RangeInclusive<f64> = -40.0..=90.0;
/// The highest derating slope, percent per kelvin.
pub const MAX_SLOPE: f64 = 20.0;
/// The lowest airflow or heater power typed.
pub const MIN_CLIMATE: f64 = 0.1;

/// The number `s` gives, with or without `unit` after it (`12`, `12 W`, `12W`; without case).
pub fn read_quantity(s: &str, unit: &str) -> Option<f64> {
    let t = s.trim();
    let cut = t.len().checked_sub(unit.len()).filter(|&i| t.get(i..).is_some_and(|end| end.eq_ignore_ascii_case(unit)));
    let t = cut.and_then(|i| t.get(..i)).unwrap_or(t);
    t.trim().parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Derating {
    /// A derating as typed: the temperature it starts at and the share lost per kelvin above it
    /// (`40C 2.5%/K`, `40 °C 2.5 %/K`, `40 °C 2.5%/K`; spaces anywhere).
    pub fn read(s: &str) -> Option<Derating> {
        let t: String = s.chars().filter(|c| !c.is_whitespace()).collect();
        let cut = t.len().checked_sub(3).filter(|&i| t.get(i..).is_some_and(|end| end.eq_ignore_ascii_case("%/K")))?;
        let (from, slope) = t.get(..cut)?.split_once(['C', 'c'])?;
        let from = from.trim_end_matches('°').parse::<f64>().ok().filter(|v| v.is_finite())?;
        let slope = slope.parse::<f64>().ok().filter(|v| v.is_finite())?;
        Some(Derating { from: Celsius(from), slope: Percent(slope) })
    }
}

impl Climate {
    /// A fan or heater as typed: `fan 100` (m³/h) or `heater 150` (W).
    pub fn read(s: &str) -> Option<Climate> {
        let (word, n) = s.trim().split_once(char::is_whitespace)?;
        match word.to_lowercase().as_str() {
            "fan" => read_quantity(n, "m³/h").map(|airflow| Climate::Fan { airflow }),
            "heater" => read_quantity(n, "W").map(|w| Climate::Heater { power: Watts(w) }),
            _ => None,
        }
    }
}

impl PowerValues {
    /// Whether nothing is typed.
    pub fn is_empty(&self) -> bool {
        *self == PowerValues::default()
    }

    /// The values a calculation uses: each one out of range (in a file made elsewhere) left out.
    pub fn usable(&self) -> PowerValues {
        let mut v = self.clone();
        for f in self.ignored() {
            match f {
                "heat loss" => v.heat_loss = None,
                "current drawn" => v.current_drawn = None,
                "inrush" => v.inrush = None,
                "boost" => v.boost = None,
                "derating" => v.derating = None,
                "cooling or heating" => v.climate = None,
                _ => v.diversity_group = None,
            }
        }
        v
    }

    /// The values out of range, by name (`heat loss`, `boost`…): a calculation leaves them out.
    pub fn ignored(&self) -> Vec<&'static str> {
        let one = |v: PowerValues| v.problem().is_some();
        let mut out = Vec::new();
        let only = PowerValues::default;
        if one(PowerValues { heat_loss: self.heat_loss, ..only() }) {
            out.push("heat loss");
        }
        if one(PowerValues { current_drawn: self.current_drawn, ..only() }) {
            out.push("current drawn");
        }
        if one(PowerValues { inrush: self.inrush, ..only() }) {
            out.push("inrush");
        }
        if one(PowerValues { boost: self.boost, ..only() }) {
            out.push("boost");
        }
        if one(PowerValues { derating: self.derating, ..only() }) {
            out.push("derating");
        }
        if one(PowerValues { climate: self.climate, ..only() }) {
            out.push("cooling or heating");
        }
        if one(PowerValues { diversity_group: self.diversity_group.clone(), ..only() }) {
            out.push("diversity group");
        }
        out
    }

    /// Why a value is out of range, if one is, in words.
    pub fn problem(&self) -> Option<String> {
        let between = |x: f64, lo: f64, hi: f64| x.is_finite() && x >= lo && x <= hi;
        if self.heat_loss.is_some_and(|w| !between(w.0, 0.0, MAX_WATTS)) {
            return Some(format!("its heat loss must be 0 to {MAX_WATTS} W"));
        }
        for (what, a) in [("current drawn", self.current_drawn), ("inrush", self.inrush), ("boost", self.boost)] {
            if a.is_some_and(|a| !between(a.0, MIN_AMPS, MAX_AMPS)) {
                return Some(format!("its {what} must be {MIN_AMPS} to {MAX_AMPS} A"));
            }
        }
        if let Some(d) = self.derating
            && (!between(d.from.0, *DERATING_FROM.start(), *DERATING_FROM.end()) || !between(d.slope.0, 0.0, MAX_SLOPE))
        {
            return Some(format!("its derating starts at -40 to 90 °C and falls 0 to {MAX_SLOPE} %/K"));
        }
        match self.climate {
            Some(Climate::Fan { airflow }) if !between(airflow, MIN_CLIMATE, MAX_AIRFLOW) => {
                return Some(format!("a fan's airflow must be {MIN_CLIMATE} to {MAX_AIRFLOW} m³/h"));
            }
            Some(Climate::Heater { power }) if !between(power.0, MIN_CLIMATE, MAX_WATTS) => {
                return Some(format!("a heater's power must be {MIN_CLIMATE} to {MAX_WATTS} W"));
            }
            Some(Climate::Fan { .. } | Climate::Heater { .. }) | None => {}
        }
        if self.diversity_group.as_ref().is_some_and(|g| g.as_str().trim().is_empty()) {
            return Some("its diversity group has no name".into());
        }
        None
    }
}

crate::word_enum! {
    /// How an enclosure stands.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Stand {
        /// On the floor, its back free: every face but the floor loses heat.
        FreeStanding,
        /// On a wall: every face but the back loses heat.
        #[default]
        Wall,
    }
}

crate::word_enum! {
    /// Whether one side of an enclosure is in free air.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum SideFit {
        #[default]
        Free,
        /// Against a neighbour or a wall: it loses no heat.
        Against,
    }
}

/// How an enclosure is installed: which of its faces are in free air.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Installation {
    pub stand: Stand,
    pub left: SideFit,
    pub right: SideFit,
}

/// What an enclosure loses per kelvin: an entry of the project's heat-transfer catalogue (W/m²K
/// times its free surface), or typed for the whole enclosure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum HeatTransfer {
    /// A `heattransfer` style.
    Entry(crate::objects::styles::StyleRef),
    /// Watts per kelvin for the whole enclosure.
    Typed(f64),
}

/// The highest heat transfer typed for a whole enclosure, W/K.
pub const MAX_WATTS_PER_KELVIN: f64 = 10_000.0;
/// The range of an ambient or inside temperature, °C.
pub const TEMPERATURES: std::ops::RangeInclusive<f64> = -60.0..=120.0;

/// The coldest an enclosure's surroundings get and the least its inside may fall to: what a heater
/// must hold.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeaterNeed {
    pub min_ambient: Celsius,
    pub min_inside: Celsius,
}

/// Most characters of what an other load is.
pub const MAX_LOAD_WORDS: usize = 80;
/// Most other loads an enclosure has.
pub const MAX_OTHER_LOADS: usize = 100;

/// Heat in an enclosure that no device of the project gives off, typed with a few words of what it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OtherLoad {
    /// `Customer's modem`; left out when not said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<crate::naming::text::Text<MAX_LOAD_WORDS>>,
    pub heat_loss: Watts,
}

/// An enclosure's heat conditions. What is not typed follows the project's `power` defaults.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Merge3)]
#[serde(default, deny_unknown_fields)]
pub struct EnclosureHeat {
    pub installation: Installation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ambient: Option<Celsius>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inside_limit: Option<Celsius>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[merge(label = "heat transfer")]
    pub transfer: Option<HeatTransfer>,
    /// Set when the enclosure is heated.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heater: Option<HeaterNeed>,
    /// Heat of what is not a device of the project, added to its devices'.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[merge(label = "other loads")]
    pub other_loads: Vec<OtherLoad>,
}

impl EnclosureHeat {
    /// The conditions a calculation uses: each one out of range (in a file made elsewhere) left out.
    pub fn usable(&self) -> EnclosureHeat {
        let mut v = self.clone();
        for f in self.ignored() {
            match f {
                "ambient" => v.ambient = None,
                "inside limit" => v.inside_limit = None,
                "heat transfer" => v.transfer = None,
                "other loads" => v.other_loads = Vec::new(),
                _ => v.heater = None,
            }
        }
        v
    }

    /// The conditions out of range, by name (`ambient`, `heat transfer`…).
    pub fn ignored(&self) -> Vec<&'static str> {
        let one = |v: EnclosureHeat| v.problem().is_some();
        let only = EnclosureHeat::default;
        let mut out = Vec::new();
        if one(EnclosureHeat { ambient: self.ambient, ..only() }) {
            out.push("ambient");
        }
        if one(EnclosureHeat { inside_limit: self.inside_limit, ..only() }) {
            out.push("inside limit");
        }
        if one(EnclosureHeat { transfer: self.transfer.clone(), ..only() }) {
            out.push("heat transfer");
        }
        if one(EnclosureHeat { heater: self.heater, ..only() }) {
            out.push("heater");
        }
        if one(EnclosureHeat { other_loads: self.other_loads.clone(), ..only() }) {
            out.push("other loads");
        }
        out
    }

    /// Why a value is out of range, if one is, in words.
    pub fn problem(&self) -> Option<String> {
        let temp = |c: Celsius| c.0.is_finite() && TEMPERATURES.contains(&c.0);
        let temps = [self.ambient, self.inside_limit].into_iter().flatten().chain(self.heater.iter().flat_map(|h| [h.min_ambient, h.min_inside]));
        if temps.into_iter().any(|c| !temp(c)) {
            return Some("its temperatures must be -60 to 120 °C".into());
        }
        if let Some(HeatTransfer::Typed(k)) = self.transfer
            && !(k.is_finite() && k > 0.0 && k <= MAX_WATTS_PER_KELVIN)
        {
            return Some(format!("its heat transfer must be more than 0 and at most {MAX_WATTS_PER_KELVIN} W/K"));
        }
        if self.other_loads.len() > MAX_OTHER_LOADS {
            return Some(format!("it has at most {MAX_OTHER_LOADS} other loads"));
        }
        if self.other_loads.iter().any(|l| !(l.heat_loss.0.is_finite() && (0.0..=MAX_WATTS).contains(&l.heat_loss.0))) {
            return Some(format!("the heat loss of each other load must be 0 to {MAX_WATTS} W"));
        }
        None
    }
}
