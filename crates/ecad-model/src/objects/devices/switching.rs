//! A switching device's operator and rating: typed fields, never a stored display string.
//!
//! # Semantics
//! - [`Operator`] says what operates it: a coil (relays, contactors), a solid-state input (an SSR)
//!   or a hand (push buttons, selectors, switch-disconnectors). The symbol declares it.
//! - A coil or an SSR input has a rated control voltage (`24 V DC`) and a power (`3 W`).
//! - The switched side has an AC-3 rating (IEC 60947-4-1, motor switching): the rated operational
//!   current (`AC-3 9 A`) and the motor power it switches (`4 kW`), and the operational voltage
//!   they are rated at (`Ue 400 V`: an AC-3 current means nothing without it).
//! - Its nameplate also gives its conventional thermal current (`Ith 20 A`: the resistive and
//!   auxiliary-circuit rating; a push button, selector or relay has no AC-3 value at all) and its
//!   rated insulation voltage (`Ui 690 V`: the highest circuit voltage it may switch or sit beside).
//! - Every field may be empty (not typed yet); [`Switching::is_unrated`] says when all are.
//!   [`fmt::Display`] writes the set fields in a fixed order (`coil 24 V DC, 3 W, AC-3 9 A, 4 kW,
//!   Ue 400 V, Ith 20 A, Ui 690 V`), which is what the drawing and every command's answer show.
//!
//! - `contacts` is what the part offers ([`ContactSet`]) and `contact_table` where its contact
//!   table goes (none: the project's default); neither is part of the rating.
//!
//! This module excludes reading a typed rating text ([`super::reading`]) and
//! numbering the contacts a device offers (`ecad-electrical`'s `reference`).
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::DeviceType;
use crate::objects::devices::fields::{FieldError, FieldType};
use crate::objects::devices::{FieldSource, RatingField};

use crate::objects::devices::contacts::{ContactSet, ContactTable};

use crate::geometry::units::{Amps, RatedVoltage, Volts, Watts};

/// The largest control voltage of a coil or SSR input, in volts.
pub const MAX_CONTROL_VOLTS: f64 = 1000.0;
/// The largest power of a coil or SSR input, in watts.
pub const MAX_CONTROL_WATTS: f64 = 1000.0;
/// The largest AC-3 rated operational current, in amperes.
pub const MAX_AC3_AMPS: f64 = 6300.0;
/// The largest AC-3 motor power, in watts (4 MW).
pub const MAX_AC3_WATTS: f64 = 4_000_000.0;
/// The highest rated operational voltage, in volts.
pub const MAX_OPERATIONAL_VOLTS: f64 = 1000.0;
/// The highest rated insulation voltage, in volts.
pub const MAX_INSULATION_VOLTS: f64 = 1500.0;

/// A switching device: what operates it and its AC-3 rating.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::{Control, Operator, Switching};
/// use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts};
/// let k = Switching {
///     operator: Operator::Coil(Control { voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }), power: None }),
///     ac3_current: Some(Amps(9.0)),
///     ac3_power: None,
///     ..Switching::default()
/// };
/// assert_eq!(k.to_string(), "coil 24 V DC, AC-3 9 A");
/// assert_eq!(
///     serde_json::to_string(&k).unwrap(),
///     r#"{"operator":{"coil":{"voltage":{"volts":24.0,"current":"dc"}}},"ac3_current":9.0}"#
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Switching {
    pub operator: Operator,
    /// The AC-3 rated operational current.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac3_current: Option<Amps>,
    /// The AC-3 motor power it switches.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac3_power: Option<Watts>,
    /// The rated operational voltage (Ue) its AC-3 rating is given at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operational_voltage: Option<Volts>,
    /// The conventional thermal current (Ith).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thermal_current: Option<Amps>,
    /// The rated insulation voltage (Ui).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insulation_voltage: Option<Volts>,
    /// The contacts it offers.
    #[serde(default, skip_serializing_if = "ContactSet::is_empty")]
    pub contacts: ContactSet,
    /// Where its contact table goes; none takes the project's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_table: Option<ContactTable>,
    /// Whether its contact table prints the contacts' descriptions; none takes the project's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_table_descriptions: Option<super::contacts::TableDescriptions>,
    /// Which contacts its contact table lists; none takes the project's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contact_table_rows: Option<super::contacts::TableRows>,
}

