//! The supply a person gives for a trial, read from the form every supply is written in.
//!
//! # Semantics
//! - It reads what a [`Supply`] writes of itself, with or without a space before a unit: `400/230 V 3~ 50 Hz`, `230 V 1~`,
//!   `120/240 V 1~ 60 Hz`, `24 V DC`. Any other spelling is refused, and the refusal shows the form.

use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::{Hertz, Volts};
use ecad_model::objects::devices::reading::{decimal, pieces};

use crate::ProjectError;

const FORM: &str = "Type a supply like 400/230 V 3~ 50 Hz, 230 V 1~ 50 Hz or 24 V DC.";

/// Reads `text`.
///
/// # Errors
/// It is not written as a supply is, or no supply can be so.
///
/// # Example
/// ```
/// use ecad_engine::simulation::supply::read;
/// for text in ["400/230 V 3~ 50 Hz", "120/240 V 1~ 60 Hz", "24 V DC"] {
///     assert_eq!(read(text).unwrap().to_string(), text);
/// }
/// assert!(read("400").is_err());
/// ```
pub fn read(text: &str) -> Result<Supply, ProjectError> {
    let mut spaced = String::new();
    for c in text.chars() {
        if c.is_ascii_alphabetic() && spaced.ends_with(|last: char| last.is_ascii_digit()) {
            spaced.push(' ');
        }
        spaced.push(c);
    }
    let supply = of(&pieces(&spaced)).ok_or_else(|| ProjectError::refused(FORM))?;
    supply.problem().map_or(Ok(supply), |why| Err(ProjectError::refused(why)))
}

fn of(pieces: &[String]) -> Option<Supply> {
    let pieces: Vec<&str> = pieces.iter().map(String::as_str).collect();
    let (volts, phases, frequency) = match pieces[..] {
        [volts, "v", phases] => (volts, phases, None),
        [volts, "v", phases, hertz, "hz"] if phases != "dc" => (volts, phases, Some(Hertz(decimal(hertz)?))),
        _ => return None,
    };
    let (first, second) = match volts.split_once('/') {
        Some((first, second)) => (decimal(first)?, Some(decimal(second)?)),
        None => (decimal(volts)?, None),
    };
    match (phases, second) {
        ("dc", None) => Some(Supply::Dc { nominal: Volts(first) }),
        ("3~", neutral) => Some(Supply::Ac3 { line_to_line: Volts(first), line_to_neutral: neutral.map(Volts), frequency }),
        ("1~", between) => Some(Supply::Ac1 { line_to_neutral: Volts(first), line_to_line: between.map(Volts), frequency }),
        _ => None,
    }
}
