//! A power supply's or a transformer's rating: typed fields per kind, never a stored display string.
//!
//! # Semantics
//! - Which kind it is ([`PowerSupply::Psu`] or [`PowerSupply::Transformer`]) is its starter's,
//!   stored when the device is created; the rating text never changes it. Each kind carries only
//!   its own fields, so a transformer can hold neither a DC voltage nor watts.
//! - A power supply has an input and an output [`RatedVoltage`] (each AC or DC), an output current
//!   and an output power. A transformer has an input and an output voltage (always AC), a rated
//!   apparent power in [`VoltAmps`], its phases and, when its nameplate gives one, a rated secondary current. Its ratio is
//!   worked out from its two voltages ([`Transformer::ratio`]), never stored. Its voltages go as high as a supply's, as one that
//!   feeds a site from `11 kV` does; a power supply is for control circuits and stays at low voltage.
//! - Each has the rated frequency of its input (`50 Hz`: a transformer made for 50 Hz is wrong on 60 Hz, and the reverse;
//!   `50/60 Hz` is made for both, `47–63 Hz` for all between).
//! - A transformer's nameplate also gives its impedance voltage `uk` in percent (`uk 4 %`: what
//!   sets the prospective fault current on its secondary) and its vector group (`Dyn11`).
//! - From a power supply's datasheet: its input current (what sizes the protection and cable
//!   upstream; the output side alone does not give it) and its efficiency (`eff 90 %`: the heat it
//!   leaves in the cabinet and the power it draws). The rating line shows them only when the
//!   group's template adds them.
//! - Every field may be empty (not typed yet); [`PowerSupply::is_unrated`] says when all are.
//!   [`fmt::Display`] writes what the rating reader reads back: both voltages as `in / out`
//!   (`230 V AC / 24 V DC, 5 A, 120 W`), one alone with `in` or `out` before it, except a power
//!   supply's DC output, which is its output alone (`24 V DC`). Above 1000 V a voltage is written in kV (`11 kV AC`).
//!
//! This module excludes reading a typed rating text ([`super::reading`]) and the
//! supply and demand calculations.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DeviceType;
use crate::objects::devices::fields::{FieldError, FieldType};
use crate::objects::devices::{FieldSource, Phases, RatedFrequency, RatingField, VectorGroup};

use crate::geometry::units::{Amps, Current, Percent, RatedVoltage, VoltAmps, Volts, Watts, decimal_text};

/// The largest input or output voltage of a power supply, in volts (low voltage).
pub const MAX_VOLTS: f64 = 1000.0;
/// The largest input or output voltage of a transformer, in volts: that of the supply it is fed by or feeds.
pub const MAX_TRANSFORMER_VOLTS: f64 = crate::connectivity::supply::MAX_VOLTS;
/// The largest output current of a power supply, in amps.
pub const MAX_AMPS: f64 = 1000.0;
/// The largest output power of a power supply, in watts.
pub const MAX_POWER_WATTS: f64 = 100_000.0;
/// The largest secondary current of a transformer, in amps.
pub const MAX_SECONDARY_AMPS: f64 = 100_000.0;
/// The largest rated power of a transformer, in volt-amperes.
pub const MAX_VOLT_AMPS: f64 = 10_000_000.0;

/// A power supply or a transformer, each with its own fields. Batteries
/// come later.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{PowerSupply, Psu, Transformer};
/// use ecad_model::geometry::units::{Amps, Current, RatedVoltage, VoltAmps, Volts};
/// let dc24 = RatedVoltage { volts: Volts(24.0), current: Current::Dc };
/// let psu = PowerSupply::Psu(Psu { output: Some(dc24), output_current: Some(Amps(5.0)), ..Psu::default() });
/// assert_eq!(psu.to_string(), "24 V DC, 5 A");
/// assert_eq!(serde_json::to_string(&psu).unwrap(), r#"{"psu":{"output":{"volts":24.0,"current":"dc"},"output_current":5.0}}"#);
/// let ac = |v| Some(RatedVoltage { volts: Volts(v), current: Current::Ac });
/// let t = Transformer { input: ac(400.0), output: ac(24.0), rated_power: Some(VoltAmps(250.0)), ..Transformer::default() };
/// assert_eq!(PowerSupply::Transformer(t).to_string(), "400 V AC / 24 V AC, 250 VA");
/// assert_eq!(t.ratio(), Some(400.0 / 24.0));
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSupply {
    /// G: a power supply (AC/DC, DC/DC).
    Psu(Psu),
    /// T: a transformer.
    Transformer(Transformer),
}

