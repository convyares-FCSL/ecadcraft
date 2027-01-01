//! Pictures of title blocks. [`paint`] is a small one of a whole block, for a list. [`Picture`] is the one in Settings ▸ Project: the block of
//! the page shown, as that page prints it ([`ecad_engine::pages::preview::block_drawing`]), with what is typed in the boxes. Each of the
//! project's own fields is lit where it prints; a click on one goes to its box.

use std::collections::{BTreeMap, BTreeSet};

use eframe::egui::{self, Sense, Stroke, pos2, vec2};

use ecad_canvas::doc::Drawing;
use ecad_electrical::title_blocks::bind;
use ecad_engine::pages::preview::{PreviewView, block_drawing, rasterise};
use ecad_model::PageId;
use ecad_model::objects::title_block::{Binding, BlockItem, TitleBlockLayout};
use ecad_text_macros::tr;

use super::{App, Draft, Logos, Sample, State, canvas, sample_of};

/// The picture's stable id; a field's is this, a dot and its key.
pub(crate) const PICTURE: &str = "settings.project.title_block";
/// The tallest the picture is drawn.
const MAX_H: f32 = 220.0;
/// The most pixels a side of it has.
const MOST_PX: f32 = 4096.0;
/// How strongly a field is lit: where it prints, and while its box has the keyboard or the pointer is on it.
const LIT: f32 = 0.14;
const LIT_MORE: f32 = 0.34;

/// What the picture shows, read again only when the project or the page shown changes.
#[derive(Debug, Default)]
pub(crate) struct Picture {
    read_at: Option<(Option<(u64, usize)>, Option<PageId>)>,
    block: Option<Box<Block>>,
    /// The project's fields that a title block some page uses prints.
    printed: BTreeSet<String>,
    /// The field clicked: its box takes the keyboard.
    pub(crate) go: Option<String>,
    /// The field whose box has the keyboard.
    pub(crate) typing: Option<&'static str>,
}

#[derive(Debug)]
struct Block {
    draft: Draft,
    sample: Sample,
    /// Drawing units to a millimetre.
    unit: f64,
    /// The values of the project's fields it is drawn with.
    typed: BTreeMap<String, String>,
    drawing: Drawing,
    image: Option<BlockImage>,
}

/// The drawing as it was last made into an image, and for how many pixels a side; none where it cannot be.
struct BlockImage {
    px: [u32; 2],
    texture: Option<egui::TextureHandle>,
}

impl std::fmt::Debug for BlockImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockImage").field("px", &self.px).finish_non_exhaustive()
    }
}

impl Block {
    /// Paint the part of the block in `rect`, whose left edge is at `left` and whose size is `size`, all in block mm.
    fn paint(&mut self, ui: &egui::Ui, rect: egui::Rect, left: f64, size: (f64, f64)) {
        let scale = ui.ctx().pixels_per_point();
        let px = [rect.width(), rect.height()].map(|side| (side * scale).round().clamp(1.0, MOST_PX) as u32);
        if self.image.as_ref().is_none_or(|i| i.px != px) {
            let paper = ecad_model::palette::sheet::PAPER.sheet;
            let center = ecad_model::Pt::new((left + size.0 / 2.0) * self.unit, size.1 / 2.0 * self.unit);
            let view = PreviewView { center, height: size.1 * self.unit };
            let made = rasterise(&self.drawing, view, px[0], px[1], [paper.r, paper.g, paper.b], px[1] as f32 / size.1 as f32).ok();
            let texture = made.map(|m| {
                let image = egui::ColorImage::from_rgba_premultiplied([m.width as usize, m.height as usize], &m.rgba);
                ui.ctx().load_texture(PICTURE, image, egui::TextureOptions::LINEAR)
            });
            self.image = Some(BlockImage { px, texture });
        }
        if let Some(texture) = self.image.as_ref().and_then(|i| i.texture.as_ref()) {
            let whole = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, whole, ecad_widgets::style::NO_TINT);
        }
    }
}

/// Where a field prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Prints {
    /// In the block pictured.
    Here,
    /// Only in a block of other pages.
    Elsewhere,
    Nowhere,
}

impl Picture {
    /// The pictured block's name and the page it is on.
    pub(crate) fn caption(&self) -> Option<String> {
        self.block.as_ref().map(|b| format!("{} \u{b7} {}", crate::text::label(&b.draft.now.name), b.sample.page))
    }

