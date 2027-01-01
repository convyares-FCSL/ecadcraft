//! The builder's Details (the right panel, 380 px): name,
//! key, source and version; the symbol's defaults with a note where the project overrides one;
//! its connection points and text slots as rows; what it still needs before it can be placed,
//! with a button for each; Save, Save as new, Cancel.

use ecad_electrical::symbols::commands::ProblemItem;
use ecad_model::geometry::units::Degrees;
use ecad_model::{DrawnFor, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::space;
use eframe::egui::{self, Color32, RichText};

use crate::library::builder::{Builder, Tool};
use crate::library::draft::{self, Missing, Picked, Source};
use crate::library::sides::{self, Side};

/// The check mark: a tick's points (from the box's left centre, bottom centre and right top) and stroke, px.
const TICK: [egui::Vec2; 3] = [egui::vec2(1.0, 0.0), egui::vec2(-1.0, -2.0), egui::vec2(-1.0, 2.0)];
const TICK_PX: f32 = 1.6;
/// The warning mark: its triangle's points (from the box's top centre and bottom corners), bar and stroke, px.
const TRIANGLE: [egui::Vec2; 3] = [egui::vec2(0.0, 1.0), egui::vec2(0.5, -1.0), egui::vec2(-0.5, -1.0)];
const WARNING_BAR: [egui::Vec2; 2] = [egui::vec2(0.0, -1.5), egui::vec2(0.0, 1.5)];
const WARNING_PX: f32 = 1.3;

/// The width of a point's label entry.
const LABEL_WIDTH: f32 = 72.0;
/// The width of the entry for how many wires a point takes.
const WIRES_WIDTH: f32 = 64.0;
/// The width of the list of a point's side.
const SIDE_WIDTH: f32 = 96.0;
/// Where a point's side starts: under its label.
const SIDE_INDENT: f32 = 25.0;

/// Stable ids (author ids); the panel's own is its area's id.
pub const DETAILS: &str = "library.details";
pub const NAME: &str = "library.details.name";
pub const KEY: &str = "library.details.key";
pub const PREFIX: &str = "library.details.prefix";
pub const LETTER_WORDS: &str = "library.details.letter_words";
pub const DESCRIPTION: &str = "library.details.description";
pub const RATING: &str = "library.details.rating";
pub const JOIN: &str = "library.details.join";
pub const DRAWN_FOR: &str = "library.details.drawn_for";
pub const HAS_POLARITY: &str = "library.details.has_polarity";
pub const SOURCE: &str = "library.details.source";
pub const BANNER: &str = "library.details.banner";
pub const SAVE: &str = "library.details.save";
pub const SAVE_AS: &str = "library.details.saveas";
pub const CANCEL: &str = "library.details.cancel";
pub const DISCARD: &str = "library.details.discard";
pub(crate) const KEEP: &str = "library.details.keep";
pub const POLES: &str = "library.details.poles";
pub const ACCEPT_ALL: &str = "library.details.offers.accept";
pub const REPLACE: &str = "library.details.replace";
pub const REFUSAL: &str = "library.details.refusal";
/// The built-in banner.
pub(crate) const BUILTIN_BANNER: &str = "Built-in symbol. Saving makes a project copy; the built-in stays as it is.";
/// Save's reason with writes off.
pub const WRITES_OFF: &str = "Writes are off for this project.";

/// What Details needs from the project, read before it is drawn.
#[derive(Debug, Clone, Default)]
pub struct Info {
    pub missing: Vec<Missing>,
    /// The Missing list once every offer is accepted ("Accept all and save to project").
    pub missing_after_offers: Vec<Missing>,
    /// The usual poles, for a protective device whose points do not say which they are.
    pub poles: Option<ecad_electrical::symbols::poles::Poles>,
    /// Per default (`prefix`, `description`, `rating`): the project's own value that overrides
    /// the symbol's for its placements.
    pub overrides: Vec<(&'static str, String)>,
    /// What the type letter typed stands for in the project, if anything.
    pub letter_words: Option<String>,
    /// `v3 (12 placed) · v2 (1 placed) · v1 (removed)`.
    pub versions: Option<String>,
    /// `Project · from Coil (built-in v1)`.
    pub source: String,
    pub writable: bool,
}

/// What Details asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Save,
    SaveAsNew,
    /// Close the builder; `true` forgets the draft.
    Close(bool),
    Standards(String),
}

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// A section's title (a hairline, then the title in the panel's text).
pub(crate) fn section(ui: &mut egui::Ui, title: &str) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::M);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ecad_widgets::tokens::line::HAIRLINE_PX), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line)));
    ui.add_space(space::S);
    ui.label(RichText::new(title).strong().color(c32(s.text)));
    ui.add_space(space::XS);
}

