// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! JOIN: lines on one line and arcs on one circle into one, gaps bridged; else shapes that meet end to end into a polyline.
//!
//! # Semantics
//! - The first shape that can be joined is the source: the result has its look and, but for a line or an arc that becomes a
//!   polyline, its handle.
//! - A shape that meets the chain at neither end stays as it is.

use std::collections::{HashSet, VecDeque};

use serde_json::Value;

use super::params::{bool_or, made, say, targets};
use super::select::is_locked;
use super::then::{SelectThen, Then, finished};
use crate::own::doc::{Arc, Circle, Drawing, EntityKind, Handle, Line, LwPolyline};
use crate::own::geom::{self, EPS, PolyVertex, TAU, Vec2, arc_to_bulge, ccw_sweep, norm_angle};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("join", "Join", run)
            .menu(&["Modify", "Join"])
            .alias(&["j"])
            .params("{handles?, close?: bool (a single arc becomes its circle)}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Join::default())))),
    ]
}

/// How near ends meet, and how near lines and arcs lie to one line or circle.
const NEAR: f64 = 1e-6;

/// The shapes that can be joined, each once.
fn joinable(d: &Drawing, shapes: &[Handle]) -> Vec<Handle> {
    let mut seen = HashSet::new();
    let can = |h: Handle| match d.entity(h).map(|e| &e.kind) {
        Some(EntityKind::Line(_)) => true,
        Some(EntityKind::Arc(a)) => a.radius > EPS,
        Some(EntityKind::LwPolyline(p)) => !p.closed,
        _ => false,
    };
    shapes.iter().copied().filter(|h| can(*h) && seen.insert(*h)).collect()
}

/// The shapes as lines, when they all are.
fn lines<'a>(d: &'a Drawing, shapes: &[Handle]) -> Option<Vec<&'a Line>> {
    shapes.iter().map(|h| if let EntityKind::Line(l) = &d.entity(*h)?.kind { Some(l) } else { None }).collect()
}

fn arcs<'a>(d: &'a Drawing, shapes: &[Handle]) -> Option<Vec<&'a Arc>> {
    shapes.iter().map(|h| if let EntityKind::Arc(a) = &d.entity(*h)?.kind { Some(a) } else { None }).collect()
}

/// The one line the lines make, the way the first runs, when they all lie on it.
fn one_line(lines: &[&Line]) -> Option<EntityKind> {
    let [first, _, ..] = lines else { return None };
    let on = geom::Line::new(first.a.xy(), first.b.xy());
    let ends = || lines.iter().flat_map(|l| [l.a.xy(), l.b.xy()]);
    if on.len() <= 0.0 || !ends().all(|p| (p - on.a).cross(on.dir()).abs() < NEAR) {
        return None;
    }
    let (from, to) = ends().map(|p| (p - on.a).dot(on.dir())).fold((0.0, on.len()), |(lo, hi): (f64, f64), t| (lo.min(t), hi.max(t)));
    let at = |t: f64| (on.a + on.dir() * t).to3(first.a.z);
    Some(EntityKind::Line(Line { a: at(from), b: if to > on.len() { at(to) } else { first.b } }))
}

/// How far round from the start of the first arc they all reach, when they lie on one circle.
fn reach(arcs: &[&Arc]) -> Option<f64> {
    let [first, _, ..] = arcs else { return None };
    let on = |a: &&Arc| a.center.xy().dist(first.center.xy()) < NEAR && (a.radius - first.radius).abs() < NEAR;
    let far = |a: &&Arc| norm_angle(a.start - first.start) + ccw_sweep(a.start, a.end);
    arcs.iter().all(on).then(|| arcs.iter().map(far).fold(0.0, f64::max))
}

fn all_round(arcs: &[&Arc]) -> bool {
    reach(arcs).is_some_and(|far| far > TAU - NEAR)
}

/// A piece of the chain: a line, an arc or one segment of a polyline, in the direction the chain runs.
#[derive(Clone, Copy)]
struct Link {
    of: Handle,
    start: Vec2,
    end: Vec2,
    bulge: f64,
    /// A polyline's segment has widths of its own.
    widths: Option<(f64, f64)>,
}

impl Link {
    fn turned(self) -> Self {
        let widths = self.widths.map(|(a, b)| (b, a));
        Link { start: self.end, end: self.start, bulge: -self.bulge, widths, ..self }
    }
}

