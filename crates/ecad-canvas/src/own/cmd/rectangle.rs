// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! RECTANG: by two corners, from its middle, by its sides or by its area, turned if wanted, its corners cut or rounded.

use serde_json::Value;

use super::params::{bad, bool_or, f64_opt, made, point_param, point_req, say, size_param};
use super::pline::poly;
use crate::own::doc::EntityKind;
use crate::own::geom::{PI, PolyVertex, Vec2, arc_to_bulge};
use crate::own::session::{
    Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step, from_degrees, parse_angle, parse_distance, to_degrees,
};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("rectang", "Rectangle", run)
            .menu(&["Draw", "Rectangle"])
            .alias(&["rec", "rectangle"])
            .params(
                "{p1, p2 | dimensions: [l, w] (p2 picks the quadrant) | area + length|breadth (the outline encloses it, cut corners included), \
                 rotation? (deg), fillet? (wins over a chamfer), chamfer?: [d1, d2], width?, center?: bool (p1 is the middle)}",
            )
            .interactive(|_| Ok(Box::new(RectangleM::default()))),
    ]
}

/// How rectangles are drawn; each starts as the last one was.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::own) struct Rectangles {
    corners: Corners,
    /// Of the line.
    width: f64,
    rotation: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Corners {
    #[default]
    Square,
    /// Cut by this much of the side into the corner, and of the side out of it.
    Cut(f64, f64),
    Round(f64),
}

impl Corners {
    /// How much of the side into a corner is gone, and of the side out of it.
    fn gone(self) -> Option<(f64, f64)> {
        match self {
            Corners::Round(r) if r > 0.0 => Some((r, r)),
            Corners::Cut(a, b) if a > 0.0 && b > 0.0 => Some((a, b)),
            _ => None,
        }
    }
    /// Whether they fit a rectangle of this size.
    fn fit(self, size: Vec2) -> bool {
        self.gone().is_none_or(|(a, b)| a + b <= size.x.abs().min(size.y.abs()) + 1e-12)
    }
    /// The area the four take off.
    fn area(self) -> f64 {
        match (self, self.gone()) {
            (_, None) => 0.0,
            (Corners::Round(r), _) => (4.0 - PI) * r * r,
            (_, Some((a, b))) => 2.0 * a * b,
        }
    }
    /// The outline from the origin to `size`, along X first. Corners too large for it stay square, as two corners in one
    /// place each.
    fn outline(self, size: Vec2) -> Vec<PolyVertex> {
        let square = [Vec2::ZERO, Vec2::new(size.x, 0.0), size, Vec2::new(0.0, size.y)];
        let Some((a, b)) = self.gone() else { return square.into_iter().map(PolyVertex::new).collect() };
        let bulge = if matches!(self, Corners::Round(_)) { arc_to_bulge(PI / 2.0) * (size.x * size.y).signum() } else { 0.0 };
        let along = [Vec2::new(size.x, 0.0), Vec2::new(0.0, size.y)].map(Vec2::normalized);
        let ways = [(-along[1], along[0]), (along[0], along[1]), (along[1], -along[0]), (-along[0], -along[1])];
        let cut = |(corner, (into, out)): (Vec2, (Vec2, Vec2))| {
            if self.fit(size) {
                [PolyVertex::with_bulge(corner - into * a, bulge), PolyVertex::new(corner + out * b)]
            } else {
                [PolyVertex::new(corner); 2]
            }
        };
        square.into_iter().zip(ways).flat_map(cut).collect()
    }
}

impl Rectangles {
    fn shape(&self, first: Vec2, size: Vec2) -> EntityKind {
        let outline = self.corners.outline(size).into_iter();
        poly(outline.map(|v| PolyVertex { p: first + v.p.rotate(self.rotation), ..v }).collect(), true, self.width)
    }

    /// The size with this area and one side this long. What the corners take off is added, unless they don't fit then.
    fn of_area(&self, area: f64, side: f64, breadth: bool) -> Vec2 {
        let size = |area: f64| if breadth { Vec2::new(area / side, side) } else { Vec2::new(side, area / side) };
        Some(size(area + self.corners.area())).filter(|s| self.corners.fit(*s)).unwrap_or(size(area))
    }

