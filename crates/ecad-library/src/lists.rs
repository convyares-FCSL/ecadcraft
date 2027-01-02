//! The lists of a library: the tables at its top, each of rows that a person or the program picks from by a key.
//!
//! # Semantics
//! - One kind of list is one [`Listed`]: its file, the word its rows are kept under, and what a message calls one. [`each_list!`] hands a
//!   list on as the type of its rows, so reading, checking, building and writing out are written once for all of them.
//! - Each row has a key, its own in the list, and may have a place in it and the key of the row below that it stands in for ([`Listing`]).
//! - A row that can't be what it says (a connector family with no pins, a supply of 0 V) is left out whole and named.
//! - The words of a cell are read by the types of `ecad-model`. Conductor colours, potentials and papers are read by the model's
//!   own [`ColourRow`], [`PotentialRow`] and [`PaperRow`], as it reads the same tables itself.
//!
//! Excluded: what a list is for, and whether there is a row for everything the program knows (`ecad-electrical`).

use std::collections::BTreeMap;

use ecad_model::connectivity::potential_names::PotentialRow;
use ecad_model::connectivity::supply::Supply;
use ecad_model::document::papers::PaperRow;
use ecad_model::geometry::colour::ColourRow;
use ecad_model::geometry::units::{Hertz, Volts};
use ecad_model::naming::csv::WrongCell;
use ecad_model::naming::words::{Word, flag};
use ecad_model::objects::bom::PackSizes;
use ecad_model::objects::styles::cable::{CableVoltage, CoreColours, CoreScheme, MAX_WORDS, Shield, Supplied};
use ecad_model::objects::styles::wire::{AmpsAre, ConductorClass, Insulation, Material};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::{ChannelRole, Language};

use crate::contents::{Cells, Contents, Link, Placed, TerminalType, Written};
use crate::records::{key, link, one_of, words};
use crate::rules::clip;
use crate::table::{Is, Record, Value, Wrong};

/// A kind of list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Listed {
    TerminalTypes,
    ConnectorFamilies,
    Supplies,
    Potentials,
    ConductorColours,
    CoreSchemes,
    WireSizes,
    ChannelPoints,
    Papers,
    CableTypes,
    WireTypes,
}

impl Listed {
    pub(crate) const ALL: [Listed; 11] = [
        Listed::TerminalTypes,
        Listed::ConnectorFamilies,
        Listed::Supplies,
        Listed::Potentials,
        Listed::ConductorColours,
        Listed::CoreSchemes,
        Listed::WireSizes,
        Listed::ChannelPoints,
        Listed::Papers,
        Listed::CableTypes,
        Listed::WireTypes,
    ];

    /// The file it stands in, at the top of a library.
    pub(crate) const fn file(self) -> &'static str {
        match self {
            Listed::TerminalTypes => "terminal_types.csv",
            Listed::ConnectorFamilies => "connector_families.csv",
            Listed::Supplies => "supplies.csv",
            Listed::Potentials => "potentials.csv",
            Listed::ConductorColours => "conductor_colours.csv",
            Listed::CoreSchemes => "core_schemes.csv",
            Listed::WireSizes => "wire_sizes.csv",
            Listed::ChannelPoints => "channel_points.csv",
            Listed::Papers => "papers.csv",
            Listed::CableTypes => "cables.csv",
            Listed::WireTypes => "wire_types.csv",
        }
    }

    /// The first word of the key of one of its rows in a library file.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Listed::TerminalTypes => "terminal_type",
            Listed::ConnectorFamilies => "connector_family",
            Listed::Supplies => "supply",
            Listed::Potentials => "potential",
            Listed::ConductorColours => "conductor_colour",
            Listed::CoreSchemes => "core_scheme",
            Listed::WireSizes => "wire_size",
            Listed::ChannelPoints => "channel_points",
            Listed::Papers => "paper",
            Listed::CableTypes => "cable_type",
            Listed::WireTypes => "wire_type",
        }
    }

    /// What a message calls one of its rows.
    pub(crate) fn called(self) -> String {
        match self {
            Listed::ChannelPoints => "points of a channel".into(),
            _ => self.word().replace('_', " "),
        }
    }
}

