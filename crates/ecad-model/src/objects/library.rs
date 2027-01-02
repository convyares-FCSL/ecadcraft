//! The libraries a project uses, and its own copy of what the layers of its standard say.
//!
//! # Semantics
//! - [`crate::Document::libraries`] has each library the project uses by its ID. The project's standard is one of them, and what that stands
//!   on comes with it ([`Library::stands_on`]): those are its **layers**, the nearest first ([`crate::Document::standard_layers`]).
//! - A layer's [`LayerCopy`] is what acts without being picked: default values, fields of styles, and the lists a drawing is read by. It is
//!   taken whole, once, so a drawing never changes because a library or the program did. A library that is only picked from has none.
//! - **The company's layer** is a standard that stands on another standard ([`crate::Document::company`]). The ops that write at the
//!   Standard level ([`crate::ObjectRef::Standard`], [`crate::StyleLayer::Standard`]) write there, each only what it changes. Any other copy
//!   is written by [`crate::Op::SetLibrary`] alone.
//! - What is **picked** from a library (a terminal type, a ready-made report) is copied when it is first used, and its copy says where it came
//!   from ([`LibraryOrigin`]). A symbol says it in its own ([`crate::Origin`]).
//!
//! Excluded: a library's file and its reader (`ecad-library`), what a value may be ([`crate::registry`]), and which libraries a computer
//! offers to pick from.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::document::index::Delta;
use crate::naming::id::{DefinitionId, ImageId, LibraryId};
use crate::naming::text::Text;
use crate::naming::words::Word;
use crate::objects::checks::CheckSwitches;
use crate::objects::fields::FieldRules;
use crate::objects::styles::{StyleCatalogue, StyleCatalogues, StyleName};
use crate::{ContentHash, Document, Op, Properties};

/// The libraries of a project.
pub type Libraries = BTreeMap<LibraryId, Library>;

/// The ID of the ISO library, its own for good: a project finds the symbols it has from there by it.
pub const ISO: LibraryId = LibraryId(0x0000_ecad_0018_5ea1_0000_0000_0000_0001);

/// The ID of the base library, which every standard stands on.
pub const BASE: LibraryId = LibraryId(0x0000_ecad_0018_5ea1_0000_0000_0000_0002);

/// The most libraries a standard may stand on, one on the other. Guard: it ends the walk down a chain that a file has made a ring of.
pub const MAX_LAYERS: usize = 8;

/// A library the project uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    pub name: StyleName,
    /// The word its own files and people call it by; `None` for one made in the project, which has no file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub short: Option<Text<32>>,
    /// Its version when the project last took from it; `None` for one made in the project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<Text<48>>,
    /// The library below it; `None` for the base, and for one that is only picked from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands_on: Option<LibraryId>,
    /// Its groups that do not count in this project.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub off: BTreeSet<LibraryGroup>,
    /// What it says as a layer of the project's standard.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copy: Option<LayerCopy>,
}

crate::word_enum! {
    /// A group of things in a library that a project can turn off.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum LibraryGroup {
        Symbols,
        /// Tags and numbering.
        Tags,
        /// Electrical rules.
        Rules,
        /// Wires and cables.
        Wires,
        /// Terminals and connectors.
        Terminals,
        Plc,
        Pages,
        /// Text and lines.
        Text,
        Panel,
        Reports,
        Company,
    }
}