impl Default for PowerSupply {
    fn default() -> PowerSupply {
        PowerSupply::Psu(Psu::default())
    }
}

/// A power supply's rating.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Psu {
    /// Its input voltage, AC or DC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<RatedVoltage>,
    /// Its output voltage, AC or DC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<RatedVoltage>,
    /// Its rated output current.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_current: Option<Amps>,
    /// Its rated output power.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_power: Option<Watts>,
    /// The rated frequency of its input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_frequency: Option<RatedFrequency>,
    /// Its rated input current, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_current: Option<Amps>,
    /// Its efficiency, from its datasheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efficiency: Option<Percent>,
}

/// A transformer's rating. Both voltages are AC.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transformer {
    /// Its primary voltage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<RatedVoltage>,
    /// Its secondary voltage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output: Option<RatedVoltage>,
    /// Its rated apparent power.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_power: Option<VoltAmps>,
    /// Its rated secondary current, when typed: the current of each line. Else its power, voltage and phases give it
    /// ([`Transformer::secondary_current`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_current: Option<Amps>,
    /// Its phases.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
    /// The rated frequency of its input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_frequency: Option<RatedFrequency>,
    /// Its impedance voltage (uk), in percent of its rated voltage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub impedance_voltage: Option<Percent>,
    /// Its vector group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_group: Option<VectorGroup>,
}

impl Transformer {
    /// Its ratio, input over output (`400/24`), when both voltages are set.
    pub fn ratio(&self) -> Option<f64> {
        match (self.input, self.output) {
            (Some(i), Some(o)) if o.volts.0 > 0.0 => Some(i.volts.0 / o.volts.0),
            (Some(_) | None, Some(_) | None) => None,
        }
    }

    /// Its rated secondary current: as typed, else S / U for one phase and S / (√3 U) for three, U being the voltage
    /// between two lines. `blank` is what it counts as with no phases typed; none when a value is missing.
    pub fn secondary_current(&self, blank: Option<Phases>) -> Option<Amps> {
        let worked_out = || {
            let volts = self.output.filter(|o| o.volts.0 > 0.0)?.volts.0;
            let through = match self.phases.or(blank)? {
                Phases::Single => volts,
                Phases::Three => volts * 3f64.sqrt(),
            };
            Some(Amps(self.rated_power?.0 / through))
        };
        self.output_current.or_else(worked_out)
    }
}

/// A transformer's power as shown: VA below 1 kVA (`250 VA`), kVA from it (`2.5 kVA`).
pub fn volt_amps(va: VoltAmps) -> String {
    if va.0 < 1000.0 { va.to_string() } else { format!("{} kVA", va.0 / 1000.0) }
}

impl PowerSupply {
    /// The same kind with nothing rated.
    pub fn unrated(&self) -> PowerSupply {
        match self {
            PowerSupply::Psu(_) => PowerSupply::Psu(Psu::default()),
            PowerSupply::Transformer(_) => PowerSupply::Transformer(Transformer::default()),
        }
    }

    /// Whether no rating field is set.
    pub fn is_unrated(&self) -> bool {
        *self == self.unrated()
    }

