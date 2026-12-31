//! The frames at the top of Settings ▸ Sheets: each as a small picture, and below them the settings of the one picked beside a
//! larger picture, which follows what is typed.
//!
//! The pictures are the program's own drawing of a frame ([`ecad_engine::pages::preview::frame_drawing`]). A click on one shows
//! its settings; **Use for the project** gives it to the pages that have no frame of their own, and says first how many those are.
//! A setting is written when its box is left, as one `setstyle`; the paper of a frame that has the project's sheet is the
//! project's ([`crate::settings::sheets::ProjectProps`]). What is refused stays as typed, with why.
//!
//! What the page shows of the project is read once for each change of it, and a picture is made again only when what it shows
//! changes, one in a frame.

use std::collections::BTreeMap;

use ecad_drawing_style::catalogues::frame::{CATALOGUE, PAGE_SHEET, draw_of};
use ecad_drawing_style::title_blocks::commands::{NewParams, Titleblock, TitleblockParams, TitleblockReply};
use ecad_electrical::commands::input::Said;
use ecad_electrical::styles::commands::defaults::{Setdefault, Target, call};
use ecad_electrical::styles::commands::styles::{FieldParam, Setstyle, SetstyleParams};
use ecad_electrical::styles::page::{Follow, pages_following};
use ecad_model::document::sheet::{FRAME_SHEET_FIELD, FRAME_STYLE_KEY, Margins, frame_exists, frame_spec, margins_text, parse_margins};
use ecad_model::look::FrameDraw;
use ecad_model::registry::{Level, Scope};
use ecad_model::{Document, LengthUnit, PageId, SheetSpec, StyleLayer, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::prim::{self, Button, Kind, Segmented, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, pos2, vec2};

use crate::settings::page::{named_row, names_width};
use crate::settings::sheet_edit::SheetEdit;
use crate::settings::standards_list::{box_stored, box_text, millimetres_text, typed_millimetres};
use crate::settings::style_catalogues::{self as sc, Detail, DetailAction, DetailState};
use crate::shell::app::App;

/// Stable ids (author ids). A frame's picture is `TILE.<id>`, the Reset of a setting `RESET.<key>`.
pub const TILE: &str = "ecad.frames.tile";
pub const NEW: &str = "ecad.frames.new";
pub const USE: &str = "ecad.frames.use";
pub const PICTURE: &str = "ecad.frames.picture";
pub const REACH: &str = "ecad.frames.reach";
pub const OWN_SHEET: &str = "ecad.frames.own_sheet";
pub const MARGINS: [&str; 4] = ["ecad.frames.margin.left", "ecad.frames.margin.right", "ecad.frames.margin.bottom", "ecad.frames.margin.top"];
pub const BORDER: &str = "ecad.frames.border_weight";
pub const INNER: &str = "ecad.frames.inner_weight";
pub const COLOUR: &str = "ecad.frames.line_colour";
pub const LABELS: &str = "ecad.frames.grid_labels";
pub const CENTRE_MARKS: &str = "ecad.frames.centre_marks";
pub const BLOCK: &str = "ecad.frames.block";
pub const EDIT_BLOCK: &str = "ecad.frames.title_block";
pub const RESET: &str = "ecad.frames.reset";

/// A small picture, and the larger one's highest.
const TILE_SIZE: egui::Vec2 = vec2(184.0, 104.0);
const PICTURE_MAX_H: f32 = 460.0;
/// The room of a value, and the narrowest the larger picture is beside the settings: on a narrower page it stands over them.
const VALUES_W: f32 = 304.0;
const BESIDE_W: f32 = 220.0;
/// A box, and one of the four margins.
const BOX_W: f32 = size::LABEL_COLUMN;
const MARGIN_W: f32 = 64.0;
/// The most pixels a picture is drawn with along a side.
const MOST_PX: f32 = 2048.0;

/// A frame as its small picture shows it.
#[derive(Debug, Clone)]
struct Tile {
    id: StyleRef,
    name: String,
    /// The sheet it is drawn on: its own, else the project's.
    sheet: SheetSpec,
    draw: FrameDraw,
}

/// A frame there is to pick.
#[derive(Debug, Clone, PartialEq)]
pub struct Offered {
    pub id: StyleRef,
    pub name: String,
    /// The sheet it is drawn on: its own, else the project's.
    pub sheet: SheetSpec,
}

/// The frames there are to pick, in the one order they are listed in: the ready-made ones by their paper, then one's own by their
/// paper and name. The ready-made one of the size that the project's own sheet has is the same picture again, and is there only
/// where it is `shown`, used or changed.
pub(crate) fn offered(doc: &Document, shown: Option<&StyleRef>) -> Vec<Offered> {
    let project = doc.settings().sheet();
    let mut out: Vec<Offered> =
        rows(doc, shown).into_iter().map(|r| Offered { sheet: frame_spec(doc, &r.id).unwrap_or(project), name: r.name, id: r.id }).collect();
    out.sort_by_cached_key(|f| (!f.id.is_builtin(), u64::from(f.sheet.width) * u64::from(f.sheet.height), f.name.to_lowercase()));
    out
}

/// The frames of `doc`, each with the name it has on every screen ([`name_of`]). The ready-made one that is the same picture again is
/// there as [`offered`] says.
pub(crate) fn rows(doc: &Document, shown: Option<&StyleRef>) -> Vec<ecad_model::registry::styles::Row> {
    let project = doc.settings().sheet();
    let again = |r: &ecad_model::registry::styles::Row| {
        let sized = r.id.is_builtin() && frame_spec(doc, &r.id) == Some(project);
        sized && !r.overridden && shown != Some(&r.id) && crate::title_blocks::uses(doc, &r.id).is_empty()
    };
    let named = |r: ecad_model::registry::styles::Row| ecad_model::registry::styles::Row {
        name: name_on(&r.id, &r.name, &frame_spec(doc, &r.id).unwrap_or(project)),
        ..r
    };
    ecad_model::registry::styles::rows(doc, &CATALOGUE).into_iter().filter(|r| !again(r)).map(named).collect()
}

/// The name of frame `id`, the one name it has on every screen.
pub(crate) fn name_of(doc: &Document, id: &StyleRef) -> String {
    let sheet = frame_spec(doc, id).unwrap_or(doc.settings().sheet());
    name_on(id, &ecad_model::registry::styles::name(doc, &CATALOGUE, id), &sheet)
}

/// The name of a frame made from ready-made one on `sheet`, that is not among `taken`: `A3 frame`, then with a number.
pub(crate) fn new_name(sheet: &SheetSpec, taken: &[&str]) -> String {
    let size = sheet.preset_name().map_or_else(|| sheet.size_name(), crate::settings::sheets::size_words);
    let first = tr!("settings.frames.frame_of_size", size = size.to_string());
    if taken.iter().any(|t| t.eq_ignore_ascii_case(&first)) { crate::title_blocks::copy_name(&first, taken) } else { first }
}

/// The name of frame `id` on `sheet`: a ready-made one is named by its paper and grid, one's own by its name.
fn name_on(id: &StyleRef, name: &str, sheet: &SheetSpec) -> String {
    if id.is_builtin() { crate::settings::restore::grid_words(sheet) } else { crate::text::label(name).to_string() }
}

/// The name of the frame that the project gives its pages.
pub(crate) fn projects_name(doc: &Document) -> String {
    name_of(doc, &project_frame(doc))
}

/// What the page has read of the project at one change count.
#[derive(Debug, Clone)]
struct Kept {
    /// The project, its change count and the frame shown.
    seen: (u64, u64, Option<StyleRef>),
    unit: LengthUnit,
    /// The page whose title block the pictures are filled in from.
    page: Option<PageId>,
    tiles: Vec<Tile>,
    /// The frame of the pages that have none of their own.
    project: StyleRef,
    project_sheet: SheetSpec,
    follow: Follow,
    detail: Detail,
    /// The own sheet of the frame shown, where it has one.
    own: Option<SheetSpec>,
    /// Where the frame shown is used, a sentence each.
    used: Vec<String>,
}

impl Kept {
    fn read(doc: &Document, seen: (u64, u64, Option<StyleRef>), active: Option<PageId>) -> Kept {
        let project = project_frame(doc);
        let shown = seen.2.clone().filter(|id| frame_exists(doc, id)).unwrap_or_else(|| project.clone());
        let project_sheet = doc.settings().sheet();
        let tiles = offered(doc, Some(&shown)).into_iter().map(|f| Tile { draw: draw_of(doc, &f.id), name: f.name, sheet: f.sheet, id: f.id });
        Kept {
            seen,
            unit: doc.settings().length_unit,
            page: active.filter(|p| doc.pages().contains_key(p)).or_else(|| doc.page_order().first().copied()),
            tiles: tiles.collect(),
            project,
            project_sheet,
            follow: pages_following(doc),
            own: frame_spec(doc, &shown),
            used: crate::title_blocks::uses(doc, &shown),
            detail: sc::detail(doc, &CATALOGUE, &shown),
        }
    }

    /// The name of the frame shown.
    fn name(&self) -> &str {
        self.tiles.iter().find(|x| x.id == self.detail.id).map_or("", |x| x.name.as_str())
    }

    fn is_project(&self) -> bool {
        self.detail.id == self.project
    }

    /// The stored text of field `key`.
    fn stored(&self, key: &str) -> &str {
        self.detail.fields.iter().find(|f| f.key == key).map_or("", |f| f.current.as_str())
    }

    fn margins(&self) -> Margins {
        parse_margins(self.stored("margins")).unwrap_or_default()
    }

    /// What box `id` shows of the project.
    fn box_of(&self, id: &str) -> String {
        if let Some(i) = MARGINS.iter().position(|m| *m == id) {
            let m = self.margins();
            return millimetres_text([m.left, m.right, m.bottom, m.top].get(i).copied().unwrap_or_default(), self.unit);
        }
        let stored = self.stored(field_of(id));
        if id == COLOUR {
            return box_text(field_of(id), stored);
        }
        // Weights of lines are in millimetres in every project.
        stored.parse().map_or_else(|_| stored.to_string(), |mm| millimetres_text(mm, LengthUnit::Millimetre))
    }

    /// The field box `id` sets and the text it is written as, with `typed` in the box.
    fn value_of(&self, id: &str, typed: &str) -> (&'static str, String) {
        let mm = |unit| typed_millimetres(typed, unit).0;
        if let Some(i) = MARGINS.iter().position(|m| *m == id) {
            let mut m = self.margins();
            // No length goes on as typed, to be refused.
            let Some(v) = mm(self.unit) else { return ("margins", typed.trim().to_string()) };
            if let Some(side) = [&mut m.left, &mut m.right, &mut m.bottom, &mut m.top].into_iter().nth(i) {
                *side = v;
            }
            return ("margins", margins_text(&m));
        }
        let key = field_of(id);
        if id == COLOUR {
            return (key, box_stored(key, typed));
        }
        (key, mm(LengthUnit::Millimetre).map_or_else(|| typed.trim().to_string(), |v| v.to_string()))
    }
}

/// The field a box sets by itself.
fn field_of(id: &str) -> &'static str {
    match id {
        BORDER => "border_weight",
        INNER => "inner_weight",
        COLOUR => "line_colour",
        _ => "margins",
    }
}

