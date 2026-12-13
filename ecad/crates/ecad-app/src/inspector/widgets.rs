//! The inspector's pieces: a titled section that folds and shows a
//! one-line summary of what is set, the label-and-value rows, a segmented control and the small
//! bits drawn alike on every tab. Grey text is read from the drawing; an input box is something
//! you set here.

use std::collections::BTreeSet;

use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Color32, Rect, Response, RichText, Sense, Stroke, pos2, vec2};

/// A severity mark's stroke, px.
const MARK_PX: f32 = 1.4;
/// A note's i: its stem and dot, from the mark's centre.
const INFO_STEM: [egui::Vec2; 2] = [egui::vec2(0.0, -0.5), egui::vec2(0.0, 3.5)];
const INFO_DOT: egui::Vec2 = egui::vec2(0.0, -3.0);
/// An error's bar and dot.
const ERROR_BAR: [egui::Vec2; 2] = [egui::vec2(0.0, -3.5), egui::vec2(0.0, 0.8)];
const ERROR_DOT: egui::Vec2 = egui::vec2(0.0, 3.0);
/// A warning's triangle, bar and dot.
const WARNING_TRIANGLE: [egui::Vec2; 3] = [egui::vec2(0.0, -6.5), egui::vec2(7.0, 5.5), egui::vec2(-7.0, 5.5)];
const WARNING_BAR: [egui::Vec2; 2] = [egui::vec2(0.0, -2.5), egui::vec2(0.0, 1.5)];
const WARNING_DOT: egui::Vec2 = egui::vec2(0.0, 3.6);

/// The label column's width.
pub(crate) const LABEL_W: f32 = ecad_widgets::tokens::size::LABEL_COLUMN;
/// A row's height (a value box is `size::CONTROL_SMALL`, centred in it).
pub(crate) const FIELD_H: f32 = ecad_widgets::tokens::size::CONTROL;

pub(crate) fn font(ui: &egui::Ui, style: ecad_widgets::tokens::ui_type::TypeStyle) -> egui::FontId {
    ecad_widgets::fonts::font(ui.ctx(), style)
}

pub(crate) fn text() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.text)
}
pub(crate) fn text_2() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.text_2)
}
pub(crate) fn text_3() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.text_3)
}
pub(crate) fn raised() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.raised)
}
/// Text in a style and colour.
pub(crate) fn rich(ui: &egui::Ui, s: impl Into<String>, style: ui_type::TypeStyle, colour: Color32) -> RichText {
    RichText::new(s).font(font(ui, style)).color(colour)
}

/// A hairline across the panel (between sections), from edge to edge of `full`.
pub(crate) fn rule(ui: &mut egui::Ui, full: egui::Rangef) {
    ecad_widgets::panel::hairline(ui, full);
}

/// The stable id (author id) of a section's header; its accessible name is its title.
pub fn section_name(id: &str) -> String {
    format!("ecad.inspector.section.{id}")
}

/// Which sections of the Properties card are folded and which are pinned, and Auto-collapse: opening a section
/// folds the other unpinned sections drawn in the card. One per card, kept with the inspector.
#[derive(Debug, Clone, Default)]
pub struct Folds {
    /// Folded section ids; a section that starts folded is held as `!id` once opened.
    folded: BTreeSet<String>,
    /// Pinned section ids: never folded by opening another.
    pub pinned: BTreeSet<String>,
    /// Auto-collapse, from the shell's setting, read each frame.
    pub auto: bool,
    /// The sections drawn this frame, and whether each starts folded.
    drawn: Vec<(String, bool)>,
    /// The section opened this frame.
    opened: Option<String>,
}

impl Folds {
    pub fn is_folded(&self, id: &str, start_folded: bool) -> bool {
        if start_folded { !self.folded.contains(&format!("!{id}")) } else { self.folded.contains(id) }
    }

    /// Fold section `id` (`true`) or open it.
    pub fn set_folded(&mut self, id: &str, start_folded: bool, fold: bool) {
        let (key, add) = if start_folded { (format!("!{id}"), !fold) } else { (id.to_string(), fold) };
        if add {
            self.folded.insert(key);
        } else {
            self.folded.remove(&key);
        }
    }

    pub fn is_pinned(&self, id: &str) -> bool {
        self.pinned.contains(id)
    }

    /// Start a frame: nothing drawn yet; `auto` is the shell's Auto-collapse.
    pub fn begin(&mut self, auto: bool) {
        self.drawn.clear();
        self.opened = None;
        self.auto = auto;
    }

