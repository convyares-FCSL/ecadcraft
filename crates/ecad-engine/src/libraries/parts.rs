//! The parts of the libraries on the shelf: finding one, reading it whole, and giving it to a device.
//!
//! # Semantics
//! - The shelf keeps a short row of each part ([`PartRow`]), so that a search of tens of thousands waits for nothing. A part is read whole from its
//!   library only when it is asked for ([`Shelf::part`]).
//! - Parts are found in the libraries whose parts are offered. A part is taken from the one named, else from the first on the shelf that has it.
//! - A part is drawn by the first symbol it names that is there.
//!
//! Excluded: what a device takes from a part (`ecad_electrical::libraries::parts`).

use std::sync::Arc;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::checks::Sentence;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::libraries::parts as taken;
use ecad_electrical::symbols::{catalogue, taken::identity};
use ecad_library::contents::{Contents, From, Header, Link, Part, PartTerminal};
use ecad_library::file::LibraryFile;
use ecad_model::naming::prefix::SymbolId;
use ecad_model::objects::devices::DeviceGroup;
use ecad_model::objects::parts::Accessory;
use ecad_model::{DeviceId, DeviceType, Document, LibraryId, Op, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Group, Listed, Read, SEARCHES, Shelf};
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};
use crate::{Project, ProjectError};

/// The most parts a command lists.
const MOST_ROWS: usize = 200;
/// The parts a command lists when it is not said.
const ROWS: usize = 20;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Partfind>(), Typed::of::<Partshow>(), Typed::of::<Partpick>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Partfind::ID, "Find Part in Libraries", typed::<Partfind>).noundo(),
        CommandSpec::new(Partshow::ID, "Show Part of Library", typed::<Partshow>).noundo(),
        CommandSpec::new(Partpick::ID, "Take Part From Library", typed::<Partpick>),
    ]
}

// ---------------------------------------------------------------- the shelf

/// A part of a library, as a list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct PartRow {
    pub library: LibraryId,
    /// The name of its library.
    pub from: Arc<str>,
    pub manufacturer: Box<str>,
    pub number: Box<str>,
    pub description: Box<str>,
    /// What kind of device it is, with its ratings; `None` for one that is no device (an accessory, a rail).
    pub device_type: Option<Box<DeviceType>>,
    /// Whether it names a symbol that it is drawn by.
    pub drawn: bool,
    /// Its texts in lower case, for a search.
    words: Box<str>,
}

impl PartRow {
    /// The group of devices it belongs to.
    #[must_use]
    pub fn group(&self) -> Option<DeviceGroup> {
        self.device_type.as_ref().map(|t| t.group())
    }

    /// Whether a device that is a `device` can have it: both are of one kind, and no rating that both say differs. One of no kind yet can have
    /// any device's part.
    #[must_use]
    pub fn fits(&self, device: &DeviceType) -> bool {
        self.device_type.as_deref().is_some_and(|own| taken::can_be(own, device))
    }
}

/// What to find parts by. Blank finds all.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PartQuery {
    /// Words that its number, its manufacturer or its description has, in any order.
    pub text: String,
    pub group: Option<DeviceGroup>,
    pub manufacturer: Option<String>,
    /// Those that a device which is this can have ([`PartRow::fits`]).
    pub fits: Option<Box<DeviceType>>,
    /// Those that a device which is this can have stand before others whose number fits the text as well.
    pub rather: Option<Box<DeviceType>>,
}

/// The parts that a search found, the best first.
pub type FoundParts = Arc<Vec<Arc<PartRow>>>;

/// The rows of the parts in `c`, in the order of their numbers.
pub(super) fn rows(header: &Header, c: &Contents) -> Vec<Arc<PartRow>> {
    let from: Arc<str> = header.name.as_str().into();
    let row = |p: &Part| {
        let number = p.line.manufacturer_part_no()?;
        let (maker, text) = (p.line.manufacturer().unwrap_or_default(), p.line.description.as_ref().map(|d| d.as_str()).unwrap_or_default());
        Some(Arc::new(PartRow {
            library: header.id,
            from: from.clone(),
            manufacturer: maker.into(),
            number: number.into(),
            description: text.into(),
            device_type: p.device_type.clone().map(Box::new),
            drawn: !p.symbols.is_empty(),
            words: format!("{number}\n{maker}\n{text}").to_lowercase().into(),
        }))
    };
    let mut out: Vec<Arc<PartRow>> = c.parts.iter().filter_map(|p| row(&p.is)).collect();
    out.sort_by(|a, b| a.number.cmp(&b.number));
    out
}

