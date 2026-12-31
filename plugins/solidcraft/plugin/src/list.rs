//! What the rows of the plugin's two lists say, and how the devices are grouped.
//!
//! # Semantics
//! - Each list is a table in a panel of its own ([`Pane`]): all that a part is assigned to, and the rails found. [`Row::cells`] is all that is
//!   shown of a row, so how a list looks is changed there.
//! - The first is the cabinet under a heading of its own, the enclosure, the door, the plate, the rails and the trunking, and then the devices
//!   under theirs. The fitted plates come last of the cabinet, one row each, only when ECAD has them. One table has both, as SolidCraft cuts off a table that has another under it when the panel gets lower. Neither heading
//!   folds. Each says how many of its parts are assigned; the rails and the trunking do not count, as no number of them is the right one.
//! - SolidCraft makes the columns as wide as each other and cuts off what is too long for one. In a panel 350 points wide a column
//!   has 95. So the cabinet's rows are not set in under their heading, a group's signs stand closer, and a fitted plate has a short name here:
//!   every name fits but **Mounting plate**, which with its two signs needs 117.
//! - A cell holds text alone, without icon or colour. So a row shows two signs: the circle says how it is assigned ([`Mark`]), and the
//!   hexagon, a cube seen from its corner, how the next `export` draws its part ([`Drawn`]). SolidCraft's fonts have the circles. It takes
//!   the hexagons from a font of the computer, as Windows has one (Segoe UI Symbol). A row of which nothing is exported has a space as
//!   wide in place of the hexagon.
//! - A device is in the group of the letter code of its tag ([`code`]), and the parts of nothing in this export are the group [`STRAYS`].
//! - What is assigned as rails and as trunking is any number of components each ([`Row::Runs`]). Their rows say how many.
//! - A row that stands for several, a group's and that of the rails or the trunking, has the location they all have, or says that it differs
//!   ([`Spread`]).
//! - The rails found have neither sign: nothing is assigned to one. With none, one row says so.
//! - A group's row has another id when it is open than when it is closed. SolidCraft may tell of no second click on a row that is picked
//!   already, and a click told late opens or closes what it said when it was clicked.
//! - SolidCraft keeps the row clicked blue in each table by its id, and has no way for a plugin to clear it. So when the pick goes from one
//!   list to another, the rows of the one it left get other ids ([`Lists::id`]) and none of them is blue. [`own_id`] reads either.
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
const CABINET_ROW: &str = "cabinet:";
const TOTAL_ROW: &str = "all:";
const NO_RAILS_ROW: &str = "none:";
/// What the ids end with in a list whose rows are to be other ones than those clicked in it.
const RENAMED: char = '~';

/// One of the two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Pane {
    Devices,
    Rails,
}

impl Pane {
    pub const ALL: [Pane; 2] = [Pane::Devices, Pane::Rails];

    /// The id of its panel.
    pub fn panel(self) -> &'static str {
        match self {
            Pane::Rails => panels::RAILS,
            Pane::Devices => panels::DEVICES,
        }
    }

    pub(crate) fn of_panel(id: &str) -> Option<Pane> {
        Pane::ALL.into_iter().find(|p| p.panel() == id)
    }
}

/// What the two lists hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lists {
    /// The cabinet and the devices.
    pub devices: Vec<Row>,
    pub rails: Vec<Row>,
    /// The lists whose rows have the other of their two ids.
    pub renamed: BTreeSet<Pane>,
}

impl Lists {
    pub fn of(&self, pane: Pane) -> &[Row] {
        match pane {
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

    /// With `devices` alone and no rails.
    pub(crate) fn of_devices(devices: Vec<Row>) -> Lists {
        Lists { devices, ..Lists::default() }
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

/// In the column Location of **Devices**, for a row that is located nowhere itself.
pub const NO_LOCATION: &str = "- - -";

/// Between the signs and the name of a group: narrower than a space, for the longest name to fit.
pub const THIN: char = '\u{2009}';

/// Where all that one row stands for is located.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spread {
    /// There is nothing, or it has no location.
    Nowhere,
    /// All of it on this face.
    On(Side),
    /// Not all on one face.
    Various,
}

impl Spread {
    /// That of what is on `sides`.
    pub fn of(sides: impl IntoIterator<Item = Side>) -> Spread {
        let mut sides = sides.into_iter();
        let Some(first) = sides.next() else { return Spread::Nowhere };
        if sides.all(|s| s == first) { Spread::On(first) } else { Spread::Various }
    }

    fn cell(self) -> &'static str {
        match self {
            Spread::Nowhere => NO_LOCATION,
            Spread::On(side) => location::name(side),
            Spread::Various => "various",
        }
    }
}

/// One row of a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// How many of the cabinet's own parts are assigned: the heading of the cabinet.
    Cabinet { mark: Mark, done: usize, all: usize },
    /// How many of the devices are assigned: the heading of the devices.
    Total { mark: Mark, done: usize, all: usize },
    /// The heading of a group, whose rows follow it when it is open, and where its devices are located.
    Group { name: String, is_open: bool, mark: Mark, done: usize, all: usize, located: Spread },
    /// A device, by its id in ECAD, and where it is located.
    Item { id: String, mark: Mark, drawn: Option<Drawn>, name: String, part_number: String, side: Side },
    /// The enclosure, the door or the mounting plate, by its role's word, or a fitted plate, by its id in ECAD; the names of the components that
    /// are it; and where it is located, for a fitted plate.
    Part { id: String, mark: Mark, drawn: Option<Drawn>, name: String, parts: Vec<String>, side: Option<Side> },
    /// The components assigned as rails or as trunking, by the role's word: how many, how many rails or pieces are in them, and where they
    /// are located.
    Runs { id: &'static str, name: &'static str, parts: usize, pieces: usize, located: Spread },
    /// A rail, by its id in the drawing file.
    Rail { id: String, name: String, size: String, side: Side },
    /// Instead of the rails, when there are none.
    NoRails,
    /// A part of nothing in this export.
    Stray { component: i64, name: String },
    /// A panel waiting in the exchange folder.
    Waiting { file: String, panel: String, project: String, devices: usize },
}

impl Row {
    /// What the entries know the row by.
    pub fn id(&self) -> String {
        match self {
            Row::Cabinet { .. } => CABINET_ROW.into(),
            Row::Total { .. } => TOTAL_ROW.into(),
            Row::Group { name, is_open, .. } => format!("{}{name}", if *is_open { CLOSE_ROW } else { OPEN_ROW }),
            Row::Rail { id, .. } => format!("{RAIL_ROW}{id}"),
            Row::NoRails => NO_RAILS_ROW.into(),
            Row::Item { id, .. } | Row::Part { id, .. } => id.clone(),
            Row::Runs { id, .. } => (*id).into(),
            Row::Stray { component, .. } => format!("{PART_ROW}{component}"),
            Row::Waiting { file, .. } => format!("{PANEL_ROW}{file}"),
        }
    }

