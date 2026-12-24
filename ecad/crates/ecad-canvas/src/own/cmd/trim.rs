// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! TRIM and EXTEND. `trim_shape` says what happens to one shape.
//!
//! # Semantics
//! - Quick mode: every shape is an edge, and one that no edge crosses is erased. Standard mode asks for the edges first.
//! - A fence or a crossing window trims every shape it touches, one after the other, each against what the last left.
//! - With Shift held, TRIM extends and EXTEND trims.
//! - Undo takes back one answer.

use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::erase::erase;
use super::params::{bad, hex, point_param, points_param, say, targets};
use super::path::Path;
use super::pline::poly;
use super::select::is_locked;
use super::then::line;
use super::trim_shape::{Edges, Refusal, extend, replace, trim};
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{Bounds2, Line, PolyVertex, Segment, Vec2, intersect_segments};
use crate::own::pick::{select_fence, select_window, tolerance};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("trim", "Trim", |s, p| run(s, p, false))
            .menu(&["Modify", "Trim"])
            .alias(&["tr"])
            .params(
                "{handle, pick: [x,y]} | {fence: [[x,y],...]} | {crossing: [[x,y],[x,y]]}; edges?: [hex] (default: every object), \
                 edgeMode?: \"extend\"|\"none\" (edges run on past their ends), mode?: \"quick\" (an object no edge crosses is erased) | \
                 \"standard\" (default). `pick` is on the portion that goes, away from a cut. A polyline that is an edge also cuts itself.",
            )
            .interactive(|_| Ok(Box::new(TrimM::new(false)))),
        CommandSpec::new("extend", "Extend", |s, p| run(s, p, true))
            .menu(&["Modify", "Extend"])
            .alias(&["ex"])
            .params(
                "{handle, pick: [x,y]} | {fence: [[x,y],...]} | {crossing: [[x,y],[x,y]]}; edges?: [hex] (default: every object), \
                 edgeMode?: \"extend\"|\"none\". The end nearer `pick` goes on to the first edge ahead of it.",
            )
            .interactive(|_| Ok(Box::new(TrimM::new(true)))),
    ]
}

/// Most points of a fence given as a parameter.
const MAX_FENCE: usize = 10_000;
/// Most trims shown while a fence or a window follows the cursor.
const MAX_SHOWN: usize = 64;

struct Work<'a> {
    extending: bool,
    quick: bool,
    edges: Edges<'a>,
}

/// Does `f` to the drawing; when it refuses, nothing has changed.
fn attempt<T>(s: &mut Session, f: impl FnOnce(&mut Drawing) -> Result<T>) -> Result<T> {
    let mut d = Drawing::clone(s.doc()?);
    let done = f(&mut d)?;
    *s.doc_mut()? = d;
    Ok(done)
}

/// What a trim took off, or an extend added, and the shape it was.
type Change = (Handle, EntityKind);

impl Work<'_> {
    /// Trims or extends `h` at `at`, and gives what it is now: itself first, or nothing.
    fn one(&self, d: &mut Drawing, h: Handle, at: Vec2, changes: &mut Vec<Change>) -> std::result::Result<Vec<Handle>, Refusal> {
        let kind = d.entity(h).ok_or(Refusal::Gone)?.kind.clone();
        if is_locked(d, h) {
            return Err(Refusal::Locked);
        }
        let segments = self.edges.segments(d, h);
        if self.extending {
            let to = extend(&kind, at, &segments)?;
            changes.push((h, to.added));
            return replace(d, h, vec![to.shape]);
        }
        let (gone, left) = match trim(&kind, at, self.edges.has(h), &segments) {
            Err(Refusal::NoCut) if self.quick => (Some(kind), Vec::new()),
            r => r.map(|t| (t.gone, t.left))?,
        };
        changes.extend(gone.map(|k| (h, k)));
        replace(d, h, left)
    }

    /// Trims or extends each shape at its places.
    fn all(&self, d: &mut Drawing, touched: &Touched, changes: &mut Vec<Change>) -> Result<usize> {
        let mut done = 0;
        let mut why = touched.other.then_some(if self.extending { Refusal::CannotExtend } else { Refusal::CannotTrim });
        for (h, places) in &touched.shapes {
            // A trim leaves pieces: the next place is on one of them, or on what is gone.
            let mut pieces = vec![*h];
            for at in places {
                let far = |h: &Handle| d.entity(*h).and_then(|e| Path::of(&e.kind)).map_or(f64::INFINITY, |p| p.nearest(*at).distance);
                let nearest = pieces.iter().map(|h| (*h, far(h))).filter(|(_, far)| *far <= 3.0 * touched.tolerance);
                let Some((piece, _)) = nearest.min_by(|a, b| a.1.total_cmp(&b.1)) else { continue };
                match self.one(d, piece, *at, changes) {
                    Ok(now) => {
                        pieces.retain(|h| *h != piece);
                        pieces.extend(now);
                        done += 1;
                    }
                    Err(e) => why = Some(e),
                }
                if self.extending {
                    break;
                }
            }
        }
        match why {
            _ if done > 0 => Ok(done),
            Some(why) => Err(why.into()),
            None => Err(say("No objects found.")),
        }
    }
}