/// One labelled text field, named by its `label` with the stable id `id`; focused when the Missing list asked for it.
fn field(ui: &mut egui::Ui, b: &mut Builder, label: &str, id: &'static str, which: usize, hint: &str, read_only: bool) {
    ui.label(RichText::new(label).small().color(c32(ecad_widgets::SHELL.text_2)));
    let d = &mut b.draft;
    let text = match which {
        0 => &mut d.name,
        1 => &mut d.key,
        2 => &mut d.prefix,
        3 => &mut d.description,
        _ => &mut d.rating,
    };
    let r = ui.add_enabled_ui(!read_only, |ui| TextEntry::new(text, label).author_id(id).placeholder(hint).show(ui)).inner;
    if b.focus == Some(id) {
        r.request_focus();
        b.focus = None;
    }
}

/// The checklist row `text` ("Before it can be placed"): done or to do, with a button.
fn need(ui: &mut egui::Ui, done: bool, text: &str, pill: &str, item: &str, button: Option<&str>) -> bool {
    let s = ecad_widgets::SHELL;
    let mut clicked = false;
    let r = ui.horizontal(|ui| {
        // A tick or a warning triangle, drawn (the UI font has no tick).
        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(ecad_widgets::tokens::space::L), egui::Sense::hover());
        let p = ui.painter();
        if done {
            let st = egui::Stroke::new(TICK_PX, c32(s.ok));
            p.line_segment([rect.left_center() + TICK[0], rect.center_bottom() + TICK[1]], st);
            p.line_segment([rect.center_bottom() + TICK[1], rect.right_top() + TICK[2]], st);
        } else {
            let st = egui::Stroke::new(WARNING_PX, c32(s.warning));
            let (t, l, r) = (rect.center_top() + TRIANGLE[0], rect.left_bottom() + TRIANGLE[1], rect.right_bottom() + TRIANGLE[2]);
            p.add(egui::Shape::closed_line(vec![t, r, l], st));
            p.line_segment([rect.center() + WARNING_BAR[0], rect.center() + WARNING_BAR[1]], st);
        }
        ui.label(RichText::new(text).small().color(if done { c32(s.text) } else { c32(s.warning) }));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(b) = button.filter(|_| !done) {
                let r = ui.add(ecad_widgets::prim::Button::new(b).small());
                ecad_widgets::prim::author_id(&r, &format!("library.details.missing.{item}"));
                clicked = r.clicked();
            }
            ecad_widgets::prim::pill(ui, pill, if done { ecad_widgets::prim::Tone::Ok } else { ecad_widgets::prim::Tone::Warning });
        });
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    ecad_widgets::prim::author_id(&r.response, &format!("library.details.need.{item}"));
    clicked
}

/// Which drawing the symbol is made for.
fn drawing_it_is_for(ui: &mut egui::Ui, b: &mut Builder) {
    let name = tr!("library.details.drawn_for");
    ecad_widgets::prim::property_row(ui, name, |ui| {
        let mut at = DrawnFor::ALL.iter().position(|d| *d == b.draft.drawn_for).unwrap_or_default();
        let words: Vec<&str> = DrawnFor::ALL.iter().map(|d| super::drawing_words(*d)).collect();
        ecad_widgets::control::Select::new(&mut at, &words, name).author_id(DRAWN_FOR).show(ui);
        b.draft.drawn_for = DrawnFor::ALL.get(at).copied().unwrap_or_default();
    });
    if !b.draft.drawn_for.is_schematic() {
        ecad_widgets::prim::note(ui, tr!("library.details.only_looked_at"), ecad_widgets::prim::Tone::Neutral);
    }
}

