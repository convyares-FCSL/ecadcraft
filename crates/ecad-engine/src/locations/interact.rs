//! The Location Box tool: a rectangle (two corners, pressed and dragged or clicked), a closed polyline (points, then
//! Close) or an existing closed polyline (Select). The box is left selected, and Properties says whether it is a
//! location, a function or both; a designation typed before the first corner (`+CP1`, `=F1`, `=F1+CP1`) says it at once.
//! Live, the device symbols the outline would hold get a ring (`ecad.check-warning` for one with another value). Esc at
//! any step writes nothing; the commit is the `locationbox` JSON form, one transaction.

use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::{Primitive, Pt, Subject};

use crate::convert::kind_for_primitive;
use crate::pointer::pick::{can_start, in_range, pick_radius, pt, read};
use crate::pointer::preview::{ATTACHED_ACI, preview_entity};
use crate::properties::forms::{R, Safe, commit_of, other, safely};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::reports::commands::boxes;

/// `ecad.check-warning`.
const WARNING_ACI: u8 = 2;

/// `locationbox`: the click-based form.
pub(crate) fn locationbox(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    // The project's default: the drawing mode last chosen.
    let polyline = read(s, |p, _| Ok(p.defaults.box_polyline)).unwrap_or(false);
    let mut tool = LocationBox { says: Says::default(), mode: Mode::Start, polyline, points: Vec::new(), anchors: Vec::new() };
    tool.load_anchors(s);
    Ok(Box::new(Safe(tool)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Start,
    Rectangle,
    Polyline,
    Select,
}

/// A location and a function, either of which may be missing.
#[derive(Debug, Clone, Default, PartialEq)]
struct Says {
    location: Option<String>,
    function: Option<String>,
}

impl Says {
    /// What a typed designation says: `+CP1`, `=F1`, or both one after the other. `None`: it starts with neither sign.
    fn typed(text: &str) -> Option<Says> {
        let text = text.trim();
        let split = |other: char| text.find(other).map_or((text, None), |i| (text.get(..i).unwrap_or(text), text.get(i..)));
        let (first, second) = match text.chars().next()? {
            '+' => split('='),
            '=' => split('+'),
            _ => return None,
        };
        let own = |sign: char| [Some(first), second].into_iter().flatten().find(|t| t.starts_with(sign)).map(str::to_string);
        Some(Says { location: own('+'), function: own('=') })
    }
}

struct LocationBox {
    /// What was typed for the box; nothing: Properties says it.
    says: Says,
    mode: Mode,
    /// The drawing mode a first point starts (the project's default, changed by a keyword).
    polyline: bool,
    points: Vec<Pt>,
    /// The device symbols on the page: anchor and what the device itself says.
    anchors: Vec<(Pt, Says)>,
}

impl LocationBox {
    fn load_anchors(&mut self, s: &Session) {
        self.anchors = read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(doc
                .representations_on(page)
                .filter_map(|(_, r)| {
                    let Subject::Device(c) = r.subject else { return None };
                    if !ecad_electrical::locations::is_device(doc, c) {
                        return None;
                    }
                    let device = doc.devices().get(&c);
                    let own = |a: Aspect| designations::shown(doc, a, device.and_then(|x| designations::device_key(x, a)).as_deref());
                    Some((ecad_electrical::locations::anchor(doc, r)?, Says { location: own(Aspect::Location), function: own(Aspect::Function) }))
                })
                .collect())
        })
        .unwrap_or_default();
    }

    fn outline(&self, cursor: Option<Pt>) -> Vec<Pt> {
        match (self.mode, self.points.as_slice(), cursor) {
            (Mode::Rectangle, [a], Some(c)) => ecad_electrical::reports::commands::boxes::rectangle(*a, c),
            (Mode::Polyline, pts, c) => {
                let mut v = pts.to_vec();
                v.extend(c);
                v
            }
            _ => Vec::new(),
        }
    }

    /// Draw the box of `shape` and leave it selected, for Properties.
    fn finish(&mut self, s: &mut Session, shape: boxes::Shape) -> R<Step> {
        let bounded = |v: Vec<Pt>| ecad_electrical::commands::input::Bounded(v.into_iter().map(ecad_electrical::commands::input::Point).collect());
        let mut params = boxes::LocationboxParams { location: self.says.location.clone(), function: self.says.function.clone(), ..Default::default() };
        match shape {
            boxes::Shape::Corners(a, b) => params.corners = Some(ecad_electrical::commands::input::Bounded(vec![
                ecad_electrical::commands::input::Point(a),
                ecad_electrical::commands::input::Point(b),
            ])),
            boxes::Shape::Points(v) => params.points = Some(bounded(v)),
            boxes::Shape::Item(id) => params.item = Some(id),
        }
        match commit_of::<boxes::Locationbox>(s, &params) {
            Ok(made) => {
                select_item(s, made.item);
                Ok(Step::Done)
            }
            Err(e) => {
                // The step stays open: too small, not a closed polyline…
                s.echo(e.to_string());
                if self.mode == Mode::Rectangle {
                    self.points.clear();
                }
                Ok(Step::Continue)
            }
        }
    }

    /// Draw closed polylines (`true`) or rectangles from now on, here and in the project's defaults.
    fn keep_mode(&mut self, s: &mut Session, polyline: bool) {
        self.polyline = polyline;
        let _ = crate::commands::on_any_page(s, |p, _| {
            p.defaults.box_polyline = polyline;
            Ok(())
        });
    }

    fn close(&mut self, s: &mut Session) -> R<Step> {
        if self.points.len() < 3 {
            s.echo("A location box needs at least three points.");
            return Ok(Step::Continue);
        }
        self.finish(s, boxes::Shape::Points(self.points.clone()))
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Keyword(k) | Input::Text(k) => match (self.mode, k.trim().to_ascii_lowercase().as_str()) {
                (Mode::Start | Mode::Rectangle, "p" | "polyline") if self.points.is_empty() => {
                    self.keep_mode(s, true);
                    self.mode = Mode::Polyline;
                    Ok(Step::Continue)
                }
                (Mode::Start | Mode::Polyline, "r" | "rectangle") if self.points.is_empty() => {
                    self.keep_mode(s, false);
                    self.mode = Mode::Rectangle;
                    Ok(Step::Continue)
                }
                (Mode::Start | Mode::Rectangle | Mode::Polyline, "s" | "select") if self.points.is_empty() => {
                    self.mode = Mode::Select;
                    Ok(Step::Continue)
                }
                (Mode::Polyline, "u" | "undo") => {
                    self.points.pop();
                    Ok(Step::Continue)
                }
                (Mode::Polyline, "c" | "close") => self.close(s),
                _ if self.points.is_empty() => match Says::typed(&k) {
                    Some(says) => {
                        self.says = says;
                        Ok(Step::Continue)
                    }
                    None => Err(other("Click a corner, or type a location (+CP1) or a function (=F1).")),
                },
                _ => Err(other(format!("\"{}\" is not an option here.", k.trim()))),
            },
            Input::Enter => match self.mode {
                Mode::Polyline if !self.points.is_empty() => self.close(s),
                Mode::Start if self.points.is_empty() => {
                    self.mode = Mode::Rectangle;
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Done),
            },
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let at = pt(p);
                match self.mode {
                    Mode::Start => {
                        self.mode = if self.polyline { Mode::Polyline } else { Mode::Rectangle };
                        self.points.push(at);
                        Ok(Step::Continue)
                    }
                    Mode::Rectangle => match self.points.first().copied() {
                        None => {
                            self.points.push(at);
                            Ok(Step::Continue)
                        }
                        Some(a) => self.finish(s, boxes::Shape::Corners(a, at)),
                    },
                    Mode::Polyline => {
                        let tol = pick_radius(s).unwrap_or(1.0);
                        if self.points.len() >= 3 && self.points.first().is_some_and(|f| f.dist(at) <= tol) {
                            return self.close(s);
                        }
                        self.points.push(at);
                        Ok(Step::Continue)
                    }
                    Mode::Select => {
                        let tol = pick_radius(s).unwrap_or(1.0);
                        let item =
                            read(s, |p, page| Ok(ecad_electrical::locations::outline_at(p.ledger.document(), page, at, tol))).map_err(other)?;
                        match item {
                            Some(id) => self.finish(s, boxes::Shape::Item(id)),
                            None => {
                                s.echo(ecad_electrical::locations::NOT_CLOSED);
                                Ok(Step::Continue)
                            }
                        }
                    }
                }
            }
            _ => Ok(Step::Continue),
        }
    }
}

