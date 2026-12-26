// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! ROTATE and SCALE about a base point, and MIRROR.

use serde_json::{Value, json};

use super::params::{bad, bool_or, f64_req, hex, point_req, say, targets};
use super::then::{Follow, SelectThen, Then, finished, line, transform};
use crate::own::doc::{BlockBoundsCache, EntityKind, Handle, entity_bounds_cached};
use crate::own::geom::{Bounds2, EPS, Mat3, Vec2};
use crate::own::session::{Accept, CommandSpec, Input, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance, to_degrees};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("rotate", "Rotate", run_rotate)
            .menu(&["Modify", "Rotate"])
            .alias(&["ro"])
            .params("{handles?, base: [x,y], angle (degrees), copy?: bool}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Turn::new(By::Angle))))),
        CommandSpec::new("scale", "Scale", run_scale)
            .menu(&["Modify", "Scale"])
            .alias(&["sc"])
            .params("{handles?, base: [x,y], factor, copy?: bool}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Turn::new(By::Length))))),
        CommandSpec::new("mirror", "Mirror", run_mirror)
            .menu(&["Modify", "Mirror"])
            .alias(&["mi"])
            .params("{handles?, p1, p2 | direction: \"left_right\"|\"top_bottom\", erase?: bool}")
            .interactive(|_| Ok(Box::new(SelectThen::new(Mirror { line: Line::Unknown, direction: None })))),
    ]
}

fn done(s: &mut Session, p: &Value, m: &Mat3, copy: bool) -> Result<Value> {
    let shapes = targets(s, p)?;
    let made = transform(s, &shapes, m, copy)?;
    Ok(json!({ "handles": hex(&made) }))
}

fn run_rotate(s: &mut Session, p: &Value) -> Result<Value> {
    let (base, angle) = (point_req("rotate", p, "base")?, from_degrees(f64_req("rotate", p, "angle")?));
    done(s, p, &Mat3::rotate_about(base, angle), bool_or(p, "copy", false))
}

fn run_scale(s: &mut Session, p: &Value) -> Result<Value> {
    let (base, factor) = (point_req("scale", p, "base")?, f64_req("scale", p, "factor")?);
    if factor <= 0.0 {
        return Err(bad("scale", "factor must be positive"));
    }
    done(s, p, &Mat3::scale_about(base, factor), bool_or(p, "copy", false))
}

fn run_mirror(s: &mut Session, p: &Value) -> Result<Value> {
    if let Some(d) = p.get("direction").filter(|v| !v.is_null()) {
        let direction = d.as_str().and_then(Direction::of);
        let direction = direction.ok_or_else(|| bad("mirror", "`direction` must be \"left_right\" or \"top_bottom\""))?;
        let m = direction.about_middle(s, &targets(s, p)?)?;
        return done(s, p, &m, !bool_or(p, "erase", false));
    }
    let (a, b) = (point_req("mirror", p, "p1")?, point_req("mirror", p, "p2")?);
    if a.near(b, EPS) {
        return Err(bad("mirror", "mirror line points coincide"));
    }
    done(s, p, &Mat3::mirror(a, b), !bool_or(p, "erase", false))
}

/// What is measured from the base point.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum By {
    /// ROTATE: the way to the cursor.
    Angle,
    /// SCALE: how far it is.
    Length,
}

/// The Reference option: from a known angle or length to a new one.
#[derive(Clone, Copy, Default)]
struct Reference {
    known: Option<f64>,
    /// The new one is given by two points instead of from the base point.
    points: bool,
    first: Option<Vec2>,
}

struct Turn {
    by: By,
    base: Option<Vec2>,
    copy: bool,
    reference: Option<Reference>,
}