/// What a device placed of the symbol starts with, and whether the symbol is one of its own or part of one.
fn device_defaults(ui: &mut egui::Ui, b: &mut Builder, info: &Info, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    section(ui, tr!("library.details.defaults"));
    let mut join = usize::from(b.draft.part);
    let r = ui
        .horizontal(|ui| {
            ecad_widgets::prim::segmented(ui, &mut join, &[tr!("library.details.a_device_of_its_own"), tr!("library.details.part_of_a_device")])
        })
        .inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, tr!("library.details.defaults")));
    ecad_widgets::prim::author_id(&r, JOIN);
    b.draft.part = join == 1;
    for (label, name, which, hint, key) in [
        (tr!("library.details.tag_prefix"), PREFIX, 2, tr!("library.details.for_example_b"), "prefix"),
        (tr!("cables.editor.description"), DESCRIPTION, 3, tr!("library.details.float_switch"), "description"),
        (tr!("devices.rating"), RATING, 4, "10 A", "rating"),
    ] {
        field(ui, b, label, name, which, hint, false);
        // What the letter stands for is the project's, for every symbol with it: saved with this one.
        if which == 2
            && !b.draft.part
            && let Some(letter) = ecad_model::naming::prefix::TagPrefix::typed(&b.draft.prefix)
        {
            let label = tr!("settings.sheets.letter_stands_for", letter = letter.to_string());
            ui.label(RichText::new(&label).small().color(c32(s.text_2)));
            let mut words = b.draft.letter_words.clone().or_else(|| info.letter_words.clone()).unwrap_or_default();
            let r = TextEntry::new(&mut words, &label).author_id(LETTER_WORDS).placeholder(tr!("library.details.contactors_and_relays")).show(ui);
            if r.changed() {
                b.draft.letter_words = Some(words);
            }
        }
        if let Some((_, v)) = info.overrides.iter().find(|(k, _)| *k == key) {
            ui.horizontal(|ui| {
                ecad_widgets::prim::badge(ui, tr!("library.details.project_overrides_this_v", v = v.to_string()), ecad_widgets::prim::Tone::Neutral);
                if ui.small_button(tr!("checks.panel.go_to_standards")).clicked() {
                    acts.push(Act::Standards(key.to_string()));
                }
            });
        }
    }
}

