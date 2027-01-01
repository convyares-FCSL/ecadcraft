//! The starter catalogue: the [`STARTERS`] table, made from the files of the built-in ISO library (`ecad-library`), and its lookups.

use super::*;
use crate::plc::points::Wiring;
use ecad_library::{ISO, Joins, Symbol};
use ecad_model::Join;

/// The base of the fixed definition IDs; a symbol's is this and the number in its file.
const NUMBERED_FROM: u128 = 0x0000_ecad_0018_5ea1_0000_0000_0001_0000;

const HEAD: Kind = Kind::Fixed { exclusive: true };

const fn kind_of(joins: Joins) -> Kind {
    match joins {
        Joins::Device => HEAD,
        Joins::Part => Kind::Fixed { exclusive: false },
        Joins::Closes => Kind::Contact { make: true },
        Joins::Opens => Kind::Contact { make: false },
        Joins::ChangesOver => Kind::ChangeOver,
        Joins::Terminal => Kind::TerminalBlock,
        Joins::SlotTerminal => Kind::SlotTerminal,
        Joins::ChannelDi => Kind::Channel(Wiring::Di),
        Joins::ChannelDq => Kind::Channel(Wiring::Dq),
        Joins::ChannelAi => Kind::Channel(Wiring::Ai),
        Joins::ChannelAo => Kind::Channel(Wiring::Ao),
        Joins::ChannelRtd => Kind::Channel(Wiring::Rtd),
        Joins::ChannelThermocouple => Kind::Channel(Wiring::Thermocouple),
        Joins::ChannelIol => Kind::Channel(Wiring::Iol),
        Joins::Nothing => Kind::Tagless,
        Joins::Socket => Kind::ConnectorHalf { side: Side::Socket },
        Joins::Plug => Kind::ConnectorHalf { side: Side::Plug },
        Joins::BothHalves => Kind::ConnectorHalf { side: Side::Both },
        Joins::Cable => Kind::CableMark,
    }
}

/// The row of symbol `key`, whose file is `from`.
const fn row(key: StarterKey, from: &'static Symbol) -> Starter {
    let quiet = match from.unwired {
        ecad_library::Unwired::None => Quiet::None,
        ecad_library::Unwired::All => Quiet::All,
        ecad_library::Unwired::AllBut(keys) => Quiet::AllBut(keys),
    };
    // A number has 32 bits, so nothing is lost.
    let id = DefinitionId(NUMBERED_FROM + from.number as u128);
    Starter { key, name: from.name, aliases: from.search, kind: kind_of(from.joins), id, group: from.group, quiet, poles: from.poles, from }
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}

const KEYS: &[StarterKey] = <StarterKey as Word>::ALL;

/// A row for every [`StarterKey`], in variant order. A key with no file, or a file with no key, stops the build.
static ROWS: [Starter; KEYS.len()] = {
    assert!(ISO.symbols.len() == KEYS.len(), "one file of library/iso per StarterKey");
    const FIRST: Starter = row(StarterKey::Coil, &ISO.symbols[0]);
    let mut rows = [FIRST; KEYS.len()];
    let mut i = 0;
    while i < KEYS.len() {
        let mut at = 0;
        while !same(ISO.symbols[at].key, <StarterKey as Word>::WORDS[i]) {
            at += 1;
            assert!(at < ISO.symbols.len(), "a StarterKey has no file in library/iso");
        }
        rows[i] = row(KEYS[i], &ISO.symbols[at]);
        i += 1;
    }
    rows
};

/// The catalogue, in the order of [`StarterKey`]. A definition ID is never
/// reused or changed once it has been on `dev`.
pub const STARTERS: &[Starter] = &ROWS;

/// The starter symbol with key `key`.
///
/// # Semantics
/// [`STARTERS`] holds one row per [`StarterKey`] in variant order, made so when the crate
/// compiles, so the row is the one at the key's index.
pub fn starter(key: StarterKey) -> &'static Starter {
    &STARTERS[key as usize]
}

/// The starter symbol a key word names (case-insensitive, trimmed): for a word someone typed or a
/// file holds. Code that knows which starter it means uses [`starter`] with its [`StarterKey`].
pub fn by_key(key: &str) -> Option<&'static Starter> {
    <StarterKey as ecad_model::Word>::parse(key).map(starter)
}