/// Does `$do` with `$T` the type of the rows of `$list`.
macro_rules! each_list {
    ($list:expr, $T:ident => $do:expr) => {
        match $list {
            $crate::lists::Listed::TerminalTypes => $crate::lists::each_list!(@ $T = $crate::contents::TerminalType, $do),
            $crate::lists::Listed::ConnectorFamilies => $crate::lists::each_list!(@ $T = $crate::lists::ConnectorFamily, $do),
            $crate::lists::Listed::Supplies => $crate::lists::each_list!(@ $T = $crate::lists::ListedSupply, $do),
            $crate::lists::Listed::Potentials => $crate::lists::each_list!(@ $T = $crate::lists::Potential, $do),
            $crate::lists::Listed::ConductorColours => $crate::lists::each_list!(@ $T = $crate::lists::Colour, $do),
            $crate::lists::Listed::CoreSchemes => $crate::lists::each_list!(@ $T = $crate::lists::Scheme, $do),
            $crate::lists::Listed::WireSizes => $crate::lists::each_list!(@ $T = $crate::lists::ListedSize, $do),
            $crate::lists::Listed::ChannelPoints => $crate::lists::each_list!(@ $T = $crate::lists::ChannelPoints, $do),
            $crate::lists::Listed::Papers => $crate::lists::each_list!(@ $T = $crate::lists::Paper, $do),
            $crate::lists::Listed::CableTypes => $crate::lists::each_list!(@ $T = $crate::lists::CableType, $do),
            $crate::lists::Listed::WireTypes => $crate::lists::each_list!(@ $T = $crate::lists::WireType, $do),
        }
    };
    (@ $T:ident = $is:ty, $do:expr) => {{
        type $T = $is;
        $do
    }};
}
pub(crate) use each_list;

/// The type of the rows of a list.
pub(crate) trait Listing: Record + 'static {
    const IS: Listed;
    /// The column that says where a row stands: the lowest first, those without one after them by their keys.
    const ORDER: &'static str = "order";

    fn key(&self) -> &str;
    fn replaces(&self) -> Option<&str>;
    /// Its cells as they were written.
    fn cells(&self) -> &Cells;
    fn of(contents: &Contents) -> &Vec<Placed<Self>>;
    fn of_mut(contents: &mut Contents) -> &mut Vec<Placed<Self>>;
}

/// The place of a row in its list, by its cells.
pub(crate) fn place<T: Listing>(cells: &Cells) -> (bool, u16) {
    let order = cells.get(T::ORDER).and_then(|w| w.text.parse().ok());
    (order.is_none(), order.unwrap_or_default())
}

/// What a row of any list has beside its own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub key: String,
    /// The key of the row below that it stands in for.
    pub replaces: Option<String>,
    /// Its cells as they were written.
    pub(crate) written: Cells,
}

