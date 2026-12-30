//! Drawing panel items by clicks: a rail or a trunking run (first end, then the second end or a typed length;
//! the run follows the axis nearer the cursor), a cut-out (its size, then its centre) and a dimension (two
//! anchors, then where its line goes). Each form repeats until Enter or Esc.

use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::panel::geometry::Rect;
use ecad_electrical::panel::pick::{anchor_near, run_towards};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Anchor, Axis, CutOutShape, Face, FacePt, PanelItemKind, RailProfile, Size2, TrunkingType};
use ecad_model::{PanelItemId, Word};
use serde_json::{Value, json};

use super::{PanelPage, face_keyword, mm};
use crate::pointer::pick::{can_start, pixel, read};
use crate::pointer::preview::{ATTACHED_ACI, RING_PX, preview_entity, ring_kind};
use crate::properties::forms::{R, Safe, commit, other, safely};

/// `rail`: the click-based form.
pub(crate) fn rail(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    let typed = page.first_face();
    Ok(Box::new(Safe(RunForm { page, run: Run::Rail(RailProfile::default()), typed, first: None, plate: None, asking: None })))
}

/// `trunking`: the click-based form; the size is the last run's on this panel, else the standard list's first.
pub(crate) fn trunking(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    let (size, trunking_type) = read(s, |p, _| {
        let doc = p.ledger.document();
        let mut last = doc.panel_items().iter().filter(|(_, it)| it.enclosure == page.id).filter_map(|(_, it)| match &it.kind {
            PanelItemKind::Trunking { width, depth, trunking_type, .. } => Some(((width.0, depth.0), trunking_type.clone())),
            _ => None,
        });
        let first = ecad_electrical::defaults::panel::sizes(doc).first().copied().unwrap_or((60.0, 80.0));
        Ok(last.next_back().unwrap_or((first, TrunkingType::default())))
    })
    .map_err(other)?;
    let typed = page.first_face();
    Ok(Box::new(Safe(RunForm { page, run: Run::Trunking { size, trunking_type }, typed, first: None, plate: None, asking: None })))
}

/// What a run form draws.
enum Run {
    Rail(RailProfile),
    Trunking { size: (f64, f64), trunking_type: TrunkingType },
}

impl Run {
    fn across(&self) -> f64 {
        match self {
            Run::Rail(p) => p.width().0,
            Run::Trunking { size, .. } => size.0,
        }
    }

    fn words(&self) -> String {
        match self {
            Run::Rail(p) => format!("Rail {}", ecad_electrical::panel::profile_text(*p)),
            Run::Trunking { size, trunking_type } => {
                format!("Trunking {} \u{d7} {} {}", mm(size.0).trim_end_matches(" mm"), mm(size.1), trunking_type.name())
            }
        }
    }
}

/// A value a run form asks for after a keyword.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Asking {
    Profile,
    Size,
    Type,
    /// The name of a trunking type of one's own.
    TypeName,
}

struct RunForm {
    page: PanelPage,
    run: Run,
    /// The face typed points are on.
    typed: Face,
    first: Option<(Face, FacePt)>,
    /// The fitted plate its first end was put on.
    plate: Option<PanelItemId>,
    asking: Option<Asking>,
}

impl RunForm {
    fn commit_run(&mut self, s: &mut Session, face: Face, from: FacePt, length: f64, axis: Axis) -> R<Step> {
        let mut params = json!({
            "location": self.page.code,
            "face": face.word(),
            "from": [from.x.0, from.y.0],
            "length": length,
            "axis": axis.word(),
        });
        if let Some(plate) = self.plate {
            params["plate"] = json!(plate.hex());
        }
        let id = match &self.run {
            Run::Rail(profile) => {
                params["profile"] = json!(profile.word());
                "rail"
            }
            Run::Trunking { size, trunking_type } => {
                params["size"] = json!(format!("{}x{}", size.0, size.1));
                params["type"] = json!(trunking_type.to_string());
                "trunking"
            }
        };
        if let Err(e) = commit(s, id, &params) {
            s.echo(e.to_string());
        }
        self.first = None;
        Ok(Step::Continue)
    }

