//! The rules of the commands: `terminalblocklabel` (relabel a position, set
//! or clear one level's own label, move a level to another position) and `toposition` (turn a
//! fuse terminal device into a fuse position of a strip). Each function reads the document and
//! returns the ops to commit and what to report; both commands are generic ([`crate::commands::run`]), one
//! definition each ([`Terminalblocklabel`], [`Toposition`]).

use std::collections::BTreeMap;

use ecad_model::{
    ConnectionPoint, ConnectionPointId, DeviceId, Document, IdAllocator, ItemKind, Noun, Op, PointKey, Representation, RepresentationId, Subject,
};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::accessories::WordsParam;
use super::edit::Held;
use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks as tt;

// ---------------------------------------------------------------- terminalblocklabel

/// Whether `l` is a position label `terminalblocklabel` accepts.
pub(super) fn position_ok(l: &str) -> Result<(), CmdError> {
    if l.is_empty() || l.chars().count() > tt::MAX_POSITION_CHARS || l.chars().any(|c| c.is_whitespace() || c.is_control() || c == ',' || c == '-') {
        return Err(CmdError::refused(format!("A position label is 1 to {} characters, without spaces, commas or dashes.", tt::MAX_POSITION_CHARS)));
    }
    Ok(())
}

/// The ops relabelling `connection_points` to `to`: `RemoveConnectionPoint` + `AddConnectionPoint` of each ID.
pub(crate) fn relabel_ops(doc: &Document, connection_points: &[ConnectionPointId], to: &ecad_model::PointLabel) -> Vec<Op> {
    let mut ops = Vec::new();
    for t in connection_points {
        let Some(x) = doc.connection_points().get(t) else { continue };
        if x.label.as_ref() == Some(to) {
            continue;
        }
        let mut after = x.clone();
        after.label = Some(to.clone());
        ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
        ops.push(Op::AddConnectionPoint { id: *t, connection_point: after });
    }
    ops
}

/// Where a level moves (`move_to`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MoveTo {
    /// The level drawn twice: to the next position of its type that lacks it.
    Next,
    /// Another type's levels: to a new position.
    New,
}

/// What `terminalblocklabel` is asked to change.
#[derive(Debug, Clone, Default)]
pub(crate) struct TerminalblocklabelInput {
    /// A terminal of the position (and its level).
    pub connection_point: Option<ConnectionPointId>,
    /// With `at` (or `position`): the strip.
    pub strip: Option<DeviceId>,
    /// The position's current label.
    pub at: Option<String>,
    /// With `strip`: the level (default 1).
    pub level: Option<u64>,
    /// The position's new label (trimmed).
    pub position: Option<String>,
    /// A level's own label (`Some(None)` clears it; trimmed).
    pub text: Option<Option<String>>,
    /// Move the level to another position.
    pub move_to: Option<MoveTo>,
}

/// A planned `terminalblocklabel` call.
#[derive(Debug, Clone, Default)]
pub(crate) struct TerminalblocklabelPlan {
    /// Empty: nothing to change.
    pub ops: Vec<Op>,
    /// The transaction's label.
    pub label: &'static str,
    pub message: String,
    /// The jumper bars, accessories and part lines that follow a relabel.
    pub lines: Vec<String>,
}