    /// The kind as a person reads it (`power supply`).
    pub fn label(&self) -> &'static str {
        match self {
            PowerSupply::Psu(_) => "power supply",
            PowerSupply::Transformer(_) => "transformer",
        }
    }

    /// Why it is not well formed, if it is not: a value out of range or not a number, or a
    /// transformer with a DC voltage.
    pub fn problem(&self) -> Option<String> {
        let within = |x: f64, max: f64| x.is_finite() && x > 0.0 && x <= max;
        let volts_bad = |v: Option<RatedVoltage>, max: f64| v.is_some_and(|v| !within(v.volts.0, max));
        match self {
            PowerSupply::Psu(p) => {
                let bad = volts_bad(p.input, MAX_VOLTS)
                    || volts_bad(p.output, MAX_VOLTS)
                    || p.output_current.is_some_and(|a| !within(a.0, MAX_AMPS))
                    || p.output_power.is_some_and(|w| !within(w.0, MAX_POWER_WATTS))
                    || p.rated_frequency.is_some_and(|f| !f.is_valid())
                    || p.input_current.is_some_and(|a| !within(a.0, MAX_AMPS))
                    || p.efficiency.is_some_and(|e| !within(e.0, 100.0));
                bad.then(|| "a rating value of a power supply is out of range".to_string())
            }
            PowerSupply::Transformer(t) => {
                if [t.input, t.output].iter().flatten().any(|v| v.current == Current::Dc) {
                    return Some("a transformer's voltages are AC".to_string());
                }
                let bad = volts_bad(t.input, MAX_TRANSFORMER_VOLTS)
                    || volts_bad(t.output, MAX_TRANSFORMER_VOLTS)
                    || t.rated_power.is_some_and(|va| !within(va.0, MAX_VOLT_AMPS))
                    || t.output_current.is_some_and(|a| !within(a.0, MAX_SECONDARY_AMPS))
                    || t.rated_frequency.is_some_and(|f| !f.is_valid())
                    || t.impedance_voltage.is_some_and(|u| !within(u.0, 100.0));
                bad.then(|| "a rating value of a transformer is out of range".to_string())
            }
        }
    }
}

/// The input and output voltages `text` gives (see [`voltages`] for what is written back):
/// `230 V AC / 24 V DC` (both sides; `400/24 V` gives both the one unit), `in 230 V AC out 24 V DC`
/// (either way round),
/// `in X` or `out X`, or a power supply's DC voltage alone (its output). A transformer's voltages
/// are AC and need not say so.
///
/// # Errors
/// [`FieldError::Bad`]: a side that is no voltage, DC on a transformer, or a voltage alone that
/// could be either side.
fn read_voltages(text: &str, transformer: bool) -> Result<(Option<RatedVoltage>, Option<RatedVoltage>), FieldError> {
    let t = crate::objects::devices::reading::pieces(text).join(" ");
    let side = |s: &str| side_voltage(s.trim(), transformer);
    if let Some(rest) = after_word(&t, &["input", "in"]) {
        return match rest.split_once(" output ").or_else(|| rest.split_once(" out ")) {
            Some((i, o)) => Ok((Some(side(i)?), Some(side(o)?))),
            None => Ok((Some(side(rest)?), None)),
        };
    }
    if let Some(rest) = after_word(&t, &["output", "out"]) {
        return match rest.split_once(" input ").or_else(|| rest.split_once(" in ")) {
            Some((o, i)) => Ok((Some(side(i)?), Some(side(o)?))),
            None => Ok((None, Some(side(rest)?))),
        };
    }
    if let Some((l, r)) = t.split_once('/') {
        let (l, r) = (l.trim(), r.trim());
        // `400/24 V`: the left side takes the right side's unit.
        let l = match (crate::objects::devices::reading::number_unit(l), crate::objects::devices::reading::number_unit(r)) {
            (Some((_, "")), Some((_, unit))) => format!("{l}{unit}"),
            _ => l.to_string(),
        };
        return Ok((Some(side(&l)?), Some(side(r)?)));
    }
    let v = side(&t)?;
    if !transformer && v.current == Current::Dc {
        return Ok((None, Some(v)));
    }
    Err(FieldError::Bad(format!("both sides, or whether {t} is the input or the output: in {t} or out {t}")))
}

/// `t` after one of `words` and a space, trimmed.
fn after_word<'t>(t: &'t str, words: &[&str]) -> Option<&'t str> {
    words.iter().find_map(|w| t.strip_prefix(w).filter(|r| r.starts_with(' ')).map(str::trim))
}

/// One side's voltage: AC or DC on a power supply, AC on a transformer (which need not say so).
fn side_voltage(s: &str, transformer: bool) -> Result<RatedVoltage, FieldError> {
    use crate::objects::devices::fields::FieldValue;
    if !transformer {
        return RatedVoltage::parse(s).map_err(|_| FieldError::Bad("voltages with AC or DC, such as 230 V AC / 24 V DC".into()));
    }
    match RatedVoltage::parse(s) {
        Ok(v) if v.current == Current::Dc => Err(FieldError::Bad("AC voltages: a transformer is AC on both sides".into())),
        Ok(v) => Ok(v),
        Err(_) => Volts::parse(s)
            .map(|volts| RatedVoltage { volts, current: Current::Ac })
            .map_err(|_| FieldError::Bad("voltages, such as 400 V / 24 V".into())),
    }
}