    fn keyword(&mut self, k: &str) -> R<Step> {
        if let Some(face) = face_keyword(k) {
            self.typed = self.page.has(face)?;
            return Ok(Step::Continue);
        }
        let k = k.trim().to_ascii_lowercase();
        match (&self.run, k.as_str()) {
            (Run::Rail(_), "profile" | "pr") => self.asking = Some(Asking::Profile),
            (Run::Trunking { .. }, "size" | "s") => self.asking = Some(Asking::Size),
            (Run::Trunking { .. }, "type" | "t") => self.asking = Some(Asking::Type),
            _ => return Err(other(format!("\"{k}\" is not an option here."))),
        }
        Ok(Step::Continue)
    }

    fn answer(&mut self, asking: Asking, text: &str) -> R<Step> {
        let t = text.trim();
        if t.is_empty() {
            self.asking = None;
            return Ok(Step::Continue);
        }
        match (asking, &mut self.run) {
            (Asking::Profile, Run::Rail(p)) => {
                *p = <RailProfile as Word>::parse(&t.to_ascii_lowercase().replace(' ', "").replace('\u{d7}', "x"))
                    .ok_or_else(|| other("Profile is ts35x7.5, ts35x15 or ts15."))?;
            }
            (Asking::Size, Run::Trunking { size, .. }) => {
                let v = Size2::read(t).ok_or_else(|| other("Size is width x depth in mm, e.g. 60x80."))?;
                *size = (v.width.0, v.height.0);
            }
            (Asking::Type, Run::Trunking { .. }) if ["custom", "cu"].contains(&t.to_ascii_lowercase().as_str()) => {
                self.asking = Some(Asking::TypeName);
                return Ok(Step::Continue);
            }
            (Asking::Type, Run::Trunking { trunking_type, .. }) => {
                let own = || other("Type is slotted, closed, tray, or custom and a name.");
                let typed = match t.to_ascii_lowercase().as_str() {
                    "s" => Some(TrunkingType::Slotted),
                    "c" => Some(TrunkingType::Closed),
                    "t" => Some(TrunkingType::Tray),
                    _ => TrunkingType::parse(t),
                };
                *trunking_type = typed.ok_or_else(own)?;
            }
            (Asking::TypeName, Run::Trunking { trunking_type, .. }) => {
                let own = TrunkingType::parse(&format!("{}{t}", TrunkingType::CUSTOM));
                *trunking_type = own.ok_or_else(|| other("A type's name is one line of at most 64 characters."))?;
            }
            _ => {}
        }
        self.asking = None;
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Some(asking) = self.asking {
            return match i {
                Input::Cancel => Ok(Step::Cancel),
                Input::Enter => self.answer(asking, ""),
                Input::Keyword(t) | Input::Text(t) => self.answer(asking, &t),
                _ => Ok(Step::Continue),
            };
        }
        match (i, self.first) {
            (Input::Cancel, _) => Ok(Step::Cancel),
            (Input::Enter, None) => Ok(Step::Done),
            (Input::Enter, Some(_)) => {
                self.first = None;
                Ok(Step::Continue)
            }
            (Input::Keyword(k), _) => self.keyword(&k),
            (Input::Text(t), Some((face, a))) => {
                let length = t
                    .trim()
                    .trim_end_matches("mm")
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .ok_or_else(|| other("Type a length in mm, e.g. 500."))?;
                // The direction is the cursor's, along the axis nearer it.
                let towards = self.page.cursor_on(s.cursor, face).unwrap_or(FacePt::new(a.x.0 + 1.0, a.y.0));
                let (axis, d) = run_towards(a, towards);
                let unit = if d < 0.0 { -length } else { length };
                let b = match axis {
                    Axis::Horizontal => FacePt::new(a.x.0 + unit, a.y.0),
                    Axis::Vertical => FacePt::new(a.x.0, a.y.0 + unit),
                };
                let (from, length, axis) = ecad_electrical::panel::pick::run_span(a, b);
                self.commit_run(s, face, from, length, axis)
            }
            (Input::Text(t), None) => self.keyword(&t),
            (Input::Point(p), None) => {
                let (face, at) = self.page.point(s, p, self.typed).ok_or_else(|| other(super::OFF_FACES))?;
                self.plate = self.page.plate_under(s, face, at);
                self.first = Some((face, at));
                Ok(Step::Continue)
            }
            (Input::Point(p), Some((face, a))) => {
                let b = self.page.on(s, p, face).ok_or_else(|| other(super::OFF_FACES))?;
                let (from, length, axis) = ecad_electrical::panel::pick::run_span(a, b);
                if length < 1.0 {
                    s.echo("A run needs two different ends.");
                    return Ok(Step::Continue);
                }
                self.commit_run(s, face, from, length, axis)
            }
            _ => Ok(Step::Continue),
        }
    }

