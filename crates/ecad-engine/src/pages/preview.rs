//! The read-only page preview: another page drawn from the model into
//! an image, for checking a cable reference's other end without leaving the active page.
//!
//! Drawing a preview has two parts, so a caller can hold the project's lock only for the first:
//! [`preview_drawing`] projects the page from the document (under the lock, about a page's
//! projection), and [`rasterise`] makes its picture and draws it as an image (with the project released). Nothing here changes the project, a page
//! window, a selection or any history.
//!
//! Excluded: terminal and wire-end marks (the desktop app's overlay), grips, selection and any editing.

use crate::ProjectError;
use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::doc::{Drawing, EntityStore, PictureFiles, color::Color};
use ecad_canvas::geom::Vec2;
use ecad_canvas::render::{self as pipeline, raster};
use ecad_electrical::pages::frames::AsOf;
use ecad_model::document::sheet::{SheetSpec, unit_scale};
use ecad_model::look::FrameDraw;
use ecad_model::objects::output_set::OutputSettings;
use ecad_model::objects::title_block::TitleBlockLayout;
use ecad_model::{LengthUnit, PageId, Pt, RepresentationId, StyleRef, Subject};

use crate::project::{HandleMap, Project, base_drawing, project_page_framed, project_page_with};

/// The width of drawing a preview on a reference shows, in millimetres (`ecad.preview-span`,
/// Four columns of 40 mm).
pub const PREVIEW_SPAN_MM: f64 = 160.0;

/// Where a preview looks: the drawing point at the centre of the image and the drawing height
/// the image shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewView {
    pub center: Pt,
    pub height: f64,
}

impl PreviewView {
    /// The view of `drawing`'s extents in an image `width` × `height` pixels, with 5 % to spare
    /// (as zoom extents); an empty page shows 0..297 × 0..210.
    pub fn extents(drawing: &Drawing, width: u32, height: u32) -> Self {
        let b = drawing.extents();
        let (lo, hi) = if b.is_empty() { (Vec2::new(0.0, 0.0), Vec2::new(297.0, 210.0)) } else { (b.min, b.max) };
        let aspect = f64::from(width.max(1)) / f64::from(height.max(1));
        let h = (hi.y - lo.y).max((hi.x - lo.x) / aspect).max(1e-6) * 1.05;
        PreviewView { center: Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0), height: h }
    }

    /// A view centred on `at`, `span` drawing units wide in an image of `width` × `height`.
    pub fn around(at: Pt, span: f64, width: u32, height: u32) -> Self {
        let aspect = f64::from(width.max(1)) / f64::from(height.max(1));
        PreviewView { center: at, height: (span / aspect).max(1e-6) }
    }

    /// Pixels per drawing unit in an image `height` pixels high.
    pub fn scale(&self, height: u32) -> f64 {
        f64::from(height.max(1)) / self.height.max(1e-9)
    }

    /// Whether the view can be drawn: finite, with a height that is positive and not absurd.
    pub fn usable(&self) -> bool {
        self.center.is_finite() && self.height.is_finite() && self.height > 1e-9 && self.height < 1e12
    }
}

/// One rasterised preview: premultiplied RGBA, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The other end of the reference `reference` (a cable's, an arrow, a contact's or a coil's): its page and point.
///
/// # Errors
/// In words, as Preview Reference says them: not a reference, an orphan, or an end that cannot
/// be located.
pub fn other_end(p: &Project, reference: RepresentationId) -> Result<(PageId, Pt), ProjectError> {
    let doc = p.ledger.document();
    let cable = match doc.representations().get(&reference) {
        Some(r) if ecad_electrical::references::cables::is_reference(r) => match r.subject {
            Subject::Cable(k) => k,
            _ => return Err(ProjectError::refused(NOT_A_REFERENCE)),
        },
        // As Go to goes.
        Some(r) if matches!(r.subject, Subject::Device(_) | Subject::Aid(_)) => {
            let there = ecad_electrical::references::commands::devices::goto(doc, p.reference(), reference, None, None);
            return there.map(|j| (j.page, j.at)).map_err(|e| ProjectError::refused(e.to_string()));
        }
        _ => return Err(ProjectError::refused(NOT_A_REFERENCE)),
    };
    let references = ecad_model::connectivity::derive::cable_references_of(doc, &BTreeSet::from([cable]));
    let here = references.iter().find(|r| r.reference == reference).ok_or(ProjectError::refused(NOT_A_REFERENCE))?;
    let other = here.partners.first().copied().ok_or(ProjectError::refused(ORPHAN))?;
    let there = references.iter().find(|r| r.reference == other).ok_or(ProjectError::refused(ORPHAN))?;
    let at = there.at.filter(|a| a.is_finite()).ok_or(ProjectError::refused("The other end of this reference cannot be located."))?;
    Ok((there.page, at))
}