impl By {
    /// The angle or length from `a` to `b`.
    pub(super) fn between(self, a: Vec2, b: Vec2) -> Result<f64> {
        match self {
            By::Angle if a.near(b, 1e-12) => Err(say("The two points must differ.")),
            By::Angle => Ok(a.angle_to(b)),
            By::Length => positive(Some(a.dist(b))),
        }
    }
    pub(super) fn read(self, typed: &str) -> Result<f64> {
        match self {
            By::Angle => parse_angle(typed).ok_or_else(|| say("Requires an angle or point.")),
            By::Length => positive(parse_distance(typed)),
        }
    }
    pub(super) fn matrix(self, base: Vec2, value: f64) -> Mat3 {
        match self {
            By::Angle => Mat3::rotate_about(base, value),
            By::Length => Mat3::scale_about(base, value),
        }
    }
    /// The turn or factor from the known value to the new one.
    pub(super) fn change(self, known: f64, new: f64) -> f64 {
        match self {
            By::Angle => new - known,
            By::Length => new / known,
        }
    }
}

pub(super) fn positive(v: Option<f64>) -> Result<f64> {
    v.filter(|v| v.is_finite() && *v > 1e-12).ok_or_else(|| say("Requires a positive number."))
}

impl Turn {
    fn new(by: By) -> Self {
        Turn { by, base: None, copy: false, reference: None }
    }

    /// What was given last time, offered again.
    fn last(&self, s: &Session) -> f64 {
        if self.by == By::Angle { s.last_angle } else { s.last_factor }
    }

    fn apply(&self, s: &mut Session, shapes: &[Handle], base: Vec2, value: f64) -> Result<Step> {
        let value = if self.by == By::Length { positive(Some(value))? } else { value };
        if self.by == By::Length {
            s.last_factor = value;
        }
        transform(s, shapes, &self.by.matrix(base, value), self.copy)?;
        finished(s)
    }

    /// An answer to the Reference option.
    fn refer(&mut self, s: &mut Session, shapes: &[Handle], base: Vec2, mut r: Reference, i: Input) -> Result<Step> {
        let new = match (r.known, r.points, r.first, i) {
            (None, _, None, Input::Text(t)) => {
                r.known = Some(self.by.read(&t)?);
                None
            }
            (None, _, None, Input::Enter) => {
                r.known = Some(if self.by == By::Angle { 0.0 } else { 1.0 });
                None
            }
            (None, _, None, Input::Point(p)) | (Some(_), true, None, Input::Point(p)) => {
                r.first = Some(p);
                None
            }
            (None, _, Some(a), Input::Point(p)) => {
                (r.known, r.first) = (Some(self.by.between(a, p)?), None);
                None
            }
            (Some(_), false, _, Input::Keyword(k)) if k == "Points" => {
                r.points = true;
                None
            }
            (Some(_), false, _, Input::Point(p)) => Some(if self.by == By::Angle { base.angle_to(p) } else { base.dist(p) }),
            (Some(_), false, _, Input::Text(t)) => Some(self.by.read(&t)?),
            (Some(_), true, Some(a), Input::Point(p)) => Some(self.by.between(a, p)?),
            (Some(_), false, _, Input::Enter) if self.by == By::Angle => Some(0.0),
            (_, _, _, Input::Enter) if self.by == By::Length => return Ok(Step::Done),
            _ => None,
        };
        if let (Some(known), Some(new)) = (r.known, new) {
            return self.apply(s, shapes, base, self.by.change(known, new));
        }
        self.reference = Some(r);
        Ok(Step::Continue)
    }

    fn refer_prompt(&self, base: Vec2, r: &Reference) -> Prompt {
        let ask = |m| Prompt::new(m, Accept::POINT_OR_NUMBER);
        match (r.known, r.points, r.first, self.by) {
            (None, _, None, By::Angle) => ask("Specify the reference angle").default("0"),
            (None, _, None, By::Length) => ask("Specify reference length").kw(&["Copy"]).default("1"),
            (_, _, Some(p), _) => Prompt::new("Specify second point", Accept::POINT).base(p),
            (Some(_), false, None, By::Angle) => ask("Specify the new angle").kw(&["Points"]).default("0").base(base),
            (Some(_), false, None, By::Length) => ask("Specify new length").kw(&["Points", "Copy"]).base(base).distance(),
            (Some(_), true, None, _) => Prompt::new("Specify first point", Accept::POINT),
        }
    }
}

