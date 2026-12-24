// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! SHAPES: how long round and how large every closed shape is, where its middle lies and what is wrong with its outline.
//! LOOPS: the same for loose lines and arcs that meet end to end, and where those that don't close are open. Nothing changes.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::params::hex;
use super::reads::{asked, count, page, tolerance};
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{Arc, EPS, PolyVertex, Polyline, Vec2, arc_to_bulge, intersect_segments};
use crate::own::session::{CommandSpec, Result, Session};

use super::params::say;

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("shapes", "Analyze Shapes", shapes)
            .params(
                "{type?, layer?, window?: [[x, y], [x, y]], crossing?: bool (default true; false: entirely inside), tolerance? (how near \
                 two corners are one, default a billionth of the page), limit? (default 200), offset?} → {count, returned, offset, \
                 shapes: [{handle, type, layer, perimeter, area, winding: ccw|cw, centroid, selfIntersection: [x, y] | null (null past \
                 4000 edges), duplicateVertices: [{index, distance}]}], skipped: {type: {count, reason}}}",
            )
            .noundo(),
        CommandSpec::new("loops", "Implied Loops", loops)
            .params(
                "{tolerance? (how near ends meet, default a billionth of the page), limit? (default 200), offset?} → {count, returned, \
                 offset, loops: [{members, perimeter, area, winding: ccw|cw}], openChains: {count, chains: [{members, gap, at, ends, \
                 length}]}, junctions: {count, junctions: [{at, ends, members}]} (three or more ends in one place: left as they are)}",
            )
            .noundo(),
    ]
}

/// Most edges an outline is searched for where it crosses itself.
const MOST_EDGES: usize = 4000;

/// Where an outline first crosses itself.
fn crossing(p: &Polyline) -> Option<Vec2> {
    let edges = p.segments();
    if edges.len() > MOST_EDGES {
        return None;
    }
    let meets = |i: usize, j: usize| j == i + 1 || (i == 0 && j + 1 == edges.len());
    let pairs = edges.iter().enumerate().flat_map(|(i, a)| edges.iter().enumerate().skip(i + 1).map(move |(j, b)| (i, a, j, b)));
    pairs.filter(|(i, _, j, _)| !meets(*i, *j)).find_map(|(_, a, _, b)| intersect_segments(a, b).first().copied())
}

/// The closed outline of a shape, or why it has none.
fn outline(k: &EntityKind, near: f64) -> std::result::Result<Polyline, &'static str> {
    match k {
        EntityKind::LwPolyline(p) => {
            let mut vertices = p.vertices.clone();
            let meet = vertices.len() > 1 && vertices.first().zip(vertices.last()).is_some_and(|(a, b)| a.p.dist(b.p) <= near);
            if !p.closed {
                if !meet {
                    return Err("open");
                }
                vertices.pop();
            }
            if vertices.len() < 2 { Err("fewer than two vertices") } else { Ok(Polyline { vertices, closed: true }) }
        }
        EntityKind::Circle(c) => {
            let half = |p: Vec2| PolyVertex::with_bulge(p, 1.0);
            let (o, r) = (c.center.xy(), Vec2::X * c.radius);
            Ok(Polyline { vertices: vec![half(o + r), half(o - r)], closed: true })
        }
        EntityKind::Arc(_) => Err("open"),
        _ => Err("not a closed shape"),
    }
}

fn winding(signed: f64) -> &'static str {
    if signed < 0.0 { "cw" } else { "ccw" }
}

