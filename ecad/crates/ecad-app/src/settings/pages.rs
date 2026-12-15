//! Settings ▸ Pages and sheets: the page type
//! table, the selected type's right panel, and the project sheet and numbering settings in one
//! folded section under the table.
//!
//! Every control writes one `setstyle {catalogue: "page", …}`: one transaction, one `u`. Read only
//! (a revision open, writes off, an agent writing) disables every control.
//!
//! # Update map
//! The table is read from the project into [`Snapshot`] on first show and again only when the
//! ledger's head moves (any commit or undo while Settings is open); nothing is read per frame
//! beyond the head.

use ecad_electrical::styles::commands::styles::{Deletestyle, DeletestyleParams, FieldParam, Promote, PromoteParams, Setstyle, SetstyleParams};
use ecad_electrical::styles::page::{self as ptype};
use ecad_model::document::sheet::{GridLabels, PRESETS, SheetSpec};
use ecad_model::objects::styles::page::Holds;
use ecad_model::{PageId, StyleRef};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Rect, Sense, pos2, vec2};

use crate::shell::app::App;
use crate::shell::bar;

/// The network thumbnail's nodes, and the panel thumbnail's door.
const NODE: f32 = 5.0;
const PANEL_DOOR: egui::Vec2 = egui::vec2(4.0, 3.0);
/// A section's fold chevron.
const CHEVRON: f32 = 10.0;
/// The widest the sheet, title block and zones choices grow in the table.
const SHEET_W: f32 = 132.0;
const TITLE_BLOCK_W: f32 = 120.0;
const ZONES_W: f32 = 48.0;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const TABLE: &str = "ecad.settings.pages.table";
pub const ADD: &str = "ecad.settings.pages.add";
pub const PROJECT: &str = "ecad.settings.pages.project";
/// The header line.
pub(crate) const ABOUT: &str = "Each page type brings its own sheet. + Page asks which type and adds the page after the one you are on.";
/// Under the table.
pub(crate) const LIBRARY_NOTE: &str = "Frames and title blocks are made in Library ▸ Title blocks.";
/// Under Position in the right panel.
pub(crate) const NUMBERS_NOTE: &str = "Pages are numbered by folder: set a folder's start number in the Book.";
/// The right panel's Checks and references switch (its stable id), and what it means.
pub(crate) const CHECKS: &str = "ecad.settings.pages.checks";
pub(crate) const CHECKS_NOTE: &str = "Off: pages of this type get no electrical checks, no cross-references and no device or wire numbering. Plain uses it for imported drawings and notes.";
/// Row height and thumbnail size.
pub const ROW_H: f32 = 58.0;
pub(crate) const THUMB: egui::Vec2 = vec2(52.0, 36.0);
/// The right panel's width.
pub(crate) const PANEL_W: f32 = 400.0;
/// The least the right panel is, in a window too narrow for the table beside the full panel.
const PANEL_MIN_W: f32 = 340.0;

/// One page type as the table shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRow {
    pub id: StyleRef,
    pub name: String,
    pub subtitle: &'static str,
    pub own: bool,
    pub overridden: bool,
    /// The type's own sheet, `None` for the project's.
    pub sheet: Option<SheetSpec>,
    /// The sheet its pages are drawn on.
    pub shown: SheetSpec,
    /// The frame style whose block the type borrows; `None`: its frame's own.
    pub title_block: Option<StyleRef>,
    pub frame: Option<StyleRef>,
    pub zones: bool,
    /// Checks and references.
    pub checks: bool,
    /// Which generated kinds it holds (hidden; picks an own type's thumbnail).
    pub holds: Holds,
    pub pages: usize,
    /// One page of this type, for Settings' preview (none: the sheet alone).
    pub first: Option<PageId>,
}

/// What the screen shows, read at one ledger head.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub head: u64,
    pub rows: Vec<TypeRow>,
    pub project_sheet: SheetSpec,
    /// The frame styles, for the Frame style drop-down.
    pub frames: Vec<(StyleRef, String)>,
}

/// The screen's own state, kept while Settings is closed.
#[derive(Debug, Default)]
pub struct PagesView {
    pub selected: Option<StyleRef>,
    pub snapshot: Option<Snapshot>,
    /// The project sheet and numbering, folded by default.
    pub project_open: bool,
    /// The name field's text and whose it is.
    name: Option<(StyleRef, String)>,
    /// The Other… sheet field.
    other: Option<(StyleRef, String)>,
    pub error: Option<String>,
}

/// `A3 landscape`, `600×400 landscape`.
pub(crate) fn sheet_words(s: &SheetSpec) -> String {
    match s.preset_name() {
        Some(n) => tr!("settings.pages.n_landscape", n = n.to_string()),
        None => tr!("settings.pages.width_height_landscape", width = s.width.to_string(), height = s.height.to_string()),
    }
}

/// `A–F × 1–8`: the zone grid of a sheet.
pub(crate) fn zone_words(s: &SheetSpec) -> String {
    let label = |l: GridLabels, n: u32| l.label(n);
    format!(
        "{}–{} × {}–{}",
        label(s.row_labels, 1),
        label(s.row_labels, s.rows.max(1)),
        label(s.column_labels, 1),
        label(s.column_labels, s.columns.max(1))
    )
}

