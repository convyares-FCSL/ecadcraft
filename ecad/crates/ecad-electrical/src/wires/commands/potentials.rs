//! The potentials table's own edits: `renamepotential` (the row, and the continuation arrows that carry its name: wires
//! and wire types name it by its id; a merge into another row moves its wires and its wire type, in one transaction),
//! and the rule `wiresettings` follows when a row goes.
//!
//! Excludes: the table's other columns, which `wiresettings` writes ([`super::nets`]).

use ecad_model::connectivity::{Node, name_key, wiring};
use ecad_model::objects::styles::StyleRef;
use ecad_model::{Aid, Document, Op, PotentialId, ProjectSettings, Wire, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::styles::commands::styles::{FieldInput, StyleEdit, plan_style};

/// The wires carrying potential `id`, in ID order.
pub(crate) fn wires_on(doc: &Document, id: PotentialId) -> Vec<WireId> {
    doc.wires().iter().filter(|(_, w)| w.potential == Some(id)).map(|(id, _)| *id).collect()
}

/// The ops moving the wires of potential `from` to `to`.
fn move_wires(doc: &Document, from: PotentialId, to: PotentialId) -> Result<Vec<Op>, CmdError> {
    Ok(wires_on(doc, from)
        .into_iter()
        .filter_map(|id| {
            let before = doc.wires().get(&id)?;
            Some(Op::ModifyWire { id, before: before.clone(), after: Wire { potential: Some(to), ..before.clone() } })
        })
        .collect())
}

/// The wire type that names potential `id`, if any.
fn wire_type_of(doc: &Document, id: PotentialId) -> Option<StyleRef> {
    crate::styles::wire::WireDraws::new(doc).for_potential(id).cloned()
}

/// The ops setting the potential that wire type `id` names (`None`: clearing it), and its name.
fn retype(doc: &Document, id: &StyleRef, to: Option<&str>) -> Result<(Vec<Op>, String), CmdError> {
    let cat = &crate::styles::wire::CATALOGUE;
    let value = match to {
        Some(t) => FieldInput::Value(t.to_string()),
        None => FieldInput::Clear,
    };
    let edit = StyleEdit { id: Some(id.text()), fields: vec![("potential".into(), value)], ..StyleEdit::default() };
    // A field edit allocates no ID.
    let plan = plan_style(doc, &mut ecad_model::IdAllocator::seeded(0), cat, edit)?;
    Ok((plan.ops, ecad_model::registry::styles::name(doc, cat, id)))
}

/// The ops giving the arrows named after potential `from` the name `to`, on every page.
///
/// # Errors
/// A `to` no arrow can be named.
fn rename_arrows(doc: &Document, from: &str, to: &str) -> Result<Vec<Op>, CmdError> {
    let arrows = doc.continuations_named(&name_key(from));
    if arrows.is_empty() {
        return Ok(Vec::new());
    }
    let named = crate::wires::continuation_aid(to, None)
        .map_err(|e| CmdError::refused(format!("Continuation arrows named {from} cannot take the name {to}. Nothing was changed. {e}")))?;
    let name = named.continuation_name();
    Ok(arrows
        .into_iter()
        .filter_map(|id| {
            let before @ Aid::Continuation { caption, .. } = doc.aids().get(&id)? else { return None };
            let after = Aid::Continuation { name: name.cloned(), caption: caption.clone() };
            (*before != after).then(|| Op::ModifyAid { id, before: before.clone(), after })
        })
        .collect())
}

/// Whether giving the arrows named `from` the name `to` joins their net to another one: arrows of that name are on a
/// net of their own.
fn joins_arrows(doc: &Document, from: &str, to: &str) -> bool {
    let (from, to) = (name_key(from), name_key(to));
    if from == to || doc.continuations_named(&from).is_empty() || doc.continuations_named(&to).is_empty() {
        return false;
    }
    let net = |key: String| doc.connectivity().net_of(&Node::Name(key));
    let (a, b) = (net(from), net(to));
    a.is_none() || a != b
}

/// Refuse a merge of potential `from` (row `from_id`) into `to` (row `into`) that joins two arrow nets which carry
/// different potentials once merged, or have different numbers fixed by hand.
fn merge_sense(doc: &Document, from: &str, from_id: PotentialId, to: &str, into: PotentialId) -> Result<(), CmdError> {
    let conn = doc.connectivity();
    let net = |name: &str| conn.net_of(&Node::Name(name_key(name))).and_then(|k| conn.net(k));
    let (Some(a), Some(b)) = (net(from), net(to)) else { return Ok(()) };
    let carried = |n| wiring::net_potential(doc, n).id.map(|id| if id == from_id { into } else { id });
    if let (Some(x), Some(y)) = (carried(a), carried(b))
        && x != y
    {
        let name = |id| doc.settings().wiring.potential_name(id);
        return Err(CmdError::refused(format!(
            "The arrows named {from} and {to} are on nets that carry {} and {}; joining them would short them. {}",
            name(x),
            name(y),
            super::connect_points::SHORT_WAY_OUT
        )));
    }
    if wiring::net_fixed(a) && wiring::net_fixed(b) {
        let (x, y) = (wiring::net_number(doc, a).unwrap_or_default(), wiring::net_number(doc, b).unwrap_or_default());
        if x != y {
            return Err(CmdError::refused(format!(
                "The arrows named {from} and {to} are on nets with fixed wire numbers of their own ({x} and {y}). {}",
                super::connect_points::FIXED_WAY_OUT
            )));
        }
    }
    Ok(())
}

/// What renaming a potential records and says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Renamed {
    pub ops: Vec<Op>,
    pub wires: usize,
    pub wire_type: Option<String>,
    pub merged: bool,
    /// How many continuation arrows took the new name.
    pub arrows: usize,
    /// Whether their net joined the one of the arrows that had the name (a merge only).
    pub joined: bool,
}