/// The frame of the pages that have none of their own: the project's choice, else the standard's, else the built-in one.
pub(crate) fn project_frame(doc: &Document) -> StyleRef {
    let chosen = ecad_drawing_style::REGISTRY.find(FRAME_STYLE_KEY).map(|e| ecad_model::registry::resolve(doc, e, Scope::project()).text());
    let builtin = || StyleRef::Builtin(CATALOGUE.builtins.first().map_or("", |b| b.id).to_string());
    chosen.and_then(|t| StyleRef::parse(&t)).filter(|id| frame_exists(doc, id)).unwrap_or_else(builtin)
}

/// What a picture shows: the frame, its look and its sheet, the project's change count, and the pixels it has.
type Shows = (StyleRef, FrameDraw, SheetSpec, u64, [u32; 2], ecad_model::palette::Color);

/// A picture of a frame, kept until what it shows changes.
#[derive(Default)]
struct Picture {
    shows: Option<Shows>,
    texture: Option<egui::TextureHandle>,
}

impl Picture {
    /// Paint `tile` in the middle of `room`, as large as it goes.
    fn paint(&mut self, t: &mut App, ui: &egui::Ui, room: Rect, tile: &Tile, page: Option<PageId>, may_draw: &mut bool) {
        let (w, h) = (tile.sheet.width.max(1) as f32, tile.sheet.height.max(1) as f32);
        let at = Rect::from_center_size(room.center(), vec2(w, h) * (room.width() / w).min(room.height() / h));
        let px = |side: f32| (side * ui.ctx().pixels_per_point()).round().clamp(16.0, MOST_PX) as u32;
        let count = t.change_count();
        let paper = paper(t);
        let shows = (tile.id.clone(), tile.draw.clone(), tile.sheet, count, [px(at.width()), px(at.height())], paper);
        if self.shows.as_ref() != Some(&shows) {
            // A project that is busy is asked again in the next frame.
            if std::mem::take(may_draw)
                && let Some(made) = page.map_or(Some(None), |page| image(t, page, &shows))
            {
                match (made, &mut self.texture) {
                    (Some(image), Some(texture)) => texture.set(image, egui::TextureOptions::LINEAR),
                    (Some(image), none) => *none = Some(ui.ctx().load_texture(PICTURE, image, egui::TextureOptions::LINEAR)),
                    (None, texture) => *texture = None,
                }
                self.shows = Some(shows);
            }
            ui.ctx().request_repaint();
        }
        match &self.texture {
            Some(texture) => {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                ui.painter().image(texture.id(), at, whole, ecad_widgets::style::NO_TINT);
            }
            None => {
                ui.painter().rect_filled(at, 0.0, ecad_widgets::color(paper));
            }
        }
    }
}