macro_rules! listing {
    ($row:ty, $is:ident, $field:ident $(, $order:literal)?) => {
        impl Listing for $row {
            const IS: Listed = Listed::$is;
            $(const ORDER: &'static str = $order;)?

            fn key(&self) -> &str {
                &self.row.key
            }

            fn replaces(&self) -> Option<&str> {
                self.row.replaces.as_deref()
            }

            fn cells(&self) -> &Cells {
                &self.row.written
            }

            fn of(contents: &Contents) -> &Vec<Placed<Self>> {
                &contents.$field
            }

            fn of_mut(contents: &mut Contents) -> &mut Vec<Placed<Self>> {
                &mut contents.$field
            }
        }
    };
}

listing!(ConnectorFamily, ConnectorFamilies, connector_families);
listing!(ListedSupply, Supplies, supplies, "incoming");
listing!(Potential, Potentials, potentials);
listing!(Colour, ConductorColours, conductor_colours);
listing!(Scheme, CoreSchemes, core_schemes);
listing!(ListedSize, WireSizes, wire_sizes);
listing!(ChannelPoints, ChannelPoints, channel_points);
listing!(Paper, Papers, papers);
listing!(CableType, CableTypes, cable_types);
listing!(WireType, WireTypes, wire_types);

impl Listing for TerminalType {
    const IS: Listed = Listed::TerminalTypes;

    fn key(&self) -> &str {
        &self.key
    }

    fn replaces(&self) -> Option<&str> {
        self.replaces.as_deref()
    }

    fn cells(&self) -> &Cells {
        &self.written
    }

    fn of(contents: &Contents) -> &Vec<Placed<Self>> {
        &contents.terminal_types
    }

    fn of_mut(contents: &mut Contents) -> &mut Vec<Placed<Self>> {
        &mut contents.terminal_types
    }
}

impl Row {
    fn named(&self) -> Result<(), Wrong> {
        if self.key.is_empty() { Wrong::new("there is no key", "Fill it in") } else { Ok(()) }
    }

    /// Takes in the cell of column `word` of a row that the model reads (`set`) and whose key is its name. A figure goes there in its
    /// column's own unit.
    fn set(&mut self, word: &str, value: Value<'_>, set: impl FnOnce(&str, &str) -> Result<(), WrongCell>) -> Result<(), Wrong> {
        let wrong = |t: &str, WrongCell(what): WrongCell| Wrong(format!("`{}` can't be read", clip(t)), format!("Write {what}"));
        if let Value::Figure { x, unit, own } = value {
            let text = unit.to(x, own).unwrap_or(x).to_string();
            set(word, &text).map_err(|what| wrong(&text, what))?;
            self.written.insert(word.to_string(), Written { text: x.to_string(), unit: Some(unit) });
            return Ok(());
        }
        let t = words(value);
        if word == "replaces" {
            self.replaces = Some(t.to_string());
            return Ok(());
        }
        set(word, t).map_err(|what| wrong(t, what))?;
        if word == "name" {
            self.key = t.to_string();
        }
        Ok(())
    }
}

/// The parts of `text` with `between` between them, without the spaces around each.
fn split(text: &str, between: char) -> impl Iterator<Item = &str> {
    text.split(between).map(str::trim)
}

fn whole<T: std::str::FromStr>(text: &str) -> Result<Option<T>, Wrong> {
    one_of(text, text.parse().ok(), "a whole number")
}

/// Which ready-drawn symbols the halves of a connector use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Halves {
    #[default]
    Plain,
    M12,
    Dsub,
}

/// A family of connectors.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ConnectorFamily {
    pub row: Row,
    pub name: String,
    pub names: BTreeMap<Language, String>,
    /// The heading it stands under in a list.
    pub group: String,
    /// Its usual numbers of pins; none for one that is one piece.
    pub pins: Vec<usize>,
    /// Its pin names, a list for each number of pins whose pins are not just numbered.
    pub pin_names: Vec<Vec<String>>,
    /// Whether its last pin is PE and the others are numbered.
    pub earth: bool,
    /// What its socket half is called, with `{n}` for the number of pins; `None` for its name and the usual words.
    pub socket: Option<String>,
    pub plug: Option<String>,
    pub picture: Halves,
    /// The symbol of one that is one piece.
    pub one_piece: Option<Link>,
    /// Other words it is typed by.
    pub also: Vec<String>,
    /// Where it stands in a list.
    pub order: Option<u16>,
}

impl Record for ConnectorFamily {
    const COLUMNS: &'static [&'static str] =
        &["key", "name", "group", "pins", "pin_names", "earth", "socket", "plug", "picture", "one_piece", "also", "order", "replaces"];
    const TRANSLATED: Option<&'static str> = Some("name");

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        match word {
            "key" => self.row.key = key(t)?,
            "name" => self.name = t.to_string(),
            "group" => self.group = t.to_string(),
            "pins" => {
                let read = split(t, ',').map(|n| n.parse().ok().filter(|n| (1..=usize::from(u8::MAX)).contains(n))).collect();
                self.pins = one_of(t, read, "whole numbers with commas between them (4,5,8)")?.unwrap_or_default();
            }
            "pin_names" => self.pin_names = split(t, ';').map(|list| split(list, ',').map(str::to_string).collect()).collect(),
            "earth" => self.earth = one_of(t, flag(t), "yes or no")?.unwrap_or_default(),
            "socket" => self.socket = Some(t.to_string()),
            "plug" => self.plug = Some(t.to_string()),
            "picture" => {
                let read = match t {
                    "plain" => Some(Halves::Plain),
                    "m12" => Some(Halves::M12),
                    "dsub" => Some(Halves::Dsub),
                    _ => None,
                };
                self.picture = one_of(t, read, "plain, m12 or dsub")?.unwrap_or_default();
            }
            "one_piece" => self.one_piece = link(t)?,
            "also" => self.also = split(t, ',').map(str::to_string).collect(),
            "order" => self.order = whole(t)?,
            _ => self.row.replaces = Some(key(t)?),
        }
        Ok(())
    }

    fn translate(&mut self, language: Language, text: &str) {
        self.names.insert(language, text.to_string());
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.row.named()?;
        match (self.pins.is_empty(), &self.one_piece) {
            (true, None) => return Wrong::new(format!("the connector family `{}` has no pins", self.row.key), "Fill in pins, or one_piece"),
            (false, Some(_)) => return Wrong::new("it is one piece, and has pins", "Fill in one of the two"),
            _ => {}
        }
        match self.pin_names.iter().find(|l| !self.pins.contains(&l.len())) {
            Some(l) => Wrong::new(format!("pin_names has {} names, and it has no such number of pins", l.len()), "Correct pin_names or pins"),
            None => Ok(()),
        }
    }
}

