// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! MOVE, GRAB, COPY and STRETCH: how far shapes go is asked for in the same way.

use std::collections::HashSet;

use serde_json::{Value, json};

use super::params::{bad, hex, point_param, point_req, say, targets};
use super::stretch::{self, Stretch};
use super::then::{Follow, MOST_SHOWN, SelectThen, Then, finished, line, transform};
use crate::own::doc::{EntityKind, Handle};
use crate::own::geom::{Mat3, Vec2};
use crate::own::session::{Accept, CommandSpec, HELD, Input, Prompt, Result, Session, Step};
use crate::own::snap::{Deferred, LineEnd, mode, resolve_deferred};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("move", "Move", run_move)
            .menu(&["Modify", "Move"])
            .alias(&["m"])
            .params("{handles?, delta: [dx,dy] | from: [x,y], to: [x,y]}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Displace::new(What::Move))))),
        CommandSpec::new("grab", "Grab", run_grab)
            .menu(&["Modify", "Grab"])
            .params("{handles?, delta: [dx,dy] | from: [x,y], to: [x,y]}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Displace::new(What::Grab))))),
        CommandSpec::new("copy", "Copy", run_copy)
            .menu(&["Modify", "Copy"])
            .alias(&["co", "cp"])
            .params("{handles?, delta: [dx,dy] | from,to, count?: n}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Displace::new(What::Copy { single: false }))))),
        CommandSpec::new("stretch", "Stretch", stretch::run)
            .menu(&["Modify", "Stretch"])
            .alias(&["s"])
            .params("{window: [[x,y],[x,y]] | polygon: [[x,y],...] | fence: [[x,y],...], delta: [dx,dy] | from,to}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Displace::new(What::Stretch(Stretch::default())))))),
    ]
}

pub(super) fn delta(cmd: &str, p: &Value) -> Result<Vec2> {
    match point_param(p, "delta") {
        Some(d) => Ok(d),
        None => Ok(point_req(cmd, p, "to")? - point_req(cmd, p, "from")?),
    }
}

fn run_move(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    let moved = transform(s, &shapes, &Mat3::translate(delta("move", p)?), false)?;
    Ok(json!({ "moved": moved.len() }))
}

/// MOVE, with what is joined to the shapes drawn again by the drawing's owner.
fn run_grab(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = grabbed(s, targets(s, p)?)?;
    let moved = transform(s, &shapes, &Mat3::translate(delta("grab", p)?), false)?;
    Ok(json!({ "moved": moved.len() }))
}

/// Those of `shapes` that a grab moves: the owner draws the others again.
fn grabbed(s: &Session, mut shapes: Vec<Handle>) -> Result<Vec<Handle>> {
    let follow: HashSet<Handle> = s.owner_follow(&shapes).into_iter().collect();
    let any = !shapes.is_empty();
    shapes.retain(|h| !follow.contains(h));
    if any && shapes.is_empty() {
        return Err(say("Grab moves symbols, and their wires follow. Select a symbol."));
    }
    Ok(shapes)
}

/// Most copies `count` makes of each shape.
const MOST_COPIES: u64 = 10_000;

fn run_copy(s: &mut Session, p: &Value) -> Result<Value> {
    let shapes = targets(s, p)?;
    let by = delta("copy", p)?;
    let count = p.get("count").map_or(Some(1), |v| v.as_u64().filter(|n| (1..=MOST_COPIES).contains(n)));
    let count = count.ok_or_else(|| bad("copy", format!("`count` must be an integer from 1 to {MOST_COPIES}")))?;
    let mut made = Vec::new();
    for k in 1..=count {
        made.extend(transform(s, &shapes, &Mat3::translate(by * k as f64), true)?);
    }
    Ok(json!({ "handles": hex(&made) }))
}

/// Where a move starts.
#[derive(Clone, Copy)]
enum From {
    Unknown,
    Point(Vec2),
    /// On a curve, at the point square to or touching the way to the second point. `missed`: the last second point gave none.
    Curve {
        snap: Deferred,
        missed: bool,
    },
    /// The point given next is the move itself.
    Displacement,
    /// COPY's mOde option: one copy, or on until Enter.
    Mode,
}

/// COPY's Array option: how many, then where the second goes, or with `fit` the last.
#[derive(Clone, Copy)]
enum Array {
    Off,
    Count,
    Items { n: u16, fit: bool },
}

/// Most items COPY's Array makes, the shape itself counted.
const MOST_ITEMS: u16 = 32767;
/// Most shapes it makes in all.
const MOST_SHAPES: usize = 100_000;

enum What {
    Move,
    /// MOVE, with what is joined to the shapes drawn again.
    Grab,
    /// On until Enter, unless it makes one copy only.
    Copy {
        single: bool,
    },
    Stretch(Stretch),
}

/// By a base point and a second point.
struct Displace {
    what: What,
    from: From,
    array: Array,
    /// The shapes each copy made, for Undo.
    copies: Vec<Vec<Handle>>,
    /// The shapes are held with the button down ([`HELD`]).
    held: bool,
}

/// The base point that `snap` means once the second point is known.
fn base_on(snap: Deferred, second: Vec2) -> Option<Vec2> {
    resolve_deferred(LineEnd::Deferred(snap), LineEnd::Point(second)).map(|(base, _)| base)
}

impl Displace {
    fn new(what: What) -> Self {
        Displace { what, from: From::Unknown, array: Array::Off, copies: Vec::new(), held: false }
    }

    fn copies(&self) -> bool {
        matches!(self.what, What::Copy { .. })
    }

    fn single(&self) -> bool {
        matches!(self.what, What::Copy { single: true })
    }

    /// Takes the shapes, or copies of them, `by` further.
    fn go(&self, s: &mut Session, shapes: &[Handle], by: Vec2) -> Result<Vec<Handle>> {
        if let What::Stretch(how) = &self.what {
            how.apply(s, shapes, by)?;
            return Ok(Vec::new());
        }
        transform(s, shapes, &Mat3::translate(by), self.copies())
    }

    fn second(&mut self, s: &mut Session, shapes: &[Handle], base: Vec2, i: Input) -> Result<Step> {
        if !self.copies() {
            let by = match i {
                Input::Point(p) => p - base,
                // Held, there is nothing the base point could mean but where it is held.
                Input::Enter if self.held => return Ok(Step::Continue),
                // The base point itself is the move.
                Input::Enter => base,
                _ => return Ok(Step::Continue),
            };
            self.go(s, shapes, by)?;
            return finished(s);
        }
        let by = match (self.array, i) {
            (Array::Count, Input::Enter) => return finished(s),
            (Array::Count, i) => {
                self.array = Array::Items { n: count(&i, shapes.len())?, fit: false };
                return Ok(Step::Continue);
            }
            (Array::Items { n, fit }, Input::Keyword(k)) if k == if fit { "Array" } else { "Fit" } => {
                self.array = Array::Items { n, fit: !fit };
                return Ok(Step::Continue);
            }
            (Array::Items { n, fit }, i @ (Input::Point(_) | Input::Enter)) => {
                let to = if let Input::Point(p) = i { p - base } else { Vec2::ZERO };
                let step = if fit { to * (1.0 / f64::from(n - 1)) } else { to };
                self.array = Array::Off;
                (1..n).map(|k| step * f64::from(k)).collect()
            }
            (Array::Off, Input::Keyword(k)) if k == "Array" => {
                self.array = Array::Count;
                return Ok(Step::Continue);
            }
            (Array::Off, Input::Keyword(k)) if k == "Undo" => {
                self.undo(s)?;
                return Ok(Step::Continue);
            }
            (Array::Off, Input::Keyword(k)) if k == "Exit" => return finished(s),
            (Array::Off, Input::Enter) if !self.copies.is_empty() => return finished(s),
            (Array::Off, Input::Enter) => {
                self.go(s, shapes, base)?;
                return finished(s);
            }
            (Array::Off, Input::Point(p)) => vec![p - base],
            _ => return Ok(Step::Continue),
        };
        let mut made = Vec::new();
        for by in by {
            made.extend(self.go(s, shapes, by)?);
        }
        self.copies.push(made);
        if self.single() { finished(s) } else { Ok(Step::Continue) }
    }

    /// The base point, with the second at the cursor.
    fn base(&self, cursor: Vec2) -> Option<Vec2> {
        match self.from {
            From::Point(p) => Some(p),
            From::Curve { snap, .. } => base_on(snap, cursor),
            _ => None,
        }
    }

    fn undo(&mut self, s: &mut Session) -> Result<()> {
        if let Some(last) = self.copies.pop() {
            let d = s.doc_mut()?;
            last.into_iter().for_each(|h| drop(d.remove_entity(h)));
            if self.copies.is_empty() {
                s.echo("Command has been completely undone.");
            }
        }
        Ok(())
    }
}

/// How many items were asked for: a whole number.
fn count(i: &Input, shapes: usize) -> Result<u16> {
    let typed = if let Input::Text(t) = i { t.trim().parse::<u16>().ok() } else { None };
    let n = typed.filter(|n| (2..=MOST_ITEMS).contains(n)).ok_or_else(|| say(&format!("Requires an integer between 2 and {MOST_ITEMS}.")))?;
    let made = usize::from(n - 1).saturating_mul(shapes);
    if made > MOST_SHAPES {
        return Err(say(&format!("The array would create {made} objects; the limit is {MOST_SHAPES}. Use fewer items or select fewer objects.")));
    }
    Ok(n)
}

impl Then for Displace {
    fn name(&self) -> &'static str {
        match self.what {
            What::Move => "MOVE",
            What::Grab => "GRAB",
            What::Copy { .. } => "COPY",
            What::Stretch(_) => "STRETCH",
        }
    }
    fn asks(&self) -> Option<&'static str> {
        matches!(self.what, What::Stretch(_)).then_some("Select objects to stretch by crossing-window or crossing-polygon...")
    }
    fn picks(&mut self, s: &mut Session, shapes: &[Handle], removing: bool) {
        let What::Stretch(how) = &mut self.what else { return };
        match s.selected_area.take() {
            _ if removing => how.whole.retain(|h| !shapes.contains(h)),
            Some(area) => how.areas.push(area),
            None => how.whole.extend(shapes),
        }
    }
    fn sift(&self, s: &Session, shapes: Vec<Handle>) -> Result<Vec<Handle>> {
        if matches!(self.what, What::Grab) { grabbed(s, shapes) } else { Ok(shapes) }
    }
    fn joined(&self) -> bool {
        matches!(self.what, What::Grab)
    }
    fn copies(&self) -> bool {
        matches!(self.what, What::Copy { .. })
    }
    fn begin(&mut self, s: &mut Session, _shapes: &[Handle]) -> Result<Step> {
        if let What::Copy { single } = &mut self.what {
            *single = s.settings.copymode;
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let second = |base| Prompt::new("Specify second point", Accept::POINT).base(base);
        match (self.from, self.array) {
            (From::Unknown, _) => {
                let options: &[&str] = match self.what {
                    What::Copy { single: true } => &["Displacement", "mOde", "Multiple"],
                    What::Copy { .. } => &["Displacement", "mOde"],
                    _ => &["Displacement"],
                };
                Prompt::new("Specify base point", Accept::POINT).kw(options).default("Displacement").deferred()
            }
            (From::Mode, _) => {
                let now = if s.settings.copymode { "Single" } else { "Multiple" };
                Prompt::new("Enter a copy mode option", Accept::KEYWORD).kw(&["Single", "Multiple"]).default(now)
            }
            (From::Displacement, _) => Prompt::new("Specify displacement", Accept::POINT).default("0,0"),
            (From::Curve { missed: false, .. }, _) => Prompt::new("Specify second point", Accept::POINT),
            (From::Curve { snap, .. }, _) if snap.mode == mode::TAN => {
                Prompt::new("No tangent from that point. Specify another second point", Accept::POINT)
            }
            (From::Curve { .. }, _) => Prompt::new("No perpendicular from that point. Specify another second point", Accept::POINT),
            (From::Point(p), _) if self.held => Prompt::new("Let go where it goes, or type how far", Accept::POINT).base(p).dragged(true),
            (From::Point(p), _) if !self.copies() => Prompt::new("Specify second point or <use first point as displacement>", Accept::POINT).base(p),
            (From::Point(_), Array::Count) => Prompt::new("Enter number of items to array", Accept::NUMBER),
            (From::Point(p), Array::Items { fit, .. }) => second(p).kw(if fit { &["Array"] } else { &["Fit"] }),
            (From::Point(p), Array::Off) if self.copies.is_empty() => second(p).kw(&["Array"]).default("use first point as displacement"),
            (From::Point(p), Array::Off) => second(p).kw(&["Array", "Exit", "Undo"]).default("Exit"),
        }
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        self.from = match (self.from, i) {
            (From::Point(base), i) => return self.second(s, shapes, base, i),
            (From::Displacement, i @ (Input::Point(_) | Input::Enter)) => {
                if let Input::Point(by) = i {
                    self.go(s, shapes, by)?;
                }
                return finished(s);
            }
            (From::Curve { snap, .. }, Input::Point(p)) => match base_on(snap, p) {
                Some(base) => {
                    self.from = From::Point(base);
                    return self.second(s, shapes, base, Input::Point(p));
                }
                None => From::Curve { snap, missed: true },
            },
            (From::Unknown, Input::Point(p)) => From::Point(p),
            (From::Unknown, Input::Deferred(snap)) => From::Curve { snap, missed: false },
            (From::Unknown, Input::Keyword(k)) if k == HELD && matches!(self.what, What::Grab) => {
                self.held = true;
                From::Unknown
            }
            (From::Unknown, Input::Enter) => From::Displacement,
            (From::Unknown, Input::Keyword(k)) if k == "Displacement" => From::Displacement,
            (From::Unknown, Input::Keyword(k)) if k == "mOde" => From::Mode,
            (From::Unknown, Input::Keyword(k)) if k == "Multiple" => {
                self.what = What::Copy { single: false };
                From::Unknown
            }
            (From::Mode, i @ (Input::Keyword(_) | Input::Enter)) => {
                if let Input::Keyword(k) = i {
                    s.settings.copymode = k == "Single";
                }
                self.what = What::Copy { single: s.settings.copymode };
                From::Unknown
            }
            (from, _) => from,
        };
        Ok(Step::Continue)
    }
    fn follow(&self, _s: &Session, c: Vec2) -> Option<Follow> {
        if matches!(self.what, What::Stretch(_)) {
            return None;
        }
        let base = self.base(c)?;
        Some(Follow { matrix: Mat3::translate(c - base), band: Some((base, c)) })
    }
    fn band(&self, s: &Session, shapes: &[Handle], c: Vec2) -> Vec<EntityKind> {
        let (What::Stretch(how), Some(base), Ok(d)) = (&self.what, self.base(c), s.doc()) else { return Vec::new() };
        let mut out: Vec<EntityKind> = shapes.iter().take(MOST_SHOWN).filter_map(|h| d.entity(*h)).map(|e| how.moved(e, c - base)).collect();
        out.push(line(base, c));
        out
    }
}
