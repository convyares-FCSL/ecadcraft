//! One row of the Properties palette, and where it is shown.

use crate::checks::Sentence;

/// One Properties row: a label and a value box.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// The property key it edits (`number`, `title`, `description`…).
    pub key: String,
    pub label: String,
    /// The value shown.
    pub value: String,
    pub editable: bool,
    /// The value comes from elsewhere (a page's Function or Location from the project, a sub-part's Location from its
    /// device, an override's from its device): shown faint.
    pub inherited: bool,
    /// Several selected objects differ: `*varies*`.
    pub varies: bool,
    /// Suggestions (a combo): Status, Sheet; a function's or location's tags from the list.
    pub choices: Vec<String>,
    /// A function's or location's entries, in tree order: what `choices` are the full designations of.
    pub entries: Vec<crate::locations::designations::Entry>,
    /// An unset function or location's proposal from the selected
    /// symbol's context: the tag, and where it comes from (`From the box on 105`). Shown as a
    /// **Use +CP1** link that sets it.
    pub proposal: Option<(String, String)>,
    /// A tag row's state: what its tag is, `None` without a tag or on other rows. Not a
    /// setprop key: the tag is one value, set through the `tag` key.
    pub tag_state: Option<ecad_model::naming::tag::TagState>,
    /// What the row is: a plain value, or the visibility of one kind of text.
    pub kind: RowKind,
    /// Where the Device tab shows it.
    pub place: DevicePlace,
    /// How a value or choice of this row reads in the language shown, by the English string the row stores for it
    /// (`3 wires · 4 connection points · page 2`). A string with no entry is a plain value or a catalog word.
    pub says: Vec<(String, crate::checks::Sentence)>,
    /// What is said under the row, of its value.
    pub below: Option<Sentence>,
    /// A wire's own value, which wins over its potential's: cleared, it has the potential's again.
    pub by_hand: bool,
}

/// Where the Device tab shows a row of a device. Every row of another object, and every device
/// row not placed here, is a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DevicePlace {
    /// Tag, description, location (with its overrides) and function.
    Identity,
    /// The device it is a part of, and its name there.
    PartOf,
    /// Manufacturer and part number.
    Parts,
    /// What it is rated for and what it takes: its rating's fields, the current it draws, its inrush, its diversity group.
    Rating,
    /// What it is on the panel: size, shape, terminals, mounting, door cut-out, a terminal strip's pitch, and its heat.
    Panel,
    /// Beside where it is drawn: the contacts the device offers, and the selected symbol's type.
    Drawn,
    /// Read rows the tab shows from its own copy of the device (this symbol, where it is, its coil
    /// or contacts).
    Shown,
    /// The user fields that have a name, of a device as of any other object.
    User,
    /// Notes and attributes.
    #[default]
    Notes,
}

/// What a Properties row is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Value,
    /// The visibility of one kind of text (the Texts group) at one level, shown on the 2D Layout tab.
    Text(ecad_model::look::ShownText, TextLevel),
}

/// Where a Texts row's visibility is stored: for the whole device, one symbol of it, or a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextLevel {
    Device,
    Symbol,
    Page,
}

impl Row {
    /// A read-only row.
    pub fn ro(key: &str, label: &str, value: String) -> Row {
        Row {
            key: key.into(),
            label: label.into(),
            value,
            editable: false,
            inherited: false,
            varies: false,
            choices: Vec::new(),
            entries: Vec::new(),
            proposal: None,
            tag_state: None,
            kind: RowKind::Value,
            place: DevicePlace::Notes,
            says: Vec::new(),
            below: None,
            by_hand: false,
        }
    }
    /// The sentence that `shown` (this row's value or one of its choices, in English) reads as, if it is one.
    pub fn said(&self, shown: &str) -> Option<&crate::checks::Sentence> {
        self.says.iter().find(|(english, _)| english == shown).map(|(_, s)| s)
    }
    /// A value or choice of this row is `sentence`: the English string stays what is stored and typed; the sentence
    /// is how it reads in the language shown.
    #[must_use]
    pub fn saying(mut self, sentence: crate::checks::Sentence) -> Row {
        self.says.push((sentence.english(), sentence));
        self
    }
    /// An editable row.
    pub fn rw(key: &str, label: &str, value: String) -> Row {
        Row { editable: true, ..Row::ro(key, label, value) }
    }
}
