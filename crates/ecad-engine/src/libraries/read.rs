//! One library taken apart: what it holds by group, its symbols as the lists show them, and what was left out.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use ecad_drawing_style::REGISTRY;
use ecad_electrical::symbols::{panel_side, taken};
use ecad_library::contents::{About, Contents, Header};
use ecad_library::file::{ENDING, LibraryFile};
use ecad_library::findings::{Finding, Weight};
use ecad_library::source::{MAX_ALL, Opened};
use ecad_library::{With, check};
use ecad_model::naming::prefix::SymbolId;
use ecad_model::{Definition, DefinitionId, LibraryId};
use ecad_store::{disk, limit};

use super::{State, Why};

ecad_model::word_enum! {
    /// A group of things in a library.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Group {
        Symbols,
        /// Electrical rules.
        Rules,
        /// Wires and cables.
        Wires,
        /// Terminals and connectors.
        Terminals,
        Plc,
        Pages,
        Panel,
        Reports,
        Parts,
        /// Saved circuits.
        Circuits,
        /// Tags and numbering.
        Tags,
        /// Text and lines.
        Text,
        Company,
    }
}

impl Group {
    /// Whether the program has a list that things of this group are picked from, out of a library.
    #[must_use]
    pub fn offered(self) -> bool {
        self == Group::Symbols
    }

    /// The group of the default value `key`.
    fn of_value(key: &str) -> Group {
        match key.split('.').next().unwrap_or_default() {
            "tags" => Group::Tags,
            "rating" | "power" => Group::Rules,
            "wire" | "wiring" | "cable" | "busbar" => Group::Wires,
            "terminal_block" | "strip" | "strippage" | "connector" => Group::Terminals,
            "plc" => Group::Plc,
            "page" | "front" | "continuation" | "underlay" => Group::Pages,
            "panel" => Group::Panel,
            "bom" => Group::Reports,
            "revisions" | "fields" => Group::Company,
            "symbol" => Group::Symbols,
            _ => Group::Text,
        }
    }
}

ecad_model::word_enum! {
    /// What is counted in a group.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Holds {
        Symbols,
        Supplies,
        Potentials,
        WireSizes,
        Colours,
        CoreSchemes,
        CableTypes,
        WireTypes,
        Glands,
        TerminalTypes,
        ConnectorFamilies,
        SlotWirings,
        Papers,
        TitleBlocks,
        Reports,
        Circuits,
        Parts,
        Pictures,
        Values,
    }
}

/// A symbol of a library, as a list shows it.
#[derive(Debug)]
pub struct LibrarySymbol {
    pub library: LibraryId,
    /// The name of its library.
    pub from: Arc<str>,
    /// What a project knows it by ([`taken::identity`]).
    pub id: DefinitionId,
    pub about: About,
    pub definition: Arc<Definition>,
}

impl LibrarySymbol {
    /// What it is placed by: the ID of its library and its key there.
    #[must_use]
    pub fn place_key(&self) -> String {
        format!("{}:{}", self.library.hex(), self.about.key)
    }

    /// What it is known by on this computer, in any project.
    #[must_use]
    pub fn symbol(&self) -> SymbolId {
        SymbolId { library: self.library, definition: self.id }
    }

    /// Whether it can be placed from a library.
    #[must_use]
    pub fn placed(&self) -> bool {
        taken::not_placed(self.about.joins).or_else(|| panel_side::not_on_a_page(&self.definition)).is_none()
    }
}

/// What was read of a library.
#[derive(Debug)]
pub struct Read {
    pub header: Header,
    /// The library it stands on that is shown with it: the base with ISO.
    pub with: Option<Header>,
    /// The hash of its file; empty for ISO.
    pub(super) hash: String,
    /// Its groups with what each holds, those with nothing left out.
    pub groups: Vec<(Group, Vec<(Holds, usize)>)>,
    /// Its symbols, by key. None for ISO, whose symbols are built in.
    pub symbols: Vec<Arc<LibrarySymbol>>,
    pub(super) by_id: BTreeMap<DefinitionId, usize>,
    /// How many of its symbols can't be placed from a library yet.
    pub not_placed: usize,
    /// What of it is not used, and why; the first of them.
    pub left_out: Vec<Finding>,
    /// How many things are not used, kept in `left_out` or not.
    pub left_out_count: usize,
}

