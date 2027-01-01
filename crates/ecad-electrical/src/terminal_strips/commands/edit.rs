//! `stripnew` and `stripposition`: a strip edited as a list of positions, as the terminal manager's table shows it. A
//! new strip needs no drawing; a position is inserted as a spare, deleted, or moved along the rail.
//!
//! # Semantics
//! - Inserting, deleting and moving **relabel** the terminals after the change, so the labels count on along the rail. What
//!   a position holds (its rating, own numbering, level labels, marker, the accessory after it, its place in a jumper bar
//!   or a part line's list) goes with its terminal, so no net changes.
//! - Several positions are inserted after or deleted in one edit, as if one after another from the highest number down.
//! - **Insert** makes room after a position and offers one more; the labels that follow without a gap count up. **Insert
//!   before** takes the number before the position where that is free, else the position's own, which then counts up too.
//! - **Delete** takes the position off: its symbols go from every page and its wires stay with an open end, as erasing
//!   them does; the labels that follow without a gap count down.
//! - **Move** takes positions to the place of another: the labels stay where they are on the rail and the terminals change
//!   places under them.
//! - **Swap** ([`super::swap`]) changes the clamps the wires of a position land on.
//! - **Demote** and **promote** ([`super::levels_apart`]) make a terminal a level of the one before it, and a level a terminal.
//! - **Type** ([`super::retype`]) makes terminals another type where they are.
//! - **New sheet** and **same sheet** choose where the strip's terminal plan, table or picture, goes on to a new sheet. The
//!   choice goes with its terminal too.
//! - A spare keeps the number or name and the type it has on the rail; a new one takes the lowest free number
//!   ([`crate::terminal_strips::strip_model::spare_positions`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{ConnectionPointId, Device, DeviceId, Document, IdAllocator, Noun, Op, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use super::accessories::WordsParam;
use super::levels_apart;
use super::retype::plan_type;
use super::swap::plan_swap;
use crate::commands::input::Said;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::accessories::{MAX_ITEMS, Spot};
use crate::terminal_strips::items;
pub(super) use crate::terminal_strips::plain_number as number;
use crate::terminal_strips::strip_model::{listed, spare_positions};
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, Counts};
use crate::terminal_strips::{MAX_POSITIONS, Offer, offer_of, parse_offer, strip_of};

/// What `stripposition` does to a position.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PositionEdit {
    /// A spare position after it (with no `at`: after the last).
    Insert,
    /// A spare position before it.
    #[serde(rename = "insert_before")]
    InsertBefore,
    /// The position goes, with its symbols; its wires stay, with an open end.
    Delete,
    /// It changes places with the position before it.
    Up,
    /// It changes places with the position after it.
    Down,
    /// It takes the place of the position `to`, and those between move up or down by one. Several go together, in rail
    /// order.
    Move,
    /// The wires on its clamp 1 land on clamp 2 and those on clamp 2 land on clamp 1. Its symbols are turned where they
    /// are, and no wire moves on the page.
    Swap,
    /// It becomes the last level of the position before it, a two-level or three-level terminal then. Its wires stay on it.
    /// Of several side by side, all become levels of the position before the first.
    Demote,
    /// Its level `level` (absent: the last) becomes a position of its own after it.
    Promote,
    /// It becomes a terminal of the type `type` where it is, with its wires.
    Type,
    /// The strip's terminal plan goes on to a new sheet at it.
    #[serde(rename = "new_sheet")]
    NewSheet,
    /// The plan no longer starts a sheet at it.
    #[serde(rename = "same_sheet")]
    SameSheet,
    /// It takes the values `user` in its user fields.
    Fields,
}

