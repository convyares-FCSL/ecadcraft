//! `plcflip`: a slot turned over on a page, its terminals from its top edge to its bottom one or back.
//!
//! # Semantics
//! - The whole slot on that page turns over: its cells, its terminals and its body. Its frame stays where it is, and each
//!   terminal keeps its place from left to right.
//! - The wires stay on their terminals. A wire that touches nothing else turns over with the slot. Any other is drawn on
//!   from its last leg, straight to its terminal's new place, so its far end does not move; the answer counts those that now cross the slot.
//! - Turned over twice, the slot and its wires are as they were.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::route::{Route, RouteEnd};
use ecad_model::{ConnectionPointId, DeviceId, Document, ItemKind, Op, PageId, Pt, RepresentationId, RouteId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::plc::draw::{FrameRect, crosses, runs_with_frames, turned_over};
use crate::plc::node::slot_named;
use crate::wires::grab;
use crate::wires::routes::RouteEdits;

/// Two places closer than this are one, mm.
const SAME: f64 = 1e-6;

/// Turns a slot over on the open page: its terminals go from its top edge to its bottom one, or back, and its wires with
/// them. One transaction.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlcflipParams {
    /// The slot: an ID or a tag.
    pub slot: String,
}

/// `plcflip`'s answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlcflipReply {
    /// The slot.
    pub slot: DeviceId,
    /// Whether its terminals are on its top edge now.
    pub top: bool,
    /// How many lines of wires were drawn again.
    pub wires: usize,
    /// How many of them cross the slot now, their other end being at the side its terminals were on.
    pub crossing: usize,
    /// What to tell the person.
    pub message: String,
}
impl Reply for PlcflipReply {}

/// `plcflip`: a slot turned over on a page.
pub enum Plcflip {}
impl Request for Plcflip {
    const ID: &'static str = "plcflip";
    type Params = PlcflipParams;
    type Reply = PlcflipReply;
}

impl Generic for Plcflip {
    const TITLE: &'static str = "Flip PLC Slot";

    fn run(p: PlcflipParams, cx: &mut Cx<'_>) -> Result<Outcome<PlcflipReply>, CmdError> {
        let doc = cx.doc;
        let slot = slot_named(doc, &p.slot)?;
        let who = crate::devices::tags::tag_words(doc, slot);
        let page = cx.page.ok_or_else(|| CmdError::refused("Open the page to flip the slot on."))?;
        let runs = runs_with_frames(doc, slot, page, cx.look);
        let Some((first, _)) = runs.first() else { return Err(CmdError::refused(format!("{who} is not on this page."))) };
        let top = first.dir > 0.0;
        let about: BTreeMap<RepresentationId, f64> = runs
            .iter()
            .flat_map(|(r, (_, _, low, high))| {
                let middle = (low + high) / 2.0;
                r.symbols.iter().map(move |s| (*s, middle))
            })
            .collect();
        let frames: Vec<FrameRect> = runs.iter().map(|(_, f)| *f).collect();
        let mut ops = Vec::new();
        let mut points = BTreeMap::new();
        for (rep, y) in &about {
            let Some(r) = doc.representations().get(rep) else { continue };
            for i in &r.items {
                let Some(item) = doc.items().get(i) else { continue };
                let mut after = item.clone();
                if let ItemKind::Symbol(s) = &mut after.kind {
                    s.placement = turned_over(s.placement, *y);
                    ops.push(Op::ModifyItem { id: *i, before: item.clone(), after });
                }
            }
        }
        for (t, rep, at) in ecad_model::connectivity::derive::connection_point_positions(doc, page) {
            if let Some(y) = about.get(&rep) {
                points.insert(t, Turned { from: at, about: *y });
            }
        }
        let lines = lines_after(doc, page, &points, &about);
        let wires = lines.len();
        let crossing = lines.values().filter(|r| crosses(&r.points, &frames)).count();
        let mut edits = RouteEdits::new(doc);
        for (r, after) in lines {
            if let Some(route) = edits.get(r) {
                *route = after;
            }
        }
        ops.extend(edits.ops());
        let edge = if top { "top" } else { "bottom" };
        let side = if top { "above" } else { "below" };
        let across = match crossing {
            0 => String::new(),
            1 => format!(" 1 wire now crosses the slot: move its device {side} it."),
            n => format!(" {n} wires now cross the slot: move their devices {side} it."),
        };
        let message = format!("Flipped {who}: its terminals are on its {edge} edge.{across}");
        Ok(Outcome::edit("Flip PLC slot", ops, PlcflipReply { slot, top, wires, crossing, message }).echo_message())
    }
}

