//! The Device level of Properties: what is true of every symbol of a device, the same for one selected on a page and one
//! picked in a list ([`App::listed_device`](crate::shell::app::App)). Its tag, description, location and function, then
//! Parts, Rating, On the panel, Symbols (every symbol of the device, a click goes there), the texts they show, the user
//! fields, and Notes and attributes; then what only some devices have: its network connections, its pictures, the device
//! it is part of and those it is linked with. A wire, a cable or another object selected fills this level with its own fields; with
//! nothing selected it says so in one line. The Page level's own fields are drawn here too ([`page_fields`]).

use ecad_electrical::devices::commands::device_links::{KindParam, Link, LinkParams, Unlink, UnlinkParams};
use ecad_electrical::properties::Row;
use ecad_electrical::properties::{Button, DevicePlace, Section, SectionKind, Target};
use ecad_electrical::reports::bom::PartOf;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{radius, space, ui_type};
use eframe::egui::{self, Rect, Sense, pos2, vec2};

use crate::inspector::widgets as w;
use crate::inspector::{Cx, Inspector, InspectorAction, fields, page_fields, part_pick};
use crate::shell::arrow_tiles::{self, Asked};

/// A part's card.
const PART_CARD_H: f32 = 46.0;
/// A row in the drawn-at and connection lists.
const ROW_H: f32 = 26.0;

/// The sections only some devices have, by their id: under **Add** while a device has nothing in them.
pub(crate) const NETWORK: &str = "network";
pub(crate) const LINKS: &str = "links";

/// Stable ids (author ids): the **Fixed** tick of the tag, the **Add** button, and the rows of Symbols and Connections
/// (`<id>.<n>`).
pub const TAG_FIXED: &str = "ecad.props.tagfixed";
pub const ADD: &str = "ecad.inspector.add";
pub const DRAWN_ROW: &str = "ecad.inspector.drawn.row";
pub const LINK_ROW: &str = "ecad.inspector.link.row";
pub const LINK_TO: &str = "ecad.inspector.link.to";
/// The stable id of the list of what it is linked as.
pub const LINK_AS: &str = "ecad.inspector.link.as";

/// A row a section other than Notes draws: the contact table's place and the texts' shown settings.
pub(crate) fn on_layout_tab(row: &Row) -> bool {
    row.key == ecad_electrical::references::devices::parse::MIRROR_KEY || is_text(row)
}

/// A row that is the visibility of one kind of text.
pub(crate) fn is_text(row: &Row) -> bool {
    matches!(row.kind, ecad_electrical::properties::RowKind::Text(..))
}

/// The Device level.
pub(crate) fn show(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) {
    let view = std::mem::take(&mut cx.sh.view);
    match (&cx.insp.device, view.sections.first()) {
        (Some(_), Some(s)) if s.kind == SectionKind::Device => device(ui, cx, s, out),
        _ => {
            // Another object: its own sections. The page is the Page level's.
            let others: Vec<&Section> = view.sections.iter().filter(|s| s.kind != SectionKind::Page).collect();
            if others.is_empty() {
                w::empty(ui, tr!("inspector.levels.no_device"));
            }
            if let Some(v) = &cx.insp.panel_labels {
                if let Some(on) = &v.stands {
                    out.extend(on.row(ui, cx.writable).map(InspectorAction::RunLine));
                }
                if let Some(lies) = &v.lies {
                    out.extend(lies.rows(ui, cx.writable).map(InspectorAction::RunLine));
                }
                let summary = crate::panels::labels::summary(v);
                w::section(ui, &mut cx.insp.folded, cx.full, "panel-labels", tr!("panels.labels.on_this_page"), &summary, false, |ui| {
                    out.extend(crate::panels::labels::rows(ui, v, cx.writable).map(InspectorAction::PanelLabel));
                });
            }
            for s in others {
                generic(ui, cx, s, out);
            }
        }
    }
    cx.sh.view = view;
}

/// The page's own section, whatever is selected; the texts it shows are ticks of their own ([`super::ticks`]).
pub(crate) fn page_fields(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) {
    let view = std::mem::take(&mut cx.sh.page_view);
    for s in view.sections.iter().filter(|s| s.kind == SectionKind::Page) {
        section(ui, cx, s, false, out);
    }
    cx.sh.page_view = view;
}

