//! The value types of rating fields: each reads the text a person types and writes the value as a
//! drawing shows it.
//!
//! # Semantics
//! - [`FieldValue`] is one value type with its own parser: a quantity takes a number with its unit
//!   or a bare number in its base unit (`7.5 kW`, `7500`), a voltage with its kind needs AC or DC
//!   (`24 V DC`), an IP code its two numerals (`IP65`, `IPX4`), a choice takes its word or its label
//!   (`star_delta`, `star-delta`) and the other names a nameplate uses (`DOL`, `VSD`, `3ph`). A
//!   number reads as the rating reader reads it ([`crate::objects::devices::reading::decimal`]: `0,5 kW`
//!   is `0.5 kW`). A value is a finite number more than zero; the upper limits are each group's
//!   ([`crate::DeviceType::problem`]).
//! - A list field (a supply's voltages, a coil's control, a fuse bank's outputs) has a type of its
//!   own ([`FieldType::SupplyVoltages`], [`FieldType::Control`], [`FieldType::FuseOutputs`]),
//!   read by its group.
//! - [`FieldType`] names a value type for whoever describes a field (the agent's view, a column
//!   header): its word, its unit and an example it reads.
//! - [`put`] and [`put_after`] write a field from text (empty clears it); a refusal is the type's
//!   reason, which the caller prefixes with the field's label.
//!
//! This module excludes reading a whole rating text ([`crate::objects::devices::reading`]) and the
//! fields themselves, which each group declares beside its data.
#![deny(clippy::wildcard_enum_match_arm)]

use crate::geometry::units::{Amps, Current, Hertz, KiloAmps, MilliAmps, Mm2, Percent, RatedVoltage, Rpm, VoltAmps, Volts, Watts};
use crate::naming::words::Word;
use crate::objects::devices::{
    CurrentRange, CurrentRatio, DutyType, EfficiencyClass, FuseClass, FuseSize, IndicatorColour, InsulationClass, IpCode, Output, Phases, Poles,
    ResidualType, Sensing, SignalType, Starting, TripClass, TripCurve, VectorGroup, WindingConnection,
};
use crate::objects::plc::{AnalogSignal, ChannelKind, ChannelSafety, Signal, SignalText};
use crate::objects::signal_range::{CUSTOM_UNIT, RangeError, SignalRange};

/// What a rating field's value is, for whoever describes the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Current,
    SmallCurrent,
    BreakingCurrent,
    Voltage,
    /// A voltage with AC or DC.
    RatedVoltage,
    Power,
    ApparentPower,
    Frequency,
    /// A rotational speed.
    Speed,
    /// A conductor cross-section.
    CrossSection,
    Percent,
    /// A number from 0 to 1 (a power factor).
    Ratio,
    /// A degree of protection (IEC 60529).
    IpCode,
    /// One of these words.
    Choice(&'static [&'static str]),
    /// A power supply's or transformer's input and output voltages (`230 V AC / 24 V DC`).
    SupplyVoltages,
    /// A coil's or SSR input's voltage and power (`coil 24 V DC, 3 W`).
    Control,
    /// A fuse bank's fuses by output (`1: 4 A; 2: 6.3 A, T`).
    FuseOutputs,
    /// How many channels a device has (`4`).
    Count,
    /// The current each channel of a protector is set to (`1: 4 A; 2: 6 A`).
    ChannelCurrents,
    /// A current setting range (`2.5–4 A`).
    CurrentRange,
    /// What a sensor senses: one of the listed, or one of the person's own.
    Sensing,
    /// The signal a sensor gives a PLC channel: one of the channel's own list, or one of the person's.
    Signal,
    /// What a signal's two ends stand for (`0..10 bar`).
    MeasuringRange,
    /// A current transformer's two currents (`400/5 A`).
    CurrentRatio,
    /// A transformer's vector group (`Dyn11`).
    VectorGroup,
}