/// Plan `terminalblocklabel`.
///
/// # Errors
/// No such terminal, not a strip, a position or level the strip lacks, a label that does not read.
pub(crate) fn plan_terminal_block_label(doc: &Document, input: TerminalblocklabelInput) -> Result<TerminalblocklabelPlan, CmdError> {
    let TerminalblocklabelInput { connection_point, strip, at, level, position, text, move_to } = input;
    // Which strip and position: a terminal, or a strip and a position (`at`, else `position`
    // when only `text` is given).
    let (c, pos, n) = match (connection_point, strip) {
        (Some(t), _) => {
            let x = doc.connection_points().get(&t).ok_or(CmdError::NotFound(Noun::TerminalBlock))?;
            let pos = x.label.as_ref().map(ToString::to_string).ok_or(CmdError::refused("That terminal has no position label."))?;
            (x.device().ok_or(CmdError::NotFound(Noun::TerminalBlock))?, pos, tt::level_of(doc, t).0)
        }
        (None, Some(c)) => {
            let pos = match (&at, &text) {
                (Some(a), _) => a.clone(),
                (None, Some(_)) => position.clone().ok_or(CmdError::input("Name the position with `at`."))?,
                (None, None) => {
                    return Err(CmdError::input("Name the position to relabel with `at` (its current label), or give `connection_point`."));
                }
            };
            let n = level.map_or(1, |l| u32::try_from(l).unwrap_or(u32::MAX));
            (c, pos, n)
        }
        (None, None) => return Err(CmdError::input("`connection_point` or `strip` (hex id) is required")),
    };
    if crate::terminal_strips::strip_of(doc, c).is_none() {
        return Err(CmdError::refused("That device is not a terminal strip."));
    }
    let tag = crate::devices::tags::tag_words(doc, c);
    let positions = tt::positions(doc, c);
    let held = Held::of(doc, c);
    // A spare is a position with no level drawn.
    let spare = held.spare.iter().find(|(l, _)| *l == pos).map(|(l, ty)| tt::Position {
        label: l.clone(),
        ty,
        levels: Default::default(),
        mixed: Vec::new(),
    });
    let here = positions.iter().find(|x| x.label == pos).or(spare.as_ref());
    let here = here.ok_or_else(|| CmdError::refused(format!("{tag} has no position {pos}.")))?;
    if n == 0 || n > here.ty.count().max(1) && !here.levels.contains_key(&n) {
        return Err(CmdError::refused(format!("{tag}:{pos} has {} level{}.", here.ty.count(), if here.ty.count() == 1 { "" } else { "s" })));
    }
    let mut ops = Vec::new();
    let mut lines = Vec::new();
    let mut message = String::new();
    // Move one level (or another type's levels) to another position (Checks fixes).
    if let Some(m) = move_to {
        let who: Vec<ConnectionPointId> = match (m, connection_point) {
            (MoveTo::Next, Some(t)) => {
                // The drawing of `t`: every clamp of the symbol that shows it.
                let level = here.levels.get(&n).map(Vec::as_slice).unwrap_or_default();
                tt::drawings(doc, level).into_iter().find(|g| g.contains(&t)).unwrap_or_else(|| vec![t])
            }
            (MoveTo::New, Some(t)) => {
                let ty = tt::type_of_connection_point(doc, t);
                here.connection_points().filter(|x| tt::type_of_connection_point(doc, *x) == ty).collect()
            }
            _ => return Err(CmdError::input("`move_to` is \"next\" or \"new\", with `connection_point`.")),
        };
        let ty = who.first().map(|t| tt::type_of_connection_point(doc, *t)).ok_or(CmdError::refused("Nothing to move."))?;
        let mut chooser = tt::Chooser::new(doc, Some(c));
        let to = match m {
            MoveTo::Next => chooser.choose(doc, ty, Some(n), None),
            MoveTo::New => chooser.choose(doc, ty, None, None),
        }?;
        let rel = relabel_ops(doc, &who, &crate::devices::point_label(&to)?);
        // The whole terminal goes: what the strip holds for it goes along. Else it stays with the levels left.
        let whole = here.connection_points().all(|x| who.contains(&x));
        let (follow, fl) = if whole { crate::terminal_strips::accessories::follow_ops(doc, &rel)? } else { Default::default() };
        ops.extend(rel);
        ops.extend(follow);
        lines.extend(fl);
        message = format!("Moved {tag}:{pos} level {n} to position {to}.");
    } else if let Some(q) = &position
        && q != &pos
    {
        position_ok(q)?;
        if positions.iter().any(|x| &x.label == q) || spare.is_some() && held.is_spare(q) {
            return Err(CmdError::refused(format!("{tag} already has a position {q}. Pick another label, or swap them with Renumber.")));
        }
        if spare.is_some() {
            let plan = super::edit::spare_named(doc, c, &held, &pos, q)?;
            ops.extend(plan.ops);
            lines.extend(plan.lines);
            message = plan.message;
        } else {
            let ts: Vec<ConnectionPointId> = here.connection_points().collect();
            let rel = relabel_ops(doc, &ts, &crate::devices::point_label(q)?);
            let (follow, fl) = crate::terminal_strips::accessories::follow_ops(doc, &rel)?;
            ops.extend(rel);
            ops.extend(follow);
            lines.extend(fl);
            let levels = here.levels.len();
            message = format!("{tag}:{pos} is now {tag}:{q} ({levels} level{}).", if levels == 1 { "" } else { "s" });
        }
    }
    if let Some(t) = &text {
        // After a relabel the level's key is under the new position.
        let p_now = position.clone().filter(|_| move_to.is_none()).unwrap_or_else(|| pos.clone());
        if let Some(v) = t
            && (v.is_empty() || v.chars().count() > tt::MAX_LABEL_CHARS || v.chars().any(char::is_control))
        {
            return Err(CmdError::refused(format!("A level's label is 1 to {} characters, with no control characters.", tt::MAX_LABEL_CHARS)));
        }
        // The label goes on the position's block, which a relabel above takes to its new label; on the strip as those ops
        // leave it.
        let base = ops
            .iter()
            .rev()
            .find_map(|o| match o {
                Op::ModifyDevice { id, after, .. } if *id == c => Some(after.clone()),
                _ => None,
            })
            .or_else(|| doc.devices().get(&c).cloned())
            .ok_or(CmdError::NotFound(ecad_model::Noun::Strip))?;
        if let Some(s) = base.device_type.as_strip() {
            let mut s = s.clone();
            let level = u8::try_from(n).map_err(|_| CmdError::refused(format!("{tag}:{p_now} has no level {n}.")))?;
            let v = t.as_deref().map(ecad_model::objects::devices::LevelLabel::new).transpose();
            let v = v.map_err(|e| CmdError::refused(format!("A level's label: {e}.")))?;
            let on = if spare.is_some() { &p_now } else { &pos };
            let b = s.block_mut(on).ok_or_else(|| CmdError::refused(format!("{tag} has no position {pos}.")))?;
            match v {
                Some(v) => b.levels.insert(level, v),
                None => b.levels.remove(&level),
            };
            if base.device_type.as_strip() != Some(&s) {
                let after = ecad_model::Device { device_type: ecad_model::DeviceType::TerminalStrip(s), ..base.clone() };
                ops.push(Op::ModifyDevice { id: c, before: base, after });
            }
        }
        let lvl = tt::level_name(doc, c, here.ty, n);
        let words = match t {
            Some(v) => format!("{tag}:{p_now} level {lvl} shows {v}."),
            None => format!("{tag}:{p_now} level {lvl} shows its derived label again."),
        };
        message = if message.is_empty() { words } else { format!("{message} {words}") };
    }
    let label = if position.is_some() && move_to.is_none() { "Relabel position" } else { "Terminal label" };
    Ok(TerminalblocklabelPlan { ops, label, message, lines })
}

