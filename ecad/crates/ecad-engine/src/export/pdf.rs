//! The Print Book's sheets as a PDF, through `craft-pdf`.
//!
//! # Semantics
//! - One page per sheet, at its paper's size; the sheet's window is centred on it and fills it. A page holds only
//!   what lies on its own sheet.
//! - Lines are strokes, not pictures. Text is text in its embedded font (it can be selected and searched); a font
//!   whose licence forbids embedding, or that cannot be embedded, is drawn as outlines.
//! - Each drawing layer is a PDF layer a reader can switch off.
//! - `mono` prints everything in black, through the drawing's monochrome plot style.
//!
//! Excluded: which sheets a book has and how it is split into files ([`super::printbook`]).

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use craft_pdf::write::backend as kr;
use craft_pdf::write::{Metadata, WriteError, Writer, guard};
use ecad_canvas::doc::color::Rgb;
use ecad_canvas::doc::{Drawing, Space, plot_style_table};
use ecad_canvas::fonts::subset::{Embedding, embedding};
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_canvas::render::{DisplayList, Kind, Options as Draw, PlotText, build_plot, pen};
use kr::geom::{PathBuilder, Point, Transform};
use kr::optional_content::OcgId;
use kr::page::PageSettings;
use kr::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use kr::surface::Surface;
use kr::text::{Font, GlyphId, KrillaGlyph};

use super::printbook::{Sheet, paper_mm};
use crate::ProjectError;

/// Points per millimetre.
const PT: f64 = 72.0 / 25.4;
/// Longest chord error of a curve on paper, in millimetres.
const CHORD_MM: f64 = 0.05;
/// How far outside its sheet a shape may start and still be drawn, in points: a round line end stays whole.
const MARGIN_PT: f64 = 2.0;
/// The smallest dot drawn, in points.
const DOT_PT: f64 = 0.5;
/// Most fonts embedded in one file; text in further ones is drawn as outlines.
const MAX_FONTS: usize = 64;
/// The plot style that prints every colour black.
const MONOCHROME: &str = "monochrome.ctb";
const PAPER: Rgb = Rgb(255, 255, 255);

/// How the sheets are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Everything black.
    pub mono: bool,
    /// Line widths as drawn; else every line as thin as the printer draws.
    pub lineweights: bool,
    /// Compress the pages (off only to read them in a test).
    pub compress: bool,
}

/// Why a file was not made.
enum Failure {
    Write(WriteError),
    Sheet(ProjectError),
}

impl From<WriteError> for Failure {
    fn from(e: WriteError) -> Self {
        Failure::Write(e)
    }
}

impl From<Failure> for ProjectError {
    fn from(f: Failure) -> Self {
        match f {
            Failure::Write(e) => ProjectError::refused(format!("The PDF could not be made: {e}.")),
            Failure::Sheet(e) => e,
        }
    }
}

fn refused(words: &'static str) -> Failure {
    Failure::Sheet(ProjectError::refused(words))
}

/// `sheets` of the scratch drawing `d` as one PDF.
///
/// # Errors
/// A sheet without a size, a drawing too large for one file, or the PDF writer's error.
pub fn write(d: &Drawing, sheets: &[Sheet], look: Look) -> Result<Vec<u8>, ProjectError> {
    match file(d, sheets, look, true) {
        // A font the writer cannot embed after all, or one that makes it fail: the text as outlines instead.
        Err(Failure::Write(e)) if font_failure(&e) => file(d, sheets, look, false),
        r => r,
    }
    .map_err(ProjectError::from)
}

fn font_failure(e: &WriteError) -> bool {
    match e {
        WriteError::Serialization(e) => matches!(**e, kr::error::KrillaError::Font(..)),
        WriteError::BackendPanic(_) => true,
        _ => false,
    }
}