impl FieldType {
    /// Its word in the agent's view (`current`, `choice`).
    pub fn word(self) -> &'static str {
        match self {
            FieldType::Current | FieldType::SmallCurrent | FieldType::BreakingCurrent => "current",
            FieldType::Voltage => "voltage",
            FieldType::RatedVoltage => "voltage_ac_dc",
            FieldType::Power => "power",
            FieldType::ApparentPower => "apparent_power",
            FieldType::Frequency => "frequency",
            FieldType::Speed => "speed",
            FieldType::CrossSection => "cross_section",
            FieldType::Percent => "percent",
            FieldType::Ratio => "ratio",
            FieldType::IpCode => "ip_code",
            FieldType::Choice(_) => "choice",
            FieldType::SupplyVoltages => "supply_voltages",
            FieldType::Control => "control",
            FieldType::FuseOutputs => "fuse_outputs",
            FieldType::Count => "count",
            FieldType::ChannelCurrents => "channel_currents",
            FieldType::CurrentRange => "current_range",
            FieldType::Sensing => "sensing",
            FieldType::Signal => "signal",
            FieldType::MeasuringRange => "measuring_range",
            FieldType::CurrentRatio => "current_ratio",
            FieldType::VectorGroup => "vector_group",
        }
    }

    /// The unit a bare number is in (empty for a ratio, an IP code, a choice or a list).
    pub fn unit(self) -> &'static str {
        match self {
            FieldType::Current | FieldType::CurrentRange => Amps::SYMBOL,
            FieldType::SmallCurrent => MilliAmps::SYMBOL,
            FieldType::BreakingCurrent => KiloAmps::SYMBOL,
            FieldType::Voltage | FieldType::RatedVoltage => Volts::SYMBOL,
            FieldType::Power => Watts::SYMBOL,
            FieldType::ApparentPower => VoltAmps::SYMBOL,
            FieldType::Frequency => Hertz::SYMBOL,
            FieldType::Speed => Rpm::SYMBOL,
            FieldType::CrossSection => Mm2::SYMBOL,
            FieldType::Percent => Percent::SYMBOL,
            FieldType::Ratio
            | FieldType::IpCode
            | FieldType::Choice(_)
            | FieldType::SupplyVoltages
            | FieldType::Control
            | FieldType::FuseOutputs
            | FieldType::Count
            | FieldType::ChannelCurrents
            | FieldType::Sensing
            | FieldType::Signal
            | FieldType::MeasuringRange
            | FieldType::CurrentRatio
            | FieldType::VectorGroup => "",
        }
    }

    /// A text its parser reads (`16 A`, a choice's first word).
    pub fn example(self) -> &'static str {
        match self {
            FieldType::Current => "16 A",
            FieldType::SmallCurrent => "30 mA",
            FieldType::BreakingCurrent => "10 kA",
            FieldType::Voltage => "400 V",
            FieldType::RatedVoltage => "24 V DC",
            FieldType::Power => "7.5 kW",
            FieldType::ApparentPower => "250 VA",
            FieldType::Frequency => "50 Hz",
            FieldType::Speed => "1450 rpm",
            FieldType::CrossSection => "2.5 mm²",
            FieldType::Percent => "91 %",
            FieldType::Ratio => "0.85",
            FieldType::IpCode => "IP65",
            FieldType::Choice(w) => w.first().copied().unwrap_or_default(),
            FieldType::SupplyVoltages => "230 V AC / 24 V AC",
            FieldType::Control => "coil 24 V DC, 3 W",
            FieldType::FuseOutputs => "1: 4 A; 2: 6.3 A, T",
            FieldType::Count => "6",
            FieldType::ChannelCurrents => "1: 4 A",
            FieldType::CurrentRange => "2.5–4 A",
            FieldType::Sensing => "pressure sensor",
            FieldType::Signal => "4..20 mA",
            FieldType::MeasuringRange => "0..10 bar",
            FieldType::CurrentRatio => "400/5 A",
            FieldType::VectorGroup => "Dyn11",
        }
    }

    /// Whether a value of it is read from voltages (a supply's, a coil's).
    pub fn reads_voltages(self) -> bool {
        matches!(self, FieldType::SupplyVoltages | FieldType::Control)
    }

    /// The words of a choice, or the names a list offers beside the person's own; empty otherwise.
    pub fn choices(self) -> &'static [&'static str] {
        match self {
            FieldType::Choice(w) => w,
            FieldType::Current
            | FieldType::SmallCurrent
            | FieldType::BreakingCurrent
            | FieldType::Voltage
            | FieldType::RatedVoltage
            | FieldType::Power
            | FieldType::ApparentPower
            | FieldType::Frequency
            | FieldType::Speed
            | FieldType::CrossSection
            | FieldType::Percent
            | FieldType::Ratio
            | FieldType::IpCode
            | FieldType::SupplyVoltages
            | FieldType::Control
            | FieldType::FuseOutputs
            | FieldType::Count
            | FieldType::ChannelCurrents
            | FieldType::CurrentRange
            | FieldType::MeasuringRange
            | FieldType::CurrentRatio
            | FieldType::VectorGroup => &[],
            FieldType::Sensing => Sensing::LABELS,
            FieldType::Signal => &SIGNALS,
        }
    }
}

