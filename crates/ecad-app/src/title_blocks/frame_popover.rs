//! Frame…: a popover anchored to its button with the frame's sheet, margins,
//! zones and lines, and a thumbnail of the whole sheet. Apply writes into the draft; Save still
//! writes the project.

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_model::GridLabels;
use ecad_model::document::sheet::{Margins, PRESETS, SheetSpec, margins_text, parse_frame_sheet, parse_margins};
use ecad_widgets::tokens::space;
use eframe::egui::{self, Color32, Rect, RichText, Stroke, pos2, vec2};

use crate::title_blocks::Editor;

/// The frame preview, and its thin lines, px.
const PREVIEW_H: f32 = 120.0;
const PREVIEW_PX: f32 = 0.6;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub(crate) const SHEET: &str = "library.tb.frame.sheet";
pub(crate) const MARGINS: [&str; 4] =
    ["library.tb.frame.margin.left", "library.tb.frame.margin.right", "library.tb.frame.margin.bottom", "library.tb.frame.margin.top"];
pub(crate) const COLUMNS: &str = "library.tb.frame.columns";
pub(crate) const ROWS: &str = "library.tb.frame.rows";
pub(crate) const COLUMN_LABELS: &str = "library.tb.frame.column_labels";
pub(crate) const ROW_LABELS: &str = "library.tb.frame.row_labels";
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
    pub spec: SheetSpec,
    pub margins: Margins,
    pub labels: bool,
    pub centre: bool,
    pub border: f64,
    pub inner: f64,
    pub colour: String,
}

impl FrameEdit {
    /// The popover's values from the draft's fields.
    pub fn of(fields: &BTreeMap<String, String>) -> FrameEdit {
        let f = |k: &str| fields.get(k).map(String::as_str).unwrap_or_default();
        let spec = parse_frame_sheet(f("sheet"));
        FrameEdit {
            own: spec.is_none(),
            spec: spec.unwrap_or_default(),
            margins: parse_margins(f("margins")).unwrap_or_default(),
            labels: ecad_model::naming::words::flag(f("grid_labels")) != Some(false),
            centre: ecad_model::naming::words::flag(f("centre_marks")) != Some(false),
            border: ecad_electrical::fields::frame_weight(f("border_weight"), 0.5),
            inner: ecad_electrical::fields::frame_weight(f("inner_weight"), 0.25),
            colour: if f("line_colour").is_empty() { "none".into() } else { f("line_colour").into() },
        }
    }

    /// The draft's fields with these values.
    pub fn apply(&self, fields: &mut BTreeMap<String, String>) {
        let n = |v: f64| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") };
        fields.insert("sheet".into(), if self.own { "page".into() } else { self.spec.text() });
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

/// Numbers or letters, named `name` (words) with the stable id `id`.
fn labels(ui: &mut egui::Ui, v: &mut GridLabels, name: &str, id: &str) {
    let mut i = usize::from(*v == GridLabels::Letters);
    let r = ecad_widgets::prim::segmented(ui, &mut i, &["1 2 3", "A B C"]);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, name));
    ecad_widgets::prim::author_id(&r, id);
    *v = if i == 1 { GridLabels::Letters } else { GridLabels::Numbers };
}