    /// End a frame: with Auto-collapse on, a section opened this frame folds the other unpinned sections drawn.
    pub fn end(&mut self) {
        let Some(open) = self.opened.take().filter(|_| self.auto) else { return };
        for (id, start) in std::mem::take(&mut self.drawn) {
            if id != open && !self.pinned.contains(&id) {
                self.set_folded(&id, start, true);
            }
        }
    }
}

/// A section's pin, at the right of its header (its stable id `<header id>.pin`).
pub(crate) const PIN_W: f32 = 22.0;

/// A titled section that folds: `˅ Title ......... summary  pin`. A section starts folded when `start_folded` and
/// it has never been opened. Opening it with Auto-collapse on folds the card's other unpinned sections; its pin
/// keeps it open. Returns whether it is open.
pub(crate) fn section(
    ui: &mut egui::Ui, folds: &mut Folds, full: egui::Rangef, id: &str, title: &str, summary: &str, start_folded: bool,
    body: impl FnOnce(&mut egui::Ui),
) -> bool {
    let is_folded = folds.is_folded(id, start_folded);
    folds.drawn.push((id.to_string(), start_folded));
    ui.add_space(space::S);
    let resp = ecad_widgets::panel::section_header_with(ui, !is_folded, title, summary, PIN_W);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    ecad_widgets::prim::author_id(&resp, &section_name(id));
    // The pin, at the header's right end.
    let pinned = folds.is_pinned(id);
    let pin_rect = Rect::from_min_max(pos2(resp.rect.right() - PIN_W, resp.rect.top()), resp.rect.max);
    let pin = ui.interact(pin_rect, egui::Id::unique(("ecad.inspector.section.pin", id)), Sense::click());
    let pin_label = tr!("shell.cards.pin_name", name = title.to_string());
    pin.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, pinned, &pin_label));
    ecad_widgets::prim::author_id(&pin, &format!("{}.pin", section_name(id)));
    if pinned || pin.hovered() || resp.hovered() {
        let s = ecad_widgets::SHELL;
        let ink = if pinned {
            s.accent
        } else if pin.hovered() {
            s.text
        } else {
            s.text_3
        };
        crate::shell::glyphs::pin(ui.painter(), pin_rect.shrink(space::XS), ecad_widgets::color(ink), pinned);
    }
    if pin.clicked() {
        if pinned {
            folds.pinned.remove(id);
        } else {
            folds.pinned.insert(id.to_string());
        }
    } else if resp.clicked() {
        folds.set_folded(id, start_folded, !is_folded);
        if is_folded {
            folds.opened = Some(id.to_string());
        }
    }
    if !is_folded {
        ui.add_space(ecad_widgets::panel::BODY_GAP);
        body(ui);
    }
    ecad_widgets::panel::rule(ui, full);
    !is_folded
}

/// `text` cut to `n` characters with an ellipsis.
pub(crate) fn ellipsis(text: &str, n: usize) -> String {
    if text.chars().count() <= n {
        return text.to_string();
    }
    let mut s: String = text.chars().take(n.saturating_sub(1)).collect();
    s.push('\u{2026}');
    s
}

/// A row: the grey label in its column, then `add` in the rest.
pub(crate) fn row<R>(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(FIELD_H);
        ui.spacing_mut().item_spacing.x = 0.0;
        ecad_widgets::panel::label(ui, crate::text::label(label));
        ui.spacing_mut().item_spacing.x = space::S;
        add(ui)
    })
    .inner
}

/// A value read from the drawing: grey text in the value column, named by its row's label, with the stable id `id`.
pub(crate) fn read(ui: &mut egui::Ui, label: &str, value: &str, id: &str) -> Response {
    row(ui, label, |ui| {
        let r = ui.add(egui::Label::new(rich(ui, value, ui_type::BODY, text_2())).truncate());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, crate::text::label(label)));
        ecad_widgets::prim::author_id(&r, id);
        r
    })
}

/// The box a value set here sits in (`ecad_widgets::panel::field_box`), `w` wide in a row's height;
/// returns the box.
pub(crate) fn field_box(ui: &mut egui::Ui, w: f32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(w, FIELD_H), Sense::hover());
    ecad_widgets::panel::field_box(ui, rect, "").0
}