/// Why a rating field was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldError {
    /// This kind of device in the group has no such field (a transformer's output current).
    NotHere,
    /// The text is not a value of the field's type: the type's reason, as the end of a sentence
    /// (`a current, such as 16 A`).
    Bad(String),
}

/// A rating field's value type: its own parser and how a drawing shows it.
pub trait FieldValue: Sized {
    const TYPE: FieldType;

    /// The value `text` (trimmed, not empty) gives.
    ///
    /// # Errors
    /// [`FieldError::Bad`] with the type's reason.
    fn parse(text: &str) -> Result<Self, FieldError>;

    /// The value as a drawing shows it (`16 A`).
    fn show(self) -> String;
}

/// `field` from `text`: empty clears it.
///
/// # Errors
/// [`FieldError::Bad`] with the type's reason.
pub fn put<T: FieldValue>(field: &mut Option<T>, text: Option<&str>) -> Result<(), FieldError> {
    put_after(&[], field, text)
}

/// `field` from `text`, which may start with one of `prefixes` as the drawing shows it
/// (`cos φ 0.85`, `AC-3 16 A`): empty clears it.
///
/// # Errors
/// [`FieldError::Bad`] with the type's reason.
pub fn put_after<T: FieldValue>(prefixes: &[&str], field: &mut Option<T>, text: Option<&str>) -> Result<(), FieldError> {
    let Some(t) = text.map(str::trim).filter(|t| !t.is_empty()) else {
        *field = None;
        return Ok(());
    };
    let after = prefixes.iter().find_map(|p| t.get(..p.len()).filter(|s| s.to_lowercase() == p.to_lowercase()).and_then(|_| t.get(p.len()..)));
    let rest = after.unwrap_or(t);
    *field = Some(T::parse(rest.trim())?);
    Ok(())
}

/// [`put`] for a current that may be none at all (`0 mA`), which is not the same as not known.
///
/// # Errors
/// [`FieldError::Bad`] with the type's reason.
pub fn put_draw(field: &mut Option<MilliAmps>, text: Option<&str>) -> Result<(), FieldError> {
    let none = text.and_then(number_unit).is_some_and(|(x, unit)| x == 0.0 && ["", "ma", "a"].contains(&unit.as_str()));
    if none {
        *field = Some(MilliAmps(0.0));
        return Ok(());
    }
    put(field, text)
}

/// `field` shown, when set.
pub fn shown<T: FieldValue>(field: Option<T>) -> Option<String> {
    field.map(T::show)
}

/// The number at the start of `text` and the rest, lower case and trimmed (`7.5 kW` → `7.5`, `kw`;
/// `0,5 kW` → `0.5`, `kw`), read as the rating reader reads it.
fn number_unit(text: &str) -> Option<(f64, String)> {
    let lower = text.trim().to_lowercase();
    let (x, unit) = crate::objects::devices::reading::number_unit(&lower)?;
    Some((x, unit.trim().to_string()))
}

/// A number with one of `units` (lower case, with its factor to the base unit; `""` for a bare
/// number), in the base unit.
fn quantity(text: &str, units: &[(&str, f64)], reason: &str) -> Result<f64, FieldError> {
    let bad = || FieldError::Bad(reason.to_string());
    let (x, unit) = number_unit(text).ok_or_else(bad)?;
    let factor = units.iter().find(|(u, _)| *u == unit).map(|(_, k)| *k).ok_or_else(bad)?;
    let v = x * factor;
    if v.is_finite() && v > 0.0 { Ok(v) } else { Err(bad()) }
}

