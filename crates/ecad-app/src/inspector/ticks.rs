//! The texts of a symbol or a page, each with its tick, where that is set, and Reset where it is set here. The Symbol and
//! Page cards draw the same rows; the project's are on Settings ▸ Text and tags, with the same defaults.

use super::{Cx, Inspector, InspectorAction, Row, setdefault_line};
use crate::inspector::widgets as w;
use ecad_electrical::defaults::print::{TAG_FORM, TagForm};
use ecad_electrical::defaults::text::OFFSET;
use ecad_model::look::ShownText;
use ecad_model::{UserFieldNo, Word};
use ecad_text_macros::tr;
use ecad_widgets::prim;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

/// The width of the offset's box.
const OFFSET_WIDTH: f32 = 80.0;

/// The defaults of a symbol's rows: whether each text is shown, whether the tag is printed with its function and location, and
/// how far the block stands off.
pub(super) fn entries() -> impl Iterator<Item = &'static ecad_model::registry::Entry> {
    ShownText::AT_SYMBOL.into_iter().map(ecad_drawing_style::text::shown_entry).chain([&TAG_FORM, &OFFSET])
}

/// A text's name in the language shown.
pub(crate) fn name(text: ShownText) -> &'static str {
    match text {
        ShownText::Tag => tr!("cables.editor.tag"),
        ShownText::Description => tr!("cables.editor.description"),
        ShownText::Reference => tr!("inspector.texts.reference"),
        ShownText::PointLabel => tr!("inspector.layout_tab.pin_labels"),
        ShownText::ContinuationName => tr!("inspector.texts.reference_name"),
        ShownText::Manufacturer => tr!("checks.which.field_manufacturer"),
        ShownText::ManufacturerPartNo => crate::text::label(ecad_model::objects::fields::FieldId::ManufacturerPartNo.label()),
        ShownText::DeviceLocation => tr!("cables.editor.location"),
        ShownText::Function => tr!("cables.editor.function"),
        _ => tr!("commands.actions.text"),
    }
}

/// The name of a device's user field `n`: the project's (`named`), else its number.
pub(crate) fn user_name(named: &[(UserFieldNo, String)], n: UserFieldNo) -> String {
    let own = named.iter().find(|(x, _)| *x == n).map(|(_, name)| name.clone());
    own.unwrap_or_else(|| tr!("settings.user_fields.field_n", n = n.word().to_string()))
}

/// The user field the default `key` shows, of one that shows a user field.
pub(crate) fn user_field(key: &str) -> Option<UserFieldNo> {
    UserFieldNo::ALL.iter().copied().find(|n| ecad_drawing_style::text::shown_entry(ShownText::of_user_field(*n)).key == key)
}