/// One side's voltage as written: in kV above 1000 V.
fn side_words(v: RatedVoltage) -> String {
    if v.volts.0 > 1000.0 { format!("{} kV {}", decimal_text(v.volts.0 / 1000.0, 6), v.current.label()) } else { v.to_string() }
}

/// The voltages as the reader reads them back: `in / out`, `in X`, `out X`, or a power supply's DC
/// output alone.
fn voltages(input: Option<RatedVoltage>, output: Option<RatedVoltage>, dc_output_alone: bool) -> Option<String> {
    match (input, output) {
        (Some(i), Some(o)) => Some(format!("{} / {}", side_words(i), side_words(o))),
        (Some(i), None) => Some(format!("in {}", side_words(i))),
        (None, Some(o)) if dc_output_alone && o.current == Current::Dc => Some(side_words(o)),
        (None, Some(o)) => Some(format!("out {}", side_words(o))),
        (None, None) => None,
    }
}

impl fmt::Display for PowerSupply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&super::join_parts(&DeviceType::PowerSupply(self.clone()).rating_parts()))
    }
}

/// A power supply's or transformer's rating fields, in the rating line's order. `voltages` is the
/// input and output in one part ([`FieldType::SupplyVoltages`]); a power supply's power is in
/// watts, a transformer's in volt-amperes (`apparent_power`). `current` is the output's, a transformer's secondary.
/// `frequency` is the input's. A transformer's phases, impedance voltage and vector group are on its nameplate; a power supply's input
/// current and efficiency come from its datasheet.
pub(super) static FIELDS: &[RatingField] = &[
    RatingField {
        word: "voltages",
        label: "Voltages",
        source: FieldSource::Plate,
        ty: FieldType::SupplyVoltages,
        marker: crate::objects::devices::Marker::None,
        get: |t| {
            let DeviceType::PowerSupply(x) = t else { return None };
            match x {
                PowerSupply::Psu(p) => voltages(p.input, p.output, true),
                PowerSupply::Transformer(x) => voltages(x.input, x.output, false),
            }
        },
        set: |t, v| {
            let DeviceType::PowerSupply(x) = t else { return Err(FieldError::NotHere) };
            let transformer = matches!(x, PowerSupply::Transformer(_));
            let (input, output) = match v.map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => read_voltages(s, transformer)?,
                None => (None, None),
            };
            match x {
                PowerSupply::Psu(p) => (p.input, p.output) = (input, output),
                PowerSupply::Transformer(x) => (x.input, x.output) = (input, output),
            }
            Ok(())
        },
        reads: |v| read_voltages(v, false).is_ok() || read_voltages(v, true).is_ok(),
    },
    rating_field!(
        "current",
        "Output current",
        Plate,
        Amps,
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.output_current,
        DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.output_current
    ),
    rating_field!("power", "Rated power", Plate, Watts, DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.output_power),
    rating_field!("apparent_power", "Rated power", Plate, VoltAmps, DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.rated_power),
    rating_field!("phases", "Phases", Plate, Phases, DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.phases),
    rating_field!(
        "frequency",
        "Rated frequency",
        Plate,
        RatedFrequency,
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.rated_frequency,
        DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.rated_frequency
    ),
    rating_field!(
        "impedance_voltage",
        "Impedance voltage",
        Plate,
        Percent,
        show |u: Percent| format!("uk {u}"),
        after super::marks::IMPEDANCE_VOLTAGE,
        DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.impedance_voltage
    ),
    rating_field!("vector_group", "Vector group", Plate, VectorGroup, DeviceType::PowerSupply(PowerSupply::Transformer(x)) => x.vector_group),
    rating_field!("input_current", "Input current", Datasheet, Amps, DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.input_current),
    rating_field!(
        "efficiency",
        "Efficiency",
        Datasheet,
        Percent,
        show |e: Percent| format!("eff {e}"),
        after super::marks::EFFICIENCY,
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.efficiency
    ),
];