/// Declares a quantity's [`FieldValue`]: its type, its units with their factors, its reason and how
/// it shows.
macro_rules! quantity_value {
    ($name:ident, $ty:expr, [$($unit:literal => $k:expr),*], $reason:literal, $show:expr) => {
        impl FieldValue for $name {
            const TYPE: FieldType = $ty;

            fn parse(text: &str) -> Result<Self, FieldError> {
                quantity(text, &[("", 1.0) $(, ($unit, $k))*], $reason).map($name)
            }

            fn show(self) -> String {
                ($show)(self)
            }
        }
    };
}

quantity_value!(Amps, FieldType::Current, ["a" => 1.0, "ma" => 0.001, "ka" => 1000.0], "a current, such as 16 A", |v: Amps| v.to_string());
quantity_value!(MilliAmps, FieldType::SmallCurrent, ["ma" => 1.0, "a" => 1000.0], "a current, such as 30 mA", |v: MilliAmps| v.to_string());
quantity_value!(KiloAmps, FieldType::BreakingCurrent, ["ka" => 1.0, "a" => 0.001], "a current, such as 10 kA", |v: KiloAmps| v.to_string());
quantity_value!(Volts, FieldType::Voltage, ["v" => 1.0, "vac" => 1.0, "v ac" => 1.0, "kv" => 1000.0], "a voltage, such as 400 V", |v: Volts| v.to_string());
quantity_value!(Watts, FieldType::Power, ["w" => 1.0, "kw" => 1000.0], "a power, such as 7.5 kW", crate::objects::devices::load::load_power);
quantity_value!(
    VoltAmps,
    FieldType::ApparentPower,
    ["va" => 1.0, "kva" => 1000.0, "mva" => 1_000_000.0],
    "an apparent power, such as 250 VA",
    crate::objects::devices::power_supply::volt_amps
);
quantity_value!(Mm2, FieldType::CrossSection, ["mm²" => 1.0, "mm2" => 1.0], "a cross-section, such as 2.5 mm²", |v: Mm2| v.to_string());
quantity_value!(Rpm, FieldType::Speed, ["rpm" => 1.0, "1/min" => 1.0, "tr/min" => 1.0], "a speed, such as 1450 rpm", |v: Rpm| v.to_string());
quantity_value!(Percent, FieldType::Percent, ["%" => 1.0], "a percentage, such as 91 %", |v: Percent| v.to_string());

/// A power factor: a number more than 0 and at most 1.
impl FieldValue for f64 {
    const TYPE: FieldType = FieldType::Ratio;

    fn parse(text: &str) -> Result<Self, FieldError> {
        match text.trim().parse::<f64>() {
            Ok(x) if x.is_finite() && x > 0.0 && x <= 1.0 => Ok(x),
            _ => Err(FieldError::Bad("a number more than 0 and at most 1, such as 0.85".into())),
        }
    }

    fn show(self) -> String {
        self.to_string()
    }
}

impl FieldValue for RatedVoltage {
    const TYPE: FieldType = FieldType::RatedVoltage;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let reason = "a voltage with AC or DC, such as 24 V DC";
        let lower = text.trim().to_lowercase();
        let (rest, current) = if let Some(r) = lower.strip_suffix("ac") {
            (r, Current::Ac)
        } else if let Some(r) = lower.strip_suffix("dc") {
            (r, Current::Dc)
        } else {
            return Err(FieldError::Bad(reason.into()));
        };
        let volts = quantity(rest, &[("", 1.0), ("v", 1.0), ("kv", 1000.0)], reason)?;
        Ok(RatedVoltage { volts: Volts(volts), current })
    }

    fn show(self) -> String {
        self.to_string()
    }
}

impl FieldValue for IpCode {
    const TYPE: FieldType = FieldType::IpCode;

    fn parse(text: &str) -> Result<Self, FieldError> {
        IpCode::parse(text).ok_or_else(|| FieldError::Bad("an IP code, such as IP65 or IPX4".into()))
    }

    fn show(self) -> String {
        self.to_string()
    }
}

impl FieldValue for VectorGroup {
    const TYPE: FieldType = FieldType::VectorGroup;

    fn parse(text: &str) -> Result<Self, FieldError> {
        VectorGroup::parse(text).ok_or_else(|| FieldError::Bad("a vector group, such as Dyn11".into()))
    }

    fn show(self) -> String {
        self.to_string()
    }
}