/// The colour of the paper the project is shown on.
fn paper(t: &mut App) -> ecad_model::palette::Color {
    let read = t.project.clone().and_then(|p| p.read(&mut t.cad.session, |p, _| p.display.sheet.sheet).ok());
    read.unwrap_or(ecad_model::palette::sheet::PAPER.sheet)
}

/// The picture of what is shown, filled in from `page`; none in it where it cannot be drawn, and none at all while the project is
/// busy.
fn image(t: &mut App, page: PageId, (id, draw, sheet, _, px, paper): &Shows) -> Option<Option<egui::ColorImage>> {
    use ecad_engine::pages::preview::{frame_drawing, rasterise, sheet_view};
    let p = t.project.clone()?;
    let read = p.read(&mut t.cad.session, |p, _| {
        let unit = p.ledger.document().settings().length_unit;
        (frame_drawing(p, page, id, draw.clone(), *sheet), sheet_view(sheet, unit))
    });
    let (drawing, view) = read.ok()?;
    let made = rasterise(&drawing, view, px[0], px[1], [paper.r, paper.g, paper.b], 96.0 / 25.4).ok();
    Some(made.map(|m| egui::ColorImage::from_rgba_premultiplied([m.width as usize, m.height as usize], &m.rgba)))
}

/// The part's state.
#[derive(Default)]
pub struct FramesView {
    /// The frame picked; none for the project's.
    shown: Option<StyleRef>,
    kept: Option<Kept>,
    /// What is typed in a box and not written, by the box's id.
    typed: BTreeMap<&'static str, String>,
    /// The own sheet of the frame shown as typed, until it is written.
    sheet: Option<SheetEdit>,
    /// The boxes whose text was refused, with why.
    refused: BTreeMap<&'static str, String>,
    /// The box whose text was just sent.
    sent: Option<&'static str>,
    error: Option<String>,
    /// The name being typed, the frame to take the place of one deleted, and the level that is written.
    foot: DetailState,
    small: BTreeMap<StyleRef, Picture>,
    large: Picture,
}