/// A supply that is offered.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListedSupply {
    pub row: Row,
    phases: Option<u8>,
    line_to_line: Option<Volts>,
    line_to_neutral: Option<Volts>,
    frequency: Option<Hertz>,
    direct: Option<Volts>,
    /// Its place among those a project is fed with; `None` for one that is not offered there.
    pub incoming: Option<u16>,
    /// Its place among those a circuit is tried with.
    pub simulation: Option<u16>,
    /// Where its values are published.
    pub source: String,
}

impl ListedSupply {
    /// The supply it is; `None` when its phases and voltages do not go together.
    pub fn supply(&self) -> Option<Supply> {
        let (ll, ln, frequency) = (self.line_to_line, self.line_to_neutral, self.frequency);
        match (self.phases, self.direct) {
            (None, Some(nominal)) if ll.is_none() && ln.is_none() && frequency.is_none() => Some(Supply::Dc { nominal }),
            (Some(3), None) => Some(Supply::Ac3 { line_to_line: ll?, line_to_neutral: ln, frequency }),
            (Some(1), None) => Some(Supply::Ac1 { line_to_neutral: ln?, line_to_line: ll, frequency }),
            _ => None,
        }
    }
}

impl Record for ListedSupply {
    const COLUMNS: &'static [&'static str] =
        &["key", "phases", "line_to_line", "line_to_neutral", "frequency", "direct", "incoming", "simulation", "source", "replaces"];

    fn column(word: &str) -> Option<Is> {
        match word {
            "line_to_line" | "line_to_neutral" => Some(Is::Figure("V AC")),
            "direct" => Some(Is::Figure("V DC")),
            "frequency" => Some(Is::Figure("Hz")),
            _ => Self::COLUMNS.contains(&word).then_some(Is::Words),
        }
    }

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        if let Value::Figure { x, unit, own } = value {
            let of = |u: &str| if u.ends_with("DC") { 2 } else { u8::from(u.ends_with("AC")) };
            if of(unit.written) + of(own.written) == 3 {
                return Wrong::new(format!("it is in {}", unit.written), format!("Write it in {}", own.written));
            }
            let own = unit.to(x, own).unwrap_or(x);
            match word {
                "line_to_line" => self.line_to_line = Some(Volts(own)),
                "line_to_neutral" => self.line_to_neutral = Some(Volts(own)),
                "direct" => self.direct = Some(Volts(own)),
                _ => self.frequency = Some(Hertz(own)),
            }
            self.row.written.insert(word.to_string(), Written { text: x.to_string(), unit: Some(unit) });
            return Ok(());
        }
        let t = words(value);
        match word {
            "key" => self.row.key = key(t)?,
            "phases" => self.phases = one_of(t, t.parse().ok().filter(|n| matches!(n, 1 | 3)), "1 or 3, or leave it blank for a direct one")?,
            "incoming" => self.incoming = whole(t)?,
            "simulation" => self.simulation = whole(t)?,
            "source" => self.source = t.to_string(),
            _ => self.row.replaces = Some(key(t)?),
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.row.named()?;
        match self.supply() {
            None => Wrong::new(
                "its phases and voltages do not go together",
                "Give three phases line_to_line, one phase line_to_neutral, and a direct supply direct alone",
            ),
            Some(s) => s.problem().map_or(Ok(()), |why| Wrong::new(why, "Correct it")),
        }
    }
}

