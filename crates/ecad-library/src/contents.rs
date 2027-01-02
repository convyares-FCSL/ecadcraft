//! What a library holds, in types: what a reader makes and the checker works on.
//!
//! # Semantics
//! Nothing here knows how the library is stored. Each thing carries its [`Placed`] place, so that a message can name it.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use ecad_model::geometry::units::{Amps, Mm, Volts};
use ecad_model::naming::text::Text;
use ecad_model::objects::device_front::Seat;
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::panel::Datasheet;
use ecad_model::objects::parts::{PartLine, PartType};
use ecad_model::objects::wire_range::WireRange;
use ecad_model::{Definition, DeviceType, Language, LibraryId, SymbolFamily};

use crate::findings::Place;
use crate::lists::{CableType, ChannelPoints, Colour, ConnectorFamily, ListedSize, ListedSupply, Paper, Potential, Scheme, WireType};
use crate::rules::{self, Joins, STANDARD};
use crate::units::Unit;

/// Who a library is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    /// What it is known by, for good.
    pub id: LibraryId,
    /// The word its own files and people call it by. Two libraries may have the same one.
    pub short: String,
    pub name: String,
    pub version: Version,
    pub made_by: Option<String>,
    /// The language of its names and descriptions, where nothing else is said.
    pub language: Language,
    /// The library below it. One that names it can be a project's standard; one that does not is only picked from.
    pub stands_on: Option<LibraryId>,
    pub licence: Option<String>,
    /// Where its data comes from, in words.
    pub from: Option<String>,
    /// Whether its data may be passed on; `None` when nobody said.
    pub may_be_shared: Option<bool>,
    /// The other libraries it names, by the word it calls each.
    pub uses: BTreeMap<String, LibraryId>,
}

/// Numbers with dots: 1.10 comes after 1.9, and 1.0 is 1.
#[derive(Debug, Clone)]
pub struct Version {
    text: String,
    numbers: Vec<u32>,
}

impl Version {
    /// The version `text` writes: up to four numbers with dots between them.
    ///
    /// # Example
    /// ```
    /// use ecad_library::contents::Version;
    /// assert!(Version::new("1.10") > Version::new("1.9"));
    /// assert_eq!(Version::new("1.0"), Version::new("1"));
    /// assert_eq!(Version::new("1.x"), None);
    /// ```
    pub fn new(text: &str) -> Option<Version> {
        let mut numbers = rules::version(text)?;
        while numbers.last() == Some(&0) {
            numbers.pop();
        }
        Some(Version { text: text.to_string(), numbers })
    }

    /// The one that comes after it: its last number is one higher.
    ///
    /// # Example
    /// ```
    /// use ecad_library::contents::Version;
    /// assert_eq!(Version::new("2.9").unwrap().next().to_string(), "2.10");
    /// ```
    #[must_use]
    pub fn next(&self) -> Version {
        let (start, last) = self.text.rsplit_once('.').map_or(("", self.text.as_str()), |(start, last)| (start, last));
        let last = last.parse::<u32>().unwrap_or_default().saturating_add(1);
        let text = if start.is_empty() { last.to_string() } else { format!("{start}.{last}") };
        Version::new(&text).unwrap_or_else(|| self.clone())
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.numbers == other.numbers
    }
}

impl Eq for Version {}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.numbers.cmp(&other.numbers)
    }
}

/// As it was written.
impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// The name of a thing of a library, as a file writes it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Link {
    pub library: From,
    pub key: String,
}

/// The library a [`Link`] looks in.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum From {
    /// This one, else the one it stands on.
    Here,
    /// The standard the project is drawn in: `standard:coil`.
    Standard,
    /// One of those the header names in `uses`: `connectors:m12_plug`.
    Used(String),
}

impl Link {
    pub(crate) fn read(text: &str) -> Option<Link> {
        let (library, key) = match text.split_once(':') {
            None => (From::Here, text),
            Some((STANDARD, key)) => (From::Standard, key),
            Some((word, key)) => (From::Used(rules::is_key(word).then(|| word.to_string())?), key),
        };
        rules::is_key(key).then(|| Link { library, key: key.to_string() })
    }
}

impl fmt::Display for Link {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.library {
            From::Here => {}
            From::Standard => write!(f, "{STANDARD}:")?,
            From::Used(word) => write!(f, "{word}:")?,
        }
        f.write_str(&self.key)
    }
}

/// A thing and where it stands.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed<T> {
    pub file: Arc<str>,
    pub place: Place,
    pub is: T,
}