/// Draw the popover under `button`; Apply writes into the draft.
pub(crate) fn show(ctx: &egui::Context, ed: &mut Editor) {
    let Some(edit) = ed.frame.as_mut() else { return };
    let s = ecad_widgets::SHELL;
    let at = ed.canvas.frame_button.map_or(pos2(400.0, 120.0), |r| pos2(r.right() - 380.0, r.bottom() + 6.0));
    let mut apply = false;
    let mut close = false;
    let read_only = ed.draft.as_ref().is_none_or(|d| d.builtin);
    egui::Area::new(egui::Id::unique("library.tb.frame.popover")).fixed_pos(at).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).inner_margin(space::M).show(ui, |ui| {
            ui.set_width(380.0);
            ui.label(RichText::new(tr!("settings.pages.frame")).strong());
            ui.add_enabled_ui(!read_only, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("inspector.page.sheet")).small().color(c32(s.text_2)));
                    let mut i = if edit.own {
                        0
                    } else {
                        PRESETS.iter().position(|p| p.1 == edit.spec.width && p.2 == edit.spec.height).map_or(PRESETS.len() + 1, |i| i + 1)
                    };
                    let names: Vec<String> = PRESETS.iter().map(|p| crate::settings::sheets::size_words(p.0)).collect();
                    let sizes = names.iter().map(String::as_str);
                    let choices: Vec<&str> = [tr!("title_blocks.frame_popover.page_s_own")].into_iter().chain(sizes).chain(["W × H"]).collect();
                    ecad_widgets::control::Select::new(&mut i, &choices, tr!("inspector.page.sheet")).author_id(SHEET).show(ui);
                    edit.own = i == 0;
                    if let Some(p) = PRESETS.get(i.wrapping_sub(1)).filter(|p| (p.1, p.2) != (edit.spec.width, edit.spec.height))
                        && let Some(spec) = SheetSpec::preset(p.0)
                    {
                        edit.spec = spec;
                    }
                });
                if !edit.own {
                    ui.horizontal(|ui| {
                        ecad_widgets::control::number_drag(
                            ui,
                            egui::DragValue::new(&mut edit.spec.width)
                                .range(ecad_model::document::sheet::MIN_WIDTH_MM..=ecad_model::document::sheet::MAX_WIDTH_MM)
                                .suffix(" mm"),
                        );
                        ui.label("×");
                        ecad_widgets::control::number_drag(
                            ui,
                            egui::DragValue::new(&mut edit.spec.height)
                                .range(ecad_model::document::sheet::MIN_HEIGHT_MM..=ecad_model::document::sheet::MAX_HEIGHT_MM)
                                .suffix(" mm"),
                        );
                        grey(ui, if edit.spec.is_portrait() { tr!("settings.sheets.portrait") } else { tr!("settings.sheets.landscape") });
                    });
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
                        let r = ecad_widgets::control::number_drag(
                            ui,
                            egui::DragValue::new(v).range(0.0..=ecad_model::document::sheet::MAX_MARGIN_MM).speed(0.5),
                        );
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, name));
                        ecad_widgets::prim::author_id(&r, id);
                    }
                });
                if !edit.own {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("settings.pages.zones")).small().color(c32(s.text_2)));
                        let c = ecad_widgets::control::number_drag(
                            ui,
                            egui::DragValue::new(&mut edit.spec.columns).range(1..=ecad_model::document::sheet::MAX_GRID),
                        );
                        c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("reports.detail.columns")));
                        ecad_widgets::prim::author_id(&c, COLUMNS);
                        ui.label("×");
                        let r = ecad_widgets::control::number_drag(
                            ui,
                            egui::DragValue::new(&mut edit.spec.rows).range(1..=ecad_model::document::sheet::MAX_GRID),
                        );
                        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("inspector.layout_tab.rows")));
                        ecad_widgets::prim::author_id(&r, ROWS);
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr!("reports.detail.columns")).small().color(c32(s.text_2)));
                        labels(ui, &mut edit.spec.column_labels, tr!("reports.detail.columns"), COLUMN_LABELS);
                        ui.label(RichText::new(tr!("inspector.layout_tab.rows")).small().color(c32(s.text_2)));
                        labels(ui, &mut edit.spec.row_labels, tr!("inspector.layout_tab.rows"), ROW_LABELS);
                    });
                } else {
                    grey(ui, tr!("title_blocks.frame_popover.zones_follow_each_page_s_sheet"));
                }
                ui.horizontal(|ui| {
                    let a = ecad_widgets::prim::Checkbox::new(&mut edit.labels, tr!("title_blocks.frame_popover.labels_on_all_sides")).show(ui);
                    ecad_widgets::prim::author_id(&a, LABELS_ALL);
                    let c = ecad_widgets::prim::Checkbox::new(&mut edit.centre, tr!("title_blocks.frame_popover.centre_marks")).show(ui);
                    ecad_widgets::prim::author_id(&c, CENTRE_MARKS);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("shell.toggles.lines")).small().color(c32(s.text_2)));
                    let b = ecad_widgets::control::number_drag(
                        ui,
                        egui::DragValue::new(&mut edit.border).range(0.13..=2.11).speed(0.01).prefix("border ").suffix(" mm"),
                    );
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("title_blocks.frame_popover.border")));
                    ecad_widgets::prim::author_id(&b, BORDER);
                    let i = ecad_widgets::control::number_drag(
                        ui,
                        egui::DragValue::new(&mut edit.inner).range(0.13..=2.11).speed(0.01).prefix("inner ").suffix(" mm"),
                    );
                    i.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, tr!("title_blocks.frame_popover.inner")));
                    ecad_widgets::prim::author_id(&i, INNER);
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr!("cables.list.colour")).small().color(c32(s.text_2)));
                    ecad_widgets::control::TextEntry::new(&mut edit.colour, tr!("cables.list.colour"))
                        .author_id(COLOUR)
                        .placeholder(tr!("title_blocks.frame_popover.none_rd_333333"))
                        .width(90.0)
                        .show(ui);
                });
            });
            // The preview: the whole sheet with the block in place.
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), PREVIEW_H), egui::Sense::hover());
            preview(ui, r, edit, ed.draft.as_ref().map(|d| d.now.layout.size));
            ui.horizontal(|ui| {
                let a = ui.add_enabled(!read_only, egui::Button::new(tr!("settings.standards.apply")));
                ecad_widgets::prim::author_id(&a, APPLY);
                apply = a.clicked();
                close = ui.button(tr!("developer.debugger.close")).clicked();
            });
        });
    });
    if apply {
        let e = edit.clone();
        if let Some(d) = ed.draft.as_mut() {
            let mut fields = d.now.fields.clone();
            e.apply(&mut fields);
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
fn preview(ui: &egui::Ui, r: Rect, e: &FrameEdit, block: Option<(f64, f64)>) {
    let spec = if e.own { SheetSpec::default() } else { e.spec };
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