/// Said when Preview Reference has no cable reference to work on.
pub const NOT_A_REFERENCE: &str = "Select a reference (an arrow, a cable's mark or its text), then click Preview.";
/// Said when the selected reference is an orphan.
pub(crate) const ORPHAN: &str = "This reference has no other end (orphan).";

/// Project `page` of `p` into a fresh drawing, as its page window would show it (cable views,
/// reference texts and the sheet it is shown on included), its report rows brought up to date: what is written to a file
/// or answered. Hold the project only for this call.
///
/// # Errors
/// Unknown page, or an item that cannot be drawn.
pub fn preview_drawing(p: &Project, page: PageId) -> Result<Drawing, ProjectError> {
    drawing_with(p, page, None, p.derived().page_reports(p.ledger.document())).map(|(d, _)| d)
}

/// [`preview_drawing`] for a window that follows the project ([`Project::shown_as_of`]): report rows as they were last
/// brought up to date, worked out now only when they never were.
///
/// # Errors
/// As [`preview_drawing`].
pub fn window_drawing(p: &Project, page: PageId) -> Result<Drawing, ProjectError> {
    drawing_with(p, page, None, p.page_models()).map(|(d, _)| d)
}

/// `page` as the project's own pages are drawn, and its watermarks; `marks`: what it carries, when an output set says.
fn drawing_with(
    p: &Project, page: PageId, marks: Option<ecad_electrical::defaults::print::Marks>,
    reports: Option<&ecad_electrical::pages::laid_out::ReportPages>,
) -> Result<(Drawing, Vec<ecad_canvas::doc::Handle>), ProjectError> {
    let doc = p.ledger.document();
    if !doc.pages().contains_key(&page) {
        return Err(ProjectError::refused("The previewed page no longer exists."));
    }
    let base = Drawing { picture_files: p.images_for(doc, &[page]), ..base_drawing() };
    let parts = crate::pages::generated::parts_as_of(doc, page, reports, AsOf { marks, ..p.as_of() });
    let extras = crate::project::Extras { wire_order: p.display.extras.wire_order, finished: true, ..Default::default() };
    let views = &p.display.views;
    let (d, map) = project_page_framed(doc, page, &base, &HandleMap::default(), views, p.tolerance, &parts, extras, reports, p.display.sheet)?;
    let watermarks = crate::pages::frame::watermarks(&parts, &map);
    Ok((d, watermarks))
}

/// The sheet of frame style `id` with nothing drawn on it, as the program draws a frame: in the look `draw`, on `sheet`, its
/// title block filled in from `page`. The look and the sheet need not be those the project holds.
pub fn frame_drawing(p: &Project, page: PageId, id: &StyleRef, draw: FrameDraw, sheet: SheetSpec) -> Drawing {
    let doc = p.ledger.document();
    let colours = p.display.sheet;
    let ink = crate::cables::draw::colour_rgb(doc.colours(), &draw.colour, colours);
    let input = crate::pages::generated::input_of(doc, page, p.last_reports()).0.in_frame(doc, id, draw, sheet);
    frame_parts(p, &input, &crate::pages::frame::parts(&input), ink, colours)
}