impl std::fmt::Debug for FramesView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FramesView").field("shown", &self.shown).field("typed", &self.typed).finish_non_exhaustive()
    }
}

impl FramesView {
    /// Let go of what is typed for the frame shown.
    fn forget(&mut self) {
        self.typed.clear();
        self.refused.clear();
        (self.sheet, self.error) = (None, None);
        let at_standard = self.foot.at_standard;
        self.foot = DetailState::default();
        self.foot.at_standard = at_standard;
    }

    /// The level a change is written at.
    fn level(&self, d: &Detail) -> StyleLayer {
        if self.foot.at_standard && d.has_standard { StyleLayer::Standard } else { StyleLayer::Project }
    }

    /// The frame shown as its boxes have it now.
    fn as_typed(&self, k: &Kept, project_sheet: SheetSpec) -> Option<Tile> {
        let mut tile = k.tiles.iter().find(|x| x.id == k.detail.id)?.clone();
        for (id, typed) in &self.typed {
            let (key, value) = k.value_of(id, typed);
            let weight = || value.parse::<f64>().ok().filter(|v| (0.13..=2.11).contains(v)).map(|v| (v * 100.0).round() as u16);
            match key {
                "border_weight" => tile.draw.border = weight().unwrap_or(tile.draw.border),
                "inner_weight" => tile.draw.inner = weight().unwrap_or(tile.draw.inner),
                "line_colour" => tile.draw.colour = value,
                _ => {
                    // Several margins may be typed: each is put in by itself.
                    if let (Some(m), Some(i)) = (parse_margins(&value), MARGINS.iter().position(|b| b == id)) {
                        let d = &mut tile.draw.margins;
                        match i {
                            0 => d.left = m.left,
                            1 => d.right = m.right,
                            2 => d.bottom = m.bottom,
                            _ => d.top = m.top,
                        }
                    }
                }
            }
        }
        tile.sheet = match (&self.sheet, k.own) {
            (Some(typed), Some(own)) => typed.sheet().unwrap_or(own),
            (None, Some(own)) => own,
            (_, None) => project_sheet,
        };
        Some(tile)
    }
}

/// Write field `key` of the frame shown at the level picked; none puts back what is under that level. The refusal, if there is one.
fn write(t: &mut App, level: StyleLayer, d: &Detail, key: &str, value: Option<&str>) -> Option<String> {
    let fields = BTreeMap::from([(key.to_string(), value.map(FieldParam::of_text))]);
    t.run_typed::<Setstyle>(&SetstyleParams { layer: Some(Said(level)), fields: Some(fields), ..sc::setstyle(&CATALOGUE, d) })
}