fn file(d: &Drawing, sheets: &[Sheet], look: Look, text: bool) -> Result<Vec<u8>, Failure> {
    guard(|| {
        let meta = Metadata { creator: "ECADCraft".into(), producer: "ECADCraft".into(), ..Metadata::default() };
        let settings = kr::SerializeSettings {
            compress_content_streams: look.compress,
            xmp_metadata: false,
            enable_tagging: false,
            ..kr::SerializeSettings::default()
        };
        let mut w = Writer::new(settings, meta);
        let mut shared = Shared { fonts: Fonts { on: text, by_data: HashMap::new() }, layers: BTreeMap::new() };
        // Sheets of one scale and height are drawn from the same marks.
        let mut drawn: Option<(View, DisplayList)> = None;
        for s in sheets {
            let view = View::of(s)?;
            let list = match drawn.take() {
                Some((v, list)) if v.same_marks(&view) => list,
                _ => marks(d, &view, look)?,
            };
            page(&mut w, d, &view, &list, &mut shared)?;
            drawn = Some((view, list));
        }
        if sheets.len() == 1 && !shared.layers.is_empty() {
            w.document_mut().set_optional_content_page_mode(true);
        }
        Ok(w.finish()?)
    })
}

/// Where a sheet of the drawing lies on its paper.
#[derive(Clone, Copy)]
struct View {
    /// The paper, in points.
    paper: Vec2,
    /// The centre of the sheet's window, in the drawing.
    centre: Vec2,
    /// The window's height, in the drawing.
    height: f64,
    /// Millimetres on paper per drawing unit.
    scale: f64,
}

impl View {
    fn of(s: &Sheet) -> Result<View, Failure> {
        let (long, short) = paper_mm(s.paper);
        let (w, h) = if s.landscape { (long, short) } else { (short, long) };
        let (width, height) = (s.hi.x - s.lo.x, s.hi.y - s.lo.y);
        let scale = (w / width).min(h / height);
        if !(width > 0.0 && height > 0.0 && scale.is_finite() && scale > 0.0) {
            return Err(refused("A sheet has no size, so it cannot be printed."));
        }
        let centre = Vec2::new((s.lo.x + s.hi.x) / 2.0, (s.lo.y + s.hi.y) / 2.0);
        Ok(View { paper: Vec2::new(w * PT, h * PT), centre, height, scale })
    }

    fn same_marks(&self, o: &View) -> bool {
        self.height == o.height && self.scale == o.scale
    }

    /// `v` of the drawing on paper, in points from the lower left corner.
    fn at(&self, v: Vec2) -> Vec2 {
        (v - self.centre) * (self.scale * PT) + self.paper * 0.5
    }

    /// A direction and length of the drawing on paper, in points.
    fn along(&self, v: Vec2) -> (f32, f32) {
        let v = v * (self.scale * PT);
        (v.x as f32, v.y as f32)
    }
}

/// Everything the drawing prints, as lines and filled areas.
fn marks(d: &Drawing, view: &View, look: Look) -> Result<DisplayList, Failure> {
    let options = Draw {
        tolerance: CHORD_MM / view.scale,
        lineweights: look.lineweights,
        view_height: view.height,
        plot_style_table: if look.mono { plot_style_table(d, MONOCHROME).map(Arc::new) } else { None },
        ..Draw::default()
    };
    let mut list = build_plot(d, &Space::Model, &options);
    pen::apply(&mut list, view.scale);
    // A long dashed line drawn solid also counts as cut short, but leaves nothing out.
    if list.truncated && list.undashed == 0 {
        return Err(refused("The pages hold more than one PDF can. Print fewer pages at a time."));
    }
    Ok(list)
}

/// What the pages of a file share.
struct Shared {
    fonts: Fonts,
    /// The PDF layer of each drawing layer used, by its place in the layer table.
    layers: BTreeMap<u32, OcgId>,
}

struct Fonts {
    /// Text as text; off, every glyph is drawn as its outline.
    on: bool,
    /// Each font by its data's place in memory (the data is kept, so the place is not used again) and its index;
    /// `None` for one drawn as outlines.
    by_data: HashMap<(usize, u32), (Arc<Vec<u8>>, Option<Font>)>,
}

