//! The builder's Details (the right panel, 380 px): name,
//! key, source and version; the symbol's defaults with a note where the project overrides one;
//! its connection points and text slots as rows; what it still needs before it can be placed,
//! with a button for each; Save, Save as new, Cancel.

use cadcraft_ui_egui::i18n;
use ecad_electrical::symbols::commands::ProblemItem;
use ecad_model::geometry::units::Degrees;
use ecad_widgets::control::TextEntry;
use ecad_widgets::tokens::space;
use eframe::egui::{self, Color32, RichText};

use crate::library::builder::{Builder, Tool};
use crate::library::draft::{self, Missing, Picked, Source};

/// The check mark: a tick's points (from the box's left centre, bottom centre and right top) and stroke, px.
const TICK: [egui::Vec2; 3] = [egui::vec2(1.0, 0.0), egui::vec2(-1.0, -2.0), egui::vec2(-1.0, 2.0)];
const TICK_PX: f32 = 1.6;
/// The warning mark: its triangle's points (from the box's top centre and bottom corners), bar and stroke, px.
const TRIANGLE: [egui::Vec2; 3] = [egui::vec2(0.0, 1.0), egui::vec2(0.5, -1.0), egui::vec2(-0.5, -1.0)];
const WARNING_BAR: [egui::Vec2; 2] = [egui::vec2(0.0, -1.5), egui::vec2(0.0, 1.5)];
const WARNING_PX: f32 = 1.3;

/// The width of a point's label entry.
const LABEL_WIDTH: f32 = 120.0;

/// Element names.
pub const DETAILS: &str = "library.details";
pub const NAME: &str = "library.details.name";
pub const KEY: &str = "library.details.key";
pub const PREFIX: &str = "library.details.prefix";
pub const DESCRIPTION: &str = "library.details.description";
pub const RATING: &str = "library.details.rating";
pub const JOIN: &str = "library.details.join";
pub const SOURCE: &str = "library.details.source";
pub const BANNER: &str = "library.details.banner";
pub const SAVE: &str = "library.details.save";
pub const SAVE_AS: &str = "library.details.saveas";
pub const CANCEL: &str = "library.details.cancel";
pub const DISCARD: &str = "library.details.discard";
pub(crate) const KEEP: &str = "library.details.keep";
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
    /// Per default (`prefix`, `description`, `rating`): the project's own value that overrides
    /// the symbol's for its placements.
    pub overrides: Vec<(&'static str, String)>,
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
fn section(ui: &mut egui::Ui, title: &str) {
    let s = ecad_widgets::SHELL;
    ui.add_space(space::M);
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ecad_widgets::tokens::line::HAIRLINE_PX), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, c32(s.line)));
    ui.add_space(space::S);
    ui.label(RichText::new(title).strong().color(c32(s.text)));
    ui.add_space(space::XS);
}

/// One labelled text field; focused when the Missing list asked for it.
fn field(ui: &mut egui::Ui, b: &mut Builder, label: &str, name: &'static str, which: usize, hint: &str, read_only: bool) {
    ui.label(RichText::new(label).small().color(c32(ecad_widgets::SHELL.text_2)));
    let d = &mut b.draft;
    let text = match which {
        0 => &mut d.name,
        1 => &mut d.key,
        2 => &mut d.prefix,
        3 => &mut d.description,
        _ => &mut d.rating,
    };
    let r = ui.add_enabled_ui(!read_only, |ui| TextEntry::new(text, name).placeholder(hint).show(ui)).inner;
    if b.focus == Some(name) {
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
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("library.details.missing.{item}")));
                clicked = r.clicked();
            }
            ecad_widgets::prim::pill(ui, pill, if done { ecad_widgets::prim::Tone::Ok } else { ecad_widgets::prim::Tone::Warning });
        });
    });
    r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("library.details.need.{item}")));
    clicked
}