/// Counts what `c` holds into `all`.
fn count(c: &Contents, all: &mut BTreeMap<Group, BTreeMap<Holds, usize>>) {
    let others = |file: &str| c.others.iter().filter(|o| &*o.file == file).count();
    let kept = |folder: &str| c.kept.iter().filter(|k| k.file.starts_with(folder)).count();
    let counted = [
        (Group::Symbols, Holds::Symbols, c.symbols.len()),
        (Group::Rules, Holds::Supplies, c.supplies.len()),
        (Group::Rules, Holds::Potentials, c.potentials.len()),
        (Group::Wires, Holds::WireSizes, c.wire_sizes.len()),
        (Group::Wires, Holds::Colours, c.conductor_colours.len()),
        (Group::Wires, Holds::CoreSchemes, c.core_schemes.len()),
        (Group::Wires, Holds::CableTypes, others("cables.csv")),
        (Group::Wires, Holds::WireTypes, others("wire_types.csv")),
        (Group::Wires, Holds::Glands, others("glands.csv")),
        (Group::Terminals, Holds::TerminalTypes, c.terminal_types.len()),
        (Group::Terminals, Holds::ConnectorFamilies, c.connector_families.len()),
        (Group::Plc, Holds::SlotWirings, c.channel_points.len()),
        (Group::Pages, Holds::Papers, c.papers.len()),
        (Group::Pages, Holds::TitleBlocks, kept("title_blocks/")),
        (Group::Reports, Holds::Reports, kept("reports/")),
        (Group::Circuits, Holds::Circuits, kept("snippets/")),
        (Group::Parts, Holds::Parts, c.parts.len()),
        (Group::Parts, Holds::Pictures, c.pictures.len()),
    ];
    let values = c.defaults.iter().map(|d| (Group::of_value(&d.is.key), Holds::Values, 1));
    for (group, holds, n) in counted.into_iter().chain(values).filter(|(.., n)| *n > 0) {
        *all.entry(group).or_default().entry(holds).or_default() += n;
    }
}

fn groups(of: &[&Contents]) -> Vec<(Group, Vec<(Holds, usize)>)> {
    let mut all = BTreeMap::new();
    of.iter().for_each(|c| count(c, &mut all));
    all.into_iter().map(|(g, holds)| (g, holds.into_iter().collect())).collect()
}

/// ISO, with the base it stands on. They are part of the program, so they are read once.
pub(super) fn iso() -> Result<Arc<Read>, Why> {
    static ONCE: OnceLock<Result<Arc<Read>, Why>> = OnceLock::new();
    ONCE.get_or_init(|| read_iso().map(Arc::new)).clone()
}

fn read_iso() -> Result<Read, Why> {
    let own = ecad_iso::libraries().map_err(|e| Why::Said(e.to_string()))?;
    let (Some(iso), base) = (own.first(), own.get(1)) else { return Err(Why::Said("it is not in the program".into())) };
    let read: Vec<Opened> = own.iter().map(LibraryFile::read).collect();
    let all: Vec<&Contents> = read.iter().map(|o| &o.contents).collect();
    Ok(Read {
        header: iso.header().clone(),
        with: base.map(|b| b.header().clone()),
        hash: String::new(),
        groups: groups(&all),
        symbols: Vec::new(),
        by_id: BTreeMap::new(),
        not_placed: 0,
        left_out: Vec::new(),
        left_out_count: 0,
    })
}

