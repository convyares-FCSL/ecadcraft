//! The Print Book's sheets as a PDF, through `craft-pdf`.
//!
//! # Semantics
//! - One page per sheet, at its paper's size; the sheet's window is centred on it, at the sheet's scale. A page holds only
//!   what lies on its own sheet.
//! - Lines are strokes, not pictures. Text is text in its embedded font (it can be selected and searched), a line of it
//!   written in one piece; a font whose licence forbids embedding, or that cannot be embedded, is drawn as outlines.
//! - An image is in the file once, however many sheets show it: a JPEG as its own bytes, a PNG with what is seen
//!   through. It keeps its colours in black too, unless the pictures are to be grey, and lies under everything else.
//! - Each drawing layer is a PDF layer a reader can switch off.
//! - `mono` prints everything else in black.
//! - Bookmarks follow the page tree: folders, then pages by number and title, a report's further sheets under its first.
//!   A reader's page numbers are the project's.
//! - A reference is a link to its page, and to the place on it where that is known ([`super::links`]); one to a page that
//!   is not in this file is plain text. A web address opens in the browser.
//!
//! Excluded: which sheets a book has and how it is split into files ([`super::printbook`]).

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use craft_pdf::write::backend as kr;
use craft_pdf::write::{Metadata, WriteError, Writer, guard};
use ecad_canvas::doc::color::Rgb;
use ecad_canvas::doc::{BlockBoundsCache, Drawing, Entity, Picture, extent_bounds_cached};
use ecad_canvas::fonts::{Face, SubsetEmbedding};
use ecad_canvas::geom::{Bounds2, Vec2};
use ecad_canvas::render::{DisplayList, Kind, Options as Draw, PlotText, build_entities};
use ecad_canvas::text::PlacedGlyph;
use kr::annotation::{Annotation, LinkAnnotation, Target};
use kr::destination::XyzDestination;
use kr::geom::{PathBuilder, Point, Rect, Size, Transform};
use kr::image::Image;
use kr::optional_content::OcgId;
use kr::outline::{Outline, OutlineNode};
use kr::page::{PageLabel, PageSettings};
use kr::paint::{Fill, FillRule, LineCap, LineJoin, Stroke};
use kr::surface::Surface;
use kr::text::{Font, GlyphId, KrillaGlyph};

use ecad_electrical::pages::generated::Goes;
use ecad_model::PageId;

use super::links::Link;
use super::printbook::Sheet;
use crate::ProjectError;
use ecad_model::document::sheet::paper_mm;

/// The furthest a character may stand past the end of the one before it, or back over it, in ems, and still be written in one
/// piece with it: a space between two words, or letters drawn closer.
const GAP_EM: f64 = 1.0;
/// Points per millimetre.
const PT: f64 = 72.0 / 25.4;
/// Longest chord error of a curve on paper, in millimetres: a button's edge shows no corners, close up either.
const CHORD_MM: f64 = 0.005;
/// How far outside its sheet a shape may start and still be drawn, in points: a round line end stays whole.
const MARGIN_PT: f64 = 2.0;
/// The smallest dot drawn, in points.
const DOT_PT: f64 = 0.5;
/// How much of a page shows left of and above the place a link goes to, in points.
const BEFORE_PT: f64 = 60.0 * PT;
/// Most fonts embedded in one file; text in further ones is drawn as outlines.
const MAX_FONTS: usize = 64;
const PAPER: Rgb = Rgb(255, 255, 255);

/// How the sheets are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// Everything black.
    pub mono: bool,
    /// Line widths as drawn; else every line as thin as the printer draws.
    pub lineweights: bool,
    /// Every picture in greys.
    pub grey_pictures: bool,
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

fn refused(words: impl Into<std::borrow::Cow<'static, str>>) -> Failure {
    Failure::Sheet(ProjectError::refused(words))
}

/// A page of the book as it prints: its drawing, its sheets side by side on it, and what lies on each.
pub struct Drawn {
    d: Drawing,
    sheets: Vec<Sheet>,
    /// The shapes on each sheet, by their place in the drawing.
    on: Vec<Vec<u32>>,
}