/// Select the drawn item `id` alone, so that Properties shows what it is of.
pub(crate) fn select_item(s: &mut Session, id: ecad_model::ItemId) {
    let h = read(s, |p, page| Ok(p.pages.get(&page).and_then(|v| v.map.item(id)))).ok().flatten();
    if let Some(h) = h {
        s.set_selection(vec![h]);
    }
}

/// A prompt for a corner that also takes a typed designation.
fn corner_or_words(message: String) -> Prompt {
    Prompt::new(message, Accept { text: true, ..Accept::POINT })
}

impl Interactive for LocationBox {
    fn name(&self) -> &'static str {
        "LOCATIONBOX"
    }
    /// The ask alone: the prompt adds the default (`<Rectangle>`) and the keywords (`or [Polyline/…]`).
    fn prompt(&self, _s: &Session) -> Prompt {
        match (self.mode, self.points.len()) {
            (Mode::Start, _) => {
                let mode = if self.polyline { "Polyline" } else { "Rectangle" };
                corner_or_words(format!("Click the first corner <{mode}>")).kw(&["Polyline", "Rectangle", "Select"])
            }
            (Mode::Rectangle, 0) => corner_or_words("Click the first corner".into()).kw(&["Polyline", "Select"]),
            (Mode::Rectangle, _) => {
                let p = Prompt::new("Click the other corner", Accept::POINT);
                match self.points.first() {
                    Some(a) => p.corner(Vec2::new(a.x, a.y)),
                    None => p,
                }
            }
            (Mode::Polyline, 0) => corner_or_words("Click the first point".into()).kw(&["Rectangle", "Select"]),
            (Mode::Polyline, _) => Prompt::new("Click the next point", Accept::POINT).kw(&["Undo", "Close"]),
            (Mode::Select, _) => Prompt::new("Pick a closed polyline", Accept::POINT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "locationbox", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let v = self.outline(Some(pt(cursor)));
        if v.len() < 2 {
            return Vec::new();
        }
        vec![kind_for_primitive(&Primitive::Polyline { vertices: v, closed: true, bulges: ecad_model::Bulges::STRAIGHT })]
    }
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let v = self.outline(Some(pt(cursor)));
        if v.len() < 3 {
            return Vec::new();
        }
        let r = pick_radius(s).unwrap_or(1.0) * 1.5;
        let another = |ours: &Option<String>, own: &Option<String>| ours.is_some() && own.is_some() && ours != own;
        self.anchors
            .iter()
            .filter(|(a, _)| ecad_electrical::locations::contains(&v, *a))
            .map(|(a, own)| {
                let other = another(&self.says.location, &own.location) || another(&self.says.function, &own.function);
                let aci = if other { WARNING_ACI } else { ATTACHED_ACI };
                preview_entity(s, kind_for_primitive(&Primitive::Circle { center: *a, radius: r }), aci)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Says;

    #[test]
    fn a_typed_designation_says_a_location_a_function_or_both() {
        let says = |l: Option<&str>, f: Option<&str>| Some(Says { location: l.map(str::to_string), function: f.map(str::to_string) });
        assert_eq!(Says::typed(" +SITE+CP1 "), says(Some("+SITE+CP1"), None));
        assert_eq!(Says::typed("=PUMP"), says(None, Some("=PUMP")));
        assert_eq!(Says::typed("=PUMP+CP1"), says(Some("+CP1"), Some("=PUMP")));
        assert_eq!(Says::typed("+CP1=PUMP"), says(Some("+CP1"), Some("=PUMP")));
        assert_eq!(Says::typed("CP1"), None, "it does not say which it is");
    }
}