/// A part read whole.
#[derive(Debug, Clone)]
pub struct WholePart {
    pub header: Header,
    pub part: Part,
    pub terminals: Vec<PartTerminal>,
    /// The symbol it is drawn by: the first it names that is there.
    pub symbol: Option<Drawn>,
}

/// The symbol a part is drawn by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn {
    pub symbol: SymbolId,
    /// What `place` takes.
    pub key: String,
}

impl PartRow {
    /// What `place` takes as its `part`.
    #[must_use]
    pub fn place_key(&self) -> String {
        if self.manufacturer.is_empty() { self.number.to_string() } else { format!("{} by {}", self.number, self.manufacturer) }
    }
}

impl WholePart {
    /// It as a project keeps it.
    ///
    /// # Errors
    /// It can't be kept.
    pub fn offered(&self) -> Result<taken::Offered, CmdError> {
        taken::offered(self.header.id, &self.part, &self.terminals, self.symbol.as_ref().map(|d| d.symbol))
    }

    /// Its number.
    #[must_use]
    pub fn number(&self) -> &str {
        self.part.line.manufacturer_part_no().unwrap_or_default()
    }
}

impl Shelf {
    /// The parts offered that `q` finds: the one of that number first, then those whose number starts so, then the others, by number. The
    /// parts are gone through once for a query, until a library changes.
    #[must_use]
    pub fn find_parts(&self, q: &PartQuery) -> FoundParts {
        let (listed, serial) = {
            let inner = self.lock();
            if let Some((.., found)) = inner.found_parts.iter().find(|(x, at, _)| x == q && *at == inner.serial) {
                return found.clone();
            }
            (inner.listed.clone(), inner.serial)
        };
        let text = q.text.trim().to_lowercase();
        let words: Vec<&str> = text.split_whitespace().collect();
        let maker = q.manufacturer.as_deref().map(str::to_lowercase);
        let fits = |p: &&Arc<PartRow>| {
            q.group.is_none_or(|g| p.group() == Some(g))
                && q.fits.as_deref().is_none_or(|d| p.fits(d))
                && maker.as_deref().is_none_or(|m| p.manufacturer.to_lowercase() == m)
                && words.iter().all(|w| p.words.contains(w))
        };
        // The number stands first in the words.
        let rank = |p: &PartRow| match p.words.strip_prefix(text.as_str()) {
            Some(rest) if rest.starts_with('\n') => 0,
            Some(_) => 1,
            None => 2,
        };
        let offered = listed.iter().filter(|l| l.offers(Group::Parts)).filter_map(|l| l.read.as_ref());
        let mut found: Vec<Arc<PartRow>> = offered.flat_map(|r| r.parts.iter()).filter(fits).cloned().collect();
        found.sort_by_cached_key(|p| (rank(p), q.rather.as_deref().is_some_and(|d| !p.fits(d))));
        let found: FoundParts = Arc::new(found);
        let mut inner = self.lock();
        inner.found_parts.retain(|(x, at, _)| x != q && *at == serial);
        if inner.found_parts.len() >= SEARCHES {
            inner.found_parts.remove(0);
        }
        inner.found_parts.push((q.clone(), serial, found.clone()));
        found
    }

    /// The part `number`, read whole: of `manufacturer` where one is given, and out of `library` where one is named. `None` when no library
    /// that offers its parts has it.
    ///
    /// # Errors
    /// More than one manufacturer has the number, or the library does not read.
    pub fn part(&self, number: &str, manufacturer: Option<&str>, library: Option<&str>) -> Result<Option<WholePart>, ProjectError> {
        let low = |t: &str| t.trim().to_lowercase();
        let (number, maker) = (low(number), manufacturer.map(low).filter(|m| !m.is_empty()));
        let named = library.map(|l| self.library(l)).transpose()?;
        let shelf: Vec<Listed> = named.map_or_else(|| self.listed().iter().filter(|l| l.offers(Group::Parts)).cloned().collect(), |l| vec![l]);
        let mut found: Option<(&Read, &PartRow)> = None;
        for read in shelf.iter().filter_map(|l| l.read.as_deref()) {
            let has = |p: &&Arc<PartRow>| low(&p.number) == number && maker.as_ref().is_none_or(|m| low(&p.manufacturer) == *m);
            for p in read.parts.iter().filter(has) {
                match found {
                    None => found = Some((read, p)),
                    Some((_, one)) if low(&one.manufacturer) != low(&p.manufacturer) => {
                        let why = format!("{} is a number of {} and of {}: say which manufacturer.", p.number, one.manufacturer, p.manufacturer);
                        return Err(ProjectError::refused(why));
                    }
                    Some(_) => {}
                }
            }
        }
        found.map_or(Ok(None), |(read, p)| self.whole(read, p))
    }

