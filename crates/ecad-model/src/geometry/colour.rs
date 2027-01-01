//! Wire colours: the one primitive wires, cable cores, wire types and cable
//! types share.
//!
//! A [`ConductorColour`] is an IEC 60757 base colour. The variant is the identity; its forms (name,
//! 2-letter code, 3-letter code, display hex) and the colours it is drawn in are data, in `library/base/conductor_colours.csv`
//! ([`COLOURS`]), read once. A project stores the 2-letter code; reading accepts any form in any case.
//! What a cell of that table may be is said here ([`ColourRow::set`]), for the reader of libraries too. A two-colour conductor is an ordered list (`[Green, Yellow]`, written `GN/YE`),
//! never a colour of its own.
//!
//! This module excludes indicator (lamp) colours, which are a different enum, and which colour the line of a wire is drawn in.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::csv::WrongCell;
use crate::objects::wire::Colours;
use crate::palette::Color;
use crate::palette::sheet::{DARK, PAPER};

/// The table of colours of the base library.
pub const COLOURS: &str = include_str!("../../../../library/base/conductor_colours.csv");

/// An IEC 60757 base colour of a conductor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, strum::IntoStaticStr, strum::VariantArray)]
#[strum(serialize_all = "snake_case")]
pub enum ConductorColour {
    Black,
    Brown,
    Red,
    Orange,
    Yellow,
    Green,
    Blue,
    Violet,
    Grey,
    White,
    Pink,
    Gold,
    Turquoise,
    Silver,
}

/// A colour for display: red, green and blue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    /// `#RRGGBB`.
    pub fn parse(text: &str) -> Option<Rgb> {
        let h = text.strip_prefix('#').filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let byte = |i: usize| h.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
        Some(Rgb(byte(0)?, byte(2)?, byte(4)?))
    }
}

/// Every form of one colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColourForms {
    /// `Blue`.
    pub name: String,
    /// `BU` (IEC 60757): the stored form.
    pub code2: String,
    /// `BLU`.
    pub code3: String,
    /// The swatch colour.
    pub hex: Rgb,
}

impl ColourForms {
    /// The form `words` chooses.
    pub fn shown(&self, words: ColourWords) -> &str {
        match words {
            ColourWords::Code2 => &self.code2,
            ColourWords::Code3 => &self.code3,
            ColourWords::Name => &self.name,
        }
    }
}

crate::word_enum! {
    /// Which form drawings, labels and reports show (the `wiring.colour_style` setting).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
    pub enum ColourWords {
        #[default]
        Code2,
        Code3,
        Name,
    }
}

impl ConductorColour {
    /// Every colour, in IEC 60757's order.
    pub const ALL: &'static [ConductorColour] = <Self as strum::VariantArray>::VARIANTS;

    /// The colour's key in [`COLOURS`] (`turquoise`).
    pub fn key(self) -> &'static str {
        self.into()
    }

    /// Its forms, from [`COLOURS`].
    pub fn forms(self) -> &'static ColourForms {
        // The discriminant is the colour's place in the table (one table entry per variant, in
        // declaration order), so the index is always in range.
        &table()[self as usize].forms
    }

    /// The form `words` chooses, by the program's table. What a project shows or draws is asked of its own ([`ColourTable`]).
    pub fn shown(self, words: ColourWords) -> &'static str {
        self.forms().shown(words)
    }

    /// The colour any of its forms names, in any case, spaces around ignored.
    ///
    /// # Example
    /// ```
    /// use ecad_model::geometry::colour::ConductorColour;
    /// assert_eq!(ConductorColour::parse("bu"), Some(ConductorColour::Blue));
    /// assert_eq!(ConductorColour::parse(" BLU "), Some(ConductorColour::Blue));
    /// assert_eq!(ConductorColour::parse("blue"), Some(ConductorColour::Blue));
    /// assert_eq!(ConductorColour::parse("GNYE"), None);
    /// ```
    pub fn parse(text: &str) -> Option<ConductorColour> {
        let t = text.trim();
        Self::ALL.iter().copied().find(|c| {
            let f = c.forms();
            [&f.code2, &f.code3, &f.name].iter().any(|w| w.eq_ignore_ascii_case(t))
        })
    }
}

impl fmt::Display for ConductorColour {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.forms().code2)
    }
}

/// Stored as its 2-letter code.
impl Serialize for ConductorColour {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.forms().code2)
    }
}

/// Any form is read; anything else is an error naming it and the stored codes.
impl<'de> Deserialize<'de> for ConductorColour {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        ConductorColour::parse(&text).ok_or_else(|| {
            let codes: Vec<&str> = ConductorColour::ALL.iter().map(|c| c.forms().code2.as_str()).collect();
            serde::de::Error::custom(crate::naming::words::unknown_word_message(&text, "ConductorColour", &codes))
        })
    }
}

impl schemars::JsonSchema for ConductorColour {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ConductorColour".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let codes: Vec<&str> = ConductorColour::ALL.iter().map(|c| c.forms().code2.as_str()).collect();
        schemars::json_schema!({"type": "string", "enum": codes})
    }
}

/// A row of the table of colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ColourRow {
    /// `None` until its key was read.
    pub colour: Option<ConductorColour>,
    pub forms: ColourForms,
    /// What it is drawn in on the paper.
    pub on_paper: Color,
    /// What it is drawn in on the dark sheet.
    pub on_dark: Color,
}

impl Default for ColourRow {
    fn default() -> Self {
        let forms = ColourForms { name: String::new(), code2: "??".into(), code3: "???".into(), hex: Rgb(0x80, 0x80, 0x80) };
        ColourRow { colour: None, forms, on_paper: PAPER.ink, on_dark: DARK.ink }
    }
}

