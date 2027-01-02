//! `stripposition` with `type`: terminals become another type where they are on the rail.
//!
//! # Semantics
//! - A drawn terminal keeps its place, its label and its wires: each symbol is drawn where it is as the same level of the new
//!   type ([`Redrawn`]). A spare changes on the rail alone. The strip's offer has the new type in place of the old.
//! - A type with fewer levels than a terminal has drawn, or than a jumper bar joins, is refused: a level taken off is a
//!   terminal of its own ([`super::levels_apart`]), and only a person says so.
//! - A part of its own was the other type's, and goes, as the rating of a fuse that is no fuse any longer and the label of a
//!   level there is no more; the answer says so.
//! - What is that type already stays as it is.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::devices::{BlockFunction, TerminalStrip};
use ecad_model::{DeviceId, Document, IdAllocator};

use super::edit::{Change, Held, Plan, numbered_on};
use super::levels_apart::Redrawn;
use crate::error::CmdError;
use crate::terminal_strips::terminal_blocks::{self as tt, BlockType};

/// Plan `type` of the positions `at` (in rail order) of strip `c`.
///
/// # Errors
/// A level drawn or joined by a bar that `ty` does not have, a symbol of the whole terminal, or wires `ty` has no clamp for.
pub(super) fn plan_type(
    doc: &Document, ids: &mut IdAllocator, c: DeviceId, typed: &TerminalStrip, mut held: Held, at: &[String], ty: &'static BlockType,
) -> Result<Plan, CmdError> {
    let tag = held.tag.clone();
    let word = ty.name.to_lowercase();
    let going: Vec<&String> = at.iter().filter(|a| held.type_of(a) != Some(ty)).collect();
    let labels = if going.is_empty() { at.join(", ") } else { going.iter().map(|a| a.as_str()).collect::<Vec<_>>().join(", ") };
    if going.is_empty() {
        let message = format!("{tag}:{labels} is a {word} already.");
        return Ok(Plan { ops: Vec::new(), label: String::new(), message, position: at.first().cloned(), lines: Vec::new() });
    }
    let has = if ty.multi() { format!("{} levels", ty.count()) } else { "one level".to_string() };
    let mut strip = typed.clone();
    let mut left = BTreeSet::new();
    let all = tt::positions(doc, c);
    let mut draw = Redrawn::new(doc, ids, c, &tag);
    for a in &going {
        let here = all.iter().find(|p| p.label == **a);
        if let Some(n) = here.and_then(|p| p.levels.keys().max()).filter(|n| **n > ty.count()) {
            return Err(CmdError::refused(format!(
                "Level {n} of {tag}:{a} is drawn, and a {word} has {has}. Make that level a terminal of its own first."
            )));
        }
        let block = typed.blocks().find(|(_, b)| b.label.as_str() == a.as_str());
        if let Some((id, _)) = block
            && let Some(j) = typed.jumper_bars.values().find(|j| j.ends.iter().any(|e| e.item == id && u32::from(e.level) > ty.count()))
        {
            return Err(CmdError::refused(format!(
                "Jumper bar {} joins a level of {tag}:{a} that a {word} does not have. Take it off the bar first.",
                typed.positions_of(j).text()
            )));
        }
        if let Some(p) = here {
            draw.position(p, |n| (ty, n, a.to_string()))?;
        }
        if let Some(b) = strip.block_mut(a) {
            if b.part.take().is_some() {
                left.insert("part");
            }
            if !ty.is_fuse() && matches!(&b.function, BlockFunction::Fuse(f) if *f != Default::default()) {
                left.insert("rating");
            }
            crate::terminal_strips::items::set_type(b, ty);
            let levels = b.levels.len();
            b.levels.retain(|n, _| u32::from(*n) <= ty.count());
            if b.levels.len() < levels {
                left.insert("level label");
            }
        }
        let drawn = !held.is_spare(a);
        held.set(a, ty, drawn);
    }
    let ops = draw.done();
    let mut message = format!("{tag}:{labels} {} now a {word}.", if going.len() == 1 { "is" } else { "are each" });
    if !left.is_empty() {
        message.push_str(&format!(" Not kept: its own {}.", left.into_iter().collect::<Vec<_>>().join(", ")));
    }
    let change = Change {
        map: BTreeMap::new(),
        gone: BTreeSet::new(),
        joins: BTreeMap::new(),
        redrawn: BTreeSet::new(),
        counts: held.offer.is_some().then(|| held.counts()),
        ops,
        was: typed.clone(),
        strip,
        wanted: Vec::new(),
        made: Vec::new(),
        label: format!("Make {tag}:{labels} a {word}"),
        message,
        position: going.first().map(ToString::to_string),
    };
    numbered_on(doc, c, &held, change)
}
