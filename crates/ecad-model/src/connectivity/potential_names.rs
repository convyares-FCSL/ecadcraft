//! What a potential's name says it is: its kind, and the voltage of a DC one.
//!
//! # Semantics
//! - It fills in a potential when it is made ([`said_by`]) and is never asked again: what is stored is what counts, and a
//!   person changes it freely.
//! - `L`, `L1`, `L2` and `L3` are lines, `N` a neutral, `PE`, `FE` and `PEN` earths (IEC 60445).
//! - A voltage (`24V`, `+24`, `-10V`, `24V DC`, `24V1`) is a DC line of that voltage, with its sign, and 0 V a return. One
//!   with no sign and no `DC` above 60 V (`230V`) is a line of a voltage not known, as it is AC more often than not, and so
//!   is one that says `AC`.
//! - Any other name says nothing.
//!
//! This module reads names; it holds nothing.

use super::supply::Supply;
use super::wiring::PotentialKind;
use crate::geometry::units::Volts;

/// The highest voltage a name with no sign and no `DC` is taken as DC, in volts: extra-low voltage.
const DC_BY_ITSELF: f64 = 60.0;

/// What a name says; empty when it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Said {
    pub kind: Option<PotentialKind>,
    /// The supply of a DC line.
    pub supply: Option<Supply>,
}

/// What the potential's name `name` says.
///
/// # Example
/// ```
/// use ecad_model::connectivity::potential_names::said_by;
/// use ecad_model::connectivity::wiring::PotentialKind;
/// let said = said_by("-10V");
/// assert_eq!((said.kind, said.supply.map(|s| s.to_string())), (Some(PotentialKind::Line), Some("-10 V DC".to_string())));
/// assert_eq!(said_by("0V").kind, Some(PotentialKind::Return));
/// ```
pub fn said_by(name: &str) -> Said {
    let name = name.trim().to_uppercase().replace('\u{2212}', "-").replace(',', ".");
    let kind = |k| Said { kind: Some(k), supply: None };
    match name.as_str() {
        "L" | "L1" | "L2" | "L3" => return kind(PotentialKind::Line),
        "N" => return kind(PotentialKind::Neutral),
        "PE" | "FE" | "PEN" => return kind(PotentialKind::Earth),
        _ => {}
    }
    let Some((volts, dc)) = voltage(&name) else { return Said::default() };
    if volts == 0.0 {
        return kind(PotentialKind::Return);
    }
    let supply = Some(Supply::Dc { nominal: Volts(volts) }).filter(|s| dc && s.problem().is_none());
    Said { kind: Some(PotentialKind::Line), supply }
}

/// The voltage `name` starts with, in capitals, and whether it is DC; `None` when it starts with none.
fn voltage(name: &str) -> Option<(f64, bool)> {
    let (signed, digits) = match name.strip_prefix(['+', '-']) {
        Some(rest) => (true, rest),
        None => (false, name),
    };
    let end = digits.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(digits.len());
    let (number, rest) = digits.split_at_checked(end)?;
    let size: f64 = number.parse().ok()?;
    let rest = rest.trim_start();
    // `+24` and `0` need no unit; another bare number is no voltage.
    if rest.is_empty() {
        return (signed || size == 0.0).then_some((if name.starts_with('-') { -size } else { size }, true));
    }
    let after = rest.strip_prefix('V')?.trim_start();
    let (says_dc, says_ac) = (after.starts_with("DC"), after.starts_with("AC"));
    // `24VA` and `24VB` are no voltage; `24V1`, `24V-2` and `24V F1` are.
    let joined = rest.chars().nth(1).is_some_and(char::is_alphabetic);
    if joined && !says_dc && !says_ac {
        return None;
    }
    let dc = !says_ac && (signed || says_dc || size <= DC_BY_ITSELF);
    Some((if name.starts_with('-') { -size } else { size }, dc))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_says_the_kind_and_the_voltage() {
        let line = |v: &str| (Some(PotentialKind::Line), Some(v.to_string()));
        for (name, want) in [
            ("24V", line("24 V DC")),
            ("+24", line("24 V DC")),
            ("+24 V", line("24 V DC")),
            ("-10V", line("-10 V DC")),
            ("\u{2212}15V", line("-15 V DC")),
            ("24V1", line("24 V DC")),
            ("24V-2", line("24 V DC")),
            ("24V F1", line("24 V DC")),
            ("3,3V", line("3.3 V DC")),
            ("110VDC", line("110 V DC")),
            ("230V", (Some(PotentialKind::Line), None)),
            ("24VAC", (Some(PotentialKind::Line), None)),
            ("0V", (Some(PotentialKind::Return), None)),
            ("0V-2", (Some(PotentialKind::Return), None)),
            ("0", (Some(PotentialKind::Return), None)),
            ("l2", (Some(PotentialKind::Line), None)),
            ("N", (Some(PotentialKind::Neutral), None)),
            ("PE", (Some(PotentialKind::Earth), None)),
            ("PEN", (Some(PotentialKind::Earth), None)),
        ] {
            let said = said_by(name);
            assert_eq!((said.kind, said.supply.map(|s| s.to_string())), want, "{name}");
        }
    }

    #[test]
    fn any_other_name_says_nothing() {
        for name in ["", "24", "24VA", "CTRL", "V24", "+", "-V", "1.2.3V", "L4", "SAFE-24V"] {
            assert_eq!(said_by(name), Said::default(), "{name}");
        }
    }
}