/// A text entry (`ecad_widgets::control::TextEntry`) with an optional grey `hint` at its right
/// (`auto`, `from page`); `field` is its placeholder, hint, its row's label (its accessible name) and its stable id;
/// `edit` keys it to the object it edits, so another object's field is another field; `invalid` marks it (the caller
/// shows the message under the row). Returns the edit's response.
pub(crate) fn input(ui: &mut egui::Ui, buf: &mut String, field: (&str, &str, &str, &str), edit: egui::Id, invalid: bool) -> Response {
    let (placeholder, hint, label, id) = field;
    ecad_widgets::control::TextEntry::new(buf, crate::text::label(label))
        .author_id(id)
        .id(edit)
        .placeholder(placeholder)
        .hint(hint)
        .invalid(invalid.then_some(""))
        .show(ui)
}

/// [`input`] that is also one of a list (`field`: placeholder, hint, label, id): the chevron inside the box at its right, named `choose`.
/// Returns the editor's response and the chevron's.
pub(crate) fn input_choice(
    ui: &mut egui::Ui, buf: &mut String, field: (&str, &str, &str, &str), edit: egui::Id, invalid: bool, choose: &str,
) -> (Response, Response) {
    let (placeholder, hint, label, id) = field;
    ecad_widgets::control::TextEntry::new(buf, crate::text::label(label))
        .author_id(id)
        .id(edit)
        .placeholder(placeholder)
        .hint(hint)
        .invalid(invalid.then_some(""))
        .show_choice(ui, choose)
}

/// A segmented control as wide as the row (`ecad_widgets::prim::Segmented`). `enabled` false shows it
/// read from the drawing (no clicks); `why` is its tooltip. Each segment's stable id is
/// `<name>.<its text in lower case>`. Returns the segment clicked, also the selected one.
pub(crate) fn segmented(ui: &mut egui::Ui, items: &[&str], selected: Option<usize>, enabled: bool, name: &str, why: &str) -> Option<usize> {
    // Out of range when nothing is selected, so no segment shows as chosen.
    let mut i = selected.unwrap_or(items.len());
    ecad_widgets::prim::Segmented::new(&mut i, items).fill_width().read_only(!enabled).name(name).hover_text(why).show(ui).clicked
}

/// A small button (secondary, or primary for a check's first fix); `disabled` gives the reason it
/// does nothing yet.
pub(crate) fn button(ui: &mut egui::Ui, label: &str, primary: bool, disabled: Option<&str>) -> Response {
    let kind = if primary { ecad_widgets::prim::Kind::Primary } else { ecad_widgets::prim::Kind::Secondary };
    let mut b = ecad_widgets::prim::Button::new(label).kind(kind).small();
    if let Some(why) = disabled {
        b = b.disabled(why);
    }
    ui.add(b)
}

/// A one-line status pill (`ecad_widgets::panel::status_pill`): a tick or a dot, then the words, then
/// `after` in the label grey. Its words are its accessible name; `id` is its stable id (author id).
pub(crate) fn status_pill(ui: &mut egui::Ui, ok: bool, words: &str, after: &str, id: &str) -> Response {
    // Wrapped: in a narrow panel the words after the pill go to the next line rather than
    // widening the panel's content past its edge (which would push every row after it out too).
    ui.horizontal_wrapped(|ui| {
        let tone = if ok { ecad_widgets::prim::Tone::Ok } else { ecad_widgets::prim::Tone::Error };
        let r = ecad_widgets::panel::status_pill(ui, tone, words, words);
        ecad_widgets::prim::author_id(&r, id);
        if !after.is_empty() {
            ui.label(rich(ui, after, ui_type::SMALL, text_3()));
        }
        r
    })
    .inner
}

/// A severity mark: an error's ring with a bar, a warning's triangle, or a note's ring with an i.
pub(crate) fn severity_mark(p: &egui::Painter, centre: egui::Pos2, severity: ecad_electrical::checks::Severity) {
    use ecad_electrical::checks::Severity;
    let s = ecad_widgets::SHELL;
    if severity == Severity::Info {
        let c = ecad_widgets::color(s.text_2);
        p.circle_stroke(centre, 6.5, Stroke::new(MARK_PX, c));
        p.line_segment([centre + INFO_STEM[0], centre + INFO_STEM[1]], Stroke::new(MARK_PX, c));
        p.circle_filled(centre + INFO_DOT, 0.9, c);
    } else if severity == Severity::Error {
        let c = ecad_widgets::color(s.error);
        p.circle_stroke(centre, 6.5, Stroke::new(MARK_PX, c));
        p.line_segment([centre + ERROR_BAR[0], centre + ERROR_BAR[1]], Stroke::new(MARK_PX, c));
        p.circle_filled(centre + ERROR_DOT, 0.9, c);
    } else {
        let c = ecad_widgets::color(s.warning);
        let pts = WARNING_TRIANGLE.iter().map(|v| centre + *v).collect();
        p.add(egui::Shape::closed_line(pts, Stroke::new(MARK_PX, c)));
        p.line_segment([centre + WARNING_BAR[0], centre + WARNING_BAR[1]], Stroke::new(MARK_PX, c));
        p.circle_filled(centre + WARNING_DOT, 0.9, c);
    }
}

