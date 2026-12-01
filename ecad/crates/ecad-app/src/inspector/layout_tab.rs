//! The Layout tab: how this symbol is drawn. Placement (position, rotation
//! and mirror read from the drawing; variant and lock not available yet), Text on the sheet (per
//! slot: shown, where, and its size from the standard, with Reset to standard), the contact table
//! under a coil, and Line and colour (folded). For anything else it shows the defaults that apply
//! to what is selected, folded the same way.

use cadcraft_ui_egui::i18n;
use ecad_model::look::TextKind;
use ecad_model::registry::Source;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::inspector::widgets as w;
use crate::inspector::{Cx, InspectorAction, fields};

/// A text size row's height.
const SIZE_ROW_H: f32 = 18.0;
/// The style column's width, and the Shown column's (its check box).
const STYLE_WIDTH: f32 = 86.0;
const SHOWN_WIDTH: f32 = 30.0;
/// The Shown check: its tick and stroke, and an empty box's stroke, px.
const TICK: [egui::Vec2; 3] = [egui::vec2(-4.0, 0.0), egui::vec2(-1.0, 3.0), egui::vec2(4.0, -3.0)];
const TICK_PX: f32 = 1.6;
const BOX_PX: f32 = 1.2;

/// The text size box: a size such as 3.5 and its chevron.
const SIZE_WIDTH: f32 = 52.0;

/// Accessible names.
pub const ROTATION: &str = "ecad.inspector.layout.rotation";
pub(crate) const MIRROR: &str = "ecad.inspector.layout.mirror";
pub const CONTACT_TABLE: &str = "ecad.inspector.layout.contacts";
pub(crate) const CONTACT_ROWS: &str = "ecad.inspector.layout.contact-rows";
pub(crate) const RESET_TEXTS: &str = "Reset to standard";

