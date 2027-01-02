//! The component set for values in panels and dialogs.
//! One component per kind of control, each drawn from
//! tokens in every state: editable, hovered, focused, read-only, disabled, empty.
//!
//! **The rule:** anything the person can change looks editable at a glance (a filled, rounded
//! box that answers the pointer), and a value read from the drawing never looks like an input
//! (plain grey text, no box).
//!
//! - [`TextEntry`]: free text, or a number with its unit (`mm²`, `m`, `A`, `V`, `°C`).
//! - [`Select`]: one of a list, a box with a chevron that opens the list.
//! - [`crate::prim::Segmented`]: one of two to six short choices, all visible.
//! - [`Toggle`]: on or off.
//! - [`slider`]: a number slid from step to step, beside the box it is typed in.
//! - [`ValueBox`]: a value whose box opens its editor when it is clicked: the box with its value, unit,
//!   colour swatch and the hint that says where it comes from. Never for a value a click does nothing to.
//! - [`read_text`]: a value read from the drawing, plain. [`crate::prim::read_value`] is the same
//!   with a go-to.
//! - [`link`]: a go-to that names its target (`→ 2/C1`).
//! - [`InPlace`]: a field typed over a row's own text (renaming a page in a list).
//! - [`TreePick`]: a tag from a tree (locations, functions), searched and picked in a drop-down.
//! - [`code_view`]: text to read and copy, in the code font (a reply, a snapshot).
//! - [`crate::panel::status_pill`], [`crate::panel::section_header`], and [`crate::prim::Button`]
//!   (primary, secondary, quiet, danger) complete the set.
//!
//! Every box is [`size::CONTROL_SMALL`] high, centred in a [`size::CONTROL`] row, so rows of
//! mixed components line up.

use egui::{CursorIcon, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, pos2, vec2};
use {
    crate::tokens::Icon, crate::tokens::line, crate::tokens::radius, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type,
    ecad_model::palette::Color, ecad_model::palette::wire::WireColors,
};

use crate::prim::{Look, accessible, author_id};
use crate::style::corner;
use {crate::color, crate::fonts, crate::icons};

/// What a value is shown with besides its text.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Decor<'a> {
    /// Where the value comes from, right-aligned in the label grey (`auto`, `from wire type`).
    pub hint: &'a str,
    /// Its unit, after the value (`mm²`).
    pub unit: &'a str,
    /// The object's key identity value (a wire's number): bold.
    pub bold: bool,
    /// A colour swatch before the value: a wire's colours, in order.
    pub swatch: Option<WireColors>,
}

/// The state a box is drawn in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct BoxState {
    hovered: bool,
    focused: bool,
    disabled: bool,
    invalid: bool,
}

/// The box: `raised`, rounded, with a `line_strong` hairline round it (`text_3` under the pointer), the focus ring when
/// focused, an `error` line when invalid; `panel` when disabled. Returns the box.
fn paint_box(ui: &Ui, rect: Rect, st: BoxState) -> Rect {
    paint_box_with(ui, rect, st, true)
}

/// [`paint_box`], its ground left out when `fill` is false (an editor's ground goes behind it).
fn paint_box_with(ui: &Ui, rect: Rect, st: BoxState, fill: bool) -> Rect {
    let r = Rect::from_center_size(rect.center(), vec2(rect.width(), size::CONTROL_SMALL.min(rect.height())));
    paint_whole(ui, r, st, fill);
    r
}

/// [`paint_box_with`], as high as `r` is.
fn paint_whole(ui: &Ui, r: Rect, st: BoxState, fill: bool) {
    let s = crate::SHELL;
    let p = ui.painter();
    let ground = if !fill {
        egui::Color32::TRANSPARENT
    } else if st.disabled {
        color(s.panel)
    } else {
        color(s.raised)
    };
    let stroke = if st.disabled {
        Stroke::new(line::HAIRLINE_PX, color(s.line))
    } else if st.hovered && !st.focused {
        Stroke::new(line::HAIRLINE_PX, color(s.text_3))
    } else {
        Stroke::new(line::HAIRLINE_PX, color(s.line_strong))
    };
    p.rect(r, corner(radius::FIELD), ground, stroke, StrokeKind::Inside);
    if st.focused {
        p.rect_stroke(r, corner(radius::FIELD), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Inside);
    }
    if st.invalid {
        let y = r.bottom() - line::FOCUS_RING_PX / 2.0;
        p.line_segment([pos2(r.left() + radius::FIELD, y), pos2(r.right() - radius::FIELD, y)], Stroke::new(line::FOCUS_RING_PX, color(s.error)));
    }
}

/// Paint `hint` at the right of `room` and the chevron when asked; returns the room left. The
/// value comes first: the hint gets only what is left after `value_w` (the width the value needs)
/// and is cut short with `…` when that is less than it needs, or left out when almost nothing is
/// left.
fn paint_trailing(ui: &Ui, room: Rect, hint: &str, chevron: bool, disabled: bool, value_w: f32) -> Rect {
    let s = crate::SHELL;
    let mut right = room.right();
    if chevron {
        let icon = Rect::from_center_size(pos2(right - size::ICON / 2.0, room.center().y), vec2(size::ICON, size::ICON));
        icons::paint(ui.painter(), icon, Icon::ChevronDown, color(if disabled { s.text_3 } else { s.text_2 }));
        right -= size::ICON + space::XS;
    }
    let hint_room = right - room.left() - value_w - space::M;
    if !hint.is_empty() && hint_room >= size::ICON {
        let g = crate::table::cells::fitted(ui, hint, ui_type::SMALL, color(s.text_3), hint_room);
        right -= g.size().x;
        ui.painter().galley(pos2(right, room.center().y - g.size().y / 2.0), g, color(s.text_3));
        right -= space::M;
    }
    Rect::from_min_max(room.min, pos2(right.max(room.left()), room.bottom()))
}

/// The width a swatch takes before the value, with its gap.
fn swatch_width(swatch: Option<WireColors>) -> f32 {
    if swatch.is_some() { size::ICON * 0.75 + space::S } else { 0.0 }
}