/// The shapes a fence or a window touches, and where each is trimmed.
struct Touched {
    shapes: Vec<(Handle, Vec<Vec2>)>,
    /// It also touches some that can't be.
    other: bool,
    tolerance: f64,
}

impl Touched {
    fn new(d: &Drawing, area: Bounds2, touched: Vec<Handle>, places: impl Fn(&Path) -> Vec<Vec2>) -> Self {
        let paths = touched.iter().filter_map(|h| Some((*h, places(&Path::of(&d.entity(*h)?.kind)?))));
        let shapes: Vec<_> = paths.collect();
        Touched { other: shapes.len() < touched.len(), shapes, tolerance: tolerance(&area) }
    }

    /// Everywhere the fence crosses a shape, in its order.
    fn fence(d: &Drawing, fence: &[Vec2]) -> Self {
        let area = Bounds2::from_points(fence.iter().copied());
        let near = tolerance(&area);
        Touched::new(d, area, select_fence(d, fence), |path| {
            let mut out: Vec<Vec2> = Vec::new();
            for (a, b) in fence.iter().zip(fence.iter().skip(1)) {
                let side = Segment::Line(Line::new(*a, *b));
                let mut here: Vec<Vec2> = path.segments.iter().flat_map(|s| intersect_segments(&side, s)).collect();
                here.retain(|x| !out.iter().any(|y| y.near(*x, near)));
                here.sort_by(|x, y| x.dist(*a).total_cmp(&y.dist(*a)));
                here.dedup_by(|x, y| x.near(*y, near));
                out.extend(here);
            }
            out
        })
    }

    /// The place of each shape in the window that is nearest the window's first corner.
    fn window(d: &Drawing, first: Vec2, second: Vec2) -> Self {
        let area = Bounds2::new(first, second);
        let near = tolerance(&area);
        let corners = area.corners();
        let sides: Vec<Segment> = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| Segment::Line(Line::new(*a, *b))).collect();
        Touched::new(d, area, select_window(d, area, true), |path| {
            let places = path.segments.iter().flat_map(|s| {
                // Off its ends: a corner is a cut of a polyline that cuts itself.
                let off = (near.min(1e-6) / s.len()).min(0.5);
                let nearest = super::path::along(s, s.closest(first)).clamp(off, 1.0 - off);
                let own = [off, 1.0 - off, nearest].map(|t| s.at(t));
                own.into_iter().chain(sides.iter().flat_map(|side| intersect_segments(side, s))).collect::<Vec<_>>()
            });
            let inside = places.filter(|p| area.expand(near).contains(*p));
            inside.min_by(|a, b| a.dist(first).total_cmp(&b.dist(first))).into_iter().collect()
        })
    }
}