impl<T> Placed<T> {
    pub(crate) fn at(&self) -> (&Arc<str>, Place) {
        (&self.file, self.place)
    }
}

/// What a symbol is, as a list shows it and a search finds it.
#[derive(Debug, Clone, PartialEq)]
pub struct About {
    pub key: String,
    /// Its own in its library for good.
    pub number: u32,
    pub version: u64,
    pub name: String,
    /// In other languages than the library's.
    pub names: BTreeMap<Language, String>,
    pub search: Vec<String>,
    pub group: SymbolFamily,
    /// What its tag starts with; empty for one with no tag.
    pub letter: String,
    pub joins: Joins,
    /// The contacts it draws, in order, and whether each is a power pole.
    pub poles: Vec<(PoleKind, bool)>,
    pub may_stay_unwired: bool,
    /// The only points that need a wire, when it names some.
    pub needs_wire: Vec<String>,
    /// The key of the symbol below that it stands in for.
    pub replaces: Option<String>,
    /// The keys it had before.
    pub was: Vec<String>,
    /// The key of the symbol of this library that draws the same when it is told its number. Such a ready size is in no list and no search, and is
    /// found by its key.
    pub size_of: Option<String>,
}

/// A symbol.
#[derive(Debug, Clone, PartialEq)]
pub struct Symbol {
    pub about: About,
    /// Its name, drawing, points and how it works, with no origin.
    pub definition: Definition,
    /// All that its file says, word by word, which the fields above are read from.
    pub(crate) written: toml::Table,
}

/// A type of terminal.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TerminalType {
    pub key: String,
    pub name: String,
    pub names: BTreeMap<Language, String>,
    /// The symbol of the whole terminal. Level 2 of a terminal with more than one is drawn by the symbol of that key and `.2`.
    pub symbol: Option<Link>,
    /// What a count of terminals names it by (`PE` in `12+2PE`); empty for the one that a bare number means.
    pub code: String,
    /// What it is called in a sentence and over a plan: `two-level`.
    pub short_name: String,
    /// The name of each level of one deck, level 1 first; none for a terminal of one level.
    pub levels: Vec<String>,
    /// How many decks repeat those levels, when it is more than one. Level 2 of deck 2 is then named `2` and the name of level 2.
    pub decks: Option<u8>,
    /// The levels joined inside, by number.
    pub bridged: Vec<Vec<u8>>,
    /// Whether it opens the circuit between its two clamps.
    pub breaks: bool,
    /// The level that is PE.
    pub pe_level: Option<u8>,
    /// Where it stands in a list: the lowest first, those without one after them.
    pub order: Option<u16>,
    /// What its data sheet says it carries.
    pub rated_current: Option<Amps>,
    pub rated_voltage: Option<Volts>,
    /// The sizes of wire that a clamp takes, where its part says none.
    pub wire_sizes: Option<WireRange>,
    pub replaces: Option<String>,
    pub was: Vec<String>,
    /// Its cells as they were written.
    pub written: Cells,
}

impl TerminalType {
    /// How many levels it has, on all its decks.
    pub fn count(&self) -> usize {
        self.levels.len().max(1) * usize::from(self.decks.unwrap_or(1))
    }
}

/// A figure or a rating as it was written, with its unit; none for a word or a count.
#[derive(Debug, Clone, PartialEq)]
pub struct Written {
    /// With a decimal point.
    pub text: String,
    pub unit: Option<&'static Unit>,
}

/// The cells of a row that were read, by the word of the column; a word in another language as `name.german`.
pub type Cells = BTreeMap<String, Written>;

/// A part a person can pick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Part {
    /// Its cells as they were written: `0.5 in` stays that. The fields below are read from these, with the figures in the program's own
    /// units.
    pub written: Cells,
    /// Its numbers, its description and how it is sold.
    pub line: PartLine,
    pub descriptions: BTreeMap<Language, String>,
    /// Its contacts in words (`3P+1NO`). What they mean is for the electrical rules.
    pub contacts: Option<String>,
    /// What kind of device it is, with its ratings; `None` when nobody said.
    pub device_type: Option<DeviceType>,
    /// The first that is there is taken.
    pub symbols: Vec<Link>,
    /// A maker may give one of the three alone.
    pub width: Option<Mm>,
    pub height: Option<Mm>,
    pub depth: Option<Mm>,
    /// Its other figures, how it is mounted and its hole. The size is in the three above.
    pub datasheet: Datasheet,
    /// What it is as an accessory of another part.
    pub part_type: Option<PartType>,
    /// The parts of the same manufacturer that are bought with it each time.
    pub comes_with: Vec<GoesWith>,
    /// The parts of the same manufacturer that fit it, for a person to pick from.
    pub accessories: Vec<GoesWith>,
    /// For people.
    pub note: Option<String>,
}

