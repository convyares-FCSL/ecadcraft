//! The Device tab: a one-line status of this device's own checks, then
//! Identity, Parts, Where it is drawn, Connections, and Notes and attributes, each folding to a
//! one-line summary. With anything other than one device selected (nothing: the page; a wire, a
//! cable…) it shows that object's properties in the same folding sections.

use ecad_electrical::properties::Row;
use ecad_electrical::properties::{Button, DevicePlace, Section, SectionKind};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{radius, space, ui_type};
use eframe::egui::{self, Rect, Sense, pos2, vec2};
use {ecad_electrical::checks::Object, ecad_electrical::checks::Severity};

use crate::inspector::widgets as w;
use crate::inspector::{Cx, InspectorAction, fields};

/// A part's card, and the box with its quantity.
const PART_CARD_H: f32 = 46.0;
const QUANTITY_BOX: egui::Vec2 = egui::vec2(24.0, 22.0);
/// A row in the drawn-at and connection lists.
const ROW_H: f32 = 26.0;

/// Stable ids (author ids): the own-checks pill, and the rows of "Where it is drawn" and Connections
/// (`<id>.<n>`).
pub const OWN_CHECKS: &str = "ecad.inspector.own-checks";
pub const DRAWN_ROW: &str = "ecad.inspector.drawn.row";
pub(crate) const CONNECTION_ROW: &str = "ecad.inspector.connection.row";
/// What a button that has nothing behind it yet says.
pub(crate) const NOT_YET: &str = "Not available yet";
/// The Texts section's controls: `<name>.<row>.<anchor>` per compass segment, `<name>.<row>.show` per toggle.
pub(crate) const TEXTS: &str = "ecad.inspector.texts";

/// The compass's three rows: the anchors around the symbol, "auto" (its default place) in the middle.
const COMPASS: [[Option<ecad_model::Compass8>; 3]; 3] = {
    use ecad_model::Compass8 as C;
    [[Some(C::Nw), Some(C::N), Some(C::Ne)], [Some(C::W), None, Some(C::E)], [Some(C::Sw), Some(C::S), Some(C::Se)]]
};

/// A compass segment's words.
fn anchor_words(c: Option<ecad_model::Compass8>) -> String {
    use ecad_model::Compass8 as C;
    let word = match c {
        None => return tr!("properties.auto").to_string(),
        Some(C::N) => "N",
        Some(C::Ne) => "NE",
        Some(C::E) => "E",
        Some(C::Se) => "SE",
        Some(C::S) => "S",
        Some(C::Sw) => "SW",
        Some(C::W) => "W",
        Some(C::Nw) => "NW",
    };
    word.to_string()
}

/// The selected symbol's Texts: per text (its tag, each label) a compass of eight anchors around "Auto" and Show.
fn texts(ui: &mut egui::Ui, cx: &mut Cx<'_>, folded: &mut std::collections::BTreeSet<String>, out: &mut Vec<InspectorAction>) {
    use ecad_electrical::styles::commands::text_places::{PlacedText, Textplace, TextplaceParams};
    let Some(st) = cx.insp.texts.clone() else { return };
    let hidden = st.rows.iter().filter(|r| !r.shown).count();
    let summary =
        if hidden == 0 { tr!("inspector.texts.all_shown").to_string() } else { tr!("inspector.texts.hidden_count", count = hidden.to_string()) };
    let writable = cx.writable;
    w::section(ui, folded, cx.full, "texts", tr!("inspector.texts.title"), &summary, true, |ui| {
        for (i, row) in st.rows.iter().enumerate() {
            let params = |anchor: Option<ecad_model::Compass8>, reset: Option<bool>, shown: Option<bool>| TextplaceParams {
                representation: st.rep,
                kind: Some(if row.connection_point.is_some() { PlacedText::PointLabel } else { PlacedText::Tag }),
                connection_point: row.connection_point,
                anchor,
                at: None,
                justify: None,
                shown,
                reset,
            };
            let name = format!("{TEXTS}.{i}");
            w::row(ui, &tr!("inspector.texts.position", name = row.name.clone()), |ui| {
                ui.vertical(|ui| {
                    for line in COMPASS {
                        let owned: Vec<String> = line.iter().map(|c| anchor_words(*c)).collect();
                        let words: Vec<&str> = owned.iter().map(String::as_str).collect();
                        let now = if row.free { None } else { line.iter().position(|c| *c == row.anchor) };
                        let mut sel = now.unwrap_or(usize::MAX);
                        let r = ui.add_enabled(writable, ecad_widgets::prim::Segmented::new(&mut sel, &words).name(&name));
                        if r.changed()
                            && let Some(c) = line.get(sel)
                        {
                            let p = match c {
                                Some(a) => params(Some(*a), None, None),
                                None => params(None, Some(true), None),
                            };
                            out.push(InspectorAction::RunLine(ecad_engine::commands::line::<Textplace>(&p).map_err(crate::AppError::from)));
                        }
                    }
                });
            });
            w::row(ui, &tr!("inspector.texts.show", name = row.name.clone()), |ui| {
                let mut on = row.shown;
                let show = format!("{name}.show");
                ui.add_enabled_ui(writable, |ui| ecad_widgets::control::Toggle::new(&mut on, &show).show(ui));
                if on != row.shown {
                    let p = params(None, None, Some(on));
                    out.push(InspectorAction::RunLine(ecad_engine::commands::line::<Textplace>(&p).map_err(crate::AppError::from)));
                }
            });
        }
    });
}