fn shapes(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let near = tolerance("shapes", d, p)?;
    let mut skipped: BTreeMap<&str, (usize, &str)> = BTreeMap::new();
    let mut found = Vec::new();
    for e in asked("shapes", d, p)? {
        let o = match outline(&e.kind, near) {
            Ok(o) => o,
            Err(why) => {
                skipped.entry(e.kind.type_name()).or_insert((0, why)).0 += 1;
                continue;
            }
        };
        let next = o.vertices.iter().skip(1).chain(o.vertices.first());
        let gaps = o.vertices.iter().zip(next).map(|(a, b)| a.p.dist(b.p)).enumerate().filter(|(_, gap)| *gap <= near);
        let twice: Vec<Value> = gaps.map(|(i, gap)| json!({ "index": i, "distance": gap })).collect();
        let signed = o.area();
        found.push(json!({
            "handle": e.handle.hex(), "type": e.kind.type_name(), "layer": e.common.layer,
            "perimeter": o.len(), "area": signed.abs(), "winding": winding(signed), "centroid": o.centroid().map(|c| [c.x, c.y]),
            "selfIntersection": crossing(&o).map(|c| [c.x, c.y]), "duplicateVertices": twice,
        }));
    }
    let mut out = page("shapes", p, "shapes", found, 200)?;
    let skipped: BTreeMap<_, _> = skipped.into_iter().map(|(k, (n, why))| (k, json!({ "count": n, "reason": why }))).collect();
    out.as_object_mut().into_iter().for_each(|o| drop(o.insert("skipped".into(), json!(skipped))));
    Ok(out)
}

/// Most ends compared with each other to find those that meet.
const MOST_PAIRS: usize = 100_000_000;

/// A line or an arc.
struct Piece {
    handle: Handle,
    ends: [Vec2; 2],
    arc: Option<Arc>,
}

fn piece(handle: Handle, k: &EntityKind) -> Option<Piece> {
    match k {
        EntityKind::Line(l) if l.a.xy().dist(l.b.xy()) > EPS => Some(Piece { handle, ends: [l.a.xy(), l.b.xy()], arc: None }),
        EntityKind::Arc(a) if a.radius > EPS => {
            let arc = Arc::new(a.center.xy(), a.radius, a.start, a.end);
            Some(Piece { handle, ends: [arc.start_point(), arc.end_point()], arc: Some(arc) })
        }
        _ => None,
    }
}

/// An end of a piece: which piece, and whether its second end.
type End = (usize, usize);

fn root(over: &[usize], mut i: usize) -> usize {
    while let Some(up) = over.get(i).copied().filter(|up| *up != i) {
        i = up;
    }
    i
}