/// Write what is typed and was not refused: the page goes away, or another frame is picked. What is refused is said at the
/// command line.
pub(crate) fn leave(t: &mut App) {
    let v = &mut t.settings.frames;
    let (typed, sheet, refused) = (std::mem::take(&mut v.typed), v.sheet.take(), std::mem::take(&mut v.refused));
    let kept = v.kept.clone();
    v.forget();
    let Some(k) = kept.filter(|k| k.seen.0 == t.seen.project_serial) else { return };
    if !t.project_open() || !t.writable() {
        return;
    }
    let level = t.settings.frames.level(&k.detail);
    let mut out: BTreeMap<&'static str, String> = BTreeMap::new();
    let mut k = k;
    for (id, text) in typed.into_iter().filter(|(id, text)| !refused.contains_key(id) && *text != k.box_of(id)).collect::<Vec<_>>() {
        let (key, value) = k.value_of(id, &text);
        // The next margin is put in beside this one.
        if let Some(f) = k.detail.fields.iter_mut().find(|f| f.key == key) {
            f.current.clone_from(&value);
        }
        out.insert(key, value);
    }
    if let (Some(typed), Some(own)) = (sheet, k.own)
        && let Ok(sheet) = typed.sheet()
        && sheet != own
    {
        out.insert(FRAME_SHEET_FIELD, sheet.text());
    }
    for (key, value) in out {
        if let Some(why) = write(t, level, &k.detail, key, Some(&value)) {
            t.cad.session.echo(why);
        }
    }
}

/// Draw the frames and the settings of the one picked.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let mut v = std::mem::take(&mut t.settings.frames);
    sync(t, &mut v);
    if let Some(k) = v.kept.clone() {
        let mut may_draw = true;
        let on = t.writable();
        let mut act = buttons(ui, &k, on);
        let picked = gallery(t, ui, &mut v, &k, &mut may_draw);
        // The room of a section: what follows is of the frame picked.
        ui.add_space(2.0 * space::L);
        let project_sheet = t.dialogs.project_props.as_ref().and_then(|d| d.paper.sheet().ok()).unwrap_or(k.project_sheet);
        let names = names_width(ui);
        about(ui, &k);
        let left = names + space::M + VALUES_W;
        if ui.available_width() - left - space::L >= BESIDE_W {
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(left);
                    settings(t, ui, &mut v, &k, names, on, &mut act);
                });
                ui.add_space(space::L);
                ui.vertical(|ui| large(t, ui, &mut v, &k, project_sheet, &mut may_draw));
            });
        } else {
            large(t, ui, &mut v, &k, project_sheet, &mut may_draw);
            ui.add_space(space::S);
            settings(t, ui, &mut v, &k, names, on, &mut act);
        }
        t.settings.frames = v;
        if let Some(id) = picked {
            leave(t);
            t.settings.frames.shown = Some(id);
        }
        run(t, &k, act);
    } else {
        t.settings.frames = v;
    }
}

/// Read what the page shows, once for each change of the project and each frame picked.
fn sync(t: &mut App, v: &mut FramesView) {
    let (serial, count) = (t.seen.project_serial, t.change_count());
    if v.kept.as_ref().is_some_and(|k| k.seen.0 != serial) {
        *v = FramesView::default();
    }
    if v.kept.as_ref().is_some_and(|k| k.seen == (serial, count, v.shown.clone())) {
        return;
    }
    let Some(p) = t.project.clone() else { return };
    let seen = (serial, count, v.shown.clone());
    if let Ok(k) = p.read(&mut t.cad.session, |p, _| Kept::read(p.ledger.document(), seen, p.active_page())) {
        // The frame shown was deleted, or taken back by an undo.
        if v.kept.as_ref().is_some_and(|was| was.detail.id != k.detail.id) {
            v.forget();
        }
        v.small.retain(|id, _| k.tiles.iter().any(|x| x.id == *id));
        v.kept = Some(k);
    }
}

/// What is asked for, done once the page is drawn.
enum Act {
    Use,
    New,
    EditBlock,
    Lines(Vec<DetailAction>),
}

/// The small pictures; the one clicked.
fn gallery(t: &mut App, ui: &mut egui::Ui, v: &mut FramesView, k: &Kept, may_draw: &mut bool) -> Option<StyleRef> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::S, space::S);
        for tile in &k.tiles {
            let on = tile.id == k.detail.id;
            // The name of a ready-made one is its paper and grid.
            let ready = tile.id.is_builtin();
            let grid = if ready { tr!("settings.frames.ready_made").to_string() } else { crate::settings::restore::grid_words(&tile.sheet) };
            let id = format!("{TILE}.{}", tile.id.text());
            let picture = v.small.entry(tile.id.clone()).or_default();
            let paint = |ui: &mut egui::Ui, at: Rect| {
                picture.paint(t, ui, at, tile, k.page, may_draw);
                if tile.id == k.project {
                    // In a part of its own: the row of pictures goes on after the tile.
                    let layout = egui::Layout::top_down(egui::Align::Min);
                    let mut over = ui.new_child(egui::UiBuilder::new().id_salt(&id).max_rect(at).layout(layout));
                    // On a ground of its own: the paper under it is white in every theme.
                    let ground = ecad_widgets::color(ecad_widgets::SHELL.raised);
                    let mark = egui::Frame::new().fill(ground).corner_radius(ecad_widgets::tokens::radius::ROW);
                    mark.show(&mut over, |ui| prim::badge(ui, tr!("connectors.builder.this_project"), Tone::Ok));
                }
            };
            let r = crate::title_blocks::list::picture_tile(ui, TILE_SIZE, (&tile.name, Some(&grid)), on, &id, paint);
            if r.clicked() && !on {
                picked = Some(tile.id.clone());
            }
        }
    });
    picked
}