impl Then for Turn {
    fn name(&self) -> &'static str {
        if self.by == By::Angle { "ROTATE" } else { "SCALE" }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let ask = |m: &str, last: String| Prompt::new(m, Accept::POINT_OR_NUMBER).kw(&["Copy", "Reference"]).default(last);
        match (self.base, &self.reference, self.by) {
            (None, ..) => Prompt::new("Specify base point", Accept::POINT),
            (Some(base), Some(r), _) => self.refer_prompt(base, r),
            (Some(base), None, By::Angle) => {
                let places = s.doc().map_or(0, |d| usize::try_from(d.header.i64("AUPREC", 0).clamp(0, 8)).unwrap_or(0));
                ask("Specify rotation angle", format!("{:.places$}", to_degrees(self.last(s)))).base(base)
            }
            (Some(base), None, By::Length) => ask("Specify scale factor", format!("{:.4}", self.last(s))).base(base),
        }
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        let Some(base) = self.base else {
            return match i {
                Input::Point(p) => {
                    self.base = Some(p);
                    Ok(Step::Continue)
                }
                Input::Enter => Ok(Step::Done),
                _ => Ok(Step::Continue),
            };
        };
        if matches!(&i, Input::Keyword(k) if k == "Copy") {
            self.copy = true;
            s.echo(if self.by == By::Angle { "Rotating a copy of the selected objects." } else { "Scaling a copy of the selected objects." });
            return Ok(Step::Continue);
        }
        if let Some(r) = self.reference {
            return self.refer(s, shapes, base, r, i);
        }
        let value = match i {
            Input::Keyword(k) if k == "Reference" => {
                self.reference = Some(Reference::default());
                return Ok(Step::Continue);
            }
            Input::Point(p) if self.by == By::Angle => base.angle_to(p),
            Input::Point(p) => base.dist(p),
            Input::Text(t) => self.by.read(&t)?,
            Input::Enter => self.last(s),
            _ => return Ok(Step::Continue),
        };
        if self.by == By::Angle {
            s.last_angle = value;
        }
        self.apply(s, shapes, base, value)
    }
    fn follow(&self, _s: &Session, c: Vec2) -> Option<Follow> {
        let base = self.base?;
        let (value, from) = match self.reference {
            None if self.by == By::Angle => (base.angle_to(c), base),
            None => (base.dist(c).max(1e-9), base),
            Some(r) => {
                let from = if r.points { r.first? } else { base };
                let new = if self.by == By::Angle { from.angle_to(c) } else { from.dist(c) };
                (self.by.change(r.known?, new), from)
            }
        };
        (self.by == By::Angle || positive(Some(value)).is_ok()).then(|| Follow { matrix: self.by.matrix(base, value), band: Some((from, c)) })
    }
    fn band(&self, _s: &Session, _shapes: &[Handle], c: Vec2) -> Vec<EntityKind> {
        self.reference.and_then(|r| r.first).map(|a| line(a, c)).into_iter().collect()
    }
}

/// The spacing symbols keep their connection points on, in drawing units (`SYMBOL_GRID_MM` of `ecad-electrical`).
const SYMBOL_GRID: f64 = 5.0;

/// Which sides of the shapes change places when they are mirrored where they stand.
#[derive(Clone, Copy)]
enum Direction {
    LeftRight,
    TopBottom,
}

impl Direction {
    fn of(word: &str) -> Option<Direction> {
        match word {
            "left_right" => Some(Direction::LeftRight),
            "top_bottom" => Some(Direction::TopBottom),
            _ => None,
        }
    }