fn run(s: &mut Session, p: &Value, extending: bool) -> Result<Value> {
    let cmd = if extending { "extend" } else { "trim" };
    let given = |key: &str| p.get(key).filter(|v| !v.is_null());
    let word = |key: &str, words: [&str; 2]| match given(key) {
        None => Ok(false),
        Some(v) => match v.as_str().map(|w| w.trim().to_ascii_lowercase()) {
            Some(w) if w == words[0] => Ok(true),
            Some(w) if w == words[1] => Ok(false),
            _ => Err(bad(cmd, format!("`{key}` must be \"{}\" or \"{}\"", words[0], words[1]))),
        },
    };
    let quick = word("mode", ["quick", "standard"])?;
    let run_on = word("edgeMode", ["extend", "none"])?;
    let only = given("edges").map(|v| targets(s, &json!({ "handles": v }))).transpose()?;
    let work = Work { extending, quick, edges: Edges { only: only.as_deref(), run_on } };
    let touched = if given("fence").is_some() {
        let fence = points_param(p, "fence").filter(|f| (2..=MAX_FENCE).contains(&f.len()));
        Some(Touched::fence(s.doc()?, &fence.ok_or_else(|| bad(cmd, "`fence` needs two or more points [[x,y], ...]"))?))
    } else if given("crossing").is_some() {
        let Some([a, b]) = points_param(p, "crossing").and_then(|c| <[Vec2; 2]>::try_from(c).ok()) else {
            return Err(bad(cmd, "`crossing` needs two corners [[x,y], [x,y]]"));
        };
        Some(Touched::window(s.doc()?, a, b))
    } else {
        None
    };
    if let Some(touched) = touched {
        let done = work.all(s.doc_mut()?, &touched, &mut Vec::new())?;
        return Ok(json!({ if extending { "extended" } else { "trimmed" }: done }));
    }
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad(cmd, "`handle` is required"))?;
    let pick = point_param(p, "pick").ok_or_else(|| {
        let what = if extending { "nearer the end to extend" } else { "on the portion of the object to trim away" };
        bad(cmd, format!("`pick` ([x, y]) is required: {what}"))
    })?;
    let now = work.one(s.doc_mut()?, h, pick, &mut Vec::new())?;
    Ok(if extending { Value::Null } else { json!({ "handles": hex(&now) }) })
}

#[derive(Clone, PartialEq)]
enum Ask {
    Shape,
    Edges(Vec<Handle>),
    Fence(Vec<Vec2>),
    /// The other end of a fence that a click beside every shape began.
    FenceTo(Vec2),
    Window(Option<Vec2>),
    Mode,
    RunOn,
    Erase(Vec<Handle>),
}

struct TrimM {
    extend: bool,
    /// `None`: every shape.
    edges: Option<Vec<Handle>>,
    ask: Ask,
    /// The drawing before each answer that changed it.
    before: Vec<Shared<Drawing>>,
}

fn quick(s: &Session) -> bool {
    s.doc().is_ok_and(|d| d.header.i64("TRIMEXTENDMODE", 1) != 0)
}

fn run_on(s: &Session) -> bool {
    s.doc().is_ok_and(|d| d.header.i64("EDGEMODE", 0) != 0)
}

