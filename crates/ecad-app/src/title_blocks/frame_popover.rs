//! Frame…: a popover anchored to its button with the frame's sheet, margins,
//! zones and lines, and a thumbnail of the whole sheet. Apply writes into the draft; Save still
//! writes the project.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_drawing_style::catalogues::frame::PAGE_SHEET;
use ecad_model::LengthUnit;
use ecad_model::document::sheet::{Margins, SheetSpec, margins_text, parse_frame_sheet, parse_margins};
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Color32, Rect, RichText, Stroke, pos2, vec2};

use crate::settings::sheet_edit::SheetEdit;
use crate::settings::standards_list::{box_stored, box_text};
use crate::title_blocks::Editor;
use crate::title_blocks::inspector::length;

/// The frame preview, and its thin lines, px.
const PREVIEW_H: f32 = 120.0;
const PREVIEW_PX: f32 = 0.6;

/// The column of the names of its rows.
const NAMES: f32 = size::LABEL_COLUMN;

/// The frame's field of its lines' colour.
const LINE_COLOUR: &str = "line_colour";

/// Stable ids (author ids) that tests and the control channel find controls by.
pub(crate) const SHEET: &str = "library.tb.frame.sheet";
pub(crate) const MARGINS: [&str; 4] =
    ["library.tb.frame.margin.left", "library.tb.frame.margin.right", "library.tb.frame.margin.bottom", "library.tb.frame.margin.top"];
pub(crate) const LABELS_ALL: &str = "library.tb.frame.labels_all";
pub(crate) const CENTRE_MARKS: &str = "library.tb.frame.centre_marks";
pub(crate) const BORDER: &str = "library.tb.frame.border";
pub(crate) const INNER: &str = "library.tb.frame.inner";
pub(crate) const COLOUR: &str = "library.tb.frame.colour";
pub(crate) const APPLY: &str = "library.tb.frame.apply";

/// The popover's values while it is open.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameEdit {
    /// `page`: each page's own sheet.
    pub own: bool,
    /// Its own sheet, as it is typed.
    pub sheet: SheetEdit,
    pub margins: Margins,
    pub labels: bool,
    pub centre: bool,
    pub border: f64,
    pub inner: f64,
    pub colour: String,
}

impl FrameEdit {
    /// The popover's values from the draft's fields.
    pub fn of(fields: &BTreeMap<String, String>, unit: LengthUnit) -> FrameEdit {
        let f = |k: &str| fields.get(k).map(String::as_str).unwrap_or_default();
        let spec = parse_frame_sheet(f("sheet"));
        FrameEdit {
            own: spec.is_none(),
            sheet: SheetEdit::of(&spec.unwrap_or_default(), unit),
            margins: parse_margins(f("margins")).unwrap_or_default(),
            labels: ecad_model::naming::words::flag(f("grid_labels")) != Some(false),
            centre: ecad_model::naming::words::flag(f("centre_marks")) != Some(false),
            border: ecad_electrical::fields::frame_weight(f("border_weight"), 0.5),
            inner: ecad_electrical::fields::frame_weight(f("inner_weight"), 0.25),
            colour: if f("line_colour").is_empty() { "none".into() } else { f("line_colour").into() },
        }
    }

    /// The sheet: the project's (`None`), or its own.
    ///
    /// # Errors
    /// Why what is typed cannot be one.
    pub fn spec(&self) -> Result<Option<SheetSpec>, crate::AppError> {
        if self.own { Ok(None) } else { self.sheet.sheet().map(Some) }
    }