    /// The ones that are set, in words, with lengths `real` times what they are on the drawing.
    fn words(&self, real: f64) -> Option<String> {
        let mut words = Vec::new();
        match self.corners {
            Corners::Cut(a, b) if a > 0.0 || b > 0.0 => words.push(format!("Chamfer={:.4} x {:.4}", a * real, b * real)),
            Corners::Round(r) if r > 0.0 => words.push(format!("Fillet={:.4}", r * real)),
            _ => {}
        }
        if self.width > 0.0 {
            words.push(format!("Width={:.4}", self.width));
        }
        let turned = self.turned();
        if turned != "0.00" {
            words.push(format!("Rotation={turned}"));
        }
        (!words.is_empty()).then(|| format!("Current rectangle modes:  {}", words.join("  ")))
    }

    fn turned(&self) -> String {
        Some(format!("{:.2}", to_degrees(self.rotation))).filter(|t| t != "360.00").unwrap_or("0.00".into())
    }
}

fn has_area(size: Vec2) -> bool {
    size.is_finite() && size.x.abs() >= 1e-12 && size.y.abs() >= 1e-12
}

/// `size` towards `to`, which goes left or down where it does.
fn towards(size: Vec2, to: Vec2) -> Vec2 {
    let way = |size: f64, to: f64| if to < 0.0 { -size } else { size };
    Vec2::new(way(size.x, to.x), way(size.y, to.y))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let bad = |m: &str| bad("rectang", m);
    let first = point_req("rectang", p, "p1")?;
    let pair = |key: &str| {
        let both = p.get(key)?.as_array()?;
        let number = |i: usize| both.get(i).and_then(Value::as_f64).filter(|v| v.is_finite());
        Some((number(0), number(1)))
    };
    let corners = match (size_param("rectang", p, "fillet", true)?.filter(|r| *r > 0.0), pair("chamfer")) {
        (_, Some((a, b))) if a.is_some_and(|a| a < 0.0) || b.is_some_and(|b| b < 0.0) => {
            return Err(bad("`chamfer` distances must be zero or positive"));
        }
        (Some(r), _) => Corners::Round(r),
        (None, Some((a, b))) => Corners::Cut(a.unwrap_or(0.0), b.unwrap_or(0.0)),
        (None, None) => Corners::Square,
    };
    let width = size_param("rectang", p, "width", true)?.unwrap_or(0.0);
    let how = Rectangles { corners, width, rotation: from_degrees(f64_opt(p, "rotation").unwrap_or(0.0)) };
    let from_first = |q: Vec2| (q - first).rotate(-how.rotation);
    let middle = bool_or(p, "center", false);
    let size = if p.get("dimensions").is_some_and(Value::is_array) {
        let Some((Some(l), Some(w))) = pair("dimensions") else { return Err(bad("dimensions: [length, width]")) };
        towards(Vec2::new(l.abs(), w.abs()), point_param(p, "p2").map_or(Vec2::ZERO, from_first))
    } else if let Some(area) = f64_opt(p, "area") {
        if area <= 0.0 {
            return Err(bad("area must be positive"));
        }
        let side = |key| f64_opt(p, key).filter(|v| *v > 0.0);
        match (side("length"), side("breadth")) {
            (Some(l), _) => how.of_area(area, l, false),
            (None, Some(b)) => how.of_area(area, b, true),
            _ => return Err(bad("area needs `length` or `breadth`")),
        }
    } else {
        from_first(point_req("rectang", p, "p2")?) * if middle { 2.0 } else { 1.0 }
    };
    if !has_area(size) {
        return Err(bad("rectangle has no area"));
    }
    let corner = if middle { first - (size * 0.5).rotate(how.rotation) } else { first };
    made(s.add_entity(how.shape(corner, size))?)
}