/// A potential by its name.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Potential {
    /// Its key is the name.
    pub row: Row,
    pub is: PotentialRow,
}

impl Record for Potential {
    const COLUMNS: &'static [&'static str] =
        &["name", "kind", "prefix", "numbered", "wire_type", "colours", "smallest_size", "line_colour", "line_weight", "order", "replaces"];

    fn column(word: &str) -> Option<Is> {
        match word {
            "line_weight" => Some(Is::Figure("mm")),
            _ => Self::COLUMNS.contains(&word).then_some(Is::Words),
        }
    }

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        self.row.set(word, value, |word, text| self.is.set(word, text))
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        if self.is.name.is_some() { Ok(()) } else { Wrong::new("there is no name", "Fill it in") }
    }
}

/// A conductor colour.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Colour {
    pub row: Row,
    pub is: ColourRow,
}

impl Record for Colour {
    const COLUMNS: &'static [&'static str] = &["key", "name", "code", "code3", "swatch", "on_paper", "on_dark", "replaces"];

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        if word == "replaces" {
            self.row.replaces = Some(key(t)?);
            return Ok(());
        }
        self.is.set(word, t).map_err(|WrongCell(what)| {
            let of = if word == "key" { "is not a colour that is known" } else { "can't be read" };
            Wrong(format!("`{}` {of}", clip(t)), format!("Write {what}"))
        })?;
        if word == "key" {
            self.row.key = t.to_string();
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.row.named()
    }
}

/// How the cores of a cable are coloured, by their number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Scheme {
    pub row: Row,
    /// `None` until its key was read.
    pub scheme: Option<CoreScheme>,
    /// The colours of a cable with an earth core, a list for each number of cores that has one of its own.
    pub with_earth: Vec<Vec<Colours>>,
    pub without_earth: Vec<Vec<Colours>>,
    /// For any other number: the colours in the order of the cores,
    pub sequence: Vec<Colours>,
    /// or the one colour of them all,
    pub core: Option<Colours>,
    /// with that of the earth core after them.
    pub earth: Option<Colours>,
    /// The scheme that says what this one does not.
    pub then: Option<CoreScheme>,
}

/// The colours of cores that `text` lists.
fn cores(text: &str) -> Result<Vec<Colours>, Wrong> {
    let read = CoreColours::parse(text).map(|c| c.list().to_vec());
    Ok(one_of(text, read, "the codes of colours with commas between them (BN,BU,GN/YE)")?.unwrap_or_default())
}

/// The lists of `text`, one for each number of cores.
fn by_count(text: &str) -> Result<Vec<Vec<Colours>>, Wrong> {
    let lists: Vec<Vec<Colours>> = split(text, ';').map(cores).collect::<Result<_, _>>()?;
    let twice = lists.iter().enumerate().find(|(i, l)| lists.iter().take(*i).any(|o| o.len() == l.len()));
    match twice {
        Some((_, l)) => Wrong::new(format!("it has two lists of {} cores", l.len()), "Take one out"),
        None => Ok(lists),
    }
}

impl Record for Scheme {
    const COLUMNS: &'static [&'static str] = &["key", "with_earth", "without_earth", "sequence", "core", "earth", "then", "replaces"];

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        let scheme = || one_of(t, CoreScheme::parse(t), &format!("one of {}", CoreScheme::WORDS.join(", ")));
        let colours = || one_of(t, Colours::parse(t), "the code of a colour, or two with / between (GN/YE)");
        match word {
            "key" => {
                self.scheme = scheme()?;
                self.row.key = t.to_string();
            }
            "with_earth" => self.with_earth = by_count(t)?,
            "without_earth" => self.without_earth = by_count(t)?,
            "sequence" => self.sequence = cores(t)?,
            "core" => self.core = colours()?,
            "earth" => self.earth = colours()?,
            "then" => self.then = scheme()?,
            _ => self.row.replaces = Some(key(t)?),
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.row.named()
    }
}