/// The section title of a kind of object.
pub(crate) fn kind_title(kind: SectionKind) -> &'static str {
    match kind {
        SectionKind::Page => tr!("history.panel.this_page"),
        SectionKind::Wire => tr!("cables.list.wire"),
        SectionKind::Line => tr!("commands.actions.line"),
        SectionKind::Cable => tr!("cables.list.cable"),
        SectionKind::Reference => tr!("inspector.device.reference"),
        SectionKind::Box => tr!("commands.actions.function_and_location_box"),
        SectionKind::Outline => tr!("commands.actions.device_or_plc_outline"),
        SectionKind::SingleLine => tr!("page_types.single_line"),
        SectionKind::Continuation => tr!("commands.actions.continuation"),
        SectionKind::JumperBar => tr!("inspector.device.jumper_bar"),
        SectionKind::Device => tr!("devices.panel.devices"),
        SectionKind::Objects => tr!("developer.debugger.selection"),
    }
}

/// Where a value nobody typed on the object comes from: a datasheet value is worked out, any other is the project's.
fn origin(row: &Row) -> &'static str {
    match row.place {
        _ if row.by_hand => tr!("wires.taken.by_hand"),
        _ if !row.inherited => "",
        DevicePlace::Panel => crate::text::label("auto"),
        // A wire's says in its value which potential it is from.
        _ if ["size", "colours"].contains(&row.key.as_str()) => "",
        _ => tr!("inspector.device.from_project"),
    }
}