/// `A3 standard`: a title block layout's name on a sheet.
pub(crate) fn title_block_words(s: &SheetSpec) -> String {
    tr!("settings.pages.size_standard", size = s.preset_name().map_or_else(|| format!("{}×{}", s.width, s.height), str::to_string))
}

/// Read the table from the project.
pub fn read(t: &mut App) -> Option<Snapshot> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let counts = ptype::counts(doc);
        let project_sheet = if doc.settings().sheet().check().is_ok() { doc.settings().sheet() } else { SheetSpec::default() };
        let rows = ptype::ordered(doc)
            .into_iter()
            .map(|r| {
                let look = ptype::draw_of(doc, &r.id);
                TypeRow {
                    subtitle: ptype::subtitle(&r.id),
                    own: r.layer != ecad_model::registry::styles::Layer::Builtin,
                    overridden: r.overridden,
                    shown: look.sheet.unwrap_or(project_sheet),
                    sheet: look.sheet,
                    title_block: look.title_block.clone(),
                    frame: look.frame,
                    zones: look.zones,
                    checks: look.checks,
                    holds: look.holds,
                    pages: counts.get(&r.id).copied().unwrap_or(0),
                    first: None,
                    name: r.name,
                    id: r.id,
                }
            })
            .collect();
        let frames =
            ecad_model::registry::styles::rows(doc, &ecad_drawing_style::catalogues::frame::CATALOGUE).into_iter().map(|r| (r.id, r.name)).collect();
        Snapshot { head: p.ledger.head(), rows, project_sheet, frames }
    })
    .ok()
}

fn head(t: &mut App) -> Option<u64> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).ok()
}

/// Paint a type's thumbnail glyph: lines for front, the schematic glyph, nodes
/// for network, a tree for single-line, plate and door for panel, a ruled table for report. An own
/// type takes the glyph of what it holds.
pub(crate) fn thumbnail(p: &egui::Painter, r: Rect, id: &StyleRef, holds: Holds) {
    let (paper, ink) =
        (ecad_widgets::color(ecad_model::palette::sheet::THUMBNAIL_PAPER), ecad_widgets::color(ecad_model::palette::sheet::THUMBNAIL_INK));
    p.rect_filled(r, 2.0, paper);
    let st = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
    let i = r.shrink2(vec2(r.width() * 0.12, r.height() * 0.16));
    let word = match id {
        StyleRef::Builtin(w) => w.as_str(),
        StyleRef::Own(_) => match holds {
            Holds::Front => "front",
            Holds::Report => "report",
            Holds::None => "schematic",
        },
    };
    let lx = |f: f32| i.left() + i.width() * f;
    let ly = |f: f32| i.top() + i.height() * f;
    match word {
        "front" => {
            for (k, w) in [(0.15, 0.7), (0.35, 0.9), (0.5, 0.6), (0.65, 0.8)] {
                p.hline(lx(0.05)..=lx(0.05 + w), ly(k), st);
            }
        }
        "network" => {
            let a = pos2(lx(0.1), ly(0.5));
            let b = pos2(lx(0.45), ly(0.5));
            p.rect_stroke(Rect::from_center_size(a, egui::Vec2::splat(NODE)), 0.0, st, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(b, egui::Vec2::splat(NODE)), 0.0, st, egui::StrokeKind::Middle);
            p.line_segment([a + vec2(NODE / 2.0, 0.0), b - vec2(NODE / 2.0, 0.0)], st);
            for y in [0.15, 0.85] {
                let c = pos2(lx(0.85), ly(y));
                p.rect_stroke(Rect::from_center_size(c, egui::Vec2::splat(NODE)), 0.0, st, egui::StrokeKind::Middle);
                p.line_segment([b + vec2(NODE / 2.0, 0.0), c - vec2(NODE / 2.0, 0.0)], st);
            }
        }
        "singleline" => {
            p.vline(lx(0.5), ly(0.0)..=ly(0.4), st);
            p.hline(lx(0.15)..=lx(0.85), ly(0.4), st);
            for x in [0.15, 0.5, 0.85] {
                p.vline(lx(x), ly(0.4)..=ly(0.85), st);
                p.circle_stroke(pos2(lx(x), ly(0.92)), 2.0, st);
            }
        }
        "panel" => {
            p.rect_stroke(Rect::from_min_max(pos2(lx(0.0), ly(0.0)), pos2(lx(0.42), ly(1.0))), 0.0, st, egui::StrokeKind::Middle);
            for k in [0.25, 0.5, 0.75] {
                p.hline(lx(0.05)..=lx(0.37), ly(k), st);
            }
            p.rect_stroke(Rect::from_min_max(pos2(lx(0.55), ly(0.0)), pos2(lx(1.0), ly(1.0))), 0.0, st, egui::StrokeKind::Middle);
            p.rect_stroke(Rect::from_center_size(pos2(lx(0.72), ly(0.25)), PANEL_DOOR), 0.0, st, egui::StrokeKind::Middle);
        }
        // Plain: a sheet with a frame and nothing else.
        "plain" => {
            p.rect_stroke(i, 0.0, st, egui::StrokeKind::Middle);
            p.hline(lx(0.55)..=lx(1.0), ly(0.8), st);
            p.vline(lx(0.55), ly(0.8)..=ly(1.0), st);
        }
        "report" => {
            p.rect_stroke(i, 0.0, st, egui::StrokeKind::Middle);
            for k in [0.2, 0.4, 0.6, 0.8] {
                p.hline(i.x_range(), ly(k), st);
            }
            p.vline(lx(0.3), i.y_range(), st);
        }
        _ => {
            for x in [0.05, 0.2, 0.35] {
                p.vline(lx(x), i.y_range(), st);
            }
            let accent = ecad_widgets::color(ecad_widgets::SHELL.accent);
            let sa = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, accent);
            p.hline(lx(0.55)..=lx(0.95), ly(0.1), sa);
            p.vline(lx(0.65), ly(0.1)..=ly(1.0), sa);
            p.vline(lx(0.85), ly(0.1)..=ly(1.0), sa);
        }
    }
}