/// A wire size that is offered.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ListedSize {
    /// Its key is the size as it is written: `2.5`, `14 AWG`, `250 kcmil`.
    pub row: Row,
    /// `None` until it was read.
    pub size: Option<WireSize>,
}

impl Record for ListedSize {
    const COLUMNS: &'static [&'static str] = &["size", "order", "replaces"];

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        match word {
            "size" => {
                // In the one form a project stores, so that a size is there once.
                let read = WireSize::parse(t).filter(|s| s.to_string() == t);
                self.size = one_of(t, read, "a wire size in mm², AWG or kcmil (2.5, 14 AWG, 250 kcmil)")?;
                self.row.key = t.to_string();
            }
            "order" => drop(whole::<u16>(t)?),
            _ => self.row.replaces = Some(t.to_string()),
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        if self.size.is_some() { Ok(()) } else { Wrong::new("there is no size", "Fill it in") }
    }
}

/// The points that one channel of a PLC slot has, by how it is wired.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChannelPoints {
    /// Its key is the way it is wired.
    pub row: Row,
    /// In the order its cell draws them.
    pub points: Vec<ChannelRole>,
}

impl Record for ChannelPoints {
    const COLUMNS: &'static [&'static str] = &["key", "points", "replaces"];

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        let t = words(value);
        match word {
            "key" => self.row.key = key(t)?,
            "points" => {
                let mut points = Vec::new();
                for one in split(t, ',') {
                    let Some(role) = ChannelRole::exact(one) else {
                        let all: Vec<&str> = ChannelRole::ALL.iter().map(|r| r.word()).collect();
                        return Wrong::new(format!("`{}` is no point of a channel", clip(one)), format!("Write one of {}", all.join(", ")));
                    };
                    if points.contains(&role) {
                        return Wrong::new(format!("`{one}` is there twice"), "Take one out");
                    }
                    points.push(role);
                }
                self.points = points;
            }
            _ => self.row.replaces = Some(key(t)?),
        }
        Ok(())
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.row.named()?;
        if self.points.is_empty() { Wrong::new("it has no points", "Fill in points") } else { Ok(()) }
    }
}

/// A paper, and the two sheets it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Paper {
    /// Its key is the name.
    pub row: Row,
    pub is: PaperRow,
}

impl Record for Paper {
    const COLUMNS: &'static [&'static str] = &["name", "long", "short", "columns", "rows", "series", "also", "print_name", "order", "replaces"];

    fn column(word: &str) -> Option<Is> {
        match word {
            "long" | "short" => Some(Is::Figure("mm")),
            _ => Self::COLUMNS.contains(&word).then_some(Is::Words),
        }
    }

    fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
        self.row.set(word, value, |word, text| self.is.set(word, text))
    }

    fn written(&mut self) -> Option<&mut Cells> {
        Some(&mut self.row.written)
    }

    fn named(&self) -> Result<(), Wrong> {
        self.is.problem().map_or(Ok(()), |why| Wrong::new(why, "Correct it"))
    }
}

