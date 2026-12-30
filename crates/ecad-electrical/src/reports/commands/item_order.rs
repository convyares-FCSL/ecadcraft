//! The order a person gives the parts list and the purchase list (docs/design/bom.md, "An order of your own"): `bomplace`
//! moves parts to an Item number or into a group, `bomgroup` names, moves and takes away the groups.
//!
//! A part moved is one change of its own place. The others keep theirs, but where two stand so close that nothing fits
//! between: those under that heading are then spaced out again.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::bom::{BomGroup, RowPart};
use ecad_model::objects::item_order::{ItemGroup, ItemPlace, MAX_GROUP_NAME, Place};
use ecad_model::{BomGroupId, Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::request::{Reply, Request};
use crate::commands::run::{Cx, Generic, Outcome};
use crate::error::CmdError;
use crate::reports::commands::bom::Rows;
use crate::reports::kept::{ReportModels, item_order::Under};
use crate::reports::{BomRow, Group};

/// Puts parts of the parts list where you want them: at an Item number, or last in a group. The numbers follow.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomplaceParams {
    /// The row, as `bom` gives it in `row`, or a list of them. A part has one place, whichever of its rows is given.
    pub row: Rows,
    /// The Item number the first of them gets; it joins the group of the part that has the number now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<u32>,
    /// The group they go to, last in it, by its name or id; `null`: none, so they wait under Not grouped, or under
    /// Consumables.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub group: Option<Option<String>>,
}

/// What `bomplace` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BomplaceReply {
    /// Whether anything changed.
    pub changed: bool,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BomplaceReply {}

/// `bomplace`: where parts stand in the parts list.
pub enum Bomplace {}
impl Request for Bomplace {
    const ID: &'static str = "bomplace";
    type Params = BomplaceParams;
    type Reply = BomplaceReply;
}

/// Names a group of the parts list, renames it, moves it among the groups, or takes it away; its parts then wait again.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BomgroupParams {
    /// The group, by its name or id; left out: a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Its name, or its new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Its place among the groups, from 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<u32>,
    /// Take it away.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delete: Option<bool>,
}

/// What `bomgroup` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BomgroupReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The group.
    #[schemars(with = "String")]
    pub group: BomGroupId,
    /// What was done, in words.
    pub message: String,
}

impl Reply for BomgroupReply {}

/// `bomgroup`: a group of the parts list.
pub enum Bomgroup {}
impl Request for Bomgroup {
    const ID: &'static str = "bomgroup";
    type Params = BomgroupParams;
    type Reply = BomgroupReply;
}

/// The group `text` names.
fn group_of(doc: &Document, text: &str) -> Result<BomGroupId, CmdError> {
    let text = text.trim();
    let named = |(id, g): &(&BomGroupId, &ItemGroup)| id.hex() == text || g.name.to_lowercase() == text.to_lowercase();
    doc.bom_groups().iter().find(named).map(|(id, _)| *id).ok_or_else(|| {
        CmdError::not_found("Group", format!("The parts list has no group called {text}. Name it first: bomgroup {{\"name\":\"{text}\"}}."))
    })
}

/// The op that puts `part` at `to` (`None`: it waits), when that is a change.
fn place(doc: &Document, part: &RowPart, to: Option<ItemPlace>) -> Option<Op> {
    let before = doc.bom_places().get(part);
    (before != to.as_ref()).then(|| Op::SetBomPlace { part: Box::new(part.clone()), before: before.cloned().map(Box::new), after: to.map(Box::new) })
}

/// The ops that keep the places of the rows `of` holds for when `change` makes each another part of the list (a part number
/// typed, a unit changed). A part that has a place already keeps its own.
pub(crate) fn follow(cx: &mut Cx<'_>, of: impl Fn(&BomRow) -> bool, change: impl Fn(&mut BomRow)) -> Vec<Op> {
    if cx.doc.bom_places().is_empty() {
        return Vec::new();
    }
    let doc = cx.doc;
    let mut ops: BTreeMap<RowPart, Op> = BTreeMap::new();
    for mut r in cx.derived.reports(doc).bom_with(Group::Part, false).into_iter().filter(of) {
        let Some(from) = r.id.as_ref().map(|id| id.part.clone()) else { continue };
        change(&mut r);
        let Some(to) = r.row_id(BomGroup::Project).map(|id| id.part) else { continue };
        let Some(at) = doc.bom_places().get(&from) else { continue };
        if from != to && !doc.bom_places().contains_key(&to) && !ops.contains_key(&to) {
            ops.extend(place(doc, &from, None).map(|op| (from, op)));
            ops.extend(place(doc, &to, Some(at.clone())).map(|op| (to, op)));
        }
    }
    ops.into_values().collect()
}