/// `own` keeps the widths of the polyline's corners; else they are those it is drawn with.
fn links(d: &Drawing, h: Handle, own: bool) -> Vec<Link> {
    let link = |start, end, bulge, widths| Link { of: h, start, end, bulge, widths };
    match d.entity(h).map(|e| &e.kind) {
        Some(EntityKind::Line(l)) => vec![link(l.a.xy(), l.b.xy(), 0.0, None)],
        Some(EntityKind::Arc(a)) => {
            let arc = geom::Arc::new(a.center.xy(), a.radius, a.start, a.end);
            vec![link(arc.start_point(), arc.end_point(), arc_to_bulge(arc.sweep()), None)]
        }
        Some(EntityKind::LwPolyline(p)) => {
            let widths = |v: &PolyVertex| if own || p.const_width <= 0.0 { (v.start_width, v.end_width) } else { (p.const_width, p.const_width) };
            p.vertices.iter().zip(p.vertices.iter().skip(1)).map(|(a, b)| link(a.p, b.p, a.bulge, Some(widths(a)))).collect()
        }
        _ => Vec::new(),
    }
}

fn is_closed(chain: &VecDeque<Link>) -> bool {
    chain.front().zip(chain.back()).is_some_and(|(a, b)| a.start.near(b.end, NEAR))
}

/// The chain from the first shape on: each next that has an end at one of its ends, until it closes.
fn chain(mut shapes: Vec<Vec<Link>>) -> VecDeque<Link> {
    if shapes.is_empty() {
        return VecDeque::new();
    }
    let mut chain: VecDeque<Link> = shapes.remove(0).into();
    if chain.iter().all(|l| l.start.near(l.end, NEAR)) {
        return chain;
    }
    while let Some((head, tail)) = chain.front().zip(chain.back()).map(|(a, b)| (a.start, b.end)) {
        let ends = |links: &[Link]| Some((links.first()?.start, links.last()?.end));
        let near = |a: Vec2, b: Vec2| a.near(b, NEAR);
        let meets = |links: &Vec<Link>| ends(links).is_some_and(|(a, b)| near(a, tail) || near(b, tail) || near(a, head) || near(b, head));
        let Some(links) = shapes.iter().position(meets).map(|i| shapes.remove(i)) else { break };
        let Some((a, b)) = ends(&links) else { break };
        // One that fits in more than one way: a polyline goes by its first corner, before the chain sooner than after it; a
        // line or an arc goes by its end, after the chain sooner than before it.
        let polyline = links.first().is_some_and(|l| l.widths.is_some());
        let (before, turned) = match polyline {
            true if near(a, head) => (true, true),
            true if near(a, tail) => (false, false),
            true => (near(b, head), !near(b, head)),
            false if near(b, tail) => (false, true),
            false if near(a, head) => (true, true),
            false => (!near(a, tail), false),
        };
        let links: Vec<Link> = if turned { links.into_iter().rev().map(Link::turned).collect() } else { links };
        if before {
            links.into_iter().rev().for_each(|l| chain.push_front(l));
        } else {
            chain.extend(links);
        }
        if is_closed(&chain) {
            break;
        }
    }
    chain
}

/// The polyline a chain makes. `source` is the first shape, when it is a polyline: lines and arcs take its widths.
fn polyline(chain: &VecDeque<Link>, source: Option<&LwPolyline>, plain: bool) -> LwPolyline {
    let const_width = source.filter(|_| plain).map_or(0.0, |p| p.const_width);
    let widths = |v: Option<&PolyVertex>| match source {
        Some(p) if !plain && p.const_width > 0.0 => (p.const_width, p.const_width),
        _ => v.map_or((0.0, 0.0), |v| (v.start_width, v.end_width)),
    };
    let head = widths(source.and_then(|p| p.vertices.first()));
    let tail = widths(source.and_then(|p| p.vertices.last()));
    let mut past = false;
    let corner = |l: &Link| {
        past |= l.widths.is_some();
        let (start_width, end_width) = l.widths.unwrap_or(if past { tail } else { head });
        PolyVertex { p: l.start, bulge: l.bulge, start_width, end_width }
    };
    let mut vertices: Vec<PolyVertex> = chain.iter().map(corner).collect();
    let closed = is_closed(chain);
    if !closed && let Some(last) = chain.back() {
        let (start_width, end_width) = if plain { tail } else { (0.0, 0.0) };
        vertices.push(PolyVertex { p: last.end, bulge: 0.0, start_width, end_width });
    }
    LwPolyline { vertices, closed, const_width, fill: source.and_then(|p| p.fill) }
}

