//! The Location Box tool: a rectangle (two corners, pressed and dragged or clicked), a closed polyline (points, then
//! Close) or an existing closed polyline (Select). Then it asks which location or function the box is for
//! ([`super::next::Choice`]) and shows the name where it will stand; Enter makes the box with its name. A designation typed
//! before the first corner (`+CP1`, `=F1`, `=F1+CP1`) says it at once, and nothing more is asked. The box is left selected.
//! Live, the device symbols the outline would hold get a ring (`ecad.check-warning` for one with another value). Esc at
//! any step writes nothing; the commit is the `locationbox` JSON form, one transaction.
//!
//! The Device Outline tool draws the same frame round what belongs to one device: the one device selected when it starts,
//! else the one whose symbol is clicked or whose tag is typed. It commits the `deviceoutline` JSON form.

use ecad_canvas::doc::{Entity, EntityKind, Handle};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::{DeviceId, Primitive, Pt, Subject};

use crate::convert::kind_for_primitive;
use crate::locations::next::Choice;
use crate::pointer::pick::{can_start, in_range, pick, pick_radius, pt, read};
use crate::pointer::preview::{ATTACHED_ACI, preview_entity};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, commit_of, other, safely};
use crate::styles::draw::DrawStyles;
use ecad_electrical::commands::input::{Bounded, OUT_OF_RANGE, Point};
use ecad_electrical::locations::commands::outlines::{Deviceoutline, DeviceoutlineParams};
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::locations::{name_place, outlines};
use ecad_electrical::reports::commands::boxes;

/// `ecad.check-warning`.
const WARNING_ACI: u8 = 2;

/// `locationbox`: the click-based form.
pub(crate) fn locationbox(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    // The project's default: the drawing mode last chosen.
    let polyline = read(s, |p, _| Ok(p.defaults.box_polyline)).unwrap_or(false);
    let mut tool = Frame { of: Of::Place(BoxFor::default()), mode: Mode::Start, polyline, points: Vec::new(), drawn: None, anchors: Vec::new() };
    tool.load_anchors(s);
    Ok(Box::new(Safe(tool)))
}

/// `deviceoutline`: the click-based form.
pub(crate) fn deviceoutline(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let polyline = read(s, |p, _| Ok(p.defaults.box_polyline)).unwrap_or(false);
    // The one device of what is selected is the one the person picked.
    let picked: std::collections::BTreeSet<DeviceId> = s.selection().iter().filter_map(|h| device_at(s, *h)).collect();
    let device = if picked.len() == 1 { picked.first().copied() } else { None };
    Ok(Box::new(Safe(Frame { of: Of::Device(device), mode: Mode::Start, polyline, points: Vec::new(), drawn: None, anchors: Vec::new() })))
}

/// The device whose symbol or tag is drawn as `h` on the active page.
fn device_at(s: &Session, h: Handle) -> Option<DeviceId> {
    read(s, |p, page| {
        let doc = p.ledger.document();
        let rep = match p.pages.get(&page).and_then(|v| v.map.get(h)) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(_, r)| r),
            Some(Mapped::Tag(r) | Mapped::Marker(r, _)) => doc.representations().get(&r),
            _ => None,
        };
        Ok(rep.and_then(|r| if let Subject::Device(c) = r.subject { Some(c) } else { None }))
    })
    .ok()
    .flatten()
}

/// What the frame is drawn for.
#[derive(Debug, Clone, PartialEq)]
enum Of {
    /// A location box, and what was typed for it; nothing: it is asked once the box is drawn.
    Place(BoxFor),
    /// A device's outline, and the device once it is chosen.
    Device(Option<DeviceId>),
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
struct BoxFor {
    location: Option<String>,
    function: Option<String>,
}

impl BoxFor {
    /// `designation` as the location or the function.
    fn one(aspect: Aspect, designation: String) -> BoxFor {
        match aspect {
            Aspect::Location => BoxFor { location: Some(designation), function: None },
            Aspect::Function => BoxFor { location: None, function: Some(designation) },
        }
    }