impl Fonts {
    /// The font `t` is written in; `None`: draw its outline.
    fn of(&mut self, t: &PlotText) -> Option<Font> {
        let face = &t.glyph.face;
        let key = (Arc::as_ptr(&face.bytes) as usize, face.index);
        if !self.on {
            return None;
        }
        if let Some((_, font)) = self.by_data.get(&key) {
            return font.clone();
        }
        let room = self.by_data.values().filter(|(_, f)| f.is_some()).count() < MAX_FONTS;
        let font = (room && embedding(face) == Embedding::Allowed).then(|| craft_pdf::write::font(&face.bytes, face.index, None).ok()).flatten();
        self.by_data.insert(key, (face.bytes.clone(), font.clone()));
        font
    }
}

/// How a mark is painted: its colour and, for a line, its width in points.
#[derive(Clone, Copy, PartialEq)]
struct Ink {
    rgb: Rgb,
    width: f32,
}

fn page(w: &mut Writer, d: &Drawing, view: &View, list: &DisplayList, shared: &mut Shared) -> Result<(), Failure> {
    let doc = w.document_mut();
    // A PDF's layers are added before the page that uses them.
    for l in &list.prim_layers {
        if let Some(layer) = d.layers.get(*l as usize)
            && !shared.layers.contains_key(l)
        {
            shared.layers.insert(*l, doc.add_optional_content_group(layer.name.clone(), layer.on));
        }
    }
    let (width, height) = (view.paper.x as f32, view.paper.y as f32);
    let settings = PageSettings::from_wh(width, height).ok_or_else(|| refused("A sheet has no size, so it cannot be printed."))?;
    let mut page = doc.start_page_with(settings);
    let mut surface = page.surface();
    // Up is up, as in the drawing.
    surface.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, height));
    let mut pen = Pen { s: &mut surface, lines: None, layer: None };
    let drawn = draw(&mut pen, view, list, shared);
    surface.pop();
    surface.finish();
    page.finish();
    drawn
}