// ---------------------------------------------------------------- toposition

/// What `toposition` would do: the ops, the strip and position, and what goes with the device.
#[derive(Debug, Clone)]
pub(crate) struct ToPosition {
    pub ops: Vec<Op>,
    pub strip: DeviceId,
    pub position: String,
    /// Properties that go with the device: every one but `rating`, which moves to `rating.<p>`.
    pub lost: Vec<String>,
    /// The part number note, when the device's differs from the strip's fuse part.
    pub note: Option<String>,
    pub label: String,
}

impl ToPosition {
    /// The echo after the commit.
    pub(crate) fn message(&self) -> String {
        let mut message = format!("{}: the fuse terminal is now a fuse position.", self.label);
        if !self.lost.is_empty() {
            message.push_str(&format!(" Not kept: {}.", self.lost.join(", ")));
        }
        if let Some(n) = &self.note {
            message.push(' ');
            message.push_str(n);
        }
        message
    }
}

/// Plan `toposition`.
///
/// # Errors
/// Not a fuse terminal device, more than one symbol, no strip on its page, an unknown strip.
pub(crate) fn plan_toposition(
    doc: &Document, ids: &mut IdAllocator, device: DeviceId, strip: Option<DeviceId>, position: Option<&str>,
) -> Result<ToPosition, CmdError> {
    let comp = doc.devices().get(&device).ok_or(CmdError::NotFound(Noun::Device))?;
    let tag = crate::devices::tags::tag_words(doc, device);
    if crate::terminal_strips::strip_of(doc, device).is_some() {
        return Err(CmdError::refused(format!("{tag} is a terminal strip, not a fuse terminal device.")));
    }
    if crate::terminal_strips::fuse_terminal_block_of(doc, device).is_none() {
        return Err(CmdError::refused(format!(
            "{tag} is not a fuse terminal device. Make strip position turns a fuse terminal (fuse_terminal_block) into a strip position."
        )));
    }
    let reps: Vec<(RepresentationId, &Representation)> = doc.representations_of(Subject::Device(device)).collect();
    let [(rid, rep)] = reps.as_slice() else {
        let other = reps.get(1).map(|(r, _)| r.hex().get(..8).unwrap_or_default().to_string()).unwrap_or_default();
        return Err(CmdError::refused(if reps.is_empty() {
            format!("{tag} is not drawn; place it on a page first.")
        } else {
            format!("{tag} has other symbols ({other}); move them first.")
        }));
    };
    let (rid, rep) = (*rid, (*rep).clone());
    let page = rep.page;
    let no_item = || CmdError::refused("The device's symbol has no item.");
    let item = *rep.items.first().ok_or_else(no_item)?;
    let item_before = doc.items().get(&item).cloned().ok_or_else(no_item)?;
    let ItemKind::Symbol(inst) = &item_before.kind else { return Err(CmdError::refused("The device is not drawn as a symbol.")) };
    let here = inst.placement.origin;
    // The strip: named, else the nearest strip with a terminal on this page.
    let strip = match strip {
        Some(c) => {
            if c == device {
                return Err(CmdError::refused(format!("{tag} cannot become a position of itself. Name a terminal strip.")));
            }
            if crate::terminal_strips::strip_of(doc, c).is_none() {
                return Err(CmdError::refused(format!("{} is not a terminal strip.", crate::devices::tags::tag_words(doc, c))));
            }
            c
        }
        None => {
            let mut best: Option<(f64, DeviceId)> = None;
            let strips: std::collections::BTreeSet<DeviceId> = doc
                .representations_on(page)
                .filter_map(|(_, r)| match r.subject {
                    Subject::Device(c) if crate::terminal_strips::strip_of(doc, c).is_some() => Some(c),
                    _ => None,
                })
                .collect();
            for c in strips {
                for (_, _, pg, at) in crate::terminal_strips::drawn_points(doc, c) {
                    let d = at.dist(here);
                    if pg == page && d.is_finite() && best.is_none_or(|(b, _)| d < b) {
                        best = Some((d, c));
                    }
                }
            }
            best.map(|(_, c)| c).ok_or(CmdError::refused("Name a strip: there is none on this page."))?
        }
    };
    let stag = crate::devices::tags::tag_words(doc, strip);
    let starter = crate::devices::json::starter("terminal_block_fuse")?;
    let ty = tt::by_key(crate::symbols::StarterKey::TerminalBlockFuse).map(|t| tt::as_kept(doc, t)).ok_or(CmdError::refused("no fuse type"))?;
    let mut ops = Vec::new();
    let def = crate::symbols::drawn::definition_for(doc, ids, starter, &mut ops)?;
    let mut chooser = tt::Chooser::new(doc, Some(strip));
    let pos = chooser.choose(doc, ty, Some(1), position)?;
    let pos_label = crate::devices::point_label(&pos)?;
    let (tin, tout): (ConnectionPointId, ConnectionPointId) = (ids.fresh(), ids.fresh());
    ops.push(Op::AddConnectionPoint {
        id: tin,
        connection_point: ConnectionPoint {
            owner: strip.into(),
            label: Some(pos_label.clone()),
            key: Some(PointKey::Level { level: 1, clamp: 1 }),
            accepts: Default::default(),
            polarity: None,
            protective_earth: false,
            not_used: false,
            heading: None,
            seat: None,
            test_pulse: None,
            role: None,
        },
    });
    ops.push(Op::AddConnectionPoint {
        id: tout,
        connection_point: ConnectionPoint {
            owner: strip.into(),
            label: Some(pos_label),
            key: Some(PointKey::Level { level: 1, clamp: 2 }),
            accepts: Default::default(),
            polarity: None,
            protective_earth: false,
            not_used: false,
            heading: None,
            seat: None,
            test_pulse: None,
            role: None,
        },
    });
    // The device's points by key: `1` → clamp 1, `2` → clamp 2.
    let old: Vec<(ConnectionPointId, ConnectionPoint)> = doc.connection_points_of(device).map(|(t, x)| (t, x.clone())).collect();
    let mut moved = std::collections::BTreeMap::new();
    for (t, x) in &old {
        let to = match x.key.as_ref().and_then(PointKey::as_def) {
            Some("1") => tin,
            Some("2") => tout,
            _ => return Err(CmdError::refused(format!("{tag} has a connection point that is not 1 or 2; move its wires first."))),
        };
        moved.insert(*t, to);
    }
    // Its routes land on the strip's points; the commit's rewrite moves the wires.
    ops.extend(crate::wires::routes::repoint_ops(doc, &moved));
    ops.push(Op::UnlinkRepresentation { id: rid, rep: rep.clone() });
    let mut item_after = item_before.clone();
    if let ItemKind::Symbol(si) = &mut item_after.kind {
        si.definition = def;
    }
    ops.push(Op::ModifyItem { id: item, before: item_before, after: item_after });
    let d = crate::symbols::drawn::drawn(doc, starter)?;
    let mut cps = BTreeMap::new();
    for td in &d.connection_points {
        cps.insert(if td.key.clamp_number() == Some(1) { tin } else { tout }, td.at);
    }
    let new_rep: RepresentationId = ids.fresh();
    ops.push(Op::LinkRepresentation {
        id: new_rep,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(strip),
            page,
            form: rep.form,
            role: ecad_model::Role::TerminalBlockFuse,
            items: rep.items.clone(),
            connection_points: cps,
            locked: false,
            draws: Default::default(),
        },
    });
    for (t, x) in &old {
        ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
    }
    let props = comp.properties.clone();
    let keep: [&str; 0] = [];
    // Everything else goes with the device and is listed (no silent loss), its own
    // text placements included.
    let mut lost: Vec<String> = props.keys().filter(|k| !keep.contains(&k.as_str())).cloned().collect();
    // The fuse's typed rating becomes the position's. A note is no fuse
    // rating and a position has no note: it goes with the device and is listed.
    let typed = match &comp.device_type {
        ecad_model::DeviceType::Protection(
            ecad_model::objects::devices::Protection::Fuse(f) | ecad_model::objects::devices::Protection::FuseTerminalBlock(f),
        ) if f.rating != ecad_model::objects::devices::Fuse::default() => Some(&f.rating),
        _ => None,
    };
    // What the fuse supplies has no place on a strip position: it goes and is listed.
    if let ecad_model::DeviceType::Protection(
        ecad_model::objects::devices::Protection::Fuse(f) | ecad_model::objects::devices::Protection::FuseTerminalBlock(f),
    ) = &comp.device_type
        && f.serves.is_some()
    {
        lost.push("serves".to_string());
    }
    let label = ecad_model::objects::devices::PositionLabel::new(&pos).ok();
    let sd = doc.devices().get(&strip);
    if let (Some(f), Some(label), Some(sd)) = (typed, label, sd)
        && let ecad_model::DeviceType::TerminalStrip(s) = &sd.device_type
    {
        let mut s = s.clone();
        if let Some(b) = crate::terminal_strips::items::hold(&mut s, strip, &label, ty) {
            b.function = ecad_model::objects::devices::BlockFunction::Fuse(f.clone());
        }
        let after = ecad_model::Device { device_type: ecad_model::DeviceType::TerminalStrip(s), ..sd.clone() };
        ops.push(Op::ModifyDevice { id: strip, before: sd.clone(), after });
    } else if comp.rating_shown().is_some() {
        lost.push(ecad_model::objects::devices::RATING_KEY.into());
    }
    // The tag is a field of the device, and goes with it too.
    if !comp.tag.is_none() {
        lost.push(ecad_model::naming::tag::TAG_KEY.into());
    }
    lost.extend(ecad_model::TextField::ALL.into_iter().filter(|f| comp.text(*f).is_some()).map(|f| f.key().to_string()));
    // Its main part, by the word of its number.
    if comp.main.is_some() {
        lost.push(ecad_model::objects::devices::MANUFACTURER_PART_NO_KEY.into());
    }
    lost.sort();
    let strip_part = crate::terminal_strips::parts::resolved(doc, strip, &crate::terminal_strips::parts::Slot::Type(ty))
        .manufacturer_part_no()
        .map(str::to_string);
    let note = match (comp.manufacturer_part_no().map(str::to_string), &strip_part) {
        (Some(a), Some(b)) if a != *b => {
            Some(format!("{tag}'s part {a} differs from {stag}'s fuse terminal part {b}; set {stag}'s part if {a} is right."))
        }
        _ => None,
    };
    ops.extend(crate::devices::commands::device_links::unlink_ops(doc, &std::collections::BTreeSet::from([device])));
    ops.push(Op::DeleteDevice { id: device, device: comp.clone() });
    Ok(ToPosition { ops, strip, position: pos.clone(), lost, note, label: format!("{tag} \u{2192} {stag}:{pos}") })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run)

