//! What a potential's name says it is: its kind, and the voltage of a DC one.
//!
//! # Semantics
//! - It fills in a potential when it is made ([`said_by`]) and is never asked again: what is stored is what counts, and a
//!   person changes it freely.
//! - A name that ISO's table of potentials gives a kind (`library/iso/potentials.csv`) is of that kind: `L1` a phase, `N` a neutral, `PE`
//!   an earth, `PEN` a PEN (IEC 60445). [`listed`] says it, in upper or lower case.
//! - A voltage (`24V`, `+24`, `-10V`, `24V DC`, `24V1`) is DC + of that voltage, DC − with a minus, and 0 V is DC 0 V. One
//!   with no sign and no `DC` above 60 V (`230V`) is a phase of a voltage not known, as it is AC more often than not, and so
//!   is one that says `AC`.
//! - Any other name says nothing.
//!
//! The same table says which potentials a new project has, and how each is numbered and wired ([`PotentialRow`]). What a cell of it may be
//! is said here, for the reader of libraries too.

use std::sync::OnceLock;

use super::supply::Supply;
use super::wiring::{NumberPrefix, PotentialKind, PotentialName};
use crate::StyleRef;
use crate::geometry::units::{Mm, Volts};
use crate::naming::csv::WrongCell;
use crate::naming::words::{Word, flag};
use crate::objects::styles::wire::LineColour;
use crate::objects::wire::{Colours, WireSize};

/// ISO's table of potentials.
pub const POTENTIALS: &str = include_str!("../../../../library/iso/potentials.csv");

/// A row of the table of potentials: a name, and what a potential of that name is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PotentialRow {
    /// `None` until it was read.
    pub name: Option<PotentialName>,
    /// `None`: what the name says by itself, such as a voltage.
    pub kind: Option<PotentialKind>,
    /// Its place in the table of a new project; `None` for a name that is only known.
    pub order: Option<u16>,
    pub prefix: Option<NumberPrefix>,
    pub numbered: bool,
    pub wire_type: Option<StyleRef>,
    pub colours: Option<Colours>,
    pub smallest_size: Option<WireSize>,
    pub line_colour: Option<LineColour>,
    pub line_weight: Option<Mm>,
}

