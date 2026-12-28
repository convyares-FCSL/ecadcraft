// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! PLINE: straight pieces and arcs in one shape, each with its own width if wanted.

use serde_json::Value;

use super::params::{bad, bool_or, f64_opt, made, point_value, say, size_param};
use super::pline_options::{Ask, From, Then};
use super::then::line;
use crate::own::doc::{EntityKind, Handle, LwPolyline};
use crate::own::geom::{PolyVertex, Vec2, arc_to_bulge, bulge_to_arc};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, parse_distance};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("pline", "Polyline", run)
            .menu(&["Draw", "Polyline"])
            .alias(&["pl"])
            .params("{vertices: [[x,y] | {p:[x,y], bulge, startWidth, endWidth}], closed?, width? (default PLINEWID unless vertices give widths)}")
            .interactive(|_| Ok(Box::new(PlineM::default()))),
    ]
}

pub(super) fn poly(vertices: Vec<PolyVertex>, closed: bool, const_width: f64) -> EntityKind {
    EntityKind::LwPolyline(LwPolyline { vertices, closed, const_width, fill: None })
}

fn corner(v: &Value) -> Option<PolyVertex> {
    if let Some(p) = point_value(v) {
        return Some(PolyVertex::new(p));
    }
    let number = |key| f64_opt(v, key).unwrap_or(0.0);
    let p = v.get("p").and_then(point_value)?;
    Some(PolyVertex { p, bulge: number("bulge"), start_width: number("startWidth"), end_width: number("endWidth") })
}

/// The width the last polyline was given.
fn last_width(s: &Session) -> Result<f64> {
    Ok(Some(s.doc()?.header.f64("PLINEWID", 0.0)).filter(|w| *w > 0.0).unwrap_or(0.0))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let given = p.get("vertices").or_else(|| p.get("points")).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let mut own_widths = false;
    for v in given {
        for key in ["startWidth", "endWidth"] {
            own_widths |= size_param("pline", v, key, true)?.is_some();
        }
    }
    let vertices: Vec<PolyVertex> = given.iter().filter_map(corner).collect();
    if vertices.len() < 2 {
        return Err(bad("pline", "`vertices` needs at least 2 points"));
    }
    let width = match size_param("pline", p, "width", true)? {
        Some(w) => w,
        None if own_widths => 0.0,
        None => last_width(s)?,
    };
    made(s.add_entity(poly(vertices, bool_or(p, "closed", false), width))?)
}

/// The Width and Halfwidth options: what is asked for now.
#[derive(Clone, Copy)]
struct AskWidth {
    end: bool,
    /// From the middle of the line to its edge.
    half: bool,
}

#[derive(Default)]
struct PlineM {
    corners: Vec<PolyVertex>,
    arcs: bool,
    /// How wide the next piece starts and ends.
    widths: (f64, f64),
    /// The polyline in the drawing, from its second corner on.
    drawn: Option<Handle>,
    asking_width: Option<AskWidth>,
    option: Option<Ask>,
}

impl PlineM {
    fn shape(&self, closed: bool) -> EntityKind {
        let mut corners = self.corners.clone();
        let pieces = if closed { corners.len() } else { corners.len().saturating_sub(1) };
        let width = corners.first().map_or(0.0, |v| v.start_width);
        // One width all along is kept as that.
        if !corners.iter().take(pieces).all(|v| v.start_width == width && v.end_width == width) {
            return poly(corners, closed, 0.0);
        }
        for v in &mut corners {
            (v.start_width, v.end_width) = (0.0, 0.0);
        }
        poly(corners, closed, width)
    }

    /// Puts what there is of it in the drawing.
    fn show(&mut self, s: &mut Session, closed: bool) -> Result<()> {
        if self.corners.len() < 2 {
            if let Some(h) = self.drawn.take() {
                s.doc_mut()?.remove_entity(h);
            }
            return Ok(());
        }
        let shape = self.shape(closed);
        match self.drawn {
            Some(h) => s.doc_mut()?.modify_entity(h, |e| e.kind = shape)?,
            None => self.drawn = Some(s.add_entity(shape)?),
        }
        Ok(())
    }

    /// Where it ends and which way it goes there; to the right before there is a piece.
    fn from(&self) -> Option<From> {
        let at = self.corners.last()?.p;
        let way = self.corners.len().checked_sub(2).and_then(|i| self.corners.get(i)).map_or(Vec2::X, |before| {
            bulge_to_arc(before.p, at, before.bulge).map_or((at - before.p).normalized(), |(arc, ccw)| {
                let across = (at - arc.center).perp().normalized();
                if ccw { across } else { -across }
            })
        });
        Some(From { at, way })
    }

    /// The bulge of an arc to `p` that carries on smoothly.
    fn smooth(&self, p: Vec2) -> f64 {
        self.from().map_or(0.0, |from| {
            let chord = p - from.at;
            // The arc turns twice as far as its chord does.
            arc_to_bulge(2.0 * from.way.cross(chord).atan2(from.way.dot(chord)))
        })
    }