impl Inspector {
    fn row_of(&self, key: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.key == key)
    }

    /// The tick of `text`: `beside` draws what else its line holds, from the right, left of where the value comes from.
    pub(super) fn tick(
        &self, ui: &mut egui::Ui, text: ShownText, writable: bool, out: &mut Vec<InspectorAction>,
        beside: impl FnOnce(&mut egui::Ui, &mut Vec<InspectorAction>),
    ) {
        let Some(row) = self.row_of(ecad_drawing_style::text::shown_entry(text).key) else { return };
        ui.horizontal(|ui| {
            ui.set_min_height(w::FIELD_H);
            let label = if text.user_field().is_some() { row.label.as_str() } else { name(text) };
            let mut on = row.on;
            let set = row.here.filter(|_| writable);
            let r = ui.add_enabled_ui(set.is_some(), |ui| prim::Checkbox::new(&mut on, label).show(ui)).inner;
            prim::author_id(&r, &format!("ecad.inspector.{}", row.key));
            let changed = r.changed() || on != row.on;
            r.on_hover_text(&row.value);
            if let Some((level, target)) = set.filter(|_| changed) {
                let word = ecad_model::naming::words::flag_word(on);
                out.push(InspectorAction::Run(row.key, setdefault_line(row.key, level, target, Some(word))));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                super::origin(ui, row, writable, out);
                beside(ui, out);
            });
        });
        self.refused(ui, row.key);
    }

    /// Under the tag: whether it is printed alone or with its function and location.
    pub(super) fn tag_form(&self, ui: &mut egui::Ui, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(row) = self.row_of(TAG_FORM.key) else { return };
        ui.horizontal(|ui| {
            ui.add_space(space::L);
            let set = row.here.filter(|_| writable);
            let mut at = usize::from(row.word == TagForm::Full.word());
            let words = [tr!("cables.editor.tag"), tr!("inspector.texts.full_tag")];
            let id = format!("ecad.inspector.{}", row.key);
            let picked = ui.add_enabled_ui(set.is_some(), |ui| prim::Segmented::new(&mut at, &words).name(&id).show(ui)).inner.clicked;
            if let (Some(_), Some((level, target)), Some(word)) = (picked, set, TagForm::WORDS.get(at)) {
                out.push(InspectorAction::Run(row.key, setdefault_line(row.key, level, target, Some(word))));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::origin(ui, row, writable, out));
        });
        self.refused(ui, row.key);
    }

    /// How far the block of texts stands off the symbol, in the project's unit: typed here for this symbol alone.
    pub(super) fn offset(&self, ui: &mut egui::Ui, unit: ecad_model::LengthUnit, writable: bool, out: &mut Vec<InspectorAction>) {
        let Some(row) = self.row_of(OFFSET.key) else { return };
        let label = tr!("inspector.texts.offset");
        w::row(ui, label, |ui| {
            let set = row.here.filter(|_| writable);
            let id = format!("ecad.inspector.{}", row.key);
            let typed = crate::inspector::points::entry(ui, (label, &id), &row.value, OFFSET_WIDTH, set.is_some(), None);
            if let (Some(typed), Some((level, target))) = (typed, set) {
                let line = crate::settings::standards_list::typed_value(&OFFSET, &typed, unit)
                    .map_err(crate::AppError::from)
                    .and_then(|v| setdefault_line(row.key, level, target, Some(&v)));
                out.push(InspectorAction::Run(row.key, line));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| super::origin(ui, row, writable, out));
        });
        self.refused(ui, row.key);
    }

    /// The refusal of the last change of `key`, under its row.
    pub(super) fn refused(&self, ui: &mut egui::Ui, key: &str) {
        if let Some(e) = self.errors.get(key) {
            ui.label(w::rich(ui, e, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
        }
    }
}

/// The place of the default `key` among the texts beside a symbol; `None` for any other.
pub(crate) fn rank(key: &str) -> Option<usize> {
    match key {
        k if k == TAG_FORM.key => Some(1),
        k if k == OFFSET.key => Some(2 * ShownText::AT_SYMBOL.len()),
        k => ShownText::AT_SYMBOL.iter().position(|t| ecad_drawing_style::text::shown_entry(*t).key == k).map(|i| 2 * i),
    }
}

/// Whether the default `key` is on the Page card's Texts shown.
pub(super) fn is_text(key: &str) -> bool {
    key == TAG_FORM.key || on_page().any(|t| ecad_drawing_style::text::shown_entry(t).key == key)
}

fn on_page() -> impl Iterator<Item = ShownText> {
    ShownText::AT_SYMBOL.into_iter().chain([ShownText::ContinuationName])
}

/// The Page card's Texts shown: what the page's symbols print unless one says otherwise.
pub(super) fn on_a_page(ui: &mut egui::Ui, cx: &mut Cx<'_>, folded: &mut w::Folds, out: &mut Vec<InspectorAction>) {
    let insp = &*cx.insp;
    let on = on_page().filter(|t| insp.row_of(ecad_drawing_style::text::shown_entry(*t).key).is_some_and(|r| r.on)).count();
    let all = on_page().filter(|t| insp.row_of(ecad_drawing_style::text::shown_entry(*t).key).is_some()).count();
    let summary = if on == all { tr!("inspector.texts.all_on").to_string() } else { tr!("inspector.texts.some_on", on = on.to_string()) };
    w::section(ui, folded, cx.full, "page-texts", tr!("inspector.device.texts_shown"), &summary, true, |ui| {
        for text in on_page() {
            insp.tick(ui, text, cx.writable, out, |ui, _| {
                // On, but by itself: only where it is not the page's or the box's.
                if let Some(r) = insp.row_of(ecad_drawing_style::text::shown_entry(text).key).filter(|r| r.differs) {
                    ui.label(w::rich(ui, tr!("inspector.texts.where_it_differs"), ui_type::SMALL, w::text_2())).on_hover_text(&r.value);
                }
            });
            if text == ShownText::Tag {
                insp.tag_form(ui, cx.writable, out);
            }
        }
    });
}