/// A part that goes with another one of its manufacturer, and how many of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoesWith {
    pub count: u16,
    pub number: Text<64>,
}

/// A manufacturer and a number, compared as a parts list does: in upper or lower case.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Number(String, String);

impl Number {
    pub(crate) fn new(manufacturer: &str, number: &str) -> Number {
        Number(manufacturer.to_lowercase(), number.to_lowercase())
    }

    pub(crate) fn of(manufacturer: Option<&Text<64>>, number: Option<&Text<64>>) -> Number {
        Number::new(manufacturer.map_or("", Text::as_str), number.map_or("", Text::as_str))
    }

    pub(crate) fn texts(&self) -> [&str; 2] {
        [&self.0, &self.1]
    }
}

impl Part {
    pub(crate) fn number(&self) -> Number {
        Number::of(self.line.manufacturer.as_ref(), self.line.manufacturer_part_no.as_ref())
    }

    /// Where no manufacturer tells two parts with one number apart, their descriptions do.
    pub(crate) fn key(&self) -> (Number, String) {
        let described = self.line.manufacturer.is_none().then(|| self.line.description.as_ref().map(|d| d.as_str().to_lowercase()));
        (self.number(), described.flatten().unwrap_or_default())
    }

    /// As a message names it.
    pub(crate) fn named(&self) -> String {
        [self.line.manufacturer(), self.line.manufacturer_part_no()].into_iter().flatten().collect::<Vec<_>>().join(" ")
    }
}

/// One terminal of a part.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartTerminal {
    pub manufacturer: Option<Text<64>>,
    pub manufacturer_part_no: Option<Text<64>>,
    /// What is printed at it.
    pub terminal: String,
    /// The key of the connection point of the part's symbol that it is.
    pub point: Option<String>,
    /// Where it is on the front of the part.
    pub seat: Option<Seat>,
    /// The PLC channel it is.
    pub channel: Option<String>,
    pub note: Option<String>,
    /// Its cells as they were written.
    pub written: Cells,
}

impl PartTerminal {
    /// The part it is of.
    pub(crate) fn number(&self) -> Number {
        Number::of(self.manufacturer.as_ref(), self.manufacturer_part_no.as_ref())
    }
}

/// A row of a table whose columns have no meaning in the program yet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Other {
    pub key: Option<String>,
}

/// A file that no fields are agreed for yet, whole and as it was read.
#[derive(Debug, Clone, PartialEq)]
pub struct Kept {
    pub text: String,
}

/// A picture or a data sheet. Its bytes are read when they are needed.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Its media type.
    pub media: &'static str,
}

/// A default value that a layer gives.
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultValue {
    /// `symbol.coil.prefix` for a registry key; `styles.text.tag.height` for a field of a style.
    pub key: String,
    pub(crate) is: toml::Value,
}

/// All a library holds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Contents {
    /// `None` when it can't be read.
    pub header: Option<Header>,
    pub defaults: Vec<Placed<DefaultValue>>,
    pub symbols: Vec<Placed<Symbol>>,
    pub terminal_types: Vec<Placed<TerminalType>>,
    pub connector_families: Vec<Placed<ConnectorFamily>>,
    pub supplies: Vec<Placed<ListedSupply>>,
    pub potentials: Vec<Placed<Potential>>,
    pub conductor_colours: Vec<Placed<Colour>>,
    pub core_schemes: Vec<Placed<Scheme>>,
    pub wire_sizes: Vec<Placed<ListedSize>>,
    pub channel_points: Vec<Placed<ChannelPoints>>,
    pub papers: Vec<Placed<Paper>>,
    pub cable_types: Vec<Placed<CableType>>,
    pub wire_types: Vec<Placed<WireType>>,
    pub parts: Vec<Placed<Part>>,
    pub part_terminals: Vec<Placed<PartTerminal>>,
    /// The rows of the tables among [`Contents::kept`].
    pub others: Vec<Placed<Other>>,
    pub kept: Vec<Placed<Kept>>,
    pub pictures: Vec<Placed<Picture>>,
}
