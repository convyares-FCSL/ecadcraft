//! The Symbol level of Properties: this one drawing of the selected device. Its symbol and library update,
//! Placement (position, rotation and mirror read from the drawing; the lock that keeps it in place; its variant, others not available yet), Texts (per
//! text: shown, its position as one box that reads the stored anchor with a list to change it, and its size from
//! the standard, with Reset to standard), Connections (each connection point drawn here, its wire and what else is
//! on it), Connection points ([`super::points`]), the contact table under a coil, Line and colour (folded), and the checks about this symbol. With no
//! device selected it says so in one line.

use ecad_model::look::TextKind;
use ecad_model::registry::Source;
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Sense, pos2, vec2};

use crate::inspector::widgets as w;
use crate::inspector::{Cx, InspectorAction};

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
/// The button that makes an additional main symbol the main one.
pub(crate) const MAIN_SYMBOL: &str = "ecad.inspector.symbol.main";
/// The button that resets every text set here.
pub(crate) const RESET_TEXTS: &str = "Reset to standard";
/// A text's position box: `<POSITION>.<its row>` (the tag is row 0, then each labelled point), its shown box
/// `<POSITION>.<row>.show`.
pub const POSITION: &str = "ecad.inspector.texts";
/// Where a text sits, in the position box's list: its default place first, then the eight anchors.
const PLACES: [Option<ecad_model::Compass8>; 9] = {
    use ecad_model::Compass8 as C;
    [None, Some(C::Nw), Some(C::N), Some(C::Ne), Some(C::W), Some(C::E), Some(C::Sw), Some(C::S), Some(C::Se)]
};

/// A place's words: `Auto` (the symbol's default), `Above right`…
/// The edit buffer of the symbol's description.
const DESCRIPTION_EDIT: &str = "symbol.description";
/// The edit buffers of the contact table's offset.
const OFFSET_X: &str = "table.offset_x";
const OFFSET_Y: &str = "table.offset_y";
/// The stable id of the table's descriptions choice.
const TABLE_DESCRIPTIONS: &str = "ecad.inspector.table.descriptions";

pub(crate) fn place_words(c: Option<ecad_model::Compass8>) -> &'static str {
    use ecad_model::Compass8 as C;
    match c {
        None => tr!("properties.auto"),
        Some(C::Nw) => tr!("inspector.texts.above_left"),
        Some(C::N) => tr!("inspector.texts.above"),
        Some(C::Ne) => tr!("inspector.texts.above_right"),
        Some(C::W) => tr!("inspector.texts.left"),
        Some(C::E) => tr!("inspector.texts.right"),
        Some(C::Sw) => tr!("inspector.texts.below_left"),
        Some(C::S) => tr!("inspector.texts.below"),
        Some(C::Se) => tr!("inspector.texts.below_right"),
    }
}

/// A slot's name on the sheet.
fn slot_number_words(k: TextKind) -> &'static str {
    match k {
        TextKind::Tag => tr!("cables.editor.tag"),
        TextKind::PointLabel => tr!("inspector.layout_tab.pin_labels"),
        TextKind::Description => tr!("cables.editor.description"),
        TextKind::ManufacturerPartNo => crate::text::label(ecad_model::objects::fields::FieldId::ManufacturerPartNo.label()),
        _ => tr!("commands.actions.text"),
    }
}

