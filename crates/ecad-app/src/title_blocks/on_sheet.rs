//! The open title block on a sheet: laid out as a page prints it, and drawn by the program's own drawing code.
//!
//! # Semantics
//! - The editor shows a block as [`TitleBlockLayout::fitted`] lays it out on the sheet of **Show on** ([`Lay`]), and everything on the canvas
//!   is in the millimetres of that sheet. What is changed there goes back to the block's own millimetres ([`OnSheet`], [`Fitted::stored`]); what
//!   is not touched keeps its figures. What the sheet has no room for stays in the block as it is.
//! - On a narrow sheet a block that has an arrangement for it shows that one, and the tools change that one ([`Draft::narrow`]).
//! - [`Pictured`] is the picture of it: [`block_picture`], the drawing a print has, made into an image.

use std::collections::BTreeSet;

use ecad_canvas::doc::Drawing;
use ecad_drawing_style::title_blocks::Sizes;
use ecad_engine::pages::preview::{BlockOn, BlockPicture, PreviewView, block_picture, rasterise};
use ecad_engine::sketch::{Made, Piece};
use ecad_model::document::sheet::{Margins, SheetSpec, frame_width, parse_frame_sheet, parse_margins, unit_scale};
use ecad_model::objects::title_block::{BlockItem, Fit, Fitted, TitleBlockLayout};
use ecad_model::palette::Sheet;
use ecad_model::{PageId, Pt, StyleRef};
use eframe::egui::{self, Rect, pos2, vec2};

use super::draft::{Draft, State, piece};
use super::{App, View};
use crate::AppError;
use crate::sketch::Drawn;

/// What a picture shows beyond the block, for half the width of its edge lines, mm.
const EDGE_MM: f64 = 0.5;
/// The most pixels a side of a picture has, where the graphics take as many.
const MOST_PX: usize = 4096;

/// What the open block is laid out with.
#[derive(Debug, Clone, Default)]
pub struct Lay {
    /// The sizes and the text styles of the project; none before it was read.
    pub(crate) sizes: Option<Sizes>,
    /// The sheet of the page whose values are shown.
    pub(crate) page: SheetSpec,
    /// The sheet of **Show on**; none: the one the block is drawn for, or that of the page.
    pub show_on: Option<SheetSpec>,
    /// The sheet it is shown on, and the width of its frame, mm.
    pub sheet: SheetSpec,
    pub(crate) width: f64,
}

impl Lay {
    /// Work out the sheet for a block that is as `state` says.
    pub(crate) fn settle(&mut self, state: &State) {
        let field = |key: &str| state.fields.get(key).map(String::as_str).unwrap_or_default();
        let margins = parse_margins(field("margins")).unwrap_or_else(Margins::default);
        self.sheet = self.show_on.or_else(|| parse_frame_sheet(field("sheet"))).unwrap_or(self.page);
        self.width = frame_width(&self.sheet, &margins);
    }

    /// `block` as it is on the sheet.
    pub fn fitted(&self, block: &TitleBlockLayout) -> Fitted {
        match &self.sizes {
            Some(s) => s.fitted(block, self.width),
            None => block.fitted(&Fit { width: f64::INFINITY, length: &|_| 0.0, text: &|_| (2.5, false), revision_rows: 1 }),
        }
    }
}

/// The draft as the tools take hold of it: each item where it stands on the sheet.
pub(crate) struct OnSheet<'a> {
    d: &'a mut Draft,
    lay: &'a Lay,
    fitted: Fitted,
    /// What is selected, by the places of the items on the sheet.
    selected: BTreeSet<usize>,
}

impl<'a> OnSheet<'a> {
    pub(crate) fn new(d: &'a mut Draft, lay: &'a Lay) -> OnSheet<'a> {
        let mut on = OnSheet { fitted: lay.fitted(&d.now.layout), d, lay, selected: BTreeSet::new() };
        on.look();
        on
    }

    /// Take in what the draft holds now.
    fn look(&mut self) {
        self.fitted = self.lay.fitted(&self.d.now.layout);
        self.selected = self.d.selected.iter().filter_map(|i| self.fitted.place_of(*i)).collect();
    }

    /// Add `item`, which is where it stands on the sheet, and select it alone; its place in the block.
    pub(crate) fn add(&mut self, item: BlockItem) -> usize {
        let i = self.d.add(self.fitted.stored(item, None));
        self.look();
        i
    }
}

impl Drop for OnSheet<'_> {
    fn drop(&mut self) {
        self.d.selected = self.selected.iter().filter_map(|i| self.fitted.from.get(*i).copied()).collect();
    }
}

impl Drawn for OnSheet<'_> {
    fn pieces(&self) -> Vec<Piece> {
        self.fitted.layout.items.iter().map(piece).collect()
    }

    fn put(&mut self, made: Vec<Made>) -> Result<Vec<usize>, AppError> {
        let places = self.d.take(made, &self.fitted)?;
        self.fitted = self.lay.fitted(&self.d.now.layout);
        Ok(places.into_iter().map(|i| self.fitted.place_of(i).unwrap_or(usize::MAX)).collect())
    }

    fn give_look(&mut self, from: usize, to: usize) -> Result<(), AppError> {
        match (self.fitted.from.get(from), self.fitted.from.get(to)) {
            (Some(from), Some(to)) => self.d.give_look(*from, *to),
            _ => Ok(()),
        }
    }

    fn selected(&mut self) -> &mut BTreeSet<usize> {
        &mut self.selected
    }

    fn undo(&mut self) -> bool {
        let done = self.d.undo();
        self.look();
        done
    }

    fn redo(&mut self) -> bool {
        let done = self.d.redo();
        self.look();
        done
    }
}