/// The starter symbol an identity names: one of [`STARTER_LIBRARY`]'s fixed IDs.
pub fn by_symbol(id: ecad_model::naming::prefix::SymbolId) -> Option<&'static Starter> {
    if id.library != STARTER_LIBRARY {
        return None;
    }
    STARTERS.iter().find(|s| s.id == id.definition)
}

/// The symbol a name names: a starter's word, else the key of a project symbol the project holds.
/// Input stays by name; what is stored is the identity.
pub fn symbol_named(doc: &Document, name: &str) -> Option<ecad_model::naming::prefix::SymbolId> {
    match by_key(name) {
        Some(s) => Some(s.symbol()),
        None => super::project::project_by_key(doc, name).map(|v| v.symbol()),
    }
}

/// The starter symbol an embedded definition was made from, by its origin.
pub fn of_definition(d: &Definition) -> Option<&'static Starter> {
    let o = d.origin.as_ref()?;
    if o.library != STARTER_LIBRARY {
        return None;
    }
    STARTERS.iter().find(|s| s.id == o.definition)
}

/// The part of definition `d`'s graphics its symbol draws on a page: all of it, but of a PLC channel cell or a slot's
/// terminal its edge alone, the first of them: its slot draws the rest ([`crate::plc::draw`]).
pub fn on_page(d: &Definition) -> &[ecad_model::Graphic] {
    let is_cell = of_definition(d).is_some_and(|s| s.kind == Kind::SlotTerminal || super::cells::cell_shape(s.key).is_some());
    d.graphics.get(..1).filter(|_| is_cell).unwrap_or(&d.graphics)
}

/// The project's embedded copy of `s` as this catalogue builds it, found by origin: library,
/// definition **and content hash**, so a project holding an older version of a
/// starter embeds the current one beside it for new placements.
pub fn embedded(doc: &Document, s: &Starter) -> Option<DefinitionId> {
    let hash = s.definition().ok()?.origin.as_ref()?.content_hash;
    doc.definitions()
        .iter()
        .find(|(_, d)| d.origin.as_ref().is_some_and(|o| o.library == STARTER_LIBRARY && o.definition == s.id && o.content_hash == hash))
        .map(|(id, _)| *id)
}

/// The definition ID of starter `s` in `doc`, embedding it in `ops` when it is not yet there.
///
/// # Errors
/// The starter's definition could not be built.
pub fn definition_for(doc: &Document, ids: &mut ecad_model::IdAllocator, s: &Starter, ops: &mut Vec<Op>) -> Result<DefinitionId, crate::CmdError> {
    if let Some(d) = embedded(doc, s) {
        return Ok(d);
    }
    let made = ops.iter().find_map(|o| {
        let Op::EmbedDefinition { id, definition } = o else { return None };
        of_definition(definition).is_some_and(|x| x.key == s.key).then_some(*id)
    });
    if let Some(d) = made {
        return Ok(d);
    }
    let d: DefinitionId = ids.fresh();
    ops.push(Op::EmbedDefinition { id: d, definition: s.definition()?.clone() });
    Ok(d)
}

/// The kind of a stored definition: its starter's, except that a connector half embedded before
/// Is the exclusive head it was then.
/// A project symbol: an edited starter keeps its starter's kind; any
/// other is a device of its own (`join: device`) or part of a named device (`join: part`), with
/// fixed labels.
pub fn kind_of_definition(d: &Definition) -> Option<Kind> {
    if is_project_symbol(d) {
        if let Some(k) = d.derived_from.as_ref().and_then(|o| starter_of_origin(o)).map(|s| s.kind) {
            return Some(k);
        }
        return Some(Kind::Fixed { exclusive: join_of(d) != Join::Part });
    }
    if crate::cables::cable_marks::is_wide_screen(d) {
        return Some(Kind::CableMark);
    }
    let s = of_definition(d)?;
    Some(match s.kind {
        Kind::ConnectorHalf { .. } if !is_mating(d) => HEAD,
        k @ (Kind::Contact { .. }
        | Kind::TerminalBlock
        | Kind::Channel(_)
        | Kind::SlotTerminal
        | Kind::ChangeOver
        | Kind::Fixed { .. }
        | Kind::Tagless
        | Kind::CableMark
        | Kind::ConnectorHalf { .. }) => k,
    })
}

pub(crate) fn is_fuse_bank(s: &Starter) -> bool {
    s.key.fuse_bank_ways().is_some()
}
