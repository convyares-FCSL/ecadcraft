//! A core that no longer runs with its cable: its wire was moved to a device in another place, while the cable's other
//! cores still run between the two places the cable goes to. The person is told, on the command line and the window's
//! intent line after the edit ([`moved`]) and in Checks ([`odd`]); the move is never refused and the cable never changed.
//!
//! # Semantics
//! - A core runs between the locations of the two devices its wire joins. Two devices in one location are one place, and
//!   a core with a device in no location is not judged. A core with no wire (spare, unplaced, landed at one end) runs
//!   nowhere.
//! - A core whose line also leads to both places the other cores run between (a drain lands on it, or it goes on beyond
//!   an arrow) has not left them.
//! - After an edit, a drain that lands on the line of a core that moved is not said as well: it is one move.
//! - Checks sees only the drawing as it stands: one core is the odd one when at least two others all run between the
//!   same places and it does not. A cable that splits any other way names no core.
//! - After an edit the core that moved is known, so one other core is enough to compare with, and a cable that branches
//!   says nothing when a core moves from one of its branches to another.
//!
//! Excludes: which end of the cable is which ([`super::ends`]).

use crate::locations::designations::{self, Aspect};
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{Cable, CableId, ConnectionPointId, Core, CorePosition, Document, Op, PageId, Pt, WireId};

use crate::checks::{About, Fill, Sentence};
use crate::wires::words::{number_known, point_words};

/// The two locations a wire runs between, sorted.
type Run = [String; 2];

/// A core that runs apart from its cable.
#[derive(Debug, Clone, PartialEq)]
pub struct Apart {
    /// The same in words, with what to do.
    pub said: Sentence,
    /// The end of its wire that is out of place, which may be on another page than the slash.
    pub page: Option<PageId>,
    pub at: Option<Pt>,
}

/// The location of the device `t` is on.
fn place(doc: &Document, t: ConnectionPointId) -> Option<String> {
    crate::locations::resolve(doc, doc.connection_points().get(&t)?.device()?).value
}

/// The places a wire with ends `ends` runs between; `None` when either is not known.
fn run_of(doc: &Document, ends: [ConnectionPointId; 2]) -> Option<Run> {
    let mut run = [place(doc, ends[0])?, place(doc, ends[1])?];
    run.sort();
    Some(run)
}

/// The cores of `cable` whose run is known: the core's place in the cable, its wire and its run.
fn runs(doc: &Document, cable: &Cable) -> Vec<(usize, WireId, Run)> {
    let run = |m: &Core| m.wire().and_then(|w| Some((w, run_of(doc, doc.wires().get(&w)?.ends)?)));
    cable.cores.iter().take(super::slash::MAX_CABLE_MEMBERS).enumerate().filter_map(|(i, m)| run(m).map(|(w, r)| (i, w, r))).collect()
}

/// A core by name: its label, else its place in the cable from 1.
fn core_name(i: usize, core: &Core) -> String {
    core.label_str().map_or_else(|| (i + 1).to_string(), str::to_string)
}

/// Whether the line of wire `w` also leads to both places of `run`, by a T or beyond an arrow: which two of its points
/// the wire joins is then the order they were drawn in, not where the core goes.
fn leads_to(doc: &Document, w: WireId, run: &Run) -> bool {
    use ecad_model::connectivity::wire_order::{points_of_line, wire_of_route};
    let Some(wire) = doc.wires().get(&w) else { return false };
    wire.ends.iter().flat_map(|t| doc.routes_at(*t)).filter(|r| wire_of_route(doc, *r) == Some(w)).any(|r| {
        let points = points_of_line(doc, r);
        run.iter().all(|p| points.iter().any(|t| place(doc, *t).as_ref() == Some(p)))
    })
}