/// Rename potential `from` to `to`: its row and the continuation arrows that carry its name (wires and wire types name
/// it by its id). A `to` already in the table is a merge, refused unless `merge`: the row of `to` stays, the row of
/// `from` goes, and its wires, wire type and arrows move to `to`.
///
/// # Errors
/// No potential `from`, a name that does not read (or that its arrows cannot have), a merge not asked for or one that
/// joins two nets that cannot be one, or a new name that another net's arrows have.
pub(crate) fn rename(doc: &Document, from: &str, to: &str, merge: bool) -> Result<Renamed, CmdError> {
    let settings = doc.settings();
    let rows = &settings.wiring.potentials;
    let at = rows
        .iter()
        .position(|p| p.name.as_str().eq_ignore_ascii_case(from.trim()))
        .ok_or_else(|| CmdError::refused(format!("No potential {}.", from.trim())))?;
    let to = wiring::valid_value("potential", Some(to.trim()))
        .map_err(|e| CmdError::refused(e.to_string()))?
        .ok_or(CmdError::input("Give the new name in `to`."))?;
    let old = rows.get(at).map(|p| p.name.to_string()).unwrap_or_default();
    if old == to.as_str() {
        return Ok(Renamed { ops: Vec::new(), wires: 0, wire_type: None, merged: false, arrows: 0, joined: false });
    }
    let into = rows.iter().position(|p| p.name.as_str().eq_ignore_ascii_case(to.as_str())).filter(|i| *i != at);
    if into.is_some() && !merge {
        return Err(CmdError::refused(format!("{to} is a potential already. Merge {old} into it? Give `merge: true`.")));
    }
    let arrow_ops = rename_arrows(doc, &old, &to)?;
    let (arrows, joined) = (arrow_ops.len(), joins_arrows(doc, &old, &to));
    if joined && into.is_none() {
        return Err(CmdError::refused(format!(
            "Other continuation arrows are named {to} already: renaming {old} would join their net to it. Nothing was changed. Rename those \
             arrows first, or choose another name."
        )));
    }
    let mut after: ProjectSettings = settings.clone();
    match into {
        Some(_) => {
            after.wiring.potentials.remove(at);
        }
        None => {
            if let Some(row) = after.wiring.potentials.get_mut(at) {
                row.name = to.clone();
                // A PEN renamed to a plain earth is at 0 V.
                row.follows_incoming &= !crate::wires::incoming::is_earth(&row.name, row.kind);
            }
        }
    }
    let mut ops = vec![Op::SetProjectSettings { before: settings.clone(), after }];
    ops.extend(arrow_ops);
    // A plain rename changes the row and its arrows.
    let Some(into) = into.and_then(|i| rows.get(i)).map(|p| p.id) else {
        return Ok(Renamed { ops, wires: 0, wire_type: None, merged: false, arrows, joined });
    };
    let from_id = rows.get(at).map(|p| p.id).ok_or_else(|| CmdError::refused(format!("No potential {}.", from.trim())))?;
    if joined {
        merge_sense(doc, &old, from_id, &to, into)?;
    }
    let wires = move_wires(doc, from_id, into)?;
    let count = wires.len();
    ops.extend(wires);
    let mut wire_type = None;
    if let Some(id) = wire_type_of(doc, from_id) {
        // One type per potential: on a merge into a potential that has its own, this one names none.
        let keep = wire_type_of(doc, into).is_none();
        let (more, name) = retype(doc, &id, keep.then(|| into.hex()).as_deref())?;
        if !more.is_empty() {
            wire_type = Some(name);
        }
        ops.extend(more);
    }
    Ok(Renamed { ops, wires: count, wire_type, merged: true, arrows, joined })
}