/// The title block of `page` alone, as the page prints it on paper, with its bottom-left corner at the origin. `typed` has values of the
/// project's fields by their keys, in place of those the project holds.
pub fn block_drawing(p: &Project, page: PageId, typed: &BTreeMap<String, String>) -> Drawing {
    let doc = p.ledger.document();
    let colours = &ecad_model::palette::sheet::PAPER;
    let mut input = crate::pages::generated::input_of(doc, page, p.last_reports()).0;
    for (key, value) in &mut input.project {
        if let Some(now) = typed.get(key) {
            *value = now.trim().to_string();
        }
    }
    let input = input.0.folded_texts(doc, &crate::styles::draw::LOOK);
    let mut pen = crate::title_blocks::layout::Pen::new(unit_scale(input.unit));
    crate::title_blocks::layout::block(&mut pen, &input, &input.block.layout, (0.0, 0.0));
    frame_parts(p, &input, &pen.out, crate::pages::frame::line_colour(doc, page, colours), colours)
}

/// A title block as it prints on a sheet, and what of it is cut.
#[derive(Debug, Clone)]
pub struct BlockPicture {
    /// The block alone, its bottom-left corner at the origin.
    pub drawing: Drawing,
    /// The items whose text did not go in whole, by their place in the block as it is laid out.
    pub cut: Vec<usize>,
}

/// What a picture of a title block is drawn with.
pub struct BlockOn<'a> {
    /// The frame whose block it is, and the sheet it is drawn on.
    pub frame: &'a StyleRef,
    pub sheet: SheetSpec,
    /// The colours it is drawn in.
    pub colours: &'static ecad_model::palette::Sheet,
    /// Whether its fields show what they are filled from, in place of the values of the page.
    pub names: bool,
}

/// The title block `layout`, laid out on its sheet already, as `page` would print it. It need not be one the project holds.
pub fn block_picture(p: &Project, page: PageId, layout: &TitleBlockLayout, on: &BlockOn<'_>) -> BlockPicture {
    let doc = p.ledger.document();
    let draw = ecad_drawing_style::catalogues::frame::draw_of(doc, on.frame);
    let ink = crate::cables::draw::colour_rgb(doc.colours(), &draw.colour, on.colours);
    let mut input = crate::pages::generated::input_of(doc, page, p.last_reports()).0.in_frame(doc, on.frame, draw, on.sheet);
    input.names = on.names;
    let input = input.0.with_layout(doc, layout.clone(), &crate::styles::draw::LOOK);
    let mut pen = crate::title_blocks::layout::Pen::new(unit_scale(input.unit));
    let drawn = crate::title_blocks::layout::block(&mut pen, &input, &input.block.layout, (0.0, 0.0));
    BlockPicture { drawing: frame_parts(p, &input, &pen.out, ink, on.colours), cut: drawn.cut }
}

/// The cover of a project as it prints, and where its blocks are.
#[derive(Debug, Clone)]
pub struct CoverPicture {
    pub drawing: Drawing,
    pub sheet: SheetSpec,
    /// Each block that is on: left, bottom, right and top, in paper millimetres.
    pub blocks: Vec<(ecad_electrical::defaults::cover::Block, [f64; 4])>,
}

/// The cover of `p` without what a person drew on it. Where the project has no cover yet, as it would be in the frame of the first page;
/// none for a project with no page.
pub fn cover_picture(p: &Project) -> Option<CoverPicture> {
    use ecad_electrical::language::{Language, Prints as _};
    use ecad_model::GenKind;
    let doc = p.ledger.document();
    let of_project = doc.page_order().iter().find(|id| ecad_electrical::pages::generated::kind_of(doc, **id) == Some(GenKind::Cover));
    let page = of_project.or_else(|| doc.page_order().first()).copied()?;
    let mut input = crate::pages::generated::input_of(doc, page, p.last_reports()).0;
    if of_project.is_none() {
        input.page_title = Language::of(doc).say(GenKind::Cover.title()).to_string();
    }
    let input = crate::pages::frame::FrameInput(input.0.folded_texts(doc, &crate::styles::draw::LOOK));
    let cover = crate::pages::front::cover(doc, &input, 0.0);
    let mut parts = crate::pages::frame::parts(&input);
    parts.extend(cover.printed().cloned());
    let colours = p.display.sheet;
    let drawing = frame_parts(p, &input, &parts, crate::pages::frame::line_colour(doc, page, colours), colours);
    Some(CoverPicture { drawing, sheet: input.sheet, blocks: cover.blocks })
}