/// On or off as the shared toggle (`ecad_widgets::control::Toggle`); `on` is the document's value, so
/// the caller acts on `clicked` and the next frame shows the commit.
pub fn switch(ui: &mut egui::Ui, on: bool, enabled: bool, name: &str) -> egui::Response {
    let mut shown = on;
    ecad_widgets::control::Toggle::new(&mut shown, name).read_only(!enabled).show(ui)
}

/// A choice from a list as the shared value box with its chevron (`ecad_widgets::control::ValueBox`),
/// laid in `r`, named `name` (words) with the stable id `author`; a click opens its menu.
fn chip(ui: &mut egui::Ui, r: Rect, text: &str, id: egui::Id, name: &str, author: &str, enabled: bool) -> egui::Response {
    let r = Rect::from_center_size(r.center(), vec2(r.width(), size::CONTROL));
    ui.scope_builder(egui::UiBuilder::new().id_salt(id).max_rect(r), |ui| {
        ui.add_enabled_ui(enabled, |ui| ecad_widgets::control::ValueBox::new(text, name).author_id(author).chevron(true).width(r.width()).show(ui))
            .inner
    })
    .inner
}

/// What a control asked for.
enum Do {
    Select(StyleRef),
    /// `setstyle` fields on a type.
    Set(StyleRef, Vec<(&'static str, Option<String>)>),
    Rename(StyleRef, String),
    Add(StyleRef),
    Delete(StyleRef),
    Promote(StyleRef),
    Reset(StyleRef),
}

/// Settings ▸ Pages and sheets, first tab: the type table and its right panel, then the project's
/// own sheet and numbering in one folded section.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let now = head(t);
    if t.settings.pages.snapshot.as_ref().map(|s| s.head) != now
        && let Some(s) = read(t)
    {
        t.settings.pages.snapshot = Some(s);
    }
    let Some(snap) = t.settings.pages.snapshot.clone() else { return };
    // Read only: the file, a revision or history point shown, no project.
    let writable = t.writable();
    if t.settings.pages.selected.as_ref().is_none_or(|sel| !snap.rows.iter().any(|r| r.id == *sel)) {
        t.settings.pages.selected =
            snap.rows.iter().find(|r| r.id == StyleRef::Builtin(ptype::PANEL.into())).or(snap.rows.first()).map(|r| r.id.clone());
    }
    // Below the tabs.
    let full = Rect::from_min_max(pos2(ui.max_rect().left(), ui.cursor().top()), ui.max_rect().max);
    let right = Rect::from_min_max(pos2(full.right() - (full.width() * 0.38).clamp(PANEL_MIN_W, PANEL_W), full.top()), full.max);
    let left = Rect::from_min_max(full.min, pos2(right.left() - space::XL, full.bottom()));
    let mut todo = Vec::new();
    // The table at the top; the project's own rows under it take what is left (their Save stays
    // at their foot).
    crate::settings::in_rect(ui, left, "settings.pages.left", |ui| {
        if t.settings.pages.project_open {
            // The project's rows open: the table folds to its head, so their Save stays in view.
            let st = ecad_widgets::SHELL;
            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ecad_widgets::tokens::size::PANEL_HEADER), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, false, tr!("settings.pages.page_types")));
            ecad_widgets::prim::author_id(&resp, "ecad.settings.pages.types");
            ecad_widgets::icons::paint(
                ui.painter(),
                Rect::from_center_size(pos2(r.left() + ecad_widgets::tokens::space::S, r.center().y), egui::Vec2::splat(CHEVRON)),
                ecad_widgets::tokens::Icon::ChevronRight,
                ecad_widgets::color(st.text_2),
            );
            ui.painter().text(
                pos2(r.left() + 20.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                tr!("settings.pages.page_types"),
                bar::font(ui, ui_type::BODY_EMPHASIS),
                ecad_widgets::color(st.text),
            );
            ui.painter().text(
                pos2(r.left() + 240.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                tr!("settings.pages.count_types", count = snap.rows.len().to_string()),
                bar::font(ui, ui_type::SMALL),
                ecad_widgets::color(st.text_3),
            );
            if resp.clicked() {
                t.settings.pages.project_open = false;
            }
        } else {
            table(t, ui, &snap, writable, &mut todo);
        }
        ui.add_space(space::L);
        let rest = Rect::from_min_max(pos2(left.left(), ui.cursor().top()), left.max);
        crate::settings::in_rect(ui, rest, "settings.pages.project", |ui| project_section(t, ui));
    });
    let s = ecad_widgets::SHELL;
    ui.painter().rect_filled(right.expand2(vec2(0.0, space::XL)), 0.0, ecad_widgets::color(s.panel));
    ui.painter().vline(
        right.left() - 0.5,
        right.expand2(vec2(0.0, space::XL)).y_range(),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)),
    );
    if let Some(row) = t.settings.pages.selected.clone().and_then(|sel| snap.rows.iter().find(|r| r.id == sel).cloned()) {
        crate::settings::in_rect(ui, right.shrink2(vec2(space::L, 0.0)), "settings.pages.right", |ui| {
            egui::ScrollArea::vertical().id_salt("settings.pages.right.scroll").auto_shrink([false, false]).show(ui, |ui| {
                panel(t, ui, &snap, &row, writable, &mut todo);
            });
        });
    }
    for d in todo {
        act(t, d);
    }
}

