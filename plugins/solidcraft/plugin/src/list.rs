//! What the rows of the plugin's list say, and how they are grouped.
//!
//! # Semantics
//! - The list is a table of two columns, and [`Row::cells`] is all that is shown of a row, so how the list looks is changed there. The
//!   first row is how many are assigned in all, whatever was done last. That is a line of its own under the list (`links`).
//! - SolidCraft makes both columns as wide as each other and cuts off what is too long for one. In its narrowest panel a tag of seven
//!   characters fits. The mounting plate is called by a shorter word in the first column.
//! - A cell holds text alone, without icon or colour. So a row shows two signs: the circle says how it is assigned ([`Mark`]), and the
//!   hexagon, a cube seen from its corner, how the next `export` draws its part ([`Drawn`]). SolidCraft's fonts have the circles. It takes
//!   the hexagons from a font of the computer, as Windows has one (Segoe UI Symbol). A row of which nothing is exported has a space as
//!   wide in place of the hexagon.
//! - A device is in the group of the letter code of its tag ([`code`]). The mounting plate, the door and the enclosure are the group
//!   [`CABINET`], and parts of nothing in this export the group [`STRAYS`].
//! - Under the cabinet's own parts are the rows of what is assigned as rails and as trunking, any number of components each ([`Row::Runs`]).
//!   They say how many and are not counted as assigned, as no number of them is the right one.
//! - A device's second cell starts with where it is located, and a rail that is not inside has it behind its name.
//! - The rails are the group [`RAILS`]. They are no devices: their rows have neither sign, and the number in the heading is how many there
//!   are.
//! - A group's row has another id when it is open than when it is closed. SolidCraft may tell of no second click on a row that is picked
//!   already, and a click told late opens or closes what it said when it was clicked.
//! - A short list is filled up with empty rows ([`filled`]). SolidCraft gives a table the height that is left over what follows it, but
//!   no more than its rows need, so only a list longer than the panel holds the last message at the foot. Each has an id of its own, as
//!   SolidCraft marks every row with the id clicked.
//!
//! Excludes: which part is which device (`links`) and what a click does (`go`).

use crate::entries::count;
use crate::facing::Side;
use crate::location;
use crate::role::Role;

/// The groups that are no letter code.
pub const CABINET: &str = "Cabinet";
pub const STRAYS: &str = "Not in export";
pub const RAILS: &str = "Rails";
const NO_CODE: &str = "Other";
/// What the ids of the rows start with that are no device's.
pub(crate) const PART_ROW: &str = "component:";
pub(crate) const PANEL_ROW: &str = "panel:";
pub(crate) const RAIL_ROW: &str = "rail:";
const OPEN_ROW: &str = "open:";
const CLOSE_ROW: &str = "close:";
const TOTAL_ROW: &str = "all:";
const EMPTY_ROW: &str = "empty:";
/// How many rows are shown at the least: more than the highest panel SolidCraft opens has room for.
const FILLED: usize = 60;
/// What the mounting plate is called where its name has no room.
const PLATE: &str = "Plate";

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
            Drawn::Detailed => '\u{2b22}',
            Drawn::Outline => '\u{2b21}',
        }
    }
}

/// About as wide as a hexagon.
pub const NO_HEXAGON: &str = "\u{2002}\u{2005}";

/// One row of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// How many of all are assigned.
    Total { mark: Mark, done: usize, all: usize },
    /// The heading of a group, whose rows follow it when it is open.
    Group { name: String, is_open: bool, mark: Mark, done: usize, all: usize },
    /// A device or a part of the cabinet, by its id in ECAD or its role's word, and where a device is located.
    Item { id: String, mark: Mark, drawn: Option<Drawn>, name: String, location: Option<Side>, part_number: String },
    /// The components assigned as rails or as trunking, by the role's word: how many, and how many rails or pieces are in them.
    Runs { id: &'static str, name: &'static str, parts: usize, pieces: usize },
    /// The heading of the rails, whose rows follow it when it is open.
    Rails { is_open: bool, all: usize },
    /// A rail, by its id in the drawing file.
    Rail { id: String, name: String, side: Side, size: String },
    /// A part of nothing in this export.
    Stray { component: i64, name: String },
    /// A panel waiting in the exchange folder.
    Waiting { file: String, panel: String, project: String, devices: usize },
    /// Nothing, by its place in the list.
    Empty(usize),
}

