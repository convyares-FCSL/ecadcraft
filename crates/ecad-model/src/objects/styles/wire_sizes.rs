//! The sizes a wire type is made in, and the figures of each.
//!
//! # Semantics
//! - One line for each size, listed as [`WireSize::listed`] orders them. 14 AWG and 2.5 mm² are two wires with a line each:
//!   neither is turned into the other.
//! - A line holds the figures that go by the size alone, whatever the colour: its amps, resistance, diameter, weight, copper
//!   and ferrule, and the data sheet of that size where it has one of its own. Each colour it is sold in has its own part number
//!   and supplier part number.
//! - What the amps are based on is the type's to say, once for all its sizes.
//! - A figure left out is not known. Nothing stands in for it: a check that needs it names it.

use serde::{Deserialize, Serialize};

use super::wire::MAX_PART_TEXT;
use crate::geometry::units::{Amps, KgPerKm, Mm, OhmsPerKm};
use crate::naming::text::Text;
use crate::naming::web::WebAddress;
use crate::objects::parts::PartLine;
use crate::objects::wire::{Colours, WireSize};

/// Most sizes of one wire type.
pub const MAX_SIZES: usize = 64;
/// Most colours of one size.
pub const MAX_SIZE_COLOURS: usize = 64;

/// One colour a size is sold in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeColour {
    pub colours: Colours,
    /// The part number of this size in this colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Text<MAX_PART_TEXT>>,
    /// What the type's supplier calls it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub supplier_part_no: Option<Text<MAX_PART_TEXT>>,
}

impl SizeColour {
    /// `colours` with no part number.
    pub fn new(colours: Colours) -> SizeColour {
        SizeColour { colours, manufacturer_part_no: None, supplier_part_no: None }
    }
}

/// Why the sizes of a wire type are not well formed.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SizesRefused {
    #[error("{size}: its {figure} is more than 0 and at most 100000")]
    Figure { size: WireSize, figure: &'static str },
    #[error("{size} has {colours} colours, at most {MAX_SIZE_COLOURS}")]
    Colours { size: WireSize, colours: usize },
    #[error("{size} has {colours} twice")]
    ColourTwice { size: WireSize, colours: Colours },
    #[error("the ferrule of {size}: {why}")]
    Ferrule { size: WireSize, why: String },
    #[error("a wire type has at most {MAX_SIZES} sizes")]
    TooMany,
    #[error("the sizes {0} and {1} are out of order or the same")]
    Order(WireSize, WireSize),
}

/// One size of a wire type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeLine {
    pub size: WireSize,
    /// The colours it is used in, in the order typed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colours: Vec<SizeColour>,
    /// The current it carries, as the type says its amps are given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps: Option<Amps>,
    /// Its resistance at 20 °C.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resistance: Option<OhmsPerKm>,
    /// Its diameter over the insulation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outside_diameter: Option<Mm>,
    /// What it weighs, insulation and all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight: Option<KgPerKm>,
    /// The copper in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copper: Option<KgPerKm>,
    /// The data sheet of this size; left out: the type's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<WebAddress>,
    /// The ferrule it is ended with, one at each end that lands on a point: a consumable. Left out: none is bought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferrule: Option<PartLine>,
}

impl SizeLine {
    /// A line of `size` with nothing said of it.
    pub fn new(size: WireSize) -> SizeLine {
        SizeLine {
            size,
            colours: Vec::new(),
            amps: None,
            resistance: None,
            outside_diameter: None,
            weight: None,
            copper: None,
            datasheet: None,
            ferrule: None,
        }
    }

    /// Its line for `colours`, when it is sold in them.
    pub fn colour(&self, colours: &Colours) -> Option<&SizeColour> {
        self.colours.iter().find(|c| c.colours == *colours)
    }

    /// Whether it is well formed.
    ///
    /// # Errors
    /// The first thing that is not.
    pub fn check(&self) -> Result<(), SizesRefused> {
        let size = self.size;
        let figures = [
            ("amps", self.amps.map(|v| v.0)),
            ("resistance", self.resistance.map(|v| v.0)),
            ("outside diameter", self.outside_diameter.map(|v| v.0)),
            ("weight", self.weight.map(|v| v.0)),
            ("copper", self.copper.map(|v| v.0)),
        ];
        if let Some((figure, _)) = figures.into_iter().find(|(_, v)| v.is_some_and(|v| !v.is_finite() || v <= 0.0 || v > 100_000.0)) {
            return Err(SizesRefused::Figure { size, figure });
        }
        if self.colours.len() > MAX_SIZE_COLOURS {
            return Err(SizesRefused::Colours { size, colours: self.colours.len() });
        }
        if let Some((_, c)) = self.colours.iter().enumerate().find(|(i, c)| self.colours.iter().take(*i).any(|x| x.colours == c.colours)) {
            return Err(SizesRefused::ColourTwice { size, colours: c.colours.clone() });
        }
        match self.ferrule.as_ref().and_then(PartLine::problem_in_pieces) {
            Some(why) => Err(SizesRefused::Ferrule { size, why: why.to_string() }),
            None => Ok(()),
        }
    }
}