    /// The mirror about the middle of `shapes`, of what is drawn of them and not of their texts, taken to where what lies
    /// on the symbols' grid stays on it.
    fn about_middle(self, s: &Session, shapes: &[Handle]) -> Result<Mat3> {
        let d = s.doc()?;
        let mut measured = BlockBoundsCache::default();
        let (mut drawn, mut texts) = (Bounds2::EMPTY, Bounds2::EMPTY);
        for e in shapes.iter().filter_map(|h| d.entity(*h)) {
            let all = if matches!(e.kind, EntityKind::Text(_)) { &mut texts } else { &mut drawn };
            *all = all.union(&entity_bounds_cached(d, e, 0, &mut measured));
        }
        let all = if drawn.is_empty() { texts } else { drawn };
        if all.is_empty() {
            return Err(say("Nothing to mirror."));
        }
        let on_grid = |at: f64| (2.0 * at / SYMBOL_GRID).round() * SYMBOL_GRID / 2.0;
        let middle = all.center();
        Ok(match self {
            Direction::LeftRight => {
                let x = on_grid(middle.x);
                Mat3::mirror(Vec2::new(x, 0.0), Vec2::new(x, 1.0))
            }
            Direction::TopBottom => {
                let y = on_grid(middle.y);
                Mat3::mirror(Vec2::new(0.0, y), Vec2::new(1.0, y))
            }
        })
    }
}

/// The line MIRROR mirrors in.
#[derive(Clone, Copy)]
enum Line {
    Unknown,
    From(Vec2),
    /// Known; what remains is whether the shapes themselves go.
    Known(Vec2, Vec2),
}

struct Mirror {
    line: Line,
    /// Mirrored where they stand, with no line asked for.
    direction: Option<Direction>,
}

impl Then for Mirror {
    fn name(&self) -> &'static str {
        "MIRROR"
    }
    fn told(&mut self, word: &str) -> bool {
        self.direction = Direction::of(word).or(self.direction);
        Direction::of(word).is_some()
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        let Some(direction) = self.direction else { return Ok(Step::Continue) };
        let m = direction.about_middle(s, shapes)?;
        transform(s, shapes, &m, false)?;
        finished(s)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.line {
            Line::Unknown => Prompt::new("Specify first point of mirror line", Accept::POINT),
            Line::From(a) => Prompt::new("Specify second point of mirror line", Accept::POINT).base(a),
            Line::Known(..) => Prompt::new("Erase source objects?", Accept::TEXT).kw(&["Yes", "No"]).default("No"),
        }
    }
    fn input(&mut self, s: &mut Session, shapes: &[Handle], i: Input) -> Result<Step> {
        if let Input::Keyword(word) = &i
            && matches!(self.line, Line::Unknown)
            && self.told(word)
        {
            return self.begin(s, shapes);
        }
        self.line = match (self.line, i) {
            (Line::Known(a, b), i) => {
                let erase = matches!(&i, Input::Keyword(k) if k == "Yes");
                transform(s, shapes, &Mat3::mirror(a, b), !erase)?;
                return finished(s);
            }
            (_, Input::Enter) => return Ok(Step::Done),
            (Line::Unknown, Input::Point(p)) => Line::From(p),
            (Line::From(a), Input::Point(b)) if a.near(b, EPS) => return Err(say("Mirror line points must differ.")),
            (Line::From(a), Input::Point(b)) => Line::Known(a, b),
            (known, _) => known,
        };
        Ok(Step::Continue)
    }
    fn follow(&self, _s: &Session, c: Vec2) -> Option<Follow> {
        match self.line {
            Line::Unknown => None,
            Line::From(a) => Some(Follow { matrix: Mat3::mirror(a, c), band: Some((a, c)) }),
            Line::Known(a, b) => Some(Follow { matrix: Mat3::mirror(a, b), band: None }),
        }
    }
}