/// What an option asks for now.
#[derive(Clone, Copy)]
enum Ask {
    CutInto,
    CutOut(f64),
    Round,
    Width,
    Area,
    /// Which side is given with the area.
    AreaBy(f64),
    AreaSide {
        area: f64,
        breadth: bool,
    },
    Length,
    Breadth(f64),
    Rotation,
    RotationFrom,
    RotationTo(Vec2),
}

#[derive(Default)]
struct RectangleM {
    first: Option<Vec2>,
    /// The first point is the middle.
    middle: bool,
    how: Rectangles,
    /// The sides, when they were typed: the last point only says which way it goes.
    sides: Option<Vec2>,
    /// The last area typed.
    area: Option<f64>,
    ask: Option<Ask>,
}

impl RectangleM {
    fn corner(&self, first: Vec2, size: Vec2) -> Vec2 {
        if self.middle { first - (size * 0.5).rotate(self.how.rotation) } else { first }
    }
    /// The size with its other corner at `p`.
    fn size(&self, first: Vec2, p: Vec2) -> Vec2 {
        let to = (p - first).rotate(-self.how.rotation);
        match self.sides {
            Some(sides) => towards(sides, to),
            None if self.middle => to * 2.0,
            None => to,
        }
    }
    fn finish(&self, s: &mut Session, size: Vec2) -> Result<Step> {
        let Some(first) = self.first else { return Ok(Step::Cancel) };
        if !has_area(size) {
            return Err(say("The rectangle has no area."));
        }
        s.add_entity(self.how.shape(self.corner(first, size), size))?;
        Ok(Step::Done)
    }
    /// The number offered at an option: what it is now.
    fn offered(&self, ask: Ask) -> f64 {
        let cut = if let Corners::Cut(a, b) = self.how.corners { (a, b) } else { (0.0, 0.0) };
        match ask {
            Ask::CutInto => cut.0,
            Ask::CutOut(into) => into,
            Ask::Round => {
                if let Corners::Round(r) = self.how.corners {
                    r
                } else {
                    0.0
                }
            }
            Ask::Width => self.how.width,
            Ask::Area => self.area.unwrap_or(100.0),
            Ask::Length => self.sides.map_or(10.0, |s| s.x),
            Ask::Breadth(_) => self.sides.map_or(10.0, |s| s.y),
            _ => 10.0,
        }
    }
    /// An answer to an option. One that can't be used leaves it asking.
    fn answer(&mut self, s: &mut Session, ask: Ask, i: Input) -> Result<Step> {
        let number = match &i {
            Input::Text(t) => parse_distance(t).ok_or_else(|| say("Requires a number.")),
            Input::Enter => Ok(self.offered(ask)),
            _ => Err(say("Requires a number.")),
        };
        let above = |v: f64| if v > 0.0 { Ok(v) } else { Err(say("Value must be positive.")) };
        self.ask = match (ask, i) {
            (Ask::CutInto, _) => Some(Ask::CutOut(number?.max(0.0))),
            (Ask::CutOut(into), _) => {
                self.how.corners = Corners::Cut(into, number?.max(0.0));
                None
            }
            (Ask::Round, _) => {
                self.how.corners = Corners::Round(number?.max(0.0));
                None
            }
            (Ask::Width, _) => {
                self.how.width = number?.max(0.0);
                None
            }
            (Ask::Area, _) => {
                self.area = Some(above(number?)?);
                self.area.map(Ask::AreaBy)
            }
            (Ask::AreaBy(area), i) => Some(Ask::AreaSide { area, breadth: matches!(i, Input::Keyword(k) if k == "Width") }),
            (Ask::AreaSide { area, breadth }, _) => {
                let side = above(number?)?;
                self.ask = None;
                return self.finish(s, self.how.of_area(area, side, breadth));
            }
            (Ask::Length, _) => Some(Ask::Breadth(number?.abs())),
            (Ask::Breadth(length), _) => {
                self.sides = Some(Vec2::new(length, number?.abs()));
                None
            }
            (Ask::Rotation, Input::Keyword(_)) => Some(Ask::RotationFrom),
            (Ask::Rotation, Input::Text(t)) => {
                self.how.rotation = parse_angle(&t).ok_or_else(|| say("Requires a valid angle."))?;
                None
            }
            (Ask::Rotation, Input::Point(p)) => {
                self.how.rotation = self.first.map_or(0.0, |f| f.angle_to(p));
                None
            }
            (Ask::RotationFrom, Input::Point(p)) => Some(Ask::RotationTo(p)),
            (Ask::RotationTo(from), Input::Point(p)) => {
                self.how.rotation = from.angle_to(p);
                None
            }
            _ => None,
        };
        s.rectangles = self.how;
        Ok(Step::Continue)
    }
    fn ask(&self, ask: Ask) -> Prompt {
        let number = |m: &str| Prompt::new(m, Accept::NUMBER).default(format!("{:.4}", self.offered(ask)));
        match ask {
            Ask::CutInto => number("Specify first chamfer distance for rectangles").length(),
            Ask::CutOut(_) => number("Specify second chamfer distance for rectangles").length(),
            Ask::Round => number("Specify fillet radius for rectangles").length(),
            Ask::Width => number("Specify line width for rectangles"),
            Ask::Area => number("Enter area of rectangle in current units").area(),
            Ask::AreaBy(_) => Prompt::new("Calculate rectangle dimensions based on", Accept::KEYWORD).kw(&["Length", "Width"]).default("Length"),
            Ask::AreaSide { breadth: false, .. } => number("Enter rectangle length").length(),
            Ask::AreaSide { .. } => number("Enter rectangle width").length(),
            Ask::Length => number("Specify length for rectangles").length(),
            Ask::Breadth(_) => number("Specify width for rectangles").length(),
            Ask::Rotation => {
                let ask = Prompt::new("Specify rotation angle", Accept::POINT_OR_NUMBER).kw(&["Pick points"]);
                ask.default(self.how.turned()).base_opt(self.first)
            }
            Ask::RotationFrom => Prompt::new("Specify first point", Accept::POINT),
            Ask::RotationTo(from) => Prompt::new("Specify second point", Accept::POINT).base(from),
        }
    }
}