impl ColourRow {
    /// Takes in the cell `text` of column `word`.
    ///
    /// # Errors
    /// It is not what the column has: what that is.
    pub fn set(&mut self, word: &str, text: &str) -> Result<(), WrongCell> {
        let code = |n: usize| text.len() == n && text.bytes().all(|b| b.is_ascii_uppercase());
        let shade = |ink: Color| match text {
            "ink" => Some(ink),
            _ => Rgb::parse(text).map(|Rgb(r, g, b)| Color { r, g, b, a: 255 }),
        };
        const SHADE: &str = "`ink`, or a colour as #RRGGBB";
        match word {
            "key" => {
                let named = ConductorColour::ALL.iter().copied().find(|c| c.key() == text);
                self.colour =
                    Some(named.ok_or("black, brown, red, orange, yellow, green, blue, violet, grey, white, pink, gold, turquoise or silver")?);
            }
            "name" => self.forms.name = text.to_string(),
            "code" if code(2) => self.forms.code2 = text.to_string(),
            "code" => return Err("the two capitals of its code (IEC 60757)".into()),
            "code3" if code(3) => self.forms.code3 = text.to_string(),
            "code3" => return Err("three capitals".into()),
            "swatch" => self.forms.hex = Rgb::parse(text).ok_or("a colour as #RRGGBB")?,
            "on_paper" => self.on_paper = shade(PAPER.ink).ok_or(SHADE)?,
            "on_dark" => self.on_dark = shade(DARK.ink).ok_or(SHADE)?,
            _ => {}
        }
        Ok(())
    }
}

/// A row of its cells. One that is not what it should be leaves the safe value.
fn read<'a>(cells: impl Iterator<Item = (&'a str, &'a str)>) -> ColourRow {
    let mut row = ColourRow::default();
    for (word, cell) in cells {
        let _ = row.set(word, cell);
    }
    row
}

/// The colours as the libraries of a project have them ([`crate::Document::colours`]): what each is called and how it is drawn.
///
/// What is stored, and what a person types, is read by the program's own table ([`ConductorColour::parse`]), whatever a library calls a colour.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColourTable(
    /// `None`: the program's.
    Option<Arc<[ColourRow; 14]>>,
);

impl ColourTable {
    /// Of the rows of a library by their keys; a colour that has none is the program's.
    pub(crate) fn of<'a, K: AsRef<str> + 'a>(rows: impl Iterator<Item = (&'a K, &'a crate::Properties)>) -> ColourTable {
        let mut out = table().clone();
        for (key, cells) in rows {
            let row = read(std::iter::once(("key", key.as_ref())).chain(cells.iter().map(|(w, c)| (w.as_str(), c.as_str()))));
            if let Some(held) = row.colour.and_then(|c| out.get_mut(c as usize)) {
                *held = row;
            }
        }
        ColourTable(Some(Arc::new(out)))
    }

    fn row(&self, c: ConductorColour) -> &ColourRow {
        // The place of a colour in the table is its discriminant, as in `ConductorColour::forms`.
        &self.0.as_deref().unwrap_or_else(|| table())[c as usize]
    }

    /// The forms of `c`.
    pub fn forms(&self, c: ConductorColour) -> &ColourForms {
        &self.row(c).forms
    }

    /// The colour `c` is drawn in on a sheet: its shade for the dark one (`dark`) or for the paper. Black is the ink of either.
    pub fn drawn(&self, c: ConductorColour, dark: bool) -> Color {
        let row = self.row(c);
        if dark { row.on_dark } else { row.on_paper }
    }
}

/// How a project writes the colours of conductors: in which words, and what its libraries call them ([`crate::Document::colour_writer`]).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ColourWriter {
    pub words: ColourWords,
    pub table: ColourTable,
}

impl ColourWriter {
    /// `of` as drawings, labels and reports show it: `GN/YE`, `GRN/YEL`, `Green/Yellow`.
    pub fn write(&self, of: &Colours) -> String {
        of.list().iter().map(|c| self.table.forms(*c).shown(self.words)).collect::<Vec<_>>().join("/")
    }

    /// The colour typed or stored as `value` in the same way; what names no colour as it stands.
    pub fn text(&self, value: &str) -> String {
        let v = value.trim();
        Colours::parse(v).map_or_else(|| v.to_string(), |c| self.write(&c))
    }
}

/// The row of every colour, one per colour in [`ConductorColour::ALL`]'s order, read once.
fn table() -> &'static [ColourRow; 14] {
    static T: OnceLock<[ColourRow; 14]> = OnceLock::new();
    T.get_or_init(|| load(COLOURS))
}

/// Reads the colours from `text`. One whose row is missing or damaged (not reachable in a
/// tested build) takes its key as name, `?` codes and the ink of the sheet, never a crash.
pub fn load(text: &str) -> [ColourRow; 14] {
    let tables = crate::naming::csv::own_table(text);
    let rows: Vec<ColourRow> = tables.iter().map(|cells| read(cells.iter().map(|(w, c)| (w.as_str(), c.as_str())))).collect();
    std::array::from_fn(|i| {
        let colour = ConductorColour::ALL.get(i).copied();
        let mut row = rows.iter().find(|r| colour.is_some() && r.colour == colour).cloned().unwrap_or_default();
        if row.forms.name.is_empty() {
            row.forms.name = colour.map_or("", ConductorColour::key).to_string();
        }
        row
    })
}