impl PotentialRow {
    /// Takes in the cell `text` of column `word`, a weight in mm.
    ///
    /// # Errors
    /// It is not what the column has: what that is.
    pub fn set(&mut self, word: &str, text: &str) -> Result<(), WrongCell> {
        fn read<T>(got: Option<T>, what: &str) -> Result<Option<T>, WrongCell> {
            got.map(Some).ok_or_else(|| what.into())
        }
        match word {
            "name" => self.name = Some(text.parse().map_err(|e| WrongCell(format!("the name of a potential: {e}")))?),
            "kind" => self.kind = read(PotentialKind::parse(text), &format!("one of {}", PotentialKind::WORDS.join(", ")))?,
            "order" => self.order = read(text.parse().ok(), "a whole number")?,
            "prefix" => self.prefix = Some(text.parse().map_err(|e| WrongCell(format!("what its wire numbers start with: {e}")))?),
            "numbered" => self.numbered = flag(text).ok_or("yes or no")?,
            "wire_type" => self.wire_type = read(StyleRef::builtin(text), "the key of a wire type")?,
            "colours" => self.colours = read(Colours::parse(text), "the code of a colour, or up to three with / between (GN/YE)")?,
            "smallest_size" => self.smallest_size = read(WireSize::parse(text), "a wire size (2.5, 14 AWG)")?,
            "line_colour" => self.line_colour = read(LineColour::parse(text), "wire, ink or the code of a colour")?,
            "line_weight" => {
                let weight = text.parse().ok().filter(|w| (0.13..=2.11).contains(w)).map(Mm);
                self.line_weight = read(weight, "a line weight, 0.13 to 2.11 mm")?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// The rows of ISO's table, read once.
pub fn table() -> &'static [PotentialRow] {
    static ROWS: OnceLock<Vec<PotentialRow>> = OnceLock::new();
    ROWS.get_or_init(|| {
        crate::naming::csv::own_table(POTENTIALS).iter().map(|cells| read(cells.iter().map(|(w, c)| (w.as_str(), c.as_str())))).collect()
    })
}

/// A row of its cells. One that does not read is left out (not reachable in a tested build).
pub(crate) fn read<'a>(cells: impl Iterator<Item = (&'a str, &'a str)>) -> PotentialRow {
    let mut row = PotentialRow::default();
    for (word, cell) in cells {
        let _ = row.set(word, cell);
    }
    row
}

/// The kind that the table `rows` gives the potential named `name`; `None` for a name it does not have, and for one that says its voltage.
pub fn listed(rows: &[PotentialRow], name: &str) -> Option<PotentialKind> {
    rows.iter().find(|r| r.name.as_ref().is_some_and(|n| n.as_str().eq_ignore_ascii_case(name))).and_then(|r| r.kind)
}

/// The highest voltage a name with no sign and no `DC` is taken as DC, in volts: extra-low voltage.
const DC_BY_ITSELF: f64 = 60.0;

/// What a name says; empty when it says nothing.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Said {
    pub kind: Option<PotentialKind>,
    /// The supply of a DC potential.
    pub supply: Option<Supply>,
}

/// What the potential's name `name` says, by the table `rows`: a project's ([`crate::Document::known_potentials`]), or the program's ([`table`]).
///
/// # Example
/// ```
/// use ecad_model::connectivity::potential_names::{said_by, table};
/// use ecad_model::connectivity::wiring::PotentialKind;
/// let said = said_by(table(), "-10V");
/// assert_eq!((said.kind, said.supply.map(|s| s.to_string())), (Some(PotentialKind::DcMinus), Some("-10 V DC".to_string())));
/// assert_eq!(said_by(table(), "0V").kind, Some(PotentialKind::Dc0V));
/// ```
pub fn said_by(rows: &[PotentialRow], name: &str) -> Said {
    let name = name.trim().to_uppercase().replace('\u{2212}', "-").replace(',', ".");
    let kind = |k| Said { kind: Some(k), ..Said::default() };
    if let Some(k) = listed(rows, &name) {
        return kind(k);
    }
    let Some((volts, dc)) = voltage(&name) else { return Said::default() };
    if volts == 0.0 {
        return kind(PotentialKind::Dc0V);
    }
    let supply = Some(Supply::Dc { nominal: Volts(volts) }).filter(|s| dc && s.problem().is_none());
    let side = match (dc, volts < 0.0) {
        (false, _) => PotentialKind::Phase,
        (true, false) => PotentialKind::DcPlus,
        (true, true) => PotentialKind::DcMinus,
    };
    Said { supply, ..kind(side) }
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
        let line = |v: &str| (Some(if v.starts_with('-') { PotentialKind::DcMinus } else { PotentialKind::DcPlus }), Some(v.to_string()));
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
            ("230V", (Some(PotentialKind::Phase), None)),
            ("24VAC", (Some(PotentialKind::Phase), None)),
            ("0V", (Some(PotentialKind::Dc0V), None)),
            ("0V-2", (Some(PotentialKind::Dc0V), None)),
            ("0", (Some(PotentialKind::Dc0V), None)),
            ("l2", (Some(PotentialKind::Phase), None)),
            ("N", (Some(PotentialKind::Neutral), None)),
            ("PE", (Some(PotentialKind::Earth), None)),
            ("PEN", (Some(PotentialKind::Pen), None)),
        ] {
            let said = said_by(table(), name);
            assert_eq!((said.kind, said.supply.map(|s| s.to_string())), want, "{name}");
        }
    }

    #[test]
    fn any_other_name_says_nothing() {
        for name in ["", "24", "24VA", "CTRL", "V24", "+", "-V", "1.2.3V", "L4", "SAFE-24V"] {
            assert_eq!(said_by(table(), name), Said::default(), "{name}");
        }
    }
}
