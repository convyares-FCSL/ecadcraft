//! A transformer's vector group: `Dyn11`.
//!
//! # Semantics
//! - The high-voltage winding comes first, in capitals, then the low-voltage one, each with an N where its neutral is brought out,
//!   then how far the low side lags, in hours of a clock (IEC 60076-1). Text in any case reads.
//! - It is stored as it is written.
//!
//! This module excludes a third winding, and what the group means for an earth fault or for transformers in parallel.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A transformer's vector group.
///
/// # Example
/// ```
/// use ecad_model::objects::devices::VectorGroup;
/// let g = VectorGroup::parse("dyn11").unwrap();
/// assert_eq!(g.to_string(), "Dyn11");
/// assert_eq!(serde_json::to_string(&g).unwrap(), r#""Dyn11""#);
/// assert_eq!(VectorGroup::parse("Dyn12"), None);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VectorGroup {
    high: Winding,
    low: Winding,
    /// 0 to 11.
    clock: u8,
}

/// How one side is wound: its letter in lower case, and whether its neutral is brought out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Winding {
    letter: char,
    neutral: bool,
}

impl Winding {
    /// The winding at the start of `text`, one of `letters`, and what comes after it.
    fn read<'t>(text: &'t str, letters: &[char]) -> Option<(Winding, &'t str)> {
        let letter = text.chars().next().filter(|c| letters.contains(c))?;
        let rest = text.strip_prefix(letter)?;
        // A delta and a single phase have no neutral.
        let after = rest.strip_prefix('n').filter(|_| matches!(letter, 'y' | 'z' | 'a'));
        Some((Winding { letter, neutral: after.is_some() }, after.unwrap_or(rest)))
    }
}

impl fmt::Display for Winding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.letter, if self.neutral { "n" } else { "" })
    }
}

impl VectorGroup {
    /// `Dyn11`, `YNd1`, `Ii0`, in any case; `None` for anything else.
    pub fn parse(text: &str) -> Option<VectorGroup> {
        let text = text.trim().to_lowercase();
        let (high, rest) = Winding::read(&text, &['d', 'y', 'z', 'i'])?;
        let (low, rest) = Winding::read(rest, &['d', 'y', 'z', 'i', 'a'])?;
        let clock = Some(rest).filter(|r| crate::naming::words::is_digits(r) && r.len() <= 2)?.parse().ok().filter(|c| *c < 12)?;
        Some(VectorGroup { high, low, clock })
    }
}

impl fmt::Display for VectorGroup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}", self.high.to_string().to_uppercase(), self.low, self.clock)
    }
}

impl Serialize for VectorGroup {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for VectorGroup {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<VectorGroup, D::Error> {
        let text = String::deserialize(d)?;
        VectorGroup::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("not a vector group: {text:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::VectorGroup;

    #[test]
    fn a_vector_group_reads_in_any_case_and_back() {
        for (text, want) in
            [("Dyn11", "Dyn11"), ("DYN5", "Dyn5"), ("ynD1", "YNd1"), ("Yzn11", "Yzn11"), ("ii0", "Ii0"), ("YNa0", "YNa0"), ("dd00", "Dd0")]
        {
            let g = VectorGroup::parse(text).unwrap_or_else(|| panic!("{text}"));
            assert_eq!(g.to_string(), want);
            assert_eq!(VectorGroup::parse(want), Some(g));
        }
        for bad in ["", "D", "Dyn", "Dyn12", "Dyn-1", "Dny11", "11", "Dynn1", "Xyn11", "Dyn111", "Ünd1"] {
            assert_eq!(VectorGroup::parse(bad), None, "{bad}");
        }
    }
}