/// The width [`paint_text`] and [`paint_swatch`] need for `text` in full.
fn value_width(ui: &Ui, text: &str, d: &Decor<'_>) -> f32 {
    let shown = if text.trim().is_empty() { EMPTY.to_string() } else { with_unit(text, d.unit) };
    let style = if d.bold { ui_type::BODY_EMPHASIS } else { ui_type::BODY };
    let w = ui.painter().layout_no_wrap(shown, fonts::font(ui.ctx(), style), egui::Color32::PLACEHOLDER).size().x;
    w + swatch_width(d.swatch)
}

/// Paint a swatch at the left of `room`; returns the room left.
fn paint_swatch(ui: &Ui, room: Rect, swatch: Option<WireColors>) -> Rect {
    let Some(of) = swatch else { return room };
    let s = crate::SHELL;
    let w = size::ICON * 0.75;
    let r =
        Rect::from_min_size(pos2(room.left(), room.center().y - space::XS / 2.0 - line::HAIRLINE_PX), vec2(w, space::XS + 2.0 * line::HAIRLINE_PX));
    let p = ui.painter();
    p.rect_filled(r, corner(0.0), color(of.solid));
    // The second colour is the middle third, between the first, and a third colour takes the last.
    let part = r.width() / 3.0;
    for (i, c) in of.list().enumerate().skip(1) {
        p.rect_filled(Rect::from_min_size(pos2(r.left() + part * i as f32, r.top()), vec2(part, r.height())), corner(0.0), color(c));
    }
    p.rect_stroke(r, corner(0.0), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)), StrokeKind::Outside);
    Rect::from_min_max(pos2(r.right() + space::S, room.top()), room.max)
}

/// Paint `text` (or `—` in the dimmest grey when empty) and its unit, left in `room`.
fn paint_text(ui: &Ui, room: Rect, text: &str, d: &Decor<'_>, ink: Color) {
    let s = crate::SHELL;
    let (shown, ink) = if text.trim().is_empty() { (EMPTY.to_string(), s.text_3) } else { (with_unit(text, d.unit), ink) };
    let style = if d.bold { ui_type::BODY_EMPHASIS } else { ui_type::BODY };
    let g = crate::table::cells::fitted(ui, &shown, style, color(ink), room.width());
    ui.painter().galley(pos2(room.left(), room.center().y - g.size().y / 2.0), g, color(ink));
}

/// What an empty value shows.
pub const EMPTY: &str = "\u{2014}";

/// `text` followed by `unit` unless it already ends with it (`2.5` + `mm²` → `2.5 mm²`).
pub fn with_unit(text: &str, unit: &str) -> String {
    let t = text.trim();
    if unit.is_empty() || t.is_empty() || t == EMPTY || t.ends_with(unit) { t.to_string() } else { format!("{t} {unit}") }
}

/// The room inside a box for its content.
fn inner(r: Rect) -> Rect {
    r.shrink2(vec2(space::M, 0.0))
}

/// Allocate one row-high strip `width` wide (all that is left when `None`).
fn strip(ui: &mut Ui, width: Option<f32>, sense: Sense) -> (Rect, Response) {
    let w = width.unwrap_or_else(|| ui.available_width()).max(0.0);
    ui.allocate_exact_size(vec2(w, size::CONTROL), sense)
}

/// A value read from the drawing: plain `text_2`, no box, its unit after it and its hint at the
/// right. Read-only values never look like inputs.
pub fn read_text(ui: &mut Ui, text: &str, d: Decor<'_>, name: &str) -> Response {
    read_text_as(ui, text, d, name, None, None)
}

/// [`read_text`] with a stable id ([`author_id`]), `width` wide (by default the room there is).
fn read_text_as(ui: &mut Ui, text: &str, d: Decor<'_>, name: &str, author: Option<&str>, width: Option<f32>) -> Response {
    let s = crate::SHELL;
    let (rect, r) = strip(ui, width, Sense::hover());
    // Named only: a label node announces its name, and a value set on it would replace that.
    accessible(&r, || WidgetInfo::labeled(Role::Label, true, name), None);
    with_author(&r, author);
    if ui.is_rect_visible(rect) {
        let room = paint_trailing(ui, rect, d.hint, false, false, value_width(ui, text, &d));
        let room = paint_swatch(ui, room, d.swatch);
        paint_text(ui, room, text, &d, s.text_2);
    }
    r
}

/// Give `r` its stable id, when it has one.
fn with_author(r: &Response, author: Option<&str>) {
    if let Some(a) = author {
        author_id(r, a);
    }
}

/// A value whose box opens its editor (an entry, a list, a dialog) when it is clicked: the box with its value, unit,
/// swatch and hint, and a chevron when it is one of a list. It answers the pointer (hover hairline, pointing hand) and
/// reports `clicked`.
#[derive(Debug, Clone, Copy)]
pub struct ValueBox<'a> {
    text: &'a str,
    name: &'a str,
    author: Option<&'a str>,
    decor: Decor<'a>,
    chevron: bool,
    width: Option<f32>,
    look: Look,
}

impl<'a> ValueBox<'a> {
    /// A box showing `text`; `name` is its accessible name, the words a screen reader says.
    pub fn new(text: &'a str, name: &'a str) -> Self {
        Self { text, name, author: None, decor: Decor::default(), chevron: false, width: None, look: Look::Auto }
    }
    /// Its stable id for tests and the control channel ([`author_id`]).
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    pub fn decor(mut self, decor: Decor<'a>) -> Self {
        self.decor = decor;
        self
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.decor.hint = hint;
        self
    }
    /// One of a list: a chevron at the right.
    pub fn chevron(mut self, chevron: bool) -> Self {
        self.chevron = chevron;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let s = crate::SHELL;
        let disabled = !ui.is_enabled();
        let (rect, r) = strip(ui, self.width, if disabled { Sense::hover() } else { Sense::click() });
        let value = with_unit(self.text, self.decor.unit);
        let name = self.name;
        accessible(&r, || WidgetInfo { current_text_value: Some(value.clone()), ..WidgetInfo::labeled(Role::Button, !disabled, name) }, None);
        with_author(&r, self.author);
        let r = if disabled { r } else { r.on_hover_cursor(CursorIcon::PointingHand) };
        if ui.is_rect_visible(rect) {
            let st = BoxState { hovered: !disabled && self.look.hovered(&r), focused: !disabled && self.look.focused(&r), disabled, invalid: false };
            let b = paint_box(ui, rect, st);
            let room = paint_trailing(ui, inner(b), self.decor.hint, self.chevron, disabled, value_width(ui, self.text, &self.decor));
            let room = paint_swatch(ui, room, self.decor.swatch);
            paint_text(ui, room, self.text, &self.decor, if disabled { s.text_3 } else { s.text });
        }
        r
    }
}