/// A drawing of `parts`, which are of the frame or the block `input` describes: in the project's fonts, with its lines in `ink`.
fn frame_parts(
    p: &Project, input: &ecad_electrical::pages::frames::FrameInput, parts: &[crate::pages::frame::Part], ink: Option<ecad_canvas::doc::color::Rgb>,
    colours: &'static ecad_model::palette::Sheet,
) -> Drawing {
    let mut d = Drawing {
        picture_files: p.pictures_of(input.logos.values().chain(ecad_electrical::pages::frames::project_logo(p.ledger.document()))),
        ..base_drawing()
    };
    crate::styles::draw::install(&mut d, p.ledger.document());
    d.layers.push(crate::pages::frame::layer());
    for part in parts {
        let handle = d.new_handle();
        let mut e = crate::pages::frame::styled_entity(part, handle, ink, colours);
        if let ecad_canvas::doc::EntityKind::Picture(p) = &mut e.kind {
            p.source.bytes = d.picture_files.get(&p.source.key).cloned();
        }
        crate::styles::draw::printable(&d, &mut e);
        d.model.push(e);
    }
    d
}

/// The view of the whole of `sheet`, edge to edge, in a project whose length unit is `unit`.
pub fn sheet_view(sheet: &SheetSpec, unit: LengthUnit) -> PreviewView {
    let k = unit_scale(unit);
    let (w, h) = (f64::from(sheet.width) * k, f64::from(sheet.height) * k);
    PreviewView { center: Pt::new(w / 2.0, h / 2.0), height: h }
}

/// `e` as it goes into any output (Publish, Print Book, DXF): a missing value's `?` in ink, its on-screen box left
/// out (no check highlight is ever output); anything else as it is.
pub(crate) fn as_output(e: &ecad_canvas::doc::Entity) -> Option<ecad_canvas::doc::Entity> {
    use ecad_electrical::pages::generated::{FLAGGED_ACI, FLAGGED_PRINT_ACI, LAYER};
    let mut e = e.clone();
    if e.common.layer == LAYER && e.common.color == Color::Index(FLAGGED_ACI) {
        if !matches!(e.kind, ecad_canvas::doc::EntityKind::Text(_)) {
            return None;
        }
        e.common.color = Color::Index(FLAGGED_PRINT_ACI);
    }
    Some(e)
}

/// [`preview_drawing`] as the page is published ([`as_output`]): a missing value's `?` in ink and no box, never
/// the yellow that flags it on screen (checks mark the screen, not the output). `black`: every entity in ink, as
/// Publish's Colour = Black prints it. `set`: the output set whose marks and layers it is drawn with.
///
/// # Errors
/// As [`preview_drawing`].
pub fn published_drawing(p: &Project, page: PageId, black: bool, set: Option<&OutputSettings>) -> Result<Drawing, ProjectError> {
    let (mut d, watermarks) =
        drawing_with(p, page, set.map(ecad_electrical::defaults::print::Marks::of_set), p.derived().page_reports(p.ledger.document()))?;
    let mut store = EntityStore::new();
    for e in d.model.iter() {
        if set.is_some_and(|s| ecad_electrical::releases::output_sets::leaves_out(&s.without, &e.common.layer)) {
            continue;
        }
        if let Some(mut e) = as_output(e) {
            // Black leaves a PE position's yellow stripes out, so its green ones read as a hatch.
            if black && e.common.layer == ecad_electrical::terminal_strips::pages::PE_SECOND_LAYER {
                continue;
            }
            if black && !watermarks.contains(&e.handle) {
                e.common.color = Color::Index(7);
            }
            store.push(e);
        }
    }
    d.model = store;
    if black {
        // Layers and a block's parts of their own colour go to ink too; ByBlock and ByLayer follow them.
        for l in d.layers.iter_mut() {
            l.color = Color::Index(7);
        }
        for b in d.blocks.values_mut() {
            let mut block = (**b).clone();
            let mut parts = EntityStore::new();
            for e in block.entities.iter() {
                let mut e = (**e).clone();
                if matches!(e.common.color, Color::Index(_) | Color::True(_)) {
                    e.common.color = Color::Index(7);
                }
                parts.push(e);
            }
            block.entities = parts;
            *b = std::sync::Arc::new(block);
        }
    }
    Ok(d)
}