/// The checks about the selected symbol: about a connection point drawn on it.
pub(crate) fn own_checks<'r>(cx: &Cx<'r>) -> Vec<&'r crate::checks::panel::Row> {
    let Some(d) = &cx.insp.device else { return Vec::new() };
    cx.checks.iter().filter(|r| matches!(r.check.object, ecad_electrical::checks::Object::ConnectionPoint(t) if d.on_symbol.contains(&t))).collect()
}

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) {
    let full = cx.full;
    let Some(d) = cx.insp.device.clone() else {
        // A wire, a cable or another object has no symbol; nothing selected, no symbol either.
        let other = cx.sh.view.sections.iter().any(|s| s.kind != ecad_electrical::properties::SectionKind::Page);
        w::empty(ui, if other { tr!("inspector.levels.no_symbol_for_this") } else { tr!("inspector.levels.no_symbol") });
        return;
    };
    let view = std::mem::take(&mut cx.sh.view);
    let section = view.sections.first().filter(|s| s.kind == ecad_electrical::properties::SectionKind::Device);
    let mut folded = std::mem::take(&mut cx.insp.folded);
    // The symbol and its library update.
    ui.add_space(space::S);
    w::row(ui, tr!("commands.actions.symbol"), |ui| {
        // A long name (another language) is cut with dots in the room left of the standard's name, never widening the panel.
        let standard = format!("\u{b7} {}", d.standard);
        let room = (ui.available_width() - crate::shell::bar::text_width(ui, &standard, ui_type::SMALL) - ui.spacing().item_spacing.x).max(40.0);
        ui.allocate_ui(vec2(room, w::FIELD_H), |ui| {
            ui.add(egui::Label::new(w::rich(ui, &d.symbol_name, ui_type::BODY, w::text())).truncate()).on_hover_text(&d.symbol_name)
        });
        ui.label(w::rich(ui, standard, ui_type::SMALL, w::text_3()));
    });
    cx.insp.show_symbol_update(ui, cx.writable, out);
    if let Some(rep) = d.rep.filter(|_| d.additional && cx.writable) {
        let label = tr!("commands.actions.make_main_symbol");
        let r = ui.add(ecad_widgets::prim::Button::new(label).small());
        ecad_widgets::prim::author_id(&r, MAIN_SYMBOL);
        if r.clicked() {
            out.push(InspectorAction::RunLine(Ok(format!("mainsymbol {}", serde_json::json!({"representation": rep.hex()})))));
        }
    }
    // A contact table selected: only its own settings.
    let table = cx.insp.table;
    if !table {
        // What this drawing is for (a contact: what it switches); the contact table prints it beside its rows.
        if let Some(rep) = d.rep {
            let label = tr!("cables.editor.description");
            let buf = cx.insp.edits.entry(DESCRIPTION_EDIT).or_insert_with(|| d.symbol_description.clone());
            let writable = cx.writable;
            let mut done = None;
            w::row(ui, label, |ui| {
                let r = ecad_widgets::control::TextEntry::new(buf, label)
                    .author_id("ecad.inspector.symbol.description")
                    .id(egui::Id::unique(("ecad.symbol.description", rep)))
                    .read_only(!writable)
                    .show(ui);
                if r.lost_focus() && buf.trim() != d.symbol_description.trim() {
                    done = Some(buf.trim().to_string());
                }
            });
            if let Some(text) = done {
                cx.insp.edits.remove(DESCRIPTION_EDIT);
                let text = if text.is_empty() { serde_json::Value::Null } else { serde_json::Value::String(text) };
                out.push(InspectorAction::RunLine(Ok(format!(
                    "contactdescription {}",
                    serde_json::json!({"representation": rep.hex(), "text": text})
                ))));
            }
        }
        // Placement.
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
                    w::read(
                        ui,
                        tr!("inspector.layout_tab.position"),
                        tr!("inspector.layout_tab.not_a_placed_symbol"),
                        "ecad.inspector.layout.position",
                    );
                }
            }
            w::read(ui, tr!("inspector.layout_tab.variant"), &d.symbol_name, "ecad.inspector.layout.variant")
                .on_hover_text(tr!("inspector.layout_tab.other_variants_not_available_yet"));
            let mut locked = d.locked;
            let label = tr!("inspector.layout_tab.lock");
            let says = if d.locked { tr!("inspector.symbol.stays_where_it_is") } else { tr!("inspector.symbol.can_be_moved") };
            w::row(ui, label, |ui| {
                ecad_widgets::control::Toggle::new(&mut locked, label)
                    .author_id("ecad.inspector.layout.lock")
                    .read_only(!cx.writable || d.rep.is_none())
                    .show(ui);
                // Wrapped in the room left, so a longer sentence never widens the panel.
                ui.add(egui::Label::new(w::rich(ui, says, ui_type::SMALL, w::text_2())).wrap());
            });
            if let Some(rep) = d.rep.filter(|_| locked != d.locked) {
                out.push(InspectorAction::RunLine(Ok(format!("locksymbols {}", serde_json::json!({"symbols": [rep.hex()], "locked": locked})))));
            }
        });
        // Texts: each slot's shown setting, position and size; under the pin labels, each labelled point's own.
        let insp = &mut *cx.insp;
        let text_rows: Vec<(TextKind, Option<usize>, Option<usize>)> = crate::inspector::SYMBOL_KINDS
            .iter()
            .map(|k| {
                let style = insp.rows.iter().position(|r| r.key == ecad_drawing_style::text::style_entry(*k).key);
                let show = ecad_drawing_style::text::show_entry(*k).and_then(|e| insp.rows.iter().position(|r| r.key == e.key));
                (*k, style, show)
            })
            .collect();
        let here =
            text_rows.iter().flat_map(|(_, a, b)| [*a, *b]).flatten().filter(|i| insp.rows.get(*i).is_some_and(|r| r.overridden_here())).count();
        let summary = if here == 0 {
            tr!("inspector.layout_tab.from_standard", standard = d.standard.to_string())
        } else {
            tr!("inspector.layout_tab.here_set_here", here = here.to_string())
        };
        w::section(ui, &mut folded, full, "texts", tr!("inspector.texts.title"), &summary, false, |ui| {
            // The slot column fits the longest slot name in the language shown, up to its share of the panel.
            let widest = text_rows
                .iter()
                .map(|(k, _, _)| crate::shell::bar::text_width(ui, slot_number_words(*k), ui_type::BODY))
                .chain([crate::shell::bar::text_width(ui, tr!("inspector.layout_tab.slot"), ui_type::SMALL)])
                .fold(0.0_f32, f32::max);
            let slot_w = (widest + ecad_widgets::tokens::space::S).clamp(STYLE_WIDTH, (ui.available_width() * SLOT_SHARE).max(STYLE_WIDTH));
            let cols = [slot_w, SHOWN_WIDTH, 0.0, SIZE_COLUMN];
            ui.horizontal(|ui| {
                for (i, h) in
                    [tr!("inspector.layout_tab.slot"), tr!("inspector.layout_tab.on"), tr!("inspector.layout_tab.position"), tr!("cables.list.size")]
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
                insp.text_slot(ui, *kind, (slot_number_words(*kind), slot_w), *style, *show, &size, cx.writable, out);
                if *kind == TextKind::PointLabel {
                    insp.point_labels(ui, slot_w, cx.writable, out);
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
        // Connections: each connection point drawn on this symbol.
        let here: Vec<&crate::inspector::ConnRow> = d.connections.iter().filter(|c| c.on_symbol).collect();
        let connected = here.iter().filter(|c| !c.open).count();
        if std::mem::take(&mut cx.insp.scroll_to_connections) {
            folded.set_folded("connections", false, false);
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        w::section(ui, &mut folded, full, "connections", tr!("inspector.device.connections"), &connected.to_string(), false, |ui| {
            if here.is_empty() {
                ui.label(w::rich(ui, tr!("inspector.device.no_connection_points"), ui_type::SMALL, w::text_3()));
            }
            for (i, c) in here.iter().enumerate() {
                crate::inspector::device::connection_row(ui, c, i);
            }
        });
        // Connection points: what is set on each.
        if !d.points.is_empty() {
            let insp = &mut *cx.insp;
            let writable = cx.writable;
            let polarity =
                section.and_then(|s| s.rows.iter().find(|r| r.key == ecad_electrical::devices::polarity::HAS_POLARITY_KEY).map(|r| (s, r)));
            let sh = &mut *cx.sh;
            w::section(ui, &mut folded, full, "points", tr!("library.details.connection_points"), &d.points.len().to_string(), true, |ui| {
                if let Some((s, row)) = polarity
                    && let Some(value) = crate::inspector::points::polarity_switch(ui, row, sh.writable && row.editable)
                    && let Some(t) = &s.target
                {
                    sh.edits.push((t.clone(), row.key.clone(), value.map(String::from)));
                }
                insp.show_points(ui, &d, writable, out);
            });
        }
    }
    // The contact table under a coil.
    if table {
        folded.set_folded("contacts", false, false);
    }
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
            _ => row.said(&row.value).map_or_else(|| row.value.clone(), crate::text::said),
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
            // Where it sits: millimetres from the coil, as dragging it writes.
            if let Some(t) = &s.target {
                let shown = d.table_offset.map(|(x, y)| (format!("{x}"), format!("{y}"))).unwrap_or_default();
                let mut done = false;
                w::row(ui, tr!("inspector.layout_tab.offset"), |ui| {
                    for (key, current, id) in
                        [(OFFSET_X, &shown.0, "ecad.inspector.table.offset_x"), (OFFSET_Y, &shown.1, "ecad.inspector.table.offset_y")]
                    {
                        let buf = cx.insp.edits.entry(key).or_insert_with(|| current.clone());
                        let r = ecad_widgets::control::TextEntry::new(buf, tr!("inspector.layout_tab.offset"))
                            .author_id(id)
                            .width(60.0)
                            .number("mm")
                            .read_only(!writable)
                            .show(ui);
                        done |= r.lost_focus() && buf.trim() != current.trim();
                    }
                });
                if done {
                    let x = cx.insp.edits.remove(OFFSET_X).unwrap_or_else(|| shown.0.clone());
                    let y = cx.insp.edits.remove(OFFSET_Y).unwrap_or_else(|| shown.1.clone());
                    let (x, y) = (if x.trim().is_empty() { "0".into() } else { x }, if y.trim().is_empty() { "0".into() } else { y });
                    cx.sh.edits.push((t.clone(), row.key.clone(), Some(format!("at {},{}", x.trim(), y.trim()))));
                }
            }
            // Whether it prints the contacts' descriptions.
            if let (Some(t), Some(dr)) = (&s.target, s.rows.iter().find(|r| r.key == ecad_electrical::references::devices::parse::DESCRIPTIONS_KEY)) {
                let selected = match dr.value.as_str() {
                    "shown" => Some(1),
                    "hidden" => Some(2),
                    _ => Some(0),
                };
                let pick = w::row(ui, tr!("inspector.layout_tab.descriptions"), |ui| {
                    w::segmented(
                        ui,
                        &[tr!("inspector.checks_tab.project"), tr!("settings.text_styles.shown"), tr!("inspector.layout_tab.hidden")],
                        selected,
                        writable,
                        TABLE_DESCRIPTIONS,
                        "",
                    )
                });
                if let Some(i) = pick.filter(|i| Some(*i) != selected) {
                    let word = match i {
                        1 => Some("shown".to_string()),
                        2 => Some("hidden".to_string()),
                        _ => None,
                    };
                    cx.sh.edits.push((t.clone(), dr.key.clone(), word));
                }
            }
            // Which contacts it lists: the used ones or all, unless the project says.
            if let (Some(t), Some(rr)) = (&s.target, s.rows.iter().find(|r| r.key == ecad_electrical::references::devices::parse::ROWS_KEY)) {
                use ecad_model::Word;
                use ecad_model::objects::devices::TableRows;
                let selected = match TableRows::parse(&rr.value) {
                    None => 0,
                    Some(TableRows::Used) => 1,
                    Some(TableRows::All) => 2,
                };
                let pick = w::row(ui, tr!("inspector.layout_tab.rows"), |ui| {
                    w::segmented(
                        ui,
                        &[tr!("inspector.checks_tab.project"), tr!("inspector.layout_tab.used_only"), tr!("inspector.layout_tab.all_contacts")],
                        Some(selected),
                        writable,
                        CONTACT_ROWS,
                        "",
                    )
                });
                if let Some(i) = pick.filter(|i| *i != selected) {
                    let word = match i {
                        1 => Some(TableRows::Used),
                        2 => Some(TableRows::All),
                        _ => None,
                    };
                    cx.sh.edits.push((t.clone(), rr.key.clone(), word.map(|w| w.word().to_string())));
                }
            }
            ui.add(egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.lists_each_contact_with_its_type"), ui_type::SMALL, w::text_3())).wrap());
            for e in [row.key.as_str(), ecad_electrical::references::devices::parse::ROWS_KEY].iter().filter_map(|k| cx.sh.errors.get(*k)) {
                ui.label(w::rich(ui, e.to_string(), ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        });
    }
    if !table {
        w::section(
            ui,
            &mut folded,
            full,
            "line",
            tr!("inspector.layout_tab.line_and_colour"),
            tr!("inspector.layout_tab.from_the_symbol"),
            true,
            |ui| {
                ui.add(egui::Label::new(w::rich(ui, tr!("inspector.layout_tab.drawn_in_the_symbol_s_own"), ui_type::SMALL, w::text_3())).wrap());
            },
        );
    }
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
            // Where: the tag's position box (its stored place, with the list to change it); another slot as the
            // symbol places it (grey: read from the drawing).
            let where_w = (ui.available_width() - SIZE_COLUMN - 4.0).max(40.0);
            let tag = (kind == TextKind::Tag).then(|| self.texts.clone()).flatten().and_then(|st| st.rows.first().cloned().map(|r| (st.rep, r)));
            if let Some((rep, row)) = tag.filter(|(_, r)| r.connection_point.is_none()) {
                position_box(ui, rep, 0, &row, where_w, writable, out);
            } else {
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
            }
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

impl crate::inspector::Inspector {
    /// Under Pin labels: each labelled point of the symbol, its own shown box and position box.
    fn point_labels(&mut self, ui: &mut egui::Ui, slot_w: f32, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(st) = self.texts.clone() else { return };
        for (i, row) in st.rows.iter().enumerate().filter(|(_, r)| r.connection_point.is_some()) {
            ui.horizontal(|ui| {
                ui.set_min_height(w::FIELD_H + 2.0);
                let (r, _) = ui.allocate_exact_size(vec2(slot_w, w::FIELD_H), Sense::hover());
                ui.painter().text(
                    pos2(r.left() + space::M, r.center().y),
                    egui::Align2::LEFT_CENTER,
                    &row.name,
                    w::font(ui, ui_type::SMALL),
                    w::text_2(),
                );
                let mut on = row.shown;
                let id = format!("{POSITION}.{i}.show");
                let name = tr!("inspector.texts.show", name = row.name.clone());
                ui.allocate_ui(vec2(SHOWN_WIDTH, w::FIELD_H), |ui| {
                    ui.add_enabled_ui(writable, |ui| ecad_widgets::control::Toggle::new(&mut on, &name).author_id(&id).show(ui));
                });
                if on != row.shown {
                    out.push(place_line(st.rep, row, None, None, Some(on)));
                }
                let where_w = (ui.available_width() - SIZE_COLUMN - 4.0).max(40.0);
                position_box(ui, st.rep, i, row, where_w, writable, out);
            });
        }
    }
}

/// The `textplace` run for text `row` of symbol `rep`: a new anchor, back to its default place, or shown.
fn place_line(
    rep: ecad_model::RepresentationId, row: &crate::inspector::TextRow, anchor: Option<ecad_model::Compass8>, reset: Option<bool>,
    shown: Option<bool>,
) -> InspectorAction {
    use ecad_electrical::styles::commands::text_places::{PlacedText, Textplace, TextplaceParams};
    let p = TextplaceParams {
        representation: Some(rep),
        wire: None,
        route: None,
        cable: None,
        leg: None,
        place: None,
        another: None,
        kind: Some(if row.connection_point.is_some() { PlacedText::PointLabel } else { PlacedText::Tag }),
        connection_point: row.connection_point,
        anchor,
        at: None,
        justify: None,
        shown,
        reset,
        rotation: None,
    };
    InspectorAction::RunLine(ecad_engine::commands::line::<Textplace>(&p).map_err(crate::AppError::from))
}

/// A text's position: one box that names where it is now, read from its stored place (`Above right`, `Auto`, or
/// `Moved by hand` after a drag away from the anchors), and lists the places to put it (its stable id
/// `<POSITION>.<i>`).
fn position_box(
    ui: &mut egui::Ui, rep: ecad_model::RepresentationId, i: usize, row: &crate::inspector::TextRow, width: f32, writable: bool,
    out: &mut Vec<InspectorAction>,
) {
    let names: Vec<&str> = PLACES.iter().map(|c| place_words(*c)).collect();
    let now = if row.free { usize::MAX } else { PLACES.iter().position(|c| *c == row.anchor).unwrap_or(0) };
    let mut at = now;
    let id = format!("{POSITION}.{i}");
    let label = tr!("inspector.texts.position", name = row.name.clone());
    let r = Select::new(&mut at, &names, &label)
        .author_id(&id)
        .placeholder(tr!("inspector.texts.moved_by_hand"))
        .read_only(!writable)
        .width(width - 2.0 * space::XXS)
        .show(ui);
    if r.changed()
        && at != now
        && let Some(place) = PLACES.get(at)
    {
        out.push(match place {
            Some(a) => place_line(rep, row, Some(*a), None, None),
            None => place_line(rep, row, None, Some(true), None),
        });
    }
}