/// A text entry, or a number with its unit. Read-only shows the value as [`read_text`] (no box);
/// disabled keeps the box on the `panel` ground; empty shows the placeholder, or `—`.
#[derive(Debug)]
pub struct TextEntry<'a> {
    text: &'a mut String,
    name: &'a str,
    author: Option<&'a str>,
    placeholder: &'a str,
    decor: Decor<'a>,
    number: bool,
    read_only: bool,
    invalid: Option<&'a str>,
    id: Option<egui::Id>,
    width: Option<f32>,
    char_limit: Option<usize>,
    code: bool,
    secret: bool,
    look: Look,
    /// One of a list as well as typed: a chevron inside the box at its right ([`TextEntry::show_choice`]).
    choice: bool,
}

/// What stands for each letter of a password.
const DOT: &str = "\u{2022}";

/// Why a number entry is invalid.
pub const NOT_A_NUMBER: &str = "Not a number";

impl<'a> TextEntry<'a> {
    /// An entry editing `text`; `name` is its accessible name, the words a screen reader says.
    pub fn new(text: &'a mut String, name: &'a str) -> Self {
        Self {
            text,
            name,
            author: None,
            placeholder: "",
            decor: Decor::default(),
            number: false,
            read_only: false,
            invalid: None,
            id: None,
            width: None,
            char_limit: None,
            code: false,
            secret: false,
            look: Look::Auto,
            choice: false,
        }
    }
    /// At most `limit` characters can be typed.
    pub fn char_limit(mut self, limit: usize) -> Self {
        self.char_limit = Some(limit);
        self
    }
    /// The text in the code font: a command line or a path typed as it is read.
    pub fn code(mut self, code: bool) -> Self {
        self.code = code;
        self
    }
    /// A password: a dot for each letter, on the screen and for a screen reader.
    pub fn secret(mut self, secret: bool) -> Self {
        self.secret = secret;
        self
    }
    /// A number with `unit` after it; text that is not a number marks it invalid.
    pub fn number(mut self, unit: &'a str) -> Self {
        self.number = true;
        self.decor.unit = unit;
        self
    }
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.decor.hint = hint;
        self
    }
    pub fn bold(mut self, bold: bool) -> Self {
        self.decor.bold = bold;
        self
    }
    pub fn swatch(mut self, swatch: Option<WireColors>) -> Self {
        self.decor.swatch = swatch;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    /// Mark it invalid with `message` (its tooltip and accessible description); an empty message
    /// marks it without words, for a caller that shows the message beside it.
    pub fn invalid(mut self, message: Option<&'a str>) -> Self {
        self.invalid = message;
        self
    }
    /// Its stable id for tests and the control channel ([`author_id`]).
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    /// The editor's id, when its edit state must survive a change of layout.
    pub fn id(mut self, id: egui::Id) -> Self {
        self.id = Some(id);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// Draw it. The response is the editor's (`changed`, `has_focus`, `lost_focus`).
    pub fn show(self, ui: &mut Ui) -> Response {
        self.draw(ui).0
    }

    /// Draw it with a chevron inside the box at its right, for a value typed or chosen from a list.
    /// Returns the editor's response and the chevron's (named `choose`; the caller opens its list).
    pub fn show_choice(mut self, ui: &mut Ui, choose: &str) -> (Response, Response) {
        self.choice = true;
        let (r, at) = self.draw(ui);
        let c = ui.interact(at, r.id.with("choice"), Sense::click());
        accessible(&c, || WidgetInfo::labeled(Role::Button, ui.is_enabled(), choose), None);
        if c.hovered() {
            let s = crate::SHELL;
            ui.painter().rect_filled(at.shrink(space::XXS), corner(radius::FIELD), color(s.hover));
            icons::paint(ui.painter(), Rect::from_center_size(at.center(), vec2(size::ICON, size::ICON)), Icon::ChevronDown, color(s.text));
        }
        (r, c)
    }

    /// Draw it; returns the editor's response and where its chevron is (when it is one of a list).
    fn draw(self, ui: &mut Ui) -> (Response, Rect) {
        let s = crate::SHELL;
        let dots = self.secret.then(|| DOT.repeat(self.text.chars().count()));
        if self.read_only {
            return (read_text_as(ui, dots.as_deref().unwrap_or(self.text), self.decor, self.name, self.author, self.width), Rect::NOTHING);
        }
        let problem = self.invalid.or_else(|| {
            let t = self.text.trim().trim_end_matches(self.decor.unit).trim();
            (self.number && !t.is_empty() && t.replace(',', ".").parse::<f64>().is_err()).then(|| crate::i18n::t(ui.ctx(), NOT_A_NUMBER))
        });
        let disabled = !ui.is_enabled();
        let (rect, _) = strip(ui, self.width, Sense::hover());
        let b = Rect::from_center_size(rect.center(), vec2(rect.width(), size::CONTROL_SMALL));
        // The box goes behind the editor, which is laid out first.
        let behind = ui.painter().add(egui::Shape::Noop);
        let unit_w = if self.decor.unit.is_empty() {
            0.0
        } else {
            ui.painter().layout_no_wrap(self.decor.unit.to_string(), fonts::font(ui.ctx(), ui_type::BODY), color(s.text_2)).size().x + space::XS
        };
        let body = if self.code {
            egui::FontId::monospace(ui_type::BODY.size)
        } else {
            fonts::font(ui.ctx(), if self.decor.bold { ui_type::BODY_EMPHASIS } else { ui_type::BODY })
        };
        // The text typed (or the placeholder), its unit and swatch keep their room before the hint.
        let shown = if self.text.is_empty() { if self.placeholder.is_empty() { EMPTY } else { self.placeholder } } else { self.text.as_str() };
        let typed_w = ui.painter().layout_no_wrap(shown.to_string(), body.clone(), egui::Color32::PLACEHOLDER).size().x;
        let keep = typed_w + unit_w + space::XS + swatch_width(self.decor.swatch);
        let room = paint_trailing(ui, inner(b), self.decor.hint, self.choice, disabled, keep);
        let chevron_at =
            if self.choice { Rect::from_min_max(pos2(inner(b).right() - size::ICON - space::XS, b.top()), b.max) } else { Rect::NOTHING };
        let room = paint_swatch(ui, room, self.decor.swatch);
        let body_font = body.clone();
        let line_h = ui.fonts_mut(|f| f.row_height(&body)) + space::XXS;
        let edit_rect = Rect::from_min_max(pos2(room.left(), b.center().y - line_h / 2.0), pos2(room.right() - unit_w, b.center().y + line_h / 2.0));
        let placeholder = if self.placeholder.is_empty() { EMPTY } else { self.placeholder };
        let mut edit = TextEdit::singleline(self.text)
            .frame(egui::Frame::NONE)
            .font(body)
            .text_color(color(if disabled { s.text_3 } else { s.text }))
            .hint_text(RichText::new(placeholder).color(color(s.text_3)))
            .password(self.secret)
            .desired_width(edit_rect.width());
        if let Some(id) = self.id {
            edit = edit.id(id);
        }
        if let Some(limit) = self.char_limit {
            edit = edit.char_limit(limit);
        }
        // In a `Ui` of its own: what comes next is placed from the box, not from the text in it.
        let within = egui::UiBuilder::new().max_rect(edit_rect).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown));
        let r = ui.new_child(within).add(edit);
        let value = if self.secret { DOT.repeat(self.text.chars().count()) } else { self.text.clone() };
        let name = self.name;
        // An empty message marks it invalid without words (they are shown beside it).
        let message = problem.filter(|m| !m.is_empty());
        accessible(&r, || WidgetInfo { current_text_value: Some(value.clone()), ..WidgetInfo::labeled(Role::TextInput, !disabled, name) }, message);
        with_author(&r, self.author);
        let r = match message {
            Some(m) => r.on_hover_text(m),
            None => r,
        };
        if ui.is_rect_visible(rect) {
            let st = BoxState {
                hovered: !disabled && self.look.hovered(&r),
                focused: !disabled && self.look.focused(&r),
                disabled,
                invalid: problem.is_some(),
            };
            let fill = if st.disabled { s.panel } else { s.raised };
            ui.painter().set(behind, egui::epaint::RectShape::filled(b, corner(radius::FIELD), color(fill)));
            paint_box_with(ui, rect, st, false);
            if unit_w > 0.0 && !self.text.trim().is_empty() {
                // The unit follows the number, as it is read: "2.5 mm²".
                let typed = ui.painter().layout_no_wrap(self.text.clone(), body_font.clone(), color(s.text)).size().x;
                let g = ui.painter().layout_no_wrap(self.decor.unit.to_string(), fonts::font(ui.ctx(), ui_type::BODY), color(s.text_2));
                let x = (edit_rect.left() + typed + space::XS).min(room.right() - g.size().x);
                ui.painter().galley(pos2(x, b.center().y - g.size().y / 2.0), g, color(s.text_2));
            }
        }
        (r, chevron_at)
    }
}

