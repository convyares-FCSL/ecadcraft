//! `stripnew` and `stripposition`: a strip edited as a list of positions, as the terminal manager's table shows it. A
//! new strip needs no drawing; a position is inserted as a spare, deleted, or moved past its neighbour.
//!
//! # Semantics
//! - Inserting, deleting and moving **relabel** the terminals after the change, so the labels count on along the rail. What
//!   a position holds (its rating, own numbering, level labels, marker, the accessory after it, its place in a jumper bar
//!   or a part line's list) goes with its terminal, so no net changes.
//! - **Insert** makes room after a position and offers one more; the labels that follow without a gap count up.
//! - **Delete** takes the position off: its symbols go from every page and its wires stay with an open end, as erasing
//!   them does; the labels that follow without a gap count down.
//! - **New sheet** and **same sheet** choose where the strip's terminal plan, table or picture, goes on to a new sheet. The
//!   choice goes with its terminal too.
//! - Spare positions are never stored one by one: they are the offer's numbers no terminal has, given out by type
//!   ([`crate::terminal_strips::strip_model::spare_positions`]). An edit whose spares would not come out where the
//!   person put them is refused.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{ConnectionPointId, Device, DeviceId, Document, Noun, Op, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};

use crate::commands::input::Said;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::accessories::{MAX_ITEMS, Spot};
use crate::terminal_strips::items;
use crate::terminal_strips::strip_model::spare_positions;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, Counts};
use crate::terminal_strips::{MAX_POSITIONS, Offer, offer_of, parse_offer};

/// What `stripposition` does to a position.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PositionEdit {
    /// A spare position after it (with no `at`: after the last).
    Insert,
    /// The position goes, with its symbols; its wires stay, with an open end.
    Delete,
    /// It changes places with the position before it.
    Up,
    /// It changes places with the position after it.
    Down,
    /// The strip's terminal plan goes on to a new sheet at it.
    #[serde(rename = "new_sheet")]
    NewSheet,
    /// The plan no longer starts a sheet at it.
    #[serde(rename = "same_sheet")]
    SameSheet,
}

