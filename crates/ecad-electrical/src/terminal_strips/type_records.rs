//! The terminal types a project keeps: a copy of each type that its strips use, with the library it came from.
//!
//! # Semantics
//! - [`follow`], a pass of every edit and merge, keeps them in step with the strips. A type that a strip or the project's strip parts come to
//!   name is copied in the same step, and the copy of one that nothing names any longer goes. So undo takes one step, and a type changed back
//!   leaves nothing behind.
//! - A copy that was edited in the project stays when nothing names it: the library can't give it back.
//! - Only the types that the edit puts on a strip or takes off one are looked at, and who uses one is looked up.
//! - The copy says what the project's terminals are ([`super::terminal_blocks::types`]): their levels, what is joined inside, names and symbol.
//!
//! Excluded: which type a terminal is ([`super::items`]), and reading a library (`ecad-library`).

use std::collections::{BTreeMap, BTreeSet};

use ecad_library::contents::TerminalType as Row;
use ecad_model::naming::text::{Text, TextError};
use ecad_model::objects::devices::{TerminalStrip, TerminalTypeRef};
use ecad_model::objects::styles::terminal::{TERMINAL_TYPE_KEY, TerminalType};
use ecad_model::objects::styles::{StyleBody, StyleName};
use ecad_model::{Device, DeviceId, Document, ObjectRef, Op, StyleCatalogue, StyleLayer, StyleRecord};

use super::terminal_blocks::{BlockType, row_of, type_ref};

/// Row `row` of a library as a project keeps it, its whole terminal drawn by `symbol`.
fn body(row: &Row, symbol: ecad_model::naming::prefix::SymbolId) -> Result<TerminalType, TextError> {
    let word = |t: &str| if t.is_empty() { Ok(None) } else { Text::new(t).map(Some) };
    Ok(TerminalType {
        short_name: word(&row.short_name)?,
        code: word(&row.code)?,
        symbol: Some(symbol),
        levels: row.levels.iter().map(|l| Text::new(l)).collect::<Result<_, _>>()?,
        decks: row.decks,
        bridged: row.bridged.clone(),
        breaks: row.breaks,
        pe_level: row.pe_level,
        order: row.order,
        rated_current: None,
        rated_voltage: None,
        wire_sizes: row.wire_sizes,
    })
}

/// What a project keeps of the program's type `t` when it is first used; `None` for a type that is not the program's.
pub fn record(t: &BlockType) -> Option<StyleRecord> {
    of_program(type_ref(t))
}

/// What a project keeps of type `r` of the program.
fn of_program(r: TerminalTypeRef) -> Option<StyleRecord> {
    let row = row_of(r)?;
    let body = body(row, crate::symbols::catalogue::by_key(&row.symbol.as_ref()?.key)?.symbol()).ok()?;
    let record = StyleRecord { name: StyleName::new(&row.name).ok(), ..StyleRecord::new("", StyleBody::TerminalType(body)) };
    crate::libraries::style_from(ecad_library::ISO, &row.key, record)
}

/// The types `d` names.
fn types_of(d: &Device) -> BTreeSet<TerminalTypeRef> {
    d.device_type.as_strip().map(TerminalStrip::types).unwrap_or_default()
}

/// The ops that bring the project's terminal types in step with its strips: `ops` are done on `doc`, and `next` are still to be.
pub(crate) fn follow(doc: &Document, ops: &[Op], next: &[Op]) -> Vec<Op> {
    let mut named: BTreeSet<TerminalTypeRef> = BTreeSet::new();
    // The strips as they will be.
    let mut later: BTreeMap<DeviceId, BTreeSet<TerminalTypeRef>> = BTreeMap::new();
    for op in ops.iter().chain(next) {
        match op {
            Op::CreateDevice { device, .. } | Op::DeleteDevice { device, .. } => named.extend(types_of(device)),
            Op::ModifyDevice { before, after, .. } if before.device_type != after.device_type => {
                named.extend(types_of(before));
                named.extend(types_of(after));
            }
            Op::SetProjectSettings { before, after } => named.extend(before.strips.types().chain(after.strips.types())),
            // One that a merge takes away may still be used on this side.
            Op::SetStyle { catalogue: StyleCatalogue::TerminalType, id, .. } => named.extend(TerminalTypeRef::of_style(id)),
            _ => {}
        }
    }
    if named.is_empty() {
        return Vec::new();
    }
    for op in next {
        if let Op::ModifyDevice { id, after, .. } = op {
            later.insert(*id, types_of(after));
        }
    }
    let used = |t: TerminalTypeRef| {
        let by = |o| if let ObjectRef::Device(d) = o { later.get(&d).is_none_or(|types| types.contains(&t)) } else { true };
        later.values().any(|types| types.contains(&t))
            || doc.settings().strips.types().any(|x| x == t)
            || doc.style_users(TERMINAL_TYPE_KEY, &t.style().text()).any(by)
    };
    let change = |t: TerminalTypeRef| {
        let before = doc.terminal_type_record(t).cloned();
        let after = match (&before, used(t)) {
            (None, true) => Some(of_program(t)?),
            (Some(r), false) if crate::libraries::style_edited(r) == Some(false) => None,
            _ => return None,
        };
        Some(Op::SetStyle { layer: StyleLayer::Project, catalogue: StyleCatalogue::TerminalType, id: t.style(), before, after })
    };
    named.into_iter().filter_map(change).collect()
}

/// The sizes of wire a clamp of type `r` takes, as the project's copy says.
pub(crate) fn wire_sizes(doc: &Document, r: TerminalTypeRef) -> Option<ecad_model::objects::wire_range::WireRange> {
    match &doc.terminal_type_record(r)?.body {
        StyleBody::TerminalType(t) => t.wire_sizes,
        _ => None,
    }
}