impl Drawn {
    /// `sheets` from left to right on `d`.
    #[must_use]
    pub fn new(d: Drawing, sheets: Vec<Sheet>) -> Drawn {
        let mut on = vec![Vec::new(); sheets.len()];
        // Halfway between two sheets, one ends and the next begins.
        let ends: Vec<f64> = sheets.iter().zip(sheets.iter().skip(1)).map(|(a, b)| (a.hi.x + b.lo.x) / 2.0).collect();
        let mut blocks = BlockBoundsCache::default();
        for (i, e) in (0u32..).zip(d.model.iter()) {
            let (from, to) = if ends.is_empty() {
                (0, 0)
            } else {
                let b = extent_bounds_cached(&d, e, &mut blocks);
                // What takes no room draws nothing.
                if b.is_empty() {
                    continue;
                }
                (ends.partition_point(|x| *x < b.min.x), ends.partition_point(|x| *x < b.max.x))
            };
            on.iter_mut().take(to + 1).skip(from).for_each(|s| s.push(i));
        }
        drop(blocks);
        Drawn { d, sheets, on }
    }
}

/// Draws a page when its turn comes, given how many sheets of the file are done with it.
pub type DrawPage<'a> = dyn FnMut(PageId, usize) -> Result<Rc<Drawn>, ProjectError> + 'a;