impl Row {
    /// The id SolidCraft gives back when the row is clicked.
    pub fn id(&self) -> String {
        match self {
            Row::Total { .. } => TOTAL_ROW.into(),
            Row::Group { name, is_open, .. } => heading_id(name, *is_open),
            Row::Rails { is_open, .. } => heading_id(RAILS, *is_open),
            Row::Rail { id, .. } => format!("{RAIL_ROW}{id}"),
            Row::Item { id, .. } => id.clone(),
            Row::Runs { id, .. } => (*id).into(),
            Row::Stray { component, .. } => format!("{PART_ROW}{component}"),
            Row::Waiting { file, .. } => format!("{PANEL_ROW}{file}"),
            Row::Empty(at) => format!("{EMPTY_ROW}{at}"),
        }
    }

    /// How deep it stands under a heading.
    pub fn indent(&self) -> i64 {
        i64::from(matches!(self, Row::Item { .. } | Row::Runs { .. } | Row::Rail { .. } | Row::Stray { .. }))
    }

    /// What is shown in each column.
    pub fn cells(&self) -> [String; 2] {
        let of = |done: &usize, all: &usize| format!("{done} of {all}");
        match self {
            Row::Total { mark, done, all } => [format!("{} All devices", mark.sign()), of(done, all)],
            Row::Group { name, is_open, mark, done, all } => [format!("{} {} {name}", arrow(*is_open), mark.sign()), of(done, all)],
            Row::Runs { id, name, parts, pieces } => {
                let mark = if *parts == 0 { Mark::Empty } else { Mark::Full };
                let held = if *id == Role::Rails.word() { count(*pieces, "rail", "rails") } else { count(*pieces, "piece", "pieces") };
                let how_many = if *parts == 0 { String::new() } else { format!("{}, {held}", count(*parts, "part", "parts")) };
                [format!("{} {NO_HEXAGON} {name}", mark.sign()), how_many]
            }
            Row::Rails { is_open, all } => [format!("{} {RAILS}", arrow(*is_open)), all.to_string()],
            Row::Rail { name, side: Side::Plate, size, .. } => [name.clone(), size.clone()],
            Row::Rail { name, side, size, .. } => [format!("{name}, {}", location::word(*side)), size.clone()],
            Row::Item { id, mark, drawn, name, location, part_number } => {
                let sign = drawn.map_or(NO_HEXAGON.to_string(), |d| d.sign().to_string());
                let is_plate = id == Role::Plate.word();
                let (short, more) = if is_plate { (PLATE, name) } else { (name.as_str(), part_number) };
                // The location first, as a narrow panel cuts off the end.
                let said = [location.map(location::name).unwrap_or_default(), more].into_iter().filter(|s| !s.is_empty());
                [format!("{} {sign} {short}", mark.sign()), said.collect::<Vec<_>>().join(", ")]
            }
            Row::Stray { name, .. } => [format!("{} {name}", Mark::Half.sign()), String::new()],
            Row::Waiting { panel, project, devices, .. } => [panel.clone(), format!("{project}, {}", count(*devices, "device", "devices"))],
            Row::Empty(_) => Default::default(),
        }
    }
}

/// The id of a heading.
fn heading_id(name: &str, is_open: bool) -> String {
    format!("{}{name}", if is_open { CLOSE_ROW } else { OPEN_ROW })
}

/// The sign before a heading.
fn arrow(is_open: bool) -> char {
    if is_open { '\u{25be}' } else { '\u{25b8}' }
}

/// `rows` with empty ones after them up to [`FILLED`].
pub(crate) fn filled(mut rows: Vec<Row>) -> Vec<Row> {
    rows.extend((rows.len()..FILLED).map(Row::Empty));
    rows
}

/// What a click on the row `id` asks for when the row is not something to pick.
pub(crate) enum Click<'a> {
    /// An empty row, which stands for nothing.
    Empty,
    /// The first row, which is no device.
    Total,
    Open(&'a str),
    Close(&'a str),
}

/// The click on `id`, or `None` for a row that is picked.
pub(crate) fn click(id: &str) -> Option<Click<'_>> {
    if id.starts_with(EMPTY_ROW) {
        return Some(Click::Empty);
    }
    if id == TOTAL_ROW {
        return Some(Click::Total);
    }
    id.strip_prefix(OPEN_ROW).map(Click::Open).or_else(|| id.strip_prefix(CLOSE_ROW).map(Click::Close))
}

/// The group of a device tagged `tag`: `-K` of `-K1`, `=A+B-K1` and `-X10-K1`. A number before the letters does not count.
pub fn code(tag: &str) -> String {
    let last = tag.rsplit_once('-').map_or("", |(_, last)| last);
    let letters: String = last.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take_while(|c| c.is_alphabetic()).collect();
    if letters.is_empty() { NO_CODE.into() } else { format!("-{}", letters.to_uppercase()) }
}