/// A strip's positions: each label with its type, and whether it is drawn.
pub(super) struct Held {
    pub(super) tag: String,
    pub(super) offer: Option<Offer>,
    pub(super) drawn: Vec<(String, &'static BlockType)>,
    pub(super) spare: Vec<(String, &'static BlockType)>,
    /// Every label, in rail order.
    pub(super) order: Vec<String>,
}

impl Held {
    /// The type of position `label`.
    pub(super) fn type_of(&self, label: &str) -> Option<&'static BlockType> {
        self.drawn.iter().chain(&self.spare).find(|(l, _)| l == label).map(|(_, t)| *t)
    }

    /// Position `label` is a `ty`, drawn or not.
    pub(super) fn set(&mut self, label: &str, ty: &'static BlockType, drawn: bool) {
        self.drawn.retain(|(l, _)| l != label);
        self.spare.retain(|(l, _)| l != label);
        if drawn { &mut self.drawn } else { &mut self.spare }.push((label.to_string(), ty));
    }

    pub(super) fn of(doc: &Document, c: DeviceId) -> Held {
        let offer = offer_of(doc, c);
        let drawn: Vec<(String, &'static BlockType)> = tt::positions(doc, c).into_iter().map(|p| (p.label, p.ty)).collect();
        let spare = strip_of(doc, c).map(|s| spares_on(s, offer.as_ref(), &drawn)).unwrap_or_default();
        Held { tag: crate::devices::tags::tag_words(doc, c), offer, drawn, spare, order: crate::terminal_strips::accessories::positions(doc, c) }
    }

    pub(super) fn is_spare(&self, label: &str) -> bool {
        self.spare.iter().any(|(l, _)| l == label)
    }

    /// The offer that gives exactly the positions there are now, drawn and spare.
    pub(super) fn counts(&self) -> Counts {
        let mut n: Counts = [0; tt::TYPE_COUNT];
        for (_, t) in self.drawn.iter().chain(&self.spare) {
            add(&mut n, t, 1);
        }
        n
    }
}

/// What is at each plain number of a strip while an edit moves them: the label a position had, or a new spare.
pub(super) struct Numbers(pub(super) BTreeMap<u32, At>);

pub(super) enum At {
    Was(String),
    New(&'static BlockType),
}

impl Numbers {
    pub(super) fn of(held: &Held) -> Numbers {
        Numbers(held.drawn.iter().chain(&held.spare).filter_map(|(l, _)| Some((number(l)?, At::Was(l.clone())))).collect())
    }

    /// The numbers after `n` that follow it with none left out.
    fn run_after(&self, n: u32) -> Vec<u32> {
        (n + 1..).take_while(|m| self.0.contains_key(m)).collect()
    }

    /// Move the run after `n` one up and put a spare of type `ty` in the room made.
    pub(super) fn insert_after(&mut self, n: u32, ty: &'static BlockType) {
        for m in self.run_after(n).into_iter().rev() {
            if let Some(x) = self.0.remove(&m) {
                self.0.insert(m + 1, x);
            }
        }
        self.0.insert(n + 1, At::New(ty));
    }

    /// Put a spare of type `ty` before `n`: on the number before it when nothing is there, else on `n`, which moves one up
    /// with the run after it.
    fn insert_before(&mut self, n: u32, ty: &'static BlockType) {
        match n.checked_sub(1) {
            Some(free) if free > 0 && !self.0.contains_key(&free) => {
                self.0.insert(free, At::New(ty));
            }
            Some(before) => self.insert_after(before, ty),
            None => {}
        }
    }

    /// Take `n` out and move the run after it one down.
    pub(super) fn take_out(&mut self, n: u32) {
        let run = self.run_after(n);
        self.0.remove(&n);
        for m in run {
            if let Some(x) = self.0.remove(&m) {
                self.0.insert(m - 1, x);
            }
        }
    }

    /// Each label that is another number now, old to new.
    pub(super) fn moved(&self) -> BTreeMap<String, String> {
        let new = |(n, x): (&u32, &At)| match x {
            At::Was(l) if *l != n.to_string() => Some((l.clone(), n.to_string())),
            _ => None,
        };
        self.0.iter().filter_map(new).collect()
    }

    /// The spares put in, by number.
    fn put_in(&self) -> Vec<(String, &'static BlockType)> {
        self.0.iter().filter_map(|(n, x)| if let At::New(t) = x { Some((n.to_string(), *t)) } else { None }).collect()
    }
}

/// The plain numbers among `labels`, highest first: what an edit does after one leaves the lower ones where they are.
pub(super) fn from_the_last(labels: &[String]) -> Vec<(u32, &str)> {
    let mut v: Vec<(u32, &str)> = labels.iter().filter_map(|l| Some((number(l)?, l.as_str()))).collect();
    v.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    v
}

pub(super) fn add(counts: &mut Counts, t: &BlockType, by: i64) {
    if let Some(n) = counts.get_mut(tt::index_of(t)) {
        *n = u32::try_from(i64::from(*n) + by).unwrap_or(0);
    }
}

fn borrowed<'a>(drawn: &'a [(String, &'static BlockType)]) -> Vec<(&'a str, &'static BlockType)> {
    drawn.iter().map(|(l, t)| (l.as_str(), *t)).collect()
}

/// The spares `offer` gives `strip`, whose drawn positions are `drawn`.
pub(super) fn spares_on(strip: &TerminalStrip, offer: Option<&Offer>, drawn: &[(String, &'static BlockType)]) -> Vec<(String, &'static BlockType)> {
    offer.map(|o| spare_positions(o, &borrowed(drawn), &listed(strip))).unwrap_or_default()
}

/// Whether `strip`, as an edit leaves it, has the spares `spares` beside its positions `drawn`. A terminal that only a jumper
/// bar keeps on the rail would take the place of one of them.
///
/// # Errors
/// It would, in words.
pub(super) fn only_these_spares(
    tag: &str, strip: &TerminalStrip, drawn: &[(String, &'static BlockType)], spares: &BTreeMap<String, &'static BlockType>,
) -> Result<(), CmdError> {
    let come = spares_on(strip, Offer::of_entries(&strip.offer).as_ref(), drawn);
    match come.into_iter().find(|(l, _)| !spares.contains_key(l)) {
        Some((l, _)) => {
            Err(CmdError::refused(format!("A jumper bar joins {tag}:{l}, and the strip has no such terminal. Take it off the bar first.")))
        }
        None => Ok(()),
    }
}

/// The labels that change when the positions `at` (in rail order) go together to the place of `to`: after it when they
/// come from before it, else before it. The labels stay where they are on the rail. `None`: no position `to`.
fn moved_to(order: &[String], at: &[String], to: &str) -> Option<BTreeMap<String, String>> {
    let target = order.iter().position(|l| l == to)?;
    let going: BTreeSet<&str> = at.iter().map(String::as_str).collect();
    if going.contains(to) {
        return Some(BTreeMap::new());
    }
    let down = order.iter().position(|l| going.contains(l.as_str())).is_some_and(|first| first < target);
    let mut after: Vec<&String> = Vec::with_capacity(order.len());
    for l in order.iter().filter(|l| !going.contains(l.as_str())) {
        if l == to && !down {
            after.extend(at);
        }
        after.push(l);
        if l == to && down {
            after.extend(at);
        }
    }
    Some(after.into_iter().zip(order).filter(|(was, now)| was != now).map(|(was, now)| (was.clone(), now.clone())).collect())
}

/// A planned position edit.
#[derive(Debug)]
pub(super) struct Plan {
    pub(super) ops: Vec<Op>,
    pub(super) label: String,
    pub(super) message: String,
    /// The position to show after it: the new, moved or following one.
    pub(super) position: Option<String>,
    pub(super) lines: Vec<String>,
}

/// What an edit changes on the rail, before the strip is numbered on.
pub(super) struct Change {
    /// Each label that is another now, old to new.
    pub(super) map: BTreeMap<String, String>,
    /// The positions that go.
    pub(super) gone: BTreeSet<String>,
    /// The positions of `gone` that are part of another now, each with that one's label after the edit: part lines for them
    /// are for that one.
    pub(super) joins: BTreeMap<String, String>,
    /// The positions whose connection points `ops` label already.
    pub(super) redrawn: BTreeSet<String>,
    /// The offer after it (`None`: as it is).
    pub(super) counts: Option<Counts>,
    /// The ops on the drawing.
    pub(super) ops: Vec<Op>,
    /// The strip its lines are told against, and as the edit leaves it, both with the labels before it.
    pub(super) was: TerminalStrip,
    pub(super) strip: TerminalStrip,
    /// The spares put in, by their new labels.
    pub(super) wanted: Vec<(String, &'static BlockType)>,
    /// The levels that become positions.
    pub(super) made: Vec<super::levels_apart::Made>,
    pub(super) label: String,
    pub(super) message: String,
    pub(super) position: Option<String>,
}

/// The whole plan of `change` on strip `c`: its terminals numbered on, and what the strip and its part lines hold by
/// position following them. `held` is the strip's positions as the change leaves them, under the labels before it.
///
/// # Errors
/// A part line only for what goes, or a gap left with too many accessories.
pub(super) fn numbered_on(doc: &Document, c: DeviceId, held: &Held, change: Change) -> Result<Plan, CmdError> {
    let Change { map, gone, joins, redrawn, counts, mut ops, was, mut strip, wanted, made, label, message, position } = change;
    let device = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Strip))?;
    let (tag, order) = (&held.tag, &held.order);
    if let Some(n) = counts {
        // Types this program has no library entry for are kept as they are.
        let unknown: Vec<_> = strip.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none()).cloned().collect();
        strip.offer = tt::count_entries(&n);
        strip.offer.extend(unknown);
    }
    let moved = |l: &String| map.get(l).cloned().unwrap_or_else(|| l.clone());
    let stay = |v: &[(String, &'static BlockType)]| -> Vec<(String, &'static BlockType)> {
        v.iter().filter(|(l, _)| !gone.contains(l)).map(|(l, t)| (moved(l), *t)).collect()
    };
    // The terminals drawn and the spares after it.
    let mut drawn = stay(&held.drawn);
    drawn.extend(made.iter().filter(|m| m.drawn).map(|m| (m.label.clone(), m.ty)));
    let mut spares: BTreeMap<String, &'static BlockType> = stay(&held.spare).into_iter().chain(wanted).collect();
    spares.extend(made.iter().filter(|m| !m.drawn).map(|m| (m.label.clone(), m.ty)));
    // The terminals relabelled.
    for p in tt::positions(doc, c) {
        if let Some(to) = map.get(&p.label).filter(|_| !redrawn.contains(&p.label)) {
            let ts: Vec<ConnectionPointId> = p.connection_points().collect();
            ops.extend(super::levels::relabel_ops(doc, &ts, &crate::devices::point_label(to)?));
        }
    }
    // The part lines that name its positions, on the strip with its accessories written out as numbered keys.
    let mut lines = Vec::new();
    let keyed = crate::reports::accessories::keyed(doc, Some(&[c]));
    let mut for_ops = Vec::new();
    let (mut named, mut lost) = (map.clone(), gone.clone());
    for (was, on) in joins {
        lost.remove(&was);
        named.insert(was, on);
    }
    let emptied = crate::reports::bom::moved_for_ops(&keyed, c, &named, &lost, &mut for_ops, &mut lines);
    if let Some(n) = emptied.first() {
        return Err(CmdError::refused(format!(
            "Part line {n} of {tag} is only for what is deleted. Remove the line or change what it is for first."
        )));
    }
    let mut after = device.clone();
    if let Some(Op::ModifyDevice { after: x, .. }) = crate::reports::accessories::fold(&keyed, for_ops)?.into_iter().next() {
        after = x;
    }
    items::relabel(&mut strip, &map, &gone);
    for m in &made {
        m.put_on(&mut strip, c)?;
    }
    items::hold_all(&mut strip, c, &spares);
    only_these_spares(tag, &strip, &drawn, &spares)?;
    let left: Vec<String> = order.iter().filter(|l| !gone.contains(*l)).map(moved).collect();
    for (i, _) in order.iter().enumerate().filter(|(_, l)| gone.contains(*l)) {
        let before = order.iter().take(i).rev().find(|l| !gone.contains(*l));
        let gap = before.map_or(Spot::Start, |b| Spot::After(moved(b))).items(&strip, &left).len();
        if gap > MAX_ITEMS {
            return Err(CmdError::refused(format!("The gap left would hold {gap} accessories; it holds at most {MAX_ITEMS}. Remove some first.")));
        }
    }
    lines.extend(items::change_lines(tag, &was, &strip, "deleted"));
    after.device_type = ecad_model::DeviceType::TerminalStrip(strip);
    if after != *device {
        ops.push(Op::ModifyDevice { id: c, before: device.clone(), after });
    }
    Ok(Plan { ops, label, message, position, lines })
}

/// The plan that gives spare `was` of strip `c` the number or name `now`, which no other terminal has.
///
/// # Errors
/// Not a strip.
pub(super) fn spare_named(doc: &Document, c: DeviceId, held: &Held, was: &str, now: &str) -> Result<Plan, CmdError> {
    let strip = strip_of(doc, c).ok_or(CmdError::NotFound(Noun::Strip))?;
    let tag = &held.tag;
    let change = Change {
        map: BTreeMap::from([(was.to_string(), now.to_string())]),
        gone: BTreeSet::new(),
        joins: BTreeMap::new(),
        redrawn: BTreeSet::new(),
        counts: None,
        ops: Vec::new(),
        was: strip.clone(),
        strip: strip.clone(),
        wanted: Vec::new(),
        made: Vec::new(),
        label: "Relabel position".into(),
        message: format!("{tag}:{was} is now {tag}:{now}."),
        position: Some(now.to_string()),
    };
    numbered_on(doc, c, held, change)
}

/// The plan that numbers the positions `at` of strip `c` on from `first` (`20`, `PE1`), in rail order.
///
/// # Errors
/// No such position, a first label with no number at its end, or a number another terminal has.
pub(super) fn counted_from(doc: &Document, c: DeviceId, held: &Held, at: &[String], first: &str) -> Result<Plan, CmdError> {
    let strip = strip_of(doc, c).ok_or(CmdError::NotFound(Noun::Strip))?;
    let (tag, order) = (&held.tag, &held.order);
    if let Some(a) = at.iter().find(|a| !order.contains(a)) {
        return Err(CmdError::refused(format!("{tag} has no position {a}.")));
    }
    let at: Vec<&String> = order.iter().filter(|o| at.contains(o)).collect();
    let name = first.trim_end_matches(|x: char| x.is_ascii_digit());
    let digits = first.strip_prefix(name).unwrap_or_default();
    let last = |n: &u32| n.checked_add(MAX_POSITIONS).is_some();
    let from: u32 = digits.parse().ok().filter(last).ok_or_else(|| {
        CmdError::refused(format!("Several terminals count on from a number: type one that ends in a number (20, PE1), not {first}."))
    })?;
    let map: BTreeMap<String, String> = at
        .iter()
        .zip(from..)
        .map(|(was, n)| ((*was).clone(), format!("{name}{n:0width$}", width = digits.len())))
        .filter(|(was, now)| was != now)
        .collect();
    for now in map.values() {
        super::levels::position_ok(now)?;
        if order.contains(now) && !at.contains(&now) {
            return Err(CmdError::refused(format!(
                "{tag} already has a position {now}, so {} cannot count on from {first}. Pick another number.",
                {
                    let was: Vec<&str> = at.iter().map(|a| a.as_str()).collect();
                    was.join(", ")
                }
            )));
        }
    }
    let now = |l: &&String| map.get(*l).unwrap_or(l).to_string();
    let after: Vec<String> = at.iter().map(now).collect();
    let was = at.iter().map(|a| a.as_str()).collect::<Vec<_>>().join(", ");
    if map.is_empty() {
        let message = format!("{tag}:{was} are numbered so already.");
        return Ok(Plan { ops: Vec::new(), label: String::new(), message, position: None, lines: Vec::new() });
    }
    let change = Change {
        map,
        gone: BTreeSet::new(),
        joins: BTreeMap::new(),
        redrawn: BTreeSet::new(),
        counts: None,
        ops: Vec::new(),
        was: strip.clone(),
        strip: strip.clone(),
        wanted: Vec::new(),
        made: Vec::new(),
        label: "Relabel positions".into(),
        message: format!("{tag}:{was} are now {tag}:{}.", after.join(", ")),
        position: after.first().cloned(),
    };
    numbered_on(doc, c, held, change)
}

/// Start a new sheet of the terminal plan at position `a` of strip `c` (`on`), or no longer.
fn plan_sheet(device: &Device, c: DeviceId, typed: &TerminalStrip, held: &Held, a: String, on: bool) -> Result<Plan, CmdError> {
    let tag = &held.tag;
    if on && held.order.first() == Some(&a) {
        return Err(CmdError::refused(format!("{tag}:{a} is the first position, so its sheet starts there already.")));
    }
    let mut strip = typed.clone();
    strip.block_mut(&a).ok_or_else(|| CmdError::refused(format!("{tag} has no position {a}.")))?.new_sheet = on;
    let words = if on { "starts a new sheet of the terminal plan" } else { "no longer starts a sheet of the terminal plan" };
    let after = Device { device_type: ecad_model::DeviceType::TerminalStrip(strip), ..device.clone() };
    let ops = if after == *device { Vec::new() } else { vec![Op::ModifyDevice { id: c, before: device.clone(), after }] };
    let label = if on { format!("New sheet at {tag}:{a}") } else { format!("No new sheet at {tag}:{a}") };
    Ok(Plan { ops, label, message: format!("{tag}:{a} {words}."), position: Some(a), lines: Vec::new() })
}

/// Set the user fields `given` of the positions `at` of strip `c`.
fn plan_fields(
    doc: &Document, device: &Device, c: DeviceId, typed: &TerminalStrip, held: &Held, at: &[String], given: &crate::user_fields::Given,
) -> Result<Plan, CmdError> {
    let tag = &held.tag;
    if at.is_empty() || given.is_empty() {
        return Err(CmdError::input("Name the positions with `at` and their values with `user`."));
    }
    let mut strip = typed.clone();
    for a in at {
        let block = strip.block_mut(a).ok_or_else(|| CmdError::refused(format!("{tag} has no position {a}.")))?;
        crate::user_fields::set_all(doc, ecad_model::objects::fields::Object::TerminalBlock, &mut block.user, given)?;
    }
    let after = Device { device_type: ecad_model::DeviceType::TerminalStrip(strip), ..device.clone() };
    let ops = if after == *device { Vec::new() } else { vec![Op::ModifyDevice { id: c, before: device.clone(), after }] };
    let what = format!("{tag}:{}", at.join(", "));
    let message = if ops.is_empty() { format!("{what} has those values already.") } else { format!("Set the user fields of {what}.") };
    Ok(Plan { ops, label: format!("User fields of {what}"), message, position: at.first().cloned(), lines: Vec::new() })
}

/// Plan `stripposition`.
///
/// # Errors
/// Not a strip, no such position, or no neighbour to change places with.
#[allow(clippy::too_many_arguments)]
fn plan_position(
    doc: &Document, ids: &mut IdAllocator, c: DeviceId, edit: PositionEdit, at: &[String], to: Option<&str>, level: Option<u32>,
    ty: Option<&'static BlockType>, user: Option<&crate::user_fields::Given>,
) -> Result<Plan, CmdError> {
    let device = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Strip))?;
    let held = Held::of(doc, c);
    let tag = held.tag.clone();
    let Some(typed) = crate::terminal_strips::strip_of(doc, c) else {
        return Err(CmdError::refused(format!("{tag} is not a terminal strip.")));
    };
    let order = &held.order;
    let at: BTreeSet<&str> = at.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).collect();
    if let Some(a) = at.iter().find(|a| !order.iter().any(|o| o == **a)) {
        return Err(CmdError::refused(format!("{tag} has no position {a}.")));
    }
    // In rail order.
    let at: Vec<String> = order.iter().filter(|o| at.contains(o.as_str())).cloned().collect();
    if ty.is_some() && !matches!(edit, PositionEdit::Insert | PositionEdit::InsertBefore | PositionEdit::Type) {
        return Err(CmdError::input("`type` goes with \"insert\", \"insert_before\" and \"type\" only."));
    }
    if to.is_some() && edit != PositionEdit::Move {
        return Err(CmdError::input("`to` goes with \"move\" only."));
    }
    if level.is_some() && edit != PositionEdit::Promote {
        return Err(CmdError::input("`level` goes with \"promote\" only."));
    }
    if user.is_some() && edit != PositionEdit::Fields {
        return Err(CmdError::input("`user` goes with \"fields\" only."));
    }
    if edit == PositionEdit::Fields {
        return plan_fields(doc, device, c, typed, &held, &at, user.unwrap_or(&crate::user_fields::Given::new()));
    }
    let here = |what: &str| match at.as_slice() {
        [a] => Ok(a.clone()),
        _ => Err(CmdError::input(format!("Name the one position to {what} with `at`."))),
    };
    if let PositionEdit::NewSheet | PositionEdit::SameSheet = edit {
        return plan_sheet(device, c, typed, &held, here("start a sheet at")?, edit == PositionEdit::NewSheet);
    }
    match edit {
        PositionEdit::Swap => return plan_swap(doc, c, device, typed, &tag, &at),
        PositionEdit::Demote | PositionEdit::Promote | PositionEdit::Type if at.is_empty() => {
            return Err(CmdError::input("Name the position to change with `at`."));
        }
        PositionEdit::Demote => return levels_apart::plan_demote(doc, ids, c, typed, held, &at),
        PositionEdit::Promote => return levels_apart::plan_promote(doc, ids, c, typed, held, &at, level),
        PositionEdit::Type => {
            let ty = ty.ok_or(CmdError::input("Name the terminal type with `type`."))?;
            return plan_type(doc, ids, c, typed, held, &at, ty);
        }
        _ => {}
    }
    let index = |l: &str| order.iter().position(|o| o == l);
    // Old label to new label, and the position that goes.
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut gone: BTreeSet<String> = BTreeSet::new();
    let mut counts: Option<Counts> = None;
    let mut ops = Vec::new();
    let mut wanted: Vec<(String, &'static BlockType)> = Vec::new();
    let (label, message, position) = match edit {
        PositionEdit::Insert | PositionEdit::InsertBefore => {
            let type_at = |a: &str| ty.or_else(|| held.type_of(a)).unwrap_or_else(tt::feedthrough);
            let mut numbers = Numbers::of(&held);
            let before = edit == PositionEdit::InsertBefore;
            if at.is_empty() {
                if before {
                    return Err(CmdError::input("Name the position to insert before with `at`."));
                }
                // After the last: the first number free.
                let new = (1..=MAX_POSITIONS).find(|m| !numbers.0.contains_key(m)).ok_or(CmdError::refused("No number is free."))?;
                numbers.0.insert(new, At::New(type_at(order.last().map_or("", String::as_str))));
            }
            if let Some(a) = at.iter().find(|a| number(a).is_none()) {
                return Err(CmdError::refused(format!(
                    "{tag}:{a} is not a plain number, so a spare cannot be numbered {} it. Insert one after a number, then type the name you want.",
                    if before { "before" } else { "after" }
                )));
            }
            for (n, a) in from_the_last(&at) {
                if before {
                    numbers.insert_before(n, type_at(a));
                } else {
                    numbers.insert_after(n, type_at(a));
                }
            }
            map = numbers.moved();
            wanted = numbers.put_in();
            let mut n = held.counts();
            for (_, ty) in &wanted {
                add(&mut n, ty, 1);
            }
            if n.iter().sum::<u32>() > MAX_POSITIONS {
                return Err(CmdError::refused(format!("A strip offers at most {MAX_POSITIONS} positions, of every type together.")));
            }
            counts = Some(n);
            let first = wanted.first().map(|(l, _)| l.clone());
            match wanted.as_slice() {
                [(new, ty)] => (format!("Insert position {tag}:{new}"), format!("Inserted {tag}:{new}, a spare {}.", ty.name.to_lowercase()), first),
                many => {
                    let labels = many.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>().join(", ");
                    (format!("Insert {} positions on {tag}", many.len()), format!("Inserted {} spares on {tag}: {labels}.", many.len()), first)
                }
            }
        }
        PositionEdit::Up | PositionEdit::Down => {
            let a = here("move")?;
            let i = index(&a).unwrap_or(0);
            let b = if edit == PositionEdit::Up { i.checked_sub(1) } else { i.checked_add(1) }.and_then(|j| order.get(j)).ok_or_else(|| {
                CmdError::refused(format!("{tag}:{a} is already the {} position.", if edit == PositionEdit::Up { "first" } else { "last" }))
            })?;
            if held.is_spare(&a) && held.is_spare(b) {
                return Err(CmdError::refused(format!("{tag}:{a} and {tag}:{b} are both spare, so there is nothing to move.")));
            }
            map.insert(a.clone(), b.clone());
            map.insert(b.clone(), a.clone());
            (format!("Move position {tag}:{a}"), format!("{tag}:{a} is now {tag}:{b}, and {tag}:{b} is {tag}:{a}."), Some(b.clone()))
        }
        PositionEdit::Move => {
            let to = to.map(str::trim).ok_or(CmdError::input("Name the position whose place it takes with `to`."))?;
            if at.is_empty() {
                return Err(CmdError::input("Name the position to move with `at`."));
            }
            map = moved_to(order, &at, to).ok_or_else(|| CmdError::refused(format!("{tag} has no position {to}.")))?;
            if map.is_empty() {
                return Err(CmdError::refused(format!("{tag}:{} is there already.", at.join(", "))));
            }
            if map.keys().all(|l| held.is_spare(l)) {
                return Err(CmdError::refused(format!(
                    "The positions of {tag} from {} to {to} are all spare, so there is nothing to move.",
                    at.join(", ")
                )));
            }
            let now: Vec<&str> = at.iter().map(|a| map.get(a).unwrap_or(a).as_str()).collect();
            let what = if at.len() == 1 { "position" } else { "positions" };
            let is = if at.len() == 1 { "is" } else { "are" };
            let message = format!("{tag}:{} {is} now {tag}:{}. The terminals between are numbered on along the rail.", at.join(", "), now.join(", "));
            (format!("Move {what} {tag}:{}", at.join(", ")), message, now.first().map(ToString::to_string))
        }
        PositionEdit::Delete => {
            let (Some(first), Some(last)) = (at.first(), at.last()) else {
                return Err(CmdError::input("Name the position to delete with `at`."));
            };
            // Its place in the offer goes too: the offer becomes the positions left. A strip with no offer keeps none.
            if held.offer.is_some() {
                let mut n = held.counts();
                for a in &at {
                    add(&mut n, held.type_of(a).unwrap_or_else(tt::feedthrough), -1);
                }
                counts = Some(n);
            }
            let mut numbers = Numbers::of(&held);
            for (n, _) in from_the_last(&at) {
                numbers.take_out(n);
            }
            map = numbers.moved();
            gone.extend(at.iter().cloned());
            let before = index(first).and_then(|i| i.checked_sub(1)).and_then(|i| order.get(i));
            let points: BTreeSet<ConnectionPointId> =
                tt::positions(doc, c).iter().filter(|p| gone.contains(&p.label)).flat_map(tt::Position::connection_points).collect();
            let open: usize = points.iter().map(|t| doc.routes_at(*t).count()).sum();
            let (off, pages) = remove_points(doc, c, &points);
            ops.extend(off);
            // The position that takes its place, else the next one, else the one before it.
            let follows = map.values().any(|n| n == first).then(|| first.clone());
            let next = index(last).and_then(|i| order.get(i + 1)).cloned();
            let labels = at.join(", ");
            let mut words = format!("Deleted {tag}:{labels}.");
            let its = if at.len() == 1 { "Its" } else { "Their" };
            // The table does not show the drawing, so the pages that lose a symbol are named.
            match pages.as_slice() {
                [] => {}
                [page] if at.len() == 1 => words.push_str(&format!(" Its symbol is off page {page} too.")),
                [page] => words.push_str(&format!(" Their symbols are off page {page} too.")),
                many => words.push_str(&format!(" {its} symbols are off pages {} too.", many.join(", "))),
            }
            match open {
                0 => {}
                1 => words.push_str(" The wire end on the terminal stays, open; Checks lists it."),
                n => words
                    .push_str(&format!(" The {n} wire ends on the terminal{} stay, open; Checks lists them.", if at.len() == 1 { "" } else { "s" })),
            }
            let what = if at.len() == 1 { "position" } else { "positions" };
            (format!("Delete {what} {tag}:{labels}"), words, follows.or(next).or_else(|| before.cloned()))
        }
        // Planned above: each has a plan of its own.
        _ => return Err(CmdError::input("No position is moved.")),
    };
    let change = Change {
        map,
        gone,
        joins: BTreeMap::new(),
        redrawn: BTreeSet::new(),
        counts,
        ops,
        was: typed.clone(),
        strip: typed.clone(),
        wanted,
        made: Vec::new(),
        label,
        message,
        position,
    };
    numbered_on(doc, c, &held, change)
}

/// The ops taking `points` of strip `c` off: their routes end free, the symbols showing them go, then the points.
/// Also the numbers of the pages that lose a symbol, in book order.
fn remove_points(doc: &Document, c: DeviceId, points: &BTreeSet<ConnectionPointId>) -> (Vec<Op>, Vec<String>) {
    let mut pages = BTreeSet::new();
    let mut ops = crate::wires::routes::free_points_ops(doc, points.iter().copied());
    for (rid, r) in doc.representations_of(Subject::Device(c)) {
        if crate::devices::merge::shown_connection_points(doc, c, r).iter().any(|(t, _)| points.contains(t)) {
            pages.insert(r.page);
            ops.push(Op::UnlinkRepresentation { id: rid, rep: r.clone() });
            ops.extend(r.items.iter().filter_map(|i| doc.items().get(i).map(|item| Op::RemoveItem { id: *i, item: item.clone() })));
        }
    }
    for t in points {
        if let Some(x) = doc.connection_points().get(t) {
            ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
        }
    }
    let numbers = doc.page_order().iter().filter(|p| pages.contains(p)).map(|p| crate::references::cables::page_number(doc, *p)).collect();
    (ops, numbers)
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// A type written as its type word, which reads back as the same type.
fn type_code<S: Serializer>(ty: &Option<Said<&'static BlockType>>, s: S) -> Result<S::Ok, S::Error> {
    match ty {
        Some(t) => s.serialize_str(&t.0.type_word()),
        None => s.serialize_none(),
    }
}

/// Inserts, deletes or moves positions of a terminal strip, drawn or spare, swaps which clamp their wires land on, gives them
/// another type, or makes them levels of the terminal before them and back. The labels after them count on, and what each
/// position holds (rating, accessories, jumper bars) goes with its terminal. Or starts a new sheet of the strip's terminal
/// plan at one, or sets the user fields of some. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrippositionParams {
    /// The strip.
    pub strip: DeviceId,
    /// What to do.
    pub edit: PositionEdit,
    /// The position's label (absent with "insert": after the last). Several as a list, except with "up", "down",
    /// "new_sheet" and "same_sheet".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<WordsParam>,
    /// With "move": the position whose place it takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    /// With "promote": the level taken off each position (absent: the last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// With "type": the terminal type they become. With "insert" and "insert_before": the new one's (absent: as the position
    /// it goes beside).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none", serialize_with = "type_code")]
    pub ty: Option<Said<&'static BlockType>>,
    /// With "fields": the values of the positions' user fields, each by its number (`"1"`) or the name shown; "" or null
    /// clears one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user: Option<crate::user_fields::Given>,
}

/// `stripposition`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StrippositionReply {
    /// The strip.
    pub strip: DeviceId,
    /// The position to look at next: the new or moved one, or the one that took the deleted one's place.
    pub position: Option<String>,
    /// What to tell the person.
    pub message: String,
    /// The jumper bars, accessories and part lines that follow.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
}
impl Reply for StrippositionReply {}

/// `stripposition`: insert, delete or move a position of a strip.
pub enum Stripposition {}
impl Request for Stripposition {
    const ID: &'static str = "stripposition";
    type Params = StrippositionParams;
    type Reply = StrippositionReply;
}

impl Generic for Stripposition {
    const TITLE: &'static str = "Strip Position";

    fn run(p: StrippositionParams, cx: &mut Cx<'_>) -> Result<Outcome<StrippositionReply>, CmdError> {
        let at = match p.at {
            Some(WordsParam::Text(one)) => vec![one],
            Some(WordsParam::List(several)) => several,
            None => Vec::new(),
        };
        let plan = plan_position(cx.doc, cx.ids, p.strip, p.edit, &at, p.to.as_deref(), p.level, p.ty.map(|t| t.0), p.user.as_ref())?;
        let answer = StrippositionReply { strip: p.strip, position: plan.position, message: plan.message.clone(), lines: plan.lines };
        Ok(Outcome::edit_if_any(plan.label, plan.ops, answer).echo(Some(plan.message)))
    }
}

/// Makes a terminal strip with spare positions and no drawing: its terminals are placed on their wires later, or it
/// stays spare. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StripnewParams {
    /// Its tag (absent: the next one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// The positions it offers, as `strip` takes them: `12`, `12+2PE`, `12+4x3` (absent: 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offer: Option<String>,
}

/// `stripnew`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StripnewReply {
    /// The strip made.
    pub strip: DeviceId,
    /// Its tag.
    pub tag: String,
    /// What to tell the person.
    pub message: String,
}
impl Reply for StripnewReply {}

/// `stripnew`: a terminal strip with no drawing yet.
pub enum Stripnew {}
impl Request for Stripnew {
    const ID: &'static str = "stripnew";
    type Params = StripnewParams;
    type Reply = StripnewReply;
}

impl Generic for Stripnew {
    const TITLE: &'static str = "New Terminal Strip";

    fn run(p: StripnewParams, cx: &mut Cx<'_>) -> Result<Outcome<StripnewReply>, CmdError> {
        let offer = parse_offer(p.offer.as_deref().unwrap_or("1"))?;
        let (held, typed) = crate::devices::commands::place::strip_target(cx.doc, None, p.tag.as_deref())?;
        if let Some(c) = held {
            return Err(CmdError::refused(format!("There is already a terminal strip {}.", crate::devices::tags::tag_words(cx.doc, c))));
        }
        let starter = crate::symbols::catalogue::starter(tt::feedthrough().starter_key(Some(1)));
        let mut ops = Vec::new();
        let def = crate::symbols::catalogue::definition_for(cx.doc, cx.ids, starter, &mut ops)?;
        let given = cx.tag_high.given(cx.ledger, typed, &crate::devices::prefix_for(cx.doc, starter))?;
        let mut device = crate::devices::with_given(tt::new_block_device(starter, def), &given)?;
        if let ecad_model::DeviceType::TerminalStrip(s) = &mut device.device_type {
            s.offer = offer.entries();
        }
        let strip: DeviceId = cx.ids.fresh();
        ops.push(Op::CreateDevice { id: strip, device });
        let tag = given.shown();
        let spare = if offer.positions == 1 { "1 spare position".to_string() } else { format!("{} spare positions", offer.positions) };
        let message = format!("Made terminal strip {tag} with {spare}.");
        let answer = StripnewReply { strip, tag: tag.clone(), message: message.clone() };
        Ok(Outcome::edit(format!("New terminal strip {tag}"), ops, answer).echo(Some(message)))
    }
}