/// A strip's positions: each label with its type, and whether it is drawn.
struct Held {
    tag: String,
    offer: Option<Offer>,
    drawn: Vec<(String, &'static BlockType)>,
    spare: Vec<(String, &'static BlockType)>,
    /// Every label, in rail order.
    order: Vec<String>,
}

impl Held {
    fn of(doc: &Document, c: DeviceId) -> Held {
        let offer = offer_of(doc, c);
        let drawn: Vec<(String, &'static BlockType)> = tt::positions(doc, c).into_iter().map(|p| (p.label, p.ty)).collect();
        let spare = spares(offer.as_ref(), &drawn);
        Held { tag: crate::devices::tags::tag_words(doc, c), offer, drawn, spare, order: crate::terminal_strips::accessories::positions(doc, c) }
    }

    fn is_spare(&self, label: &str) -> bool {
        self.spare.iter().any(|(l, _)| l == label)
    }

    fn type_of(&self, label: &str) -> Option<&'static BlockType> {
        self.drawn.iter().chain(&self.spare).find(|(l, _)| l == label).map(|(_, t)| *t)
    }

    /// The offer that gives exactly the positions there are now, drawn and spare.
    fn counts(&self) -> Counts {
        let mut n: Counts = [0; tt::TYPE_COUNT];
        for (_, t) in self.drawn.iter().chain(&self.spare) {
            add(&mut n, t, 1);
        }
        n
    }

    /// The labels after `label` that follow it with no number left out, in order.
    fn run_after(&self, label: &str) -> Vec<u32> {
        let Some(mut n) = number(label) else { return Vec::new() };
        let mut out = Vec::new();
        while let Some(next) = n.checked_add(1).filter(|m| self.type_of(&m.to_string()).is_some()) {
            out.push(next);
            n = next;
        }
        out
    }
}

/// A label that is a plain number (`7`, not `07` or `7a`).
fn number(label: &str) -> Option<u32> {
    label.parse::<u32>().ok().filter(|n| n.to_string() == label)
}

fn add(counts: &mut Counts, t: &BlockType, by: i64) {
    if let Some(n) = counts.get_mut(tt::index_of(t)) {
        *n = u32::try_from(i64::from(*n) + by).unwrap_or(0);
    }
}

fn spares(offer: Option<&Offer>, drawn: &[(String, &'static BlockType)]) -> Vec<(String, &'static BlockType)> {
    let at: Vec<(&str, &'static BlockType)> = drawn.iter().map(|(l, t)| (l.as_str(), *t)).collect();
    offer.map(|o| spare_positions(o, &at).into_iter().map(|(n, t)| (n.to_string(), t)).collect()).unwrap_or_default()
}

/// A planned position edit.
#[derive(Debug)]
struct Plan {
    ops: Vec<Op>,
    label: String,
    message: String,
    /// The position to show after it: the new, moved or following one.
    position: Option<String>,
    lines: Vec<String>,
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

/// Plan `stripposition`.
///
/// # Errors
/// Not a strip, no such position, no neighbour to change places with, or spares that would not come out where asked.
fn plan_position(doc: &Document, c: DeviceId, edit: PositionEdit, at: Option<&str>, ty: Option<&'static BlockType>) -> Result<Plan, CmdError> {
    let device = doc.devices().get(&c).ok_or(CmdError::NotFound(Noun::Strip))?;
    let held = Held::of(doc, c);
    let tag = held.tag.clone();
    let Some(typed) = crate::terminal_strips::strip_of(doc, c) else {
        return Err(CmdError::refused(format!("{tag} is not a terminal strip.")));
    };
    let order = &held.order;
    let at = at.map(str::trim).filter(|a| !a.is_empty());
    if let Some(a) = at
        && !order.iter().any(|o| o == a)
    {
        return Err(CmdError::refused(format!("{tag} has no position {a}.")));
    }
    if ty.is_some() && edit != PositionEdit::Insert {
        return Err(CmdError::input("`type` goes with \"insert\" only."));
    }
    let here = |what: &str| at.map(str::to_string).ok_or_else(|| CmdError::input(format!("Name the position to {what} with `at`.")));
    if let PositionEdit::NewSheet | PositionEdit::SameSheet = edit {
        return plan_sheet(device, c, typed, &held, here("start a sheet at")?, edit == PositionEdit::NewSheet);
    }
    let index = |l: &str| order.iter().position(|o| o == l);
    // Old label to new label, and the position that goes.
    let mut map: BTreeMap<String, String> = BTreeMap::new();
    let mut gone: BTreeSet<String> = BTreeSet::new();
    let mut counts: Option<Counts> = None;
    let mut ops = Vec::new();
    let mut strip = typed.clone();
    let mut wanted: Option<(String, &'static BlockType)> = None;
    let (label, message, position) = match edit {
        PositionEdit::Insert => {
            let ty = ty.or_else(|| at.or(order.last().map(String::as_str)).and_then(|a| held.type_of(a))).unwrap_or_else(tt::feedthrough);
            let mut n = held.counts();
            add(&mut n, ty, 1);
            if n.iter().sum::<u32>() > MAX_POSITIONS {
                return Err(CmdError::refused(format!("A strip offers at most {MAX_POSITIONS} positions, of every type together.")));
            }
            counts = Some(n);
            let new = match at {
                Some(a) => {
                    let k = number(a).ok_or_else(|| {
                        CmdError::refused(format!(
                            "{tag}:{a} is not a plain number, so a spare cannot be numbered after it. Place a terminal there with the position you want."
                        ))
                    })?;
                    for l in held.run_after(a) {
                        map.insert(l.to_string(), (l + 1).to_string());
                    }
                    k + 1
                }
                // After the last: the first number free.
                None => (1..=MAX_POSITIONS).find(|m| held.type_of(&m.to_string()).is_none()).ok_or(CmdError::refused("No number is free."))?,
            }
            .to_string();
            wanted = Some((new.clone(), ty));
            (format!("Insert position {tag}:{new}"), format!("Inserted {tag}:{new}, a spare {}.", ty.name.to_lowercase()), Some(new))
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
        // Planned above: nothing on the rail changes.
        PositionEdit::NewSheet | PositionEdit::SameSheet => return Err(CmdError::input("No position is moved.")),
        PositionEdit::Delete => {
            let a = here("delete")?;
            let ty = held.type_of(&a).unwrap_or_else(tt::feedthrough);
            // Its place in the offer goes too: the offer becomes the positions left. A strip with no offer keeps none.
            if held.offer.is_some() {
                let mut n = held.counts();
                add(&mut n, ty, -1);
                counts = Some(n);
            }
            for l in held.run_after(&a) {
                map.insert(l.to_string(), (l - 1).to_string());
            }
            gone.insert(a.clone());
            let before = index(&a).and_then(|i| i.checked_sub(1)).and_then(|i| order.get(i));
            let points: BTreeSet<ConnectionPointId> =
                tt::positions(doc, c).iter().filter(|p| p.label == a).flat_map(tt::Position::connection_points).collect();
            let open: usize = points.iter().map(|t| doc.routes_at(*t).count()).sum();
            let (off, pages) = remove_points(doc, c, &points);
            ops.extend(off);
            // The position that takes its place, else the next one, else the one before it.
            let follows = map.values().any(|n| *n == a).then(|| a.clone());
            let next = index(&a).and_then(|i| order.get(i + 1)).cloned();
            let mut words = format!("Deleted {tag}:{a}.");
            // The table does not show the drawing, so the pages that lose a symbol are named.
            match pages.as_slice() {
                [] => {}
                [page] => words.push_str(&format!(" Its symbol is off page {page} too.")),
                many => words.push_str(&format!(" Its symbols are off pages {} too.", many.join(", "))),
            }
            match open {
                0 => {}
                1 => words.push_str(" The wire end on the terminal stays, open; Checks lists it."),
                n => words.push_str(&format!(" The {n} wire ends on the terminal stay, open; Checks lists them.")),
            }
            (format!("Delete position {tag}:{a}"), words, follows.or(next).or_else(|| before.cloned()))
        }
    };
    if let Some(n) = counts {
        // Types this program has no library entry for are kept as they are.
        let unknown: Vec<_> = typed.offer.iter().filter(|x| tt::by_type_ref(x.terminal_type).is_none()).cloned().collect();
        strip.offer = tt::count_entries(&n);
        strip.offer.extend(unknown);
    }
    let moved = |l: &String| map.get(l).cloned().unwrap_or_else(|| l.clone());
    let stay = |v: &[(String, &'static BlockType)]| -> Vec<(String, &'static BlockType)> {
        v.iter().filter(|(l, _)| !gone.contains(l)).map(|(l, t)| (moved(l), *t)).collect()
    };
    // Where the spares come out, by number and by type.
    let mut now = spares(Offer::of_entries(&strip.offer).as_ref(), &stay(&held.drawn));
    let mut expect: Vec<_> = stay(&held.spare).into_iter().chain(wanted).collect();
    now.sort_by(|x, y| x.0.cmp(&y.0));
    expect.sort_by(|x, y| x.0.cmp(&y.0));
    if !now.iter().map(|x| &x.0).eq(expect.iter().map(|x| &x.0)) {
        return Err(CmdError::refused(format!(
            "{tag}'s spare positions take the lowest free numbers, so they would not come out where you put them. Renumber the strip first."
        )));
    }
    if now.iter().zip(&expect).any(|(x, y)| !std::ptr::eq(x.1, y.1)) {
        return Err(CmdError::refused(format!(
            "Spares are given out by type, so {tag}'s spare types would change places. Place the terminal on its wire first, then edit the strip."
        )));
    }
    // The terminals relabelled.
    for p in tt::positions(doc, c) {
        if let Some(to) = map.get(&p.label) {
            let ts: Vec<ConnectionPointId> = p.connection_points().collect();
            ops.extend(super::levels::relabel_ops(doc, &ts, &crate::devices::point_label(to)?));
        }
    }
    // The part lines that name its positions, on the strip with its accessories written out as numbered keys.
    let mut lines = Vec::new();
    let keyed = crate::reports::accessories::keyed(doc, Some(&[c]));
    let mut for_ops = Vec::new();
    let emptied = crate::reports::bom::moved_for_ops(&keyed, c, &map, &gone, &mut for_ops, &mut lines);
    if let Some(n) = emptied.first() {
        return Err(CmdError::refused(format!("Part line {n} of {tag} is only for this position. Remove the line or change what it is for first.")));
    }
    let mut after = device.clone();
    if let Some(Op::ModifyDevice { after: x, .. }) = crate::reports::accessories::fold(&keyed, for_ops)?.into_iter().next() {
        after = x;
    }
    items::relabel(&mut strip, &map, &gone);
    if let Some(a) = gone.first() {
        let left: Vec<String> = order.iter().filter(|l| *l != a).map(moved).collect();
        let before = order.iter().position(|l| l == a).and_then(|i| i.checked_sub(1)).and_then(|i| order.get(i));
        let gap = before.map_or(Spot::Start, |b| Spot::After(moved(b))).items(&strip, &left).len();
        if gap > MAX_ITEMS {
            return Err(CmdError::refused(format!("The gap left would hold {gap} accessories; it holds at most {MAX_ITEMS}. Remove some first.")));
        }
    }
    lines.extend(items::change_lines(&tag, typed, &strip, "deleted"));
    after.device_type = ecad_model::DeviceType::TerminalStrip(strip);
    if after != *device {
        ops.push(Op::ModifyDevice { id: c, before: device.clone(), after });
    }
    Ok(Plan { ops, label, message, position, lines })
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

/// Inserts, deletes or moves one position of a terminal strip, drawn or spare: the labels after it count on, and what
/// each position holds (rating, accessories, jumper bars) goes with its terminal. Or starts a new sheet of the strip's
/// terminal plan at one. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StrippositionParams {
    /// The strip.
    pub strip: DeviceId,
    /// What to do.
    pub edit: PositionEdit,
    /// The position's label (absent with "insert": after the last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    /// With "insert": the terminal type (absent: as the position it goes after).
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none", serialize_with = "type_code")]
    pub ty: Option<Said<&'static BlockType>>,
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
        let plan = plan_position(cx.doc, p.strip, p.edit, p.at.as_deref(), p.ty.map(|t| t.0))?;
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
        let def = super::terminal_strips::definition_for(cx.doc, cx.ids, starter, &mut ops)?;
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