    fn band(&self, cursor: Vec2) -> Option<(Face, Rect)> {
        let h = self.run.across() / 2.0;
        match self.first {
            None => {
                let (face, c) = self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(cursor))?;
                Some((face, Rect { x0: c.x.0 - h, y0: c.y.0 - h, x1: c.x.0 + h, y1: c.y.0 + h }))
            }
            Some((face, a)) => {
                let b = self.page.cursor_on(cursor, face)?;
                let (from, length, axis) = ecad_electrical::panel::pick::run_span(a, b);
                let r = match axis {
                    Axis::Horizontal => Rect { x0: from.x.0, y0: from.y.0 - h, x1: from.x.0 + length, y1: from.y.0 + h },
                    Axis::Vertical => Rect { x0: from.x.0 - h, y0: from.y.0, x1: from.x.0 + h, y1: from.y.0 + length },
                };
                Some((face, r))
            }
        }
    }
}

impl Interactive for RunForm {
    fn name(&self) -> &'static str {
        match self.run {
            Run::Rail(_) => "RAIL",
            Run::Trunking { .. } => "TRUNKING",
        }
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match (self.asking, self.first, &self.run) {
            (Some(Asking::Profile), ..) => Prompt::new("Profile", Accept::TEXT).offer(["TS35x7.5", "TS35x15", "TS15"].map(String::from).to_vec()),
            (Some(Asking::Size), ..) => Prompt::new("Size, width x depth in mm (60x80)", Accept::TEXT),
            (Some(Asking::Type), ..) => Prompt::new("Type [Slotted/Closed/Tray/CUstom]", Accept::TEXT)
                .kw(&["Slotted", "Closed", "Tray", "CUstom"])
                .named(&[("CUstom", "Custom")]),
            (Some(Asking::TypeName), ..) => Prompt::new("Name of the trunking type", Accept::TEXT),
            (None, None, Run::Rail(_)) => {
                let on = self.page.on_words_here(s);
                let words = format!("{}{on}: first end (on any view) or [PRofile/Door/Plate] <{}>", self.run.words(), self.typed.name());
                Prompt::new(words, Accept::POINT).kw(&["PRofile", "Door", "Plate"]).named(&[("PRofile", "Profile")])
            }
            (None, None, Run::Trunking { .. }) => {
                let on = self.page.on_words_here(s);
                let words = format!("{}{on}: first end (on any view) or [Size/Type/Door/Plate] <{}>", self.run.words(), self.typed.name());
                Prompt::new(words, Accept::POINT).kw(&["Size", "Type", "Door", "Plate"])
            }
            (None, Some(_), _) => Prompt::new("Second end, or type a length", Accept::POINT_OR_NUMBER),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, self.name(), |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        self.band(cursor).and_then(|(face, r)| self.page.outline(face, &r)).into_iter().collect()
    }
    fn live_value(&self, _s: &Session, cursor: Vec2) -> Option<String> {
        let (face, a) = self.first?;
        let b = self.page.cursor_on(cursor, face)?;
        Some(mm(run_towards(a, b).1))
    }
}

/// `cutout`: the click-based form.
pub(crate) fn cutout(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    let shape = CutOutShape::Rect { width: Mm(120.0), height: Mm(120.0) };
    let typed = page.first_face();
    Ok(Box::new(Safe(CutOutForm { page, shape, typed, wall: false, asking: false })))
}

struct CutOutForm {
    page: PanelPage,
    shape: CutOutShape,
    typed: Face,
    /// It cuts the wall itself, also behind a fitted plate.
    wall: bool,
    /// The size prompt is showing.
    asking: bool,
}

