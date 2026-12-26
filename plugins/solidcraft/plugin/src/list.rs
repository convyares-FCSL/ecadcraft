//! What the rows of the plugin's three lists say, and how the devices are grouped.
//!
//! # Semantics
//! - Each list is a table in a panel of its own ([`Pane`]): the cabinet's own parts with the two rows **Rails** and **Trunking**, the rails
//!   found, and the devices. [`Row::cells`] is all that is shown of a row, so how a list looks is changed there.
//! - The first row of the devices is how many of them are assigned, whatever was done last. That is a line of its own under them (`links`).
//! - SolidCraft makes the columns as wide as each other and cuts off what is too long for one. In a panel 360 points wide, a third holds a
//!   tag of seven characters with its two signs, under its group. The mounting plate is called by a shorter word.
//! - A cell holds text alone, without icon or colour. So a row shows two signs: the circle says how it is assigned ([`Mark`]), and the
//!   hexagon, a cube seen from its corner, how the next `export` draws its part ([`Drawn`]). SolidCraft's fonts have the circles. It takes
//!   the hexagons from a font of the computer, as Windows has one (Segoe UI Symbol). A row of which nothing is exported has a space as
//!   wide in place of the hexagon.
//! - A device is in the group of the letter code of its tag ([`code`]), and the parts of nothing in this export are the group [`STRAYS`].
//! - What is assigned as rails and as trunking is any number of components each ([`Row::Runs`]). Their rows say how many, as no number of
//!   them is the right one.
//! - The rails found have neither sign: nothing is assigned to one. With none, one row says so.
//! - A group's row has another id when it is open than when it is closed. SolidCraft may tell of no second click on a row that is picked
//!   already, and a click told late opens or closes what it said when it was clicked.
//! - SolidCraft keeps the row clicked blue in each table by its id, and has no way for a plugin to clear it. So when the pick goes from one
//!   list to another, the rows of the one it left get other ids ([`Lists::id`]) and none of them is blue. [`own_id`] reads either.
//! - The devices are filled up with empty rows ([`filled`]). SolidCraft gives a table the height that is left over what follows it, but
//!   no more than its rows need, so only a list longer than the panel holds the last message at the foot. Each has an id of its own, as
//!   SolidCraft marks every row with the id clicked.
//!
//! Excludes: which part is which device (`links`) and what a click does (`go`).

use std::collections::BTreeSet;

use crate::entries::count;
use crate::facing::Side;
use crate::role::Role;
use crate::{location, panels};

/// The group of the parts of nothing here.
pub const STRAYS: &str = "Not in export";
/// The group of the devices with no letter code.
const NO_CODE: &str = "Other";
/// What the ids of the rows start with that are no device's.
pub(crate) const PART_ROW: &str = "component:";
pub(crate) const PANEL_ROW: &str = "panel:";
pub(crate) const RAIL_ROW: &str = "rail:";
const OPEN_ROW: &str = "open:";
const CLOSE_ROW: &str = "close:";
const TOTAL_ROW: &str = "all:";
const EMPTY_ROW: &str = "empty:";
const NO_RAILS_ROW: &str = "none:";
/// What the ids end with in a list whose rows are to be other ones than those clicked in it.
const RENAMED: char = '~';
/// How many rows the devices have at the least: more than the highest panel SolidCraft opens has room for.
const FILLED: usize = 60;
/// What the mounting plate is called where its name has no room.
pub(crate) const PLATE: &str = "Plate";

/// One of the three lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pane {
    Cabinet,
    Rails,
    Devices,
}

impl Pane {
    /// From the top of the column down.
    pub const ALL: [Pane; 3] = [Pane::Cabinet, Pane::Rails, Pane::Devices];

    /// The id of its panel.
    pub fn panel(self) -> &'static str {
        match self {
            Pane::Cabinet => panels::CABINET,
            Pane::Rails => panels::RAILS,
            Pane::Devices => panels::DEVICES,
        }
    }

    pub(crate) fn of_panel(id: &str) -> Option<Pane> {
        Pane::ALL.into_iter().find(|p| p.panel() == id)
    }
}

/// What the three lists hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lists {
    pub cabinet: Vec<Row>,
    pub rails: Vec<Row>,
    pub devices: Vec<Row>,
    /// The lists whose rows have the other of their two ids.
    pub renamed: BTreeSet<Pane>,
}

impl Lists {
    pub fn of(&self, pane: Pane) -> &[Row] {
        match pane {
            Pane::Cabinet => &self.cabinet,
            Pane::Rails => &self.rails,
            Pane::Devices => &self.devices,
        }
    }

    /// The id SolidCraft is told for `row` of `pane`, and gives back when it is clicked.
    pub fn id(&self, pane: Pane, row: &Row) -> String {
        let mut id = row.id();
        if self.renamed.contains(&pane) {
            id.push(RENAMED);
        }
        id
    }

    /// With `devices` alone and the other two empty.
    pub(crate) fn of_devices(devices: Vec<Row>) -> Lists {
        Lists { devices: filled(devices), ..Lists::default() }
    }
}

/// [`Row::id`] of the row clicked, of which SolidCraft gave `id`.
pub(crate) fn own_id(id: &str) -> &str {
    id.strip_suffix(RENAMED).unwrap_or(id)
}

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