/// Several lines of text typed here (a rating table's CSV rows): the box of a
/// [`TextEntry`], taller, in the code font, scrolling past `rows` lines. The response is the
/// editor's.
#[derive(Debug)]
pub struct TextArea<'a> {
    text: &'a mut String,
    name: &'a str,
    author: Option<&'a str>,
    rows: usize,
    look: Look,
}

impl<'a> TextArea<'a> {
    /// An area editing `text`; `name` is its accessible name, the words a screen reader says.
    pub fn new(text: &'a mut String, name: &'a str) -> Self {
        Self { text, name, author: None, rows: 8, look: Look::Auto }
    }
    /// Its stable id for tests and the control channel ([`author_id`]).
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    /// How many lines show before it scrolls.
    pub fn rows(mut self, rows: usize) -> Self {
        self.rows = rows.clamp(2, 40);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let s = crate::SHELL;
        let disabled = !ui.is_enabled();
        let font = egui::FontId::monospace(ui_type::SMALL.size);
        let line_h = ui.fonts_mut(|f| f.row_height(&font));
        let h = line_h * self.rows as f32 + 2.0 * space::S;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::hover());
        let behind = ui.painter().add(egui::Shape::Noop);
        let name = self.name;
        let inner_r = rect.shrink2(vec2(space::M, space::S));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner_r));
        let r = egui::ScrollArea::vertical()
            .id_salt(("ecad.textarea", name))
            .max_height(inner_r.height())
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.add(
                    TextEdit::multiline(self.text)
                        .frame(egui::Frame::NONE)
                        .font(font)
                        .text_color(color(if disabled { s.text_3 } else { s.text }))
                        .desired_width(f32::INFINITY)
                        .desired_rows(self.rows),
                )
            })
            .inner;
        let value_len = self.text.len();
        accessible(
            &r,
            || WidgetInfo {
                current_text_value: Some(format!("{value_len} bytes")),
                ..WidgetInfo::labeled(Role::MultilineTextInput, !disabled, name)
            },
            None,
        );
        with_author(&r, self.author);
        if ui.is_rect_visible(rect) {
            let st = BoxState { hovered: !disabled && self.look.hovered(&r), focused: !disabled && self.look.focused(&r), disabled, invalid: false };
            let fill = if disabled { s.panel } else { s.raised };
            ui.painter().set(behind, egui::epaint::RectShape::filled(rect, corner(radius::FIELD), color(fill)));
            paint_whole(ui, rect, st, false);
        }
        r
    }
}

/// A field typed over a row's own text, in place (a page's name in a list): the code font, a hairline
/// outline in `accent` (`error` while the last try was refused), and the old text selected when it
/// opens, so typing replaces it. The response is the editor's: it ends on `lost_focus` (Enter, Esc or a
/// click elsewhere); the caller reads which key ended it and calls [`InPlace::close`].
#[derive(Debug)]
pub struct InPlace<'a> {
    text: &'a mut String,
    name: &'a str,
    id: egui::Id,
    selected: usize,
    refused: bool,
    take_focus: bool,
}