impl CutOutForm {
    fn round(&self) -> bool {
        matches!(self.shape, CutOutShape::Round { .. })
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if self.asking {
            return match i {
                Input::Cancel => Ok(Step::Cancel),
                Input::Enter => {
                    self.asking = false;
                    Ok(Step::Continue)
                }
                Input::Text(t) | Input::Keyword(t) => {
                    let shape = CutOutShape::read(t.trim()).filter(|sh| matches!(sh, CutOutShape::Round { .. }) == self.round());
                    self.shape = shape.ok_or_else(|| {
                        other(if self.round() { "Type the diameter in mm, e.g. 22.5." } else { "Type width x height in mm, e.g. 120x120." })
                    })?;
                    self.asking = false;
                    Ok(Step::Continue)
                }
                _ => Ok(Step::Continue),
            };
        }
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Enter => Ok(Step::Done),
            Input::Keyword(k) | Input::Text(k) => {
                if let Some(face) = face_keyword(&k) {
                    self.typed = self.page.has(face)?;
                    return Ok(Step::Continue);
                }
                match k.trim().to_ascii_lowercase().as_str() {
                    "rectangle" | "r" => {
                        self.shape = CutOutShape::Rect { width: Mm(120.0), height: Mm(120.0) };
                        self.asking = true;
                    }
                    "round" | "ro" => {
                        self.shape = CutOutShape::Round { diameter: Mm(22.5) };
                        self.asking = true;
                    }
                    "size" | "s" => self.asking = true,
                    "wall" | "w" => self.wall = !self.wall,
                    other_word => return Err(other(format!("\"{other_word}\" is not an option here."))),
                }
                Ok(Step::Continue)
            }
            Input::Point(p) => {
                let (face, at) = self.page.point(s, p, self.typed).ok_or_else(|| other(super::OFF_FACES))?;
                let mut params = json!({
                    "location": self.page.code,
                    "face": face.word(),
                    "at": [at.x.0, at.y.0],
                    "size": ecad_electrical::panel::cut_out_text(&self.shape),
                });
                if let Some(plate) = self.page.plate_under(s, face, at).filter(|_| !self.wall) {
                    params["plate"] = json!(plate.hex());
                }
                if let Err(e) = commit(s, "cutout", &params) {
                    s.echo(e.to_string());
                }
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for CutOutForm {
    fn name(&self) -> &'static str {
        "CUTOUT"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let size = ecad_electrical::panel::cut_out_text(&self.shape);
        if self.asking {
            let what = if self.round() { "Diameter in mm" } else { "Size, width x height in mm" };
            return Prompt::new(format!("{what} <{size}>"), Accept::TEXT).default(size);
        }
        let shape = if self.round() { format!("{size} round") } else { size };
        // Over a fitted plate it says which of the two it cuts, and how to cut the other.
        let (on, wall) = match self.page.on_words_here(s) {
            on if on.is_empty() => (if self.wall { " in the wall".to_string() } else { on }, ""),
            _ if self.wall => (" in the wall, not the fitted plate".to_string(), "/Wall"),
            on => (on, "/Wall"),
        };
        let words = format!("Cut-out {shape}{on}: centre or [Rectangle/Round/Size{wall}/Door/Plate] <{}>", self.typed.name());
        Prompt::new(words, Accept::POINT).kw(&["Rectangle", "ROund", "Size", "Wall", "Door", "Plate"]).named(&[("ROund", "Round")])
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "cutout", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some((face, c)) = self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(cursor)) else { return Vec::new() };
        let kind = match self.shape {
            CutOutShape::Round { diameter } => self.page.circle(face, c, diameter.0),
            CutOutShape::Rect { .. } => self.page.outline(face, &Rect::centred(c, self.shape.extent())),
        };
        kind.into_iter().collect()
    }
}

/// `dimension`: the click-based form.
pub(crate) fn dimension(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let page = PanelPage::open(s, super::NOT_PANEL_PAGE)?;
    Ok(Box::new(Safe(DimensionForm { page, axis: Axis::Horizontal, a: None, b: None })))
}

struct DimensionForm {
    page: PanelPage,
    axis: Axis,
    a: Option<(Face, Anchor, FacePt)>,
    b: Option<(Anchor, FacePt)>,
}

impl DimensionForm {
    /// The anchor captured within the aperture at `cursor`: on the face under it, or on the first anchor's face.
    fn capture(&self, s: &Session, cursor: Vec2) -> Option<(Face, Anchor, FacePt)> {
        let tol = self.page.tolerance(s);
        let face = match self.a {
            Some((face, ..)) => face,
            None => self.page.layout.from_page(&self.page.enclosure, crate::pointer::pick::pt(cursor))?.0,
        };
        let at = self.page.cursor_on(cursor, face)?;
        read(s, |p, _| Ok(anchor_near(p.ledger.document(), self.page.id, face, at, tol))).ok().flatten().map(|(a, pt)| (face, a, pt))
    }