/// What a section is about, by name: the words after its kind in the title (`-W01` of `CABLE -W01`), else a
/// wire's number; empty when neither says one. The kind itself is the section's heading, so it is never repeated.
pub(crate) fn section_name(s: &Section) -> String {
    const KINDS: [&str; 9] = ["LOCATION BOX", "DEVICE OUTLINE", "CABLE REFERENCE", "JUMPER BAR", "CONTINUATION", "PAGE", "WIRE", "LINE", "CABLE"];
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

/// The stable id of the link that gives a wire's own value `key` back to its potential.
pub fn give_back_id(key: &str) -> String {
    format!("ecad.inspector.{key}.give_back")
}

/// The link under a wire's own value that gives it back to its potential; whether it was clicked.
pub(crate) fn give_back(ui: &mut egui::Ui, key: &str) -> bool {
    let row = ui.horizontal(|ui| {
        ui.add_space(w::LABEL_W);
        let r = ecad_widgets::control::link(ui, tr!("wires.taken.give_back"));
        ecad_widgets::prim::author_id(&r, &give_back_id(key));
        r.clicked()
    });
    row.inner
}

/// Whether `r` is a wire's own type, which is in its Wire section.
fn is_wire_type(r: &crate::inspector::Row) -> bool {
    r.key == ecad_model::connectivity::wiring::WIRE_TYPE
}

/// Any section: its rows, note and buttons in one folding section, a wire's type after its rows; its
/// texts' shown settings in a second one, folded.
fn generic(ui: &mut egui::Ui, cx: &mut Cx<'_>, s: &Section, out: &mut Vec<InspectorAction>) {
    section(ui, cx, s, true, out);
}

/// [`generic`], with or without the texts' section.
fn section(ui: &mut egui::Ui, cx: &mut Cx<'_>, s: &Section, with_texts: bool, out: &mut Vec<InspectorAction>) {
    // This page: its number and description at the right, as the Browser writes them.
    let summary = match (&cx.insp.page_words, s.kind) {
        (Some(p), SectionKind::Page) => format!("{} \u{b7} {}", crate::shell::left::two_digits(&p.0), p.1),
        (None, SectionKind::Page) => String::new(),
        _ => section_name(s),
    };
    let (full, writable) = (cx.full, cx.writable);
    let sh = &mut *cx.sh;
    let mut folded = std::mem::take(&mut cx.insp.folded);
    let insp = &mut *cx.insp;
    let (texts, rows): (Vec<&Row>, Vec<&Row>) = s.rows.iter().filter(|r| r.place != DevicePlace::User).partition(|r| is_text(r));
    w::section(ui, &mut folded, full, s.kind.word(), kind_title(s.kind), &summary, false, |ui| {
        for row in rows {
            if s.kind == SectionKind::Continuation && row.key == ecad_electrical::continuations::SYMBOL_KEY {
                arrow_symbol(ui, insp, sh, s, row, out);
            } else if s.kind != SectionKind::Page || !page_fields::choice(ui, insp, &row.key, writable, out) {
                fields::prop(ui, sh, &s.target, s.kind.word(), row, &row.label, origin(row));
                if row.by_hand && writable && give_back(ui, &row.key) {
                    sh.edits.extend(s.target.clone().map(|t| (t, row.key.clone(), None)));
                }
            }
        }
        if s.kind == SectionKind::Wire {
            insp.show_rows(ui, writable, out, is_wire_type);
        }
        if let Some(n) = &s.note {
            ui.label(w::rich(ui, n, ui_type::SMALL, w::text_3()));
        }
        fields::buttons(ui, sh, &s.buttons);
    });
    if let (SectionKind::Wire, Some(ecad_electrical::properties::Target::Wire(wire)), Some(order)) = (s.kind, &s.target, &mut insp.wire_order) {
        let summary = if order.run.chosen { tr!("inspector.wire_order.chosen") } else { tr!("inspector.wire_order.automatic") };
        w::section(ui, &mut folded, full, "wire-order", tr!("inspector.wire_order.title"), summary, false, |ui| {
            order.show(ui, *wire, writable, out);
        });
    }
    user_fields(ui, &mut folded, full, sh, s, s.kind.word());
    if with_texts && !texts.is_empty() {
        let set = texts.iter().filter(|r| !r.inherited).count();
        let summary = if set == 0 { tr!("power.detail.default").to_string() } else { tr!("inspector.device.set_set", set = set.to_string()) };
        let id = format!("{}-texts", s.kind.word());
        w::section(ui, &mut folded, full, &id, tr!("inspector.device.texts_shown"), &summary, true, |ui| {
            for row in texts {
                fields::prop(ui, sh, &s.target, s.kind.word(), row, &text_label(row), "");
            }
        });
    }
    insp.folded = folded;
}

/// The symbol a reference arrow is drawn with: its picture among those it can have, as on Add Reference's card.
fn arrow_symbol(
    ui: &mut egui::Ui, insp: &Inspector, sh: &mut crate::settings::sheets::PropsShared, s: &Section, row: &Row, out: &mut Vec<InspectorAction>,
) {
    let chosen = (!row.varies).then_some(row.value.as_str());
    let asked = ui.add_enabled_ui(sh.writable, |ui| arrow_tiles::symbol_line(ui, "ecad.props.continuation.symbol", &insp.arrows, chosen)).inner;
    match (asked, &s.target) {
        (Some(Asked::Take(key)), Some(target)) => sh.edits.push((target.clone(), row.key.clone(), Some(key))),
        (Some(Asked::GoTo(tile)), _) => out.push(InspectorAction::ArrowSymbol(tile)),
        _ => {}
    }
}

/// The user fields that have a name, a section of their own; none has one: no section.
fn user_fields(ui: &mut egui::Ui, folded: &mut w::Folds, full: egui::Rangef, sh: &mut crate::settings::sheets::PropsShared, s: &Section, word: &str) {
    let rows: Vec<&Row> = s.rows.iter().filter(|r| r.place == DevicePlace::User).collect();
    if rows.is_empty() {
        return;
    }
    let summary = rows.iter().map(|r| r.value.as_str()).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    w::section(ui, folded, full, &format!("{word}-user"), tr!("settings.user_fields.user_fields"), &summary, false, |ui| {
        for row in rows {
            fields::prop(ui, sh, &s.target, word, row, &row.label, "");
        }
    });
}

/// The hint beside an Identity row, in the language shown: a tag's state (`fixed`, `provisional`, else `auto`), `inherited` for a
/// sub-part's Location showing its device's, `device` for an override
/// showing the device's own location, `?` for an unset function or location (stored on the
/// device or nothing).
fn identity_hint(row: &Row) -> &'static str {
    if row.key == ecad_model::naming::tag::TAG_KEY {
        let word = match row.tag_state {
            Some(ecad_model::naming::tag::TagState::Fixed) => "fixed",
            Some(t) if t.is_provisional() => "provisional",
            _ => "auto",
        };
        return crate::text::label(word);
    }
    // A sub-part's own Location row shows its device's: inherited. An override row shows the device's own.
    if row.inherited && row.key == ecad_model::document::book::LOCATION_KEY {
        return crate::text::label("inherited");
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

/// The tick that keeps a tag through a renumbering; greyed for a provisional tag, which has no number to keep.
fn tag_fixed(ui: &mut egui::Ui, sh: &mut crate::settings::sheets::PropsShared, target: &Option<Target>, row: &Row) {
    use ecad_model::naming::tag::{TagSlot, TagState};
    let Some(state) = row.tag_state.filter(|_| row.editable) else { return };
    let provisional = state.is_provisional();
    let mut fixed = state == TagState::Fixed;
    let can = sh.writable && !provisional;
    let r = w::row(ui, "", |ui| ui.add_enabled_ui(can, |ui| ecad_widgets::prim::Checkbox::new(&mut fixed, tr!("devices.list.fixed")).show(ui)).inner);
    ecad_widgets::prim::author_id(&r, TAG_FIXED);
    let r = if provisional { r.on_disabled_hover_text(tr!("devices.panel.a_provisional_tag_can_t_be")) } else { r };
    if let (true, Some(t)) = (r.changed(), target) {
        let slot = TagSlot::of_text(Some(&row.value), if fixed { TagState::Fixed } else { TagState::Automatic });
        sh.edits.push((t.clone(), row.key.clone(), serde_json::to_string(&slot).ok()));
    }
}

/// The values of `rows` that are set, the first two, for a folded section's title.
fn first_values(rows: &[&Row]) -> String {
    let set = rows.iter().filter(|r| !r.value.trim().is_empty() && !r.varies).take(2);
    set.map(|r| fields::row_value(r, &r.value)).collect::<Vec<_>>().join(" \u{b7} ")
}

fn device(ui: &mut egui::Ui, cx: &mut Cx<'_>, s: &Section, out: &mut Vec<InspectorAction>) {
    let Some(d) = cx.insp.device.clone() else { return };
    let full = cx.full;
    let target = &s.target;
    let sh = &mut *cx.sh;
    let insp = &mut *cx.insp;
    let mut folded = std::mem::take(&mut insp.folded);
    // A field the project shows by another name has that name here too.
    let names = insp.part_store.names.clone();
    let name = |row: &Row| {
        let own = crate::text::item_label(&row.label).to_string();
        crate::devices::panel::field_of(&row.key).map_or(own.clone(), |f| crate::reports::report::field_label(&names, f, &own).to_string())
    };
    let at = |place: DevicePlace| s.rows.iter().filter(move |r| r.place == place).collect::<Vec<&Row>>();
    // Always in view, in electrical's order: tag, description, location with its overrides (a connector's halves, a field
    // device's terminals), function.
    ui.add_space(space::S);
    for row in at(DevicePlace::Identity) {
        fields::prop(ui, sh, target, "device", row, &name(row), identity_hint(row));
        if row.key == ecad_model::naming::tag::TAG_KEY {
            tag_fixed(ui, sh, target, row);
        }
    }
    // Parts.
    let parts = insp.parts.clone();
    let summary =
        parts_summary(parts.len(), find(s, "manufacturer").map(|r| r.value.as_str()), find(s, "manufacturer_part_no").map(|r| r.value.as_str()));
    w::section(ui, &mut folded, full, "parts", tr!("devices.detail.parts_bom"), &summary, false, |ui| {
        let picked = d.component.map_or(0, |c| insp.part_store.picked_of(c, parts.len().max(1)));
        if parts.iter().any(|p| matches!(p.of, PartOf::Strip(_))) {
            // A strip's accessories and terminal types are a list to pick from: a card each would fill the panel.
            let names = crate::workspace::detail::part_names(&crate::workspace::detail::part_lines(("", "", ""), &parts));
            let options: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut at = picked;
            let id = format!("{}.pick", crate::inspector::PARTS);
            if ecad_widgets::control::Select::new(&mut at, &options, tr!("devices.detail.parts_bom")).author_id(&id).show(ui).changed() {
                insp.part_store.pick(at);
            }
        } else if !parts.is_empty() {
            let group = ui
                .scope(|ui| {
                    for (i, p) in parts.iter().enumerate() {
                        if part_card(ui, p, i == picked) {
                            insp.part_store.pick(i);
                        }
                    }
                })
                .response;
            group.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, tr!("devices.detail.parts_bom")));
            ecad_widgets::prim::author_id(&group, crate::inspector::PARTS);
        }
        // The picked line's fields. The main part's manufacturer and part number are the device's own rows.
        if picked == 0 {
            let maker = find(s, "manufacturer").filter(|r| !r.varies).map(|r| r.value.clone()).unwrap_or_default();
            for row in at(DevicePlace::Parts) {
                // One device's number is picked from the libraries too; several, and a connector's half, have a plain field.
                if let (Some(c), true) = (d.component, row.key == ecad_model::objects::devices::MANUFACTURER_PART_NO_KEY && !row.varies)
                    && matches!(target, Some(Target::Devices(x)) if *x == [c])
                {
                    let asked = part_pick::field(ui, &mut insp.part_store.pick, (&row.value, &maker), (&name(row), part_pick::FIELD), cx.writable);
                    match asked {
                        Some(part_pick::Asked::Typed(v)) => {
                            sh.edits.push((Target::Devices(vec![c]), row.key.clone(), Some(v).filter(|v| !v.trim().is_empty())))
                        }
                        Some(part_pick::Asked::Line(line)) => out.push(InspectorAction::Part(line.map_err(crate::AppError::from))),
                        None => {}
                    }
                    if let Some(e) = sh.errors.get(&row.key) {
                        fields::refusal(ui, &e.to_string());
                    }
                    continue;
                }
                fields::prop(ui, sh, target, "device", row, &name(row), if parts.is_empty() { "" } else { tr!("devices.detail.main_part") });
            }
        }
        if let Some(c) = d.component {
            let lines = crate::workspace::detail::part_lines(("", "", ""), &insp.part_store.part_lines.1);
            let asked = crate::workspace::detail::device_part(ui, c, lines, picked == 0, &mut insp.part_store, cx.writable);
            out.extend(asked.into_iter().map(|line| InspectorAction::Part(line.map_err(crate::AppError::from))));
        }
    });
    // Rating: what it is rated for and what it takes.
    let rating = at(DevicePlace::Rating);
    if !rating.is_empty() {
        w::section(ui, &mut folded, full, "rating", tr!("devices.rating"), &first_values(&rating), false, |ui| {
            for row in &rating {
                fields::prop(ui, sh, target, "device", row, &row.label, "");
            }
        });
    }
    // On the panel: size, mounting, door cut-out (and a strip's pitch), then its heat.
    let panel = at(DevicePlace::Panel);
    if !panel.is_empty() {
        let size = panel.iter().find(|r| r.key == "size").map(|r| r.value.replace('x', " \u{d7} ")).filter(|v| !v.is_empty());
        let heat = panel.iter().find(|r| r.key == "heat_loss").filter(|r| !r.value.is_empty()).map(|r| format!("{} W", r.value));
        let summary = size.into_iter().chain(heat).collect::<Vec<_>>().join(" \u{b7} ");
        w::section(ui, &mut folded, full, "panel", tr!("inspector.device.on_the_panel"), &summary, true, |ui| {
            for row in &panel {
                fields::prop(ui, sh, target, "device", row, &row.label, origin(row));
            }
        });
    }
    // Symbols: every symbol of the device, each once.
    let summary = tr!("inspector.device.drawn_count_of_count", drawn_count = d.drawn_count.to_string(), count = d.drawn.len().to_string());
    w::section(ui, &mut folded, full, "drawn", tr!("inspector.levels.symbols"), &summary, false, |ui| {
        if d.drawn_count == 0 {
            ui.label(w::rich(ui, tr!("devices.detail.not_on_a_page_yet"), ui_type::SMALL, w::text_3()));
        }
        for (i, r) in d.drawn.iter().enumerate() {
            out.extend(drawn_row(ui, r, i, cx.writable));
        }
        if let Some(row) = find(s, ecad_electrical::references::devices::parse::CONTACTS_KEY) {
            ui.add_space(space::XS);
            let whose = if row.inherited { tr!("inspector.device.the_parts") } else { "" };
            fields::prop(ui, sh, target, "device", row, tr!("inspector.device.contacts_offered"), whose);
        }
        if let Some(row) = find(s, ecad_electrical::properties::REP_TYPE_KEY) {
            w::read(ui, &row.label, crate::text::label(&row.value), "ecad.inspector.rep_type");
        }
        // The tag prefix its symbol gives (read, with its badge).
        insp.show_rows(ui, cx.writable, out, |r| r.key.ends_with(".prefix"));
        insp.show_placements(ui, out);
    });
    // Which texts every symbol shows (folded until opened).
    let every: Vec<&Row> = s
        .rows
        .iter()
        .filter(|r| matches!(r.kind, ecad_electrical::properties::RowKind::Text(_, ecad_electrical::properties::TextLevel::Device)))
        .collect();
    if !every.is_empty() {
        let set = every.iter().filter(|r| !r.inherited).count();
        let summary = if set == 0 { tr!("power.detail.default").to_string() } else { tr!("inspector.device.set_set", set = set.to_string()) };
        w::section(ui, &mut folded, full, "texts-all", tr!("inspector.device.texts_shown"), &summary, true, |ui| {
            for row in every {
                fields::prop(ui, sh, target, "device", row, &text_label(row), "");
            }
        });
    }
    user_fields(ui, &mut folded, full, sh, s, "device");
    // Notes and attributes: everything else about the device; none, no section.
    let rest: Vec<&Row> =
        at(DevicePlace::Notes).into_iter().filter(|r| !on_layout_tab(r) && !ecad_electrical::terminal_strips::parts::is_part_row(&r.key)).collect();
    let buttons: Vec<Button> = s.buttons.iter().filter(|b| !matches!(b, Button::RefGoto { .. })).cloned().collect();
    let n = rest.len() + insp.connector.len();
    if n > 0 || !buttons.is_empty() || s.note.is_some() {
        w::section(ui, &mut folded, full, "notes", tr!("inspector.device.notes_and_attributes"), &n.to_string(), true, |ui| {
            for row in rest {
                let hint = match ecad_electrical::plc::channels::parse_ch_key(&row.key) {
                    _ if !row.inherited => "",
                    Some((_, ecad_electrical::plc::signals::SAFETY)) => tr!("inspector.device.from_its_slot"),
                    Some(_) | None => tr!("inspector.device.from_project"),
                };
                fields::prop(ui, sh, target, "device", row, &row.label, hint);
            }
            if let Some(n) = &s.note {
                ui.label(w::rich(ui, n, ui_type::SMALL, w::text_3()));
            }
            fields::buttons(ui, sh, &buttons);
            insp.show_connector(ui, cx.writable, out);
        });
    }
    insp.folded = folded;
}