    /// The part of the row `p` of the library `read`.
    fn whole(&self, read: &Read, p: &PartRow) -> Result<Option<WholePart>, ProjectError> {
        let bad = |e: ecad_library::file::LibraryError| ProjectError::refused(format!("{}: {e}", read.header.name));
        let file = LibraryFile::open(&read.at).map_err(bad)?;
        let Some((part, terminals)) = file.part(&p.manufacturer, &p.number, &p.description).map_err(bad)? else { return Ok(None) };
        let symbol = part.symbols.iter().find_map(|l| self.drawn(&read.header, l));
        Ok(Some(WholePart { header: read.header.clone(), part, terminals, symbol }))
    }

    /// The symbol that `link` in the library `of` names, when it is there.
    fn drawn(&self, of: &Header, link: &Link) -> Option<Drawn> {
        let built_in = || catalogue::by_key(&link.key).map(|s| Drawn { symbol: s.symbol(), key: s.key.to_string() });
        let listed = self.listed();
        let own = |id: LibraryId| {
            let read = listed.iter().filter_map(|l| l.read.as_ref()).find(|r| r.header.id == id)?;
            let s = read.symbols.iter().find(|s| s.about.key == link.key)?;
            Some(Drawn { symbol: SymbolId { library: id, definition: identity(id, s.about.number) }, key: s.place_key() })
        };
        match &link.library {
            From::Here => own(of.id).or_else(|| of.stands_on.and_then(own)).or_else(|| of.stands_on.and_then(|_| built_in())),
            From::Standard => built_in(),
            From::Used(word) => of.uses.get(word).copied().and_then(own),
        }
    }
}

// ---------------------------------------------------------------- finding

/// Find parts in the libraries of this computer, the best first. Nothing in the project changes.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartfindParams {
    /// Words of its number, its manufacturer or its description, in any order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// What kind of device it is: `switching`, `protection`, `power_supply`…
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Who makes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// A device, by its ID or its tag: only parts that it can have, of its kind and with no rating against one it has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// How many to list (1 to 200; default 20).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// A part that was found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartFound {
    /// Its Manufacturer Part No.
    pub part: String,
    pub manufacturer: String,
    pub description: String,
    /// What kind of device it is; left out for one that is none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    pub library: String,
}

/// The parts that were found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartfindReply {
    /// How many were found, listed or not.
    pub found: usize,
    pub parts: Vec<PartFound>,
}
impl Reply for PartfindReply {}

/// `partfind`: parts of the libraries.
pub enum Partfind {}
impl Request for Partfind {
    const ID: &'static str = "partfind";
    type Params = PartfindParams;
    type Reply = PartfindReply;
}
impl Command for Partfind {
    fn run(p: PartfindParams, s: &mut Session) -> Result<PartfindReply, CmdError> {
        let kinds = || DeviceGroup::WORDS.join(", ");
        let kind = |k: &str| DeviceGroup::parse(k).ok_or_else(|| CmdError::input(format!("`kind` is one of {}, not {k:?}", kinds())));
        let of = |doc: &Document, d: &str| -> Result<Box<DeviceType>, CmdError> {
            let c = ecad_electrical::devices::tags::device_named(doc, d)?;
            let d = doc.devices().get(&c).ok_or(CmdError::NotFound(ecad_model::Noun::Device))?;
            Ok(Box::new(taken::without_its_part(doc, d)))
        };
        let (shelf, fits) = in_any_page(s, |on, _| {
            let fits = p.device.as_deref().map(|d| of(on.ledger.document(), d)).transpose()?;
            Ok((on.display.libraries.clone(), fits))
        })?;
        let group = p.kind.as_deref().map(kind).transpose()?;
        let found = shelf.find_parts(&PartQuery { text: p.query.unwrap_or_default(), group, manufacturer: p.manufacturer, fits, rather: None });
        let row = |p: &Arc<PartRow>| PartFound {
            part: p.number.to_string(),
            manufacturer: p.manufacturer.to_string(),
            description: p.description.to_string(),
            kind: p.group().map(|g| g.word().into()),
            library: p.from.to_string(),
        };
        Ok(PartfindReply { found: found.len(), parts: found.iter().take(p.limit.unwrap_or(ROWS).clamp(1, MOST_ROWS)).map(row).collect() })
    }
}