/// The heading over the pictures with **Use for the project** and **New from this** at its right, and under it what the frames are
/// and what the one picked reaches.
fn buttons(ui: &mut egui::Ui, k: &Kept, on: bool) -> Option<Act> {
    let mut act = None;
    ui.horizontal(|ui| {
        prim::body(ui, tr!("settings.frames.frame_and_sheet"), false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = ui.add_enabled(on, Button::new(tr!("settings.frames.new_from_this")).small());
            prim::author_id(&r, NEW);
            if r.clicked() {
                act = Some(Act::New);
            }
            if !k.is_project() {
                let r = ui.add_enabled(on, Button::new(tr!("title_blocks.list.use_for_this_project")).kind(Kind::Primary).small());
                prim::author_id(&r, USE);
                if r.clicked() {
                    act = Some(Act::Use);
                }
            }
        });
    });
    let what = tr!("settings.frames.what");
    if k.is_project() {
        prim::note(ui, &format!("{what} {}", tr!("settings.frames.is_the_projects")), Tone::Neutral);
    } else {
        prim::note(ui, what, Tone::Neutral);
        let mut words = tr!("settings.frames.use_reaches", n = k.follow.frame as u64);
        if k.follow.own_frame > 0 {
            words = format!("{words} {}", tr!("settings.frames.use_leaves", n = k.follow.own_frame as u64));
        }
        prim::author_id(&prim::note(ui, &words, Tone::Neutral), REACH);
    }
    act
}

/// The larger picture, as the boxes have the frame now.
fn large(t: &mut App, ui: &mut egui::Ui, v: &mut FramesView, k: &Kept, project_sheet: SheetSpec, may_draw: &mut bool) {
    let Some(tile) = v.as_typed(k, project_sheet) else { return };
    let ratio = tile.sheet.height as f32 / tile.sheet.width.max(1) as f32;
    let width = ui.available_width();
    let (room, r) = ui.allocate_exact_size(vec2(width, (width * ratio).min(PICTURE_MAX_H)), egui::Sense::hover());
    let words = tr!("settings.frames.picture_of", name = tile.name.clone());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &words));
    prim::author_id(&r, PICTURE);
    if ui.is_rect_visible(room) {
        // It follows what is typed at once; the small ones wait for the next frame.
        let mut now = true;
        v.large.paint(t, ui, room, &tile, k.page, &mut now);
        *may_draw &= now;
    }
}

/// What the settings are of, and where that frame is used.
fn about(ui: &mut egui::Ui, k: &Kept) {
    prim::heading(ui, &tr!("settings.frames.layout_of", name = k.name().to_string()));
    let used = || format!("{} {}", k.used.join(" "), tr!("settings.frames.change_draws_them_again"));
    let reach = if k.used.is_empty() { tr!("settings.frames.not_used").to_string() } else { used() };
    let r = prim::note(ui, &reach, Tone::Neutral);
    if k.is_project() {
        prim::author_id(&r, REACH);
    }
    ui.add_space(space::XS);
}