/// Where a level moves.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum MoveToParam {
    /// The next position of its type that lacks the level (a level drawn twice).
    Next,
    /// A new position (another type's levels).
    New,
}

/// Relabels a terminal block position, sets or clears one level's own label, or moves a level to another
/// position. The position is a terminal (`connection_point`), or `strip` with `at`. One transaction.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TerminalblocklabelParams {
    /// A terminal of the position (and its level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection_point: Option<ConnectionPointId>,
    /// The strip (with `at`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// The position's current label; with `position`, several as a list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<WordsParam>,
    /// With `strip`: the level (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u64>,
    /// The position's new label (relabels every level). Several count on from it in rail order, so it ends in a number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
    /// A level's own label; null clears it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub text: Option<Option<String>>,
    /// "next" or "new", with `connection_point`: move the level to another position.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub move_to: Option<MoveToParam>,
}

/// `terminalblocklabel`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TerminalblocklabelReply {
    /// Whether anything changed.
    pub changed: bool,
    /// What to tell the person.
    pub message: String,
    /// The jumper bars, accessories and part lines that follow a relabel.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lines: Vec<String>,
}
impl Reply for TerminalblocklabelReply {}

/// `terminalblocklabel`: relabel a position or a level, or move a level.
pub enum Terminalblocklabel {}
impl Request for Terminalblocklabel {
    const ID: &'static str = "terminalblocklabel";
    type Params = TerminalblocklabelParams;
    type Reply = TerminalblocklabelReply;
}