impl<'a> InPlace<'a> {
    /// An in-place field editing `text`, kept as `id` while it is open; `name` is its accessible name.
    pub fn new(text: &'a mut String, id: egui::Id, name: &'a str) -> Self {
        Self { text, name, id, selected: 0, refused: false, take_focus: true }
    }
    /// Whether it takes the focus when it opens (yes by default; the gallery shows one without).
    pub fn take_focus(mut self, take_focus: bool) -> Self {
        self.take_focus = take_focus;
        self
    }
    /// How many characters to select when it opens (the old text's length).
    pub fn select(mut self, chars: usize) -> Self {
        self.selected = chars;
        self
    }
    /// Outlined as refused (the refusal is shown beside it by the caller).
    pub fn refused(mut self, refused: bool) -> Self {
        self.refused = refused;
        self
    }
    /// Draw it over `rect`. The first frame it is shown it takes the focus and selects the old text.
    pub fn show(self, ui: &mut Ui, rect: Rect) -> Response {
        let s = crate::SHELL;
        let opening = TextEdit::load_state(ui.ctx(), self.id).is_none();
        let outline = if self.refused { s.error } else { s.accent };
        let edit = TextEdit::singleline(self.text)
            .id(self.id)
            .font(egui::TextStyle::Monospace.resolve(ui.style()))
            .margin(egui::Margin::symmetric(space::XXS as i8, 0))
            .frame(egui::Frame::NONE.stroke(Stroke::new(line::HAIRLINE_PX, color(outline))));
        let r = ui.put(rect, edit);
        let name = self.name;
        let value = self.text.clone();
        accessible(&r, || WidgetInfo { current_text_value: Some(value.clone()), ..WidgetInfo::labeled(Role::TextInput, true, name) }, None);
        if opening && self.take_focus {
            r.request_focus();
            if let Some(mut state) = TextEdit::load_state(ui.ctx(), self.id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.selected));
                state.cursor.set_char_range(Some(all));
                state.store(ui.ctx(), self.id);
            }
        }
        r
    }
    /// Forget the field's edit state, so it selects the text again the next time it opens.
    pub fn close(ctx: &egui::Context, id: egui::Id) {
        ctx.data_mut(|d| d.remove::<egui::text_edit::TextEditState>(id));
    }
}

/// Text to read and copy, in the code font: a command's reply, a project snapshot. It can be
/// selected but not changed. `rows`: the lines it takes at least (none: as many as the text has).
pub fn code_view(ui: &mut Ui, text: &str, name: &str, rows: Option<usize>) -> Response {
    let mut shown = text;
    let mut edit = TextEdit::multiline(&mut shown).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY);
    if let Some(rows) = rows {
        edit = edit.desired_rows(rows);
    }
    let r = ui.add(edit);
    let len = text.len();
    accessible(
        &r,
        || WidgetInfo { current_text_value: Some(format!("{len} bytes")), ..WidgetInfo::labeled(Role::MultilineTextInput, true, name) },
        None,
    );
    r
}

/// One of a list: a box showing the choice with a chevron; a click opens the list. Read-only shows
/// the choice as [`read_text`]. The response reports `changed` when the choice changes.
#[derive(Debug)]
pub struct Select<'a> {
    selected: &'a mut usize,
    options: &'a [&'a str],
    name: &'a str,
    author: Option<&'a str>,
    decor: Decor<'a>,
    placeholder: &'a str,
    off: &'a [Option<&'a str>],
    read_only: bool,
    width: Option<f32>,
    look: Look,
}

/// A list of more options than this scrolls, so that it never outgrows the window.
const LONG_LIST: usize = 16;
/// The height it scrolls in.
const LONG_LIST_HEIGHT: f32 = 360.0;

impl<'a> Select<'a> {
    /// A selector over `options`; a `selected` out of range shows the placeholder.
    pub fn new(selected: &'a mut usize, options: &'a [&'a str], name: &'a str) -> Self {
        Self {
            selected,
            options,
            name,
            author: None,
            decor: Decor::default(),
            placeholder: "",
            off: &[],
            read_only: false,
            width: None,
            look: Look::Auto,
        }
    }
    /// Its stable id for tests and the control channel ([`author_id`]); `name` stays its words.
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.decor.hint = hint;
        self
    }
    pub fn swatch(mut self, swatch: Option<WireColors>) -> Self {
        self.decor.swatch = swatch;
        self
    }
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }
    /// Why each option can't be taken now (`None`: it can): such a one is greyed and says it under the pointer.
    pub fn off(mut self, off: &'a [Option<&'a str>]) -> Self {
        self.off = off;
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let current = self.options.get(*self.selected).copied().unwrap_or(self.placeholder);
        if self.read_only {
            return read_text_as(ui, current, self.decor, self.name, self.author, self.width);
        }
        let mut r = ValueBox::new(current, self.name).decor(self.decor).chevron(true).look(self.look);
        if let Some(a) = self.author {
            r = r.author_id(a);
        }
        if let Some(w) = self.width {
            r = r.width(w);
        }
        let mut response = r.show(ui);
        let before = *self.selected;
        let (options, off) = (self.options, self.off);
        let selected = &mut *self.selected;
        egui::Popup::menu(&response).show(|ui| {
            ui.set_min_width(size::LABEL_COLUMN * 1.5);
            let mut list = |ui: &mut Ui, opened: bool| {
                for (i, o) in options.iter().enumerate() {
                    let words = RichText::new(*o).font(fonts::font(ui.ctx(), ui_type::BODY));
                    let r = match off.get(i).copied().flatten() {
                        Some(why) => ui.add_enabled(false, egui::Button::selectable(false, words)).on_disabled_hover_text(why),
                        None => ui.selectable_label(i == *selected, words),
                    };
                    if opened && i == *selected {
                        r.scroll_to_me(Some(egui::Align::Center));
                    }
                    if r.clicked() {
                        *selected = i;
                    }
                }
            };
            if options.len() <= LONG_LIST {
                list(ui, false);
            } else {
                // Opened at the option chosen; from there it scrolls as the person scrolls it.
                let seen = ui.scope_id().with("opened");
                let now = ui.ctx().cumulative_frame_nr();
                let last = ui.data_mut(|d| d.get_temp::<u64>(seen));
                ui.data_mut(|d| d.insert_temp(seen, now));
                let opened = last.is_none_or(|n| n + 1 < now);
                egui::ScrollArea::vertical().max_height(LONG_LIST_HEIGHT).show(ui, |ui| list(ui, opened));
            }
        });
        if *self.selected != before {
            response.mark_changed();
        }
        response
    }
}

