//! The sizes of wire a terminal or a ferrule takes, as its datasheet gives them.
//!
//! # Semantics
//! - A range in mm², a range in US sizes (AWG, and kcmil above it), or both. A size is looked up in the range of its own kind
//!   only: 14 AWG is not 2.5 mm², and no size is turned into the other kind.
//! - Written the thinnest first: `0.14-4`, `26-12 AWG`, `0.14-4, 26-12 AWG`, `1/0 AWG-500 kcmil`; one size alone is a range of one
//!   (`2.5`).

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::geometry::units::Mm2;
use crate::objects::wire::WireSize;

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
/// assert_eq!(WireRange::parse("6 AWG to 250 MCM").unwrap().to_string(), "6 AWG-250 kcmil");
/// assert!(WireRange::parse("4-0.14").is_none() && WireRange::parse("2.5-12 AWG").is_none());
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WireRange {
    mm2: Option<(Mm2, Mm2)>,
    /// Neither end is in mm².
    us: Option<(WireSize, WireSize)>,
}

impl WireRange {
    /// The range `text` says, in any of the forms people write; `None` when it says none.
    pub fn parse(text: &str) -> Option<WireRange> {
        let mut out = WireRange { mm2: None, us: None };
        for part in parts(text) {
            let ends = part.replace(" to ", "-").replace(['\u{2013}', '\u{2026}'], "-").replace("..", "-");
            let (from, to) = ends.split_once('-').unwrap_or((&ends, &ends));
            // `26-12 AWG`: the unit is written once, at either end.
            let unit = |t: &str| ["awg", "kcmil", "mcm"].into_iter().find(|u| t.to_ascii_lowercase().contains(u));
            let read = |t: &str, other: &str| match (unit(t), unit(other)) {
                (None, Some(u)) => WireSize::parse(&format!("{t} {u}")),
                _ => WireSize::parse(t),
            };
            match (read(from, to)?, read(to, from)?) {
                (WireSize::Mm2(a), WireSize::Mm2(b)) if a <= b && out.mm2.is_none() => out.mm2 = Some((a, b)),
                (WireSize::Mm2(_), _) | (_, WireSize::Mm2(_)) => return None,
                (a, b) if !a.listed(&b).is_gt() && out.us.is_none() => out.us = Some((a, b)),
                _ => return None,
            }
        }
        (out.mm2.is_some() || out.us.is_some()).then_some(out)
    }

    /// Whether it takes a wire of `size`; `None` when it gives no range of that size's kind.
    pub fn takes(&self, size: WireSize) -> Option<bool> {
        match size {
            WireSize::Mm2(x) => self.mm2.map(|(a, b)| a <= x && x <= b),
            WireSize::Awg(_) | WireSize::Kcmil(_) => self.us.map(|(a, b)| !a.listed(&size).is_gt() && !size.listed(&b).is_gt()),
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
            if self.us.is_some() {
                f.write_str(", ")?;
            }
        }
        match self.us {
            Some((a, b)) if a == b => write!(f, "{a}"),
            // The unit once, where both ends have it.
            Some((WireSize::Awg(a), b @ WireSize::Awg(_))) => write!(f, "{a}-{b}"),
            Some((WireSize::Kcmil(a), b @ WireSize::Kcmil(_))) => write!(f, "{a}-{b}"),
            Some((a, b)) => write!(f, "{a}-{b}"),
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