/// What `wiresettings` adds when its table leaves rows out: the ops clearing the wire types that named
/// them, and their names.
///
/// # Errors
/// A row left out that wires still carry, in words.
pub(crate) fn removed_rows(doc: &Document, after: &ProjectSettings) -> Result<(Vec<Op>, Vec<String>), CmdError> {
    let kept = |id: PotentialId| after.wiring.by_id(id).is_some();
    let mut ops = Vec::new();
    let mut types = Vec::new();
    for gone in doc.settings().wiring.potentials.iter().filter(|p| !kept(p.id)) {
        let on = wires_on(doc, gone.id).len();
        if on > 0 {
            let wires = if on == 1 { "1 wire".to_string() } else { format!("{on} wires") };
            return Err(CmdError::refused(format!("{} is on {wires}. Rename it into another potential, or set those wires first.", gone.name)));
        }
        if let Some(id) = wire_type_of(doc, gone.id) {
            let (more, name) = retype(doc, &id, None)?;
            if !more.is_empty() {
                types.push(name);
            }
            ops.extend(more);
        }
    }
    Ok((ops, types))
}

/// Renames a potential: its row in the potentials table, which its wires and wire type follow, and every
/// continuation arrow with its name, in one transaction. A new name already in the table merges the two:
/// refused unless `merge` is true; the existing row stays, and arrows of the two names become one net. A new
/// name that only another net's arrows have is refused: it would join the two nets.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RenamepotentialParams {
    /// The potential's name now (`24V`).
    pub from: String,
    /// Its new name (`24VDC`).
    pub to: String,
    /// Fold it into a potential already called `to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub merge: Option<bool>,
}

/// What `renamepotential` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RenamepotentialReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The potential's name now.
    pub potential: String,
    /// How many wires changed.
    pub wires: usize,
    /// The wire type that changed with it (none: no wire type names it).
    pub wire_type: Option<String>,
    /// Whether it was folded into an existing potential.
    pub merged: bool,
    /// How many continuation arrows took the new name.
    pub arrows: usize,
}
impl Reply for RenamepotentialReply {}

/// `renamepotential`: rename or merge a potential.
pub enum Renamepotential {}
impl Request for Renamepotential {
    const ID: &'static str = "renamepotential";
    type Params = RenamepotentialParams;
    type Reply = RenamepotentialReply;
}

impl Generic for Renamepotential {
    const TITLE: &'static str = "Rename Potential";

    fn run(p: RenamepotentialParams, cx: &mut Cx<'_>) -> Result<Outcome<RenamepotentialReply>, CmdError> {
        let done = rename(cx.doc, &p.from, &p.to, p.merge.unwrap_or(false))?;
        let plural = if done.arrows == 1 { "" } else { "s" };
        let said = (done.arrows > 0).then(|| {
            let joined = if done.joined { ", and their net is joined to the one of the arrows that had it" } else { "" };
            format!("{} continuation arrow{plural} renamed to {}{joined}.", done.arrows, p.to.trim())
        });
        let reply = RenamepotentialReply {
            changed: !done.ops.is_empty(),
            potential: p.to.trim().to_string(),
            wires: done.wires,
            wire_type: done.wire_type,
            merged: done.merged,
            arrows: done.arrows,
        };
        let label = if done.merged {
            format!("Merge potential {} into {}", p.from.trim(), p.to.trim())
        } else {
            format!("Rename potential {} to {}", p.from.trim(), p.to.trim())
        };
        Ok(Outcome::edit_if_any(label, done.ops, reply).echo(said))
    }
}

/// The potential named `name` (case does not matter): its row's id, and when the table has no such row yet the op
/// adding one in the same transaction (its numbers prefixed `<name>-`, as a potential outside the table was numbered;
/// its id made from the name, [`wiring::WiringSettings::new_potential_id`]).
///
/// # Errors
/// A name that does not read as a potential.
pub(crate) fn potential_ref(doc: &Document, name: &str) -> Result<(PotentialId, Option<Op>), CmdError> {
    let settings = doc.settings();
    if let Some(p) = settings.wiring.potential(name) {
        return Ok((p.id, None));
    }
    let pname = wiring::valid_value("potential", Some(name.trim()))
        .map_err(|e| CmdError::refused(e.to_string()))?
        .ok_or(CmdError::input("a potential needs a name"))?;
    let id = settings.wiring.new_potential_id(pname.as_str());
    let prefix = wiring::valid_value("prefix", Some(&format!("{pname}-"))).ok().flatten();
    let mut after = settings.clone();
    after.wiring.potentials.push(wiring::PotentialDef {
        id,
        name: pname,
        prefix,
        numbered: true,
        supply: None,
        follows_incoming: false,
        checked: true,
        kind: None,
        fed_by: None,
        description: None,
    });
    Ok((id, Some(Op::SetProjectSettings { before: settings.clone(), after })))
}