/// A connection point that turns over.
#[derive(Debug, Clone, Copy)]
struct Turned {
    from: Pt,
    /// The level line it turns about.
    about: f64,
}

impl Turned {
    fn to(self) -> Pt {
        over(self.from, self.about)
    }
}

/// `p` turned over about the level line at `y`.
fn over(p: Pt, y: f64) -> Pt {
    Pt::new(p.x, 2.0 * y - p.y)
}

/// The lines of `page` that land on `points`, as they are once those have turned over.
fn lines_after(
    doc: &Document, page: PageId, points: &BTreeMap<ConnectionPointId, Turned>, symbols: &BTreeMap<RepresentationId, f64>,
) -> BTreeMap<RouteId, Route> {
    let landing: BTreeSet<RouteId> = points.keys().flat_map(|t| doc.routes_at(*t)).collect();
    let mut out = BTreeMap::new();
    for r in landing {
        let Some(was) = doc.routes().get(&r).filter(|x| x.page == page) else { continue };
        let tees: Vec<Pt> = doc.tees_of(r).filter_map(|t| tee_at(doc.routes().get(&t)?, r)).collect();
        let now = line_after(was, points, tees.is_empty());
        let on_it = |at: &Pt| now.along(*at).and_then(|(s, _)| now.point_at(s)).is_some_and(|(_, _, p)| p.near(*at, SAME));
        if !tees.iter().all(on_it) {
            // A branch would come off its line: the lines go with their points as in a drag.
            return dragged(doc, page, points, symbols);
        }
        out.insert(r, now);
    }
    out
}

/// Where `route` lands on route `r`.
fn tee_at(route: &Route, r: RouteId) -> Option<Pt> {
    route.ends.iter().find_map(|e| match e {
        RouteEnd::On { route, at } if *route == r => Some(*at),
        RouteEnd::On { .. } | RouteEnd::Point(_) | RouteEnd::Free => None,
    })
}

/// `was` once `points` have turned over; `alone` when no other line lands on it.
fn line_after(was: &Route, points: &BTreeMap<ConnectionPointId, Turned>, alone: bool) -> Route {
    let turned = |e: RouteEnd| e.point().and_then(|t| points.get(&t)).copied();
    let ends = was.ends.map(turned);
    let mut now = was.clone();
    let mut lines = ends.iter().flatten().map(|t| t.about);
    if let Some(y) = lines.next()
        && alone
        && lines.all(|z| (z - y).abs() < SAME)
        && was.ends.iter().zip(&ends).all(|(e, t)| t.is_some() || *e == RouteEnd::Free)
    {
        for p in &mut now.points {
            *p = over(*p, y);
        }
        return now;
    }
    let [start, finish] = ends;
    if let Some(t) = start {
        let before = length(&now.points);
        now.points.reverse();
        land(&mut now.points, t.to());
        now.points.reverse();
        // The places along it are counted from this end.
        let longer = length(&now.points) - before;
        now.label_at.iter_mut().chain(&mut now.length_at).for_each(|s| *s += longer);
    }
    if let Some(t) = finish {
        land(&mut now.points, t.to());
    }
    now
}

/// End `path` at `to`, straight over or under its last point: its last leg goes on or stops short, or it gets a leg.
fn land(path: &mut Vec<Pt>, to: Pt) {
    let Some(end) = path.last().copied() else { return };
    let upright = path.iter().rev().nth(1).is_some_and(|p| (p.x - end.x).abs() < SAME);
    if upright {
        path.pop();
    }
    if path.len() < 2 || path.last().is_some_and(|p| !p.near(to, SAME)) {
        path.push(to);
    }
}

fn length(path: &[Pt]) -> f64 {
    path.windows(2).filter_map(|w| Some(w.first()?.dist(*w.get(1)?))).sum()
}

/// The lines of `page` as a drag of `symbols` draws them.
fn dragged(
    doc: &Document, page: PageId, points: &BTreeMap<ConnectionPointId, Turned>, symbols: &BTreeMap<RepresentationId, f64>,
) -> BTreeMap<RouteId, Route> {
    let by = |from: Pt, y: f64| Pt::new(0.0, over(from, y).y - from.y);
    let origin = |rep: &RepresentationId| crate::devices::tags::rep_definition(doc, doc.representations().get(rep)?).map(|(_, pl)| pl.origin);
    let carried = grab::Carried {
        points: points.iter().map(|(t, x)| (*t, by(x.from, x.about))).collect(),
        symbols: symbols.iter().filter_map(|(rep, y)| Some((*rep, by(origin(rep)?, *y)))).collect(),
    };
    grab::plan(doc, page, &carried)
}