/// Draw Details for the builder `b`.
pub fn show(ui: &mut egui::Ui, b: &mut Builder, info: &Info) -> Vec<Act> {
    let s = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    let fixed = b.draft.fixed_drawing();
    // The panel's title: what is being made.
    let title = match &b.draft.source {
        Source::New => i18n::t("New symbol").to_string(),
        Source::Make { .. } | Source::Promote { .. } => i18n::t("Make symbol from selection").to_string(),
        Source::Edit { .. } => b.draft.shown_name().to_string(),
    };
    ui.label(RichText::new(title).font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::TITLE)).color(c32(s.text)));
    if matches!(b.draft.source, Source::Edit { builtin: true, .. }) {
        egui::Frame::new().fill(c32(s.accent_soft)).inner_margin(space::S).corner_radius(4.0).show(ui, |ui| {
            ui.label(RichText::new(i18n::t(BUILTIN_BANNER)).small()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, BANNER));
        });
    }
    ui.label(RichText::new(&info.source).small().color(c32(s.text_2))).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, SOURCE));
    if let Some(v) = &info.versions {
        ui.label(RichText::new(v).small().color(c32(s.text_3)));
    }
    section(ui, i18n::t("Symbol"));
    field(ui, b, i18n::t("Name"), NAME, 0, i18n::t(draft::NEW_NAME), false);
    field(ui, b, i18n::t("Key (what Place and agents call it)"), KEY, 1, i18n::t("for example float1"), false);
    if let Some(m) = info.missing.iter().find(|m| m.item == ProblemItem::Key && !b.draft.key.trim().is_empty()) {
        ui.label(RichText::new(&m.text).small().color(c32(s.error)));
    }

    section(ui, i18n::t("Defaults"));
    let mut join = usize::from(b.draft.part);
    let r = ui.horizontal(|ui| ecad_widgets::prim::segmented(ui, &mut join, &[i18n::t("A device of its own"), i18n::t("Part of a device")])).inner;
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::RadioGroup, true, JOIN));
    b.draft.part = join == 1;
    for (label, name, which, hint, key) in [
        (i18n::t("Tag prefix"), PREFIX, 2, i18n::t("for example B"), "prefix"),
        (i18n::t("Description"), DESCRIPTION, 3, i18n::t("Float switch"), "description"),
        (i18n::t("Rating"), RATING, 4, "10 A", "rating"),
    ] {
        field(ui, b, label, name, which, hint, false);
        if let Some((_, v)) = info.overrides.iter().find(|(k, _)| *k == key) {
            ui.horizontal(|ui| {
                ecad_widgets::prim::badge(
                    ui,
                    i18n::format("Project overrides this: {v}", &[("v", v.to_string())]),
                    ecad_widgets::prim::Tone::Neutral,
                );
                if ui.small_button(i18n::t("Go to Standards")).clicked() {
                    acts.push(Act::Standards(key.to_string()));
                }
            });
        }
    }

    section(ui, i18n::t("Connection points"));
    if b.draft.shape.points.is_empty() {
        ui.label(RichText::new(i18n::t("None yet. Connection point (C) adds one.")).small().color(c32(s.text_3)));
    }
    let mut delete = None;
    for i in 0..b.draft.shape.points.len() {
        let Some(p) = b.draft.shape.points.get(i).cloned() else { continue };
        let name = format!("library.details.points.row.{}", p.key);
        let r = ui.horizontal(|ui| {
            let chosen = b.selected == Some(Picked::Point(i));
            if ui.selectable_label(chosen, RichText::new(p.key.to_string()).monospace()).clicked() {
                b.selected = Some(Picked::Point(i));
            }
            let mut label = p.label.as_ref().map(ToString::to_string).unwrap_or_default();
            let label_name = format!("library.details.points.label.{}", p.key);
            let e = ui.add_enabled_ui(!fixed, |ui| TextEntry::new(&mut label, &label_name).placeholder("label").width(LABEL_WIDTH).show(ui)).inner;
            if e.changed() {
                b.draft.set_label(i, &label);
            }
            ui.label(RichText::new(format!("{}, {}", draft::fmt_mm(p.at.x), draft::fmt_mm(p.at.y))).small().color(c32(s.text_3)));
            if !fixed && ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Delete, i18n::t("Remove the point"))).clicked() {
                delete = Some(Picked::Point(i));
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, &name));
    }

    section(ui, i18n::t("Text slots"));
    if b.draft.shape.slots.is_empty() {
        ui.label(RichText::new(i18n::t("None yet. Text slot (S) adds one.")).small().color(c32(s.text_3)));
    }
    for i in 0..b.draft.shape.slots.len() {
        let Some(sl) = b.draft.shape.slots.get(i).cloned() else { continue };
        let name = format!("library.details.slots.row.{}", sl.text);
        let r = ui.horizontal(|ui| {
            let chosen = b.selected == Some(Picked::Slot(i));
            if ui.selectable_label(chosen, draft::slot_label(&sl.text.word())).clicked() {
                b.selected = Some(Picked::Slot(i));
            }
            let turn = if sl.rotation.0.abs() > 1e-9 { format!(", {}°", Degrees::from(sl.rotation).0.round()) } else { String::new() };
            ui.label(
                RichText::new(i18n::format(
                    "{at}, {y}{turn}",
                    &[("at", (draft::fmt_mm(sl.at.x)).to_string()), ("y", (draft::fmt_mm(sl.at.y)).to_string()), ("turn", turn.to_string())],
                ))
                .small()
                .color(c32(s.text_3)),
            );
            if ui.add(ecad_widgets::prim::IconButton::new(ecad_widgets::tokens::Icon::Delete, i18n::t("Remove the slot"))).clicked() {
                delete = Some(Picked::Slot(i));
            }
        });
        r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, &name));
    }
    if let Some(d) = delete {
        b.draft.delete(d);
        b.selected = None;
    }

    // Make symbol's offers: one decision per row, nothing applied until accepted.
    if !b.draft.shape.offers.is_empty() {
        section(ui, i18n::t("Offered, not applied yet"));
        let mut act: Option<(usize, bool)> = None;
        let next = b.draft.next_point_key();
        for (i, o) in b.draft.shape.offers.iter().enumerate() {
            let (what, line) = match o {
                ecad_electrical::symbols::offers::Offer::Point { at } => (
                    i18n::t("Line end").to_string(),
                    i18n::format(
                        "Offered as connection point {next} at {at}, {y}",
                        &[("next", next.to_string()), ("at", (draft::fmt_mm(at.x)).to_string()), ("y", (draft::fmt_mm(at.y)).to_string())],
                    ),
                ),
                ecad_electrical::symbols::offers::Offer::Slot { text, .. } => (
                    i18n::format("The text \"{text}\"", &[("text", text.to_string())]),
                    i18n::t("Offered as the tag slot; else kept as lettering").to_string(),
                ),
            };
            let r = ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(what).small().color(c32(s.connect)));
                    ui.label(RichText::new(line).small().color(c32(s.text_2)));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(ecad_widgets::prim::Button::new(i18n::t("Skip")).kind(ecad_widgets::prim::Kind::Quiet).small()).clicked() {
                        act = Some((i, false));
                    }
                    if ui.add(ecad_widgets::prim::Button::new(i18n::t("Accept")).small()).clicked() {
                        act = Some((i, true));
                    }
                });
            });
            r.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Row, true, format!("library.details.offers.row.{i}")));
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
        let r = ui.add(ecad_widgets::prim::Button::new(i18n::t("Accept all")).small());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ACCEPT_ALL));
        if r.clicked()
            && let Err(e) = b.draft.accept_all()
        {
            b.refusal = Some(e.to_string());
        }
    }

    // Before it can be placed: the rules' Missing list as a checklist.
    section(ui, i18n::t("Before it can be placed"));
    let has = |item: ProblemItem| info.missing.iter().any(|m| m.item == item);
    let points = b.draft.shape.points.len();
    let mut go: Option<&'static str> = None;
    if need(
        ui,
        !has(ProblemItem::Name) && !has(ProblemItem::Key),
        i18n::t("A name and a key"),
        if has(ProblemItem::Name) || has(ProblemItem::Key) { i18n::t("To do") } else { i18n::t("Done") },
        "name",
        Some(i18n::t("Name")),
    ) {
        go = Some(if has(ProblemItem::Name) { "name" } else { "key" });
    }
    let pts = if points == 0 { i18n::t("To do").to_string() } else { i18n::format("Done, {points} so far", &[("points", points.to_string())]) };
    if need(ui, !has(ProblemItem::Point), i18n::t("At least one connection point"), &pts, "point", Some(i18n::t("Add a point"))) {
        go = Some("point");
    }
    if !b.draft.part
        && need(
            ui,
            !has(ProblemItem::Prefix),
            i18n::t("A tag prefix"),
            if has(ProblemItem::Prefix) { i18n::t("To do") } else { i18n::t("Done") },
            "prefix",
            Some(i18n::t("Add a prefix")),
        )
    {
        go = Some("prefix");
    }
    if !b.draft.part
        && need(
            ui,
            !has(ProblemItem::Slot),
            i18n::t("A tag slot, so the tag has a place"),
            if has(ProblemItem::Slot) { i18n::t("To do") } else { i18n::t("Done") },
            "slot",
            Some(i18n::t("Add a tag slot")),
        )
    {
        go = Some("slot");
    }
    for m in info.missing.iter().filter(|m| m.item == ProblemItem::Other) {
        ui.label(RichText::new(&m.text).small().color(c32(s.warning)))
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, "library.details.missing.other"));
    }
    ui.label(RichText::new(i18n::t("Optional: point labels, a description slot, a 90° turn.")).small().color(c32(s.text_3)));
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
        let r = ui.checkbox(
            replace,
            i18n::format("Replace the drawing on page {page_number} with this symbol", &[("page_number", page_number.to_string())]),
        );
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *replace, REPLACE));
    }
    if let Some(e) = &b.refusal {
        ui.add_space(space::S);
        ui.label(RichText::new(e).small().color(c32(s.error))).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, REFUSAL));
    }

    ui.add_space(space::M);
    if b.ask_discard {
        ui.label(i18n::format("Discard the draft of {draft}?", &[("draft", b.draft.shown_name().to_string())]));
        ui.horizontal(|ui| {
            let d = ui.add(ecad_widgets::prim::Button::new(i18n::t("Discard")).kind(ecad_widgets::prim::Kind::Danger).small());
            d.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, DISCARD));
            if d.clicked() {
                acts.push(Act::Close(true));
            }
            let k = ui.add(ecad_widgets::prim::Button::new(i18n::t("Keep")).kind(ecad_widgets::prim::Kind::Quiet).small());
            k.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, KEEP));
            if k.clicked() {
                b.ask_discard = false;
            }
        });
        return acts;
    }
    let offers = !b.draft.shape.offers.is_empty();
    let why: Option<String> = if !info.writable {
        Some(WRITES_OFF.into())
    } else if offers {
        info.missing_after_offers.first().map(|m| m.text.clone())
    } else {
        info.missing.first().map(|m| m.text.clone())
    };
    ui.horizontal(|ui| {
        let edit = matches!(b.draft.source, Source::Edit { .. });
        let label = if edit {
            i18n::t("Save…")
        } else if offers {
            i18n::t("Accept all and save to project")
        } else {
            i18n::t("Save to project")
        };
        let mut save = ecad_widgets::prim::Button::new(label).kind(ecad_widgets::prim::Kind::Primary);
        if let Some(w) = &why {
            save = save.disabled(w);
        }
        let r = ui.add(save);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, why.is_none(), SAVE));
        if r.clicked() && why.is_none() {
            if offers && let Err(e) = b.draft.accept_all() {
                b.refusal = Some(e.to_string());
                return;
            }
            acts.push(Act::Save);
        }
        if edit {
            let mut as_new = ecad_widgets::prim::Button::new(i18n::t("Save as new")).kind(ecad_widgets::prim::Kind::Quiet);
            if let Some(w) = &why {
                as_new = as_new.disabled(w);
            }
            let r = ui.add(as_new);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, why.is_none(), SAVE_AS));
            if r.clicked() && why.is_none() {
                acts.push(Act::SaveAsNew);
            }
        }
        let c = ui.add(ecad_widgets::prim::Button::new(i18n::t("Cancel")).kind(ecad_widgets::prim::Kind::Quiet));
        c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, CANCEL));
        if c.clicked() {
            if b.draft.changed() {
                b.ask_discard = true;
            } else {
                acts.push(Act::Close(true));
            }
        }
    });
    if why.is_none() {
        ui.label(RichText::new(i18n::t("The draft is kept while you work; Save is the only write.")).small().color(c32(s.text_3)));
    }
    acts
}
