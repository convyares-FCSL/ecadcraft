//! `stripposition` with `demote` and `promote`, and `todevice`: a terminal becomes a level of the one before it, a level
//! a terminal of its own, and a fuse terminal a device.
//!
//! # Semantics
//! - **Demote** joins the position to the one before it: two feed-through terminals are a two-level one, a two-level and a
//!   feed-through a three-level one, a two-level and a PE an L/N/PE one. No other pair makes a type there is, so any other
//!   is refused with the types named. The labels after it count down.
//! - **Promote** is the way back: a level of a two- or three-level terminal, or the PE level of an L/N/PE one, becomes the
//!   position after it. The labels after it count up, and the levels left are numbered from 1.
//! - Each symbol stays where it is on its page as the symbol of its new type. Its connection points keep their identity
//!   with the wires on them, so no wire changes; a wire's end moves with its point, along its line. A pass-through terminal has a point on each side of its circle and a level
//!   two clamps: the points a wire is on become the clamps, and the symbol is turned when they are left and right.
//! - A jumper bar end, a level's own label, the accessories after it and the part lines that name the position go with
//!   the terminal. A part of its own was the other type's, and goes; the answer says so.
//! - **To device** takes a fuse position off the strip as a fuse terminal device with the next tag. Its symbol, wires,
//!   rating and part go with it.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

use ecad_model::geometry::units::Radians;
use ecad_model::objects::devices::{BlockFunction, PositionLabel, Protection, SingleFuse, StripItemKind, TerminalBlock, TerminalStrip};
use ecad_model::{
    Compass, ConnectionPoint, ConnectionPointId, DeviceId, DeviceType, Document, IdAllocator, ItemKind, Op, PointKey, Pt, Representation,
    RepresentationId, StripItemId, Subject,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::edit::{Change, Held, Numbers, Plan, add, number, numbered_on};
use super::terminal_strips::definition_for;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::symbols::StarterKey as K;
use crate::terminal_strips::items;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType, Position};
use crate::wires::routes::RouteEdits;

/// The types a terminal and the one after it make together: the first, the second, and both.
const JOINED: [(K, K, K); 3] = [
    (K::TerminalBlock, K::TerminalBlock, K::TerminalBlock2),
    (K::TerminalBlock2, K::TerminalBlock, K::TerminalBlock3),
    (K::TerminalBlock2, K::TerminalBlockPe, K::TerminalBlockLnpe),
];

fn by_key(k: K) -> Result<&'static BlockType, CmdError> {
    tt::by_key(k).ok_or(CmdError::not_found("terminal type", "No such terminal type."))
}

/// Whether level `level` of a terminal of type `ty` can be a terminal of its own.
pub fn parts_at(ty: &BlockType, level: u32) -> bool {
    JOINED.iter().any(|(_, alone, both)| *both == ty.key && (*alone != K::TerminalBlockPe || level == ty.count()))
}

fn small(n: u32) -> u8 {
    u8::try_from(n).unwrap_or(u8::MAX)
}

/// The level that becomes a position of its own.
pub(super) struct Made {
    pub(super) label: String,
    pub(super) ty: &'static BlockType,
    /// Whether a symbol draws it (else it is a spare).
    pub(super) drawn: bool,
    /// The item it was a level of, and which.
    from: StripItemId,
    level: u8,
}