/// The accent's text colour (a link).
pub(crate) fn accent_text() -> Color32 {
    ecad_widgets::color(ecad_widgets::SHELL.accent_text)
}

/// A level with nothing selected at it: one grey line (`No device selected`).
pub(crate) fn empty(ui: &mut egui::Ui, words: &str) {
    ui.add_space(space::S);
    let r = ui.label(rich(ui, words, ui_type::BODY, text_3()));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, words));
    ui.add_space(space::S);
}

/// The stable id (author id) of a level's band.
pub fn level_name(id: &str) -> String {
    format!("ecad.inspector.level.{id}")
}

/// A level of Properties (Page, Device, Symbol): a band as wide as the card, its `word` in small capitals, a
/// `summary` (what it is about), its pin and chevron. It folds like a section and can be pinned, but opening it
/// folds nothing else. Returns whether it is open.
pub(crate) fn level(ui: &mut egui::Ui, folds: &mut Folds, full: egui::Rangef, id: &str, word: &str, summary: &str) -> bool {
    let s = ecad_widgets::SHELL;
    let is_folded = folds.is_folded(id, false);
    let h = ecad_widgets::tokens::size::CONTROL + space::S;
    let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
    let band = Rect::from_x_y_ranges(full, row.y_range());
    let name = format!("{word} {summary}");
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, !is_folded, &name));
    ecad_widgets::prim::author_id(&resp, &level_name(id));
    let p = ui.painter();
    p.rect_filled(band, 0.0, if resp.hovered() { ecad_widgets::color(s.hover) } else { raised() });
    let g = p.layout_no_wrap(word.to_uppercase(), font(ui, ui_type::SMALL), text_3());
    let wx = row.left();
    let word_w = g.size().x;
    p.galley(pos2(wx, row.center().y - g.size().y / 2.0), g, text_3());
    let pin_rect = Rect::from_min_max(pos2(row.right() - 2.0 * PIN_W, row.top()), pos2(row.right() - PIN_W, row.bottom()));
    let room = (pin_rect.left() - wx - word_w - space::L).max(0.0);
    let sg = ecad_widgets::table::cells::fitted(ui, summary, ui_type::BODY_EMPHASIS, text(), room);
    ui.painter().galley(pos2(wx + word_w + space::M, row.center().y - sg.size().y / 2.0), sg, text());
    let chevron = Rect::from_center_size(pos2(row.right() - PIN_W / 2.0, row.center().y), egui::Vec2::splat(ecad_widgets::tokens::size::ICON));
    ecad_widgets::icons::paint(
        ui.painter(),
        chevron,
        if is_folded { ecad_widgets::Icon::ChevronRight } else { ecad_widgets::Icon::ChevronDown },
        text_3(),
    );
    let pinned = folds.is_pinned(id);
    let pin = ui.interact(pin_rect, egui::Id::unique(("ecad.inspector.level.pin", id)), Sense::click());
    let pin_label = tr!("shell.cards.pin_name", name = word.to_string());
    pin.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, pinned, &pin_label));
    ecad_widgets::prim::author_id(&pin, &format!("{}.pin", level_name(id)));
    let ink = if pinned {
        s.accent
    } else if pin.hovered() {
        s.text
    } else {
        s.text_3
    };
    crate::shell::glyphs::pin(ui.painter(), pin_rect.shrink(space::XS), ecad_widgets::color(ink), pinned);
    if pin.clicked() {
        if pinned {
            folds.pinned.remove(id);
        } else {
            folds.pinned.insert(id.to_string());
        }
    } else if resp.clicked() {
        folds.set_folded(id, false, !is_folded);
    }
    !is_folded
}