/// A number dragged or typed in egui's own field, outlined as every other field is.
pub fn number_drag(ui: &mut Ui, field: egui::DragValue<'_>) -> Response {
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line_strong));
        ui.add(field)
    })
    .inner
}

/// A number slid from the first of `ends` to the last, in steps as large as the first; the arrow keys go one step. A number
/// between two steps or past the ends stays as it is until it is moved. `name` is its accessible name, the words a screen
/// reader says.
pub fn slider(ui: &mut Ui, value: &mut f64, ends: (f64, f64), name: &str, width: f32) -> Response {
    let s = crate::SHELL;
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = width;
        ui.spacing_mut().interact_size.y = size::CONTROL_SMALL;
        let v = ui.visuals_mut();
        v.selection.bg_fill = color(s.accent);
        v.widgets.inactive.bg_fill = color(s.line_strong);
        v.widgets.inactive.fg_stroke = Stroke::new(line::HAIRLINE_PX, color(s.text_3));
        let rail = egui::Slider::new(value, ends.0..=ends.1).step_by(ends.0).show_value(false).trailing_fill(true);
        let r = ui.add(rail.clamping(egui::SliderClamping::Never));
        let (enabled, now) = (ui.is_enabled(), *value);
        accessible(&r, || WidgetInfo::slider(enabled, now, name), None);
        r
    })
    .inner
}

/// Opacity of the ground of a switch that is on and cannot be changed, %.
const READ_ONLY_PERCENT: u8 = 54;

/// On or off: a pill track, `accent` when on, with a round knob. Read-only and disabled draw it
/// dimmed and take no clicks. The response reports `changed`.
#[derive(Debug)]
pub struct Toggle<'a> {
    on: &'a mut bool,
    name: &'a str,
    author: Option<&'a str>,
    read_only: bool,
    look: Look,
}

impl<'a> Toggle<'a> {
    /// A switch over `on`; `name` is its accessible name, the words a screen reader says.
    pub fn new(on: &'a mut bool, name: &'a str) -> Self {
        Self { on, name, author: None, read_only: false, look: Look::Auto }
    }
    /// Its stable id for tests and the control channel ([`author_id`]).
    pub fn author_id(mut self, id: &'a str) -> Self {
        self.author = Some(id);
        self
    }
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
    pub fn show(self, ui: &mut Ui) -> Response {
        let s = crate::SHELL;
        let enabled = ui.is_enabled() && !self.read_only;
        let track = vec2(space::XXL + space::S, space::XL);
        let (rect, at) = ui.allocate_exact_size(vec2(track.x, size::CONTROL), Sense::hover());
        let t = Rect::from_center_size(rect.center(), track);
        let mut r = ui.interact(t, at.id.with("toggle"), if enabled { Sense::click() } else { Sense::hover() });
        if enabled && r.clicked() {
            *self.on = !*self.on;
            r.mark_changed();
        }
        let on = *self.on;
        let name = self.name;
        accessible(&r, || WidgetInfo::selected(Role::CheckBox, enabled, on, name), None);
        with_author(&r, self.author);
        if ui.is_rect_visible(t) {
            let p = ui.painter();
            let hovered = enabled && self.look.hovered(&r);
            let ground = match (on, enabled) {
                (true, true) => s.accent,
                (true, false) => s.accent.at_percent(READ_ONLY_PERCENT),
                (false, true) if hovered => s.hover,
                (false, true) => s.raised,
                (false, false) => s.panel,
            };
            // Off, it is an outline with a dark knob: seen on every ground, and told from on by more than its colour.
            let edge = match (on, enabled) {
                (true, _) => Stroke::NONE,
                (false, true) => Stroke::new(line::HAIRLINE_PX, color(if hovered { s.text_2 } else { s.line_strong })),
                (false, false) => Stroke::new(line::HAIRLINE_PX, color(s.line)),
            };
            p.rect(t, corner(radius::pill(t.height())), color(ground), edge, StrokeKind::Inside);
            let k = t.height() / 2.0 - space::XXS;
            let cx = if on { t.right() - t.height() / 2.0 } else { t.left() + t.height() / 2.0 };
            let knob = if on && enabled { s.on_accent } else { s.text_3 };
            p.circle_filled(pos2(cx, t.center().y), k, color(knob));
            if enabled && self.look.focused(&r) {
                p.rect_stroke(t, corner(radius::pill(t.height())), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Outside);
            }
        }
        r
    }
}

/// A switch with its words after it: a [`Toggle`] named `words`, then `words` in the body type,
/// wrapping to the width left, so a long label (another language) is never cut. A click on the
/// words flips it too. Disabled when `enabled` is false; the response is the switch's, and
/// reports `changed`.
pub fn switch_row(ui: &mut Ui, on: &mut bool, words: &str, enabled: bool) -> Response {
    let s = crate::SHELL;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::S;
        let mut r = ui.add_enabled_ui(enabled, |ui| Toggle::new(on, words).show(ui)).inner;
        let room = ui.available_width().max(0.0);
        let ink = if enabled { s.text } else { s.text_2 };
        let g = ui.painter().layout(words.to_string(), fonts::font(ui.ctx(), ui_type::BODY), color(ink), room);
        let h = g.size().y.max(size::CONTROL);
        let (rect, w) = ui.allocate_exact_size(vec2(g.size().x, h), if enabled { Sense::click() } else { Sense::hover() });
        accessible(&w, || WidgetInfo::labeled(Role::Label, true, words), None);
        if ui.is_rect_visible(rect) {
            ui.painter().galley(pos2(rect.left(), rect.center().y - g.size().y / 2.0), g, color(ink));
        }
        if enabled && w.clicked() {
            *on = !*on;
            r.mark_changed();
        }
        r
    })
    .inner
}