/// The library in `opened`, checked, with the built-in ones beside it.
fn taken_apart(opened: Opened, hash: String) -> Result<Read, Why> {
    let built_in = ecad_iso::libraries().map_err(|e| Why::Said(e.to_string()))?;
    let mut all = [opened];
    check(&mut all, &With { registry: Some(&REGISTRY), built_in, missing: false });
    let [Opened { contents, findings, .. }] = all;
    if findings.refused() {
        let why = findings.kept().iter().find(|f| f.weight == Weight::Refused).map(ToString::to_string);
        return Err(Why::Said(why.unwrap_or_default()));
    }
    let header = contents.header.clone().ok_or_else(|| Why::Said("it has no header".into()))?;
    let groups = groups(&[&contents]);
    let mut left_out: Vec<Finding> = findings.kept().iter().filter(|f| f.weight == Weight::LeftOut).cloned().collect();
    let mut left_out_count = findings.count(Weight::LeftOut);
    let from: Arc<str> = header.name.as_str().into();
    let (mut symbols, mut by_id, mut not_placed) = (Vec::with_capacity(contents.symbols.len()), BTreeMap::new(), 0);
    for s in &contents.symbols {
        let about = &s.is.about;
        match taken::described(&s.is) {
            Ok(definition) => {
                let id = taken::identity(header.id, about.number);
                not_placed += usize::from(taken::not_placed(about.joins).is_some());
                by_id.insert(id, symbols.len());
                symbols.push(Arc::new(LibrarySymbol {
                    library: header.id,
                    from: from.clone(),
                    id,
                    about: about.clone(),
                    definition: definition.into(),
                }));
            }
            Err(e) => {
                left_out_count += 1;
                left_out.push(Finding { weight: Weight::LeftOut, file: s.file.clone(), place: s.place, what: e.to_string(), write: String::new() });
            }
        }
    }
    Ok(Read { header, with: None, hash, groups, symbols, by_id, not_placed, left_out, left_out_count })
}

/// How large `file` is and when it was changed.
pub(super) fn stamp(file: &Path) -> std::io::Result<super::Stamp> {
    Ok((disk::len(file)?, disk::modified(file).ok()))
}

pub(super) fn copy_at(copies: &Path, hash: &str) -> PathBuf {
    copies.join(format!("{hash}.{ENDING}"))
}

/// What came of reading a file.
pub(super) struct Got {
    pub state: State,
    pub read: Option<Arc<Read>>,
    /// The library was taken apart, and not known already.
    pub taken_apart: bool,
}

/// Opens the library file at `path` and takes it apart. It is open no longer than that.
fn open(path: &Path, hash: &str) -> Result<Read, Why> {
    let opened = LibraryFile::open(path).map_err(|e| Why::Said(e.to_string()))?.read();
    taken_apart(opened, hash.to_string())
}

fn hash_of(bytes: &[u8]) -> String {
    ecad_model::ContentHash(ecad_file::asset_hash(bytes)).hex()
}

/// The library of `file`: as it is now when it can be reached, else its last good copy, `copy` in the folder `copies`. `was` is what was read
/// of it before.
pub(super) fn file(file: &Path, there: bool, copy: Option<&str>, copies: Option<&Path>, was: Option<&Arc<Read>>) -> Got {
    let bytes = if there { disk::read_all(file, MAX_ALL).ok() } else { None };
    let known = |state, was: &Arc<Read>| Got { state, read: Some(was.clone()), taken_apart: false };
    let Some(bytes) = bytes else {
        if let Some(was) = was {
            return known(State::Away, was);
        }
        let kept = copy.zip(copies).map(|(hash, copies)| (hash, copy_at(copies, hash)));
        return match kept.map(|(hash, at)| limit::own(|| open(&at, hash))) {
            Some(Ok(read)) => Got { state: State::Away, read: Some(Arc::new(read)), taken_apart: true },
            _ => Got { state: State::Unreadable(Why::Gone), read: None, taken_apart: false },
        };
    };
    let hash = hash_of(&bytes);
    if let Some(was) = was.filter(|w| w.hash == hash) {
        return known(State::UpToDate, was);
    }
    let own = copies.map(|c| (c, copy_at(c, &hash)));
    let written = own.filter(|(folder, at)| {
        limit::own(|| disk::exists(at) || disk::create_dir_all(folder).and_then(|()| disk::write_replacing(at, &bytes)).is_ok())
    });
    drop(bytes);
    let read = match &written {
        Some((_, at)) => limit::own(|| open(at, &hash)),
        // With no folder for copies, or no room there, it is read where it stands.
        None => open(file, &hash),
    };
    match read {
        Ok(read) => Got { state: State::UpToDate, read: Some(Arc::new(read)), taken_apart: true },
        Err(why) => {
            if let Some((_, at)) = &written
                && copy != Some(hash.as_str())
            {
                // It is of no use, and a later look makes it again.
                let _ = limit::own(|| disk::remove_file(at));
            }
            Got { state: State::Unreadable(why), read: None, taken_apart: true }
        }
    }
}