/// A row the Layout tab draws.
pub(crate) fn on_layout_tab(row: &Row) -> bool {
    row.key == ecad_electrical::references::devices::parse::MIRROR_KEY || is_text(row)
}

/// A row that is the visibility of one kind of text.
pub(crate) fn is_text(row: &Row) -> bool {
    matches!(row.kind, ecad_electrical::properties::RowKind::Text(..))
}

/// The device's own checks: about it or one of its connection points.
pub(crate) fn own_checks<'r>(cx: &Cx<'r>) -> Vec<&'r crate::checks::panel::Row> {
    let Some(d) = &cx.insp.device else { return Vec::new() };
    let Some(c) = d.component else { return Vec::new() };
    cx.checks
        .iter()
        .filter(|r| match r.check.object {
            Object::Device(x) => x == c,
            Object::ConnectionPoint(t) => d.connection_points.contains(&t),
            _ => false,
        })
        .collect()
}

pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) {
    let view = std::mem::take(&mut cx.sh.view);
    match (&cx.insp.device, view.sections.first()) {
        (Some(_), Some(s)) if s.kind == SectionKind::Device => device(ui, cx, s, out),
        _ => {
            for s in &view.sections {
                generic(ui, cx, s);
            }
            if view.sections.is_empty() {
                ui.add_space(space::M);
                ui.label(w::rich(ui, tr!("inspector.device.nothing_to_show_for_this_selection"), ui_type::SMALL, w::text_3()));
            }
            // A symbol that is not a device's main view still shows its symbol's update.
            cx.insp.show_symbol_update(ui, cx.writable, out);
        }
    }
    cx.sh.view = view;
}

/// The section title of a kind of object.
pub(crate) fn kind_title(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Page => tr!("history.panel.this_page"),
        SectionKind::Wire => tr!("cables.list.wire"),
        SectionKind::Line => tr!("commands.actions.line"),
        SectionKind::Cable => tr!("cables.list.cable"),
        SectionKind::Reference => tr!("inspector.device.reference"),
        SectionKind::Box => tr!("commands.actions.location_box"),
        SectionKind::Continuation => tr!("commands.actions.continuation"),
        SectionKind::JumperBar => tr!("inspector.device.jumper_bar"),
        SectionKind::Device => tr!("devices.panel.devices"),
        SectionKind::Objects => tr!("developer.debugger.selection"),
    }
}

/// What a section is about, by name: the words after its kind in the title (`-W01` of `CABLE -W01`), else a
/// wire's number; empty when neither says one. The kind itself is the section's heading, so it is never repeated.
pub(crate) fn section_name(s: &Section) -> String {
    const KINDS: [&str; 8] = ["LOCATION BOX", "CABLE REFERENCE", "JUMPER BAR", "CONTINUATION", "PAGE", "WIRE", "LINE", "CABLE"];
    let t = s.shown_title();
    let rest = KINDS.iter().find_map(|k| t.strip_prefix(k)).unwrap_or(t).trim();
    if !rest.is_empty() || s.kind != SectionKind::Wire {
        return rest.to_string();
    }
    s.rows.iter().find(|r| r.key == ecad_model::connectivity::wiring::WIRE_NUMBER_KEY && !r.varies).map(|r| r.value.clone()).unwrap_or_default()
}

/// A text row's name (`Pin labels`, `Tag`…).
pub(crate) fn text_label(row: &Row) -> String {
    match row.kind {
        ecad_electrical::properties::RowKind::Text(k, _) => k.shown_name(),
        ecad_electrical::properties::RowKind::Value => row.label.clone(),
    }
}

