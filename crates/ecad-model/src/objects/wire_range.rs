//! The sizes of wire a terminal or a ferrule takes, as its datasheet gives them.
//!
//! # Semantics
//! - A range in mm², a range in AWG, or both. A size is looked up in the range of its own kind only: 14 AWG is not 2.5 mm²,
//!   and no size is turned into the other kind.
//! - Written the thinnest first: `0.14-4`, `26-12 AWG`, `0.14-4, 26-12 AWG`; one size alone is a range of one (`2.5`).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::geometry::units::Mm2;
use crate::objects::wire::{Awg, WireSize};

/// The sizes of wire something takes.
///
/// # Example
/// ```
/// use ecad_model::objects::wire::WireSize;
/// use ecad_model::objects::wire_range::WireRange;
/// let r = WireRange::parse("0,14 to 4 mm², 26-12 AWG").unwrap();
/// assert_eq!(r.to_string(), "0.14-4, 26-12 AWG");
/// let takes = |s: &str| r.takes(WireSize::parse(s).unwrap());
/// assert_eq!((takes("2.5"), takes("6"), takes("14 AWG"), takes("10 AWG")), (Some(true), Some(false), Some(true), Some(false)));
/// assert_eq!(WireRange::parse("2.5").unwrap().takes(WireSize::parse("14 AWG").unwrap()), None, "it does not say");
/// assert!(WireRange::parse("4-0.14").is_none() && WireRange::parse("2.5-12 AWG").is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireRange {
    mm2: Option<(Mm2, Mm2)>,
    awg: Option<(Awg, Awg)>,
}

impl WireRange {
    /// The range `text` says, in any of the forms people write; `None` when it says none.
    pub fn parse(text: &str) -> Option<WireRange> {
        let mut out = WireRange { mm2: None, awg: None };
        for part in parts(text) {
            let ends = part.replace(" to ", "-").replace(['\u{2013}', '\u{2026}'], "-").replace("..", "-");
            let (from, to) = ends.split_once('-').unwrap_or((&ends, &ends));
            // `26-12 AWG`: the unit is written once, at either end.
            let gauge = |t: &str| t.to_ascii_lowercase().contains("awg");
            let read = |t: &str| if (gauge(from) || gauge(to)) && !gauge(t) { WireSize::parse(&format!("{t} AWG")) } else { WireSize::parse(t) };
            match (read(from)?, read(to)?) {
                (WireSize::Mm2(a), WireSize::Mm2(b)) if a <= b && out.mm2.is_none() => out.mm2 = Some((a, b)),
                (WireSize::Awg(a), WireSize::Awg(b)) if a >= b && out.awg.is_none() => out.awg = Some((a, b)),
                _ => return None,
            }
        }
        (out.mm2.is_some() || out.awg.is_some()).then_some(out)
    }

    /// Whether it takes a wire of `size`; `None` when it gives no range of that size's kind.
    pub fn takes(&self, size: WireSize) -> Option<bool> {
        match size {
            WireSize::Mm2(x) => self.mm2.map(|(a, b)| a <= x && x <= b),
            // A larger gauge is a thinner wire.
            WireSize::Awg(g) => self.awg.map(|(a, b)| a >= g && g >= b),
        }
    }
}

/// The ranges of `text`, one for each kind: parted by a semicolon, or by a comma that is no decimal comma.
fn parts(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.trim().chars().take(64).collect();
    let digit = |i: Option<usize>| i.and_then(|i| chars.get(i)).is_some_and(char::is_ascii_digit);
    let mut out = vec![String::new()];
    for (i, c) in chars.iter().enumerate() {
        let decimal = *c == ',' && digit(i.checked_sub(1)) && digit(Some(i + 1));
        match (matches!(c, ',' | ';') && !decimal, out.last_mut()) {
            (true, _) => out.push(String::new()),
            (false, Some(last)) => last.push(*c),
            (false, None) => {}
        }
    }
    out
}

impl fmt::Display for WireRange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some((a, b)) = self.mm2 {
            if a == b {
                write!(f, "{}", a.0)?
            } else {
                write!(f, "{}-{}", a.0, b.0)?
            }
            if self.awg.is_some() {
                f.write_str(", ")?;
            }
        }
        match self.awg {
            Some((a, b)) if a == b => write!(f, "{a} AWG"),
            Some((a, b)) => write!(f, "{a}-{b} AWG"),
            None => Ok(()),
        }
    }
}

impl Serialize for WireRange {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// Strict: only the stored form reads.
impl<'de> Deserialize<'de> for WireRange {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        WireRange::parse(&text)
            .filter(|r| r.to_string() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("`{}` is not a range of wire sizes (`0.14-4, 26-12 AWG`)", text.escape_debug())))
    }
}