/// One row of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// How many of the devices are assigned.
    Total { mark: Mark, done: usize, all: usize },
    /// The heading of a group, whose rows follow it when it is open.
    Group { name: String, is_open: bool, mark: Mark, done: usize, all: usize },
    /// A device, by its id in ECAD, and where it is located.
    Item { id: String, mark: Mark, drawn: Option<Drawn>, name: String, part_number: String, side: Side },
    /// The mounting plate, the door or the enclosure, by its role's word, and the names of the components that are it.
    Part { id: &'static str, mark: Mark, drawn: Option<Drawn>, name: &'static str, parts: Vec<String> },
    /// The components assigned as rails or as trunking, by the role's word: how many, and how many rails or pieces are in them.
    Runs { id: &'static str, name: &'static str, parts: usize, pieces: usize },
    /// A rail, by its id in the drawing file.
    Rail { id: String, name: String, size: String, side: Side },
    /// Instead of the rails, when there are none.
    NoRails,
    /// A part of nothing in this export.
    Stray { component: i64, name: String },
    /// A panel waiting in the exchange folder.
    Waiting { file: String, panel: String, project: String, devices: usize },
    /// Nothing, by its place in the list.
    Empty(usize),
}

impl Row {
    /// What the entries know the row by.
    pub fn id(&self) -> String {
        match self {
            Row::Total { .. } => TOTAL_ROW.into(),
            Row::Group { name, is_open, .. } => format!("{}{name}", if *is_open { CLOSE_ROW } else { OPEN_ROW }),
            Row::Rail { id, .. } => format!("{RAIL_ROW}{id}"),
            Row::NoRails => NO_RAILS_ROW.into(),
            Row::Item { id, .. } => id.clone(),
            Row::Part { id, .. } | Row::Runs { id, .. } => (*id).into(),
            Row::Stray { component, .. } => format!("{PART_ROW}{component}"),
            Row::Waiting { file, .. } => format!("{PANEL_ROW}{file}"),
            Row::Empty(at) => format!("{EMPTY_ROW}{at}"),
        }
    }

    /// How deep it stands under a heading.
    pub fn indent(&self) -> i64 {
        i64::from(matches!(self, Row::Item { .. } | Row::Stray { .. }))
    }

    /// What is shown in each column. The list of the cabinet has two, so the third is empty there.
    pub fn cells(&self) -> [String; 3] {
        let of = |done: &usize, all: &usize| format!("{done} of {all}");
        let signs = |mark: &Mark, drawn: &Option<Drawn>| format!("{} {}", mark.sign(), drawn.map_or(NO_HEXAGON.into(), |d| d.sign().to_string()));
        let none = String::new;
        match self {
            Row::Total { mark, done, all } => [format!("{} All devices", mark.sign()), of(done, all), none()],
            Row::Group { name, is_open, mark, done, all } => {
                [format!("{} {} {name}", if *is_open { '\u{25be}' } else { '\u{25b8}' }, mark.sign()), of(done, all), none()]
            }
            Row::Item { mark, drawn, name, part_number, side, .. } => {
                [format!("{} {name}", signs(mark, drawn)), part_number.clone(), location::name(*side).into()]
            }
            Row::Part { mark, drawn, name, parts, .. } => {
                let assigned = if let [one] = parts.as_slice() { one.clone() } else { some(parts.len()) };
                [format!("{} {name}", signs(mark, drawn)), assigned, none()]
            }
            Row::Runs { id, name, parts, pieces } => {
                let mark = if *parts == 0 { Mark::Empty } else { Mark::Full };
                let held = if *id == Role::Rails.word() { count(*pieces, "rail", "rails") } else { count(*pieces, "piece", "pieces") };
                let how_many = if *parts == 0 { none() } else { format!("{}, {held}", some(*parts)) };
                [format!("{} {name}", signs(&mark, &None)), how_many, none()]
            }
            Row::Rail { name, size, side, .. } => [name.clone(), size.clone(), location::name(*side).into()],
            Row::NoRails => ["None assigned".into(), none(), none()],
            Row::Stray { name, .. } => [format!("{} {name}", Mark::Half.sign()), none(), none()],
            Row::Waiting { panel, project, devices, .. } => [panel.clone(), project.clone(), count(*devices, "device", "devices")],
            Row::Empty(_) => Default::default(),
        }
    }
}

/// `2 parts`, or nothing for none.
fn some(parts: usize) -> String {
    if parts == 0 { String::new() } else { count(parts, "part", "parts") }
}

/// `rows` with empty ones after them up to [`FILLED`].
pub(crate) fn filled(mut rows: Vec<Row>) -> Vec<Row> {
    rows.extend((rows.len()..FILLED).map(Row::Empty));
    rows
}

/// What a click on the row `id` asks for when the row is not something to pick.
pub(crate) enum Click<'a> {
    /// An empty row, or the one that says there are no rails: it stands for nothing.
    Empty,
    /// The first row, which is no device.
    Total,
    Open(&'a str),
    Close(&'a str),
}

/// The click on `id`, or `None` for a row that is picked.
pub(crate) fn click(id: &str) -> Option<Click<'_>> {
    if id.starts_with(EMPTY_ROW) || id == NO_RAILS_ROW {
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