/// Any section: its rows, note and buttons in one folding section; its texts' shown settings in
/// a second one, folded.
fn generic(ui: &mut egui::Ui, cx: &mut Cx<'_>, s: &Section) {
    // This page: its number and title at the right, as the Browser writes them.
    let summary = match (&cx.insp.page_words, s.kind) {
        (Some(p), SectionKind::Page) => format!("{} \u{b7} {}", crate::shell::left::two_digits(&p.0), p.1),
        (None, SectionKind::Page) => String::new(),
        _ => section_name(s),
    };
    let full = cx.full;
    let sh = &mut *cx.sh;
    let (texts, rows): (Vec<&Row>, Vec<&Row>) = s.rows.iter().partition(|r| is_text(r));
    w::section(ui, &mut cx.insp.folded, full, s.kind.word(), kind_title(s.kind), &summary, false, |ui| {
        for row in rows {
            fields::prop(ui, sh, &s.target, s.kind.word(), row, &row.label, if row.inherited { tr!("inspector.device.from_project") } else { "" });
        }
        if let Some(n) = &s.note {
            ui.label(w::rich(ui, n, ui_type::SMALL, w::text_3()));
        }
        fields::buttons(ui, sh, &s.buttons);
    });
    if !texts.is_empty() {
        let set = texts.iter().filter(|r| !r.inherited).count();
        let summary = if set == 0 { tr!("power.detail.default").to_string() } else { tr!("inspector.device.set_set", set = set.to_string()) };
        let id = format!("{}-texts", s.kind.word());
        w::section(ui, &mut cx.insp.folded, full, &id, tr!("inspector.device.texts_shown"), &summary, true, |ui| {
            for row in texts {
                fields::prop(ui, sh, &s.target, s.kind.word(), row, &text_label(row), "");
            }
        });
    }
}

/// The hint beside an Identity row, in the language shown: a tag's state (`fixed`, else `auto`), `device` for an override
/// showing the device's own location, `?` for an unset function or location (stored on the
/// device or nothing; never inherited).
fn identity_hint(row: &Row) -> &'static str {
    if row.key == ecad_model::naming::tag::TAG_KEY {
        let word = if row.tag_state == Some(ecad_model::naming::tag::TagState::Fixed) { "fixed" } else { "auto" };
        return crate::text::label(word);
    }
    if row.inherited {
        return crate::text::label("device");
    }
    if row.value.is_empty() && ecad_electrical::locations::designations::Aspect::of_property(&row.key).is_some() {
        return "?";
    }
    ""
}

fn find<'s>(s: &'s Section, key: &str) -> Option<&'s Row> {
    s.rows.iter().find(|r| r.key == key)
}