/// `sheets` as one PDF, each page drawn by `draw` when its turn comes and let go after it.
///
/// # Errors
/// What `draw` refuses, a sheet without a size, a page too full to draw, or the PDF writer's error.
pub fn write(sheets: &[Sheet], look: Look, draw: &mut DrawPage<'_>) -> Result<Vec<u8>, ProjectError> {
    match file(sheets, look, true, draw) {
        // A font the writer cannot embed after all, or one that makes it fail: the text as outlines instead.
        Err(Failure::Write(e)) if font_failure(&e) => file(sheets, look, false, draw),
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

fn file(sheets: &[Sheet], look: Look, text: bool, draw: &mut DrawPage<'_>) -> Result<Vec<u8>, Failure> {
    guard(|| {
        let meta = Metadata { creator: "ECADCraft".into(), producer: "ECADCraft".into(), ..Metadata::default() };
        let settings = kr::SerializeSettings {
            compress_content_streams: look.compress,
            xmp_metadata: false,
            enable_tagging: false,
            ..kr::SerializeSettings::default()
        };
        let mut w = Writer::new(settings, meta);
        let fonts = Fonts { on: text, by_data: HashMap::new() };
        let mut shared = Shared { fonts, layers: HashMap::new(), images: HashMap::new(), grey: look.grey_pictures };
        let numbers = by_page(sheets);
        let mut done = 0;
        for run in sheets.chunk_by(|a, b| a.page == b.page) {
            let Some(first) = run.first() else { continue };
            done += run.len();
            let page = draw(first.page, done).map_err(Failure::Sheet)?;
            let shapes: Vec<&Entity> = page.d.model.iter().map(AsRef::as_ref).collect();
            for s in run {
                let Some((own, on)) = page.sheets.iter().zip(&page.on).find(|(own, _)| own.index == s.index) else { continue };
                let view = View::of(own)?;
                let shown = || on.iter().filter_map(|i| shapes.get(*i as usize).copied());
                // The watermark first, in its own light colour: nothing it crosses is hidden.
                let under = shown().filter(|e| Some(e.handle) == own.watermark);
                let under = marks(&page.d, under, &view, Look { mono: false, ..look }, &s.number)?;
                let list = marks(&page.d, shown().filter(|e| Some(e.handle) != own.watermark), &view, look, &s.number)?;
                let links = own.links.iter().filter_map(|l| link(l, &view, sheets, &numbers)).collect();
                sheet(&mut w, &page.d, &view, &[under, list], &mut shared, &s.number, links)?;
            }
        }
        let mut outline = Outline::new();
        for node in bookmarks(&sheets.iter().enumerate().collect::<Vec<_>>(), 0) {
            outline.push_child(node);
        }
        w.document_mut().set_outline(outline);
        if sheets.len() == 1 && !shared.layers.is_empty() {
            w.document_mut().set_optional_content_page_mode(true);
        }
        Ok(w.finish()?)
    })
}

/// Each sheet's place in the file.
type ByPage = BTreeMap<(PageId, usize), usize>;

fn by_page(sheets: &[Sheet]) -> ByPage {
    let mut out = ByPage::new();
    for (i, s) in sheets.iter().enumerate() {
        out.entry((s.page, s.index)).or_insert(i);
    }
    out
}

/// The bookmarks of `sheets`, each with its place in the file: those deeper than `depth` folders under their folder.
fn bookmarks(sheets: &[(usize, &Sheet)], depth: usize) -> Vec<OutlineNode> {
    let folder = |s: &Sheet| s.folders.get(depth).map(|(id, _)| *id);
    let mut out = Vec::new();
    for run in sheets.chunk_by(|(_, a), (_, b)| folder(a) == folder(b) && (folder(a).is_some() || a.page == b.page)) {
        let Some(((i, first), rest)) = run.split_first() else { continue };
        let top = |i: usize| XyzDestination::new(i, Point::from_xy(0.0, 0.0));
        let titled = |i: usize, s: &Sheet| OutlineNode::new(format!("{} {}", s.number, s.title).trim_end().to_string(), top(i));
        out.push(match first.folders.get(depth) {
            Some((_, name)) => {
                let mut node = OutlineNode::new(name.clone(), top(*i));
                for n in bookmarks(run, depth + 1) {
                    node.push_child(n);
                }
                node
            }
            None => {
                let mut node = titled(*i, first);
                for (i, s) in rest {
                    node.push_child(titled(*i, s));
                }
                node
            }
        });
    }
    out
}

/// Link `l` of a sheet seen as `view`; none when it goes to a page that is not among `sheets`.
fn link(l: &Link, view: &View, sheets: &[Sheet], numbers: &ByPage) -> Option<Annotation> {
    let target = match &l.goes {
        Goes::Web(a) => craft_pdf::write::uri_target(a.as_str())?,
        Goes::Page { page, sheet, at } => {
            let i = *numbers.get(&(*page, *sheet))?;
            let s = sheets.get(i)?;
            let point = match at {
                Some(at) => {
                    let to = View::of(s).ok()?;
                    let p = to.at(Vec2::new(s.lo.x + at.x, s.lo.y + at.y));
                    Point::from_xy((p.x - BEFORE_PT).max(0.0) as f32, (to.paper.y - p.y - BEFORE_PT).max(0.0) as f32)
                }
                None => Point::from_xy(0.0, 0.0),
            };
            Target::Destination(XyzDestination::new(i, point).into())
        }
    };
    let (lo, hi) = (view.at(Vec2::new(l.lo.x, l.lo.y)), view.at(Vec2::new(l.hi.x, l.hi.y)));
    let area = Rect::from_ltrb(lo.x as f32, (view.paper.y - hi.y) as f32, hi.x as f32, (view.paper.y - lo.y) as f32)?;
    Some(Annotation::new_link(LinkAnnotation::new(area, target), None))
}

/// Where a sheet of the drawing lies on its paper.
#[derive(Clone, Copy)]
struct View {
    /// The paper, in points.
    paper: Vec2,
    /// The centre of the sheet's window, in the drawing.
    centre: Vec2,
    /// Millimetres on paper per drawing unit.
    scale: f64,
}

impl View {
    fn of(s: &Sheet) -> Result<View, Failure> {
        let (long, short) = paper_mm(s.paper);
        let (w, h) = if s.landscape { (long, short) } else { (short, long) };
        let (width, height) = (s.hi.x - s.lo.x, s.hi.y - s.lo.y);
        let scale = s.scale;
        if !(width > 0.0 && height > 0.0 && scale.is_finite() && scale > 0.0) {
            return Err(refused("A sheet has no size, so it cannot be printed."));
        }
        let centre = Vec2::new((s.lo.x + s.hi.x) / 2.0, (s.lo.y + s.hi.y) / 2.0);
        Ok(View { paper: Vec2::new(w * PT, h * PT), centre, scale })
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

/// What `shapes` of `d` print on sheet `number`, as lines and filled areas.
fn marks<'a>(d: &Drawing, shapes: impl Iterator<Item = &'a Entity>, view: &View, look: Look, number: &str) -> Result<DisplayList, Failure> {
    let options = Draw { tolerance: CHORD_MM / view.scale, lineweights: look.lineweights, printing: true, mono: look.mono, ..Draw::default() };
    let list = build_entities(d, shapes, &options);
    // A long dashed line drawn solid also counts as cut short, but leaves nothing out.
    if list.truncated && list.undashed == 0 {
        return Err(refused(format!("Page {number} holds more than can be drawn on one sheet.")));
    }
    Ok(list)
}

/// What the pages of a file share.
struct Shared {
    fonts: Fonts,
    /// The PDF layer of each drawing layer used, by its name in lower case.
    layers: HashMap<String, OcgId>,
    /// The images shown, by the hash of their bytes; `None` for one that cannot be read.
    images: HashMap<[u8; 32], Option<Placeable>>,
    /// The images are grey.
    grey: bool,
}

/// An image as the file holds it, and which way up its bytes are.
#[derive(Clone)]
struct Placeable {
    image: Image,
    /// As a camera's data says it: 1 is upright.
    way_up: u16,
}

impl Placeable {
    /// The picture as its own bytes where the writer takes them, else as its pixels.
    fn of(p: &Picture, grey: bool) -> Option<Placeable> {
        let bytes = p.source.bytes.as_ref()?;
        if grey {
            let mut pixels = ecad_canvas::pictures::read(bytes, u32::MAX)?;
            in_greys(&mut pixels.rgba);
            let [w, h] = pixels.px;
            return Some(Placeable { image: Image::from_rgba8(pixels.rgba, w, h), way_up: 1 });
        }
        let data = || kr::Data::from(bytes.to_vec());
        let jpeg = bytes.starts_with(&[0xFF, 0xD8]);
        let own = match (jpeg, turned_in_data(bytes)) {
            (true, _) => Image::from_jpeg(data(), true).ok(),
            (false, false) => Image::from_png(data(), true).ok(),
            (false, true) => None,
        };
        if let Some(image) = own {
            let way_up = if jpeg { craft_image_codecs::jpeg_probe::strict_exif_orientation(bytes) } else { 1 };
            return Some(Placeable { image, way_up });
        }
        let pixels = ecad_canvas::pictures::read(bytes, u32::MAX)?;
        let [w, h] = pixels.px;
        Some(Placeable { image: Image::from_rgba8(pixels.rgba, w, h), way_up: 1 })
    }

    /// Where the upper left, upper right and lower left corner of the bytes' own rows lie, of a picture's `corners`
    /// as it is shown (the upper left, then clockwise).
    fn rows(&self, [tl, tr, br, bl]: [Vec2; 4]) -> [Vec2; 3] {
        match self.way_up {
            2 => [tr, tl, br],
            3 => [br, bl, tr],
            4 => [bl, br, tl],
            5 => [tl, bl, tr],
            6 => [tr, br, tl],
            7 => [br, tr, bl],
            8 => [bl, tl, br],
            _ => [tl, tr, bl],
        }
    }
}

/// Each pixel of `rgba` in its grey, as see-through as it was.
fn in_greys(rgba: &mut [u8]) {
    for [r, g, b, _] in rgba.as_chunks_mut::<4>().0 {
        let grey = (Rgb(*r, *g, *b).luma() * 255.0).round().clamp(0.0, 255.0) as u8;
        [*r, *g, *b] = [grey; 3];
    }
}

/// Whether a PNG carries camera data, which may say it is turned.
fn turned_in_data(bytes: &[u8]) -> bool {
    bytes.windows(4).any(|w| w == b"eXIf")
}

struct Fonts {
    /// Text as text; off, every glyph is drawn as its outline.
    on: bool,
    /// Each font by its data's place in memory (the data is kept, so the place is not used again) and its index;
    /// `None` for one drawn as outlines.
    by_data: HashMap<(usize, u32), (Face, Option<Font>)>,
}

impl Fonts {
    /// The font `t` is written in; `None`: draw its outline.
    fn of(&mut self, t: &PlotText) -> Option<Font> {
        let face = &t.glyph.face;
        let key = (face.bytes().as_ptr() as usize, face.index());
        // The box of a missing character has nothing to say.
        if !self.on || t.glyph.id == 0 {
            return None;
        }
        if let Some((_, font)) = self.by_data.get(&key) {
            return font.clone();
        }
        let room = self.by_data.values().filter(|(_, f)| f.is_some()).count() < MAX_FONTS;
        let font =
            (room && face.embedding() == SubsetEmbedding::Allowed).then(|| craft_pdf::write::font(face.bytes(), face.index(), None).ok()).flatten();
        self.by_data.insert(key, (face.clone(), font.clone()));
        font
    }
}

/// How a mark is painted: its colour and, for a line, its width in points.
#[derive(Clone, Copy, PartialEq)]
struct Ink {
    rgb: Rgb,
    width: f32,
}

fn sheet(
    w: &mut Writer, d: &Drawing, view: &View, lists: &[DisplayList], shared: &mut Shared, number: &str, links: Vec<Annotation>,
) -> Result<(), Failure> {
    let doc = w.document_mut();
    // A PDF's layers are added before the page that uses them.
    let mut layers: BTreeMap<u32, OcgId> = BTreeMap::new();
    for l in lists.iter().flat_map(|l| &l.marks).filter_map(|m| m.layer) {
        if let Some(layer) = d.layers.get(l as usize)
            && !layers.contains_key(&l)
        {
            let add = || doc.add_optional_content_group(layer.name.clone(), layer.on);
            layers.insert(l, *shared.layers.entry(layer.name.to_ascii_lowercase()).or_insert_with(add));
        }
    }
    let (width, height) = (view.paper.x as f32, view.paper.y as f32);
    let settings = PageSettings::from_wh(width, height).ok_or_else(|| refused("A sheet has no size, so it cannot be printed."))?;
    let settings = settings.with_page_label(PageLabel::new(None, Some(number.to_string()), None));
    let mut page = doc.start_page_with(settings);
    let mut surface = page.surface();
    // Up is up, as in the drawing.
    surface.push_transform(&Transform::from_row(1.0, 0.0, 0.0, -1.0, 0.0, height));
    let mut pen = Pen { s: &mut surface, lines: None, text: None, layer: None };
    let drawn = lists.iter().try_for_each(|list| draw(&mut pen, view, list, &layers, shared));
    surface.pop();
    surface.finish();
    for l in links {
        page.add_annotation(l);
    }
    page.finish();
    drawn
}

fn draw(pen: &mut Pen<'_, '_>, view: &View, list: &DisplayList, layers: &BTreeMap<u32, OcgId>, shared: &mut Shared) -> Result<(), Failure> {
    let texts: HashMap<u32, &PlotText> = list.texts.iter().map(|t| (t.mark, t)).collect();
    let sheet = Bounds2::new(Vec2::ZERO, view.paper);
    let (under, over): (Vec<_>, Vec<_>) = (0u32..).zip(&list.marks).partition(|(_, m)| m.kind == Kind::Picture);
    for (i, mark) in under.into_iter().chain(over) {
        let pts: Vec<Vec2> = list.points(mark).iter().map(|p| view.at(*p)).collect();
        let width = f64::from(mark.lw) * PT;
        if pts.is_empty()
            || pts.iter().any(|p| !p.is_finite())
            || !Bounds2::from_points(pts.iter().copied()).intersects(&sheet.expand(width + MARGIN_PT))
        {
            continue;
        }
        pen.layer(mark.layer.and_then(|l| layers.get(&l)).copied())?;
        let ink = Ink { rgb: if mark.kind == Kind::Mask { PAPER } else { mark.display_rgb(PAPER) }, width: width as f32 };
        match mark.kind {
            Kind::Polyline => pen.line(&pts, ink),
            Kind::Picture => {
                let Some(p) = list.picture(i as usize) else { continue };
                let grey = shared.grey;
                let held = shared.images.entry(p.source.key).or_insert_with(|| Placeable::of(p, grey)).clone();
                match (held, pts.first_chunk::<4>()) {
                    (Some(image), Some(corners)) => pen.image(&image, *corners),
                    // It cannot be read: the line round it says that it is there.
                    _ => pen.line(&pts, ink),
                }
            }
            Kind::Point => {
                let r = width.max(DOT_PT) / 2.0;
                let Some(c) = pts.first() else { continue };
                pen.fill(&[&[(-r, -r), (r, -r), (r, r), (-r, r)].map(|(x, y)| *c + Vec2::new(x, y))], ink);
            }
            _ => match texts.get(&i) {
                Some(t) => match shared.fonts.of(t) {
                    Some(font) => pen.glyph(&t.glyph, font, view, ink),
                    None => {
                        let outlines = t.glyph.outlines().into_iter().map(|o| o.into_iter().map(|p| view.at(p)).collect::<Vec<_>>());
                        pen.fill(&outlines.collect::<Vec<_>>().iter().map(Vec::as_slice).collect::<Vec<_>>(), ink);
                    }
                },
                None => pen.fill(&pts.as_chunks::<3>().0.iter().map(|t| t.as_slice()).collect::<Vec<_>>(), ink),
            },
        }
    }
    pen.layer(None)
}

/// Characters written in one piece: one font, size and ink, along one baseline.
struct Run {
    ink: Ink,
    font: Font,
    /// The character that starts it: where it stands, its axes and its face.
    first: PlacedGlyph,
    /// The transform of the first character: one em along each of its axes.
    place: Transform,
    glyphs: Vec<KrillaGlyph>,
    text: String,
    /// How far along the last character starts, and how far it reaches, in ems.
    last: (f64, f64),
}

impl Run {
    /// How far along the baseline `g` starts, in ems, when it goes on from the last character.
    fn next(&self, g: &PlacedGlyph, ink: Ink) -> Option<f64> {
        let f = &self.first;
        let (x, by) = (f.x, g.origin - f.origin);
        let long = x.dot(x);
        // Each character's axes are worked out where it stands, so those of one line differ in their last digits.
        let alike = |a: Vec2, b: Vec2| (a - b).dot(a - b) <= long * 1e-12;
        // What says nothing would read as one with the character before it.
        if self.ink != ink || f.face != g.face || !alike(f.x, g.x) || !alike(f.y, g.y) || g.says.is_empty() || self.text.is_empty() {
            return None;
        }
        let (along, off) = (by.dot(x) / long, (x.x * by.y - x.y * by.x) / long);
        let gap = along - self.last.1;
        (off.abs() < 1e-4 && gap.abs() <= GAP_EM && along > self.last.0).then_some(along)
    }
}

/// Draws on one page. Lines of one ink that follow each other are one path, and characters of one line one piece of text.
struct Pen<'a, 'b> {
    s: &'a mut Surface<'b>,
    lines: Option<(Ink, PathBuilder)>,
    text: Option<Run>,
    layer: Option<OcgId>,
}

fn fill_of(rgb: Rgb) -> Fill {
    Fill { paint: kr::color::rgb::Color::new(rgb.0, rgb.1, rgb.2).into(), rule: FillRule::NonZero, ..Fill::default() }
}

fn trace(pb: &mut PathBuilder, pts: &[Vec2]) {
    // To a thousandth of a point: finer than any printer, and shorter to write.
    let near = |v: f64| ((v * 1000.0).round() / 1000.0) as f32;
    for (i, p) in pts.iter().enumerate() {
        let (x, y) = (near(p.x), near(p.y));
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

    /// Writes the characters or draws the lines held so far.
    fn flush(&mut self) {
        if let Some(run) = self.text.take() {
            self.s.push_transform(&run.place);
            self.s.set_stroke(None);
            self.s.set_fill(Some(fill_of(run.ink.rgb)));
            self.s.draw_glyphs(Point::from_xy(0.0, 0.0), &run.glyphs, run.font, &run.text, 1.0, false);
            self.s.pop();
        }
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
        if self.text.is_some() || self.lines.as_ref().is_some_and(|(open, _)| *open != ink) {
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

    /// Draw an image between its corners.
    fn image(&mut self, p: &Placeable, corners: [Vec2; 4]) {
        self.flush();
        let [o, right, down] = p.rows(corners);
        let (x, y) = (right - o, down - o);
        let Some(size) = Size::from_wh(1.0, 1.0) else { return };
        if x.x * y.y - x.y * y.x == 0.0 {
            return;
        }
        self.s.push_transform(&Transform::from_row(x.x as f32, x.y as f32, y.x as f32, y.y as f32, o.x as f32, o.y as f32));
        self.s.draw_image(p.image.clone(), size);
        self.s.pop();
    }

    /// Write one character as text: at size 1, placed by its own axes (one em along each), or after the ones before it on its
    /// line.
    fn glyph(&mut self, g: &PlacedGlyph, font: Font, view: &View, ink: Ink) {
        let ((a, b), (c, d), at) = (view.along(g.x), view.along(g.y), view.at(g.origin));
        // Squashed flat: nothing to see.
        if a * d - b * c == 0.0 {
            return;
        }
        let wide = g.face.glyph(g.id).advance / 1000.0;
        let one = |text: std::ops::Range<usize>| KrillaGlyph::new(GlyphId::new(g.id), wide as f32, 0.0, 0.0, 0.0, text, None);
        if let Some(run) = &mut self.text
            && let Some(along) = run.next(g, ink)
        {
            if let Some(before) = run.glyphs.last_mut() {
                before.x_advance = (along - run.last.0) as f32;
            }
            let from = run.text.len();
            run.text.push_str(&g.says);
            run.glyphs.push(one(from..run.text.len()));
            run.last = (along, along + wide);
            return;
        }
        self.flush();
        self.text = Some(Run {
            ink,
            font,
            first: g.clone(),
            place: Transform::from_row(a, b, -c, -d, at.x as f32, at.y as f32),
            glyphs: vec![one(0..g.says.len())],
            text: g.says.clone(),
            last: (0.0, wide),
        });
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_in_greys_keeps_its_light_and_what_shows_through() {
        let mut two = [255, 0, 0, 255, 255, 255, 255, 40];
        super::in_greys(&mut two);
        assert_eq!(two, [54, 54, 54, 255, 255, 255, 255, 40]);
    }
}