    /// The piece that starts at the last corner gets its bulge and widths; those after it are as wide as it ends.
    fn begin_piece(&mut self, bulge: f64) {
        if let Some(last) = self.corners.last_mut() {
            last.bulge = bulge;
            (last.start_width, last.end_width) = self.widths;
            self.widths.0 = self.widths.1;
        }
    }

    fn add(&mut self, s: &mut Session, p: Vec2, bulge: f64) -> Result<Step> {
        self.begin_piece(bulge);
        self.corners.push(PolyVertex::new(p));
        self.show(s, false)?;
        Ok(Step::Continue)
    }

    fn undo(&mut self, s: &mut Session) -> Result<Step> {
        self.corners.pop();
        if let Some(last) = self.corners.last_mut() {
            *last = PolyVertex::new(last.p);
        }
        // Back to arcs or straight pieces, as the piece that is last now.
        self.arcs = self.corners.len().checked_sub(2).and_then(|i| self.corners.get(i)).is_some_and(|v| v.bulge != 0.0);
        self.show(s, false)?;
        Ok(Step::Continue)
    }

    fn width(&mut self, s: &mut Session, ask: AskWidth, i: Input) -> Result<Step> {
        match i {
            Input::Text(t) => {
                let typed = parse_distance(&t).ok_or_else(|| say("Requires a distance."))?.max(0.0);
                let width = if ask.half { typed * 2.0 } else { typed };
                *(if ask.end { &mut self.widths.1 } else { &mut self.widths.0 }) = width;
            }
            Input::Enter => {}
            _ => return Ok(Step::Continue),
        }
        if ask.end {
            self.asking_width = None;
            s.doc_mut()?.header.set_f64("PLINEWID", self.widths.1);
        } else {
            self.widths.1 = self.widths.0;
            self.asking_width = Some(AskWidth { end: true, ..ask });
        }
        Ok(Step::Continue)
    }

    fn keyword(&mut self, s: &mut Session, word: &str) -> Result<Step> {
        match word {
            "Arc" => self.arcs = true,
            "Line" => self.arcs = false,
            "Close" | "CLose" => {
                let bulge = self.corners.first().filter(|_| self.arcs).map_or(0.0, |first| self.smooth(first.p));
                self.begin_piece(bulge);
                self.show(s, true)?;
                return Ok(Step::Done);
            }
            "Undo" => return self.undo(s),
            "Width" | "Halfwidth" => self.asking_width = Some(AskWidth { end: false, half: word == "Halfwidth" }),
            word => self.option = Some(Ask::option(word, self.arcs).ok_or_else(|| say("Point or option keyword required."))?),
        }
        Ok(Step::Continue)
    }
}

impl Interactive for PlineM {
    fn name(&self) -> &'static str {
        "PLINE"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        let width = last_width(s)?;
        self.widths = (width, width);
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        if let Some(AskWidth { end, half }) = self.asking_width {
            let (which, width) = if end { ("ending", self.widths.1) } else { ("starting", self.widths.0) };
            let (what, width) = if half { ("half-width", width / 2.0) } else { ("width", width) };
            return Prompt::new(format!("Specify {which} {what}"), Accept::NUMBER).default(format!("{width:.4}"));
        }
        let Some(from) = self.from() else { return Prompt::new("Specify start point", Accept::POINT) };
        if let Some(option) = self.option {
            return option.prompt(from);
        }
        let (words, options): (&str, &[&str]) = match (self.arcs, self.corners.len()) {
            (true, _) => {
                ("Specify endpoint of arc", &["Angle", "CEnter", "CLose", "Direction", "Halfwidth", "Line", "Radius", "Second pt", "Undo", "Width"])
            }
            (false, 1) => ("Specify next point", &["Arc", "Halfwidth", "Length", "Undo", "Width"]),
            (false, _) => ("Specify next point", &["Arc", "Close", "Halfwidth", "Length", "Undo", "Width"]),
        };
        Prompt::new(words, Accept::POINT).kw(options).base(from.at)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if let Some(ask) = self.asking_width {
            return self.width(s, ask, i);
        }
        if let (Some(option), Some(from)) = (self.option, self.from()) {
            self.option = match option.input(from, i)? {
                Then::Ask(next) => Some(next),
                Then::Back => None,
                Then::Draw((end, bulge)) => {
                    self.option = None;
                    return self.add(s, end, bulge);
                }
            };
            return Ok(Step::Continue);
        }
        match i {
            Input::Point(p) => {
                if self.corners.is_empty() {
                    s.echo(format!("Current line-width is {:.4}", self.widths.0));
                }
                let bulge = if self.arcs { self.smooth(p) } else { 0.0 };
                self.add(s, p, bulge)
            }
            Input::Keyword(k) => self.keyword(s, &k),
            Input::Enter => Ok(Step::Done),
            _ => Err(say("Point or option keyword required.")),
        }
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        let Some(from) = self.from() else { return Vec::new() };
        let piece = match self.option {
            Some(option) => option.piece_at(from, c),
            None if self.arcs => Some((c, self.smooth(c))),
            None => return vec![line(from.at, c)],
        };
        piece.map(|(end, bulge)| poly(vec![PolyVertex::with_bulge(from.at, bulge), PolyVertex::new(end)], false, 0.0)).into_iter().collect()
    }
}