fn device(ui: &mut egui::Ui, cx: &mut Cx<'_>, s: &Section, out: &mut Vec<InspectorAction>) {
    let Some(d) = cx.insp.device.clone() else { return };
    let full = cx.full;
    // The status of this device's own checks (never another device's).
    ui.add_space(space::M);
    let own = own_checks(cx);
    if own.is_empty() {
        // One line whatever it says (the note is its hover), so the fields below never move.
        w::status_pill(ui, true, &tr!("inspector.device.no_checks_on_tag", tag = d.tag.to_string()), "", OWN_CHECKS)
            .on_hover_text(tr!("inspector.device.only_this_device_s_own"));
    } else {
        // The pill only says how many: the cards are at the end of the panel, so a check added or cleared never
        // moves a field. A click on the pill scrolls to them.
        let e = own.iter().filter(|r| r.check.severity() == Severity::Error).count();
        let words = crate::inspector::checks_tab::count_words(e, own.len().saturating_sub(e));
        let pill = w::status_pill(
            ui,
            false,
            &tr!("inspector.device.words_on_tag_below", words = words.to_string(), tag = d.tag.to_string()),
            "",
            OWN_CHECKS,
        )
        .on_hover_text(tr!("inspector.device.only_this_device_s_own"));
        if ui.interact(pill.rect, pill.id.with("go"), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            cx.insp.scroll_to_checks = true;
        }
    }
    ui.add_space(space::XS);
    w::rule(ui, full);

    let target = &s.target;
    let sh = &mut *cx.sh;
    let insp = &mut *cx.insp;
    // Identity.
    let summary = if d.description.is_empty() { d.tag.clone() } else { format!("{} \u{b7} {}", d.tag, d.description) };
    let mut folded = std::mem::take(&mut insp.folded);
    w::section(ui, &mut folded, full, "identity", tr!("cables.editor.identity"), &summary, false, |ui| {
        // The rows in electrical's order: tag, function, location with its overrides (a
        // connector's halves, a field device's terminals), description, the symbol's type.
        for row in s.rows.iter().filter(|r| r.place == DevicePlace::Identity) {
            if row.key == ecad_electrical::properties::REP_TYPE_KEY {
                w::read(ui, &row.label, crate::text::label(&row.value), "ecad.inspector.rep_type");
            } else {
                fields::prop(ui, sh, target, "device", row, &row.label, identity_hint(row));
            }
        }
        w::row(ui, tr!("commands.actions.symbol"), |ui| {
            ui.label(w::rich(ui, &d.symbol_name, ui_type::BODY, w::text()));
            ui.label(w::rich(ui, format!("\u{b7} {}", d.standard), ui_type::SMALL, w::text_3()));
        });
        insp.show_symbol_update(ui, cx.writable, out);
        // The symbol's tag prefix and other defaults about what it is (read, with their badge).
        insp.show_rows(ui, cx.writable, out, |r| r.key.ends_with(".prefix"));
    });
    // Parts.
    let parts = insp.parts.clone();
    let summary = parts_summary(parts.len(), find(s, "maker").map(|r| r.value.as_str()), find(s, "part_number").map(|r| r.value.as_str()));
    w::section(ui, &mut folded, full, "parts", tr!("devices.detail.parts_bom"), &summary, false, |ui| {
        if !parts.is_empty() {
            let group = ui
                .scope(|ui| {
                    for p in &parts {
                        part_card(ui, p);
                    }
                })
                .response;
            group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("devices.detail.parts_bom")));
            ecad_widgets::prim::author_id(&group, crate::inspector::PARTS);
        }
        for row in s.rows.iter().filter(|r| r.place == DevicePlace::Parts) {
            fields::prop(ui, sh, target, "device", row, &row.label, if parts.is_empty() { "" } else { tr!("devices.detail.main_part") });
        }
        ui.horizontal(|ui| {
            w::button(ui, tr!("devices.detail.accessory"), false, Some(crate::text::label(NOT_YET)));
            w::button(ui, tr!("devices.detail.from_catalogue"), false, Some(crate::text::label(NOT_YET)));
        });
    });
    // Datasheet values: size, mounting, door cut-out (and a strip's pitch), then the power values that
    // apply to its group, folded.
    let sheet: Vec<_> = s.rows.iter().filter(|r| r.place == DevicePlace::Datasheet).collect();
    if !sheet.is_empty() {
        let size = sheet.iter().find(|r| r.key == "size").map(|r| r.value.replace('x', " \u{d7} ")).filter(|v| !v.is_empty());
        let heat = sheet.iter().find(|r| r.key == "dissipation").filter(|r| !r.value.is_empty()).map(|r| format!("{} W", r.value));
        let summary = size.into_iter().chain(heat).collect::<Vec<_>>().join(" \u{b7} ");
        w::section(ui, &mut folded, full, "datasheet", tr!("inspector.device.datasheet_values"), &summary, true, |ui| {
            for row in &sheet {
                fields::prop(ui, sh, target, "device", row, &row.label, "");
            }
        });
    }
    // Where it is drawn.
    let summary = tr!("inspector.device.drawn_count_of_count", drawn_count = d.drawn_count.to_string(), count = d.drawn.len().to_string());
    w::section(ui, &mut folded, full, "drawn", tr!("cables.editor.where_it_is_drawn"), &summary, false, |ui| {
        for (i, r) in d.drawn.iter().enumerate() {
            if let Some(rep) = drawn_row(ui, r, i) {
                out.push(InspectorAction::Placements(vec![rep]));
            }
        }
        if let Some(row) = find(s, ecad_electrical::references::devices::parse::CONTACTS_KEY) {
            ui.add_space(space::XS);
            fields::prop(ui, sh, target, "device", row, tr!("inspector.device.contacts_offered"), "");
        }
        insp.show_placements(ui, out);
    });
    // Its own texts: where each goes and whether it is shown.
    texts(ui, cx, &mut folded, out);
    let insp = &mut *cx.insp;
    let sh = &mut *cx.sh;
    // Connections.
    let connected = d.connections.iter().filter(|c| !c.open).count();
    w::section(ui, &mut folded, full, "connections", tr!("inspector.device.connections"), &connected.to_string(), false, |ui| {
        if d.connections.is_empty() {
            ui.label(w::rich(ui, tr!("inspector.device.no_connection_points"), ui_type::SMALL, w::text_3()));
        }
        for (i, c) in d.connections.iter().enumerate() {
            connection_row(ui, c, i);
        }
    });
    // Notes and attributes: everything else about the device.
    let rest: Vec<&Row> = s.rows.iter().filter(|r| r.place == DevicePlace::Notes && !on_layout_tab(r)).collect();
    let buttons: Vec<Button> = s.buttons.iter().filter(|b| !matches!(b, Button::RefGoto { .. })).cloned().collect();
    let n = rest.len() + insp.connector.len();
    let summary = if n == 0 { "none".to_string() } else { n.to_string() };
    w::section(ui, &mut folded, full, "notes", tr!("inspector.device.notes_and_attributes"), &summary, true, |ui| {
        for row in rest {
            fields::prop(ui, sh, target, "device", row, &row.label, if row.inherited { tr!("inspector.device.from_project") } else { "" });
        }
        if let Some(n) = &s.note {
            ui.label(w::rich(ui, n, ui_type::SMALL, w::text_3()));
        }
        fields::buttons(ui, sh, &buttons);
        insp.show_connector(ui, cx.writable, out);
    });
    insp.folded = folded;
    // This device's own check cards, last: under the fields, which they never move.
    let own = own_checks(cx);
    if !own.is_empty() {
        // The pill's click opens the section and brings it into view.
        if std::mem::take(&mut cx.insp.scroll_to_checks) {
            cx.insp.folded.remove("checks");
            ui.scroll_to_cursor(Some(egui::Align::TOP));
        }
        let mut folded = std::mem::take(&mut cx.insp.folded);
        let title = tr!("inspector.device.checks_on_tag", tag = d.tag.to_string());
        let (fixes, panel_out) = (cx.fixes, &mut cx.panel_out);
        w::section(ui, &mut folded, full, "checks", &title, &own.len().to_string(), false, |ui| {
            for r in own {
                crate::inspector::checks_tab::card(ui, r, fixes, panel_out);
            }
        });
        cx.insp.folded = folded;
    }
}