/// A slot's name on the sheet.
fn slot_words(k: TextKind) -> &'static str {
    match k {
        TextKind::Tag => i18n::t("Tag"),
        TextKind::PointLabel => i18n::t("Pin labels"),
        TextKind::Description => i18n::t("Description"),
        TextKind::PartNumber => i18n::t("Part number"),
        _ => i18n::t("Text"),
    }
}

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) {
    let full = cx.full;
    let Some(d) = cx.insp.device.clone() else {
        // Not one device: the defaults for what is selected (the page with nothing selected).
        let rows = cx.insp.rows.len();
        let summary = if rows == 0 { "none".to_string() } else { format!("{rows}") };
        let mut folded = std::mem::take(&mut cx.insp.folded);
        let insp = &mut *cx.insp;
        w::section(ui, &mut folded, full, "defaults", i18n::t("How it is drawn"), &summary, false, |ui| {
            if rows == 0 {
                ui.label(w::rich(ui, i18n::t("Nothing here is drawn from defaults."), ui_type::SMALL, w::text_3()));
            }
            insp.show_rows(ui, cx.writable, out, |_| true);
        });
        cx.insp.folded = folded;
        return;
    };
    let view = std::mem::take(&mut cx.sh.view);
    let section = view.sections.first().filter(|s| s.kind == ecad_electrical::properties::SectionKind::Device);
    let mut folded = std::mem::take(&mut cx.insp.folded);
    // Placement.
    w::section(ui, &mut folded, full, "placement", i18n::t("Placement"), &d.place, false, |ui| {
        let why = i18n::t("Read from the drawing: move, rotate or mirror it on the sheet");
        match d.placed {
            Some(p) => {
                w::read(
                    ui,
                    i18n::t("Position"),
                    &i18n::format("X {x}    Y {y}   mm", &[("x", format!("{:.1}", p.x)), ("y", format!("{:.1}", p.y))]),
                    "ecad.inspector.layout.position",
                )
                .on_hover_text(why);
                let rot = [0.0, 90.0, 180.0, 270.0].iter().position(|a| (p.rotation - a).abs() < 0.01);
                w::row(ui, i18n::t("Rotation"), |ui| w::segmented(ui, &["0\u{b0}", "90\u{b0}", "180\u{b0}", "270\u{b0}"], rot, false, ROTATION, why));
                w::row(ui, i18n::t("Mirror"), |ui| {
                    w::segmented(
                        ui,
                        &[i18n::t("None"), i18n::t("Across"), i18n::t("Up\u{2013}down")],
                        Some(usize::from(p.mirror)),
                        false,
                        MIRROR,
                        why,
                    )
                });
            }
            None => {
                w::read(ui, i18n::t("Position"), i18n::t("not a placed symbol"), "ecad.inspector.layout.position");
            }
        }
        w::read(ui, i18n::t("Variant"), &d.symbol_name, "ecad.inspector.layout.variant").on_hover_text(i18n::t("Other variants: not available yet"));
        w::row(ui, i18n::t("Lock"), |ui| {
            let mut locked = false;
            ecad_widgets::control::Toggle::new(&mut locked, "ecad.inspector.layout.lock")
                .read_only(true)
                .show(ui)
                .on_hover_text(i18n::t(crate::inspector::device::NOT_YET));
            ui.label(w::rich(ui, i18n::t("can be moved and joined"), ui_type::SMALL, w::text_2()));
        });
    });
    // Text on the sheet.
    let insp = &mut *cx.insp;
    let text_rows: Vec<(TextKind, Option<usize>, Option<usize>)> = crate::inspector::SYMBOL_KINDS
        .iter()
        .map(|k| {
            let style = insp.rows.iter().position(|r| r.key == ecad_drawing_style::text::style_entry(*k).key);
            let show = ecad_drawing_style::text::show_entry(*k).and_then(|e| insp.rows.iter().position(|r| r.key == e.key));
            (*k, style, show)
        })
        .collect();
    let here = text_rows.iter().flat_map(|(_, a, b)| [*a, *b]).flatten().filter(|i| insp.rows.get(*i).is_some_and(|r| r.overridden_here())).count();
    let summary = if here == 0 {
        i18n::format("from {standard}", &[("standard", d.standard.to_string())])
    } else {
        i18n::format("{here} set here", &[("here", here.to_string())])
    };
    w::section(ui, &mut folded, full, "texts", i18n::t("Text on the sheet"), &summary, false, |ui| {
        let cols = [86.0, 30.0, 0.0, 70.0];
        ui.horizontal(|ui| {
            for (i, h) in [i18n::t("Slot"), i18n::t("On"), i18n::t("Where"), i18n::t("Size")].iter().enumerate() {
                let wd = if cols[i] == 0.0 { (ui.available_width() - cols[3] - 4.0).max(40.0) } else { cols[i] };
                let (r, _) = ui.allocate_exact_size(vec2(wd, SIZE_ROW_H), Sense::hover());
                ui.painter().text(pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, *h, w::font(ui, ui_type::SMALL), w::text_3());
            }
        });
        for (kind, style, show) in &text_rows {
            let size = d.sizes.iter().find(|(k, _)| k == kind).map(|(_, s)| s.clone()).unwrap_or_default();
            insp.text_slot(ui, *kind, slot_words(*kind), *style, *show, &size, cx.writable, out);
        }
        // The device-wide shown setting of each text, for all its symbols.
        if let Some(s) = section {
            let device_texts: Vec<_> = s
                .rows
                .iter()
                .filter(|r| matches!(r.kind, ecad_electrical::properties::RowKind::Text(_, ecad_electrical::properties::TextLevel::Device)))
                .collect();
            if !device_texts.is_empty() {
                ui.add_space(space::S);
                let set = device_texts.iter().filter(|r| !r.inherited).count();
                let summary = if set == 0 { "default".to_string() } else { i18n::format("{set} set", &[("set", set.to_string())]) };
                let id = egui::Id::unique("ecad.inspector.texts-all");
                let mut inner: std::collections::BTreeSet<String> = ui.data(|m| m.get_temp(id)).unwrap_or_default();
                w::section(
                    ui,
                    &mut inner,
                    full,
                    "texts-all",
                    &i18n::format("Every symbol of {tag}", &[("tag", d.tag.to_string())]),
                    &summary,
                    true,
                    |ui| {
                        for row in device_texts {
                            fields::prop(ui, cx.sh, &s.target, s.kind.word(), row, &crate::inspector::device::text_label(row), "");
                        }
                    },
                );
                ui.data_mut(|m| m.insert_temp(id, inner));
            }
        }
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            let why = if here == 0 { Some(i18n::t("Every text already follows the standard")) } else { None };
            if w::button(ui, i18n::t(RESET_TEXTS), false, why).clicked() {
                for i in text_rows.iter().flat_map(|(_, a, b)| [*a, *b]).flatten() {
                    if let Some(r) = insp.rows.get(i)
                        && r.overridden_here()
                        && let Some((level, target)) = r.here
                    {
                        out.push(InspectorAction::Run(r.key, crate::inspector::setdefault_line(r.key, level, target, None)));
                    }
                }
            }
        });
    });
    // The contact table under a coil.
    if let Some((s, row)) =
        section.and_then(|s| s.rows.iter().find(|r| r.key == ecad_electrical::references::devices::parse::MIRROR_KEY).map(|r| (s, r)))
    {
        let v = row.value.to_lowercase();
        let selected = if v.starts_with("below") {
            Some(0)
        } else if v.starts_with("right") {
            Some(1)
        } else if v.starts_with("off") {
            Some(2)
        } else {
            None
        };
        let summary = match selected {
            Some(0) => i18n::t("under the coil").to_string(),
            Some(1) => i18n::t("right of the coil").to_string(),
            Some(2) => "hidden".to_string(),
            _ => row.value.to_lowercase(),
        };
        let writable = cx.sh.writable && row.editable;
        w::section(ui, &mut folded, full, "contacts", i18n::t("Contact table"), &summary, false, |ui| {
            let pick = w::row(ui, i18n::t("Show"), |ui| {
                w::segmented(ui, &[i18n::t("Below"), i18n::t("Right"), i18n::t("Hidden")], selected, writable, CONTACT_TABLE, "")
            });
            if let (Some(i), Some(t)) = (pick, &s.target) {
                let word = [i18n::t("Below"), i18n::t("Right"), i18n::t("Off")].get(i).copied().unwrap_or(i18n::t("Below"));
                cx.sh.edits.push((t.clone(), row.key.clone(), Some(word.to_string())));
            }
            if selected.is_none() {
                w::row(ui, "", |ui| ui.label(w::rich(ui, &row.value, ui_type::SMALL, w::text_3())));
            } else if writable
                && let Some(t) = &s.target
                && w::row(ui, "", |ui| {
                    ui.add(egui::Label::new(w::rich(ui, i18n::t("Use the project default"), ui_type::SMALL, w::text_2())).sense(Sense::click()))
                        .clicked()
                })
            {
                cx.sh.edits.push((t.clone(), row.key.clone(), None));
            }
            w::row(ui, i18n::t("Rows"), |ui| {
                w::segmented(
                    ui,
                    &[i18n::t("Used only"), i18n::t("All contacts")],
                    Some(1),
                    false,
                    CONTACT_ROWS,
                    i18n::t(crate::inspector::device::NOT_YET),
                )
            });
            ui.add(
                egui::Label::new(w::rich(
                    ui,
                    i18n::t("Lists each contact with its type and where it is drawn, for example 13\u{2013}14 NO 2/B5."),
                    ui_type::SMALL,
                    w::text_3(),
                ))
                .wrap(),
            );
            if let Some(e) = cx.sh.errors.get(&row.key) {
                ui.label(w::rich(ui, e.to_string(), ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        });
    }
    // Line and colour: from the symbol (folded).
    w::section(ui, &mut folded, full, "line", i18n::t("Line and colour"), i18n::t("from the symbol"), true, |ui| {
        ui.add(
            egui::Label::new(w::rich(ui, i18n::t("Drawn in the symbol's own line and colour. Nothing is set here."), ui_type::SMALL, w::text_3()))
                .wrap(),
        );
    });
    cx.insp.folded = folded;
    cx.sh.view = view;
}

impl crate::inspector::Inspector {
    /// One row of Text on the sheet: the slot (a click opens Standards at its style), whether it
    /// shows, where (from the symbol), its size (a list of the styles), and Reset when set here.
    #[allow(clippy::too_many_arguments)]
    fn text_slot(
        &mut self, ui: &mut egui::Ui, kind: TextKind, words: &str, style: Option<usize>, show: Option<usize>, size: &str, writable: bool,
        out: &mut Vec<InspectorAction>,
    ) {
        let style_row = style.and_then(|i| self.rows.get(i)).cloned();
        let show_row = show.and_then(|i| self.rows.get(i)).cloned();
        ui.horizontal(|ui| {
            ui.set_min_height(w::FIELD_H + 2.0);
            // Slot: its name; a click opens Standards where its style is set.
            let (r, resp) = ui.allocate_exact_size(vec2(STYLE_WIDTH, w::FIELD_H), Sense::click());
            ui.painter().text(pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, words, w::font(ui, ui_type::BODY), w::text());
            if let Some(s) = &style_row {
                let name = format!("ecad.origin.{}", s.key);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                let from = crate::settings::standards_list::source_word(s.from);
                if resp.on_hover_text(i18n::format("Style from {from}: open Standards", &[("from", from.to_string())])).clicked() {
                    out.push(InspectorAction::Standards(s.key));
                }
            }
            // On: the shown setting at this symbol.
            let (r, resp) = ui.allocate_exact_size(vec2(SHOWN_WIDTH, w::FIELD_H), Sense::click());
            let on = show_row.as_ref().is_none_or(|s| s.value != "Hidden");
            let can = writable && show_row.as_ref().is_some_and(|s| s.here.is_some());
            let b = egui::Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), egui::Vec2::splat(ecad_widgets::tokens::size::ICON));
            let shell = ecad_widgets::SHELL;
            if on {
                ui.painter().rect_filled(
                    b,
                    ecad_widgets::style::corner(ecad_widgets::tokens::radius::CHECK),
                    ecad_widgets::color(if can { shell.accent } else { shell.text_3 }),
                );
                let c = ecad_widgets::color(shell.on_accent);
                ui.painter().line_segment([b.center() + TICK[0], b.center() + TICK[1]], egui::Stroke::new(TICK_PX, c));
                ui.painter().line_segment([b.center() + TICK[1], b.center() + TICK[2]], egui::Stroke::new(TICK_PX, c));
            } else {
                ui.painter().rect_stroke(
                    b,
                    ecad_widgets::style::corner(ecad_widgets::tokens::radius::CHECK),
                    egui::Stroke::new(BOX_PX, w::text_2()),
                    egui::StrokeKind::Inside,
                );
            }
            if let Some(s) = &show_row {
                let name = format!("ecad.inspector.{}", s.key);
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, can, on, &name));
                let resp = resp.on_hover_text(format!("{}: {}", s.label, s.value));
                if can
                    && resp.clicked()
                    && let Some((level, target)) = s.here
                {
                    out.push(InspectorAction::Run(
                        s.key,
                        crate::inspector::setdefault_line(s.key, level, target, Some(ecad_model::naming::words::flag_word(!on))),
                    ));
                }
            }
            // Where: as the symbol places it (grey: read from the drawing).
            let where_w = (ui.available_width() - 70.0 - 4.0).max(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(where_w, w::FIELD_H), Sense::hover());
            let words = if !on {
                i18n::t("Hidden")
            } else if kind == TextKind::PointLabel {
                i18n::t("At pins")
            } else {
                i18n::t("As drawn")
            };
            ui.painter().rect_filled(
                r.shrink2(vec2(ecad_widgets::tokens::space::XXS, 0.0)),
                ecad_widgets::style::corner(ecad_widgets::tokens::radius::SEGMENT),
                w::raised(),
            );
            ui.painter().text(
                pos2(r.left() + 10.0, r.center().y),
                egui::Align2::LEFT_CENTER,
                w::ellipsis(words, 14),
                w::font(ui, ui_type::BODY),
                if on { w::text_2() } else { w::text_3() },
            );
            // Size: from the style; set here, a list of the catalogue's styles.
            if let Some(s) = &style_row {
                let set = s.from != Source::Builtin && s.from != Source::Standard;
                let colour = if set { w::text() } else { w::text_2() };
                match s.here.filter(|_| writable && !s.styles.is_empty()) {
                    Some((level, target)) => {
                        let name = format!("ecad.inspector.style.{}", s.key);
                        // The box shows the size; the list names the catalogue's styles.
                        let names: Vec<&str> = s.styles.iter().map(|(_, n)| n.as_str()).collect();
                        let mut at = usize::MAX;
                        let r = Select::new(&mut at, &names, &name).placeholder(size).width(SIZE_WIDTH).show(ui);
                        let pick = r.changed().then(|| s.styles.get(at).map(|(id, _)| id.clone())).flatten();
                        r.on_hover_text(i18n::format("Style: {style}", &[("style", s.value.to_string())]));
                        if let Some(id) = pick {
                            out.push(InspectorAction::Run(s.key, crate::inspector::setdefault_line(s.key, level, target, Some(&id))));
                        }
                    }
                    None => {
                        ui.label(w::rich(ui, size, ui_type::BODY, colour))
                            .on_hover_text(i18n::format("Style: {style}", &[("style", s.value.to_string())]));
                    }
                }
            } else {
                ui.label(w::rich(ui, size, ui_type::BODY, w::text_2()));
            }
        });
        // Set here: Reset beside it, and any refusal under it.
        for r in [&style_row, &show_row].into_iter().flatten() {
            if writable
                && r.overridden_here()
                && let Some((level, target)) = r.here
            {
                ui.horizontal(|ui| {
                    ui.add_space(STYLE_WIDTH);
                    let words = if r.key.ends_with(".show") { i18n::t("Reset shown") } else { i18n::t("Reset size") };
                    let b = ui.small_button(words);
                    b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("ecad.inspector.reset.{}", r.key)));
                    if b.clicked() {
                        out.push(InspectorAction::Run(r.key, crate::inspector::setdefault_line(r.key, level, target, None)));
                    }
                });
            }
            if let Some(d) = &r.dangling {
                ui.label(w::rich(ui, d, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.warning)));
            }
            if let Some(e) = self.errors.get(r.key) {
                ui.label(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        }
    }
}