// ---------------------------------------------------------------- one part

/// Show all that a library says of a part, before it is taken. Nothing in the project changes.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartshowParams {
    /// Its Manufacturer Part No.
    pub part: String,
    /// Who makes it, when more than one has that number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// The library, by its ID, its short name or its name (default: the first that has the part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
}

/// Something that goes with a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GoesRow {
    /// Its Manufacturer Part No.
    pub part: String,
    pub count: u16,
    /// What the library calls it; left out when it does not have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// A terminal of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TerminalRow {
    pub terminal: String,
    /// The point of the symbol that it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
}

/// What a library says of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartshowReply {
    pub part: String,
    pub library: String,
    /// What a device of it goes by, as `(field, value)`: who makes it, its ratings, its size and the rest.
    pub says: Vec<(String, String)>,
    /// The symbol it is drawn by, as `place` takes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub symbol: Option<String>,
    pub terminals: Vec<TerminalRow>,
    /// What is bought with it each time.
    pub comes_with: Vec<GoesRow>,
    /// What fits it, to pick from.
    pub accessories: Vec<GoesRow>,
    /// What can't be taken into a project, in words.
    pub not_taken: Vec<String>,
}
impl Reply for PartshowReply {}

fn goes(shelf: &Shelf, of: &WholePart, list: &[ecad_library::contents::GoesWith]) -> Vec<GoesRow> {
    let library = of.header.id.hex();
    let described = |n: &str| shelf.part(n, of.part.line.manufacturer(), Some(&library)).ok().flatten();
    list.iter()
        .map(|g| GoesRow {
            part: g.number.to_string(),
            count: g.count,
            description: described(g.number.as_str()).and_then(|p| p.part.line.description.map(|d| d.to_string())),
        })
        .collect()
}

fn not_there(number: &str) -> CmdError {
    CmdError::refused(format!("No library that is open on this computer has the part {number}. It can be typed with partset."))
}

/// `partshow`: a part of a library.
pub enum Partshow {}
impl Request for Partshow {
    const ID: &'static str = "partshow";
    type Params = PartshowParams;
    type Reply = PartshowReply;
}
impl Command for Partshow {
    fn run(p: PartshowParams, s: &mut Session) -> Result<PartshowReply, CmdError> {
        let shelf = in_any_page(s, |p, _| Ok(p.display.libraries.clone()))?;
        let found = shelf.part(&p.part, p.manufacturer.as_deref(), p.library.as_deref()).map_err(said)?;
        let whole = found.ok_or_else(|| not_there(&p.part))?;
        let offered = whole.offered()?;
        let terminal = |t: &PartTerminal| TerminalRow { terminal: t.terminal.clone(), point: t.point.clone() };
        Ok(PartshowReply {
            part: whole.number().into(),
            library: whole.header.name.clone(),
            says: offered.part().map(|k| k.entries()).unwrap_or_default().into_iter().filter(|(k, _)| k != "points" && k != "symbol").collect(),
            symbol: whole.symbol.as_ref().map(|d| d.key.clone()),
            terminals: whole.terminals.iter().map(terminal).collect(),
            comes_with: goes(&shelf, &whole, &whole.part.comes_with),
            accessories: goes(&shelf, &whole, &whole.part.accessories),
            not_taken: offered.left.iter().map(Sentence::english).collect(),
        })
    }
}

fn said(e: ProjectError) -> CmdError {
    CmdError::refused(e.to_string())
}

// ---------------------------------------------------------------- taking one