/// The folded Parts section's summary: its part lines, else the main part's maker and number
/// (a device with only a main part has a part), else `none yet`.
pub(crate) fn parts_summary(lines: usize, maker: Option<&str>, part_number: Option<&str>) -> String {
    if lines > 0 {
        return tr!("inspector.device.lines_qty", lines = tr!("devices.detail.n_line", n = lines as u64));
    }
    let main: Vec<&str> = [maker, part_number].into_iter().flatten().map(str::trim).filter(|v| !v.is_empty() && *v != "*varies*").collect();
    if main.is_empty() { tr!("inspector.device.none_yet").to_string() } else { main.join(" \u{b7} ") }
}

/// A part line as a card: a dot (blue for the main part), its words, its maker and number, and
/// the quantity in a box.
pub(crate) fn part_card(ui: &mut egui::Ui, p: &ecad_electrical::reports::bom::PartSetRow) {
    let s = ecad_widgets::SHELL;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, PART_CARD_H), Sense::hover());
    let title = p.description.clone().or_else(|| p.part_number.clone()).unwrap_or_else(|| tr!("cables.editor.part").into());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &title));
    ecad_widgets::prim::author_id(&resp, &format!("{}.row.{}", crate::inspector::PARTS, p.n));
    let painter = ui.painter();
    painter.rect_filled(rect, ecad_widgets::style::corner(radius::INSET_CARD), ecad_widgets::color(s.raised));
    let dot = if p.n == 0 { ecad_widgets::color(s.accent_text) } else { w::text_3() };
    painter.circle_filled(pos2(rect.left() + 13.0, rect.top() + 15.0), 3.5, dot);
    painter.text(
        pos2(rect.left() + 26.0, rect.top() + 15.0),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&title, 34),
        w::font(ui, ui_type::BODY_EMPHASIS),
        w::text(),
    );
    let mut second = Vec::new();
    if let Some(m) = &p.maker {
        second.push(m.clone());
    }
    second.push(p.part_number.clone().unwrap_or_else(|| "?".into()));
    if let Some(n) = &p.note {
        second.push(n.clone());
    }
    let colour = if p.part_number.is_none() { ecad_widgets::color(s.warning) } else { w::text_2() };
    painter.text(
        pos2(rect.left() + 26.0, rect.top() + 33.0),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&second.join(" \u{b7} "), 40),
        w::font(ui, ui_type::SMALL),
        colour,
    );
    let q = Rect::from_center_size(pos2(rect.right() - 20.0, rect.top() + 15.0), QUANTITY_BOX);
    painter.rect_stroke(
        q,
        ecad_widgets::style::corner(radius::BADGE),
        egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)),
        egui::StrokeKind::Inside,
    );
    painter.text(q.center(), egui::Align2::CENTER_CENTER, &p.qty, w::font(ui, ui_type::BODY), w::text());
    ui.add_space(space::XS);
}