/// Project `page` of `doc` (another state of a project, such as an issued revision)
/// into a fresh drawing with no cable views, in the colours of sheet `colours`. Its images show from
/// `images` ([`Project::images_for`]).
///
/// # Errors
/// Unknown page, or an item that cannot be drawn.
pub fn preview_drawing_of(
    doc: &ecad_model::Document, page: PageId, images: PictureFiles, tol: f64, colours: &'static ecad_model::palette::Sheet,
) -> Result<Drawing, ProjectError> {
    if !doc.pages().contains_key(&page) {
        return Err(ProjectError::not_found("page", "That page is not in this revision."));
    }
    let reports = crate::project::engine_views().report_models(doc);
    let base = Drawing { picture_files: images, ..base_drawing() };
    project_page_with(doc, page, &base, &HandleMap::default(), &std::collections::BTreeSet::new(), tol, reports.as_ref(), colours).map(|(d, _)| d)
}

/// Rasterise `drawing` at `view` into an image of `width` × `height` pixels on `background`, with
/// lineweights at `px_per_mm` pixels per millimetre (0: hairlines only).
///
/// # Errors
/// An unusable view or image size (0, or above 4096 pixels a side).
pub fn rasterise(
    drawing: &Drawing, view: PreviewView, width: u32, height: u32, background: [u8; 3], px_per_mm: f32,
) -> Result<PreviewImage, ProjectError> {
    if !(1..=4096).contains(&width) || !(1..=4096).contains(&height) || !view.usable() {
        return Err(ProjectError::refused("the preview cannot be drawn at this size or view"));
    }
    let scale = view.scale(height);
    let rv = raster::View { center: Vec2::new(view.center.x, view.center.y), scale, width, height };
    let opts = pipeline::Options {
        tolerance: pipeline::Options::CURVE / scale,
        min_dash: 2.0 / scale,
        lineweights: px_per_mm > 0.0,
        view: Some(rv.world_bounds()),
        ..pipeline::Options::default()
    };
    let list = pipeline::build(drawing, &opts);
    let ro = raster::RasterOptions {
        background: ecad_canvas::doc::color::Rgb(background[0], background[1], background[2]),
        hairline: 1.0,
        px_per_mm,
        antialias: true,
    };
    let pm = raster::render(&list, &rv, &ro).ok_or(ProjectError::refused("the preview could not be rasterised"))?;
    Ok(PreviewImage { width, height, rgba: pm.data().to_vec() })
}

/// The cable reference the selection `handles` on document `uid` names (its point or its text),
/// for Preview Reference.
pub fn selected_reference(p: &Project, uid: u64, handles: &[ecad_canvas::doc::Handle]) -> Option<RepresentationId> {
    let page = p.page_of(uid)?;
    let map = &p.pages.get(&page)?.map;
    let doc = p.ledger.document();
    handles.iter().find_map(|h| match map.get(*h)? {
        crate::project::Mapped::RefText(r) => Some(r),
        crate::project::Mapped::Item(i) => {
            let reference = |r: &ecad_model::Representation| {
                ecad_electrical::references::cables::is_reference(r)
                    || matches!(r.subject, Subject::Aid(a) if doc.aids().get(&a).is_some_and(|x| x.kind() == ecad_model::AidKind::Continuation))
            };
            doc.representation_of_item(i).filter(|(_, r)| reference(r)).map(|(id, _)| id)
        }
        _ => None,
    })
}