/// Draw Details for the builder `b`.
pub fn show(ui: &mut egui::Ui, b: &mut Builder, info: &Info) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    let fixed = b.draft.fixed_drawing();
    // The panel's title: what is being made.
    let title = match &b.draft.source {
        Source::New => tr!("commands.actions.new_symbol").to_string(),
        Source::Make { .. } | Source::Promote { .. } => tr!("library.details.make_symbol_from_selection").to_string(),
        Source::Edit { .. } => b.draft.shown_name().to_string(),
    };
    ui.label(RichText::new(title).font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::TITLE)).color(c32(s.text)));
    if matches!(b.draft.source, Source::Edit { builtin: true, .. }) {
        egui::Frame::new().fill(c32(s.accent_soft)).inner_margin(space::S).corner_radius(4.0).show(ui, |ui| {
            let l = ui.label(RichText::new(crate::text::label(BUILTIN_BANNER)).small());
            ecad_widgets::prim::author_id(&l, BANNER);
        });
    }
    let l = ui.label(RichText::new(&info.source).small().color(c32(s.text_2)));
    ecad_widgets::prim::author_id(&l, SOURCE);
    if let Some(v) = &info.versions {
        ui.label(RichText::new(v).small().color(c32(s.text_3)));
    }
    if b.side != Side::Symbol {
        ui.add_space(space::S);
        sides::details(ui, b);
        finish(ui, b, info, &mut acts);
        return acts;
    }
    section(ui, tr!("commands.actions.symbol"));
    field(ui, b, tr!("history.panel.name"), NAME, 0, crate::text::label(draft::NEW_NAME), false);
    field(ui, b, tr!("library.details.key_what_place_and_agents_call"), KEY, 1, tr!("library.details.for_example_float1"), false);
    if let Some(m) = info.missing.iter().find(|m| m.item == ProblemItem::Key && !b.draft.key.trim().is_empty()) {
        ui.label(RichText::new(&m.text).small().color(c32(s.error)));
    }

    drawing_it_is_for(ui, b);
    // A reference arrow is no device's: it has none of a device's values.
    if !b.draft.is_arrow() {
        device_defaults(ui, b, info, &mut acts);
    }

    section(ui, tr!("library.details.connection_points"));
    if b.draft.shape.points.is_empty() {
        let words = if b.draft.shape.contacts.is_some() {
            tr!("library.smart.contacts_bring_theirs")
        } else {
            tr!("library.details.none_yet_connection_point_c_adds")
        };
        ui.label(RichText::new(words).small().color(c32(s.text_3)));
    }
    if !b.draft.is_arrow() {
        let r = ecad_widgets::control::switch_row(ui, &mut b.draft.has_polarity, tr!("inspector.points.has_polarity"), true)
            .on_hover_text(tr!("library.details.works_one_way_round"));
        ecad_widgets::prim::author_id(&r, HAS_POLARITY);
    }
    let mut delete = None;
    for i in 0..b.draft.shape.points.len() {
        let Some(p) = b.draft.shape.points.get(i).cloned() else { continue };
        let row_id = format!("library.details.points.row.{}", p.key);
        let r = ui.horizontal(|ui| {
            let chosen = b.draft.is_selected(Picked::Point(i));
            if ui.selectable_label(chosen, RichText::new(p.key.to_string()).monospace()).clicked() {
                b.draft.select(Picked::Point(i));
            }
            let mut label = p.label.as_ref().map(ToString::to_string).unwrap_or_default();
            let label_id = format!("library.details.points.label.{}", p.key);
            let entry = TextEntry::new(&mut label, tr!("text_styles.connection_point_label")).author_id(&label_id).placeholder("label");
            let e = ui.add_enabled_ui(!fixed, |ui| entry.width(LABEL_WIDTH).show(ui)).inner;
            if e.changed() {
                b.draft.set_label(i, &label);
            }
            let stored = p.accepts.get().to_string();
            let wires_id = format!("library.details.points.wires.{}", p.key);
            let typed = ui
                .add_enabled_ui(!fixed, |ui| {
                    let name = tr!("inspector.points.wires_of", point = p.key.to_string());
                    crate::inspector::points::wires_entry(ui, (&name, &wires_id), &stored, WIRES_WIDTH, true)
                })
                .inner;
            if let Some(typed) = typed {
                b.refusal = b.draft.set_wires(i, &typed).err().map(|e| e.to_string());
            }
            let polarity_id = format!("library.details.points.polarity.{}", p.key);
            if let Some(polarity) = crate::inspector::points::polarity_list(ui, (&p.key.to_string(), &polarity_id), p.polarity, !fixed) {
                b.draft.set_polarity(i, polarity);
            }
            ui.label(RichText::new(format!("{}, {}", draft::fmt_mm(p.at.x), draft::fmt_mm(p.at.y))).small().color(c32(s.text_3)));
            if !fixed
                && ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Delete, tr!("library.details.remove_the_point"))).clicked()
            {
                delete = Some(Picked::Point(i));
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, p.key.to_string()));
        ecad_widgets::prim::author_id(&r.response, &row_id);
        // Under its label: the panel has no room for it beside the rest.
        ui.horizontal(|ui| {
            ui.add_space(SIDE_INDENT);
            ui.label(RichText::new(tr!("inspector.points.side_of", point = p.key.to_string())).small().color(c32(s.text_3)));
            let side_id = format!("library.details.points.side.{}", p.key);
            let side = ui.scope(|ui| crate::inspector::points::side_list(ui, (&p.key.to_string(), &side_id), p.role, !fixed, SIDE_WIDTH));
            side.response.on_hover_text(tr!("library.details.side_of_a_supply"));
            if let Some(side) = side.inner {
                b.draft.set_role(i, side);
            }
        });
    }

    // Asked, not required: a protective device whose poles are not known protects nothing.
    if let Some(p) = info.poles.as_ref().filter(|_| !fixed) {
        ui.label(RichText::new(tr!("library.details.which_points_are_its_poles")).small().color(c32(s.text_2)));
        let ways = [p.clone(), ecad_electrical::symbols::poles::Poles { fed_at: p.feeds.clone(), feeds: p.fed_at.clone() }];
        for (i, way) in ways.iter().enumerate() {
            let words = tr!("library.details.fed_at_with_to_the_load", points = way.fed_at.join(", "), load = way.feeds.join(", "));
            let r = ui.add(ecad_widgets::prim::Button::new(&words).small());
            ecad_widgets::prim::author_id(&r, &format!("{POLES}.{i}"));
            if r.clicked() {
                b.draft.set_poles(way);
            }
        }
    }

    section(ui, tr!("library.browser.text_slots"));
    if b.draft.shape.slots.is_empty() {
        ui.label(RichText::new(tr!("library.details.none_yet_text_slot_s_adds")).small().color(c32(s.text_3)));
    }
    for i in 0..b.draft.shape.slots.len() {
        let Some(sl) = b.draft.shape.slots.get(i).cloned() else { continue };
        let row_id = format!("library.details.slots.row.{}", sl.text);
        let r = ui.horizontal(|ui| {
            let chosen = b.draft.is_selected(Picked::Slot(i));
            if ui.selectable_label(chosen, draft::slot_label(&sl.text.word())).clicked() {
                b.draft.select(Picked::Slot(i));
            }
            let turn = if sl.rotation.0.abs() > 1e-9 { format!(", {}°", Degrees::from(sl.rotation).0.round()) } else { String::new() };
            ui.label(
                RichText::new(tr!(
                    "library.details.at_y_turn",
                    at = (draft::fmt_mm(sl.at.x)).to_string(),
                    y = (draft::fmt_mm(sl.at.y)).to_string(),
                    turn = turn.to_string()
                ))
                .small()
                .color(c32(s.text_3)),
            );
            if ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Delete, tr!("library.details.remove_the_slot"))).clicked() {
                delete = Some(Picked::Slot(i));
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, draft::slot_label(&sl.text.word())));
        ecad_widgets::prim::author_id(&r.response, &row_id);
    }
    if let Some(d) = delete {
        b.draft.delete(d);
    }

    // Make symbol's offers: one decision per row, nothing applied until accepted.
    if !b.draft.shape.offers.is_empty() {
        section(ui, tr!("library.details.offered_not_applied_yet"));
        let mut act: Option<(usize, bool)> = None;
        let next = b.draft.next_point_key();
        for (i, o) in b.draft.shape.offers.iter().enumerate() {
            let (what, line) = match o {
                ecad_electrical::symbols::offers::Offer::Point { at } => (
                    tr!("library.details.line_end").to_string(),
                    tr!(
                        "library.details.offered_as_connection_point_next_at",
                        next = next.to_string(),
                        at = (draft::fmt_mm(at.x)).to_string(),
                        y = (draft::fmt_mm(at.y)).to_string()
                    ),
                ),
                ecad_electrical::symbols::offers::Offer::Slot { text, .. } => {
                    (tr!("library.details.the_text_text", text = text.to_string()), tr!("library.details.offered_as_the_tag_slot_else").to_string())
                }
            };
            let words = what.clone();
            let r = ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(what).small().color(c32(s.connect)));
                    ui.label(RichText::new(line).small().color(c32(s.text_2)));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(ecad_widgets::prim::Button::new(tr!("library.builder.skip")).kind(ecad_widgets::prim::Kind::Quiet).small()).clicked() {
                        act = Some((i, false));
                    }
                    if ui.add(ecad_widgets::prim::Button::new(tr!("library.builder.accept")).small()).clicked() {
                        act = Some((i, true));
                    }
                });
            });
            r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, &words));
            ecad_widgets::prim::author_id(&r.response, &format!("library.details.offers.row.{i}"));
        }
        match act {
            Some((i, true)) => {
                if let Err(e) = b.draft.accept(i) {
                    b.refusal = Some(e.to_string());
                }
            }
            Some((i, false)) => b.draft.delete(Picked::Offer(i)),
            None => {}
        }
        let r = ui.add(ecad_widgets::prim::Button::new(tr!("library.details.accept_all")).small());
        ecad_widgets::prim::author_id(&r, ACCEPT_ALL);
        if r.clicked()
            && let Err(e) = b.draft.accept_all()
        {
            b.refusal = Some(e.to_string());
        }
    }

    if !fixed {
        sides::smart_options(ui, b);
    }

    // Before it can be placed: the rules' Missing list as a checklist.
    section(ui, tr!("library.details.before_it_can_be_placed"));
    let has = |item: ProblemItem| info.missing.iter().any(|m| m.item == item);
    let points = b.draft.made().points.len();
    let mut go: Option<&'static str> = None;
    if need(
        ui,
        !has(ProblemItem::Name) && !has(ProblemItem::Key),
        tr!("library.details.a_name_and_a_key"),
        if has(ProblemItem::Name) || has(ProblemItem::Key) { tr!("library.details.to_do") } else { tr!("library.details.done") },
        "name",
        Some(tr!("history.panel.name")),
    ) {
        go = Some(if has(ProblemItem::Name) { "name" } else { "key" });
    }
    let pts =
        if points == 0 { tr!("library.details.to_do").to_string() } else { tr!("library.details.done_points_so_far", points = points.to_string()) };
    if need(
        ui,
        !has(ProblemItem::Point),
        tr!("library.details.at_least_one_connection_point"),
        &pts,
        "point",
        Some(tr!("library.details.add_a_point")),
    ) {
        go = Some("point");
    }
    let tagged = !b.draft.part && !b.draft.is_arrow();
    if tagged
        && need(
            ui,
            !has(ProblemItem::Prefix),
            tr!("library.details.a_tag_prefix"),
            if has(ProblemItem::Prefix) { tr!("library.details.to_do") } else { tr!("library.details.done") },
            "prefix",
            Some(tr!("library.details.add_a_prefix")),
        )
    {
        go = Some("prefix");
    }
    if tagged
        && need(
            ui,
            !has(ProblemItem::Slot),
            tr!("library.details.a_tag_slot_so_the_tag"),
            if has(ProblemItem::Slot) { tr!("library.details.to_do") } else { tr!("library.details.done") },
            "slot",
            Some(tr!("library.details.add_a_tag_slot")),
        )
    {
        go = Some("slot");
    }
    for m in info.missing.iter().filter(|m| m.item == ProblemItem::Other) {
        let l = ui.label(RichText::new(&m.text).small().color(c32(s.warning)));
        ecad_widgets::prim::author_id(&l, "library.details.missing.other");
    }
    ui.label(RichText::new(tr!("library.details.optional_point_labels_a_description_slot")).small().color(c32(s.text_3)));
    match go {
        Some("name") => b.focus = Some(NAME),
        Some("key") => b.focus = Some(KEY),
        Some("prefix") => b.focus = Some(PREFIX),
        Some("point") => b.set_tool(Tool::Point),
        Some("slot") => {
            b.set_tool(Tool::Slot);
            b.slot_text = "tag".into();
        }
        _ => {}
    }

    if let Source::Make { page_number, replace, .. } = &mut b.draft.source {
        ui.add_space(space::M);
        let r = ecad_widgets::prim::Checkbox::new(
            replace,
            &tr!("library.details.replace_the_drawing_on_page_page", page_number = page_number.to_string()),
        )
        .show(ui);
        ecad_widgets::prim::author_id(&r, REPLACE);
    }
    finish(ui, b, info, &mut acts);
    acts
}

