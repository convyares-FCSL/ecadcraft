//! A symbol taken from a library that a person opened: the project's own copy of it.
//!
//! # Semantics
//! - A copy is a symbol of the project ([`super::project`]) whose origin names the library and the symbol there. It is placed, edited and
//!   searched as the project's other symbols are. Once it is edited, its origin is the project's, and [`Definition::derived_from`] keeps
//!   the library's.
//! - **A project has one copy** of a symbol ([`held`]): placing it again, from a newer library too, takes what the project has.
//! - Its identity is made from the library's ID and the symbol's number there ([`identity`]), so two branches that place one symbol have the
//!   same one.
//! - **A symbol that replaces a built-in one** is placed where that one is asked for ([`stands_in`]), while its layer counts.
//! - It has a key of its own in the project: the library's, or with a number behind it where that one is taken.
//!
//! Excluded: which libraries a computer offers, and reading them (`ecad-engine`).

use ecad_library::Joins;
use ecad_library::contents::{About, Symbol};
use ecad_model::{Definition, DefinitionId, Document, Join, Library, LibraryId, Origin, PartRole, StandIn};

use super::Kind;
use super::project::{MAX_KEY, PROJECT_SYMBOLS, Version, newest, of_program, project_by_key};
use crate::CmdError;

/// What symbol `number` of `library` is known by in a project: FNV-1a over the two.
#[must_use]
pub fn identity(library: LibraryId, number: u32) -> DefinitionId {
    let bytes = library.0.to_be_bytes().into_iter().chain(number.to_be_bytes());
    let sum = bytes
        .fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128, |h, b| (h ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b));
    DefinitionId(sum)
}

/// Why a symbol that joins so can't be placed from a library yet; `None` when it can.
#[must_use]
pub fn not_placed(joins: Joins) -> Option<&'static str> {
    match joins {
        Joins::Device | Joins::Part | Joins::Closes | Joins::Opens | Joins::ChangesOver => None,
        Joins::Terminal | Joins::SlotTerminal => Some("A terminal can't be placed from a library yet."),
        Joins::ChannelDi
        | Joins::ChannelDq
        | Joins::ChannelAi
        | Joins::ChannelAo
        | Joins::ChannelRtd
        | Joins::ChannelThermocouple
        | Joins::ChannelIol => Some("A PLC channel can't be placed from a library yet."),
        Joins::Socket | Joins::Plug | Joins::BothHalves => Some("A connector can't be placed from a library yet."),
        Joins::Cable | Joins::Nothing => Some("A symbol that is no device can't be placed from a library yet."),
    }
}

/// The project's own copy of symbol `id` ([`identity`]), its newest version.
#[must_use]
pub fn held(doc: &Document, id: DefinitionId) -> Option<Version<'_>> {
    newest(doc, id)
}

/// The symbol that a layer of the project's standard draws in the place of the built-in symbol `key`, with that layer. A contact, a terminal
/// and a channel are numbered by the program, so nothing stands in for them.
#[must_use]
pub fn stands_in<'d>(doc: &'d Document, key: &str) -> Option<(&'d Library, &'d StandIn)> {
    super::catalogue::by_key(key).filter(|s| matches!(s.kind, Kind::Fixed { .. }))?;
    doc.stand_in(key)
}

/// The library that a symbol of the project came from, when it was taken from one; also where it has been edited since.
#[must_use]
pub fn library_of(d: &Definition) -> Option<LibraryId> {
    let from = |o: &Option<Origin>| o.as_ref().map(|o| o.library).filter(|l| *l != PROJECT_SYMBOLS && !of_program(*l));
    from(&d.origin).or_else(|| from(&d.derived_from))
}

/// How a library calls its key in a project: as it is there, a point as `_`, no longer than a project's keys are.
fn key_from(key: &str) -> String {
    key.chars().take(MAX_KEY).map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect()
}

/// A key like `key` that no other symbol goes by.
fn free_key(doc: &Document, key: &str) -> String {
    let taken = |k: &str| super::catalogue::by_key(k).is_some() || project_by_key(doc, k).is_some();
    let plain = key_from(key);
    let numbered = (2_u32..).map(|n| {
        let end = format!("_{n}");
        let start: String = plain.chars().take(MAX_KEY.saturating_sub(end.len())).collect();
        format!("{start}{end}")
    });
    std::iter::once(plain.clone()).chain(numbered).find(|k| !taken(k)).unwrap_or(plain)
}

/// `symbol` as a list shows it: its definition, with what the library says of it as the definition's own defaults.
///
/// # Errors
/// What it says of itself can't be used in a project.
pub fn described(symbol: &Symbol) -> Result<Definition, CmdError> {
    let about = &symbol.about;
    let bad = |what: &str| CmdError::refused(format!("The symbol {} can't be taken into a project: its {what} can't be used.", about.name));
    let mut d = symbol.definition.clone();
    let own = &mut d.defaults;
    own.key = Some(key_from(&about.key).parse().map_err(|_| bad("key"))?);
    own.prefix = (!about.letter.is_empty()).then(|| about.letter.parse()).transpose().map_err(|_| bad("tag letter"))?;
    own.aliases = about.search.iter().map(|w| w.parse()).collect::<Result<_, _>>().map_err(|_| bad("search words"))?;
    own.family = Some(about.group);
    own.join = Some(if about.joins == Joins::Device { Join::Device } else { Join::Part });
    if d.part_role == PartRole::Other {
        let contact = matches!(about.joins, Joins::Closes | Joins::Opens | Joins::ChangesOver);
        d.part_role = if about.joins == Joins::Device {
            PartRole::Head
        } else if contact {
            PartRole::Contact
        } else {
            PartRole::Pole
        };
    }
    Ok(d)
}

/// The project's copy of the symbol `about` of `library`, which is `described` in a list, to be embedded. This alone says where a symbol
/// taken from a library came from.
///
/// # Errors
/// It can't be placed from a library ([`not_placed`]), or what it says of itself can't be used.
pub fn copy(doc: &Document, library: LibraryId, about: &About, described: &Definition) -> Result<Definition, CmdError> {
    if let Some(why) = not_placed(about.joins).or_else(|| super::panel_side::not_on_a_page(described)) {
        return Err(CmdError::refused(why));
    }
    let bad = |e: String| CmdError::refused(format!("The symbol {} could not be prepared ({e}).", about.name));
    let mut d = described.clone();
    d.defaults.key = Some(free_key(doc, &about.key).parse().map_err(|_| bad("its key can't be used".into()))?);
    let content_hash = ecad_file::definition_hash(&d).map_err(|e| bad(e.to_string()))?;
    d.origin = Some(Origin { library, definition: identity(library, about.number), library_seq: about.version, content_hash });
    Ok(d)
}
