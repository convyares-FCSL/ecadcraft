//! A dry run in words: what a command's transaction would change ([`diff`]) and the answer that
//! carries it ([`DryRun`]).
//!
//! The engine runs the command up to its commit and has the ledger try the transaction
//! ([`ecad_model::Ledger::trial`]) without recording it; this module only reads the documents
//! before and after and the ops tried. It reads the ops as objects once
//! ([`ecad_model::merge::state::objects_of`]), names them as the merge preview does, and compares
//! the nets of the connection points those objects reach.
//!
//! Excludes: running the command and trying its transaction (the engine's), and anything shown.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::merge::state::{Obj, holds, name_of, objects_of, page_in};
use ecad_model::{ConnectionPointId, Document, NetKey, Op, PageId};
use serde::Serialize;
use serde_json::Value;

use crate::wires::words::net_points;
use ecad_model::connectivity::wiring::net_number;

/// What `execute` with `dry_run` answers: what the command would record, and nothing recorded.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct DryRun {
    /// Always true: nothing was recorded.
    pub dry_run: bool,
    /// The transaction's label in the history (none: the command would record nothing).
    pub label: Option<String>,
    /// Every op the transaction would record, the commit's own passes included, each in its
    /// `.ecadproj` form.
    pub ops: Vec<Value>,
    /// What those ops would change.
    pub diff: Diff,
    /// The command's own reply, as it would be.
    pub reply: Value,
}

/// What a transaction would change, in words.
#[derive(Serialize, Debug, Clone, PartialEq, Default)]
pub struct Diff {
    /// Objects it would make.
    pub added: Vec<Object>,
    /// Objects it would change.
    pub changed: Vec<Object>,
    /// Objects it would remove.
    pub removed: Vec<Object>,
    /// How the nets of the connection points it reaches would change.
    pub nets: NetChanges,
}

/// One object a transaction would touch.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Object {
    /// Its kind in words (`device`, `wire`, `route`, …).
    pub kind: &'static str,
    /// Its ID (`project` for the project).
    pub id: String,
    /// Its name in words (`-K1`, `Wire 12`, `-K1:A1`, …).
    pub text: String,
    /// The page it lies on, when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<PageId>,
}

/// How nets would change.
#[derive(Serialize, Debug, Clone, PartialEq, Eq, Default)]
pub struct NetChanges {
    /// Nets that would become one.
    pub joined: Vec<Joined>,
    /// Nets that would come apart.
    pub split: Vec<Split>,
    /// Nets that would keep their points but change their wire number.
    pub renumbered: Vec<Renumbered>,
}

/// A net as a dry run shows it.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct NetSide {
    /// Its wire number (none: not numbered).
    pub number: Option<String>,
    /// Its device connection points in words, sorted (`-K1:A1`).
    pub points: Vec<String>,
}

/// Several nets becoming one.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Joined {
    /// The nets before.
    pub before: Vec<NetSide>,
    /// The net they would become.
    pub after: NetSide,
}

/// One net coming apart.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Split {
    /// The net before.
    pub before: NetSide,
    /// The nets it would become.
    pub after: Vec<NetSide>,
}

/// A net whose wire number would change.
#[derive(Serialize, Debug, Clone, PartialEq, Eq)]
pub struct Renumbered {
    /// Its device connection points in words.
    pub points: Vec<String>,
    /// The number before.
    pub from: Option<String>,
    /// The number after.
    pub to: Option<String>,
}