impl Made {
    /// Put it on `strip` (its labels as they are after the edit), with what its level held.
    pub(super) fn put_on(&self, strip: &mut TerminalStrip, c: DeviceId) -> Result<(), CmdError> {
        let label = PositionLabel::new(&self.label).map_err(|e| CmdError::refused(format!("Position {}: {e}.", self.label)))?;
        let mut left = None;
        for i in &mut strip.items {
            if let StripItemKind::TerminalBlock(b) = &mut i.kind
                && i.id == self.from
            {
                let own = b.levels.remove(&self.level);
                b.levels = std::mem::take(&mut b.levels).into_iter().map(|(n, t)| (if n > self.level { n - 1 } else { n }, t)).collect();
                left = Some((b.marker, b.numbering, own));
            }
        }
        items::hold(strip, c, &label, self.ty);
        let Some(id) = strip.blocks().find(|(_, b)| b.label == label).map(|(id, _)| id) else { return Ok(()) };
        if let (Some(b), Some((marker, numbering, own))) = (strip.block_mut(label.as_str()), left) {
            b.marker = marker;
            b.numbering = numbering;
            b.levels.extend(own.map(|t| (1, t)));
        }
        for e in strip.jumper_bars.values_mut().flat_map(|j| &mut j.ends).filter(|e| e.item == self.from) {
            if e.level == self.level {
                (e.item, e.level) = (id, 1);
            } else if e.level > self.level {
                e.level -= 1;
            }
        }
        Ok(())
    }
}

/// How a pass-through terminal's four points become a level's two clamps.
#[derive(Clone, Copy, PartialEq)]
enum Lie {
    /// The top and the bottom points: the symbol as it is.
    Upright,
    /// The left and the right ones: the symbol a quarter turned, its top to the left.
    Across,
}

/// A strip's symbols drawn anew as other types, gathered as ops.
struct Redrawn<'a> {
    doc: &'a Document,
    ids: &'a mut IdAllocator,
    strip: DeviceId,
    tag: &'a str,
    ops: Vec<Op>,
    routes: RouteEdits<'a>,
}

