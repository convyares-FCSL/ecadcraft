//! What the rows of the plugin's list say, and how they are grouped.
//!
//! # Semantics
//! - The list is one column of text. How many are assigned, or what to do now, is the status line under it and no row. [`Row::text`]
//!   is all that is shown of a row, so how the list looks is changed there.
//! - A row shows two signs: the circle says how it is assigned ([`Mark`]), and the square how the next `send` draws its part ([`Drawn`]). Both
//!   are of the same family, which SolidCraft's fonts have. A row of which nothing is sent has a space as wide in place of the square.
//! - A device is in the group of the letter code of its tag ([`code`]). The mounting plate, the door and the enclosure are the group
//!   [`CABINET`], and parts of nothing in this export the group [`STRAYS`].
//! - A group's row has another id when it is open than when it is closed. SolidCraft may tell of no second click on a row that is picked
//!   already, and a click told late opens or closes what it said when it was clicked.
//!
//! Excludes: which part is which device (`links`) and what a click does (`go`).

use crate::entries::count;

/// The groups that are no letter code.
pub const CABINET: &str = "Cabinet";
pub const STRAYS: &str = "Not in the export";
const NO_CODE: &str = "Other";
/// What the ids of the rows start with that are no device's.
pub(crate) const PART_ROW: &str = "component:";
pub(crate) const PANEL_ROW: &str = "panel:";
const OPEN_ROW: &str = "open:";
const CLOSE_ROW: &str = "close:";

/// How it stands with one row, or with all in a group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Nothing is assigned.
    Empty,
    /// It is assigned and something is wrong with it, or some of the group are not assigned.
    Half,
    Full,
}

impl Mark {
    /// The mark of a group of which each has one of `marks`.
    pub fn of_all(marks: &[Mark]) -> Mark {
        let all = |m: Mark| marks.iter().all(|x| *x == m);
        if all(Mark::Full) {
            Mark::Full
        } else if all(Mark::Empty) {
            Mark::Empty
        } else {
            Mark::Half
        }
    }

    fn sign(self) -> char {
        match self {
            Mark::Empty => '\u{25cb}',
            Mark::Half => '\u{25d0}',
            Mark::Full => '\u{25cf}',
        }
    }
}

/// How a part is drawn for ECAD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drawn {
    /// With every line seen from the front.
    Detailed,
    Outline,
}

impl Drawn {
    /// The word for it in a part's properties, in a parameter and in a reply.
    pub fn word(self) -> &'static str {
        match self {
            Drawn::Detailed => "detailed",
            Drawn::Outline => "outline",
        }
    }

    pub fn of_word(word: &str) -> Option<Drawn> {
        [Drawn::Detailed, Drawn::Outline].into_iter().find(|d| d.word() == word)
    }

    pub fn other(self) -> Drawn {
        match self {
            Drawn::Detailed => Drawn::Outline,
            Drawn::Outline => Drawn::Detailed,
        }
    }

    fn sign(self) -> char {
        match self {
            Drawn::Detailed => '\u{25a0}',
            Drawn::Outline => '\u{25a1}',
        }
    }
}

/// About as wide as a square.
const NO_SQUARE: char = '\u{2002}';

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// The heading of a group, whose rows follow it when it is open.
    Group { name: String, is_open: bool, mark: Mark, done: usize, all: usize },
    /// A device or a part of the cabinet, by its id in ECAD or its role's word.
    Item { id: String, mark: Mark, drawn: Option<Drawn>, name: String, part_number: String },
    /// A part of nothing in this export.
    Stray { component: i64, name: String },
    /// A panel waiting in the exchange folder.
    Waiting { file: String, panel: String, project: String, devices: usize },
}

impl Row {
    /// The id SolidCraft gives back when the row is clicked.
    pub fn id(&self) -> String {
        match self {
            Row::Group { name, is_open, .. } => format!("{}{name}", if *is_open { CLOSE_ROW } else { OPEN_ROW }),
            Row::Item { id, .. } => id.clone(),
            Row::Stray { component, .. } => format!("{PART_ROW}{component}"),
            Row::Waiting { file, .. } => format!("{PANEL_ROW}{file}"),
        }
    }

    /// How deep it stands under a heading.
    pub fn indent(&self) -> i64 {
        i64::from(matches!(self, Row::Item { .. } | Row::Stray { .. }))
    }

    /// What is shown.
    pub fn text(&self) -> String {
        match self {
            Row::Group { name, is_open, mark, done, all } => {
                format!("{} {} {name}  {done} of {all}", if *is_open { '\u{25be}' } else { '\u{25b8}' }, mark.sign())
            }
            Row::Item { mark, drawn, name, part_number, .. } => {
                format!("{} {} {name}  {part_number}", mark.sign(), drawn.map_or(NO_SQUARE, Drawn::sign)).trim_end().to_string()
            }
            Row::Stray { name, .. } => format!("{} {name}", Mark::Half.sign()),
            Row::Waiting { panel, project, devices, .. } => format!("{panel}  {project}  {}", count(*devices, "device", "devices")),
        }
    }
}

/// What a click on the row `id` asks for when the row is not something to pick.
pub(crate) enum Click<'a> {
    Open(&'a str),
    Close(&'a str),
}

/// The click on `id`, or `None` for a row that is picked.
pub(crate) fn click(id: &str) -> Option<Click<'_>> {
    id.strip_prefix(OPEN_ROW).map(Click::Open).or_else(|| id.strip_prefix(CLOSE_ROW).map(Click::Close))
}

/// The group of a device tagged `tag`: `-K` of `-K1`, `=A+B-K1` and `-X10-K1`. A number before the letters does not count.
pub fn code(tag: &str) -> String {
    let last = tag.rsplit_once('-').map_or("", |(_, last)| last);
    let letters: String = last.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take_while(|c| c.is_alphabetic()).collect();
    if letters.is_empty() { NO_CODE.into() } else { format!("-{}", letters.to_uppercase()) }
}
