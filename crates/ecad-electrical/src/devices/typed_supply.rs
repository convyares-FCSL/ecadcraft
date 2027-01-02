//! Reading a supply as a person types it (`400/230 V 3~ 50 Hz`).

use crate::error::CmdError;
use ecad_model::connectivity::supply::Supply;
use ecad_model::geometry::units::{Hertz, Volts};
use ecad_model::objects::devices::fields::FieldValue;
use ecad_model::objects::devices::reading::{decimal, pieces};

/// Read a typed supply: `400/230 V 3~ 50 Hz`, `400 V 3~`, `230 V 1~`, `120/240 V 1~`, `24 V DC`, `-15 V DC` (`3ph`, `1ph`,
/// `AC` and a decimal comma also read), or in the kV a device's voltage reads in (`11 kV 3~`, `20/11.5 kV 3~`). Phases and system are said, never guessed.
///
/// # Errors
/// What is missing or does not read, in words.
pub fn read(text: &str) -> Result<Supply, CmdError> {
    let mut volts: Option<(f64, Option<f64>)> = None;
    let mut hertz: Option<f64> = None;
    let (mut three, mut one, mut dc) = (false, false, false);
    // `+24 V DC` is `24 V DC`.
    let words = pieces(text.trim_start().trim_start_matches('+'));
    let mut i = 0;
    while let Some(w) = words.get(i) {
        i += 1;
        match w.as_str() {
            "3~" | "3ph" | "3-phase" => three = true,
            "1~" | "1ph" | "1-phase" => one = true,
            "dc" | "vdc" => dc = true,
            "ac" | "vac" | "v" => {}
            _ => {
                let (num, mut unit) = match w.find(|c: char| c.is_ascii_alphabetic() || c == '~') {
                    Some(at) => w.split_at(at),
                    None => (w.as_str(), ""),
                };
                // A unit after a bare number: `400 V`, `50 Hz`.
                if unit.is_empty()
                    && let Some(u) = words.get(i).filter(|n| matches!(n.as_str(), "v" | "vac" | "vdc" | "kv" | "hz"))
                {
                    unit = u;
                    i += 1;
                }
                match unit {
                    "hz" if hertz.is_none() => hertz = Some(decimal(num).ok_or_else(|| CmdError::refused(format!("'{w}' is not a frequency")))?),
                    "v" | "vac" | "vdc" | "kv" | "" if volts.is_none() && !num.is_empty() => {
                        dc |= unit == "vdc";
                        let one = if unit == "kv" { Volts::parse("1 kV").map_or(1000.0, |v| v.0) } else { 1.0 };
                        let (a, b) = match num.split_once('/') {
                            Some((a, b)) => (a, Some(b)),
                            None => (num, None),
                        };
                        let a = decimal(a).ok_or_else(|| CmdError::refused(format!("'{w}' is not a voltage")))?;
                        let b = b.map(|b| decimal(b).ok_or_else(|| CmdError::refused(format!("'{w}' is not a voltage")))).transpose()?;
                        volts = Some((a * one, b.map(|b| b * one)));
                    }
                    "~" if num == "3" => three = true,
                    "~" if num == "1" => one = true,
                    _ => return Err(CmdError::refused(format!("'{w}' does not read as part of a supply"))),
                }
            }
        }
    }
    let (v, second) = volts.ok_or_else(|| CmdError::refused("a supply needs its voltage, for example 400/230 V 3~ 50 Hz"))?;
    let frequency = hertz.map(Hertz);
    let supply = match (dc, three, one, second) {
        (true, false, false, None) if frequency.is_none() => Supply::Dc { nominal: Volts(v) },
        (true, ..) => return Err(CmdError::refused("a DC supply has one voltage and no phases or frequency")),
        (false, true, true, _) => return Err(CmdError::refused("it says both 3~ and 1~")),
        (false, true, false, ln) => Supply::Ac3 { line_to_line: Volts(v), line_to_neutral: ln.map(Volts), frequency },
        (false, false, true, None) => Supply::Ac1 { line_to_neutral: Volts(v), line_to_line: None, frequency },
        // Split phase, written either way round: a line is always less to the neutral than to the other line.
        (false, false, true, Some(u)) => Supply::Ac1 { line_to_neutral: Volts(v.min(u)), line_to_line: Some(Volts(v.max(u))), frequency },
        (false, false, false, _) => return Err(CmdError::refused("say the phases (3~ or 1~) or DC")),
    };
    match supply.problem() {
        Some(p) => Err(CmdError::refused(p)),
        None => Ok(supply),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_supply_reads_into_its_fields_and_back() {
        for (text, want) in [
            ("400/230 V 3~ 50 Hz", "400/230 V 3~ 50 Hz"),
            ("400/230V 3~ 50Hz", "400/230 V 3~ 50 Hz"),
            ("400 V 3ph", "400 V 3~"),
            ("400 VAC 3~", "400 V 3~"),
            ("230 V 1~ 60 Hz", "230 V 1~ 60 Hz"),
            ("120/240 V 1~ 60 Hz", "120/240 V 1~ 60 Hz"),
            ("+24 V DC", "24 V DC"),
            ("240/120 V 1ph 60 Hz", "120/240 V 1~ 60 Hz"),
            ("24 V DC", "24 V DC"),
            ("24VDC", "24 V DC"),
            ("-15VDC", "-15 V DC"),
            ("12,5 V DC", "12.5 V DC"),
            ("11 kV 3~ 50 Hz", "11 kV 3~ 50 Hz"),
            ("11kV 3~", "11 kV 3~"),
            ("11000 V 3~ 50 Hz", "11 kV 3~ 50 Hz"),
            ("20/11,5 kV 3~", "20/11.5 kV 3~"),
            ("12.47 kV 3~ 60 Hz", "12.47 kV 3~ 60 Hz"),
            ("0.4 kV 3~", "400 V 3~"),
            ("1000 V 3~", "1000 V 3~"),
            ("-1.5 kV DC", "-1.5 kV DC"),
        ] {
            let got = read(text).ok().map(|s| s.to_string());
            assert_eq!(got.as_deref(), Some(want), "{text}");
            assert_eq!(read(want).ok().map(|s| s.to_string()).as_deref(), Some(want), "{want} reads back");
        }
        for (text, start) in [
            ("-230 V 1~", "A supply's voltage is more than 0"),
            ("400 V", "say the phases"),
            ("50 Hz 3~", "a supply needs its voltage"),
            ("230/400 V 3~", "A supply's line-to-neutral voltage is below"),
            ("240/240 V 1~", "A supply's line-to-neutral voltage is below"),
            ("24 V DC 50 Hz", "a DC supply has one voltage"),
            ("400 V 3~ 1~", "it says both"),
            ("1001 kV 3~", "A supply's voltage is more than 0"),
            ("mains", "'mains' does not read"),
            ("0 V DC", "A supply's voltage"),
        ] {
            let got = read(text).err().map(|e| e.to_string()).unwrap_or_default();
            assert!(got.starts_with(start), "{text}: {got}");
        }
    }
}