/// The sizes of one wire type, one line for each, in list order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(try_from = "Vec<SizeLine>", into = "Vec<SizeLine>")]
pub struct WireSizes(Vec<SizeLine>);

impl WireSizes {
    /// The lines, in list order.
    pub fn lines(&self) -> &[SizeLine] {
        &self.0
    }

    /// Whether it has none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The line of `size`.
    pub fn line(&self, size: WireSize) -> Option<&SizeLine> {
        self.0.iter().find(|l| l.size == size)
    }

    /// Puts `line` in the place of the one of its size, or adds it.
    ///
    /// # Errors
    /// A line that is not well formed, or one more than [`MAX_SIZES`].
    pub fn put(&mut self, line: SizeLine) -> Result<(), SizesRefused> {
        line.check()?;
        match self.0.binary_search_by(|l| l.size.listed(&line.size)) {
            Ok(i) => {
                if let Some(old) = self.0.get_mut(i) {
                    *old = line;
                }
            }
            Err(_) if self.0.len() >= MAX_SIZES => return Err(SizesRefused::TooMany),
            Err(i) => self.0.insert(i, line),
        }
        Ok(())
    }

    /// Takes the line of `size` out; whether there was one.
    pub fn remove(&mut self, size: WireSize) -> bool {
        let before = self.0.len();
        self.0.retain(|l| l.size != size);
        self.0.len() != before
    }
}

impl TryFrom<Vec<SizeLine>> for WireSizes {
    type Error = SizesRefused;

    /// Strict: well-formed lines, one for each size, in list order.
    fn try_from(lines: Vec<SizeLine>) -> Result<WireSizes, SizesRefused> {
        if lines.len() > MAX_SIZES {
            return Err(SizesRefused::TooMany);
        }
        lines.iter().try_for_each(SizeLine::check)?;
        match lines.windows(2).find(|w| matches!(w, [a, b] if !a.size.listed(&b.size).is_lt())) {
            Some([a, b]) => Err(SizesRefused::Order(a.size, b.size)),
            _ => Ok(WireSizes(lines)),
        }
    }
}

impl From<WireSizes> for Vec<SizeLine> {
    fn from(s: WireSizes) -> Vec<SizeLine> {
        s.0
    }
}

/// `2.5: BK (P-1), BN; 24 A`: the line in words, for a message, a list and the inspector.
impl std::fmt::Display for SizeLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let colour = |c: &SizeColour| {
            let numbers: Vec<String> = [&c.manufacturer_part_no, &c.supplier_part_no].into_iter().flatten().map(ToString::to_string).collect();
            if numbers.is_empty() { c.colours.to_string() } else { format!("{} ({})", c.colours, numbers.join(" / ")) }
        };
        let mut said = vec![self.colours.iter().map(colour).collect::<Vec<_>>().join(", ")];
        said.push(self.amps.map(|v| v.to_string()).unwrap_or_default());
        said.push(self.resistance.map(|v| v.to_string()).unwrap_or_default());
        said.push(self.outside_diameter.map(|v| format!("diameter {v}")).unwrap_or_default());
        said.push(self.weight.map(|v| v.to_string()).unwrap_or_default());
        said.push(self.copper.map(|v| format!("copper {v}")).unwrap_or_default());
        said.push(self.datasheet.as_ref().map(ToString::to_string).unwrap_or_default());
        if let Some(p) = &self.ferrule {
            said.push(format!("ferrule {}", p.named()));
            said.push(p.wire_sizes.map(|r| format!("it takes {r}")).unwrap_or_default());
        }
        said.retain(|s| !s.is_empty());
        write!(f, "{}: {}", self.size, said.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(t: &str) -> WireSize {
        WireSize::parse(t).unwrap()
    }

    #[test]
    fn sizes_are_listed_thinnest_first_one_line_each() {
        let mut s = WireSizes::default();
        for t in ["14 AWG", "2.5", "0.5", "18 AWG"] {
            s.put(SizeLine::new(size(t))).unwrap();
        }
        s.put(SizeLine { amps: Some(Amps(24.0)), ..SizeLine::new(size("2.5")) }).unwrap();
        let listed: Vec<String> = s.lines().iter().map(|l| l.size.to_string()).collect();
        assert_eq!(listed, ["0.5", "2.5", "18 AWG", "14 AWG"]);
        assert_eq!(s.line(size("2.5")).and_then(|l| l.amps), Some(Amps(24.0)));
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<WireSizes>(&text).unwrap(), s);
        assert!(s.remove(size("14 AWG")) && !s.remove(size("14 AWG")));
    }

    #[test]
    fn a_stored_list_out_of_order_or_with_a_figure_out_of_range_does_not_read() {
        for text in [
            r#"[{"size":"2.5"},{"size":"0.5"}]"#,
            r#"[{"size":"2.5"},{"size":"2.5"}]"#,
            r#"[{"size":"2.5","amps":0.0}]"#,
            r#"[{"size":"2.5","colours":[{"colours":"BK"},{"colours":"BK"}]}]"#,
            r#"[{"size":"2.5","colour":"BK"}]"#,
        ] {
            assert!(serde_json::from_str::<WireSizes>(text).is_err(), "{text}");
        }
    }
}