/// A type of cable or wire, by the fields a project's own has.
macro_rules! style_row {
    ($(#[$doc:meta])* $row:ident, [$(($figure:literal, $unit:literal)),*], [$($column:literal),* $(,)?]) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Default)]
        pub struct $row {
            pub row: Row,
            pub name: String,
            pub names: BTreeMap<Language, String>,
            /// What it says, by the word of the field, as a person types it: a figure in the field's own unit. What a field's text means
            /// (which cores it offers) is for the electrical rules.
            pub fields: BTreeMap<&'static str, String>,
        }

        impl $row {
            /// The unit a figure of it is kept in; `None` for a field that is no figure.
            #[must_use]
            pub fn unit_of(word: &str) -> Option<&'static str> {
                let figures: &[(&str, &'static str)] = &[$(($figure, $unit)),*];
                figures.iter().find(|(w, _)| *w == word).map(|(_, own)| *own)
            }
        }

        impl Record for $row {
            const COLUMNS: &'static [&'static str] = &["key", "name", $($column,)* "order", "replaces"];
            const TRANSLATED: Option<&'static str> = Some("name");

            fn column(word: &str) -> Option<Is> {
                Self::unit_of(word).map(Is::Figure).or_else(|| Self::COLUMNS.contains(&word).then_some(Is::Words))
            }

            fn set(&mut self, word: &str, value: Value<'_>) -> Result<(), Wrong> {
                let Some(field) = Self::COLUMNS.iter().find(|w| **w == word) else { return Ok(()) };
                if let Value::Figure { x, unit, own } = value {
                    self.fields.insert(field, unit.to(x, own).unwrap_or(x).to_string());
                    self.row.written.insert(word.to_string(), Written { text: x.to_string(), unit: Some(unit) });
                    return Ok(());
                }
                let t = words(value);
                match word {
                    "key" => self.row.key = key(t)?,
                    "name" => self.name = t.to_string(),
                    "order" => drop(whole::<u16>(t)?),
                    "replaces" => self.row.replaces = Some(key(t)?),
                    _ => {
                        style_field(word, t)?;
                        self.fields.insert(field, t.to_string());
                    }
                }
                Ok(())
            }

            fn translate(&mut self, language: Language, text: &str) {
                self.names.insert(language, text.to_string());
            }

            fn written(&mut self) -> Option<&mut Cells> {
                Some(&mut self.row.written)
            }

            fn named(&self) -> Result<(), Wrong> {
                self.row.named()?;
                if self.name.is_empty() { Wrong::new("there is no name", "Fill it in") } else { Ok(()) }
            }
        }
    };
}

style_row!(
    /// A type of cable.
    CableType,
    [("rated_current", "A"), ("rated_at", "°C"), ("max_temperature", "°C"), ("outer_diameter", "mm")],
    [
        "manufacturer", "manufacturer_part_no", "description", "cores", "size", "core_colours", "core_scheme", "shield", "armoured",
        "outer_diameter", "rated_voltage", "rated_current", "rated_at", "max_temperature", "material", "conductor_class", "sheath", "approval",
        "supplied", "pack_size", "on_bom", "supplier", "supplier_part_no", "datasheet", "link",
    ]
);

style_row!(
    /// A type of wire, without the sizes it is made in.
    WireType,
    [("rated_at", "°C"), ("max_temperature", "°C"), ("allowance", "m")],
    [
        "manufacturer", "description", "insulation", "material", "conductor_class", "rated_voltage", "rated_at", "max_temperature", "amps_are",
        "allowance", "pack_size", "on_bom", "supplier", "datasheet", "link",
    ]
);

/// Checks the text `t` of the field `word` of a type of cable or wire.
fn style_field(word: &str, t: &str) -> Result<(), Wrong> {
    let listed = |is: bool, of: &[&str]| one_of(t, is.then_some(()), &of.join(" or "));
    match word {
        "size" => one_of(t, WireSize::parse(t).map(drop), "a wire size (2.5, 14 AWG)")?,
        "core_colours" => one_of(t, CoreColours::parse(t).map(drop), "colours with commas between them (BN,BK,GN/YE)")?,
        "core_scheme" => listed(CoreScheme::parse(t).is_some(), CoreScheme::WORDS)?,
        "shield" => listed(Shield::parse(t).is_some(), Shield::WORDS)?,
        "supplied" => listed(Supplied::parse(t).is_some(), Supplied::WORDS)?,
        "insulation" => listed(Insulation::parse(t).is_some(), Insulation::WORDS)?,
        "amps_are" => listed(AmpsAre::parse(t).is_some(), AmpsAre::WORDS)?,
        "material" => listed(Material::parse(t).is_some(), Material::WORDS)?,
        "conductor_class" => listed(ConductorClass::parse(t).is_some(), ConductorClass::WORDS)?,
        "armoured" | "on_bom" => one_of(t, flag(t).map(drop), "yes or no")?,
        "rated_voltage" => one_of(t, CableVoltage::parse(t).map(drop), "a voltage (300/500 V, 600 V)")?,
        "pack_size" => one_of(t, PackSizes::parse(t).map(drop), "whole numbers with commas between them (1, 5, 10)")?,
        "sheath" | "approval" => one_of(t, (t.chars().count() <= MAX_WORDS).then_some(()), "64 characters at most")?,
        _ => None,
    };
    Ok(())
}