/// The device it is a part of, and the devices it belongs together with: a breaker and its motor, a drive and its brake
/// resistor. Nothing for a device with neither, until it is asked for under **Add**. Returns whether it is there.
pub(crate) fn linked(ui: &mut egui::Ui, cx: &mut Cx<'_>, out: &mut Vec<InspectorAction>) -> bool {
    let Some(d) = cx.insp.device.clone() else { return false };
    let view = std::mem::take(&mut cx.sh.view);
    let section = view.sections.first().filter(|s| s.kind == SectionKind::Device);
    let part_of: Vec<&Row> = section.iter().flat_map(|s| &s.rows).filter(|r| r.place == DevicePlace::PartOf).collect();
    let belongs = part_of.first().map(|r| r.value.clone()).filter(|v| !v.is_empty());
    let there = belongs.is_some() || !d.links.is_empty() || cx.insp.added.contains(LINKS);
    if let Some(s) = section.filter(|_| there) {
        let (full, writable) = (cx.full, cx.writable);
        let sh = &mut *cx.sh;
        let insp = &mut *cx.insp;
        let mut folded = std::mem::take(&mut insp.folded);
        let summary = belongs.into_iter().chain(d.links.iter().map(|l| l.tag.clone())).collect::<Vec<_>>().join(", ");
        w::section(ui, &mut folded, full, LINKS, tr!("inspector.device.linked_devices"), &summary, false, |ui| {
            for row in part_of {
                fields::prop(ui, sh, &s.target, "device", row, &row.label, "");
            }
            for (i, l) in d.links.iter().enumerate() {
                out.extend(link_row(ui, l, i, writable));
            }
            if let Some(c) = d.component.filter(|_| writable) {
                link_as(ui, &mut insp.link_as);
                let label = tr!("inspector.device.link_to");
                let refused = insp.errors.get(LINK_TO);
                let empty = Row::rw("link", label, String::new());
                let asked = fields::typed(ui, &empty, label, "", LINK_TO, &c.hex(), refused.is_some());
                if let Some(e) = refused {
                    fields::refusal(ui, e);
                }
                if let Some(tag) = asked.commit.filter(|t| !t.trim().is_empty()) {
                    let params = LinkParams { kind: insp.link_as, devices: [c.hex(), tag] };
                    out.push(InspectorAction::Run(LINK_TO, ecad_engine::commands::line::<Link>(&params).map_err(crate::AppError::from)));
                }
            }
        });
        insp.folded = folded;
    }
    cx.sh.view = view;
    there
}