/// Give a device a part of a library by its number: the project keeps a copy of what the library says, and the device goes by it. What was typed
/// on the device stays. Undo takes all of it back.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PartpickParams {
    /// The devices that get it, each by its ID or its tag.
    pub devices: Vec<String>,
    /// Its Manufacturer Part No.
    pub part: String,
    /// Who makes it, when more than one has that number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    /// The library, by its ID, its short name or its name (default: the first that has the part).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// Accessories to add, out of those that fit it, each by its Manufacturer Part No.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accessories: Vec<String>,
}

impl PartpickParams {
    /// The part that `place` takes as `named`, for no device yet.
    fn of(named: &str) -> PartpickParams {
        let (part, maker) = number_and_maker(named);
        PartpickParams { devices: Vec::new(), part: part.into(), manufacturer: maker.map(str::to_string), library: None, accessories: Vec::new() }
    }
}

/// What a device took of a part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartpickRow {
    pub device: DeviceId,
    pub tag: String,
    /// What of the part it did not take, in words.
    pub not_taken: Vec<String>,
    /// The terminals of the part that no symbol of the device has.
    pub not_linked: Vec<String>,
    /// Its contacts that no page draws, by their numbers. `place` draws one, given `device` and `pin`.
    pub to_draw: Vec<String>,
}

/// What was taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PartpickReply {
    pub part: String,
    /// The library it came from; left out where the project had it already and no library is open that has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    pub changed: bool,
    pub devices: Vec<PartpickRow>,
    /// What else fits it, for `accessories`.
    pub accessories: Vec<GoesRow>,
}
impl Reply for PartpickReply {}

/// A part that is found, and what is bought with it.
pub(crate) struct Picked {
    offered: taken::Offered,
    whole: Option<WholePart>,
    with: Vec<Accessory>,
}

/// Finds the part that `p` names: the project's own copy, else the library's. What is bought with it, or chosen, is read from the library.
pub(crate) fn pick(project: &Project, p: &PartpickParams) -> Result<Picked, CmdError> {
    let (doc, shelf) = (project.ledger.document(), &project.display.libraries);
    let whole = shelf.part(&p.part, p.manufacturer.as_deref(), p.library.as_deref()).map_err(said)?;
    let maker = whole.as_ref().and_then(|w| w.part.line.manufacturer().map(str::to_string)).or_else(|| p.manufacturer.clone());
    let kept =
        doc.kept_part(&p.part, maker.as_deref()).map(|(id, record, _)| taken::Offered { id: id.clone(), record: record.clone(), left: Vec::new() });
    let offered = match (kept, &whole) {
        (Some(kept), _) => kept,
        (None, Some(w)) => w.offered()?,
        (None, None) => return Err(not_there(&p.part)),
    };
    let Some(w) = &whole else {
        return match p.accessories.first() {
            Some(n) => Err(not_there(n)),
            None => Ok(Picked { offered, whole, with: Vec::new() }),
        };
    };
    let fits = |n: &String| {
        let found = w.part.accessories.iter().find(|a| a.number.as_str().eq_ignore_ascii_case(n.trim()));
        found.ok_or_else(|| {
            let list: Vec<&str> = w.part.accessories.iter().map(|a| a.number.as_str()).collect();
            let has = if list.is_empty() { "The library names none for it".into() } else { format!("Those that do are {}", list.join(", ")) };
            CmdError::refused(format!("{n} is not said to fit {}. {has}; partline adds any part.", w.number()))
        })
    };
    let chosen = p.accessories.iter().map(fits).collect::<Result<Vec<_>, _>>()?;
    let library = w.header.id.hex();
    let mut with = Vec::new();
    for g in w.part.comes_with.iter().chain(chosen) {
        let found = shelf.part(g.number.as_str(), w.part.line.manufacturer(), Some(&library)).map_err(said)?;
        // One that the library only names is on the BOM by its number.
        let part = found.map_or_else(
            || {
                let line = ecad_model::objects::parts::PartLine {
                    manufacturer: w.part.line.manufacturer.clone(),
                    manufacturer_part_no: g.number.as_str().parse().ok(),
                    ..Default::default()
                };
                Part { line, ..Part::default() }
            },
            |f| f.part,
        );
        with.push(taken::accessory(&part, g.count)?);
    }
    Ok(Picked { offered, whole, with })
}

impl Picked {
    /// The ops that give device `c` of `doc` the part, and what it did not take.
    pub(crate) fn taking(&self, doc: &Document, c: DeviceId) -> Result<taken::Taken, CmdError> {
        taken::taking(doc, c, &self.offered, self.whole.as_ref().map(|w| &w.header), &self.with)
    }
}