fn run<C: ecad_electrical::commands::request::Request>(t: &mut App, params: C::Params) -> Option<C::Reply> {
    match t.call::<C>(params).map_err(|e| e.to_string()) {
        Ok(v) => {
            t.settings.pages.error = None;
            Some(v)
        }
        Err(e) => {
            t.settings.pages.error = Some(e.clone());
            t.cad.session.echo(e);
            None
        }
    }
}

/// A `setstyle` naming page type `id`.
fn page_type(id: &StyleRef) -> SetstyleParams {
    SetstyleParams {
        catalogue: ecad_model::StyleCatalogue::Page,
        id: Some(id.text()),
        name: None,
        new: None,
        copy_of: None,
        rename: None,
        fields: None,
        layer: None,
    }
}

fn act(t: &mut App, d: Do) {
    match d {
        Do::Select(id) => t.settings.pages.selected = Some(id),
        Do::Set(id, fields) => {
            let fields = fields.into_iter().map(|(k, v)| (k.to_string(), v.map(FieldParam::Text))).collect();
            run::<Setstyle>(t, SetstyleParams { fields: Some(fields), ..page_type(&id) });
        }
        Do::Rename(id, name) => {
            run::<Setstyle>(t, SetstyleParams { rename: Some(name), ..page_type(&id) });
        }
        Do::Add(from) => {
            let name = t
                .settings
                .pages
                .snapshot
                .as_ref()
                .and_then(|s| s.rows.iter().find(|r| r.id == from))
                .map(|r| format!("{} 2", r.name))
                .unwrap_or_default();
            let params = SetstyleParams { id: None, new: Some(true), copy_of: Some(from.text()), name: Some(name), ..page_type(&from) };
            if let Some(id) = run::<Setstyle>(t, params).and_then(|v| StyleRef::parse(&v.id)) {
                t.settings.pages.selected = Some(id);
            }
        }
        Do::Delete(id) => {
            let params = DeletestyleParams {
                catalogue: ecad_model::StyleCatalogue::Page,
                id: Some(id.text()),
                name: None,
                replace_with: Some(ptype::SCHEMATIC.to_string()),
            };
            run::<Deletestyle>(t, params);
        }
        Do::Promote(id) => {
            run::<Promote>(t, PromoteParams { key: None, catalogue: Some(ecad_model::StyleCatalogue::Page), id: Some(id.text()), name: None });
        }
        Do::Reset(id) => {
            let fields = ptype::CATALOGUE.fields.iter().map(|f| (f.key.to_string(), None)).collect();
            run::<Setstyle>(t, SetstyleParams { fields: Some(fields), ..page_type(&id) });
        }
    }
}

/// The table's columns: their shares of its width after the thumbnail at wide widths (Type, Sheet, Frame, Title block,
/// Zones, Pages), and the least each needs for its words and its drop-down chip.
const COLS: [(&str, f32); 6] = [("Type", 0.0), ("Sheet", 0.38), ("Frame", 0.53), ("Title block", 0.65), ("Zones", 0.8), ("Pages", 0.92)];
const COL_MIN: [f32; 6] = [90.0, 106.0, 66.0, 96.0, 52.0, 40.0];

/// The left of column `i` (6 is the right end) in a row `r`: the shares of the width, but no column under its least; when
/// the room is short the columns above their least give up what is missing in proportion to what they have over it.
fn col(r: Rect, i: usize) -> f32 {
    let x0 = r.left() + THUMB.x + 2.0 * space::XL;
    let room = (r.right() - x0).max(0.0);
    let share = |k: usize| (COLS.get(k + 1).map_or(1.0, |c| c.1) - COLS[k].1) * room;
    let wide: Vec<f32> = (0..6).map(|k| share(k).max(COL_MIN[k])).collect();
    let over: f32 = wide.iter().zip(COL_MIN).map(|(w, m)| w - m).sum();
    let missing = (wide.iter().sum::<f32>() - room).max(0.0);
    let keep = if over > 0.0 { 1.0 - (missing / over).min(1.0) } else { 0.0 };
    x0 + (0..i.min(6)).map(|k| COL_MIN[k] + (wide[k] - COL_MIN[k]) * keep).sum::<f32>()
}