/// **Add**: the sections the device has nothing in (`without`: their id and title), each shown once it is picked.
pub(crate) fn add(ui: &mut egui::Ui, insp: &mut crate::inspector::Inspector, without: &[(&'static str, &'static str)]) {
    if without.is_empty() {
        return;
    }
    ui.add_space(space::M);
    let r = w::button(ui, tr!("plc.slot_editor.add"), false, None);
    ecad_widgets::prim::author_id(&r, ADD);
    egui::Popup::menu(&r).show(|ui| {
        for (id, title) in without {
            let item = ui.button(*title);
            ecad_widgets::prim::author_id(&item, &format!("{ADD}.{id}"));
            if item.clicked() {
                insp.added.insert(id);
                insp.folded.set_folded(id, false, false);
                ui.close();
            }
        }
    });
}

/// The folded Parts section's summary: its part lines, else the main part's manufacturer and number
/// (a device with only a main part has a part), else `none yet`.
pub(crate) fn parts_summary(lines: usize, manufacturer: Option<&str>, manufacturer_part_no: Option<&str>) -> String {
    if lines > 0 {
        return tr!("devices.detail.n_line", n = lines as u64);
    }
    let main: Vec<&str> =
        [manufacturer, manufacturer_part_no].into_iter().flatten().map(str::trim).filter(|v| !v.is_empty() && *v != "*varies*").collect();
    if main.is_empty() { tr!("inspector.device.none_yet").to_string() } else { main.join(" \u{b7} ") }
}