/// The settings of the frame shown.
fn settings(t: &mut App, ui: &mut egui::Ui, v: &mut FramesView, k: &Kept, names: f32, on: bool, act: &mut Option<Act>) {
    let d = &k.detail;
    if d.has_standard {
        sc::level_row(ui, d, &mut v.foot, on);
    }
    ui.add_space(space::XS);
    // What is written: a field, and its text or none to put back what is under it.
    let mut set: Option<(&'static str, Option<String>)> = None;
    ui.add_enabled_ui(on, |ui| {
        let mut own = usize::from(k.own.is_some());
        named_row(ui, tr!("inspector.page.sheet"), names, |ui| {
            let words = [tr!("title_blocks.new.the_projects"), tr!("settings.frames.own_sheet")];
            if Segmented::new(&mut own, &words).name(OWN_SHEET).show(ui).clicked.is_some() && (own == 1) != k.own.is_some() {
                set = Some((FRAME_SHEET_FIELD, Some(if own == 1 { k.project_sheet.text() } else { PAGE_SHEET.to_string() })));
            }
        });
        match k.own {
            Some(stored) => own_sheet(ui, v, k, names, stored, &mut set),
            None => {
                if let Some(d) = t.dialogs.project_props.as_mut() {
                    d.sheet_rows(ui, names);
                    prim::note(ui, &tr!("settings.frames.sheet_reaches", n = k.follow.sheet as u64), Tone::Neutral);
                }
            }
        }
        ui.add_space(space::XS);
        let sides = [
            tr!("title_blocks.inspector.left"),
            tr!("inspector.layout_tab.right"),
            tr!("title_blocks.inspector.bottom"),
            tr!("title_blocks.inspector.top"),
        ];
        named_row(ui, tr!("title_blocks.frame_popover.margins"), names, |ui| {
            for (id, side) in MARGINS.into_iter().zip(sides) {
                ui.vertical(|ui| {
                    prim::caption(ui, side);
                    typed_box(ui, v, k, id, side, ("", MARGIN_W), &mut set);
                });
            }
            reset(ui, v, d, "margins", &mut set);
        });
        for id in MARGINS {
            refusal(ui, v, id);
        }
        for (id, name) in
            [(BORDER, tr!("settings.frames.border_line")), (INNER, tr!("settings.frames.inner_lines")), (COLOUR, tr!("cables.list.colour"))]
        {
            named_row(ui, name, names, |ui| {
                // With no colour of their own the lines print in the ink of the drawing.
                let hint = if id == COLOUR { tr!("publish.black") } else { "" };
                typed_box(ui, v, k, id, name, (hint, BOX_W), &mut set);
                reset(ui, v, d, field_of(id), &mut set);
            });
            refusal(ui, v, id);
        }
        for (id, key, name) in [
            (LABELS, "grid_labels", tr!("title_blocks.frame_popover.labels_on_all_sides")),
            (CENTRE_MARKS, "centre_marks", tr!("title_blocks.frame_popover.centre_marks")),
        ] {
            named_row(ui, name, names, |ui| {
                let mut yes = ecad_model::naming::words::flag(k.stored(key)) != Some(false);
                if Toggle::new(&mut yes, name).author_id(id).show(ui).changed() {
                    set = Some((key, Some(ecad_model::naming::words::flag_word(yes).to_string())));
                }
                reset(ui, v, d, key, &mut set);
            });
        }
        // A frame of one's own has its block in the corner.
        if d.id.is_builtin() {
            use ecad_model::Word as _;
            use ecad_model::objects::styles::frame::BlockAt;
            named_row(ui, tr!("frames.block_position"), names, |ui| {
                let of = [BlockAt::BottomFull, BlockAt::BottomRight];
                let mut at = of.iter().position(|b| b.word() == k.stored("block")).unwrap_or(0);
                let words = [tr!("settings.frames.block_full"), tr!("panels.views.bottom_right")];
                if Select::new(&mut at, &words, tr!("frames.block_position")).author_id(BLOCK).width(BOX_W * 1.5).show(ui).changed() {
                    set = of.get(at).map(|b| ("block", Some(b.word().to_string())));
                }
                reset(ui, v, d, "block", &mut set);
            });
        }
    });
    named_row(ui, tr!("inspector.page.title_block"), names, |ui| {
        let r = ui.add(Button::new(tr!("settings.standards.edit_in_library")).small());
        prim::author_id(&r, EDIT_BLOCK);
        if r.clicked() {
            *act = Some(Act::EditBlock);
        }
    });
    if let Some((key, value)) = set {
        let why = write(t, v.level(d), d, key, value.as_deref());
        // The boxes of what was written let go of their text.
        let of_key = |id: &'static str| field_of(id) == key;
        match why {
            None => {
                let written: Vec<&'static str> = v.typed.keys().copied().filter(|id| of_key(id)).collect();
                for id in written {
                    // A margin that was refused stays as typed when another is written.
                    if !v.refused.contains_key(id) || v.sent == Some(id) {
                        v.typed.remove(id);
                        v.refused.remove(id);
                    }
                }
                if key == FRAME_SHEET_FIELD {
                    v.sheet = None;
                }
                v.error = None;
            }
            Some(why) => match v.sent {
                Some(id) => {
                    v.refused.insert(id, why);
                }
                None => v.error = Some(why),
            },
        }
        v.sent = None;
    }
    if let Some(why) = &v.error {
        prim::note(ui, why, Tone::Error);
    }
    // A ready-made frame is not renamed or deleted.
    if d.id.is_builtin() {
        return;
    }
    ui.add_space(space::S);
    let others: Vec<(String, String)> = k.tiles.iter().filter(|x| x.id != d.id).map(|x| (x.id.text(), x.name.clone())).collect();
    // The question names where it is used in the words of the page.
    let used = Detail { users: (k.used.len(), k.used.join(" ")), ..d.clone() };
    let lines = sc::foot(ui, &CATALOGUE, &used, &mut v.foot, on, &others);
    if !lines.is_empty() {
        *act = Some(Act::Lines(lines));
    }
}

/// The rows of the frame's own sheet, written when one is left.
fn own_sheet(ui: &mut egui::Ui, v: &mut FramesView, k: &Kept, names: f32, stored: SheetSpec, set: &mut Option<(&'static str, Option<String>)>) {
    let as_stored = SheetEdit::of(&stored, k.unit);
    let mut edit = v.sheet.take().unwrap_or_else(|| as_stored.clone());
    let left = edit.show(ui, names);
    if left && ecad_widgets::keys::take_escape(ui.ctx()) {
        return;
    }
    match edit.sheet() {
        Err(why) => {
            prim::note(ui, &why.to_string(), Tone::Error);
        }
        Ok(sheet) if sheet != stored => {
            prim::note(ui, tr!("settings.sheets.changing_the_grid_changes_reference_texts"), Tone::Warning);
            if left {
                *set = Some((FRAME_SHEET_FIELD, Some(sheet.text())));
            }
        }
        Ok(_) => {}
    }
    v.sheet = (edit != as_stored).then_some(edit);
}

/// The box `id`: written when it is left, put back by Esc.
fn typed_box(
    ui: &mut egui::Ui, v: &mut FramesView, k: &Kept, id: &'static str, name: &str, (hint, width): (&str, f32),
    set: &mut Option<(&'static str, Option<String>)>,
) {
    let stored = k.box_of(id);
    let mut text = v.typed.get(id).cloned().unwrap_or_else(|| stored.clone());
    let r = TextEntry::new(&mut text, name).author_id(id).id(egui::Id::unique(id)).placeholder(hint).width(width).show(ui);
    if r.changed() {
        v.refused.remove(id);
        v.typed.insert(id, text.clone());
    }
    if !r.lost_focus() {
        return;
    }
    if ecad_widgets::keys::take_escape(ui.ctx()) || text.trim() == stored {
        v.typed.remove(id);
        v.refused.remove(id);
    } else if !v.refused.contains_key(id) {
        let (key, value) = k.value_of(id, &text);
        if value == k.stored(key) {
            v.typed.remove(id);
        } else {
            *set = Some((key, Some(value)));
            v.sent = Some(id);
        }
    }
}

/// Why what is typed in box `id` was refused.
fn refusal(ui: &mut egui::Ui, v: &FramesView, id: &str) {
    if let Some(why) = v.refused.get(id) {
        prim::note(ui, why, Tone::Error);
    }
}

/// **Reset**, where the level that is written has a value of its own that is not the built-in one.
fn reset(ui: &mut egui::Ui, v: &mut FramesView, d: &Detail, key: &'static str, set: &mut Option<(&'static str, Option<String>)>) {
    let Some(f) = d.fields.iter().find(|f| f.key == key) else { return };
    let at = if v.level(d) == StyleLayer::Standard { &f.standard } else { &f.project };
    if at.as_ref().is_none_or(|v| *v == f.stored_builtin && f.standard.is_none()) {
        return;
    }
    let r = ui.add(Button::new(tr!("inspector.reset")).kind(Kind::Quiet).small());
    prim::author_id(&r, &format!("{RESET}.{key}"));
    if r.clicked() {
        *set = Some((key, None));
    }
}

/// Do what was asked for.
fn run(t: &mut App, k: &Kept, act: Option<Act>) {
    let id = k.detail.id.text();
    let why = match act {
        None => return,
        Some(Act::Use) => t.run_typed::<Setdefault>(&call(FRAME_STYLE_KEY, Level::Project, Target::Project, Some(&id))),
        Some(Act::New) => {
            leave(t);
            let taken: Vec<&str> = k.tiles.iter().map(|x| x.name.as_str()).collect();
            let on = k.own.unwrap_or(k.project_sheet);
            let name = if k.detail.id.is_builtin() { new_name(&on, &taken) } else { crate::title_blocks::copy_name(k.name(), &taken) };
            let sheet = on.text();
            let new = NewParams { from: Some(id), sheet: Some(sheet), name: Some(name), ..NewParams::default() };
            match t.call::<Titleblock>(TitleblockParams { new: Some(new), ..TitleblockParams::default() }) {
                Ok(TitleblockReply::New { id, .. }) => {
                    t.settings.frames.shown = StyleRef::parse(&id);
                    None
                }
                Ok(TitleblockReply::Frame(_)) => None,
                Err(why) => Some(why.to_string()),
            }
        }
        Some(Act::EditBlock) => {
            t.open_title_blocks(None);
            t.tb_refresh();
            t.tb_open(&id);
            None
        }
        Some(Act::Lines(lines)) => lines
            .into_iter()
            .filter_map(|DetailAction::Run(line)| match line {
                Ok(line) => t.run_line(&line),
                Err(why) => Some(why.to_string()),
            })
            .last(),
    };
    t.settings.frames.error = why;
}
