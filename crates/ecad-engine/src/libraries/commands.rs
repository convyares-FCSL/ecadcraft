//! The libraries of this computer by command: `libraryfiles`, `libraryopen`, `libraryoffer` and `libraryremove`.
//!
//! They do what Library ▸ Libraries does, by the same functions of the [`Shelf`](super::Shelf), and record nothing in the project.

use std::path::PathBuf;
use std::time::Duration;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::{Reply, Request};
use ecad_model::Word;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Group, Listed, Shelf, State, used};
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed, typed};

/// The longest a command waits for the files, in seconds.
const LONGEST: u32 = 60;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] =
    &[Typed::of::<Libraryfiles>(), Typed::of::<Libraryopen>(), Typed::of::<Libraryoffer>(), Typed::of::<Libraryremove>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Libraryfiles::ID, "Libraries of This Computer", typed::<Libraryfiles>).noundo(),
        CommandSpec::new(Libraryopen::ID, "Open Library", typed::<Libraryopen>).noundo(),
        CommandSpec::new(Libraryoffer::ID, "Offer From Library", typed::<Libraryoffer>).noundo(),
        CommandSpec::new(Libraryremove::ID, "Remove Library", typed::<Libraryremove>).noundo(),
    ]
}

/// A library of this computer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibraryRow {
    pub name: String,
    /// Its ID, in hexadecimal; blank when it can't be read.
    pub id: String,
    /// What its own symbols are named by: `short:key`.
    pub short: String,
    pub version: String,
    /// Who made it; blank where it does not say.
    pub made_by: String,
    /// Its file; blank for ISO, which is built in.
    pub at: String,
    /// Whether it was installed with ECADCraft. Such a one can't be removed here.
    #[serde(default)]
    pub installed: bool,
    /// The file and the version of the same library from the other place, installed or opened, that is passed over for this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instead_of: Option<String>,
    /// `reading`, `up to date`, `away` (its last good copy is used) or `unreadable`.
    pub state: String,
    /// Why it can't be used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    pub groups: Vec<GroupRow>,
    /// What of it is not used, and why, and each value that it lacks as a standard; the first of them.
    pub left_out: Vec<String>,
    pub left_out_count: usize,
    /// What the project took from it, by name.
    pub used: Vec<String>,
}

/// A group of a library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GroupRow {
    pub group: String,
    /// How many of each thing it holds.
    pub holds: std::collections::BTreeMap<String, usize>,
    /// Whether it is offered to pick from; left out for a group that nothing is picked from yet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offered: Option<bool>,
}

/// The libraries after a command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibrariesReply {
    /// The files are still being read: what is listed is what was known before.
    pub reading: bool,
    pub libraries: Vec<LibraryRow>,
}
impl Reply for LibrariesReply {}

fn row(l: &Listed, doc: &ecad_model::Document) -> LibraryRow {
    let (state, why) = match &l.state {
        State::Reading => ("reading", None),
        State::UpToDate => ("up to date", None),
        State::Away => ("away", None),
        State::Unreadable(why) => ("unreadable", Some(why.to_string())),
    };
    let h = l.header();
    let groups = l.read.iter().flat_map(|r| &r.groups).map(|(g, holds)| GroupRow {
        group: g.word().into(),
        holds: holds.iter().map(|(h, n)| (h.word().into(), *n)).collect(),
        offered: g.offered().then(|| l.offers(*g)),
    });
    LibraryRow {
        name: l.name(),
        id: h.map(|h| h.id.hex()).unwrap_or_default(),
        short: h.map(|h| h.short.clone()).unwrap_or_default(),
        version: h.map(|h| h.version.to_string()).unwrap_or_default(),
        made_by: h.and_then(|h| h.made_by.clone()).unwrap_or_default(),
        at: l.file.as_ref().map(|f| f.display().to_string()).unwrap_or_default(),
        installed: l.installed,
        instead_of: l.instead_of.as_ref().map(|o| format!("{}, version {}", o.file.display(), o.version)),
        state: state.into(),
        why,
        groups: groups.collect(),
        left_out: l.left_out().iter().map(ToString::to_string).collect(),
        left_out_count: l.read.as_ref().map_or(0, |r| r.left_out_count),
        used: h.map(|h| used(doc, h.id)).unwrap_or_default().into_iter().map(|u| u.name).collect(),
    }
}