/// `named` as `place` takes a part: its number, and after ` by ` who makes it.
fn number_and_maker(named: &str) -> (&str, Option<&str>) {
    named.rsplit_once(" by ").map_or((named, None), |(number, maker)| (number, Some(maker)))
}

/// Adds to `ops`, which place device `c`, those that give it the part `number`. What it did not take, in words.
pub(crate) fn with_placing(p: &Project, number: &str, ops: &mut Vec<Op>, c: DeviceId) -> Result<Vec<String>, CmdError> {
    let picked = pick(p, &PartpickParams::of(number))?;
    let mut after = p.ledger.document().clone();
    ops.iter().try_for_each(|op| op.apply(&mut after)).map_err(|e| CmdError::refused(e.to_string()))?;
    let taken = picked.taking(&after, c)?;
    ops.extend(taken.ops);
    Ok(taken.left.iter().map(Sentence::english).collect())
}

/// The symbol, as `place` takes it, that the part `number` is drawn by.
pub(crate) fn symbol_of(p: &Project, number: &str) -> Result<String, CmdError> {
    let (number, maker) = number_and_maker(number);
    let whole = p.display.libraries.part(number, maker, None).map_err(said)?.ok_or_else(|| not_there(number))?;
    let none = || CmdError::refused(format!("The library names no symbol for {number}: give `symbol` too."));
    whole.symbol.map(|d| d.key).ok_or_else(none)
}

/// `partpick`: gives devices a part of a library.
pub enum Partpick {}
impl Request for Partpick {
    const ID: &'static str = "partpick";
    type Params = PartpickParams;
    type Reply = PartpickReply;
}
impl Command for Partpick {
    fn run(params: PartpickParams, s: &mut Session) -> Result<PartpickReply, CmdError> {
        in_any_page(s, |p, pg| {
            let picked = pick(p, &params)?;
            let doc = p.ledger.document();
            let mut devices: Vec<DeviceId> = Vec::new();
            for d in &params.devices {
                let id = ecad_electrical::devices::tags::device_named(doc, d)?;
                if !devices.contains(&id) {
                    devices.push(id);
                }
            }
            if devices.is_empty() {
                return Err(CmdError::input("`devices` names no device"));
            }
            let mut planned = std::borrow::Cow::Borrowed(doc);
            let (mut ops, mut left) = (Vec::new(), Vec::new());
            for c in &devices {
                let taken = picked.taking(&planned, *c)?;
                if devices.len() > 1 {
                    // The copy the first one brings is there for the next.
                    let after = planned.to_mut();
                    taken.ops.iter().try_for_each(|op| op.apply(after)).map_err(|e| CmdError::refused(e.to_string()))?;
                }
                ops.extend(taken.ops);
                left.push(taken.left);
            }
            drop(planned);
            let number = picked.offered.record.name_str().to_string();
            let changed = !ops.is_empty();
            if changed {
                p.apply_edit(pg, Partpick::ID, &format!("Take part {number}"), ops)?;
            }
            let doc = p.ledger.document();
            // What it did not take is said where a person and a script both see it.
            for (c, left) in devices.iter().zip(&left) {
                left.iter().for_each(|l| pg.echo(format!("{}: {}", tag_words(doc, *c), l.english())));
            }
            let rows = devices.iter().zip(left).map(|(c, left)| {
                let part = doc.devices().get(c).and_then(|d| doc.kept_part_of(d)).map(|(_, _, k)| k);
                PartpickRow {
                    device: *c,
                    tag: tag_words(doc, *c),
                    not_taken: left.iter().map(Sentence::english).collect(),
                    not_linked: part.map(|k| taken::not_linked(doc, *c, k)).unwrap_or_default().iter().map(|x| x.label.to_string()).collect(),
                    to_draw: ecad_electrical::devices::next_symbol::undrawn(doc, *c).iter().map(|u| u.labels.join("/")).collect(),
                }
            });
            let shelf = &p.display.libraries;
            Ok(PartpickReply {
                part: number,
                library: picked.whole.as_ref().map(|w| w.header.name.clone()),
                changed,
                devices: rows.collect(),
                accessories: picked.whole.as_ref().map(|w| goes(shelf, w, &w.part.accessories)).unwrap_or_default(),
            })
        })
    }
}