/// A part line as a card: a dot (blue for the main part), its words, its manufacturer and number. The `picked` one is outlined: its fields are below. Returns whether it was clicked.
pub(crate) fn part_card(ui: &mut egui::Ui, p: &ecad_electrical::reports::bom::PartSetRow, picked: bool) -> bool {
    let s = ecad_widgets::SHELL;
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(width, PART_CARD_H), Sense::click());
    let title = p
        .description
        .clone()
        .or_else(|| p.described.clone())
        .or_else(|| p.manufacturer_part_no.clone())
        .or_else(|| (p.of != PartOf::Line).then(|| crate::workspace::detail::part_kind(p.n, &p.of, None)))
        .unwrap_or_else(|| tr!("cables.editor.part").into());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, &title));
    ecad_widgets::prim::author_id(&resp, &format!("{}.row.{}", crate::inspector::PARTS, p.n));
    let painter = ui.painter();
    painter.rect_filled(rect, ecad_widgets::style::corner(radius::INSET_CARD), ecad_widgets::color(if resp.hovered() { s.hover } else { s.raised }));
    if picked || resp.has_focus() {
        let ink = ecad_widgets::color(if resp.has_focus() { s.text } else { s.accent });
        let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
        painter.rect_stroke(rect, ecad_widgets::style::corner(radius::INSET_CARD), line, egui::StrokeKind::Inside);
    }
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
    if p.part_type.is_some() || p.of != PartOf::Line {
        second.push(crate::workspace::detail::part_kind(p.n, &p.of, p.part_type.as_ref()));
    }
    second.extend(p.manufacturer.clone());
    second.push(p.manufacturer_part_no.clone().unwrap_or_else(|| "?".into()));
    if let Some(n) = &p.note {
        second.push(n.clone());
    }
    let colour = if p.manufacturer_part_no.is_none() { ecad_widgets::color(s.warning) } else { w::text_2() };
    painter.text(
        pos2(rect.left() + 26.0, rect.top() + 33.0),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&second.join(" \u{b7} "), 40),
        w::font(ui, ui_type::SMALL),
        colour,
    );
    ui.add_space(space::XS);
    resp.clicked()
}