    /// How deep it stands under a group. The cabinet's rows are not set in, as that would cut their names off.
    pub fn indent(&self) -> i64 {
        i64::from(matches!(self, Row::Item { .. } | Row::Stray { .. }))
    }

    /// What is shown in each column.
    pub fn cells(&self) -> [String; 3] {
        let of = |done: &usize, all: &usize| format!("{done} of {all}");
        let signs = |mark: &Mark, drawn: &Option<Drawn>| format!("{} {}", mark.sign(), drawn.map_or(NO_HEXAGON.into(), |d| d.sign().to_string()));
        let none = String::new;
        let nowhere = || NO_LOCATION.to_string();
        match self {
            Row::Cabinet { mark, done, all } => [format!("{} Cabinet", mark.sign()), of(done, all), nowhere()],
            Row::Total { mark, done, all } => [format!("{} All devices", mark.sign()), of(done, all), nowhere()],
            Row::Group { name, is_open, mark, done, all, located } => {
                [format!("{}{THIN}{}{THIN}{name}", if *is_open { '\u{25be}' } else { '\u{25b8}' }, mark.sign()), of(done, all), located.cell().into()]
            }
            Row::Item { mark, drawn, name, part_number, side, .. } => {
                [format!("{} {name}", signs(mark, drawn)), part_number.clone(), location::name(*side).into()]
            }
            Row::Part { mark, drawn, name, parts, side, .. } => {
                let assigned = if let [one] = parts.as_slice() { one.clone() } else { some(parts.len()) };
                [format!("{} {name}", signs(mark, drawn)), assigned, side.map_or_else(nowhere, |s| location::name(s).into())]
            }
            Row::Runs { id, name, parts, pieces, located } => {
                let mark = if *parts == 0 { Mark::Empty } else { Mark::Full };
                let held = if *id == Role::Rails.word() { count(*pieces, "rail", "rails") } else { count(*pieces, "piece", "pieces") };
                let how_many = if *parts == 0 { none() } else { format!("{}, {held}", some(*parts)) };
                [format!("{} {name}", signs(&mark, &None)), how_many, located.cell().into()]
            }
            Row::Rail { name, size, side, .. } => [name.clone(), size.clone(), location::name(*side).into()],
            Row::NoRails => ["None assigned".into(), none(), none()],
            Row::Stray { name, .. } => [format!("{} {name}", Mark::Half.sign()), none(), nowhere()],
            Row::Waiting { panel, project, devices, .. } => [panel.clone(), project.clone(), count(*devices, "device", "devices")],
        }
    }
}

/// `2 parts`, or nothing for none.
fn some(parts: usize) -> String {
    if parts == 0 { String::new() } else { count(parts, "part", "parts") }
}

/// What a click on the row `id` asks for when the row is not something to pick.
pub(crate) enum Click<'a> {
    /// The row that says there are no rails: it stands for nothing.
    Empty,
    /// The heading of the cabinet or of the devices, which does not fold.
    Heading,
    Open(&'a str),
    Close(&'a str),
}

/// The click on `id`, or `None` for a row that is picked.
pub(crate) fn click(id: &str) -> Option<Click<'_>> {
    if id == NO_RAILS_ROW {
        return Some(Click::Empty);
    }
    if [CABINET_ROW, TOTAL_ROW].contains(&id) {
        return Some(Click::Heading);
    }
    id.strip_prefix(OPEN_ROW).map(Click::Open).or_else(|| id.strip_prefix(CLOSE_ROW).map(Click::Close))
}

/// The group of a device tagged `tag`: `-K` of `-K1`, `=A+B-K1` and `-X10-K1`. A number before the letters does not count.
pub fn code(tag: &str) -> String {
    let last = tag.rsplit_once('-').map_or("", |(_, last)| last);
    let letters: String = last.trim_start_matches(|c: char| c.is_ascii_digit()).chars().take_while(|c| c.is_alphabetic()).collect();
    if letters.is_empty() { NO_CODE.into() } else { format!("-{}", letters.to_uppercase()) }
}