    /// What a typed designation says: `+CP1`, `=F1`, or both one after the other. `None`: it starts with neither sign.
    fn typed(text: &str) -> Option<BoxFor> {
        let text = text.trim();
        let split = |other: char| text.find(other).map_or((text, None), |i| (text.get(..i).unwrap_or(text), text.get(i..)));
        let (first, second) = match text.chars().next()? {
            '+' => split('='),
            '=' => split('+'),
            _ => return None,
        };
        let own = |sign: char| [Some(first), second].into_iter().flatten().find(|t| t.starts_with(sign)).map(str::to_string);
        Some(BoxFor { location: own('+'), function: own('=') })
    }
}

struct Frame {
    of: Of,
    mode: Mode,
    /// The drawing mode a first point starts (the project's default, changed by a keyword).
    polyline: bool,
    points: Vec<Pt>,
    /// The box as drawn and its corners, once it asks what the box is for.
    drawn: Option<(boxes::Shape, Vec<Pt>)>,
    /// The device symbols on the page: anchor and what the device itself says.
    anchors: Vec<(Pt, BoxFor)>,
}

impl Frame {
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
                    Some((ecad_electrical::locations::anchor(doc, r)?, BoxFor { location: own(Aspect::Location), function: own(Aspect::Function) }))
                })
                .collect())
        })
        .unwrap_or_default();
    }

    fn outline(&self, cursor: Option<Pt>) -> Vec<Pt> {
        if let Some((_, corners)) = &self.drawn {
            return corners.clone();
        }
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

    /// The box is drawn as `shape`: ask what it is for, where nothing says it yet, else make it.
    fn finish(&mut self, s: &mut Session, shape: boxes::Shape) -> R<Step> {
        if self.of != Of::Place(BoxFor::default()) {
            return Ok(self.make(s, shape, None));
        }
        match read(s, |p, _| Ok(boxes::corners_of(p.ledger.document(), &shape)?)) {
            Ok(corners) => self.drawn = Some((shape, corners)),
            Err(e) => self.refused(s, &e.to_string()),
        }
        Ok(Step::Continue)
    }

    /// The outline is refused and the step stays open: too small, not a closed polyline.
    fn refused(&mut self, s: &mut Session, why: &str) {
        s.echo(why);
        if self.mode == Mode::Rectangle {
            self.points.clear();
        }
    }

    /// What the box drawn is for: Enter takes what is chosen, a text typed is the location or function itself.
    fn answer(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let mut choice = read(s, |p, _| Ok(p.defaults.location_box.clone())).map_err(other)?;
        let says = match i {
            Input::Cancel => return Ok(Step::Cancel),
            Input::Enter => {
                let chosen = choice.designation.clone().ok_or_else(|| match choice.aspect {
                    Aspect::Location => other("Choose a location, or type a new one."),
                    Aspect::Function => other("Choose a function, or type a new one."),
                })?;
                BoxFor::one(choice.aspect, chosen)
            }
            Input::Text(t) | Input::Keyword(t) => {
                // Without its sign it is of the kind that is asked for.
                let says = BoxFor::typed(&t).unwrap_or_else(|| BoxFor::one(choice.aspect, format!("{}{}", choice.aspect.sign(), t.trim())));
                choice.description.clear();
                says
            }
            _ => return Ok(Step::Continue),
        };
        let Some((shape, corners)) = self.drawn.take() else { return Ok(Step::Continue) };
        self.of = Of::Place(says);
        let step = self.make(s, shape.clone(), Some(&choice));
        if step == Step::Continue {
            self.of = Of::Place(BoxFor::default());
            self.drawn = Some((shape, corners));
        }
        Ok(step)
    }

    /// Make the box of `shape`, with its name as `asked`, and leave it selected, for Properties.
    fn make(&mut self, s: &mut Session, shape: boxes::Shape, asked: Option<&Choice>) -> Step {
        let (corners, points, item) = match shape {
            boxes::Shape::Corners(a, b) => (Some(Bounded(vec![Point(a), Point(b)])), None, None),
            boxes::Shape::Points(v) => (None, Some(Bounded(v.into_iter().map(Point).collect())), None),
            boxes::Shape::Item(id) => (None, None, Some(id)),
        };
        let made = match &self.of {
            Of::Place(BoxFor { location, function }) => {
                let (location, function) = (location.clone(), function.clone());
                let description = asked.map(|c| c.description.trim().to_string()).filter(|d| !d.is_empty());
                let label = asked.map(|c| c.label);
                let params = boxes::LocationboxParams { location, function, description, label, corners, points, item, ..Default::default() };
                commit_of::<boxes::Locationbox>(s, &params).map(|made| made.item)
            }
            Of::Device(device) => {
                commit_of::<Deviceoutline>(s, &DeviceoutlineParams { device: *device, corners, points, item, ..Default::default() })
                    .map(|made| made.item)
            }
        };
        match made {
            Ok(item) => {
                select_item(s, item);
                Step::Done
            }
            Err(e) => {
                self.refused(s, &e.to_string());
                Step::Continue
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
            s.echo("A box needs at least three points.");
            return Ok(Step::Continue);
        }
        self.finish(s, boxes::Shape::Points(self.points.clone()))
    }

    /// The device chosen by a click on its symbol or by its tag.
    fn choose(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let device = match i {
            Input::Cancel | Input::Enter => return Ok(Step::Cancel),
            Input::Point(p) => pick(s, p).and_then(|h| device_at(s, h)).ok_or_else(|| other("Nothing there. Click a symbol of the device.")),
            Input::Pick(hs) => hs.first().and_then(|h| device_at(s, *h)).ok_or_else(|| other("That is not a device's symbol.")),
            Input::Text(t) | Input::Keyword(t) => read(s, |p, _| Ok(outlines::device_named(p.ledger.document(), None, Some(&t))?)).map_err(other),
            Input::Deferred(_) => return Ok(Step::Continue),
        }?;
        self.of = Of::Device(Some(device));
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if self.of == Of::Device(None) {
            return self.choose(s, i);
        }
        if self.drawn.is_some() {
            return self.answer(s, i);
        }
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
                _ if self.points.is_empty() && matches!(self.of, Of::Place(_)) => {
                    let says = BoxFor::typed(&k).ok_or_else(|| other("Click a corner, or type a location (+CP1) or a function (=F1)."))?;
                    self.of = Of::Place(says);
                    Ok(Step::Continue)
                }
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

impl Interactive for Frame {
    fn name(&self) -> &'static str {
        match self.of {
            Of::Place(_) => "LOCATIONBOX",
            Of::Device(_) => "DEVICEOUTLINE",
        }
    }
    /// The ask alone: the prompt adds the default (`<Rectangle>`) and the keywords (`or [Polyline/…]`).
    fn prompt(&self, s: &Session) -> Prompt {
        if self.drawn.is_some() {
            let choice = read(s, |p, _| Ok(p.defaults.location_box.clone())).unwrap_or_default();
            let ask = match choice.aspect {
                Aspect::Location => "Choose the location of the box, or type a new one",
                Aspect::Function => "Choose the function of the box, or type a new one",
            };
            let prompt = Prompt::new(ask, Accept::TEXT);
            return Prompt { default: choice.designation, ..prompt };
        }
        if self.of == Of::Device(None) {
            return Prompt::new("Select a symbol of the device, or type its tag", Accept { text: true, ..Accept::POINT });
        }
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
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        // For a location with nothing chosen, whatever the last box was for.
        let _ = crate::commands::on_any_page(s, |p, _| {
            p.defaults.location_box.ask(Aspect::Location);
            Ok(())
        });
        Ok(Step::Continue)
    }
    fn takes_back(&self, _s: &Session) -> bool {
        self.drawn.is_some()
    }
    /// Back to the last corner, so that the box can be drawn otherwise.
    fn back(&mut self, _s: &mut Session) {
        self.drawn = None;
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let command = match self.of {
            Of::Place(_) => "locationbox",
            Of::Device(_) => "deviceoutline",
        };
        safely(s, command, |s| self.step(s, i))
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
        let Of::Place(says) = &self.of else { return Vec::new() };
        let mut says = says.clone();
        let mut name = None;
        if self.drawn.is_some() {
            let shown = read(s, |p, _| {
                let (doc, choice) = (p.ledger.document(), &p.defaults.location_box);
                let label = name_place::name_before(doc, choice.said(), &v, choice.label);
                let draw = DrawStyles::new(doc, p.display.sheet);
                Ok((choice.clone(), super::draw::label_entity(&draw, &label, Handle(0))))
            });
            if let Ok((choice, label)) = shown {
                says = choice.designation.map(|d| BoxFor::one(choice.aspect, d)).unwrap_or_default();
                name = Some(label);
            }
        }
        let r = pick_radius(s).unwrap_or(1.0) * 1.5;
        let another = |ours: &Option<String>, own: &Option<String>| ours.is_some() && own.is_some() && ours != own;
        self.anchors
            .iter()
            .filter(|(a, _)| ecad_electrical::locations::contains(&v, *a))
            .map(|(a, own)| {
                let other = another(&says.location, &own.location) || another(&says.function, &own.function);
                let aci = if other { WARNING_ACI } else { ATTACHED_ACI };
                preview_entity(s, kind_for_primitive(&Primitive::Circle { center: *a, radius: r }), aci)
            })
            .chain(name)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::BoxFor;

    #[test]
    fn a_typed_designation_says_a_location_a_function_or_both() {
        let says = |l: Option<&str>, f: Option<&str>| Some(BoxFor { location: l.map(str::to_string), function: f.map(str::to_string) });
        assert_eq!(BoxFor::typed(" +SITE+CP1 "), says(Some("+SITE+CP1"), None));
        assert_eq!(BoxFor::typed("=PUMP"), says(None, Some("=PUMP")));
        assert_eq!(BoxFor::typed("=PUMP+CP1"), says(Some("+CP1"), Some("=PUMP")));
        assert_eq!(BoxFor::typed("+CP1=PUMP"), says(Some("+CP1"), Some("=PUMP")));
        assert_eq!(BoxFor::typed("CP1"), None, "it does not say which it is");
    }
}