/// The go-to mark's side on a "Where it is drawn" row.
const GO_ICON: f32 = 14.0;

/// A row of "Where it is drawn"; returns the symbol to go to when clicked.
fn drawn_row(ui: &mut egui::Ui, r: &crate::references::drawn::DrawnRow, i: usize) -> Option<ecad_model::RepresentationId> {
    let s = ecad_widgets::SHELL;
    let width = ui.available_width();
    let sense = if r.rep.is_some() { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), sense);
    let words = [r.pins.as_str(), r.what.as_str(), r.place.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, r.rep.is_some(), &words));
    ecad_widgets::prim::author_id(&resp, &format!("{DRAWN_ROW}.{i}"));
    let p = ui.painter();
    if r.this {
        p.rect_filled(rect, ecad_widgets::style::corner(radius::ROW), ecad_widgets::color(s.accent_soft));
    } else if resp.hovered() && r.rep.is_some() {
        p.rect_filled(rect, ecad_widgets::style::corner(radius::ROW), ecad_widgets::color(s.hover));
    }
    let spare = r.place.is_empty();
    let ink = if spare { w::text_3() } else { w::text() };
    p.text(pos2(rect.left() + space::M, rect.center().y), egui::Align2::LEFT_CENTER, w::ellipsis(&r.pins, 14), w::font(ui, ui_type::BODY), ink);
    p.text(
        pos2(rect.left() + 106.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&r.what, 20),
        w::font(ui, ui_type::BODY),
        if spare { w::text_3() } else { w::text_2() },
    );
    // A symbol that can be gone to shows the go-to mark at the right, the place before it.
    let mut right = rect.right() - space::M;
    if r.rep.is_some() {
        let icon = Rect::from_center_size(pos2(right - GO_ICON / 2.0, rect.center().y), vec2(GO_ICON, GO_ICON));
        let ink = if resp.hovered() { w::text() } else { w::text_3() };
        ecad_widgets::icons::paint(ui.painter(), icon, ecad_widgets::tokens::Icon::GoTo, ink);
        right = icon.left() - space::S;
    }
    let p = ui.painter();
    p.text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, &r.place, w::font(ui, ui_type::BODY), w::text_2());
    let resp = if r.rep.is_some() { resp.on_hover_text(tr!("inspector.checks_tab.go_to_it")) } else { resp };
    if resp.clicked() { r.rep } else { None }
}

fn connection_row(ui: &mut egui::Ui, c: &crate::inspector::details::ConnRow, i: usize) {
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), Sense::hover());
    let words = [c.pin.as_str(), c.wire.as_str(), c.others.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
    ecad_widgets::prim::author_id(&resp, &format!("{CONNECTION_ROW}.{i}"));
    let p = ui.painter();
    let open = c.open;
    p.text(
        pos2(rect.left() + space::M, rect.center().y),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&c.pin, 8),
        w::font(ui, ui_type::BODY_EMPHASIS),
        w::text(),
    );
    p.text(
        pos2(rect.left() + 56.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&c.wire, 16),
        w::font(ui, ui_type::BODY),
        if open { w::text_3() } else { w::text() },
    );
    p.text(
        pos2(rect.right() - space::M, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        w::ellipsis(&c.others, 22),
        w::font(ui, ui_type::BODY),
        w::text_2(),
    );
}

#[cfg(test)]
mod tests {
    use super::parts_summary;

    /// A device with only its main part has a part.
    #[test]
    fn the_folded_parts_summary_counts_the_main_part() {
        assert_eq!(parts_summary(0, Some("Generic"), Some("CT-9A-24VDC")), "Generic \u{b7} CT-9A-24VDC");
        assert_eq!(parts_summary(0, Some(""), Some("PSU-24V")), "PSU-24V");
        assert_eq!(parts_summary(0, None, Some(" ")), "none yet");
        assert_eq!(parts_summary(3, None, None), "3 lines \u{b7} qty");
    }
}