/// The go-to mark's side on a "Where it is drawn" row.
const GO_ICON: f32 = 14.0;

/// **Linked as**: what joins the device to the one typed in **Link to**.
fn link_as(ui: &mut egui::Ui, kind: &mut KindParam) {
    let label = tr!("inspector.device.linked_as");
    let kinds = [
        (KindParam::BelongTogether, tr!("inspector.device.belong_together")),
        (KindParam::AuxiliaryBlock, tr!("inspector.device.its_auxiliary_block")),
        (KindParam::MechanicalInterlock, tr!("inspector.device.interlocked")),
    ];
    let mut at = kinds.iter().position(|(k, _)| k == kind).unwrap_or(0);
    let words = kinds.map(|(_, words)| words);
    let picked = w::row(ui, label, |ui| {
        let width = ui.available_width();
        ecad_widgets::control::Select::new(&mut at, &words, label).author_id(LINK_AS).width(width).show(ui).changed()
    });
    if let Some((k, _)) = kinds.get(at).filter(|_| picked) {
        *kind = *k;
    }
}

/// A row of "Linked devices": a click on its device goes to it, the cross takes the link off.
fn link_row(ui: &mut egui::Ui, l: &crate::inspector::details::LinkRow, i: usize, writable: bool) -> Option<InspectorAction> {
    let mut asked = None;
    ui.horizontal(|ui| {
        let words = [l.tag.as_str(), l.description.as_str(), l.kind].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if writable {
                let label = tr!("inspector.device.unlink", tag = l.tag.clone());
                let r = ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Close, &label));
                ecad_widgets::prim::author_id(&r, &format!("{LINK_ROW}.{i}.unlink"));
                if r.on_hover_text(&label).clicked() {
                    let line = ecad_engine::commands::line::<Unlink>(&UnlinkParams { link: l.link });
                    asked = Some(InspectorAction::RunLine(line.map_err(crate::AppError::from)));
                }
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let ink = if l.rep.is_some() { w::accent_text() } else { w::text_2() };
                let sense = if l.rep.is_some() { Sense::click() } else { Sense::hover() };
                let r = ui.add(egui::Label::new(w::rich(ui, &words, ui_type::BODY, ink)).truncate().sense(sense));
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, l.rep.is_some(), &words));
                ecad_widgets::prim::author_id(&r, &format!("{LINK_ROW}.{i}"));
                if let Some(rep) = l.rep
                    && r.on_hover_text(tr!("inspector.checks_tab.go_to_it")).clicked()
                {
                    asked = Some(InspectorAction::Placements(vec![rep]));
                }
            });
        });
    });
    asked
}