impl LibraryGroup {
    /// The group of the default value `key`; `None` for a key the program does not know, which no group turns off.
    #[must_use]
    pub fn of_value(key: &str) -> Option<LibraryGroup> {
        use LibraryGroup as G;
        let (area, rest) = key.split_once('.')?;
        Some(match area {
            "symbol" | "tags" | "cable" | "busbar" if area != "symbol" || rest.ends_with(".prefix") => G::Tags,
            "symbol" => G::Symbols,
            "wiring" if rest == "digits" || rest.starts_with("number_") => G::Tags,
            "rating" | "power" => G::Rules,
            "wiring" if rest.starts_with("incoming_") => G::Rules,
            "wiring" | "wire" => G::Wires,
            "terminal_block" | "connector" | "strip" => G::Terminals,
            "bom" => G::Reports,
            "plc" if rest.starts_with("test_sheet.") => G::Reports,
            "plc" => G::Plc,
            "page" if rest == "number_step" => G::Tags,
            "print" if rest == "reference_style" => G::Tags,
            "revisions" if rest == "columns" => G::Company,
            "page" | "print" | "front" | "strippage" | "revisions" | "continuation" => G::Pages,
            "text" | "line" | "location" => G::Text,
            "panel" | "underlay" => G::Panel,
            _ => return None,
        })
    }

    /// The group of the styles of `catalogue`.
    #[must_use]
    pub fn of_style(catalogue: StyleCatalogue) -> LibraryGroup {
        match catalogue {
            StyleCatalogue::Text | StyleCatalogue::Location => LibraryGroup::Text,
            StyleCatalogue::Frame | StyleCatalogue::Page => LibraryGroup::Pages,
            StyleCatalogue::Wire | StyleCatalogue::Cable | StyleCatalogue::Gland => LibraryGroup::Wires,
            StyleCatalogue::RatingTable => LibraryGroup::Rules,
            StyleCatalogue::Connector | StyleCatalogue::PartType | StyleCatalogue::TerminalType => LibraryGroup::Terminals,
            StyleCatalogue::HeatTransfer => LibraryGroup::Panel,
            // No layer has a part, so that no group turns one off.
            StyleCatalogue::Part => LibraryGroup::Reports,
            StyleCatalogue::PlcPart => LibraryGroup::Plc,
        }
    }

    /// The group of `list`.
    #[must_use]
    pub fn of_list(list: LayerList) -> LibraryGroup {
        match list {
            LayerList::ConductorColours | LayerList::CoreSchemes => LibraryGroup::Wires,
            LayerList::ChannelPoints => LibraryGroup::Plc,
            LayerList::Potentials => LibraryGroup::Rules,
        }
    }
}

crate::word_enum! {
    /// A list that a drawing is read by, so that a layer's copy has it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum LayerList {
        ConductorColours,
        CoreSchemes,
        ChannelPoints,
        Potentials,
    }
}

/// The cells of a row by the word of their column, as the library writes them; a figure is in the unit the program has it in.
pub type RowCells = Properties;

/// The key of a row in a list of a library.
pub type RowKey = Text<64>;

/// Where a copy in the project came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LibraryOrigin {
    pub library: LibraryId,
    /// Its key among the things of its kind there.
    pub key: RowKey,
    /// The hash of the copy as it was taken, this origin left out. A copy whose hash is another one now was edited in the project.
    pub hash: ContentHash,
}

/// What a layer says, as the project keeps it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerCopy {
    /// Default values by registry key (`symbol.coil.prefix` → `K`), tag letters with them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: Properties,
    /// What a field of a style is when no style says it, by catalogue and field.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_values: BTreeMap<StyleCatalogue, Properties>,
    /// Its styles; for one that comes with the program only the fields that are set.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub styles: StyleCatalogues,
    /// Its required fields and names of fields.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: FieldRules,
    /// The checks it switches on or off.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub checks: CheckSwitches,
    /// Its lists, each row by its key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub lists: BTreeMap<LayerList, BTreeMap<RowKey, RowCells>>,
    /// Its logo, one of the project's images, where a project says none; and the one for a print in Black.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<ImageId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo_black: Option<ImageId>,
    /// Its symbols that take the place of one below, by the key of that one.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replaces: BTreeMap<RowKey, StandIn>,
}

/// A symbol of a layer that takes the place of one below it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StandIn {
    /// Its key in its library.
    pub key: RowKey,
    /// What a project knows it by, whether the project has a copy of it or not.
    pub symbol: DefinitionId,
}