    /// The draft's fields with these values, on the sheet `spec`.
    pub fn apply(&self, spec: Option<SheetSpec>, fields: &mut BTreeMap<String, String>) {
        let n = |v: f64| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") };
        fields.insert("sheet".into(), spec.map_or_else(|| PAGE_SHEET.into(), |s| s.text()));
        fields.insert("margins".into(), margins_text(&self.margins));
        fields.insert("grid_labels".into(), ecad_model::naming::words::flag_word(self.labels).into());
        fields.insert("centre_marks".into(), ecad_model::naming::words::flag_word(self.centre).into());
        fields.insert("border_weight".into(), n(self.border));
        fields.insert("inner_weight".into(), n(self.inner));
        fields.insert("line_colour".into(), self.colour.clone());
    }
}

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// Draw the popover under `button`; Apply writes into the draft.
pub(crate) fn show(ctx: &egui::Context, ed: &mut Editor) {
    let Some(edit) = ed.frame.as_mut() else { return };
    let s = ecad_widgets::SHELL;
    let at = ed.canvas.frame_button.map_or(pos2(400.0, 120.0), |r| pos2(r.right() - 380.0, r.bottom() + 6.0));
    let mut apply = false;
    let mut close = false;
    let read_only = ed.draft.as_ref().is_none_or(|d| d.builtin);
    let unit = ed.unit;
    let spec = edit.spec();
    egui::Area::new(egui::Id::unique("library.tb.frame.popover")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).inner_margin(space::M).show(ui, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(tr!("settings.pages.frame")).strong());
            ui.add_enabled_ui(!read_only, |ui| {
                crate::settings::page::named_row(ui, tr!("inspector.page.sheet"), NAMES, |ui| {
                    let words = [tr!("title_blocks.new.the_projects"), tr!("settings.frames.own_sheet")];
                    let mut own = usize::from(!edit.own);
                    if prim::Segmented::new(&mut own, &words).name(SHEET).show(ui).clicked.is_some() {
                        edit.own = own == 0;
                    }
                });
                if edit.own {
                    grey(ui, tr!("title_blocks.frame_popover.zones_follow_each_page_s_sheet"));
                } else {
                    edit.sheet.show(ui, NAMES);
                    if let Err(why) = &spec {
                        prim::note(ui, &why.to_string(), Tone::Error);
                    }
                }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("title_blocks.frame_popover.margins")).small().color(c32(s.text_2)));
                    let m = &mut edit.margins;
                    for (v, id, word, name) in [
                        (&mut m.left, MARGINS[0], "L", tr!("title_blocks.inspector.left")),
                        (&mut m.right, MARGINS[1], "R", tr!("inspector.layout_tab.right")),
                        (&mut m.bottom, MARGINS[2], "B", tr!("title_blocks.inspector.bottom")),
                        (&mut m.top, MARGINS[3], "T", tr!("title_blocks.inspector.top")),
                    ] {
                        ui.label(RichText::new(word).small());
                        let r = ecad_widgets::control::number_drag(ui, length(v, unit, 0.0..=ecad_model::document::sheet::MAX_MARGIN_MM));
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
                        ecad_widgets::prim::author_id(&r, id);
                    }
                });
                ui.horizontal(|ui| {
                    let a = ecad_widgets::prim::Checkbox::new(&mut edit.labels, tr!("title_blocks.frame_popover.labels_on_all_sides")).show(ui);
                    ecad_widgets::prim::author_id(&a, LABELS_ALL);
                    let c = ecad_widgets::prim::Checkbox::new(&mut edit.centre, tr!("title_blocks.frame_popover.centre_marks")).show(ui);
                    ecad_widgets::prim::author_id(&c, CENTRE_MARKS);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("shell.toggles.lines")).small().color(c32(s.text_2)));
                    let b = ecad_widgets::control::number_drag(ui, length(&mut edit.border, unit, 0.13..=2.11).speed(0.01).prefix("border "));
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("title_blocks.frame_popover.border")));
                    ecad_widgets::prim::author_id(&b, BORDER);
                    let i = ecad_widgets::control::number_drag(ui, length(&mut edit.inner, unit, 0.13..=2.11).speed(0.01).prefix("inner "));
                    i.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("title_blocks.frame_popover.inner")));
                    ecad_widgets::prim::author_id(&i, INNER);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("cables.list.colour")).small().color(c32(s.text_2)));
                    let mut shown = box_text(LINE_COLOUR, &edit.colour);
                    ecad_widgets::control::TextEntry::new(&mut shown, tr!("cables.list.colour"))
                        .author_id(COLOUR)
                        .placeholder(tr!("publish.black"))
                        .width(90.0)
                        .show(ui);
                    edit.colour = box_stored(LINE_COLOUR, &shown);
                });
            });
            // The preview: the whole sheet with the block in place.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_H), egui::Sense::hover());
            preview(ui, r, edit, spec.as_ref().ok().copied().flatten(), ed.draft.as_ref().map(|d| d.now.layout.size));
            ui.horizontal(|ui| {
                let a = ui.add_enabled(!read_only && spec.is_ok(), egui::Button::new(tr!("settings.standards.apply")));
                ecad_widgets::prim::author_id(&a, APPLY);
                apply = a.clicked();
                close = ui.button(tr!("developer.debugger.close")).clicked();
            });
        });
    });
    if let Some(spec) = spec.ok().filter(|_| apply) {
        let e = edit.clone();
        if let Some(d) = ed.draft.as_mut() {
            let mut fields = d.now.fields.clone();
            e.apply(spec, &mut fields);
            if fields != d.now.fields {
                d.step();
                d.now.fields = fields;
            }
        }
        ed.frame = None;
    }
    if close {
        ed.frame = None;
    }
}

fn grey(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).small().color(c32(ecad_widgets::SHELL.text_3)));
}

/// A thumbnail of the sheet: paper, frame, zones, the block at the bottom-right.
fn preview(ui: &egui::Ui, r: Rect, e: &FrameEdit, own: Option<SheetSpec>, block: Option<(f64, f64)>) {
    let spec = own.unwrap_or_default();
    let (w, h) = (f64::from(spec.width), f64::from(spec.height));
    let k = (f64::from(r.width()) / w).min(f64::from(r.height()) / h) as f32;
    let paper = Rect::from_center_size(r.center(), vec2(w as f32 * k, h as f32 * k));
    let p = ui.painter();
    // The thumbnail is drawn on paper, in ink (the sheet tokens).
    let ink = ecad_widgets::color(ecad_model::palette::sheet::PAPER.ink);
    p.rect_filled(paper, 0.0, ecad_widgets::color(ecad_model::palette::sheet::PAPER.sheet));
    let m = e.margins;
    let frame = Rect::from_min_max(paper.min + vec2(m.left as f32 * k, m.top as f32 * k), paper.max - vec2(m.right as f32 * k, m.bottom as f32 * k));
    p.rect_stroke(frame, 0.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink), egui::StrokeKind::Middle);
    for i in 1..spec.columns {
        let x = frame.left() + frame.width() * i as f32 / spec.columns as f32;
        p.line_segment([pos2(x, frame.top()), pos2(x, frame.top() - 3.0)], Stroke::new(PREVIEW_PX, ink));
    }
    if let Some((bw, bh)) = block {
        let b = Rect::from_min_max(pos2((frame.right() - bw as f32 * k).max(frame.left()), frame.bottom() - bh as f32 * k), frame.right_bottom());
        p.rect_stroke(b, 0.0, Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink), egui::StrokeKind::Middle);
    }
}
