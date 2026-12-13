//! The Layout tab: how this symbol is drawn. Placement (position, rotation
//! and mirror read from the drawing; variant and lock not available yet), Text on the sheet (per
//! slot: shown, where, and its size from the standard, with Reset to standard), the contact table
//! under a coil, and Line and colour (folded). For anything else it shows the defaults that apply
//! to what is selected, folded the same way.

use ecad_model::look::TextKind;
use ecad_model::registry::Source;
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::inspector::widgets as w;
use crate::inspector::{Cx, InspectorAction, fields};

/// A text size row's height.
const SIZE_ROW_H: f32 = 18.0;
/// The slot column's least width, and the most of the panel it takes (a longer name wraps), and the Shown
/// column's (its check box).
const STYLE_WIDTH: f32 = 86.0;
const SLOT_SHARE: f32 = 0.4;
const SHOWN_WIDTH: f32 = 30.0;
/// The Shown check: its tick and stroke, and an empty box's stroke, px.
const TICK: [egui::Vec2; 3] = [egui::vec2(-4.0, 0.0), egui::vec2(-1.0, 3.0), egui::vec2(4.0, -3.0)];
const TICK_PX: f32 = 1.6;
const BOX_PX: f32 = 1.2;

/// The text size box: a size such as 3.5 and its chevron; the Size column round it.
const SIZE_WIDTH: f32 = 52.0;
const SIZE_COLUMN: f32 = 70.0;

/// The segmented controls' stable ids (each segment's author id is `<id>.<its text in lower case>`).
pub const ROTATION: &str = "ecad.inspector.layout.rotation";
pub(crate) const MIRROR: &str = "ecad.inspector.layout.mirror";
pub const CONTACT_TABLE: &str = "ecad.inspector.layout.contacts";
pub(crate) const CONTACT_ROWS: &str = "ecad.inspector.layout.contact-rows";
/// The button that resets every text set here.
pub(crate) const RESET_TEXTS: &str = "Reset to standard";