    /// Where the project's field `key` prints.
    pub(crate) fn prints(&self, key: &str) -> Prints {
        let here = |b: &Block| b.draft.now.layout.bindings().any(|b| matches!(b, Binding::Project(k) if k.as_str() == key));
        match self.block.as_deref().is_some_and(here) {
            true => Prints::Here,
            false if self.printed.contains(key) => Prints::Elsewhere,
            false => Prints::Nowhere,
        }
    }

    /// Draw the picture. A click on a lit field is kept in [`Picture::go`].
    pub(crate) fn show(&mut self, ui: &mut egui::Ui) {
        let Some(b) = &mut self.block else { return };
        let (left, w, h) = shown_part(&b.draft.now.layout);
        let k = (ui.available_width() / w as f32).min(MAX_H / h as f32);
        let (rect, all) = ui.allocate_exact_size(vec2(w as f32 * k, h as f32 * k), Sense::hover());
        let total = b.sample.input.total.as_str();
        let said =
            tr!("title_blocks.picture.said", block = tr!("inspector.page.title_block"), page = b.sample.page.clone(), total = total.to_string());
        all.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &said));
        ecad_widgets::prim::author_id(&all, PICTURE);
        let sheet = &ecad_model::palette::sheet::PAPER;
        let view = canvas::View { o: pos2(rect.left() - left as f32 * k, rect.bottom()), k };
        let accent = ecad_widgets::color(ecad_widgets::SHELL.accent);
        ui.scope(|ui| {
            ui.set_clip_rect(rect.expand(1.0).intersect(ui.clip_rect()));
            ui.painter().rect_filled(rect, 0.0, ecad_widgets::color(sheet.sheet));
            b.paint(ui, rect, left, (w, h));
            for (i, item) in b.draft.now.layout.items.iter().enumerate() {
                let BlockItem::Field { at, bind: bind @ Binding::Project(key), .. } = item else { continue };
                let Some(key) = bind::PROJECT_KEYS.into_iter().find(|k| *k == key.as_str()) else { continue };
                let r = view.rect(at);
                let name = bind::name(bind);
                let name = crate::text::label(&name);
                let field = ui.interact(r, ui.scope_id().with(("lit", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let value = b.sample.value(bind);
                let said = if value.is_empty() { format!("{name}: {}", tr!("title_blocks.picture.blank")) } else { format!("{name}: {value}") };
                field.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &said));
                ecad_widgets::prim::author_id(&field, &format!("{PICTURE}.{key}"));
                let more = field.hovered() || field.has_focus() || self.typing == Some(key);
                ui.painter().rect_filled(r.shrink(1.0), 1.0, accent.gamma_multiply(if more { LIT_MORE } else { LIT }));
                if more {
                    let line = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, accent);
                    ui.painter().rect_stroke(r.shrink(1.0), 1.0, line, egui::StrokeKind::Inside);
                }
                if field.on_hover_text(&said).clicked() {
                    self.go = Some(key.to_string());
                }
            }
            let edge = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(sheet.ink));
            ui.painter().rect_stroke(rect, 0.0, edge, egui::StrokeKind::Inside);
        });
    }
}

/// How high a picture of the whole of `l` is when it is `width` wide.
pub(crate) fn height(l: &TitleBlockLayout, width: f32) -> f32 {
    let (w, h) = l.size;
    if w > 0.0 && h > 0.0 { width * (h / w) as f32 } else { 0.0 }
}

/// Paint the whole of `l` in `rect`, as large as fits, with what it prints on the page `sample` is of.
pub(crate) fn paint(ui: &mut egui::Ui, rect: egui::Rect, l: &TitleBlockLayout, logos: &Logos, sample: Option<&Sample>) {
    let (w, h) = (l.size.0.max(1.0) as f32, l.size.1.max(1.0) as f32);
    let k = (rect.width() / w).min(rect.height() / h);
    if !(k.is_finite() && k > 0.0) {
        return;
    }
    let block = egui::Rect::from_center_size(rect.center(), vec2(w, h) * k);
    let sheet = &ecad_model::palette::sheet::PAPER;
    ui.scope(|ui| {
        ui.set_clip_rect(block.expand(1.0).intersect(ui.clip_rect()));
        ui.painter().rect_filled(block, 0.0, ecad_widgets::color(sheet.sheet));
        canvas::paint_items(ui, canvas::View { o: block.left_bottom(), k }, l, logos, sample, true, sheet, false);
        let edge = Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(sheet.ink));
        ui.painter().rect_stroke(block, 0.0, edge, egui::StrokeKind::Inside);
    });
}