/// What a move does.
struct Moved {
    ops: Vec<Op>,
    message: String,
}

/// Moves `parts` where `p` says.
fn plan(
    doc: &Document, models: &ReportModels, parts: &BTreeSet<RowPart>, item: Option<u32>, group: Option<Option<String>>,
) -> Result<Moved, CmdError> {
    let rows = models.in_own_order();
    let part = |r: &BomRow| r.id.as_ref().map(|id| id.part.clone());
    let is_moved = |r: &BomRow| r.id.as_ref().is_some_and(|id| parts.contains(&id.part));
    let (moved, rest): (Vec<_>, Vec<_>) = rows.iter().partition(|(.., r)| is_moved(r));
    if moved.len() < parts.len() {
        return Err(CmdError::not_found("BOM row", "The BOM has no such row now. Take `row` from the row as `bom` gives it."));
    }
    let who = match moved.as_slice() {
        [(.., one)] => one.name(),
        several => format!("{} parts", several.len()),
    };
    // Where they go: the heading, and how many of those left under it stand before them.
    let (under, before, said) = match (item, group) {
        (Some(_), Some(_)) => return Err(CmdError::input("Give `item` or `group`, not both.")),
        (None, None) => return Err(CmdError::input("Give `item`, the number it gets, or `group`, where it goes.")),
        (None, Some(None)) => {
            let ops = moved.iter().filter_map(|(.., r)| place(doc, &part(r)?, None)).collect();
            return Ok(Moved { ops, message: format!("{who}: in no group.") });
        }
        (None, Some(Some(name))) => {
            let id = group_of(doc, &name)?;
            let g = doc.bom_groups().get(&id).ok_or_else(|| CmdError::not_found("Group", "The parts list has no such group."))?;
            (Under::Group(g.at.clone(), id), usize::MAX, format!("{who}: in {}.", g.name))
        }
        (Some(0), None) => return Err(CmdError::input("Items are numbered from 1.")),
        (Some(n), None) => {
            let at = (n as usize).min(rows.len() + 1 - moved.len()) - 1;
            let there = rows.get(at).map(|(u, ..)| u.clone()).unwrap_or(Under::NotGrouped);
            let first = rest.iter().take_while(|(u, ..)| *u < there).count();
            (there, at.saturating_sub(first), format!("{who}: item {}.", at + 1))
        }
    };
    if let Some((.., r)) = moved.iter().find(|(.., r)| under.group().is_none() && r.consumable() != (under == Under::Consumables)) {
        return Err(CmdError::refused(if r.consumable() {
            format!("{} is a consumable: it waits under Consumables, or stands in a group you named.", r.name())
        } else {
            format!("{} is not a consumable. Tick Consumable on it, or put it in a group you named.", r.name())
        }));
    }
    let beside: Vec<&(Under, Place, BomRow)> = rest.into_iter().filter(|(u, ..)| *u == under).collect();
    let before = before.min(beside.len());
    let next_to = |i: Option<usize>| i.and_then(|i| beside.get(i)).map(|(_, at, _)| at);
    let to = |at: Place| Some(ItemPlace { group: under.group(), at });
    let unmoved = |(r, at): (&BomRow, Place)| place(doc, &part(r)?, to(at));
    let ops = match Place::several(next_to(before.checked_sub(1)), next_to(Some(before)), moved.len()) {
        // They stand there already.
        _ if moved.iter().all(|(u, ..)| *u == under) && stands(&rows, &moved, &beside, before) => Vec::new(),
        Some(places) => moved.iter().map(|(.., r)| r).zip(places).filter_map(unmoved).collect(),
        None => {
            let mut all: Vec<&BomRow> = beside.iter().map(|(.., r)| r).collect();
            all.splice(before..before, moved.iter().map(|(.., r)| r));
            let places = Place::spread(all.len());
            all.into_iter().zip(places).filter_map(unmoved).collect()
        }
    };
    Ok(Moved { ops, message: said })
}

/// Whether `moved` stand together, `before` of those `beside` them ahead of them, as they are now.
fn stands(rows: &[(Under, Place, BomRow)], moved: &[&(Under, Place, BomRow)], beside: &[&(Under, Place, BomRow)], before: usize) -> bool {
    let Some(first) = moved.first().and_then(|(.., r)| r.items.first()).copied() else { return true };
    let together = moved.iter().enumerate().all(|(i, (.., r))| r.items.first() == Some(&(first + i)));
    let ahead = beside.iter().filter(|(.., r)| r.items.first().is_some_and(|n| *n < first)).count();
    // A part that waits takes a place only by a move.
    together && ahead == before && rows.len() >= first
}

impl Generic for Bomplace {
    const TITLE: &'static str = "Move in the Parts List";