/// The sentence for core `i` of `k`, on wire `w`, against the run `with` of the cable's other cores; `None` when
/// its line leads there as well.
fn said(doc: &Document, k: CableId, i: usize, w: WireId, with: &Run) -> Option<Apart> {
    let core = doc.cables().get(&k)?.cores.get(i)?;
    let ends = doc.wires().get(&w)?.ends;
    if leads_to(doc, w, with) {
        return None;
    }
    // The devices the other cores land on.
    let device = |t| doc.connection_points().get(&t).and_then(|x| x.device());
    let others = doc.cables().get(&k)?.cores.iter().filter_map(|m| doc.wires().get(&m.wire().filter(|x| *x != w)?));
    let shared: BTreeSet<_> = others.flat_map(|x| x.ends).filter_map(device).collect();
    // Each end with its place, the one the cable still goes to first.
    let mut at = ends.map(|t| (place(doc, t).unwrap_or_default(), point_words(doc, t), t));
    at.sort_by_key(|(l, p, t)| (!with.contains(l), device(*t).is_none_or(|d| !shared.contains(&d)), l.clone(), p.clone()));
    let [(from_place, from, _), (to_place, to, point)] = at;
    let [a, b] = if with[1] == from_place { [&with[1], &with[0]] } else { [&with[0], &with[1]] };
    let at = |l: &String| Fill::names(designations::about(doc, Aspect::Location, [l]), l.clone());
    // A wire with no number has no name a person knows, so it is left out.
    let said = match number_known(doc, w) {
        Some(number) => Sentence::new(
            "{name} core {core}, {wire}, runs {from} ({from_place}) to {to} ({to_place}); the cable's other cores run {a} to {b}. Move it back, or erase and redraw it to take it off the cable.",
        )
        .with("wire", Fill::own(format!("wire {number}"))),
        None => Sentence::new(
            "{name} core {core} runs {from} ({from_place}) to {to} ({to_place}); the cable's other cores run {a} to {b}. Move it back, or erase and redraw it to take it off the cable.",
        ),
    }
    .with("name", Fill::own(super::cable_title(doc, k)))
    .with("core", core_name(i, core))
    .with("from", Fill::own(from))
    .with("from_place", at(&from_place))
    .with("to", Fill::own(to))
    .with("to_place", at(&to_place))
    .with("a", at(a))
    .with("b", at(b))
    .also(Fill::name(About::Wire(w), ""));
    let (page, at) = crate::checks::places::connection_point_place(doc, point);
    Some(Apart { said, page, at })
}

/// The one core of cable `k` that runs between other places than all its other cores, in words (see the module).
pub(crate) fn odd(doc: &Document, k: CableId) -> Option<Apart> {
    let runs = runs(doc, doc.cables().get(&k)?);
    if runs.len() < 3 {
        return None;
    }
    // One of the first two is not the odd one.
    let shared = runs.iter().take(2).map(|x| &x.2).find(|r| runs.iter().filter(|x| x.2 == **r).count() == runs.len() - 1)?;
    let (i, w, _) = runs.iter().find(|x| x.2 != *shared)?;
    said(doc, k, *i, *w, shared)
}

/// What the edit whose ops are `ops` did to cables: a sentence for each core whose wire it moved away from the places
/// the cable's other cores run between. `doc` is as the edit left it. A core the edit put on the cable is not moved.
pub fn moved(doc: &Document, ops: &[Op]) -> Vec<Apart> {
    // The wires and cables as they were, from the first op that names each.
    let mut wires: BTreeMap<WireId, [ConnectionPointId; 2]> = BTreeMap::new();
    let mut cables: BTreeMap<CableId, &Cable> = BTreeMap::new();
    for op in ops {
        match op {
            Op::DeleteWire { id, wire } => {
                wires.entry(*id).or_insert(wire.ends);
            }
            Op::ModifyCable { id, before, .. } => {
                cables.entry(*id).or_insert(before);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    // A wire between other points is another wire, so a cable whose core moved has a changed record.
    for (k, was) in cables {
        let Some(now) = doc.cables().get(&k) else { continue };
        let ends_before = |w: WireId| wires.get(&w).copied().or_else(|| doc.wires().get(&w).map(|x| x.ends));
        // The core before the edit: `None` when it was not on the cable, or on no line.
        let before = |i: usize, core: &Core| {
            let same =
                was.cores.iter().enumerate().find(|(j, c)| if core.label.is_some() { c.label == core.label } else { *j == i && c.label.is_none() });
            same.map(|(_, c)| c.position).filter(|p| *p != CorePosition::Unplaced)
        };
        let mut left: Vec<(usize, WireId, Run, Option<Run>)> = Vec::new();
        let mut stayed: Vec<Run> = Vec::new();
        for (i, w, run) in runs(doc, now) {
            let Some(core) = now.cores.get(i) else { continue };
            let old = before(i, core);
            let old_ends = old.and_then(|p| p.wire()).and_then(ends_before);
            let same = |a: [ConnectionPointId; 2], b: [ConnectionPointId; 2]| a == b || a == [b[1], b[0]];
            if old.is_none() || doc.wires().get(&w).is_some_and(|x| old_ends.is_some_and(|o| same(o, x.ends))) {
                stayed.push(run);
            } else {
                left.push((i, w, run, old_ends.and_then(|o| run_of(doc, o))));
            }
        }
        let all_agree = stayed.windows(2).all(|p| p[0] == p[1]);
        // A drain on a moved core's line went with it: the core says so.
        let drain = |i: usize| now.cores.get(i).is_some_and(Core::is_drain);
        let ends = |w: WireId| doc.wires().get(&w).map(|x| x.ends).into_iter().flatten();
        let moved_to: BTreeSet<ConnectionPointId> = left.iter().filter(|x| !drain(x.0)).flat_map(|x| ends(x.1)).collect();
        for (i, w, run, old) in left {
            if stayed.contains(&run) || drain(i) && ends(w).any(|t| moved_to.contains(&t)) {
                continue;
            }
            let with = old.filter(|o| stayed.contains(o)).or_else(|| stayed.first().filter(|_| all_agree).cloned());
            out.extend(with.and_then(|r| said(doc, k, i, w, &r)));
        }
    }
    out
}