/// Joins the shapes and gives the one they are now.
pub(super) fn join(s: &mut Session, shapes: &[Handle]) -> Result<Handle> {
    let d = s.doc()?;
    if shapes.iter().any(|h| is_locked(d, *h)) {
        return Err(say("An object is on a locked layer."));
    }
    let shapes = joinable(d, shapes);
    let too_few = || say("Select at least two objects to join.");
    let source = *shapes.first().ok_or_else(too_few)?;
    let in_line = lines(d, &shapes).and_then(|l| one_line(&l));
    let on_circle = arcs(d, &shapes).and_then(|a| Some((*a.first()?, reach(&a)?)));
    let (kind, keeps_handle, used) = if let Some(line) = in_line {
        (line, true, shapes)
    } else if let Some((first, far)) = on_circle {
        if far > TAU - NEAR {
            (EntityKind::Circle(Circle { center: first.center, radius: first.radius, fill: None }), false, shapes)
        } else {
            let end = if far > ccw_sweep(first.start, first.end) { norm_angle(first.start + far) } else { first.end };
            (EntityKind::Arc(Arc { end, ..first.clone() }), true, shapes)
        }
    } else {
        let kind_of = |h: Handle| d.entity(h).map(|e| &e.kind);
        let onto = if let Some(EntityKind::LwPolyline(p)) = kind_of(source) { Some(p) } else { None };
        let chain_of = |own: bool| chain(shapes.iter().map(|h| links(d, *h, own)).filter(|l| !l.is_empty()).collect());
        let mut links = chain_of(true);
        if shapes.len() < 2 {
            return Err(too_few());
        }
        if links.iter().all(|l| l.of == source) {
            return Err(say("Objects are not connected."));
        }
        // With another polyline in it the widths can differ along the way.
        let plain = onto.is_some() && !links.iter().any(|l| l.of != source && l.widths.is_some());
        if !plain {
            links = chain_of(false);
        }
        let used = shapes.into_iter().filter(|h| links.iter().any(|l| l.of == *h)).collect();
        (EntityKind::LwPolyline(polyline(&links, onto, plain)), onto.is_some(), used)
    };
    let common = d.entity(source).map(|e| e.common.clone()).unwrap_or_default();
    let d = s.doc_mut()?;
    for h in used.iter().filter(|h| !keeps_handle || **h != source) {
        d.remove_entity(*h);
    }
    let h = if keeps_handle {
        d.modify_entity(source, |e| e.kind = kind)?;
        source
    } else {
        d.add(common, kind)
    };
    s.set_selection(Vec::new());
    Ok(h)
}

/// Makes the one arc its circle.
fn close(s: &mut Session, shapes: &[Handle]) -> Result<Handle> {
    let refuse = || say("Close works on a single arc.");
    let [h] = shapes else { return Err(refuse()) };
    let d = s.doc()?;
    let circle = arcs(d, shapes).and_then(|a| a.first().map(|a| Circle { center: a.center, radius: a.radius, fill: None })).ok_or_else(refuse)?;
    if is_locked(d, *h) {
        return Err(say("An object is on a locked layer."));
    }
    s.doc_mut()?.modify_entity(*h, |e| e.kind = EntityKind::Circle(circle))?;
    s.set_selection(Vec::new());
    Ok(*h)
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    made(if bool_or(p, "close", false) { close(s, &shapes)? } else { join(s, &shapes)? })
}

#[derive(Default)]
struct Join {
    /// One arc was selected: these are picked to go with it, one by one.
    with: Vec<Handle>,
    asks_circle: bool,
}

impl Join {
    fn now(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        let all: Vec<Handle> = shapes.iter().chain(&self.with).copied().collect();
        let d = s.doc()?;
        let free = !all.iter().any(|h| is_locked(d, *h));
        if !self.asks_circle && free && arcs(d, &joinable(d, &all)).is_some_and(|a| all_round(&a)) {
            self.asks_circle = true;
            return Ok(Step::Continue);
        }
        match join(s, &all) {
            Ok(h) => {
                let d = s.doc()?;
                let joined = all.iter().filter(|o| d.entity(**o).is_none() || h == **o).count();
                let what = d.entity(h).map_or("", |e| e.kind.type_name()).to_ascii_lowercase();
                s.echo(format!("{joined} objects joined into 1 {what}"));
            }
            Err(e) => s.echo(e.to_string()),
        }
        Ok(Step::Done)
    }
}

impl Then for Join {
    fn name(&self) -> &'static str {
        "JOIN"
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        if shapes.len() == 1 && arcs(s.doc()?, shapes).is_some() { Ok(Step::Continue) } else { self.now(s, shapes) }
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if self.asks_circle {
            let ask = Prompt::new("Combined arc segments form a circle.  Convert to circle?", Accept::KEYWORD);
            return ask.kw(&["Yes", "No"]).default("Yes");
        }
        Prompt::new("Select arcs to join to source", Accept::POINT).kw(&["cLose"])
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        match i {
            Input::Keyword(k) if k == "No" => return Ok(Step::Done),
            Input::Keyword(k) if k == "cLose" => {
                close(s, shapes)?;
                s.echo("The arc is now a circle.");
                return finished(s);
            }
            Input::Point(p) => {
                let picked = s.pick_object(p, s.reach())?.filter(|h| !shapes.contains(h) && !self.with.contains(h));
                self.with.extend(picked);
            }
            Input::Enter | Input::Keyword(_) => return self.now(s, shapes),
            _ => {}
        }
        Ok(Step::Continue)
    }
}