/// Runs `work` on the shelf of the open project, waits for the files at most `wait` seconds, and lists what is there.
fn on_shelf(
    s: &mut Session, wait: Option<u32>, work: impl FnOnce(&std::sync::Arc<Shelf>) -> Result<(), crate::ProjectError>,
) -> Result<LibrariesReply, CmdError> {
    let shelf = in_any_page(s, |p, _| Ok(p.display.libraries.clone()))?;
    work(&shelf).map_err(|e| CmdError::refused(e.to_string()))?;
    let wait = u64::from(wait.unwrap_or(0).min(LONGEST));
    if wait > 0 {
        shelf.wait(Duration::from_secs(wait));
    }
    let reading = shelf.reading();
    let libraries = in_any_page(s, |p, _| {
        let doc = p.ledger.document();
        Ok(shelf.listed_for(doc.stands_on_iso()).iter().map(|l| row(l, doc)).collect())
    })?;
    Ok(LibrariesReply { reading, libraries })
}

/// The libraries of this computer: how each is, what it holds and what of it is offered to pick from. Files that changed are read again.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryfilesParams {
    /// Wait this many seconds for the files to be read (0 to 60; default 0, which never waits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<u32>,
}

/// `libraryfiles`: the libraries of this computer.
pub enum Libraryfiles {}
impl Request for Libraryfiles {
    const ID: &'static str = "libraryfiles";
    type Params = LibraryfilesParams;
    type Reply = LibrariesReply;
}
impl Command for Libraryfiles {
    fn run(params: LibraryfilesParams, s: &mut Session) -> Result<LibrariesReply, CmdError> {
        on_shelf(s, params.wait, |shelf| {
            shelf.look();
            Ok(())
        })
    }
}

/// Open a library file on this computer, so that what it holds can be picked from. The project is not changed.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryopenParams {
    /// The library file (`.ecadlib`), with its whole path.
    pub file: PathBuf,
    /// Wait this many seconds for it to be read (0 to 60; default 0, which never waits).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wait: Option<u32>,
}

/// `libraryopen`: opens a library on this computer.
pub enum Libraryopen {}
impl Request for Libraryopen {
    const ID: &'static str = "libraryopen";
    type Params = LibraryopenParams;
    type Reply = LibrariesReply;
}
impl Command for Libraryopen {
    fn run(params: LibraryopenParams, s: &mut Session) -> Result<LibrariesReply, CmdError> {
        on_shelf(s, params.wait, |shelf| shelf.open(&params.file).map(|_| ()))
    }
}

/// Offer a group of a library to pick from, or not. No drawing changes. ISO is offered apart in projects that stand on it and in those that
/// do not: it counts for those like the open one.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryofferParams {
    /// The library: its ID, its short name or its name.
    pub library: String,
    /// The group: `symbols` or `parts`.
    pub group: String,
    /// Whether it is offered.
    pub on: bool,
}

/// `libraryoffer`: what of a library is offered to pick from.
pub enum Libraryoffer {}
impl Request for Libraryoffer {
    const ID: &'static str = "libraryoffer";
    type Params = LibraryofferParams;
    type Reply = LibrariesReply;
}
impl Command for Libraryoffer {
    fn run(params: LibraryofferParams, s: &mut Session) -> Result<LibrariesReply, CmdError> {
        let words = || Group::ALL.iter().filter(|g| g.offered()).map(|g| g.word()).collect::<Vec<_>>().join(", ");
        let group = Group::parse(&params.group).ok_or_else(|| CmdError::input(format!("`group` is one of {}, not {:?}", words(), params.group)))?;
        let on_iso = in_any_page(s, |p, _| Ok(p.ledger.document().stands_on_iso()))?;
        on_shelf(s, None, |shelf| shelf.offer(shelf.library(&params.library)?.file.as_deref(), group, params.on, on_iso))
    }
}

/// Take a library off this computer's list. Its file stays where it is, and the project keeps what it took from it. ISO and one that was
/// installed with ECADCraft stay.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LibraryremoveParams {
    /// The library: its ID, its short name, its name or the name of its file.
    pub library: String,
}

/// `libraryremove`: takes a library off the list.
pub enum Libraryremove {}
impl Request for Libraryremove {
    const ID: &'static str = "libraryremove";
    type Params = LibraryremoveParams;
    type Reply = LibrariesReply;
}
impl Command for Libraryremove {
    fn run(params: LibraryremoveParams, s: &mut Session) -> Result<LibrariesReply, CmdError> {
        on_shelf(s, None, |shelf| match shelf.library(&params.library)?.file {
            Some(file) => shelf.remove(&file),
            None => Err(crate::ProjectError::refused("ISO is part of the program and can't be removed.")),
        })
    }
}