fn table(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let w = ui.available_width();
    let (head, resp) = ui.allocate_exact_size(vec2(w, ecad_widgets::tokens::size::ROW_GROUP), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, tr!("settings.pages.page_types")));
    ecad_widgets::prim::author_id(&resp, TABLE);
    let p = ui.painter().clone();
    for (i, (label, _)) in COLS.iter().enumerate() {
        p.text(
            pos2(col(head, i), head.center().y),
            egui::Align2::LEFT_CENTER,
            crate::text::label(label),
            bar::font(ui, ui_type::SMALL),
            ecad_widgets::color(s.text_2),
        );
    }
    p.hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    let selected = t.settings.pages.selected.clone();
    for row in &snap.rows {
        let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::click());
        let on = selected.as_ref() == Some(&row.id);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, on, crate::text::label(&row.name)));
        ecad_widgets::prim::author_id(&resp, &format!("ecad.settings.pages.row.{}", row.id.text()));
        if on {
            p.rect_filled(r, 0.0, ecad_widgets::color(s.accent_soft));
        } else if resp.hovered() {
            p.rect_filled(r, 0.0, ecad_widgets::color(s.hover));
        }
        if resp.clicked() {
            todo.push(Do::Select(row.id.clone()));
        }
        resp.context_menu(|ui| {
            if ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.duplicate"))).clicked() {
                todo.push(Do::Add(row.id.clone()));
                ui.close();
            }
            if ui
                .add_enabled(writable && row.own, egui::Button::new(tr!("settings.pages.delete")))
                .on_hover_text(tr!("settings.pages.its_pages_become_schematic_pages"))
                .clicked()
            {
                todo.push(Do::Delete(row.id.clone()));
                ui.close();
            }
            if ui.add_enabled(writable && row.own, egui::Button::new(tr!("settings.pages.promote_to_standard"))).clicked() {
                todo.push(Do::Promote(row.id.clone()));
                ui.close();
            }
        });
        let y = r.center().y;
        let th = Rect::from_min_size(pos2(r.left() + space::XL, y - THUMB.y / 2.0), THUMB);
        thumbnail(&p, th, &row.id, row.holds);
        p.rect_stroke(th, 2.0, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)), egui::StrokeKind::Outside);
        // Type: the name (with the override dot) over the subtitle.
        let nx = col(r, 0);
        let has_sub = !row.subtitle.is_empty();
        let ny = if has_sub { y - 8.0 } else { y };
        // Both end in an ellipsis where the column is short; the dot after the name keeps its room.
        let room = col(r, 1) - nx - space::L;
        let dot = if row.overridden { 12.0 } else { 0.0 };
        let name =
            ecad_widgets::table::cells::fitted(ui, crate::text::label(&row.name), ui_type::BODY_EMPHASIS, ecad_widgets::color(s.text), room - dot);
        let g = Rect::from_min_size(pos2(nx, ny - name.size().y / 2.0), name.size());
        p.galley(g.min, name, ecad_widgets::color(s.text));
        if row.overridden {
            p.circle_filled(pos2(g.right() + 6.0, ny), 3.0, ecad_widgets::color(s.accent));
        }
        if has_sub {
            let sub = ecad_widgets::table::cells::fitted(ui, crate::text::label(row.subtitle), ui_type::SMALL, ecad_widgets::color(s.text_3), room);
            p.galley(pos2(nx, y + 9.0 - sub.size().y / 2.0), sub, ecad_widgets::color(s.text_3));
        }
        // Sheet: a drop-down chip.
        let sheet_r = Rect::from_min_size(
            pos2(col(r, 1), y - ecad_widgets::tokens::size::CONTROL / 2.0),
            vec2(((col(r, 2) - col(r, 1)) - space::L).min(SHEET_W), ecad_widgets::tokens::size::CONTROL),
        );
        let id = row.id.text();
        let sheet_resp = chip(
            ui,
            sheet_r,
            &sheet_words(&row.shown),
            egui::Id::unique(("ecad.settings.pages.sheet", &id)),
            tr!("inspector.page.sheet"),
            &format!("ecad.settings.pages.sheet.{id}"),
            writable,
        );
        egui::Popup::menu(&sheet_resp).show(|ui| sheet_menu(ui, row, snap, todo));
        // Frame: the zone grid, or Plain.
        let frame = if row.zones { zone_words(&row.shown) } else { tr!("settings.pages.plain").into() };
        let fr = p.text(pos2(col(r, 2), y), egui::Align2::LEFT_CENTER, &frame, bar::font(ui, ui_type::BODY), ecad_widgets::color(s.text_2));
        let fr = ui.interact(fr, egui::Id::unique(("ecad.settings.pages.frame", &id)), Sense::hover());
        fr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &frame));
        ecad_widgets::prim::author_id(&fr, &format!("ecad.settings.pages.frame.{id}"));
        // Title block.
        let tb_r = Rect::from_min_size(
            pos2(col(r, 3), y - ecad_widgets::tokens::size::CONTROL / 2.0),
            vec2(((col(r, 4) - col(r, 3)) - space::L).min(TITLE_BLOCK_W), ecad_widgets::tokens::size::CONTROL),
        );
        let tb = chip(
            ui,
            tb_r,
            &tb_shown(row, snap),
            egui::Id::unique(("ecad.settings.pages.titleblock", &id)),
            tr!("inspector.page.title_block"),
            &format!("ecad.settings.pages.titleblock.{id}"),
            writable,
        );
        egui::Popup::menu(&tb).show(|ui| title_block_menu(ui, row, snap, todo));
        // Zones.
        let z = ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(pos2(col(r, 4), y - size::CONTROL / 2.0), vec2(ZONES_W, size::CONTROL))),
            |ui| {
                let z = switch(ui, row.zones, writable, tr!("settings.pages.zones"));
                ecad_widgets::prim::author_id(&z, &format!("ecad.settings.pages.zones.{id}"));
                z
            },
        );
        if z.inner.clicked() {
            todo.push(Do::Set(row.id.clone(), vec![("zones", Some(ecad_model::naming::words::flag_word(!row.zones).into()))]));
        }
        // Pages.
        let pages = row.pages.to_string();
        let count = p.text(pos2(col(r, 5), y), egui::Align2::LEFT_CENTER, &pages, bar::font(ui, ui_type::BODY), ecad_widgets::color(s.text_2));
        let count = ui.interact(count, egui::Id::unique(("ecad.settings.pages.count", &id)), Sense::hover());
        count.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &pages));
        ecad_widgets::prim::author_id(&count, &format!("ecad.settings.pages.count.{id}"));
        p.hline(r.x_range(), r.bottom() - 0.5, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    }
    ui.add_space(space::L);
    ui.horizontal(|ui| {
        ui.add_space(THUMB.x + 2.0 * space::XL);
        let b = ui.add_enabled(writable, ecad_widgets::prim::Button::new(tr!("settings.pages.page_type")).small());
        ecad_widgets::prim::author_id(&b, ADD);
        if b.clicked()
            && let Some(sel) = selected.clone()
        {
            todo.push(Do::Add(sel));
        }
    });
    ui.horizontal(|ui| {
        ui.add_space(THUMB.x + 2.0 * space::XL);
        ui.vertical(|ui| ecad_widgets::prim::note(ui, crate::text::label(LIBRARY_NOTE), ecad_widgets::prim::Tone::Neutral));
    });
    if let Some(e) = &t.settings.pages.error {
        ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
    }
}