impl TrimM {
    fn new(extend: bool) -> Self {
        TrimM { extend, edges: None, ask: Ask::Shape, before: Vec::new() }
    }
    fn extending(&self, s: &Session) -> bool {
        self.extend != s.shift_down
    }
    fn work(&self, s: &Session) -> Work<'_> {
        let quick = quick(s);
        Work { extending: self.extending(s), quick, edges: Edges { only: self.edges.as_deref(), run_on: !quick && run_on(s) } }
    }
    fn ask_edges(&mut self, s: &mut Session) {
        s.echo(if self.extending(s) { "Select boundary edges ..." } else { "Select cutting edges ..." });
        s.set_selection(Vec::new());
        self.ask = Ask::Edges(Vec::new());
    }
    /// Changes the drawing as one answer, which Undo takes back, and says why when it can't. Either way it asks on.
    fn change(&mut self, s: &mut Session, f: impl FnOnce(&Work<'_>, &mut Drawing) -> Result<()>) -> Result<Step> {
        let before = s.state()?.doc.clone();
        let work = self.work(s);
        match attempt(s, |d| f(&work, d)) {
            Ok(()) => self.before.push(before),
            Err(e) => s.echo(e.to_string()),
        }
        self.ask = Ask::Shape;
        Ok(Step::Continue)
    }
    fn all(&mut self, s: &mut Session, touched: &Touched) -> Result<Step> {
        self.change(s, |work, d| work.all(d, touched, &mut Vec::new()).map(|_| ()))
    }
    /// What the fence or window would touch with its next point at `c`.
    fn touched(&self, d: &Drawing, c: Vec2) -> Option<Touched> {
        match &self.ask {
            Ask::Fence(points) if !points.is_empty() => Some(Touched::fence(d, &points.iter().copied().chain([c]).collect::<Vec<_>>())),
            Ask::FenceTo(a) => Some(Touched::fence(d, &[*a, c])),
            Ask::Window(Some(a)) => Some(Touched::window(d, *a, c)),
            _ => None,
        }
    }
    fn shape(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match i {
            Input::Point(p) => match s.pick_object(p, s.reach())? {
                Some(h) => return self.change(s, |work, d| Ok(work.one(d, h, p, &mut Vec::new()).map(|_| ())?)),
                None => self.ask = if quick(s) { Ask::FenceTo(p) } else { Ask::Window(Some(p)) },
            },
            Input::Enter => return Ok(Step::Done),
            Input::Keyword(k) => match k.as_str() {
                "cuTting edges" | "Boundary edges" => self.ask_edges(s),
                "Fence" => self.ask = Ask::Fence(Vec::new()),
                "Crossing" => self.ask = Ask::Window(None),
                "mOde" => self.ask = Ask::Mode,
                "Edge" => self.ask = Ask::RunOn,
                "eRase" => {
                    s.set_selection(Vec::new());
                    self.ask = Ask::Erase(Vec::new());
                }
                _ => match self.before.pop() {
                    Some(before) => {
                        // Settings changed since then stay.
                        let header = s.doc()?.header.clone();
                        *s.doc_mut()? = Drawing { header, ..Drawing::clone(&before) };
                    }
                    None => s.echo("Nothing to undo."),
                },
            },
            _ => {}
        }
        Ok(Step::Continue)
    }
}

fn fence_band(points: &[Vec2], c: Vec2) -> Vec<EntityKind> {
    points.iter().zip(points.iter().skip(1).chain([&c])).map(|(a, b)| line(*a, *b)).collect()
}