/// A go-to that names its target (`→ 2/C1`): `accent_text`, underlined under the pointer; its
/// accessible role is a link labelled with the text. One wider than the room it is in goes on in the next line, and widens nothing.
pub fn link(ui: &mut Ui, text: &str) -> Response {
    let s = crate::SHELL;
    let g = ui.painter().layout(text.to_string(), fonts::font(ui.ctx(), ui_type::BODY), color(s.accent_text), ui.max_rect().width());
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x, g.size().y.max(size::CONTROL)), Sense::click());
    accessible(&r, || WidgetInfo::labeled(Role::Link, true, text), None);
    let r = r.on_hover_cursor(CursorIcon::PointingHand);
    if ui.is_rect_visible(rect) {
        let at = rect.left_center() - vec2(0.0, g.size().y / 2.0);
        let size = g.size();
        ui.painter().galley(at, g, color(s.accent_text));
        if r.hovered() {
            let y = at.y + size.y;
            ui.painter().line_segment([pos2(at.x, y), pos2(at.x + size.x, y)], Stroke::new(line::HAIRLINE_PX, color(s.accent_text)));
        }
    }
    r
}

/// A row: the grey label in the label column, then `add` in the rest, one row high.
pub fn row<R>(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(size::CONTROL);
        ui.spacing_mut().item_spacing.x = 0.0;
        crate::panel::label(ui, label);
        ui.spacing_mut().item_spacing.x = space::S;
        add(ui)
    })
    .inner
}

/// The text a [`Decor`]'d value is announced with (value and unit).
pub fn announced(text: &str, d: &Decor<'_>) -> String {
    with_unit(text, d.unit)
}

/// One row of a [`TreePick`]: how deep it sits (0 at the top), what stands above it (`+SITE+ROOM`), its own tag (`+CP1`)
/// and its description.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeItem {
    pub depth: u16,
    pub above: String,
    pub tag: String,
    pub note: String,
}

impl TreeItem {
    /// What it reads as in full, and is picked as.
    pub fn full(&self) -> String {
        format!("{}{}", self.above, self.tag)
    }

    /// Whether its full tag or its description holds `query` (in lower case).
    fn holds(&self, query: &str) -> bool {
        self.full().to_lowercase().contains(query) || self.note.to_lowercase().contains(query)
    }
}

/// The most of a tree's list seen at once, and the narrowest and widest it is drawn.
const TREE_HEIGHT: f32 = 340.0;
const TREE_WITHIN: f32 = 168.0;
const TREE_WIDTH: std::ops::RangeInclusive<f32> = 260.0..=520.0;

/// A tree of tags to pick from, drawn inside a drop-down: a search field on top, then the rows, indented by depth, each
/// tag after what stands above it, with its description in grey and the current one ticked, so a row reads on its own. The
/// search keeps the rows whose full tag or description holds it, and the rows they sit under.
///
/// # Keys
/// The search has the keyboard: typing narrows the rows, Up and Down move along them and Enter picks.
#[derive(Debug)]
pub struct TreePick<'a> {
    items: &'a [TreeItem],
    current: &'a str,
    name: &'a str,
    placeholder: &'a str,
    none: Option<&'a str>,
    add: Option<(char, &'a str)>,
    within: bool,
}

/// The list's own state while it is open.
#[derive(Clone, Debug, Default)]
struct TreeOpen {
    query: String,
    /// The row the keys are on, among those shown, once they moved.
    at: Option<usize>,
    /// The pass it was last drawn in: a gap is a list opened again.
    seen: u64,
}

/// A row of the list as shown.
#[derive(Clone, Copy, Debug)]
enum TreeRow {
    None,
    Item(usize),
    Add,
}

impl<'a> TreePick<'a> {
    /// The tree `items` in order (each row after the one it sits under), `current` (a full tag) ticked.
    pub fn new(items: &'a [TreeItem], current: &'a str, name: &'a str) -> Self {
        Self { items, current, name, placeholder: "", none: None, add: None, within: false }
    }
    pub fn placeholder(mut self, placeholder: &'a str) -> Self {
        self.placeholder = placeholder;
        self
    }
    /// A first row, `words`, that picks nothing (an empty tag).
    pub fn none(mut self, words: Option<&'a str>) -> Self {
        self.none = words;
        self
    }
    /// A tag typed whole (it starts with `sign`) that no row has is offered last, after `words`, and picked as typed.
    pub fn add(mut self, sign: char, words: &'a str) -> Self {
        self.add = Some((sign, words));
        self
    }
    /// It stands in a card or panel and stays there: as wide as its room, a few rows high, and the keyboard is its only while
    /// its search has it.
    pub fn within(mut self) -> Self {
        self.within = true;
        self
    }

    /// The rows shown for `query`, and the one the keys start on: the first the search found, else the current one.
    fn rows(&self, query: &str) -> (Vec<TreeRow>, usize) {
        let q = query.trim().to_lowercase();
        let mut rows: Vec<TreeRow> = self.none.filter(|_| q.is_empty()).map(|_| TreeRow::None).into_iter().collect();
        let mut start = None;
        for (i, (item, keep)) in self.items.iter().zip(kept_rows(self.items, query)).enumerate() {
            if !keep {
                continue;
            }
            let here = if q.is_empty() { !self.current.is_empty() && item.full() == self.current } else { item.holds(&q) };
            if here && start.is_none() {
                start = Some(rows.len());
            }
            rows.push(TreeRow::Item(i));
        }
        let whole = |sign: char| q.starts_with(sign) && q.len() > 1 && !q.ends_with(sign);
        if self.add.is_some_and(|(sign, _)| whole(sign)) && !self.items.iter().any(|i| i.tag.to_lowercase() == q || i.full().to_lowercase() == q) {
            start = start.or(Some(rows.len()));
            rows.push(TreeRow::Add);
        }
        (rows, start.unwrap_or(0))
    }

    /// What a row says in full: its accessible name.
    fn words(&self, row: TreeRow, query: &str) -> String {
        match row {
            TreeRow::None => self.none.unwrap_or_default().to_string(),
            TreeRow::Item(i) => self.items.get(i).map(TreeItem::full).unwrap_or_default(),
            TreeRow::Add => format!("{} {}", self.add.map_or("", |(_, w)| w), query.trim()),
        }
    }