fn sheet_menu(ui: &mut egui::Ui, row: &TypeRow, snap: &Snapshot, todo: &mut Vec<Do>) {
    if ui.button(tr!("settings.pages.project_s_project_sheet", project_sheet = sheet_words(&snap.project_sheet).to_string())).clicked() {
        todo.push(Do::Set(row.id.clone(), vec![("sheet", Some("project".into()))]));
    }
    for (name, ..) in PRESETS {
        if ui.button(tr!("settings.pages.name_landscape", name = name.to_string())).clicked() {
            todo.push(Do::Set(row.id.clone(), vec![("sheet", Some(name.to_string()))]));
        }
    }
    if ui.button(tr!("settings.pages.other")).on_hover_text(tr!("settings.pages.type_a_size_in_the_right")).clicked() {
        todo.push(Do::Select(row.id.clone()));
    }
}

/// The Title block column: the borrowed frame's name, else the frame's own block for the sheet.
fn tb_shown(row: &TypeRow, snap: &Snapshot) -> String {
    row.title_block.as_ref().and_then(|f| snap.frames.iter().find(|(x, _)| x == f)).map_or_else(|| title_block_words(&row.shown), |(_, n)| n.clone())
}

fn title_block_menu(ui: &mut egui::Ui, row: &TypeRow, snap: &Snapshot, todo: &mut Vec<Do>) {
    if ui.button(tr!("settings.pages.frame_s_shown", shown = title_block_words(&row.shown).to_string())).clicked() {
        todo.push(Do::Set(row.id.clone(), vec![("title_block", Some(ptype::OWN_BLOCK.into()))]));
    }
    // A frame style's block, borrowed (the border stays the page's frame's).
    for (f, name) in &snap.frames {
        if ui.button(name).clicked() {
            todo.push(Do::Set(row.id.clone(), vec![("title_block", Some(f.text()))]));
        }
    }
}

/// A folding section's head: a chevron, the title, and the folded summary.
fn section(ui: &mut egui::Ui, id: &str, title: &str, summary: &str, add: impl FnOnce(&mut egui::Ui)) {
    let s = ecad_widgets::SHELL;
    let key = egui::Id::unique(("ecad.settings.pages.section", id));
    let mut open = ui.ctx().data_mut(|d| *d.get_temp_mut_or(key, true));
    let was = open;
    let head = ecad_widgets::prim::SectionHeader::new(&mut open, title).summary(if was { "" } else { summary }).show(ui);
    ecad_widgets::prim::author_id(&head, &format!("ecad.settings.pages.panel.{id}"));
    if open != was {
        ui.ctx().data_mut(|d| d.insert_temp(key, open));
    }
    if open {
        add(ui);
    }
    ui.add_space(space::S);
    let y = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), y, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line)));
    ui.add_space(space::S);
}

/// One labelled row of the right panel (`ecad_widgets::control::row`).
fn prow<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ecad_widgets::control::row(ui, label, add)
}

