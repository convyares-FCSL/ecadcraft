//! `locksymbols`: symbols locked in place, or unlocked.
//!
//! # Semantics
//! - A locked symbol stays where it is when it is moved, grabbed, lined up, turned or mirrored, alone or with others; what
//!   is moved with it still moves. Its lock is taken off to move it.
//! - It is a lock on the place alone: its device, its texts and its wires are edited as before, and it can be deleted.
//! - A copy of a locked symbol is not locked.
//!
//! Excludes: keeping it in place, which the drawing's edits do as they are recorded.

use std::collections::BTreeSet;

use ecad_model::{Document, Form, Op, Representation, RepresentationId, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::devices::tags::tag_words;
use crate::error::CmdError;

/// Locks device symbols in place, or unlocks them. A locked symbol is not moved, turned or mirrored; it can still be wired,
/// edited and deleted. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LocksymbolsParams {
    /// The symbols (their representation IDs, as `place` and `symbols` give them).
    pub symbols: Vec<RepresentationId>,
    /// Whether they are locked from now on.
    pub locked: bool,
}

/// The symbols whose lock changed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct LocksymbolsReply {
    pub changed: Vec<RepresentationId>,
}
impl Reply for LocksymbolsReply {}

/// `locksymbols`: lock symbols in place, or unlock them.
pub enum Locksymbols {}
impl Request for Locksymbols {
    const ID: &'static str = "locksymbols";
    type Params = LocksymbolsParams;
    type Reply = LocksymbolsReply;
}

/// Whether `r` can be locked: a symbol or a drawn box of a device.
pub fn can_lock(r: &Representation) -> bool {
    matches!(r.subject, Subject::Device(_)) && matches!(r.form, Form::Symbol | Form::Drawn)
}

/// The sentence for locked symbols that something would have moved: `alone` when nothing else moved with them.
pub fn stayed(doc: &Document, held: &BTreeSet<RepresentationId>, alone: bool) -> String {
    let tag = |r: &RepresentationId| match doc.representations().get(r).map(|r| r.subject) {
        Some(Subject::Device(c)) => Some(tag_words(doc, c)),
        _ => None,
    };
    let mut tags: Vec<String> = held.iter().filter_map(tag).collect();
    tags.sort();
    tags.dedup();
    let more = tags.len().saturating_sub(MOST_TAGS);
    tags.truncate(MOST_TAGS);
    let mut who = tags.join(", ");
    if more > 0 {
        who = format!("{who} and {more} more");
    }
    let (is, it) = if held.len() == 1 { ("is", "it") } else { ("are", "them") };
    if alone { format!("{who} {is} locked in place: unlock {it} to move {it}.") } else { format!("{who} {is} locked in place and stayed there.") }
}

/// Most tags the sentence names.
const MOST_TAGS: usize = 4;

impl Generic for Locksymbols {
    const TITLE: &'static str = "Lock Symbols";

    fn run(p: LocksymbolsParams, cx: &mut Cx<'_>) -> Result<Outcome<LocksymbolsReply>, CmdError> {
        let symbols: BTreeSet<RepresentationId> = p.symbols.iter().copied().collect();
        if symbols.is_empty() {
            return Err(CmdError::refused("No symbols were given."));
        }
        let mut ops = Vec::new();
        for id in &symbols {
            let r = cx.doc.representations().get(id).ok_or(CmdError::NotFound(ecad_model::Noun::Symbol))?;
            if !can_lock(r) {
                return Err(CmdError::refused("Only a device's symbol is locked in place."));
            }
            if r.locked != p.locked {
                ops.push(Op::ModifyRepresentation { id: *id, before: r.clone(), after: Representation { locked: p.locked, ..r.clone() } });
            }
        }
        let changed = ops.iter().filter_map(|o| if let Op::ModifyRepresentation { id, .. } = o { Some(*id) } else { None }).collect();
        Ok(Outcome::edit_if_any(if p.locked { "Lock in place" } else { "Unlock" }, ops, LocksymbolsReply { changed }))
    }
}