/// What operates a switching device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operator {
    /// A coil: relays and contactors.
    Coil(Control),
    /// A solid-state relay's control input.
    SolidState(Control),
    /// A hand: push buttons, selectors, switch-disconnectors.
    Manual,
}

impl Default for Operator {
    fn default() -> Operator {
        Operator::Coil(Control::default())
    }
}

/// The kind of an [`Operator`], without its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OperatorKind {
    Coil,
    SolidState,
    Manual,
}

impl OperatorKind {
    /// The device as a person reads it (`relay or contactor`).
    pub fn label(self) -> &'static str {
        match self {
            OperatorKind::Coil => "relay or contactor",
            OperatorKind::SolidState => "solid-state relay",
            OperatorKind::Manual => "manual switch",
        }
    }

    /// A device operated so, with nothing rated.
    pub fn empty(self) -> Switching {
        let operator = match self {
            OperatorKind::Coil => Operator::Coil(Control::default()),
            OperatorKind::SolidState => Operator::SolidState(Control::default()),
            OperatorKind::Manual => Operator::Manual,
        };
        Switching {
            operator,
            ac3_current: None,
            ac3_power: None,
            operational_voltage: None,
            thermal_current: None,
            insulation_voltage: None,
            contacts: ContactSet::default(),
            contact_table: None,
            contact_table_descriptions: None,
            contact_table_rows: None,
        }
    }
}

/// A coil's or an SSR input's rating: `24 V DC, 3 W`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Control {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voltage: Option<RatedVoltage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<Watts>,
}

impl Switching {
    /// What operates it, without its data.
    pub fn operator_kind(&self) -> OperatorKind {
        match self.operator {
            Operator::Coil(_) => OperatorKind::Coil,
            Operator::SolidState(_) => OperatorKind::SolidState,
            Operator::Manual => OperatorKind::Manual,
        }
    }

    /// Its coil's or SSR input's rating; `None` for a manual switch.
    pub fn control(&self) -> Option<&Control> {
        match &self.operator {
            Operator::Coil(c) | Operator::SolidState(c) => Some(c),
            Operator::Manual => None,
        }
    }

    /// Whether no rating field is set (its contacts and table are not rating fields).
    pub fn is_unrated(&self) -> bool {
        *self == self.unrated()
    }

    /// The same device with nothing rated: its operator kind, contacts and table kept.
    pub fn unrated(&self) -> Switching {
        Switching {
            contacts: self.contacts.clone(),
            contact_table: self.contact_table,
            contact_table_descriptions: self.contact_table_descriptions,
            contact_table_rows: self.contact_table_rows,
            ..self.operator_kind().empty()
        }
    }

    /// Why it is not well formed, if it is not: a value out of range or not a number.
    pub fn problem(&self) -> Option<String> {
        let within = |x: f64, max: f64| x.is_finite() && x > 0.0 && x <= max;
        let control_bad = self.control().is_some_and(|c| {
            c.voltage.is_some_and(|v| !within(v.volts.0, MAX_CONTROL_VOLTS)) || c.power.is_some_and(|w| !within(w.0, MAX_CONTROL_WATTS))
        });
        let bad = control_bad
            || self.ac3_current.is_some_and(|a| !within(a.0, MAX_AC3_AMPS))
            || self.ac3_power.is_some_and(|w| !within(w.0, MAX_AC3_WATTS))
            || self.operational_voltage.is_some_and(|v| !within(v.0, MAX_OPERATIONAL_VOLTS))
            || self.thermal_current.is_some_and(|a| !within(a.0, MAX_AC3_AMPS))
            || self.insulation_voltage.is_some_and(|v| !within(v.0, MAX_INSULATION_VOLTS));
        if bad {
            return Some(format!("a rating value of a {} is out of range", self.operator_kind().label()));
        }
        self.contacts.problem().or_else(|| self.contact_table.and_then(|t| t.problem()))
    }
}

/// A motor power as written on a drawing, in kilowatts: `4 kW`, `0.37 kW`.
pub(crate) fn motor_power(w: Watts) -> String {
    format!("{} kW", w.0 / 1000.0)
}