fn panel(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, row: &TypeRow, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::S);
    ui.label(egui::RichText::new(crate::text::label(&row.name)).strong().size(ui_type::OBJECT.size).color(ecad_widgets::color(s.text)));
    let n = row.pages;
    ui.label(
        egui::RichText::new(tr!("settings.pages.page_type_n", n = tr!("library.review.n_page", n = n as u64)))
            .small()
            .color(ecad_widgets::color(s.text_2)),
    );
    ui.add_space(space::L);
    // The sheet's preview: the frame, the title block in place, zones when on.
    let w = ui.available_width();
    let h = w * row.shown.height as f32 / row.shown.width.max(1) as f32;
    let (r, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, tr!("settings.pages.sheet_preview")));
    ecad_widgets::prim::author_id(&resp, "ecad.settings.pages.preview");
    preview(ui.painter(), r, row);
    ui.add_space(space::L);
    let id = row.id.text();
    let tb = tb_shown(row, snap);
    let summary = tr!(
        "settings.pages.shown_tb_zones_zones",
        shown = sheet_words(&row.shown).to_string(),
        tb = tb.to_string(),
        zones = (if row.zones { "on" } else { "off" }).to_string()
    );
    section(ui, "sheet", tr!("inspector.page.sheet"), &summary, |ui| {
        prow(ui, tr!("cables.list.size"), |ui| {
            let r = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), Sense::hover()).0;
            let c = chip(
                ui,
                r,
                &sheet_words(&row.shown),
                egui::Id::unique(("ecad.settings.pages.size", &id)),
                tr!("cables.list.size"),
                "ecad.settings.pages.size",
                writable,
            );
            egui::Popup::menu(&c).show(|ui| sheet_menu(ui, row, snap, todo));
        });
        // Other…: any size the sheet field takes (`A2 12x8`).
        prow(ui, "", |ui| {
            let v = &mut t.settings.pages.other;
            if v.as_ref().is_none_or(|(o, _)| *o != row.id) {
                *v = Some((row.id.clone(), row.sheet.map(|x| x.text()).unwrap_or_default()));
            }
            if let Some((_, text)) = v {
                let r = ui
                    .add_enabled_ui(writable, |ui| {
                        ecad_widgets::control::TextEntry::new(text, tr!("settings.pages.other"))
                            .author_id("ecad.settings.pages.other")
                            .placeholder(tr!("settings.pages.other_594x420_12x8"))
                            .show(ui)
                    })
                    .inner;
                if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
                    todo.push(Do::Set(row.id.clone(), vec![("sheet", Some(text.trim().to_string()))]));
                }
            }
        });
        prow(ui, tr!("inspector.page.title_block"), |ui| {
            let r = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), Sense::hover()).0;
            let c = chip(
                ui,
                r,
                &tb,
                egui::Id::unique(("ecad.settings.pages.tb", &id)),
                tr!("inspector.page.title_block"),
                "ecad.settings.pages.panel.titleblock",
                writable,
            );
            egui::Popup::menu(&c).show(|ui| title_block_menu(ui, row, snap, todo));
        });
        prow(ui, tr!("settings.pages.frame_style"), |ui| {
            let r = ui.allocate_exact_size(vec2(ui.available_width(), size::CONTROL), Sense::hover()).0;
            let shown = row
                .frame
                .as_ref()
                .and_then(|f| snap.frames.iter().find(|(x, _)| x == f))
                .map_or_else(|| tr!("settings.pages.project_s").to_string(), |(_, n)| n.clone());
            let c = chip(
                ui,
                r,
                &shown,
                egui::Id::unique(("ecad.settings.pages.framestyle", &id)),
                tr!("settings.pages.frame_style"),
                "ecad.settings.pages.panel.frame",
                writable,
            );
            egui::Popup::menu(&c).show(|ui| {
                if ui.button(tr!("settings.pages.project_s")).clicked() {
                    todo.push(Do::Set(row.id.clone(), vec![("frame", Some("project".into()))]));
                }
                for (f, name) in &snap.frames {
                    if ui.button(name).clicked() {
                        todo.push(Do::Set(row.id.clone(), vec![("frame", Some(f.text()))]));
                    }
                }
            });
        });
        prow(ui, tr!("settings.pages.zones"), |ui| {
            let z = switch(ui, row.zones, writable, tr!("settings.pages.zones"));
            ecad_widgets::prim::author_id(&z, "ecad.settings.pages.panel.zones");
            if z.clicked() {
                todo.push(Do::Set(row.id.clone(), vec![("zones", Some(ecad_model::naming::words::flag_word(!row.zones).into()))]));
            }
        });
    });
    ui.label(egui::RichText::new(crate::text::label(NUMBERS_NOTE)).small().color(ecad_widgets::color(s.text_3)));
    ui.add_space(space::S);
    // Checks and references.
    let summary = if row.checks { "on" } else { "off" };
    section(ui, "checks", tr!("settings.pages.checks_and_references"), summary, |ui| {
        prow(ui, tr!("cables.list.checks"), |ui| {
            let c = switch(ui, row.checks, writable, tr!("cables.list.checks"));
            ecad_widgets::prim::author_id(&c, CHECKS);
            if c.clicked() {
                todo.push(Do::Set(row.id.clone(), vec![("checks", Some(ecad_model::naming::words::flag_word(!row.checks).into()))]));
            }
        });
        ui.label(egui::RichText::new(crate::text::label(CHECKS_NOTE)).small().color(ecad_widgets::color(s.text_3)));
    });
    if row.own || row.overridden {
        section(ui, "name", tr!("history.panel.name"), &row.name, |ui| {
            if row.own {
                prow(ui, tr!("history.panel.name"), |ui| {
                    let v = &mut t.settings.pages.name;
                    if v.as_ref().is_none_or(|(o, _)| *o != row.id) {
                        *v = Some((row.id.clone(), row.name.clone()));
                    }
                    if let Some((_, text)) = v {
                        let r = ui
                            .add_enabled_ui(writable, |ui| {
                                ecad_widgets::control::TextEntry::new(text, tr!("history.panel.name")).author_id("ecad.settings.pages.name").show(ui)
                            })
                            .inner;
                        if r.lost_focus() && text.trim() != row.name && !text.trim().is_empty() {
                            todo.push(Do::Rename(row.id.clone(), text.trim().to_string()));
                        }
                    }
                });
            }
            if row.overridden && ui.add_enabled(writable, ecad_widgets::prim::Button::new(tr!("inspector.reset")).small()).clicked() {
                todo.push(Do::Reset(row.id.clone()));
            }
        });
    }
}