impl Library {
    /// A company's layer on `stands_on`, which says nothing yet.
    pub fn company(name: StyleName, stands_on: LibraryId) -> Library {
        Library { name, short: None, version: None, stands_on: Some(stands_on), off: BTreeSet::new(), copy: Some(LayerCopy::default()) }
    }

    /// Its name, with its version when it has one: `ISO 1`.
    pub fn named(&self) -> String {
        self.version.as_ref().map_or_else(|| self.name.to_string(), |v| format!("{} {v}", self.name))
    }

    /// Whether it was made in the project: it has no file, so what it says is changed here.
    #[must_use]
    pub fn is_own(&self) -> bool {
        self.short.is_none()
    }

    /// Each thing its copy says, by its key, in words; its groups that are off too.
    pub(crate) fn things(&self) -> BTreeMap<String, String> {
        let mut out: BTreeMap<String, String> = self.off.iter().map(|g| (g.word().replace('_', " "), "off".into())).collect();
        let Some(copy) = &self.copy else { return out };
        out.extend(copy.values.clone());
        for (c, fields) in &copy.field_values {
            out.extend(fields.iter().map(|(f, v)| (format!("{c} {f}"), v.clone())));
        }
        for (c, styles) in &copy.styles {
            for (id, r) in styles {
                let name = r.name.as_ref().map_or_else(|| id.text(), ToString::to_string);
                let said: Vec<String> = r.body.entries().iter().map(|(k, v)| format!("{k} {v}")).collect();
                out.insert(format!("{c} \"{name}\""), format!("({})", said.join(", ")));
            }
        }
        for (f, r) in &copy.fields {
            let required = r.required.map(|r| if r { "required" } else { "not required" }.to_string());
            let prints = r.prints.map(|p| if p { "prints" } else { "does not print" }.to_string());
            let said: Vec<String> = [required, r.name.as_ref().map(|n| format!("\"{n}\"")), prints].into_iter().flatten().collect();
            out.insert(f.word().to_string(), if said.is_empty() { "changed".into() } else { said.join(", ") });
        }
        out.extend(copy.checks.iter().map(|(c, on)| (c.name().to_string(), if *on { "on" } else { "off" }.into())));
        for (list, rows) in &copy.lists {
            let cells = |r: &RowCells| r.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ");
            out.extend(rows.iter().map(|(k, r)| (format!("{} {k}", list.word().replace('_', " ")), format!("({})", cells(r)))));
        }
        let logos = [("logo", copy.logo), ("logo in black", copy.logo_black)];
        out.extend(logos.into_iter().filter_map(|(k, i)| Some((k.to_string(), i?.hex()))));
        out.extend(copy.replaces.iter().map(|(k, by)| (format!("symbol {k}"), format!("drawn as {}", by.key))));
        out
    }
}

impl Document {
    /// The libraries the project uses.
    #[must_use]
    pub fn libraries(&self) -> &Libraries {
        &self.libraries
    }

    /// The library picked as the project's standard; `None` in a document that has no libraries.
    #[must_use]
    pub fn standard(&self) -> Option<LibraryId> {
        self.standard
    }

    /// The layers of the project's standard, the nearest first.
    pub fn standard_layers(&self) -> impl Iterator<Item = (LibraryId, &Library)> {
        let at = |id: LibraryId| self.libraries.get(&id).map(|l| (id, l));
        std::iter::successors(self.standard.and_then(at), move |(_, l)| l.stands_on.and_then(at)).take(MAX_LAYERS)
    }

    /// The company's layer as a library: the project's standard when it was made in the project and stands on another standard. What came
    /// out of a file is only read, so a standard picked from one is none.
    #[must_use]
    pub fn company_library(&self) -> Option<(LibraryId, &Library)> {
        let id = self.standard?;
        let own = self.libraries.get(&id).filter(|l| l.is_own())?;
        // What stands on nothing is a base, and what stands on a base is a standard.
        self.libraries.get(&own.stands_on?)?.stands_on.map(|_| (id, own))
    }