/// `400/5 A`, `400:5`, `400 A / 5 A`.
impl FieldValue for CurrentRatio {
    const TYPE: FieldType = FieldType::CurrentRatio;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let bad = || FieldError::Bad("the two currents of a current transformer, such as 400/5 A".into());
        let (primary, secondary) = text.split_once(['/', ':']).ok_or_else(bad)?;
        let amps = |t: &str| Amps::parse(t).map_err(|_| bad());
        Some(CurrentRatio { primary: amps(primary)?, secondary: amps(secondary)? }).filter(CurrentRatio::is_valid).ok_or_else(bad)
    }

    fn show(self) -> String {
        self.to_string()
    }
}

/// The signals a sensor can give, by the names a PLC channel has for them.
static SIGNALS: std::sync::LazyLock<Vec<&'static str>> =
    std::sync::LazyLock::new(|| AnalogSignal::LABELS.iter().copied().chain(["IO-Link"]).collect());

/// A name not in the list is one of the person's own, with or without `custom:` before it.
impl FieldValue for Sensing {
    const TYPE: FieldType = FieldType::Sensing;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let own = || SignalText::new(text.trim()).ok().map(Sensing::Custom);
        Sensing::parse(text).or_else(own).ok_or_else(|| FieldError::Bad(format!("what it senses, of at most {} characters", SignalText::MAX)))
    }

    fn show(self) -> String {
        self.label().to_string()
    }
}

/// A channel's own signals, IO-Link or, as [`Sensing`], one of the person's own.
impl FieldValue for Signal {
    const TYPE: FieldType = FieldType::Signal;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let own = || SignalText::new(text.trim()).ok().map(|t| Signal::AnalogIn(AnalogSignal::Custom(t)));
        Signal::parse(ChannelKind::IoLink, text)
            .or_else(|| Signal::parse(ChannelKind::AnalogIn, text))
            .or_else(own)
            .ok_or_else(|| FieldError::Bad(format!("a signal such as 4..20 mA, of at most {} characters", SignalText::MAX)))
    }

    fn show(self) -> String {
        self.label().to_string()
    }
}

/// `0..10 bar`; after two ends, a unit not in the list is one of the person's own.
impl FieldValue for SignalRange {
    const TYPE: FieldType = FieldType::MeasuringRange;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let own = |unit: &str| {
            let ends = text.trim().strip_suffix(unit).filter(|t| SignalRange::has_ends(t))?;
            SignalRange::parse(&format!("{ends} {CUSTOM_UNIT} {unit}")).ok()
        };
        match SignalRange::parse(text) {
            Ok(r) => Some(r),
            Err(RangeError::Unit(u)) => own(&u),
            Err(RangeError::Value(_)) => None,
        }
        .ok_or_else(|| FieldError::Bad("a measuring range, such as 0..10 bar".into()))
    }

    fn show(self) -> String {
        // A unit alone reads back only with its mark.
        if self.min.is_none() && self.max.is_none() { self.text() } else { self.to_string() }
    }
}

/// Declares a choice's [`FieldValue`]: its word, its label or one of its other names (`aliases`,
/// lower case), shown by its label.
macro_rules! choice_value {
    ($name:ident, $label:expr) => {
        choice_value!($name, $label, [], |_| None);
    };
    ($name:ident, $label:expr, [$($alias:literal => $value:expr),*]) => {
        choice_value!($name, $label, [$($alias => $value),*], |_| None);
    };
    ($name:ident, $label:expr, or $other:expr) => {
        choice_value!($name, $label, [], $other);
    };
    ($name:ident, $label:expr, [$($alias:literal => $value:expr),*], $other:expr) => {
        impl FieldValue for $name {
            const TYPE: FieldType = FieldType::Choice(<$name as Word>::WORDS);

            fn parse(text: &str) -> Result<Self, FieldError> {
                let label: fn($name) -> &'static str = $label;
                let lower = text.trim().to_lowercase();
                let alias: Option<$name> = match lower.as_str() {
                    $($alias => Some($value),)*
                    _ => None,
                };
                <$name as Word>::parse(&lower)
                    .or_else(|| <$name as Word>::ALL.iter().copied().find(|v| label(*v).to_lowercase() == lower))
                    .or(alias)
                    .or_else(|| {
                        let other: fn(&str) -> Option<$name> = $other;
                        other(&lower)
                    })
                    .ok_or_else(|| FieldError::Bad(format!("one of {}", <$name as Word>::WORDS.join(", "))))
            }

            fn show(self) -> String {
                let label: fn($name) -> &'static str = $label;
                label(self).to_string()
            }
        }
    };
}