/// The ends that meet, together.
fn meeting(pieces: &[Piece], near: f64) -> Result<Vec<Vec<End>>> {
    let ends: Vec<(Vec2, End)> = pieces.iter().enumerate().flat_map(|(i, p)| [(p.ends[0], (i, 0)), (p.ends[1], (i, 1))]).collect();
    let mut order: Vec<(usize, Vec2)> = ends.iter().enumerate().map(|(i, (p, _))| (i, *p)).collect();
    order.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    let mut over: Vec<usize> = (0..ends.len()).collect();
    let mut pairs = 0;
    for (n, (i, p)) in order.iter().enumerate() {
        for (j, q) in order.iter().skip(n + 1).take_while(|(_, q)| q.x - p.x <= near) {
            pairs += 1;
            if pairs > MOST_PAIRS {
                return Err(say("Too many lines and arcs end above one another to compare them all."));
            }
            if p.dist(*q) <= near {
                let (a, b) = (root(&over, *i), root(&over, *j));
                if let Some(up) = over.get_mut(a.min(b)) {
                    *up = a.max(b);
                }
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<End>> = BTreeMap::new();
    for (i, (_, end)) in ends.iter().enumerate() {
        groups.entry(root(&over, i)).or_default().push(*end);
    }
    Ok(groups.into_values().collect())
}

/// The pieces from `first` on, in through its end `into`, and whether each is run from its first end; `true`: it comes back
/// to the first.
fn walk(first: usize, into: usize, joined: &BTreeMap<End, End>, seen: &mut [bool]) -> (Vec<(usize, bool)>, bool) {
    let (mut chain, mut at) = (Vec::new(), (first, into));
    loop {
        match seen.get_mut(at.0) {
            Some(seen) if !*seen => *seen = true,
            _ => return (chain, at == (first, into)),
        }
        chain.push((at.0, at.1 == 0));
        match joined.get(&(at.0, 1 - at.1)) {
            Some(next) => at = *next,
            None => return (chain, false),
        }
    }
}

/// The chain as a closed outline. An arc is two halves, so that one all the way round is one too.
fn closed(pieces: &[Piece], chain: &[(usize, bool)]) -> Polyline {
    let corners = chain.iter().filter_map(|(i, on)| Some((pieces.get(*i)?, *on))).flat_map(|(p, on)| {
        let start = p.ends[usize::from(!on)];
        match p.arc {
            None => vec![PolyVertex::new(start)],
            Some(a) => {
                let bulge = arc_to_bulge(a.sweep() / 2.0) * if on { 1.0 } else { -1.0 };
                vec![PolyVertex::with_bulge(start, bulge), PolyVertex::with_bulge(a.mid_point(), bulge)]
            }
        }
    });
    Polyline { vertices: corners.collect(), closed: true }
}

fn loops(s: &mut Session, p: &Value) -> Result<Value> {
    let d = s.doc()?;
    let near = tolerance("loops", d, p)?;
    let limit = count("loops", p, "limit", 200)?;
    let pieces: Vec<Piece> = d.model.iter().filter_map(|e| piece(e.handle, &e.kind)).collect();
    let handles = |of: &mut dyn Iterator<Item = usize>| hex(&of.filter_map(|i| pieces.get(i)).map(|p| p.handle).collect::<Vec<_>>());
    let mut seen = vec![false; pieces.len()];
    let mut joined: BTreeMap<End, End> = BTreeMap::new();
    let mut junctions = Vec::new();
    for group in meeting(&pieces, near)? {
        match group[..] {
            // A line shorter than the tolerance meets itself; an arc that does is a circle.
            [a, b] if a.0 != b.0 || pieces.get(a.0).is_some_and(|p| p.arc.is_some()) => {
                joined.insert(a, b);
                joined.insert(b, a);
            }
            [_, _, _, ..] => {
                let places = group.iter().filter_map(|(i, end)| pieces.get(*i)?.ends.get(*end).copied());
                let at = places.fold(Vec2::ZERO, |sum, p| sum + p) / group.len() as f64;
                let mut members: Vec<usize> = group.iter().map(|(i, _)| *i).collect();
                members.dedup();
                for i in &members {
                    if let Some(seen) = seen.get_mut(*i) {
                        *seen = true;
                    }
                }
                junctions.push(json!({ "at": [at.x, at.y], "ends": group.len(), "members": handles(&mut members.into_iter()) }));
            }
            _ => {}
        }
    }
    joined.retain(|a, b| ![a.0, b.0].iter().any(|i| seen.get(*i).copied().unwrap_or(true)));
    let mut open = Vec::new();
    for i in 0..pieces.len() {
        let Some(free) = [0, 1].into_iter().find(|end| !joined.contains_key(&(i, *end))) else { continue };
        let (chain, _) = walk(i, free, &joined, &mut seen);
        let end = |of: Option<&(usize, bool)>, out: bool| of.and_then(|(i, on)| pieces.get(*i)?.ends.get(usize::from(*on == out)).copied());
        let Some((a, b)) = end(chain.first(), false).zip(end(chain.last(), true)) else { continue };
        let length: f64 = chain.iter().filter_map(|(i, _)| pieces.get(*i)).map(|p| p.arc.map_or(p.ends[0].dist(p.ends[1]), |a| a.len())).sum();
        let (at, members) = (a.mid(b), handles(&mut chain.iter().map(|(i, _)| *i)));
        open.push(json!({ "members": members, "gap": a.dist(b), "at": [at.x, at.y], "ends": [[a.x, a.y], [b.x, b.y]], "length": length }));
    }
    let mut found = Vec::new();
    for i in 0..pieces.len() {
        let (chain, true) = walk(i, 0, &joined, &mut seen) else { continue };
        if chain.is_empty() {
            continue;
        }
        let (o, members) = (closed(&pieces, &chain), handles(&mut chain.iter().map(|(i, _)| *i)));
        found.push(json!({ "members": members, "perimeter": o.len(), "area": o.area().abs(), "winding": winding(o.area()) }));
    }
    let mut out = page("loops", p, "loops", found, 200)?;
    if let Some(o) = out.as_object_mut() {
        let first = |all: Vec<Value>| all.into_iter().take(limit).collect::<Vec<_>>();
        o.insert("openChains".into(), json!({ "count": open.len(), "chains": first(open) }));
        o.insert("junctions".into(), json!({ "count": junctions.len(), "junctions": first(junctions) }));
    }
    Ok(out)
}
