//! A symbol taken from a library that a person opened: the project's own copy of it.
//!
//! # Semantics
//! - A copy is a symbol of the project ([`super::project`]) whose origin names the library and the symbol there. It is placed, edited and
//!   searched as the project's other symbols are. Once it is edited, its origin is the project's, and [`Definition::derived_from`] keeps
//!   the library's.
//! - **A project has one copy** of a symbol ([`held`]): placing it again, from a newer library too, takes what the project has.
//! - Its identity is made from the library's ID and the symbol's number there ([`identity`]), so two branches that place one symbol have the
//!   same one.
//! - **A symbol that replaces a built-in one** is drawn where that one is asked for ([`super::drawn`]), while its layer counts.
//! - What the project's standard draws under a key of the program has that key in the project too, so the code knows what it is
//!   ([`super::catalogue::of_definition`]). Any other has a key of its own: the library's, or with a number behind it where that one is taken.
//!
//! Excluded: which libraries a computer offers, and reading them (`ecad-engine`).

use ecad_library::Joins;
use ecad_library::contents::{About, Symbol};
use ecad_model::{Definition, DefinitionId, Document, Join, LibraryId, Origin, PartRole};

use super::project::{PROJECT_SYMBOLS, Version, free_key, key_from, keyed, newest, of_program, part_of_kind};
use super::{Kind, Starter};
use crate::CmdError;

/// What symbol `number` of `library` is known by in a project: FNV-1a over the two.
#[must_use]
pub fn identity(library: LibraryId, number: u32) -> DefinitionId {
    let bytes = library.0.to_be_bytes().into_iter().chain(number.to_be_bytes());
    let sum = bytes
        .fold(0x6c62_272e_07bb_0142_62b8_2175_6295_c58d_u128, |h, b| (h ^ u128::from(b)).wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b));
    DefinitionId(sum)
}

/// Why a symbol that joins so can't be placed from a library beside the project's standard yet; `None` when it can. What the standard itself
/// draws for a key of the program is placed as that one is.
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

/// The built-in symbol that `about` is to the code: the one with its key, where it joins a device in the same way.
#[must_use]
pub fn stands_as(about: &About) -> Option<&'static Starter> {
    let same = |a: Kind, b: Kind| a == b || matches!((a, b), (Kind::Fixed { .. }, Kind::Fixed { .. }));
    super::catalogue::by_key(&about.key).filter(|s| same(super::catalogue::kind_of(about.joins), s.kind))
}

/// The built-in symbol that symbol `id` of a library, `about`, is in `doc`: its standard draws that key with it.
#[must_use]
pub fn in_the_standard(doc: &Document, id: DefinitionId, about: &About) -> Option<&'static Starter> {
    stands_as(about).filter(|s| super::drawn::stand_in(doc, s).is_some_and(|(_, by)| by.symbol == id))
}

/// The library that a symbol of the project came from, when it was taken from one; also where it has been edited since.
#[must_use]
pub fn library_of(d: &Definition) -> Option<LibraryId> {
    let from = |o: &Option<Origin>| o.as_ref().map(|o| o.library).filter(|l| *l != PROJECT_SYMBOLS && !of_program(*l));
    from(&d.origin).or_else(|| from(&d.derived_from))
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
        d.part_role = part_of_kind(super::catalogue::kind_of(about.joins));
    }
    Ok(d)
}

/// The project's copy of the symbol `about` of `library`, which is `described` in a list, to be embedded. What the project's standard draws
/// for a key has that key ([`in_the_standard`]); any other symbol has one that is free.
///
/// # Errors
/// It can't be placed from a library ([`not_placed`]), or what it says of itself can't be used.
pub fn copy(doc: &Document, library: LibraryId, about: &About, described: &Definition) -> Result<Definition, CmdError> {
    if let Some(why) = super::panel_side::not_on_a_page(described) {
        return Err(CmdError::refused(why));
    }
    if in_the_standard(doc, identity(library, about.number), about).is_some() {
        return standing(library, about, described);
    }
    if let Some(why) = not_placed(about.joins) {
        return Err(CmdError::refused(why));
    }
    from_library(library, about, described, &free_key(doc, &about.key))
}

/// The symbol `about` of `library` as the standard of a project draws it in the place of one of the program's: with its key there, which for
/// the same thing is the program's ([`stands_as`]). No project is asked, so it is made once for all.
///
/// # Errors
/// What it says of itself can't be used.
pub fn standing(library: LibraryId, about: &About, described: &Definition) -> Result<Definition, CmdError> {
    let key = stands_as(about).map_or_else(|| key_from(&about.key), |s| s.key.to_string());
    from_library(library, about, described, &key)
}

fn not_ready(name: &str, e: &CmdError) -> CmdError {
    CmdError::refused(format!("The symbol {name} could not be prepared ({e})."))
}

/// The copy of `about`, with `key`. This alone says where a symbol taken from a library came from.
fn from_library(library: LibraryId, about: &About, described: &Definition, key: &str) -> Result<Definition, CmdError> {
    let mut d = described.clone();
    let content_hash = ecad_model::ContentHash([0; 32]);
    d.origin = Some(Origin { library, definition: identity(library, about.number), library_seq: about.version, content_hash });
    keyed(&mut d, key).map_err(|e| not_ready(&about.name, &e))?;
    Ok(d)
}