choice_value!(Starting, Starting::label, [
    "dol" => Starting::Direct, "direct" => Starting::Direct, "stardelta" => Starting::StarDelta, "y-d" => Starting::StarDelta,
    "y/d" => Starting::StarDelta, "soft-start" => Starting::Soft, "softstart" => Starting::Soft, "soft starter" => Starting::Soft,
    "vsd" => Starting::Vfd
]);
choice_value!(
    IndicatorColour,
    IndicatorColour::label,
    or | t | {
        // Any form of a conductor colour (IEC 60757: `RD`, `RED`, `red`) that is an indicator's colour.
        use crate::geometry::colour::ConductorColour;
        match ConductorColour::parse(t)? {
            ConductorColour::Red => Some(IndicatorColour::Red),
            ConductorColour::Yellow => Some(IndicatorColour::Yellow),
            ConductorColour::Green => Some(IndicatorColour::Green),
            ConductorColour::Blue => Some(IndicatorColour::Blue),
            ConductorColour::White => Some(IndicatorColour::White),
            ConductorColour::Black
            | ConductorColour::Brown
            | ConductorColour::Orange
            | ConductorColour::Violet
            | ConductorColour::Grey
            | ConductorColour::Pink
            | ConductorColour::Gold
            | ConductorColour::Turquoise
            | ConductorColour::Silver => None,
        }
    }
);
choice_value!(SignalType, SignalType::word);
choice_value!(Output, Output::label);
choice_value!(ChannelSafety, ChannelSafety::label);
choice_value!(FuseClass, FuseClass::label);
choice_value!(Poles, Poles::label);
choice_value!(TripCurve, TripCurve::letter);
choice_value!(TripClass, TripClass::number);

/// A current setting range: two currents joined by `-`, `–` or `..`, the unit once at the end or on both (`2.5-4 A`,
/// `2.5 A – 4 A`, `2.5–4`), the low end below the high.
impl FieldValue for CurrentRange {
    const TYPE: FieldType = FieldType::CurrentRange;

    fn parse(text: &str) -> Result<Self, FieldError> {
        let bad = || FieldError::Bad("a current setting range, such as 2.5–4 A".into());
        let lower = text.trim().to_lowercase();
        let (low, high) = ["–", "..", "-"].iter().find_map(|sep| lower.split_once(sep)).ok_or_else(bad)?;
        let high = Amps::parse(high.trim()).map_err(|_| bad())?;
        // The low end takes the high end's unit when it has none of its own.
        let low_text = low.trim();
        let low = Amps::parse(low_text).map_err(|_| bad())?;
        let unit_of_high = number_unit(text.rsplit(['–', '-']).next().unwrap_or_default()).map(|(_, u)| u).unwrap_or_default();
        let low = match (number_unit(low_text).map(|(_, u)| u).unwrap_or_default().as_str(), unit_of_high.as_str()) {
            ("", "ma") => Amps(low.0 * 0.001),
            ("", "ka") => Amps(low.0 * 1000.0),
            _ => low,
        };
        if low.0 < high.0 { Ok(CurrentRange { low, high }) } else { Err(bad()) }
    }

    fn show(self) -> String {
        self.to_string()
    }
}
choice_value!(FuseSize, FuseSize::label);
choice_value!(ResidualType, ResidualType::label);
choice_value!(WindingConnection, WindingConnection::label, [
    "star/delta" => WindingConnection::StarDelta
]);
choice_value!(DutyType, DutyType::label);
choice_value!(InsulationClass, InsulationClass::letter);
choice_value!(EfficiencyClass, EfficiencyClass::label);
choice_value!(Phases, Phases::symbol, [
    "1ph" => Phases::Single, "1-phase" => Phases::Single, "single-phase" => Phases::Single, "3ph" => Phases::Three,
    "3-phase" => Phases::Three, "three-phase" => Phases::Three, "1 ~" => Phases::Single, "3 ~" => Phases::Three,
    "1 ph" => Phases::Single, "3 ph" => Phases::Three
]);