impl Interactive for TrimM {
    fn name(&self) -> &'static str {
        if self.extend { "EXTEND" } else { "TRIM" }
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        let selected = s.selection();
        s.set_selection(Vec::new());
        let quick = quick(s);
        let (edge, mode) = (if run_on(s) { "Extend" } else { "None" }, if quick { "Quick" } else { "Standard" });
        s.echo(format!("Current settings: Edge={edge}, Mode={mode}"));
        if !selected.is_empty() {
            self.edges = Some(selected);
        } else if !quick {
            self.ask_edges(s);
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let point = |m: &str| Prompt::new(m, Accept::POINT);
        match &self.ask {
            Ask::Shape => {
                let extending = self.extending(s);
                let words = match (extending, s.shift_down) {
                    (true, false) => "Select object to extend or shift-select to trim",
                    (true, true) => "Select object to extend or release Shift to trim",
                    (false, false) => "Select object to trim or shift-select to extend",
                    (false, true) => "Select object to trim or release Shift to extend",
                };
                let mut options = vec![if extending { "Boundary edges" } else { "cuTting edges" }, "Fence", "Crossing", "mOde"];
                options.extend((!quick(s)).then_some("Edge"));
                options.extend((!extending).then_some("eRase"));
                options.push("Undo");
                point(words).kw(&options)
            }
            Ask::Edges(_) => Prompt::new("Select objects or", Accept::SELECT).default("select all"),
            Ask::Erase(_) => Prompt::new("Select objects to erase or", Accept::SELECT).default("exit"),
            Ask::Fence(points) => match points.last() {
                None => point("Specify first fence point"),
                Some(last) => point("Specify next fence point").kw(&["Undo"]).base(*last),
            },
            Ask::FenceTo(a) => point("Specify next fence point").base(*a),
            Ask::Window(None) => point("Specify first corner"),
            Ask::Window(Some(a)) => point("Specify opposite corner").corner(*a),
            Ask::Mode => {
                let words = if self.extending(s) { "Enter an extend mode option" } else { "Enter a trim mode option" };
                let now = if quick(s) { "Quick" } else { "Standard" };
                Prompt::new(words, Accept::KEYWORD).kw(&["Quick", "Standard"]).default(now)
            }
            Ask::RunOn => {
                let now = if run_on(s) { "Extend" } else { "No extend" };
                Prompt::new("Enter an implied edge extension mode", Accept::KEYWORD).kw(&["Extend", "No extend"]).default(now)
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (&mut self.ask, i) {
            (Ask::Shape, i) => return self.shape(s, i),
            (Ask::Edges(picked) | Ask::Erase(picked), Input::Pick(shapes)) => {
                for h in shapes {
                    if !picked.contains(&h) {
                        picked.push(h);
                    }
                }
                let picked = picked.clone();
                s.set_selection(picked);
            }
            (Ask::Edges(picked), Input::Enter) => {
                self.edges = Some(std::mem::take(picked)).filter(|p| !p.is_empty());
                self.ask = Ask::Shape;
                s.set_selection(Vec::new());
            }
            (Ask::Erase(picked), Input::Enter) => {
                let picked = std::mem::take(picked);
                s.set_selection(Vec::new());
                self.ask = Ask::Shape;
                if !picked.is_empty() {
                    self.before.push(s.state()?.doc.clone());
                    erase(s, &picked)?;
                }
            }
            (Ask::Fence(points), Input::Point(p)) => points.push(p),
            (Ask::Fence(points), Input::Keyword(_)) => {
                points.pop();
            }
            (Ask::Fence(points), Input::Enter) => {
                let points = std::mem::take(points);
                self.ask = Ask::Shape;
                if points.len() >= 2 {
                    let touched = Touched::fence(s.doc()?, &points);
                    return self.all(s, &touched);
                }
            }
            (Ask::Window(first @ None), Input::Point(p)) => *first = Some(p),
            (Ask::FenceTo(_) | Ask::Window(Some(_)), Input::Point(p)) => {
                if let Some(touched) = self.touched(s.doc()?, p) {
                    return self.all(s, &touched);
                }
            }
            (Ask::FenceTo(_), _) | (Ask::Window(_), Input::Enter) => self.ask = Ask::Shape,
            (Ask::Mode, i) => {
                let quick = if let Input::Keyword(k) = i { k == "Quick" } else { quick(s) };
                s.doc_mut()?.header.set_i64("TRIMEXTENDMODE", i64::from(quick));
                self.ask = Ask::Shape;
                if quick {
                    self.edges = None;
                } else {
                    self.ask_edges(s);
                }
            }
            (Ask::RunOn, i) => {
                let on = if let Input::Keyword(k) = i { k == "Extend" } else { run_on(s) };
                s.doc_mut()?.header.set_i64("EDGEMODE", i64::from(on));
                self.ask = Ask::Shape;
            }
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn highlight(&self, s: &Session, h: Handle, cursor: Vec2) -> Option<Vec<EntityKind>> {
        if self.ask != Ask::Shape {
            return None;
        }
        let mut changes = Vec::new();
        self.work(s).one(&mut Drawing::clone(s.doc().ok()?), h, cursor, &mut changes).ok()?;
        Some(changes.into_iter().map(|(_, k)| k).collect())
    }
    fn highlight_all(&self, s: &Session, cursor: Vec2) -> Option<Vec<(Handle, EntityKind)>> {
        let d = s.doc().ok()?;
        let touched = self.touched(d, cursor)?;
        if touched.shapes.iter().map(|(_, places)| places.len()).sum::<usize>() > MAX_SHOWN {
            return None;
        }
        // The run itself, on a copy that is thrown away.
        let mut changes = Vec::new();
        self.work(s).all(&mut Drawing::clone(d), &touched, &mut changes).ok()?;
        Some(changes)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        match &self.ask {
            Ask::Fence(points) => fence_band(points, c),
            Ask::FenceTo(a) => fence_band(&[*a], c),
            Ask::Window(Some(a)) => {
                let corners = [*a, Vec2::new(c.x, a.y), c, Vec2::new(a.x, c.y)];
                vec![poly(corners.map(PolyVertex::new).to_vec(), true, 0.0)]
            }
            _ => Vec::new(),
        }
    }
}