/// What was refused, and Save, Save as new and Cancel, which every side has.
fn finish(ui: &mut egui::Ui, b: &mut Builder, info: &Info, acts: &mut Vec<Act>) {
    let s = ecad_widgets::SHELL;
    if let Some(e) = &b.refusal {
        ui.add_space(space::S);
        let l = ui.label(RichText::new(e).small().color(c32(s.error)));
        ecad_widgets::prim::author_id(&l, REFUSAL);
    }

    ui.add_space(space::M);
    if b.ask_discard {
        ui.label(tr!("library.details.discard_the_draft_of_draft", draft = b.draft.shown_name().to_string()));
        ui.horizontal(|ui| {
            let d = ui.add(ecad_widgets::prim::Button::new(tr!("library.browser.discard")).kind(ecad_widgets::prim::Kind::Danger).small());
            ecad_widgets::prim::author_id(&d, DISCARD);
            if d.clicked() {
                acts.push(Act::Close(true));
            }
            let k = ui.add(ecad_widgets::prim::Button::new(tr!("library.details.keep")).kind(ecad_widgets::prim::Kind::Quiet).small());
            ecad_widgets::prim::author_id(&k, KEEP);
            if k.clicked() {
                b.ask_discard = false;
            }
        });
        return;
    }
    let offers = !b.draft.shape.offers.is_empty();
    let why: Option<String> = if !info.writable {
        Some(crate::text::label(WRITES_OFF).into())
    } else if offers {
        info.missing_after_offers.first().map(|m| m.text.clone())
    } else {
        info.missing.first().map(|m| m.text.clone())
    };
    ui.horizontal(|ui| {
        let edit = matches!(b.draft.source, Source::Edit { .. });
        let label = if edit {
            tr!("library.details.save")
        } else if offers {
            tr!("library.details.accept_all_and_save_to_project")
        } else {
            tr!("library.details.save_to_project")
        };
        let mut save = ecad_widgets::prim::Button::new(label).kind(ecad_widgets::prim::Kind::Primary);
        if let Some(w) = &why {
            save = save.disabled(w);
        }
        let r = ui.add(save);
        ecad_widgets::prim::author_id(&r, SAVE);
        if r.clicked() && why.is_none() {
            if offers && let Err(e) = b.draft.accept_all() {
                b.refusal = Some(e.to_string());
                return;
            }
            acts.push(Act::Save);
        }
        if edit {
            let mut as_new = ecad_widgets::prim::Button::new(tr!("library.details.save_as_new")).kind(ecad_widgets::prim::Kind::Quiet);
            if let Some(w) = &why {
                as_new = as_new.disabled(w);
            }
            let r = ui.add(as_new);
            ecad_widgets::prim::author_id(&r, SAVE_AS);
            if r.clicked() && why.is_none() {
                acts.push(Act::SaveAsNew);
            }
        }
        let c = ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).kind(ecad_widgets::prim::Kind::Quiet));
        ecad_widgets::prim::author_id(&c, CANCEL);
        if c.clicked() {
            if b.draft.changed() {
                b.ask_discard = true;
            } else {
                acts.push(Act::Close(true));
            }
        }
    });
    if let Some(why) = why.as_ref().filter(|_| b.side != Side::Symbol) {
        ui.label(RichText::new(why).small().color(c32(s.warning)));
    }
    if why.is_none() {
        ui.label(RichText::new(tr!("library.details.the_draft_is_kept_while_you")).small().color(c32(s.text_3)));
    }
}