/// The selected type's sheet in miniature: paper, frame, zone ticks when on, the title block at
/// the bottom right; a panel layout shows its plate and door.
fn preview(p: &egui::Painter, r: Rect, row: &TypeRow) {
    let sheet = crate::canvas::Sheet::Paper.tokens();
    let (paper, ink, dim) = (ecad_widgets::color(sheet.sheet), ecad_widgets::color(sheet.ink), ecad_widgets::color(sheet.ink_2));
    p.rect_filled(r, 2.0, paper);
    let k = r.width() / row.shown.width.max(1) as f32;
    let frame = Rect::from_min_max(pos2(r.left() + 10.0 * k, r.top() + 7.0 * k), pos2(r.right() - 10.0 * k, r.bottom() - 10.0 * k));
    let st = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
    p.rect_stroke(frame, 0.0, st, egui::StrokeKind::Middle);
    if row.zones {
        let (c, rr) = (row.shown.columns.max(1), row.shown.rows.max(1));
        for i in 1..c {
            let x = frame.left() + frame.width() * i as f32 / c as f32;
            p.vline(x, frame.top() - 3.0..=frame.top(), st);
            p.vline(x, frame.bottom()..=frame.bottom() + 3.0, st);
        }
        for i in 1..rr {
            let y = frame.top() + frame.height() * i as f32 / rr as f32;
            p.hline(frame.left() - 3.0..=frame.left(), y, st);
            p.hline(frame.right()..=frame.right() + 3.0, y, st);
        }
    }
    // The standard title block: 230 mm wide, 40 mm high, at the bottom right.
    let tb = Rect::from_min_max(pos2(frame.right() - 230.0 * k, frame.bottom() - 40.0 * k), frame.right_bottom());
    p.rect_stroke(tb, 0.0, st, egui::StrokeKind::Middle);
    p.hline(tb.x_range(), tb.center().y, st);
    for f in [0.52, 0.86] {
        p.vline(tb.left() + tb.width() * f, tb.y_range(), st);
    }
    if matches!(&row.id, StyleRef::Builtin(w) if w == ptype::PANEL) {
        let dashed = |a: Rect, label: &str| {
            let pts = [a.left_top(), a.right_top(), a.right_bottom(), a.left_bottom(), a.left_top()];
            p.extend(egui::Shape::dashed_line(&pts, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, dim), 4.0, 3.0));
            p.text(a.center(), egui::Align2::CENTER_CENTER, label, ecad_widgets::fonts::font(p.ctx(), ui_type::SMALL), dim);
        };
        let top = frame.top() + 20.0 * k;
        let bottom = tb.top() - 14.0 * k;
        dashed(Rect::from_min_max(pos2(frame.left() + 15.0 * k, top), pos2(frame.center().x - 15.0 * k, bottom)), tr!("power.list.plate"));
        dashed(Rect::from_min_max(pos2(frame.center().x + 15.0 * k, top), pos2(frame.right() - 15.0 * k, bottom)), tr!("power.list.door"));
    }
}

/// The project sheet and numbering rows, in one folded section.
fn project_section(t: &mut App, ui: &mut egui::Ui) {
    let mut open = t.settings.pages.project_open;
    let summary = if open {
        String::new()
    } else {
        let sheet = t.settings.pages.snapshot.as_ref().map(|x| sheet_words(&x.project_sheet)).unwrap_or_default();
        tr!("settings.pages.sheet_numbering_references_tags_and", sheet = sheet.to_string())
    };
    let head = ecad_widgets::prim::SectionHeader::new(&mut open, tr!("settings.pages.project_sheet_and_numbering")).summary(&summary).show(ui);
    ecad_widgets::prim::author_id(&head, PROJECT);
    t.settings.pages.project_open = open;
    if open {
        ui.set_max_width(ui.available_width().min(900.0));
        crate::settings::project::body(t, ui, crate::settings::sheets::Popout::Settings, crate::settings::sheets::Part::Settings);
    }
}
