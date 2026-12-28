//! `stripposition` with `swap`: the wires on a terminal's clamp 1 land on its clamp 2, and those on clamp 2 on clamp 1.
//!
//! # Semantics
//! - Which clamp a wire is on is read from the drawing, so the terminal's symbols are turned over where they are: the same
//!   place on the page is the other clamp. Each connection point stays at its place with the wire on it, and takes the
//!   other clamp's key, so no wire or line changes.
//! - A fuse or a disconnect parts its two clamps, so a jumper bar on one follows the wires it joins to the other clamp. A
//!   bar joins one row of clamps, so all its fuse and disconnect terminals are swapped together or none. A bar on any
//!   other terminal joins both clamps, and stays.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::{PI, TAU};

use ecad_model::geometry::units::Radians;
use ecad_model::objects::devices::TerminalStrip;
use ecad_model::{ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, Document, ItemKind, Op, Placement, Pt, StripItemId, Subject};

use super::edit::Plan;
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks as tt;

/// A way to turn a symbol over: where a place in its own frame goes, and its placement after.
#[derive(Clone, Copy)]
enum Turn {
    /// Top to bottom, left and right as they were: its number stays on its side.
    Over,
    /// Left to right: a whole terminal, whose clamps are at its sides.
    Across,
    /// Half a turn: a terminal with wires at its top and its side.
    Half,
}

impl Turn {
    const ALL: [Turn; 3] = [Turn::Over, Turn::Across, Turn::Half];

    fn at(self, p: Pt) -> Pt {
        match self {
            Turn::Over => Pt::new(p.x, -p.y),
            Turn::Across => Pt::new(-p.x, p.y),
            Turn::Half => Pt::new(-p.x, -p.y),
        }
    }

    fn placed(self, p: Placement) -> Placement {
        let half = |r: Radians| {
            let t = (r.0 + PI).rem_euclid(TAU);
            Radians(if TAU - t < 1e-9 || t < 1e-9 { 0.0 } else { t })
        };
        match self {
            Turn::Over => Placement { rotation: half(p.rotation), mirror: !p.mirror, ..p },
            Turn::Across => Placement { mirror: !p.mirror, ..p },
            Turn::Half => Placement { rotation: half(p.rotation), ..p },
        }
    }
}

/// The first turn that puts each point of `shown` on another of them, and each one a wire is on (`wired`) on the other
/// clamp: which point is at the place each one takes in the symbol.
fn turned(doc: &Document, shown: &[(ConnectionPointId, Pt)]) -> Option<(Turn, BTreeMap<ConnectionPointId, ConnectionPointId>)> {
    Turn::ALL.into_iter().find_map(|t| {
        let mut map = BTreeMap::new();
        for (id, at) in shown {
            let (other, _) = shown.iter().find(|(_, q)| q.near(t.at(*at), 1e-6))?;
            let wired = doc.routes_at(*id).next().is_some();
            if wired && tt::level_of(doc, *id).1 == tt::level_of(doc, *other).1 {
                return None;
            }
            map.insert(*id, *other);
        }
        (!map.is_empty()).then_some((t, map))
    })
}