impl Interactive for RectangleM {
    fn name(&self) -> &'static str {
        "RECTANG"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        self.how = s.rectangles;
        if let Some(words) = self.how.words(s.read_in().scale) {
            s.echo(words);
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match (self.ask, self.first) {
            (Some(ask), _) => self.ask(ask),
            (None, None) => {
                let words = if self.middle { "Specify center point for rectangle" } else { "Specify first corner point" };
                Prompt::new(words, Accept::POINT).kw(&["Chamfer", "CEnter", "Fillet", "Width"])
            }
            (None, Some(p)) => Prompt::new("Specify other corner point", Accept::POINT).kw(&["Area", "Dimensions", "Rotation"]).corner(p),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        if let Some(ask) = self.ask {
            return self.answer(s, ask, i);
        }
        match (i, self.first) {
            (Input::Keyword(k), _) if k == "CEnter" => self.middle = true,
            (Input::Keyword(k), _) => {
                self.ask = Some(match k.as_str() {
                    "Chamfer" => Ask::CutInto,
                    "Fillet" => Ask::Round,
                    "Width" => Ask::Width,
                    "Area" => Ask::Area,
                    "Dimensions" => Ask::Length,
                    _ => Ask::Rotation,
                });
            }
            (Input::Point(p), None) => self.first = Some(p),
            (Input::Point(p), Some(first)) => return self.finish(s, self.size(first, p)),
            (Input::Enter, _) => return Ok(Step::Cancel),
            _ => {}
        }
        Ok(Step::Continue)
    }
    fn preview(&self, _s: &Session, c: Vec2) -> Vec<EntityKind> {
        let first = self.first.filter(|_| self.ask.is_none());
        let size = first.map(|first| (first, self.size(first, c))).filter(|(_, size)| has_area(*size));
        size.map(|(first, size)| self.how.shape(self.corner(first, size), size)).into_iter().collect()
    }
}