    /// The dimension line's offset from the first anchor to `at`, across the axis.
    fn offset(&self, face: Face, at: FacePt) -> Option<f64> {
        let (f, _, a) = self.a?;
        (f == face).then_some(match self.axis {
            Axis::Horizontal => at.y.0 - a.y.0,
            Axis::Vertical => at.x.0 - a.x.0,
        })
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Cancel => Ok(Step::Cancel),
            Input::Enter => Ok(Step::Done),
            Input::Keyword(k) | Input::Text(k) => {
                match k.trim().to_ascii_lowercase().as_str() {
                    "horizontal" | "h" => self.axis = Axis::Horizontal,
                    "vertical" | "v" => self.axis = Axis::Vertical,
                    other_word => return Err(other(format!("\"{other_word}\" is not an option here."))),
                }
                Ok(Step::Continue)
            }
            Input::Point(p) => match (self.a, self.b) {
                (None, _) => {
                    let hit = self.capture(s, p).ok_or_else(|| other("Nothing to measure from there: click a corner, an end or a centre."))?;
                    self.a = Some(hit);
                    Ok(Step::Continue)
                }
                (Some(_), None) => {
                    let (_, anchor, at) = self.capture(s, p).ok_or_else(|| other("Nothing to measure to there on this face."))?;
                    self.b = Some((anchor, at));
                    Ok(Step::Continue)
                }
                (Some((face, a, _)), Some((b, _))) => {
                    let at = self.page.on(s, p, face).ok_or_else(|| other(super::OFF_FACES))?;
                    let offset = self.offset(face, at).unwrap_or(0.0);
                    let params: Value = json!({
                        "location": self.page.code,
                        "face": face.word(),
                        "a": serde_json::to_value(a).map_err(other)?,
                        "b": serde_json::to_value(b).map_err(other)?,
                        "axis": self.axis.word(),
                        "offset": offset,
                    });
                    if let Err(e) = commit(s, "dimension", &params) {
                        s.echo(e.to_string());
                    }
                    self.a = None;
                    self.b = None;
                    Ok(Step::Continue)
                }
            },
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for DimensionForm {
    fn name(&self) -> &'static str {
        "DIMENSION"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let axis = match self.axis {
            Axis::Horizontal => "Horizontal",
            Axis::Vertical => "Vertical",
        };
        match (self.a, self.b) {
            (None, _) => {
                Prompt::new(format!("{axis} dimension: first point or [Horizontal/Vertical]"), Accept::POINT).kw(&["Horizontal", "Vertical"])
            }
            (Some(_), None) => Prompt::new("Second point", Accept::POINT),
            (Some(_), Some(_)) => Prompt::new("Dimension line position", Accept::POINT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "dimension", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let (Some((face, _, a)), Some((_, b))) = (self.a, self.b) else { return Vec::new() };
        let Some(at) = self.page.cursor_on(cursor, face) else { return Vec::new() };
        let off = self.offset(face, at).unwrap_or(0.0);
        let (p, q) = match self.axis {
            Axis::Horizontal => (FacePt::new(a.x.0, a.y.0 + off), FacePt::new(b.x.0, a.y.0 + off)),
            Axis::Vertical => (FacePt::new(a.x.0 + off, a.y.0), FacePt::new(a.x.0 + off, b.y.0)),
        };
        let line = |x: FacePt, y: FacePt| Some(crate::pointer::preview::line_kind(self.page.page_pt(face, x)?, self.page.page_pt(face, y)?));
        [line(a, p), line(p, q), line(b, q)].into_iter().flatten().collect()
    }
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        // The anchor a click would capture, ringed before the click.
        if self.b.is_some() {
            return Vec::new();
        }
        let (Some(px), Some((face, _, at))) = (pixel(s), self.capture(s, cursor)) else { return Vec::new() };
        self.page.page_pt(face, at).map(|c| preview_entity(s, ring_kind(c, RING_PX, px), ATTACHED_ACI)).into_iter().collect()
    }
}