fn draw(pen: &mut Pen<'_, '_>, view: &View, list: &DisplayList, shared: &mut Shared) -> Result<(), Failure> {
    let texts: HashMap<u32, &PlotText> = list.texts.iter().filter(|t| t.glyph.gid != 0).map(|t| (t.prim, t)).collect();
    let sheet = Bounds2::new(Vec2::ZERO, view.paper);
    for (i, prim) in (0u32..).zip(&list.prims) {
        if matches!(prim.kind, Kind::Infinite { .. } | Kind::Image { .. }) {
            return Err(refused("The page holds an endless line or a picture, which cannot be printed."));
        }
        let pts: Vec<Vec2> = list.points(prim).iter().map(|p| view.at(*p)).collect();
        let width = f64::from(prim.lw) * PT;
        if pts.is_empty()
            || pts.iter().any(|p| !p.is_finite())
            || !Bounds2::from_points(pts.iter().copied()).intersects(&sheet.expand(width + MARGIN_PT))
        {
            continue;
        }
        pen.layer(list.prim_layers.get(i as usize).and_then(|l| shared.layers.get(l)).copied())?;
        let ink = Ink { rgb: if prim.kind == Kind::Mask { PAPER } else { prim.display_rgb(PAPER) }, width: width as f32 };
        match prim.kind {
            Kind::Polyline => pen.line(&pts, ink),
            Kind::Point => {
                let r = width.max(DOT_PT) / 2.0;
                let Some(c) = pts.first() else { continue };
                pen.fill(&[&[(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| *c + Vec2::new(x, y))], ink);
            }
            _ => match texts.get(&i).and_then(|t| Some((*t, shared.fonts.of(t)?))) {
                Some((t, font)) => pen.glyph(t, font, view, ink),
                None => pen.fill(&pts.as_chunks::<3>().0.iter().map(|t| t.as_slice()).collect::<Vec<_>>(), ink),
            },
        }
    }
    pen.layer(None)
}

/// Draws on one page. Lines of one ink that follow each other are one path.
struct Pen<'a, 'b> {
    s: &'a mut Surface<'b>,
    lines: Option<(Ink, PathBuilder)>,
    layer: Option<OcgId>,
}

fn fill_of(rgb: Rgb) -> Fill {
    Fill { paint: kr::color::rgb::Color::new(rgb.0, rgb.1, rgb.2).into(), rule: FillRule::NonZero, ..Fill::default() }
}

fn trace(pb: &mut PathBuilder, pts: &[Vec2]) {
    for (i, p) in pts.iter().enumerate() {
        let (x, y) = (p.x as f32, p.y as f32);
        if i == 0 { pb.move_to(x, y) } else { pb.line_to(x, y) }
    }
}

impl Pen<'_, '_> {
    /// The marks that follow are on `layer`.
    fn layer(&mut self, layer: Option<OcgId>) -> Result<(), Failure> {
        if layer == self.layer {
            return Ok(());
        }
        self.flush();
        let failed = |e: kr::error::KrillaError| Failure::Write(WriteError::Serialization(Box::new(e)));
        if self.layer.is_some() {
            self.s.end_optional_content().map_err(failed)?;
        }
        if let Some(id) = layer {
            self.s.start_optional_content(id).map_err(failed)?;
        }
        self.layer = layer;
        Ok(())
    }

    fn flush(&mut self) {
        let Some((ink, path)) = self.lines.take().and_then(|(ink, pb)| Some((ink, pb.finish()?))) else { return };
        self.s.set_fill(None);
        self.s.set_stroke(Some(Stroke {
            paint: fill_of(ink.rgb).paint,
            width: ink.width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        }));
        self.s.draw_path(&path);
    }

    fn line(&mut self, pts: &[Vec2], ink: Ink) {
        // A line without length is the dot its round ends make.
        if let Some(c) = pts.first()
            && pts.iter().all(|p| p == c)
        {
            let r = if ink.width > 0.0 { f64::from(ink.width) } else { DOT_PT / 2.0 } / 2.0;
            let ring: Vec<Vec2> = (0..24)
                .map(|i| {
                    let (sin, cos) = (std::f64::consts::TAU * f64::from(i) / 24.0).sin_cos();
                    *c + Vec2::new(cos * r, sin * r)
                })
                .collect();
            self.fill(&[&ring], ink);
            return;
        }
        if self.lines.as_ref().is_some_and(|(open, _)| *open != ink) {
            self.flush();
        }
        let (_, pb) = self.lines.get_or_insert_with(|| (ink, PathBuilder::new()));
        trace(pb, pts);
    }

    /// Fill `rings` as one shape.
    fn fill(&mut self, rings: &[&[Vec2]], ink: Ink) {
        self.flush();
        let mut pb = PathBuilder::new();
        for r in rings {
            trace(&mut pb, r);
            pb.close();
        }
        if let Some(path) = pb.finish() {
            self.s.set_stroke(None);
            self.s.set_fill(Some(fill_of(ink.rgb)));
            self.s.draw_path(&path);
        }
    }

    /// Write one glyph as text: at size 1, placed by its own axes (one em along each).
    fn glyph(&mut self, t: &PlotText, font: Font, view: &View, ink: Ink) {
        self.flush();
        let g = &t.glyph;
        let ((a, b), (c, d), at) = (view.along(g.x), view.along(g.y), view.at(g.origin));
        // Squashed flat: nothing to see.
        if a * d - b * c == 0.0 {
            return;
        }
        let text = g.ch.to_string();
        let glyphs = [KrillaGlyph::new(GlyphId::new(u32::from(g.gid)), 0.0, 0.0, 0.0, 0.0, 0..text.len(), None)];
        self.s.push_transform(&Transform::from_row(a, b, -c, -d, at.x as f32, at.y as f32));
        self.s.set_stroke(None);
        self.s.set_fill(Some(fill_of(ink.rgb)));
        self.s.draw_glyphs(Point::from_xy(0.0, 0.0), &glyphs, font, &text, 1.0, false);
        self.s.pop();
    }
}
