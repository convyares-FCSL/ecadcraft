//! The potentials table's own edits: `renamepotential` (the row, and the continuation arrows that carry its name: wires
//! name it by its id; a merge into another row moves its wires, in one transaction),
//! and the rule `wiresettings` follows when a row goes.
//!
//! Excludes: the table's other columns, which `wiresettings` writes ([`super::nets`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::{Node, name_key, wiring};
use ecad_model::naming::text::Text;
use ecad_model::objects::wire::{NumberKind, WireNumber};
use ecad_model::{Aid, Document, Op, PotentialId, ProjectSettings, Route, RouteId, Wire, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::wires::followed::PotentialRewired;

/// The wires carrying potential `id`, in ID order.
pub(crate) fn wires_on(doc: &Document, id: PotentialId) -> Vec<WireId> {
    doc.wires().iter().filter(|(_, w)| w.potential == Some(id)).map(|(id, _)| *id).collect()
}

/// The ops moving the wires of potential `from` to `to`.
fn move_wires(doc: &Document, from: PotentialId, to: PotentialId) -> Vec<Op> {
    wires_on(doc, from)
        .into_iter()
        .filter_map(|id| {
            let before = doc.wires().get(&id)?;
            Some(Op::ModifyWire { id, before: before.clone(), after: Wire { potential: Some(to), ..before.clone() } })
        })
        .collect()
}

/// The lines that keep potential `id` for the wire they will carry, in ID order.
fn lines_on(doc: &Document, id: PotentialId) -> impl Iterator<Item = (RouteId, &Route)> {
    doc.routes().iter().filter(move |(_, r)| r.potential == Some(id)).map(|(id, r)| (*id, r))
}

/// The ops moving the lines that keep potential `from` to `to`.
fn move_lines(doc: &Document, from: PotentialId, to: PotentialId) -> Vec<Op> {
    let moved = |r: &Route| Route { potential: Some(to), ..r.clone() };
    lines_on(doc, from).map(|(id, r)| Op::ModifyRoute { id, before: r.clone(), after: moved(r) }).collect()
}

/// The number prefix of potential `row` once it is called `to`: one made from the name follows it (`24V-` becomes
/// `24VDC-`); any other is a person's, and stays. So does one that would be too long.
fn renamed_prefix(row: &wiring::PotentialDef, to: &str) -> Option<wiring::NumberPrefix> {
    let after = row.prefix.as_ref().and_then(|p| p.as_str().strip_prefix(row.name.as_str())).filter(|rest| matches!(*rest, "" | "-"))?;
    wiring::NumberPrefix::new(&format!("{to}{after}")).ok()
}

/// The ops that give the automatic numbers made from `row`'s sequence its new name `to`, with `prefix` as its prefix (none:
/// it keeps the one it has), and how many wires read another number then. A number another wire has already is not given
/// twice: the next free one is. A number that would be too long stays as it is.
fn renumbered(doc: &Document, row: &wiring::PotentialDef, to: &wiring::PotentialName, prefix: Option<&str>) -> (Vec<Op>, usize) {
    let conn = doc.connectivity();
    let old = row.prefix.as_ref().map(|p| p.as_str());
    // Each number once, as every wire of a net has it.
    let mut now: BTreeMap<&str, Text<{ wiring::MAX_VALUE_CHARS }>> = BTreeMap::new();
    let mut highest: BTreeMap<String, u64> = BTreeMap::new();
    let of_row = |w: &'_ Wire| matches!(&w.number, Some(WireNumber { kind: NumberKind::AutoFrom(p), .. }) if *p == row.name);
    let numbers: BTreeSet<&str> = doc.wires().values().filter(|w| of_row(w)).filter_map(Wire::number_text).collect();
    let mut taken = Vec::new();
    for number in numbers {
        let Some(rest) = old.zip(prefix).and_then(|(old, _)| number.strip_prefix(old)) else { continue };
        let new = format!("{}{rest}", prefix.unwrap_or_default());
        if let Some((scope, n)) = wiring::sequence_of(&new) {
            let top = highest.entry(scope.to_string()).or_insert(0);
            *top = n.max(*top);
            if new != number && conn.nets_numbered(&new).next().is_some() {
                taken.push((number, scope.to_string()));
                continue;
            }
        }
        if let Ok(new) = Text::new(&new) {
            now.insert(number, new);
        }
    }
    for (number, scope) in taken {
        let n = highest.get(&scope).copied().unwrap_or(0).saturating_add(1).max(conn.next_in(&scope));
        if let Ok(new) = Text::new(&wiring::format_in(doc, &scope, n)) {
            now.insert(number, new);
        }
        highest.insert(scope, n);
    }
    let mut changed = 0;
    let mut ops = Vec::new();
    for (id, w) in doc.wires().iter().filter(|(_, w)| of_row(w)) {
        let Some(was) = &w.number else { continue };
        let text = now.get(was.text.as_str()).unwrap_or(&was.text).clone();
        changed += usize::from(text != was.text);
        let number = WireNumber { text, kind: NumberKind::AutoFrom(to.clone()) };
        ops.push(Op::ModifyWire { id: *id, before: w.clone(), after: Wire { number: Some(number), ..w.clone() } });
    }
    (ops, changed)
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
        .map_err(|e| CmdError::refused(format!("Reference arrows named {from} cannot take the name {to}. Nothing was changed. {e}")))?;
    let name = named.continuation_name();
    Ok(arrows
        .into_iter()
        .filter_map(|id| {
            let before @ Aid::Continuation { caption, direction, link, .. } = doc.aids().get(&id)? else { return None };
            let after = Aid::Continuation { name: name.cloned(), caption: caption.clone(), direction: *direction, link: *link };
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
    pub merged: bool,
    /// How many continuation arrows took the new name.
    pub arrows: usize,
    /// Whether their net joined the one of the arrows that had the name (a merge only).
    pub joined: bool,
    /// How many wires have another number, as theirs was made from the old name.
    pub numbers: usize,
}

/// Rename potential `from` to `to`: its row and the continuation arrows that carry its name (wires name
/// it by its id). A number prefix made from the name follows it, and the automatic numbers of its sequence with it; a
/// number typed by a person stays as typed. A `to` already in the table is a merge, refused unless `merge`: the row of `to` stays, the row of
/// `from` goes, its wires and arrows move to `to`, and a wire type, colour or size `to` has none of comes with them.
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
        .ok_or_else(|| CmdError::not_found("potential", format!("No potential {}.", from.trim())))?;
    let to = wiring::valid_value("potential", Some(to.trim()))
        .map_err(|e| CmdError::refused(e.to_string()))?
        .ok_or(CmdError::input("Give the new name in `to`."))?;
    let old = rows.get(at).map(|p| p.name.to_string()).unwrap_or_default();
    if old == to.as_str() {
        return Ok(Renamed { ops: Vec::new(), wires: 0, merged: false, arrows: 0, joined: false, numbers: 0 });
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
    let prefix = rows.get(at).filter(|_| into.is_none()).and_then(|row| renamed_prefix(row, &to));
    match into {
        Some(_) => {
            let gone = after.wiring.potentials.remove(at);
            // What the row that stays says nothing of its wire, it takes from the other.
            if let Some(row) = after.wiring.potentials.iter_mut().find(|p| p.name.as_str().eq_ignore_ascii_case(to.as_str())) {
                row.wire_type = row.wire_type.take().or(gone.wire_type);
                row.colours = row.colours.take().or(gone.colours);
                row.smallest_size = row.smallest_size.or(gone.smallest_size);
            }
        }
        None => {
            if let Some(row) = after.wiring.potentials.get_mut(at) {
                row.name = to.clone();
                row.prefix = prefix.clone().or(row.prefix.take());
            }
        }
    }
    let mut ops = vec![Op::SetProjectSettings { before: settings.clone(), after }];
    ops.extend(arrow_ops);
    // A plain rename changes the row and its arrows.
    let Some(into) = into.and_then(|i| rows.get(i)).map(|p| p.id) else {
        let (more, numbers) = rows.get(at).map(|row| renumbered(doc, row, &to, prefix.as_ref().map(|p| p.as_str()))).unwrap_or_default();
        ops.extend(more);
        return Ok(Renamed { ops, wires: 0, merged: false, arrows, joined, numbers });
    };
    let from_id = rows.get(at).map(|p| p.id).ok_or_else(|| CmdError::not_found("potential", format!("No potential {}.", from.trim())))?;
    if joined {
        merge_sense(doc, &old, from_id, &to, into)?;
    }
    let wires = move_wires(doc, from_id, into);
    let count = wires.len();
    ops.extend(wires);
    ops.extend(move_lines(doc, from_id, into));
    Ok(Renamed { ops, wires: count, merged: true, arrows, joined, numbers: 0 })
}

/// Refuses a table that leaves out a row something still carries.
///
/// # Errors
/// A row left out that wires still carry, in words.
pub(crate) fn removed_rows(doc: &Document, after: &ProjectSettings) -> Result<(), CmdError> {
    let kept = |id: PotentialId| after.wiring.by_id(id).is_some();
    for gone in doc.settings().wiring.potentials.iter().filter(|p| !kept(p.id)) {
        let on = wires_on(doc, gone.id).len();
        if on > 0 {
            let wires = if on == 1 { "1 wire".to_string() } else { format!("{on} wires") };
            return Err(CmdError::refused(format!("{} is on {wires}. Rename it into another potential, or set those wires first.", gone.name)));
        }
        let on = lines_on(doc, gone.id).count();
        if on > 0 {
            let lines = if on == 1 { "1 line".to_string() } else { format!("{on} lines") };
            return Err(CmdError::refused(format!(
                "{} is on {lines} with a free end. Rename it into another potential, or set those lines first.",
                gone.name
            )));
        }
    }
    Ok(())
}

/// Renames a potential: its row in the potentials table, which its wires follow, and every
/// continuation arrow with its name, in one transaction. A number prefix made from its name follows it, and its wires'
/// automatic numbers with it (`24V-07` becomes `24VDC-07`); typed numbers stay. A new name already in the table merges the two:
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
    /// Whether it was folded into an existing potential.
    pub merged: bool,
    /// How many continuation arrows took the new name.
    pub arrows: usize,
    /// How many wires have another number, as theirs was made from the old name.
    pub numbers: usize,
    /// What the change of a potential's wire does to the wires that take it, for each potential (empty: no wire changes).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rewired: Vec<PotentialRewired>,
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
        let mut said = Vec::new();
        if done.arrows > 0 {
            let joined = if done.joined { ", and their net is joined to the one of the arrows that had it" } else { "" };
            said.push(format!("{} reference arrow{plural} renamed to {}{joined}.", done.arrows, p.to.trim()));
        }
        if done.numbers > 0 {
            let (wires, have) = if done.numbers == 1 { ("wire", "has") } else { ("wires", "have") };
            said.push(format!("{} {wires} {have} the new name in the wire number. Mark the real ones again if they are made.", done.numbers));
        }
        let reply = RenamepotentialReply {
            changed: !done.ops.is_empty(),
            potential: p.to.trim().to_string(),
            wires: done.wires,
            merged: done.merged,
            arrows: done.arrows,
            numbers: done.numbers,
            rewired: Vec::new(),
        };
        let rewiring = done.ops.iter().find_map(|op| match op {
            Op::SetProjectSettings { after, .. } => cx.derived.before_rewiring(cx.doc, after),
            _ => None,
        });
        let label = if done.merged {
            format!("Merge potential {} into {}", p.from.trim(), p.to.trim())
        } else {
            format!("Rename potential {} to {}", p.from.trim(), p.to.trim())
        };
        let answer = move |doc: &Document| RenamepotentialReply { rewired: rewiring.map(|r| r.rewired(doc)).unwrap_or_default(), ..reply };
        Ok(Outcome::edit_then(label, done.ops, answer).echo((!said.is_empty()).then(|| said.join(" "))))
    }
}

/// The potential named `name` (case does not matter): its row's id, and when the table has no such row yet the op
/// adding one in the same transaction (its numbers prefixed `<name>-`, as a potential outside the table was numbered;
/// its kind and voltage as the name says them; its id made from the name, [`wiring::WiringSettings::new_potential_id`]).
///
/// # Errors
/// A name that does not read as a potential.
pub(crate) fn potential_ref(doc: &Document, name: &str) -> Result<(PotentialId, Option<Op>), CmdError> {
    let settings = doc.settings();
    if let Some(p) = settings.wiring.potential(name) {
        return Ok((p.id, None));
    }
    let mut after = settings.clone();
    let row = new_row(&after.wiring, name, None)?;
    let id = row.id;
    after.wiring.potentials.push(row);
    Ok((id, Some(Op::SetProjectSettings { before: settings.clone(), after })))
}

/// The row of a new potential named `name`: of `kind`, or of the one its name says where that is left out.
///
/// # Errors
/// A name that does not read as a potential.
fn new_row(table: &wiring::WiringSettings, name: &str, kind: Option<wiring::PotentialKind>) -> Result<wiring::PotentialDef, CmdError> {
    let pname = wiring::valid_value("potential", Some(name.trim()))
        .map_err(|e| CmdError::refused(e.to_string()))?
        .ok_or(CmdError::input("a potential needs a name"))?;
    let prefix = wiring::valid_value("prefix", Some(&format!("{pname}-"))).ok().flatten();
    let said = ecad_model::connectivity::potential_names::said_by(pname.as_str());
    let kind = kind.or(said.kind);
    Ok(wiring::PotentialDef {
        id: table.new_potential_id(pname.as_str()),
        name: pname,
        prefix,
        numbered: true,
        // The voltage the name says goes with the kind it says.
        supply: said.supply.filter(|_| kind == said.kind),
        follows_incoming: kind == Some(wiring::PotentialKind::Pen),
        checked: true,
        name_at_ends: false,
        kind,
        fed_by: None,
        protected_at: None,
        wire_type: None,
        colours: None,
        smallest_size: None,
        look: Default::default(),
        test_pulse: None,
        description: None,
    })
}

/// The op that adds the potentials `rows` to the table, each of its kind; `None` with none to add.
///
/// # Errors
/// A name that does not read as a potential, or that a potential has already.
pub fn add(doc: &Document, rows: &[(&str, wiring::PotentialKind)]) -> Result<Option<Op>, CmdError> {
    let before = doc.settings();
    let mut after = before.clone();
    for (name, kind) in rows {
        if let Some(p) = after.wiring.potential(name) {
            return Err(CmdError::refused(format!("There is a potential {} already.", p.name)));
        }
        let row = new_row(&after.wiring, name, Some(*kind))?;
        after.wiring.potentials.push(row);
    }
    Ok((!rows.is_empty()).then(|| Op::SetProjectSettings { before: before.clone(), after }))
}