/// Plan the swap of positions `at` of strip `c`.
///
/// # Errors
/// No position named, one that is not drawn, or a jumper bar on fuse or disconnect terminals only some of which are named.
pub(super) fn plan_swap(doc: &Document, c: DeviceId, device: &Device, typed: &TerminalStrip, tag: &str, at: &[String]) -> Result<Plan, CmdError> {
    if at.is_empty() {
        return Err(CmdError::input("Name the position to swap with `at`."));
    }
    let all = tt::positions(doc, c);
    let going: BTreeSet<&str> = at.iter().map(String::as_str).collect();
    let here: Vec<&tt::Position> = all.iter().filter(|p| going.contains(p.label.as_str())).collect();
    if let Some(a) = at.iter().find(|a| !here.iter().any(|p| &p.label == *a)) {
        return Err(CmdError::refused(format!("{tag}:{a} is not drawn, so no wire is on it.")));
    }
    let strip = with_bars_swapped(typed, tag, &all, &going)?;
    let points: BTreeSet<ConnectionPointId> = here.iter().flat_map(|p| p.connection_points()).collect();
    let mut ops = Vec::new();
    let mut map = BTreeMap::new();
    for (rid, r) in doc.representations_of(Subject::Device(c)) {
        let shown = crate::devices::merge::shown_connection_points(doc, c, r);
        if !shown.iter().any(|(t, _)| points.contains(t)) {
            continue;
        }
        let (turn, moved) = turned(doc, &shown)
            .ok_or_else(|| CmdError::refused(format!("The symbol of {tag}:{} cannot be turned over with its wires on it.", at.join(", "))))?;
        for i in &r.items {
            let Some(item) = doc.items().get(i) else { continue };
            let mut after = item.clone();
            if let ItemKind::Symbol(s) = &mut after.kind {
                s.placement = turn.placed(s.placement);
                ops.push(Op::ModifyItem { id: *i, before: item.clone(), after });
            }
        }
        // A symbol that names no places finds its points by key.
        let mut after = r.clone();
        for (t, p) in &r.connection_points {
            if let Some(q) = moved.get(t).and_then(|o| r.connection_points.get(o)) {
                after.connection_points.insert(*t, *q);
                debug_assert!(q.near(turn.at(*p), 1e-6));
            }
        }
        if after != *r {
            ops.push(Op::ModifyRepresentation { id: rid, before: r.clone(), after });
        }
        map.extend(moved);
    }
    for (t, other) in &map {
        let (Some(x), Some(o)) = (doc.connection_points().get(t), doc.connection_points().get(other)) else { continue };
        ops.push(Op::RemoveConnectionPoint { id: *t, connection_point: x.clone() });
        ops.push(Op::AddConnectionPoint { id: *t, connection_point: ConnectionPoint { key: o.key.clone(), ..x.clone() } });
    }
    if &strip != typed {
        let after = Device { device_type: DeviceType::TerminalStrip(strip), ..device.clone() };
        ops.push(Op::ModifyDevice { id: c, before: device.clone(), after });
    }
    let labels = at.join(", ");
    Ok(Plan {
        ops,
        label: format!("Swap top and bottom of {tag}:{labels}"),
        message: format!("Swapped {tag}:{labels}: the wires of clamp 1 are on clamp 2, and those of clamp 2 on clamp 1."),
        position: at.first().cloned(),
        lines: Vec::new(),
    })
}

/// `typed` with its jumper bars on the other clamp of the fuse and disconnect terminals `going`.
fn with_bars_swapped(typed: &TerminalStrip, tag: &str, all: &[tt::Position], going: &BTreeSet<&str>) -> Result<TerminalStrip, CmdError> {
    let mut strip = typed.clone();
    let parting: BTreeSet<&str> = all.iter().filter(|p| p.ty.breaks).map(|p| p.label.as_str()).collect();
    let labels: BTreeMap<StripItemId, &str> = typed.blocks().map(|(id, b)| (id, b.label.as_str())).collect();
    for j in strip.jumper_bars.values_mut() {
        let on: Vec<&str> = j.ends.iter().filter_map(|e| labels.get(&e.item).copied()).filter(|l| parting.contains(l)).collect();
        let Some(one) = on.iter().find(|l| going.contains(*l)) else { continue };
        if let Some(left) = on.iter().find(|l| !going.contains(*l)) {
            let text = typed.positions_of(j).text();
            return Err(CmdError::refused(format!(
                "Jumper bar {text} joins {tag}:{one} to {tag}:{left} on one side of the terminals. Swap all its terminals together, or take the \
                 bar off first."
            )));
        }
        for e in &mut j.ends {
            if labels.get(&e.item).is_some_and(|l| going.contains(l) && parting.contains(l)) {
                e.clamp = if e.clamp == 1 { 2 } else { 1 };
            }
        }
    }
    Ok(strip)
}