impl<'a> Redrawn<'a> {
    fn new(doc: &'a Document, ids: &'a mut IdAllocator, strip: DeviceId, tag: &'a str) -> Redrawn<'a> {
        Redrawn { doc, ids, strip, tag, ops: Vec::new(), routes: RouteEdits::new(doc) }
    }

    fn done(mut self) -> Vec<Op> {
        self.ops.extend(self.routes.ops());
        self.ops
    }

    /// Draw position `p` as level `to(n)` of the type and label it names, for each level `n` of it.
    fn position(&mut self, p: &Position, to: impl Fn(u32) -> (&'static BlockType, u32, String)) -> Result<(), CmdError> {
        let points: BTreeSet<ConnectionPointId> = p.connection_points().collect();
        let doc = self.doc;
        for (rid, r) in doc.representations_of(Subject::Device(self.strip)) {
            let shown = crate::devices::merge::shown_connection_points(doc, self.strip, r);
            if !shown.iter().any(|(t, _)| points.contains(t)) {
                continue;
            }
            let levels: BTreeSet<u32> = shown.iter().map(|(t, _)| tt::level_of(doc, *t).0).collect();
            let Some(level) = levels.first().filter(|_| levels.len() == 1) else {
                return Err(CmdError::refused(format!(
                    "{}:{} is drawn as one symbol with every level on it. Draw it level by level first, then its levels can be parted.",
                    self.tag, p.label
                )));
            };
            let (ty, n, label) = to(*level);
            self.symbol(rid, r, &shown, ty, n, &label)?;
        }
        Ok(())
    }

    /// Draw symbol `r` (its points `shown`) as level `level` of `ty`, at position `label`.
    fn symbol(
        &mut self, rid: RepresentationId, r: &Representation, shown: &[(ConnectionPointId, Pt)], ty: &'static BlockType, level: u32, label: &str,
    ) -> Result<(), CmdError> {
        let doc = self.doc;
        let starter = crate::symbols::catalogue::starter(ty.starter_key(Some(level)));
        let drawn = starter.definition()?;
        let edge = |t: &ConnectionPointId| doc.connection_points().get(t).and_then(|x| x.key.as_ref()).and_then(PointKey::edge);
        let wired = |t: &ConnectionPointId| doc.routes_at(*t).next().is_some();
        let has_edges = drawn.connection_points.iter().any(|d| d.key.edge().is_some());
        // The point each old one is on the new symbol; none goes.
        let mut lie = Lie::Upright;
        let mut keys: BTreeMap<ConnectionPointId, PointKey> = BTreeMap::new();
        if shown.iter().any(|(t, _)| edge(t).is_some()) && !has_edges {
            let on: BTreeSet<Compass> = shown.iter().filter(|(t, _)| wired(t)).filter_map(|(t, _)| edge(t)).collect();
            let (top, across) = ([Compass::N, Compass::S], [Compass::W, Compass::E]);
            let sides = if on.iter().all(|s| top.contains(s)) {
                top
            } else if on.iter().all(|s| across.contains(s)) {
                lie = Lie::Across;
                across
            } else {
                return Err(CmdError::refused(format!(
                    "The wires on {}:{} leave it at its ends and at its sides, and a level has one clamp at each end. Move the wires at its sides \
                     first.",
                    self.tag,
                    doc.connection_points().get(&shown[0].0).and_then(|x| x.label.as_ref()).map_or("?", |l| l.as_str())
                )));
            };
            for (t, _) in shown {
                if let Some(side) = edge(t).filter(|s| sides.contains(s)) {
                    keys.insert(*t, PointKey::Level { level: small(level), clamp: side.clamp_number() });
                }
            }
        } else {
            for (t, _) in shown {
                let key = match (edge(t), tt::level_of(doc, *t).1) {
                    (Some(side), _) => PointKey::Edge(side),
                    (None, clamp) if has_edges => PointKey::Edge(if clamp == 1 { Compass::N } else { Compass::S }),
                    (None, clamp) => PointKey::Level { level: small(level), clamp },
                };
                keys.insert(*t, key);
            }
        }
        let def = definition_for(doc, self.ids, starter, &mut self.ops)?;
        let label = crate::devices::point_label(label)?;
        let mut after = r.clone();
        after.role = ecad_model::Role::Part(starter.part_role());
        after.connection_points = BTreeMap::new();
        after.texts = ecad_model::TextPlaces { labels: BTreeMap::new(), ..r.texts.clone() };
        for (t, _) in shown {
            let Some(x) = doc.connection_points().get(t) else { continue };
            self.ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
            let Some(key) = keys.get(t) else { continue };
            let at = drawn.connection_points.iter().find(|d| d.key == *key).ok_or(CmdError::refused("The symbol has no such clamp."))?.at;
            after.connection_points.insert(*t, at);
            let protective_earth = crate::symbols::seeds_pe(drawn, key);
            let x = ConnectionPoint { label: Some(label.clone()), key: Some(key.clone()), protective_earth, ..x.clone() };
            self.ops.push(Op::AddConnectionPoint { id: *t, connection_point: x });
        }
        // The sides a level has no clamp for.
        for d in drawn.connection_points.iter().filter(|d| has_edges && !keys.values().any(|k| *k == d.key)) {
            let t: ConnectionPointId = self.ids.fresh();
            let connection_point = ConnectionPoint {
                owner: self.strip.into(),
                label: Some(label.clone()),
                key: Some(d.key.clone()),
                accepts: d.accepts,
                polarity: d.polarity,
                protective_earth: crate::symbols::seeds_pe(drawn, &d.key),
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            };
            self.ops.push(Op::AddConnectionPoint { id: t, connection_point });
            after.connection_points.insert(t, d.at);
        }
        for i in &r.items {
            let Some(item) = doc.items().get(i) else { continue };
            let mut now = item.clone();
            let ItemKind::Symbol(s) = &mut now.kind else { continue };
            let was = s.placement;
            s.definition = def;
            if lie == Lie::Across {
                // A mirrored symbol turns the other way for the same turn on the page.
                s.placement.rotation = Radians((was.rotation.0 + if was.mirror { -FRAC_PI_2 } else { FRAC_PI_2 }).rem_euclid(std::f64::consts::TAU));
            }
            // A level's clamps are a little further out than a circle's sides: the wire ends go with them.
            for (t, p) in shown.iter().filter(|(t, _)| wired(t)) {
                if let Some(q) = after.connection_points.get(t) {
                    crate::symbols::commands::follow(doc, *t, r.page, was.apply(*p), s.placement.apply(*q), &mut self.routes);
                }
            }
            self.ops.push(Op::ModifyItem { id: *i, before: item.clone(), after: now });
        }
        self.ops.push(Op::ModifyRepresentation { id: rid, before: r.clone(), after });
        Ok(())
    }
}

/// Whether two blocks number the wires through them the same way.
fn numbered_alike(s: &TerminalStrip, a: &TerminalBlock, b: &TerminalBlock) -> bool {
    a.numbering.unwrap_or(s.numbering) == b.numbering.unwrap_or(s.numbering)
}

/// Refused: only one of the two terminals is drawn on a strip with no offer, so the other would be nowhere.
fn undrawn(tag: &str, what: &str) -> CmdError {
    CmdError::refused(format!("{what} of {tag} is not drawn, and {tag} offers no spares. Set its offer first."))
}

/// Plan `demote` of position `a` of strip `c`.
///
/// # Errors
/// The first position, a pair that makes no type, wires that a level has no clamp for, or numbering of its own.
pub(super) fn plan_demote(
    doc: &Document, ids: &mut IdAllocator, c: DeviceId, typed: &TerminalStrip, mut held: Held, a: &str,
) -> Result<Plan, CmdError> {
    let tag = held.tag.clone();
    let i = held.order.iter().position(|o| o == a).unwrap_or(0);
    let Some(b) = i.checked_sub(1).and_then(|i| held.order.get(i)).cloned() else {
        return Err(CmdError::refused(format!("{tag}:{a} is the first position, so there is no terminal before it to be a level of.")));
    };
    let (first, second) = (held.type_of(&b).unwrap_or_else(tt::feedthrough), held.type_of(a).unwrap_or_else(tt::feedthrough));
    let Some(ty) = JOINED.iter().find(|(x, y, _)| *x == first.key && *y == second.key).map(|x| by_key(x.2)).transpose()? else {
        return Err(CmdError::refused(format!(
            "No terminal type is a {} ({tag}:{b}) with a {} ({tag}:{a}) as its next level. A feed-through joins a feed-through or a two-level \
             terminal, and a PE a two-level one.",
            first.name.to_lowercase(),
            second.name.to_lowercase()
        )));
    };
    let level = ty.count();
    if held.offer.is_none() && (held.is_spare(a) || held.is_spare(&b)) {
        return Err(undrawn(&tag, "One"));
    }
    let mut strip = typed.clone();
    let mut parts = false;
    if let (Some(x), Some(y)) = (typed.block(&b), typed.block(a)) {
        if !numbered_alike(typed, x, y) {
            return Err(CmdError::refused(format!(
                "{tag}:{a} and {tag}:{b} number the wires through them differently. Set both the same first, so that no wire number changes."
            )));
        }
        parts = x.part.is_some() || y.part.is_some();
        let one = |l: &str| typed.blocks().find(|(_, b)| b.label.as_str() == l).map(|(id, _)| id);
        let (into, from) = (one(&b), one(a));
        for e in strip.jumper_bars.values_mut().flat_map(|j| &mut j.ends).filter(|e| Some(e.item) == from) {
            (e.item, e.level) = (into.unwrap_or(e.item), small(level));
        }
        if let Some(x) = strip.block_mut(&b) {
            x.marker |= y.marker;
            x.new_sheet |= y.new_sheet;
            x.part = None;
            x.levels.extend(y.levels.get(&1).map(|t| (small(level), t.clone())));
        }
        strip.items.retain(|i| Some(i.id) != from);
    }
    let mut numbers = Numbers::of(&held);
    if let Some(n) = number(a) {
        numbers.take_out(n);
    }
    let map = numbers.moved();
    let mut draw = Redrawn::new(doc, ids, c, &tag);
    for p in tt::positions(doc, c) {
        if p.label == b {
            draw.position(&p, |n| (ty, n, b.clone()))?;
        } else if p.label == a {
            draw.position(&p, |_| (ty, level, b.clone()))?;
        }
    }
    let ops = draw.done();
    let drawn = !held.is_spare(a) || !held.is_spare(&b);
    held.drawn.retain(|(l, _)| l != a);
    held.spare.retain(|(l, _)| l != a);
    held.set(&b, ty, drawn);
    let counts = held.offer.is_some().then(|| held.counts());
    let mut message = format!("{tag}:{a} is now level {level} of {tag}:{b}, a {}.", ty.name.to_lowercase());
    if parts {
        message.push_str(" The parts chosen for the two terminals are not kept: it takes the part of its type.");
    }
    let change = Change {
        map,
        gone: BTreeSet::from([a.to_string()]),
        joins: Some((a.to_string(), b.clone())),
        counts,
        ops,
        was: strip.clone(),
        strip,
        wanted: Vec::new(),
        made: None,
        label: format!("Make {tag}:{a} a level of {tag}:{b}"),
        message,
        position: Some(b),
    };
    numbered_on(doc, c, &held, change)
}

/// Plan `promote` of level `level` (absent: the last) of position `b` of strip `c`.
///
/// # Errors
/// A terminal of one level, one whose levels are joined inside, a level whose going leaves no type, or a label no number
/// follows.
pub(super) fn plan_promote(
    doc: &Document, ids: &mut IdAllocator, c: DeviceId, typed: &TerminalStrip, mut held: Held, b: &str, level: Option<u32>,
) -> Result<Plan, CmdError> {
    let tag = held.tag.clone();
    let ty = held.type_of(b).unwrap_or_else(tt::feedthrough);
    let word = ty.name.to_lowercase();
    if !ty.multi() {
        let more = if ty.key == K::TerminalBlockFuse { " Make it a device to take it off the strip (`todevice`)." } else { "" };
        return Err(CmdError::refused(format!("{tag}:{b} is a {word}, with one level.{more}")));
    }
    let Some((rest, alone)) = JOINED.iter().find(|x| x.2 == ty.key).map(|x| Ok::<_, CmdError>((by_key(x.0)?, by_key(x.1)?))).transpose()? else {
        return Err(CmdError::refused(format!("{tag}:{b} is a {word}: its levels are one part and cannot be parted.")));
    };
    let level = level.unwrap_or_else(|| ty.count());
    if level == 0 || level > ty.count() {
        return Err(CmdError::input(format!("{tag}:{b} has levels 1 to {}.", ty.count())));
    }
    if !parts_at(ty, level) {
        return Err(CmdError::refused(format!("Only the PE level of {tag}:{b} can be parted: no terminal type is the other two.")));
    }
    let n = number(b).ok_or_else(|| {
        CmdError::refused(format!("{tag}:{b} is not a plain number, so its level cannot be numbered after it. Give the position a number first."))
    })?;
    let from = typed.blocks().find(|(_, x)| x.label.as_str() == b).map(|(id, _)| id);
    let from = from.ok_or_else(|| CmdError::refused(format!("{tag} has no position {b}.")))?;
    let all = tt::positions(doc, c);
    let here = all.iter().find(|p| p.label == b);
    let is_drawn = here.is_some_and(|p| p.has(level));
    let stays = here.is_some_and(|p| p.levels.keys().any(|k| *k != level));
    if held.offer.is_none() && !(is_drawn && stays) {
        return Err(undrawn(&tag, "A level"));
    }
    let mut numbers = Numbers::of(&held);
    numbers.insert_after(n, alone);
    let map = numbers.moved();
    let label = (n + 1).to_string();
    let mut draw = Redrawn::new(doc, ids, c, &tag);
    if let Some(p) = here {
        draw.position(p, |k| if k == level { (alone, 1, label.clone()) } else { (rest, if k > level { k - 1 } else { k }, b.to_string()) })?;
    }
    let ops = draw.done();
    held.set(b, rest, stays);
    let counts = held.offer.is_some().then(|| {
        let mut n = held.counts();
        add(&mut n, alone, 1);
        n
    });
    let mut message = format!("Level {level} of {tag}:{b} is now {tag}:{label}, a {}.", alone.name.to_lowercase());
    let mut strip = typed.clone();
    if let Some(x) = strip.block_mut(b)
        && x.part.take().is_some()
    {
        message.push_str(" The part chosen for the terminal is not kept: each takes the part of its type.");
    }
    let made = Made { label: label.clone(), ty: alone, drawn: is_drawn, from, level: small(level) };
    let change = Change {
        map,
        gone: BTreeSet::new(),
        joins: None,
        counts,
        ops,
        was: typed.clone(),
        strip,
        wanted: Vec::new(),
        made: Some(made),
        label: format!("Make level {level} of {tag}:{b} a terminal"),
        message,
        position: Some(label),
    };
    numbered_on(doc, c, &held, change)
}

// ---------------------------------------------------------------- todevice

/// A fuse terminal of a strip becomes a device of its own, with the next tag. Its symbol stays where it is, with its
/// wires, rating and part, and the terminals after it count down. `toposition` is the way back. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TodeviceParams {
    /// The strip (its tag or hex id).
    pub strip: DeviceId,
    /// The fuse terminal's position.
    pub position: String,
}

/// `todevice`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TodeviceReply {
    /// The new device.
    pub device: DeviceId,
    /// Its tag.
    pub tag: String,
    /// What to tell the person.
    pub message: String,
    /// What went with the terminals that count down, one line each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
}
impl Reply for TodeviceReply {}