/// The part of `l` pictured, in block mm: its left edge, width and height. A revision table at the block's left end is left
/// out: none of the project's fields is in it, and the rest is drawn larger.
fn shown_part(l: &TitleBlockLayout) -> (f64, f64, f64) {
    let table = l.items.iter().find_map(|i| match i {
        BlockItem::RevTable { at, .. } if at.x < 1.0 => Some(at.right()),
        _ => None,
    });
    let clear = |x: &f64| {
        *x < l.size.0
            && l.items
                .iter()
                .filter(|i| !matches!(i, BlockItem::RevTable { .. } | BlockItem::Line { .. } | BlockItem::Shape { .. }))
                .filter_map(BlockItem::bounds)
                .all(|b| b.x >= *x - 1.0)
    };
    let left = table.filter(clear).unwrap_or(0.0);
    (left, (l.size.0 - left).max(1.0), l.size.1.max(1.0))
}

/// The page pictured: the one shown, else the first.
fn page_of(doc: &ecad_model::Document, active: Option<PageId>) -> Option<PageId> {
    active.filter(|p| doc.pages().contains_key(p)).or_else(|| doc.page_order().first().copied())
}

impl App {
    /// Read the picture again if the project or the page shown changed since, or what is typed in the boxes.
    pub(crate) fn title_block_picture(&mut self) {
        self.tb_refresh();
        let active = self.panel.active;
        let at = Some((self.library.tb.rows_head, active));
        if self.settings.title_block.read_at != at {
            let project = self.project.clone();
            let read = project.and_then(|p| {
                p.read(&mut self.cad.session, |p, _| {
                    let (d, sample) = (p.ledger.document(), sample_of(p, active, None)?);
                    Some((sample, ecad_model::document::sheet::frame_style(d, page_of(d, active)?).text()))
                })
                .ok()
            });
            let rows = &self.library.tb.rows;
            let printed = rows.iter().filter(|r| r.pages > 0).flat_map(|r| bind::keys(&r.layout).0).collect();
            let block = read.flatten().map(|(sample, id)| {
                let row = rows.iter().find(|r| r.id == id);
                let layout = (*sample.input.block.layout).clone();
                let state = State { name: row.map(|r| r.name.clone()).unwrap_or_default(), fields: BTreeMap::new(), layout };
                let unit = ecad_model::document::sheet::unit_scale(sample.input.unit);
                let draft = Draft::new(&id, sample.input.block.frame.is_builtin(), state);
                Box::new(Block { draft, sample, unit, typed: BTreeMap::new(), drawing: Drawing::default(), image: None })
            });
            let picture = &mut self.settings.title_block;
            (picture.read_at, picture.printed, picture.block) = (at, printed, block);
        }
        let Some(typed) = self.dialogs.project_props.as_ref().map(|d| d.fields.clone()) else { return };
        let Some(mut block) = self.settings.title_block.block.take() else { return };
        if block.typed != typed {
            let project = self.project.clone();
            let drawn = project.and_then(|p| {
                p.read(&mut self.cad.session, |p, _| page_of(p.ledger.document(), active).map(|page| block_drawing(p, page, &typed))).ok()
            });
            // A project that is busy is asked again in the next frame.
            if let Some(drawing) = drawn.flatten() {
                for key in bind::PROJECT_KEYS {
                    if let Some(v) = typed.get(key) {
                        block.sample.props.insert(key.to_string(), v.trim().to_string());
                    }
                }
                (block.drawing, block.typed, block.image) = (drawing, typed, None);
            }
        }
        self.settings.title_block.block = Some(block);
    }

    /// Open the pictured title block in Library ▸ Title blocks.
    pub(crate) fn open_pictured_title_block(&mut self) {
        let Some(id) = self.settings.title_block.block.as_ref().map(|b| b.draft.id.clone()) else { return };
        self.close_settings();
        self.open_title_blocks(None);
        self.tb_refresh();
        self.tb_open(&id);
    }
}