/// A slot's name on the sheet.
fn slot_words(k: TextKind) -> &'static str {
    match k {
        TextKind::Tag => tr!("cables.editor.tag"),
        TextKind::PointLabel => tr!("inspector.layout_tab.pin_labels"),
        TextKind::Description => tr!("cables.editor.description"),
        TextKind::PartNumber => tr!("cables.editor.part_number"),
        _ => tr!("commands.actions.text"),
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
        w::section(ui, &mut folded, full, "defaults", tr!("inspector.layout_tab.how_it_is_drawn"), &summary, false, |ui| {
            if rows == 0 {
                ui.label(w::rich(ui, tr!("inspector.layout_tab.nothing_here_is_drawn_from_defaults"), ui_type::SMALL, w::text_3()));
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
    w::section(ui, &mut folded, full, "placement", tr!("inspector.layout_tab.placement"), &d.place, false, |ui| {
        let why = tr!("inspector.layout_tab.read_from_the_drawing_move_rotate");
        match d.placed {
            Some(p) => {
                w::read(
                    ui,
                    tr!("inspector.layout_tab.position"),
                    &tr!("inspector.layout_tab.x_x_y_y_mm", x = format!("{:.1}", p.x), y = format!("{:.1}", p.y)),
                    "ecad.inspector.layout.position",
                )
                .on_hover_text(why);
                let rot = [0.0, 90.0, 180.0, 270.0].iter().position(|a| (p.rotation - a).abs() < 0.01);
                w::row(ui, tr!("inspector.layout_tab.rotation"), |ui| {
                    w::segmented(ui, &["0\u{b0}", "90\u{b0}", "180\u{b0}", "270\u{b0}"], rot, false, ROTATION, why)
                });
                w::row(ui, tr!("commands.actions.mirror"), |ui| {
                    w::segmented(
                        ui,
                        &[tr!("cables.editor.none"), tr!("inspector.layout_tab.across"), tr!("inspector.layout_tab.up_down")],
                        Some(usize::from(p.mirror)),
                        false,
                        MIRROR,
                        why,
                    )
                });
            }
            None => {
                w::read(ui, tr!("inspector.layout_tab.position"), tr!("inspector.layout_tab.not_a_placed_symbol"), "ecad.inspector.layout.position");
            }
        }
        w::read(ui, tr!("inspector.layout_tab.variant"), &d.symbol_name, "ecad.inspector.layout.variant")
            .on_hover_text(tr!("inspector.layout_tab.other_variants_not_available_yet"));
        w::row(ui, tr!("inspector.layout_tab.lock"), |ui| {
            let mut locked = false;
            ecad_widgets::control::Toggle::new(&mut locked, tr!("inspector.layout_tab.lock"))
                .author_id("ecad.inspector.layout.lock")
                .read_only(true)
                .show(ui)
                .on_hover_text(crate::text::label(crate::inspector::device::NOT_YET));
            // Wrapped in the room left, so a longer sentence never widens the panel.
            ui.add(egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.can_be_moved_and_joined"), ui_type::SMALL, w::text_2())).wrap());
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
        tr!("inspector.layout_tab.from_standard", standard = d.standard.to_string())
    } else {
        tr!("inspector.layout_tab.here_set_here", here = here.to_string())
    };
    w::section(ui, &mut folded, full, "texts", tr!("inspector.layout_tab.text_on_the_sheet"), &summary, false, |ui| {
        // The slot column fits the longest slot name in the language shown, up to its share of the panel.
        let widest = text_rows
            .iter()
            .map(|(k, _, _)| crate::shell::bar::text_width(ui, slot_words(*k), ui_type::BODY))
            .chain([crate::shell::bar::text_width(ui, tr!("inspector.layout_tab.slot"), ui_type::SMALL)])
            .fold(0.0_f32, f32::max);
        let slot_w = (widest + ecad_widgets::tokens::space::S).clamp(STYLE_WIDTH, (ui.available_width() * SLOT_SHARE).max(STYLE_WIDTH));
        let cols = [slot_w, SHOWN_WIDTH, 0.0, SIZE_COLUMN];
        ui.horizontal(|ui| {
            for (i, h) in
                [tr!("inspector.layout_tab.slot"), tr!("inspector.layout_tab.on"), tr!("inspector.layout_tab.where"), tr!("cables.list.size")]
                    .iter()
                    .enumerate()
            {
                let wd = if cols[i] == 0.0 { (ui.available_width() - cols[3] - 4.0).max(40.0) } else { cols[i] };
                let (r, _) = ui.allocate_exact_size(vec2(wd, SIZE_ROW_H), Sense::hover());
                ui.painter().text(pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, *h, w::font(ui, ui_type::SMALL), w::text_3());
            }
        });
        for (kind, style, show) in &text_rows {
            let size = d.sizes.iter().find(|(k, _)| k == kind).map(|(_, s)| s.clone()).unwrap_or_default();
            insp.text_slot(ui, *kind, (slot_words(*kind), slot_w), *style, *show, &size, cx.writable, out);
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
                let summary = if set == 0 { tr!("power.detail.default").to_string() } else { tr!("inspector.device.set_set", set = set.to_string()) };
                let id = egui::Id::unique("ecad.inspector.texts-all");
                let mut inner: std::collections::BTreeSet<String> = ui.data(|m| m.get_temp(id)).unwrap_or_default();
                w::section(
                    ui,
                    &mut inner,
                    full,
                    "texts-all",
                    &tr!("inspector.layout_tab.every_symbol_of_tag", tag = d.tag.to_string()),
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
            let why = if here == 0 { Some(tr!("inspector.layout_tab.every_text_already_follows_the_standard")) } else { None };
            if w::button(ui, crate::text::label(RESET_TEXTS), false, why).clicked() {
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
            Some(0) => tr!("inspector.layout_tab.under_the_coil").to_string(),
            Some(1) => tr!("inspector.layout_tab.right_of_the_coil").to_string(),
            Some(2) => tr!("inspector.layout_tab.hidden").to_string(),
            _ => crate::text::sentence(&row.value, "properties.value.").unwrap_or_else(|| row.value.clone()),
        };
        let writable = cx.sh.writable && row.editable;
        w::section(ui, &mut folded, full, "contacts", tr!("inspector.layout_tab.contact_table"), &summary, false, |ui| {
            let pick = w::row(ui, tr!("checks.panel.show_2"), |ui| {
                w::segmented(
                    ui,
                    &[tr!("inspector.layout_tab.below"), tr!("inspector.layout_tab.right"), tr!("inspector.layout_tab.hidden")],
                    selected,
                    writable,
                    CONTACT_TABLE,
                    "",
                )
            });
            if let (Some(i), Some(t)) = (pick, &s.target) {
                // The command's own words, whatever language is shown.
                use ecad_electrical::references::devices::parse::Placement;
                let word = [Placement::Below, Placement::Right, Placement::Off].get(i).copied().unwrap_or(Placement::Below).word();
                cx.sh.edits.push((t.clone(), row.key.clone(), Some(word)));
            }
            if selected.is_none() {
                w::row(ui, "", |ui| ui.label(w::rich(ui, &summary, ui_type::SMALL, w::text_3())));
            } else if writable
                && let Some(t) = &s.target
                && w::row(ui, "", |ui| {
                    ui.add(
                        egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.use_the_project_default"), ui_type::SMALL, w::text_2()))
                            .sense(Sense::click()),
                    )
                    .clicked()
                })
            {
                cx.sh.edits.push((t.clone(), row.key.clone(), None));
            }
            w::row(ui, tr!("inspector.layout_tab.rows"), |ui| {
                w::segmented(
                    ui,
                    &[tr!("inspector.layout_tab.used_only"), tr!("inspector.layout_tab.all_contacts")],
                    Some(1),
                    false,
                    CONTACT_ROWS,
                    crate::text::label(crate::inspector::device::NOT_YET),
                )
            });
            ui.add(egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.lists_each_contact_with_its_type"), ui_type::SMALL, w::text_3())).wrap());
            if let Some(e) = cx.sh.errors.get(&row.key) {
                ui.label(w::rich(ui, e.to_string(), ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        });
    }
    // Line and colour: from the symbol (folded).
    w::section(ui, &mut folded, full, "line", tr!("inspector.layout_tab.line_and_colour"), tr!("inspector.layout_tab.from_the_symbol"), true, |ui| {
        ui.add(egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.drawn_in_the_symbol_s_own"), ui_type::SMALL, w::text_3())).wrap());
    });
    cx.insp.folded = folded;
    cx.sh.view = view;
}

impl crate::inspector::Inspector {
    /// One row of Text on the sheet: the slot (a click opens Standards at its style), whether it
    /// shows, where (from the symbol), its size (a list of the styles), and Reset when set here.
    #[allow(clippy::too_many_arguments)]
    fn text_slot(
        &mut self, ui: &mut egui::Ui, kind: TextKind, (words, slot_w): (&str, f32), style: Option<usize>, show: Option<usize>, size: &str,
        writable: bool, out: &mut Vec<InspectorAction>,
    ) {
        let style_row = style.and_then(|i| self.rows.get(i)).cloned();
        let show_row = show.and_then(|i| self.rows.get(i)).cloned();
        ui.horizontal(|ui| {
            ui.set_min_height(w::FIELD_H + 2.0);
            // Slot: its name; a click opens Standards where its style is set.
            // A name longer than its column wraps onto another line and the row grows, so it never runs into the check box.
            let name = ui.painter().layout(words.to_string(), w::font(ui, ui_type::BODY), w::text(), slot_w);
            let (r, resp) = ui.allocate_exact_size(vec2(slot_w, name.size().y.max(w::FIELD_H)), Sense::click());
            ui.painter().galley(pos2(r.left(), r.center().y - name.size().y / 2.0), name, w::text());
            if let Some(s) = &style_row {
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
                ecad_widgets::prim::author_id(&resp, &format!("ecad.origin.{}", s.key));
                let from = crate::settings::standards_list::source_word(s.from);
                if resp.on_hover_text(tr!("inspector.layout_tab.style_from_from_open_standards", from = from.to_string())).clicked() {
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
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, can, on, crate::text::label(&s.label)));
                ecad_widgets::prim::author_id(&resp, &format!("ecad.inspector.{}", s.key));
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
            let where_w = (ui.available_width() - SIZE_COLUMN - 4.0).max(40.0);
            let (r, _) = ui.allocate_exact_size(vec2(where_w, w::FIELD_H), Sense::hover());
            let words = if !on {
                tr!("inspector.layout_tab.hidden")
            } else if kind == TextKind::PointLabel {
                tr!("inspector.layout_tab.at_pins")
            } else {
                tr!("inspector.layout_tab.as_drawn")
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
                        let id = format!("ecad.inspector.style.{}", s.key);
                        // The box shows the size; the list names the catalogue's styles.
                        let names: Vec<&str> = s.styles.iter().map(|(_, n)| n.as_str()).collect();
                        let mut at = usize::MAX;
                        let words = crate::text::label(&s.label);
                        let r = Select::new(&mut at, &names, words).author_id(&id).placeholder(size).width(SIZE_WIDTH).show(ui);
                        let pick = r.changed().then(|| s.styles.get(at).map(|(id, _)| id.clone())).flatten();
                        r.on_hover_text(tr!("inspector.layout_tab.style_style", style = s.value.to_string()));
                        if let Some(id) = pick {
                            out.push(InspectorAction::Run(s.key, crate::inspector::setdefault_line(s.key, level, target, Some(&id))));
                        }
                    }
                    None => {
                        ui.label(w::rich(ui, size, ui_type::BODY, colour))
                            .on_hover_text(tr!("inspector.layout_tab.style_style", style = s.value.to_string()));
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
                    ui.add_space(slot_w);
                    let words =
                        if r.key.ends_with(".show") { tr!("inspector.layout_tab.reset_shown") } else { tr!("inspector.layout_tab.reset_size") };
                    let b = ui.small_button(words);
                    ecad_widgets::prim::author_id(&b, &format!("ecad.inspector.reset.{}", r.key));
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