impl fmt::Display for Switching {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&super::join_parts(&DeviceType::Switching(self.clone()).rating_parts()))
    }
}

/// A switching device's rating fields, in the rating line's order. `control` is the coil's or
/// input's voltage and power in one part (`coil 24 V DC, 3 W`; [`FieldType::Control`]).
pub(super) static FIELDS: &[RatingField] = &[
    RatingField {
        word: "control",
        label: "Control",
        source: FieldSource::Plate,
        ty: FieldType::Control,
        marker: crate::objects::devices::Marker::None,
        get: |t| if let DeviceType::Switching(s) = t { control_text(s) } else { None },
        set: |t, v| {
            let DeviceType::Switching(s) = t else { return Err(FieldError::NotHere) };
            let (Operator::Coil(c) | Operator::SolidState(c)) = &mut s.operator else { return Err(FieldError::NotHere) };
            *c = match v.map(str::trim).filter(|s| !s.is_empty()) {
                Some(text) => read_control(text)?,
                None => Control::default(),
            };
            Ok(())
        },
        reads: |v| read_control(v).is_ok(),
    },
    rating_field!(
        "ac3_current",
        "AC-3 current",
        Plate,
        Amps,
        show |a: Amps| format!("AC-3 {a}"),
        after super::marks::AC3,
        DeviceType::Switching(s) => s.ac3_current
    ),
    rating_field!("ac3_power", "AC-3 power", Plate, Watts, show motor_power, DeviceType::Switching(s) => s.ac3_power),
    rating_field!(
        "operational_voltage",
        "Operational voltage",
        Plate,
        Volts,
        show |v: Volts| format!("Ue {v}"),
        after super::marks::OPERATIONAL_VOLTAGE,
        DeviceType::Switching(s) => s.operational_voltage
    ),
    rating_field!(
        "thermal_current",
        "Thermal current",
        Plate,
        Amps,
        show |a: Amps| format!("Ith {a}"),
        after super::marks::THERMAL_CURRENT,
        DeviceType::Switching(s) => s.thermal_current
    ),
    rating_field!(
        "insulation_voltage",
        "Insulation voltage",
        Plate,
        Volts,
        show |v: Volts| format!("Ui {v}"),
        after super::marks::INSULATION_VOLTAGE,
        DeviceType::Switching(s) => s.insulation_voltage
    ),
];

/// The control `text` gives: a voltage with AC or DC, then its power if given, after `coil` or
/// `input` if written (`coil 24 V DC, 3 W`, `24VDC`).
///
/// # Errors
/// [`FieldError::Bad`]: no voltage with AC or DC, or more than a voltage and a power.
fn read_control(text: &str) -> Result<Control, FieldError> {
    use crate::objects::devices::fields::FieldValue;
    let bad = || FieldError::Bad("a voltage with AC or DC and its power, such as coil 24 V DC, 3 W".into());
    let ps = crate::objects::devices::reading::pieces(text);
    let ps = match ps.split_first() {
        Some((w, rest)) if w == "coil" || w == "input" => rest,
        _ => ps.as_slice(),
    };
    for k in 1..=ps.len() {
        let (v, w) = ps.split_at(k);
        let Ok(voltage) = RatedVoltage::parse(&v.join(" ")) else { continue };
        let power = if w.is_empty() { None } else { Some(Watts::parse(&w.join(" ")).map_err(|_| bad())?) };
        return Ok(Control { voltage: Some(voltage), power });
    }
    Err(bad())
}

/// The coil's or input's voltage and power as one part: `coil 24 V DC, 3 W`.
fn control_text(s: &Switching) -> Option<String> {
    let word = match s.operator {
        Operator::Coil(_) => "coil",
        Operator::SolidState(_) => "input",
        Operator::Manual => "",
    };
    let c = s.control()?;
    let parts: Vec<String> = [c.voltage.map(|v| v.to_string()), c.power.map(|w| w.to_string())].into_iter().flatten().collect();
    let (first, rest) = parts.split_first()?;
    Some(std::iter::once(format!("{word} {first}")).chain(rest.iter().cloned()).collect::<Vec<_>>().join(", "))
}