/// What `ops`, taking `before` to `after`, change: the objects they name, each added, changed or
/// removed, and the nets of the connection points those objects reach, before and after.
///
/// # Semantics
/// The cost follows the objects the ops name and their nets, not the project.
pub fn diff(before: &Document, after: &Document, ops: &[Op]) -> Diff {
    let mut d = Diff::default();
    for obj in objects_of(ops) {
        let (was, is) = (holds(before, obj), holds(after, obj));
        let list = match (was, is) {
            (false, true) => &mut d.added,
            (true, true) => &mut d.changed,
            (true, false) => &mut d.removed,
            // Made and removed in the same transaction: nothing left to show.
            (false, false) => continue,
        };
        let page = page_in(after, obj).or_else(|| page_in(before, obj));
        list.push(Object { kind: obj.kind(), id: obj.hex(), text: name_of(&[after, before], obj), page });
    }
    let objects = objects_of(ops);
    let mut points = BTreeSet::new();
    for doc in [before, after] {
        reached_points(doc, &objects, &mut points);
    }
    d.nets = net_changes(before, after, &points);
    d
}

/// The connection points the objects reach in `doc`: their own, a device's, a wire's ends and a
/// route's ends.
fn reached_points(doc: &Document, objects: &BTreeSet<Obj>, out: &mut BTreeSet<ConnectionPointId>) {
    for obj in objects {
        match *obj {
            Obj::ConnectionPoint(t) => {
                out.insert(t);
            }
            Obj::Device(c) => out.extend(doc.connection_points_of(c).map(|(t, _)| t)),
            Obj::Wire(w) => out.extend(doc.wires().get(&w).into_iter().flat_map(|w| w.ends)),
            Obj::Route(r) => out.extend(doc.routes().get(&r).into_iter().flat_map(|r| r.ends.iter().filter_map(|e| e.point()))),
            _ => {}
        }
    }
}

/// The nets of `points` in `doc`, each with the points of `points` it holds.
fn nets_of(doc: &Document, points: &BTreeSet<ConnectionPointId>) -> BTreeMap<NetKey, BTreeSet<ConnectionPointId>> {
    let conn = doc.connectivity();
    let mut out: BTreeMap<NetKey, BTreeSet<ConnectionPointId>> = BTreeMap::new();
    for t in points {
        if let Some(n) = conn.net_of_connection_point(*t) {
            out.entry(n).or_default().insert(*t);
        }
    }
    out
}

fn side(doc: &Document, key: NetKey) -> NetSide {
    match doc.connectivity().net(key) {
        Some(n) => NetSide { number: net_number(doc, n), points: net_points(doc, n) },
        None => NetSide { number: None, points: Vec::new() },
    }
}

/// How the nets of `points` change from `before` to `after`.
fn net_changes(before: &Document, after: &Document, points: &BTreeSet<ConnectionPointId>) -> NetChanges {
    let (nb, na) = (nets_of(before, points), nets_of(after, points));
    let net_in = |doc: &Document, t: &ConnectionPointId| doc.connectivity().net_of_connection_point(*t);
    let mut out = NetChanges::default();
    let mut moved: BTreeSet<(NetKey, NetKey)> = BTreeSet::new();
    let mut joined_after = BTreeSet::new();
    for (a, ts) in &na {
        let from: BTreeSet<NetKey> = ts.iter().filter_map(|t| net_in(before, t)).collect();
        if from.len() > 1 {
            joined_after.insert(*a);
            out.joined.push(Joined { before: from.iter().map(|b| side(before, *b)).collect(), after: side(after, *a) });
        }
        moved.extend(from.into_iter().map(|b| (b, *a)));
    }
    let mut split_before = BTreeSet::new();
    for (b, ts) in &nb {
        let to: BTreeSet<NetKey> = ts.iter().filter_map(|t| net_in(after, t)).collect();
        if to.len() > 1 {
            split_before.insert(*b);
            out.split.push(Split { before: side(before, *b), after: to.iter().map(|a| side(after, *a)).collect() });
        }
    }
    for (b, a) in moved {
        if joined_after.contains(&a) || split_before.contains(&b) {
            continue;
        }
        let (was, is) = (side(before, b), side(after, a));
        if was.number != is.number {
            out.renumbered.push(Renumbered { points: is.points, from: was.number, to: is.number });
        }
    }
    out
}