    /// The standard picked from the libraries: the nearest layer that came out of a file.
    #[must_use]
    pub fn picked_standard(&self) -> Option<(LibraryId, &Library)> {
        self.standard_layers().find(|(_, l)| !l.is_own())
    }

    /// The symbol that a layer of the standard draws in the place of the symbol `key` of a layer below it, with the name of that layer: the
    /// nearest one that counts here. One that is itself replaced by a nearer layer gives way to that.
    #[must_use]
    pub fn stand_in(&self, key: &str) -> Option<(&Library, &StandIn)> {
        let mut layers: Vec<&Library> = self.standard_layers().map(|(_, l)| l).filter(|l| !l.off.contains(&LibraryGroup::Symbols)).collect();
        let mut found: Option<(&Library, &StandIn)> = None;
        // From the lowest up, so that each is asked for what stands below it.
        while let Some(l) = layers.pop() {
            let of = l.copy.as_ref().map(|c| &c.replaces);
            let named = |k: &str| of.and_then(|r| r.iter().find(|(below, _)| below.as_str() == k)).map(|(_, by)| (l, by));
            found = found.and_then(|(_, by)| named(by.key.as_str())).or_else(|| named(key)).or(found);
        }
        found
    }

    /// What the company's layer says.
    #[must_use]
    pub fn company(&self) -> Option<&LayerCopy> {
        self.company_library()?.1.copy.as_ref()
    }

    /// Makes `change` in the libraries or the standard, with the index of what the company's layer has kept right.
    pub(crate) fn change_layers(&mut self, change: impl FnOnce(&mut Document)) {
        let mut index = std::mem::take(&mut self.index);
        index.company(self.company(), Delta::Remove);
        change(self);
        index.company(self.company(), Delta::Add);
        self.index = index;
        self.libraries_changed();
    }

    pub(crate) fn company_mut(&mut self) -> Option<&mut LayerCopy> {
        let (id, _) = self.company_library()?;
        self.libraries_changed();
        self.libraries.get_mut(&id)?.copy.as_mut()
    }
}

/// The ops that give a document with no libraries the company's standard `id`, called `name`, on two layers that say nothing.
///
/// For test fixtures: a project takes its layers whole, from the libraries.
pub fn fixture(id: LibraryId, name: StyleName) -> Vec<Op> {
    let (base, standard) = (BASE, ISO);
    let add = |id, library: Library| Op::SetLibrary { id, before: None, after: Some(Box::new(library)) };
    vec![
        add(base, Library { stands_on: None, ..Library::company(crate::text!(StyleName, "Base"), base) }),
        add(standard, Library::company(crate::text!(StyleName, "ISO"), base)),
        add(id, Library::company(name, standard)),
        Op::SetStandard { before: None, after: Some(id) },
    ]
}

/// What is wrong with the libraries `of` a project whose standard is `standard`, in words.
pub(crate) fn problem(of: &Libraries, standard: Option<LibraryId>) -> Option<String> {
    let mut layers = BTreeSet::new();
    let mut next = standard;
    while let Some(id) = next {
        let Some(l) = of.get(&id) else { return Some(format!("the project's standard needs library {id}, which the project does not have")) };
        if l.copy.is_none() {
            return Some(format!("library {id} is a layer of the project's standard, and the project has no copy of it"));
        }
        if !layers.insert(id) {
            return Some(format!("library {id} stands on itself"));
        }
        next = l.stands_on;
    }
    if layers.len() > MAX_LAYERS {
        return Some(format!("the project's standard has more than {MAX_LAYERS} layers"));
    }
    let idle = of.iter().find(|(id, l)| l.copy.is_some() && !layers.contains(id));
    idle.map(|(id, _)| format!("library {id} is no layer of the project's standard, and the project has a copy of it"))
}