/// Number the positions `at` of `strip` on from `first`.
fn count_on(cx: &Cx<'_>, strip: Option<DeviceId>, at: &[String], first: Option<&str>) -> Result<Outcome<TerminalblocklabelReply>, CmdError> {
    let (Some(c), Some(first)) = (strip, first) else {
        return Err(CmdError::input("Several positions are numbered on: give their `strip` and the first one's `position`."));
    };
    let plan = super::edit::counted_from(cx.doc, c, &Held::of(cx.doc, c), at, first.trim())?;
    let answer = TerminalblocklabelReply { changed: !plan.ops.is_empty(), message: plan.message.clone(), lines: plan.lines };
    Ok(Outcome::edit_if_any(plan.label, plan.ops, answer).echo(Some(plan.message)))
}

impl Generic for Terminalblocklabel {
    const TITLE: &'static str = "Terminal Block Label";

    fn run(p: TerminalblocklabelParams, cx: &mut Cx<'_>) -> Result<Outcome<TerminalblocklabelReply>, CmdError> {
        let at = match p.at {
            Some(WordsParam::List(mut several)) if several.len() < 2 => several.pop(),
            Some(WordsParam::List(several)) => return count_on(cx, p.strip, &several, p.position.as_deref()),
            Some(WordsParam::Text(one)) => Some(one),
            None => None,
        };
        let input = TerminalblocklabelInput {
            connection_point: p.connection_point,
            strip: p.strip,
            at,
            level: p.level,
            position: p.position.map(|x| x.trim().to_string()),
            text: p.text.map(|t| t.map(|t| t.trim().to_string())),
            move_to: p.move_to.map(|m| match m {
                MoveToParam::Next => MoveTo::Next,
                MoveToParam::New => MoveTo::New,
            }),
        };
        let plan = plan_terminal_block_label(cx.doc, input)?;
        if plan.ops.is_empty() {
            let nothing = "Nothing to change.";
            return Ok(Outcome::answer(TerminalblocklabelReply { changed: false, message: nothing.into(), lines: Vec::new() }).echo(Some(nothing)));
        }
        let answer = TerminalblocklabelReply { changed: true, message: plan.message.clone(), lines: plan.lines };
        Ok(Outcome::edit(plan.label, plan.ops, answer).echo(Some(plan.message)))
    }
}