/// What a picture is of: it is made again when that changes.
#[derive(Debug, Clone, PartialEq)]
struct Shows {
    layout: TitleBlockLayout,
    sheet: SheetSpec,
    frame: String,
    names: bool,
    colours: &'static Sheet,
    /// The project's head, and the page whose values it has.
    at: (Option<(u64, usize)>, PageId),
}

/// The open block as it prints.
pub struct Pictured {
    shows: Shows,
    /// Drawing units to a millimetre.
    unit: f64,
    pub picture: BlockPicture,
    image: Option<Made2d>,
}

/// A part of the picture as an image.
struct Made2d {
    /// What it holds, in the sheet's millimetres from the block's corner.
    part: Rect,
    /// The pixels to a millimetre it was asked with.
    scale: f64,
    texture: Option<egui::TextureHandle>,
}

impl std::fmt::Debug for Pictured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct(std::any::type_name::<Self>()).finish_non_exhaustive()
    }
}

impl Pictured {
    /// The drawing it is made from.
    pub fn drawing(&self) -> &Drawing {
        &self.picture.drawing
    }

    /// Paint what of it is in `area`.
    pub(crate) fn paint(&mut self, ui: &egui::Ui, v: View, area: Rect) {
        let ppp = f64::from(ui.ctx().pixels_per_point());
        let (w, h) = self.shows.layout.size;
        let edge = EDGE_MM as f32;
        let whole = Rect::from_min_max(pos2(-edge, -edge), pos2(w as f32 + edge, h as f32 + edge));
        let (a, b) = (v.mm(area.left_bottom()), v.mm(area.right_top()));
        let seen = Rect::from_min_max(pos2(a.0 as f32, a.1 as f32), pos2(b.0 as f32, b.1 as f32)).intersect(whole);
        if !seen.is_positive() {
            return;
        }
        let scale = f64::from(v.k) * ppp;
        let keeps = |i: &Made2d| i.part.expand(0.01).contains_rect(seen) && (i.scale / scale - 1.0).abs() < 1e-4;
        if !self.image.as_ref().is_some_and(keeps) {
            // Some of what is beside it too, so that it can be moved without being made again.
            let more = seen.expand2(seen.size() * 0.5).intersect(whole);
            let most = ui.input(|i| i.max_texture_side).clamp(1, MOST_PX) as f64;
            let part = if f64::from(more.size().max_elem()) * scale < most { more } else { seen };
            self.image = Some(self.made(ui.ctx(), part, scale, most));
        }
        if let Some((part, Some(texture))) = self.image.as_ref().map(|i| (i.part, i.texture.as_ref())) {
            let at = Rect::from_two_pos(v.at(part.left().into(), part.top().into()), v.at(part.right().into(), part.bottom().into()));
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().with_clip_rect(area).image(texture.id(), at, uv, ecad_widgets::style::NO_TINT);
        }
    }

    /// `part` as an image, `asked` pixels to a millimetre; fewer where it would be more than `most` of them long.
    fn made(&self, ctx: &egui::Context, part: Rect, asked: f64, most: f64) -> Made2d {
        let scale = asked.min((most - 1.0) / f64::from(part.size().max_elem()));
        let [w, h] = [part.width(), part.height()].map(|mm| (f64::from(mm) * scale).ceil().clamp(1.0, most));
        // Whole pixels, so that the image is as large as what it shows.
        let part = Rect::from_min_size(part.min, vec2((w / scale) as f32, (h / scale) as f32));
        let at = part.center();
        let view = PreviewView { center: Pt::new(f64::from(at.x) * self.unit, f64::from(at.y) * self.unit), height: h / scale * self.unit };
        let paper = self.shows.colours.sheet;
        let image = rasterise(self.drawing(), view, w as u32, h as u32, [paper.r, paper.g, paper.b], scale as f32).ok();
        let texture = image.map(|m| {
            let image = egui::ColorImage::from_rgba_premultiplied([m.width as usize, m.height as usize], &m.rgba);
            ctx.load_texture("title-block-editor", image, egui::TextureOptions::LINEAR)
        });
        Made2d { part, scale: asked, texture }
    }
}

impl App {
    /// Lay the open block out on its sheet, and draw it again when anything of it changed. With no page there is nothing to fill it from, and no
    /// picture.
    pub(crate) fn tb_picture(&mut self, colours: &'static Sheet) {
        let ed = &mut self.library.tb;
        let Some(layout) = ed.settle() else { return };
        let (Some(project), Some(page)) = (self.project.clone(), ed.sample_data.as_ref().map(|s| s.id)) else {
            ed.picture = None;
            return;
        };
        let Some(frame) = ed.draft.as_ref().map(|d| d.id.clone()) else { return };
        let shows = Shows { layout, sheet: ed.lay.sheet, frame, names: !ed.sample, colours, at: (ed.rows_head, page) };
        if ed.picture.as_ref().is_some_and(|p| p.shows == shows) {
            return;
        }
        let Some(frame) = StyleRef::parse(&shows.frame) else { return };
        let on = BlockOn { frame: &frame, sheet: shows.sheet, colours, names: shows.names };
        let read = project
            .read(&mut self.cad.session, |p, _| (unit_scale(p.ledger.document().settings().length_unit), block_picture(p, page, &shows.layout, &on)));
        // A project that is busy is asked again in the next frame.
        if let Ok((unit, picture)) = read {
            self.library.tb.picture = Some(Pictured { shows, unit, picture, image: None });
        }
    }
}