    fn run(p: BomplaceParams, cx: &mut Cx<'_>) -> Result<Outcome<BomplaceReply>, CmdError> {
        let parts: BTreeSet<RowPart> = p.row.each().into_iter().map(|id| id.part).collect();
        let models = cx.derived.reports(cx.doc);
        let Moved { ops, message } = plan(cx.doc, models, &parts, p.item, p.group)?;
        let reply = BomplaceReply { changed: !ops.is_empty(), message };
        Ok(Outcome::edit_if_any("Move in the parts list", ops, reply).echo_message())
    }
}

impl Generic for Bomgroup {
    const TITLE: &'static str = "Group of the Parts List";

    fn run(p: BomgroupParams, cx: &mut Cx<'_>) -> Result<Outcome<BomgroupReply>, CmdError> {
        let doc = cx.doc;
        let of = p.group.as_deref().map(|g| group_of(doc, g)).transpose()?;
        let name = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
        if let Some((_, g)) = name.and_then(|n| doc.bom_groups().iter().find(|(id, g)| Some(**id) != of && g.name.to_lowercase() == n.to_lowercase()))
        {
            return Err(CmdError::refused(format!("The parts list has a group called {} already.", g.name)));
        }
        let name = name
            .map(|n| n.parse().map_err(|_| CmdError::refused(format!("The name of a group is one line of at most {MAX_GROUP_NAME} characters."))))
            .transpose()?;
        let mut order: Vec<(&Place, BomGroupId)> = doc.bom_groups().iter().map(|(id, g)| (&g.at, *id)).collect();
        order.sort();
        let Some(id) = of else {
            let Some(name) = name else { return Err(CmdError::input("Give the group a name.")) };
            let at = Place::between(order.last().map(|(at, _)| *at), None).or_else(|| Place::spread(1).pop());
            let Some(at) = at else { return Err(CmdError::refused("The group has no place among the others.")) };
            let id: BomGroupId = cx.ids.fresh();
            let message = format!("Group {name} made.");
            let op = Op::SetBomGroup { id, before: None, after: Some(Box::new(ItemGroup { name, at })) };
            return Ok(Outcome::edit("Add group", vec![op], BomgroupReply { changed: true, group: id, message }).echo_message());
        };
        let Some(before) = doc.bom_groups().get(&id).cloned() else {
            return Err(CmdError::not_found("Group", "The parts list has no such group."));
        };
        let set = |id: BomGroupId, before: ItemGroup, after: Option<ItemGroup>| Op::SetBomGroup {
            id,
            before: Some(Box::new(before)),
            after: after.map(Box::new),
        };
        if p.delete == Some(true) {
            let of_it = doc.bom_places().iter().filter(|(_, p)| p.group == Some(id));
            let mut ops: Vec<Op> = of_it.filter_map(|(part, _)| place(doc, part, None)).collect();
            let message = format!("Group {} taken away; its parts wait again.", before.name);
            ops.push(set(id, before, None));
            return Ok(Outcome::edit("Take group away", ops, BomgroupReply { changed: true, group: id, message }).echo_message());
        }
        let mut after = before.clone();
        after.name = name.unwrap_or(after.name);
        // The groups as they stand once it has moved, those whose place changes with their new one.
        let mut ops: BTreeMap<BomGroupId, Op> = BTreeMap::new();
        if let Some(to) = p.to {
            order.retain(|(_, g)| *g != id);
            let i = (to.max(1) as usize - 1).min(order.len());
            let at = |i: Option<usize>| i.and_then(|i| order.get(i)).map(|(at, _)| *at);
            let (a, b) = (at(i.checked_sub(1)), at(Some(i)));
            // Left where it is when it stands there.
            if !(a.is_none_or(|a| *a < before.at) && b.is_none_or(|b| before.at < *b)) {
                if let Some(at) = Place::between(a, b) {
                    after.at = at;
                } else {
                    let mut all: Vec<BomGroupId> = order.iter().map(|(_, g)| *g).collect();
                    all.insert(i, id);
                    for (g, at) in all.iter().zip(Place::spread(all.len())) {
                        if *g == id {
                            after.at = at;
                        } else if let Some(was) = doc.bom_groups().get(g) {
                            ops.insert(*g, set(*g, was.clone(), Some(ItemGroup { at, ..was.clone() })));
                        }
                    }
                }
            }
        }
        let message = format!("Group {}.", after.name);
        if after != before {
            ops.insert(id, set(id, before, Some(after)));
        }
        let reply = BomgroupReply { changed: !ops.is_empty(), group: id, message };
        Ok(Outcome::edit_if_any("Change group", ops.into_values().collect(), reply).echo_message())
    }
}