// ---------------------------------------------------------------- toposition

/// A fuse terminal device becomes a fuse position of a strip, its wires and rating kept. One transaction.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TopositionParams {
    /// The fuse terminal device.
    pub device: DeviceId,
    /// The strip (default: the nearest strip on its page).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strip: Option<DeviceId>,
    /// The position's label (default the next free one).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<String>,
}

/// `toposition`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TopositionReply {
    /// Always true: a device that cannot become a position is refused.
    pub changed: bool,
    /// The strip.
    pub strip: DeviceId,
    /// The new position's label.
    pub position: String,
    /// The device's properties not kept.
    pub lost: Vec<String>,
    /// The part number note, when the device's part differs from the strip's fuse part.
    pub note: Option<String>,
    /// What to tell the person.
    pub message: String,
}
impl Reply for TopositionReply {}

/// `toposition`: a fuse terminal device becomes a strip position.
pub enum Toposition {}
impl Request for Toposition {
    const ID: &'static str = "toposition";
    type Params = TopositionParams;
    type Reply = TopositionReply;
}

impl Generic for Toposition {
    const TITLE: &'static str = "Make Strip Position";

    fn run(p: TopositionParams, cx: &mut Cx<'_>) -> Result<Outcome<TopositionReply>, CmdError> {
        let plan = plan_toposition(cx.doc, cx.ids, p.device, p.strip, p.position.as_deref())?;
        let message = plan.message();
        let answer = TopositionReply {
            changed: true,
            strip: plan.strip,
            position: plan.position.clone(),
            lost: plan.lost.clone(),
            note: plan.note.clone(),
            message: message.clone(),
        };
        Ok(Outcome::edit(plan.label, plan.ops, answer).echo(Some(message)))
    }
}