/// A row of "Where it is drawn": a click goes to its symbol; a contact that is not drawn is placed by a click or a drag
/// onto the page, or is greyed with the reason.
fn drawn_row(ui: &mut egui::Ui, r: &crate::references::drawn::DrawnRow, i: usize, writable: bool) -> Option<InspectorAction> {
    let s = ecad_widgets::SHELL;
    let width = ui.available_width();
    let place = match &r.place {
        Some(Ok(_)) if !writable => Some(Err(crate::text::label(crate::commands::actions::READ_ONLY).to_string())),
        Some(Ok(p)) => Some(Ok(p)),
        Some(Err(why)) => Some(Err(why.words())),
        None => None,
    };
    let ready = matches!(place, Some(Ok(_)));
    let live = r.rep.is_some() || ready;
    let sense = match (ready, live) {
        (true, _) => Sense::click_and_drag(),
        (_, true) => Sense::click(),
        _ => Sense::hover(),
    };
    let (rect, resp) = ui.allocate_exact_size(vec2(width, ROW_H), sense);
    let words = [r.pins.as_str(), r.what.as_str(), r.at.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, live, &words));
    ecad_widgets::prim::author_id(&resp, &format!("{DRAWN_ROW}.{i}"));
    let p = ui.painter();
    if r.this {
        ecad_widgets::prim::picked(p, rect, radius::ROW);
    } else if resp.hovered() && live {
        p.rect_filled(rect, ecad_widgets::style::corner(radius::ROW), ecad_widgets::color(s.hover));
    }
    if resp.has_focus() {
        let line = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.text));
        p.rect_stroke(rect, ecad_widgets::style::corner(radius::ROW), line, egui::StrokeKind::Inside);
    }
    let spare = r.at.is_empty();
    let ink = match (ready, spare) {
        (true, _) => w::text_2(),
        (_, true) => w::text_3(),
        _ => w::text(),
    };
    p.text(pos2(rect.left() + space::M, rect.center().y), egui::Align2::LEFT_CENTER, w::ellipsis(&r.pins, 14), w::font(ui, ui_type::BODY), ink);
    p.text(
        pos2(rect.left() + 106.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        w::ellipsis(&r.what, if spare { 26 } else { 20 }),
        w::font(ui, ui_type::BODY),
        if spare && !ready { w::text_3() } else { w::text_2() },
    );
    // A symbol that can be gone to shows the go-to mark at the right, the place before it; a contact that is not drawn
    // the Devices list's Place mark.
    let mut right = rect.right() - space::M;
    if r.place.is_some() {
        let icon = Rect::from_center_size(pos2(right - GO_ICON / 2.0, rect.center().y), vec2(GO_ICON, GO_ICON));
        ecad_widgets::icons::paint(ui.painter(), icon, ecad_widgets::tokens::Icon::Pin, if ready { w::accent_text() } else { w::text_3() });
    }
    if r.rep.is_some() {
        let icon = Rect::from_center_size(pos2(right - GO_ICON / 2.0, rect.center().y), vec2(GO_ICON, GO_ICON));
        let ink = if resp.hovered() { w::text() } else { w::text_3() };
        ecad_widgets::icons::paint(ui.painter(), icon, ecad_widgets::tokens::Icon::GoTo, ink);
        right = icon.left() - space::S;
    }
    let p = ui.painter();
    p.text(pos2(right, rect.center().y), egui::Align2::RIGHT_CENTER, &r.at, w::font(ui, ui_type::BODY), w::text_2());
    match place {
        Some(Ok(p)) => {
            let resp = resp.on_hover_text(&p.words);
            let dragged = resp.drag_started();
            if dragged {
                ui.ctx().stop_dragging();
            }
            (dragged || resp.clicked()).then(|| InspectorAction::PlaceContact { contact: p.clone(), dragged })
        }
        Some(Err(why)) => {
            resp.on_hover_text(why);
            None
        }
        None if resp.clicked() => r.rep.map(|rep| InspectorAction::Placements(vec![rep])),
        None => {
            if r.rep.is_some() {
                resp.on_hover_text(tr!("inspector.checks_tab.go_to_it"));
            }
            None
        }
    }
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
        assert_eq!(parts_summary(3, None, None), "3 lines");
    }
}
