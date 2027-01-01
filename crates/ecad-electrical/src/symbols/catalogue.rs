//! The starter catalogue: the [`STARTERS`] table, made from the list of the ISO library (`ecad-iso`), and its lookups.

use super::*;
use crate::plc::points::Wiring;
use ecad_library::{Joins, contents::About};
use ecad_model::Join;
use std::sync::LazyLock;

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

/// The row of symbol `key` as the library lists it. One it does not list has its key for a name, and can't be placed.
fn row(key: StarterKey, listed: Option<&'static About>) -> Starter {
    let Some(from) = listed else {
        let (id, group) = (DefinitionId(0), SymbolFamily::Other);
        return Starter { key, name: key.word(), aliases: &[], kind: HEAD, id, group, quiet: Quiet::All, poles: &[], version: 0, is_size: false };
    };
    let quiet = match (from.may_stay_unwired, from.needs_wire.as_slice()) {
        (_, keys @ [_, ..]) => Quiet::AllBut(keys),
        (true, []) => Quiet::All,
        (false, []) => Quiet::None,
    };
    Starter {
        key,
        name: &from.name,
        aliases: &from.search,
        kind: kind_of(from.joins),
        id: DefinitionId(NUMBERED_FROM + u128::from(from.number)),
        group: from.group,
        quiet,
        poles: &from.poles,
        version: from.version,
        is_size: from.size_of.is_some(),
    }
}

/// The catalogue, in the order of [`StarterKey`]: a row for each, made from the library's list when it is first asked for. A definition ID
/// is never reused or changed once it has been on `dev`.
pub static STARTERS: LazyLock<Vec<Starter>> = LazyLock::new(|| {
    let listed: BTreeMap<&str, &'static About> = ecad_iso::symbols().iter().map(|s| (s.key.as_str(), s)).collect();
    <StarterKey as Word>::ALL.iter().map(|k| row(*k, listed.get(k.word()).copied())).collect()
});

/// The starter symbol with key `key`.
///
/// # Semantics
/// [`STARTERS`] holds one row per [`StarterKey`] in variant order, so the row is the one at the key's index.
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

/// The starter symbol `d` is, or was drawn from: a built-in symbol edited in a project is still what it was.
pub fn drawn_from(d: &Definition) -> Option<&'static Starter> {
    of_definition(d).or_else(|| starter_of_origin(d.derived_from.as_ref()?))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbol_the_library_does_not_list_has_a_row_and_is_no_other_symbol() {
        let (gone, listed) = (row(StarterKey::Coil, None), starter(StarterKey::Coil));
        assert_eq!((gone.key, gone.name, gone.library_seq()), (StarterKey::Coil, "coil", 0));
        assert!(by_symbol(gone.symbol()).is_none() && by_symbol(listed.symbol()).is_some());
    }
}