/// `todevice`: a fuse position becomes a fuse terminal device.
pub enum Todevice {}
impl Request for Todevice {
    const ID: &'static str = "todevice";
    type Params = TodeviceParams;
    type Reply = TodeviceReply;
}

impl Generic for Todevice {
    const TITLE: &'static str = "Make Fuse Terminal Device";

    fn run(p: TodeviceParams, cx: &mut Cx<'_>) -> Result<Outcome<TodeviceReply>, CmdError> {
        let (device, tag, plan) = plan_todevice(cx, p.strip, p.position.trim())?;
        let answer = TodeviceReply { device, tag, message: plan.message.clone(), lines: plan.lines };
        Ok(Outcome::edit(plan.label, plan.ops, answer).echo(Some(plan.message)))
    }
}

fn plan_todevice(cx: &mut Cx<'_>, c: DeviceId, at: &str) -> Result<(DeviceId, String, Plan), CmdError> {
    let doc = cx.doc;
    let held = Held::of(doc, c);
    let tag = held.tag.clone();
    let Some(typed) = crate::terminal_strips::strip_of(doc, c) else {
        return Err(CmdError::refused(format!("{tag} is not a terminal strip.")));
    };
    let Some(ty) = held.type_of(at) else { return Err(CmdError::refused(format!("{tag} has no position {at}."))) };
    if ty.key != K::TerminalBlockFuse {
        return Err(CmdError::refused(format!("{tag}:{at} is a {}. Only a fuse terminal can be a device.", ty.name.to_lowercase())));
    }
    let points: Vec<ConnectionPointId> =
        tt::positions(doc, c).iter().filter(|p| p.label == at).flat_map(|p| p.connection_points().collect::<Vec<_>>()).collect();
    let on = |r: &Representation| crate::devices::merge::shown_connection_points(doc, c, r).iter().any(|(t, _)| points.contains(t));
    let reps: Vec<_> = doc.representations_of(Subject::Device(c)).filter(|(_, r)| on(r)).collect();
    let [(rid, rep)] = reps.as_slice() else {
        return Err(CmdError::refused(if reps.is_empty() {
            format!("{tag}:{at} is a spare, not drawn. Place a fuse terminal from the symbols instead.")
        } else {
            format!("{tag}:{at} is drawn {} times. Delete the others first.", reps.len())
        }));
    };
    let block = typed.blocks().find(|(_, b)| b.label.as_str() == at);
    if let Some((id, _)) = block
        && let Some(j) = typed.jumper_bars.values().find(|j| j.ends.iter().any(|e| e.item == id))
    {
        return Err(CmdError::refused(format!(
            "Jumper bar {} joins {tag}:{at}, and a device is on no jumper bar. Take it off the bar first.",
            typed.positions_of(j).text()
        )));
    }
    let starter = crate::symbols::catalogue::starter(K::FuseTerminalBlock);
    let drawn = starter.definition()?;
    let (device, name, mut ops) = crate::devices::placing::plan_unplaced(cx.ledger, cx.ids, cx.tag_high, starter)?;
    let by_type = crate::terminal_strips::parts::resolved(doc, c, &crate::terminal_strips::parts::Slot::Type(ty));
    let part = block.and_then(|(_, b)| b.part.as_deref()).map_or_else(|| by_type.clone(), |p| p.over(&by_type));
    let rating = match block.map(|(_, b)| &b.function) {
        Some(BlockFunction::Fuse(f)) => f.clone(),
        _ => Default::default(),
    };
    let mut definition = None;
    let mut device_type = None;
    for op in &mut ops {
        if let Op::CreateDevice { device: d, .. } = op {
            d.device_type = DeviceType::Protection(Protection::FuseTerminalBlock(SingleFuse { rating: rating.clone(), serves: None }));
            d.main = (!part.is_blank()).then(|| Box::new(part.clone()));
            definition = d.definition;
            device_type = Some(d.device_type.clone());
        }
    }
    let definition = definition.ok_or(CmdError::refused("The fuse terminal has no symbol."))?;
    // Its points are the device's, with their wires.
    let mut places = BTreeMap::new();
    for t in &points {
        let Some(x) = doc.connection_points().get(t) else { continue };
        let clamp = tt::level_of(doc, *t).1;
        let d = drawn.connection_points.iter().find(|d| d.key.as_def() == Some(clamp.to_string().as_str()));
        let d = d.ok_or_else(|| CmdError::refused(format!("{tag}:{at} has a clamp {clamp}, and a fuse terminal has two.")))?;
        ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
        let label = d.label.clone().map_or_else(|| crate::devices::point_label(&clamp.to_string()), Ok)?;
        let role = crate::symbols::starts_on(device_type.as_ref(), drawn, d, &label);
        let x = ConnectionPoint { owner: device.into(), label: Some(label), key: Some(d.key.clone()), role, ..x.clone() };
        ops.push(Op::AddConnectionPoint { id: *t, connection_point: x });
        places.insert(*t, d.at);
    }
    ops.push(Op::UnlinkRepresentation { id: *rid, rep: (*rep).clone() });
    for i in &rep.items {
        let Some(item) = doc.items().get(i) else { continue };
        let mut after = item.clone();
        if let ItemKind::Symbol(s) = &mut after.kind {
            s.definition = definition;
        }
        ops.push(Op::ModifyItem { id: *i, before: item.clone(), after });
    }
    ops.push(Op::LinkRepresentation {
        id: cx.ids.fresh(),
        rep: Representation {
            texts: Default::default(),
            subject: Subject::Device(device),
            role: ecad_model::Role::Part(starter.part_role()),
            connection_points: places,
            ..(*rep).clone()
        },
    });
    let counts = held.offer.is_some().then(|| {
        let mut n = held.counts();
        add(&mut n, ty, -1);
        n
    });
    let mut numbers = Numbers::of(&held);
    if let Some(n) = number(at) {
        numbers.take_out(n);
    }
    let change = Change {
        map: numbers.moved(),
        gone: BTreeSet::from([at.to_string()]),
        joins: None,
        counts,
        ops,
        was: typed.clone(),
        strip: typed.clone(),
        wanted: Vec::new(),
        made: None,
        label: format!("{tag}:{at} \u{2192} {name}"),
        message: format!("{tag}:{at} is now {name}, a fuse terminal of its own."),
        position: None,
    };
    let plan = numbered_on(doc, c, &held, change)?;
    Ok((device, name, plan))
}