    /// The list's width: its longest row's.
    fn width(&self, ui: &Ui) -> f32 {
        let chars = |i: &&TreeItem| usize::from(i.depth) * 2 + i.above.chars().count() + i.tag.chars().count() + i.note.chars().count();
        let longest = self.items.iter().max_by_key(chars).map_or(0.0, |i| {
            let g = ui.painter().layout_no_wrap(format!("{}  {}", i.full(), i.note), fonts::font(ui.ctx(), ui_type::BODY), color(crate::SHELL.text));
            g.size().x + f32::from(i.depth) * space::L + 4.0 * space::XL
        });
        longest.clamp(*TREE_WIDTH.start(), *TREE_WIDTH.end())
    }

    /// Draw it; the full tag picked this frame, if any.
    pub fn show(self, ui: &mut Ui) -> Option<String> {
        let id = ui.make_persistent_id((self.name, "tree_pick"));
        let pass = ui.ctx().cumulative_pass_nr();
        let kept: Option<TreeOpen> = ui.data(|d| d.get_temp(id)).filter(|o: &TreeOpen| o.seen + 1 >= pass);
        let opened = kept.is_none();
        let mut st = kept.unwrap_or_default();
        st.seen = pass;
        let (width, height) = if self.within { (ui.available_width(), TREE_WITHIN) } else { (self.width(ui), TREE_HEIGHT) };
        ui.set_width(width);
        let find = id.with("find");
        let keys = !self.within || ui.memory(|m| m.has_focus(find));
        let (up, down, enter) = ui.input_mut(|i| {
            let mut pressed = |key| keys && i.consume_key(egui::Modifiers::NONE, key);
            (pressed(egui::Key::ArrowUp), pressed(egui::Key::ArrowDown), pressed(egui::Key::Enter))
        });
        // Named by its words (`Find a location`); its stable id is the list's with `.find`.
        let r = crate::prim::Field::new(&mut st.query, crate::prim::FieldKind::Search, self.placeholder)
            .placeholder(self.placeholder)
            .id(find)
            .width(width)
            .show(ui);
        author_id(&r, &format!("{}.find", self.name));
        if opened && !self.within {
            r.request_focus();
        }
        if r.changed() {
            st.at = None;
        }
        let (rows, start) = self.rows(&st.query);
        let mut at = st.at.unwrap_or(start).min(rows.len().saturating_sub(1));
        if (up || down) && !rows.is_empty() {
            at = if down { (at + 1) % rows.len() } else { (at + rows.len() - 1) % rows.len() };
            st.at = Some(at);
        }
        let mut chosen = if enter { rows.get(at).copied() } else { None };
        ui.add_space(space::XS);
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_h = size::CONTROL_SMALL + space::XS;
        let mut area = egui::ScrollArea::vertical().id_salt(id.with("rows")).max_height(height);
        if opened || up || down || r.changed() {
            area = area.vertical_scroll_offset((at as f32 * row_h - height / 2.0).max(0.0));
        }
        area.show_rows(ui, row_h, rows.len(), |ui, shown| {
            for n in shown {
                let Some(row) = rows.get(n).copied() else { continue };
                if self.row(ui, row, &st.query, row_h, keys && n == at) {
                    chosen = Some(row);
                }
            }
        });
        ui.data_mut(|d| match chosen {
            Some(_) => d.remove::<TreeOpen>(id),
            None => {
                d.insert_temp(id, st.clone());
            }
        });
        chosen.map(|row| match row {
            TreeRow::None => String::new(),
            TreeRow::Item(i) => self.items.get(i).map(TreeItem::full).unwrap_or_default(),
            TreeRow::Add => st.query.trim().to_string(),
        })
    }

    /// One row: what stands above in grey, its tag, its description, and a tick on the current one. Whether it was clicked.
    fn row(&self, ui: &mut Ui, row: TreeRow, query: &str, h: f32, at: bool) -> bool {
        let s = crate::SHELL;
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        let words = self.words(row, query);
        let item = if let TreeRow::Item(i) = row { self.items.get(i) } else { None };
        let ticked = match row {
            TreeRow::None => self.current.is_empty(),
            TreeRow::Item(_) => words == self.current,
            TreeRow::Add => false,
        };
        accessible(&r, || WidgetInfo::selected(egui::accesskit::Role::ListBoxOption, true, ticked, &words), None);
        let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        // In a card the one chosen stays lit; else the row Enter would take is.
        if at || self.within && ticked {
            crate::prim::picked(&p, rect, radius::FIELD);
        } else if r.hovered() {
            p.rect_filled(rect, corner(radius::FIELD), color(s.hover));
        }
        let end = rect.right() - space::XL;
        let mut x = rect.left() + space::S + item.map_or(0.0, |i| f32::from(i.depth) * space::L);
        let mut part = |text: &str, style, ink| {
            let g = crate::table::cells::fitted(ui, text, style, color(ink), (end - x).max(0.0));
            let w = g.size().x;
            p.galley(pos2(x, rect.center().y - g.size().y / 2.0), g, color(ink));
            x += w;
        };
        match item {
            Some(i) => {
                part(&i.above, ui_type::BODY, s.text_2);
                part(&i.tag, ui_type::BODY_EMPHASIS, s.text);
                part("   ", ui_type::SMALL, s.text_2);
                part(&i.note, ui_type::SMALL, s.text_2);
            }
            None => part(&words, ui_type::BODY, s.text),
        }
        if ticked {
            let c = pos2(rect.right() - space::M, rect.center().y);
            let ink = Stroke::new(line::FOCUS_RING_PX, color(s.accent_text));
            p.line_segment([pos2(c.x - 4.0, c.y), pos2(c.x - 1.0, c.y + 3.0)], ink);
            p.line_segment([pos2(c.x - 1.0, c.y + 3.0), pos2(c.x + 4.0, c.y - 4.0)], ink);
        }
        r.clicked()
    }
}

/// Which rows a search keeps: those whose full tag or description holds `query` (any case), and every
/// row above one of them in the tree.
pub fn kept_rows(items: &[TreeItem], query: &str) -> Vec<bool> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return vec![true; items.len()];
    }
    let mut kept: Vec<bool> = items.iter().map(|i| i.holds(&q)).collect();
    for at in (0..items.len()).rev() {
        if !kept[at] {
            continue;
        }
        // The rows it sits under: the nearest earlier row of each smaller depth.
        let mut depth = items[at].depth;
        for up in (0..at).rev() {
            if depth == 0 {
                break;
            }
            if items[up].depth < depth {
                kept[up] = true;
                depth = items[up].depth;
            }
        }
    }
    kept
}
