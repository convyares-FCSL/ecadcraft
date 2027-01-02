//! Pill, chip, badge and key cap: small labels.

use egui::{Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, vec2};
use {crate::tokens::Icon, crate::tokens::line, crate::tokens::radius, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type};

use crate::prim::{Look, Tone, accessible, galley};
use crate::style::corner;
use {crate::color, crate::icons};

/// The height of a pill, badge or key cap: the caption line and a 2 px step above and below.
fn small_height() -> f32 {
    ui_type::CAPTION.line + 2.0 * space::XXS
}

/// A fully rounded status label: "Saved", "3 errors", "Agent connected".
pub fn pill(ui: &mut Ui, text: &str, tone: Tone) -> Response {
    let g = galley(ui, text, ui_type::CAPTION);
    let h = small_height();
    let (rect, response) = ui.allocate_exact_size(vec2(g.size().x + 2.0 * space::M, h), Sense::hover());
    accessible(&response, || WidgetInfo::labeled(Role::Label, true, text), Some(tone.name()));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect_filled(rect, corner(radius::pill(h)), color(tone.ground()));
        p.galley(rect.center() - g.size() / 2.0, g, color(tone.text()));
    }
    response
}

/// A small outlined label: a count or a short code, in a tone. The origin badge is one.
pub fn badge(ui: &mut Ui, text: impl ToString, tone: Tone) -> Response {
    badge_within(ui, &text.to_string(), tone, f32::INFINITY)
}

/// [`badge`] no wider than `width`: longer words end in an ellipsis and are whole under the pointer.
pub(crate) fn badge_within(ui: &mut Ui, text: &str, tone: Tone, width: f32) -> Response {
    let whole = galley(ui, text, ui_type::CAPTION);
    let room = width - 2.0 * space::S;
    let cut = whole.size().x > room;
    let g = if cut { crate::table::cells::fitted(ui, text, ui_type::CAPTION, color(tone.text()), room) } else { whole };
    let h = small_height();
    let w = (g.size().x + 2.0 * space::S).max(h);
    let (rect, response) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    accessible(&response, || WidgetInfo::labeled(Role::Label, true, text), Some(tone.name()));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect(
            rect,
            corner(radius::BADGE),
            color(tone.ground()),
            Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line_strong)),
            StrokeKind::Inside,
        );
        p.galley(rect.center() - g.size() / 2.0, g, color(tone.text()));
    }
    if cut { response.on_hover_text(text) } else { response }
}

/// A key or chord in key caps: `"Ctrl+K"` draws two caps, in the words of the language shown. Its accessible label is the same
/// words.
pub fn keycap(ui: &mut Ui, keys: &str) -> Response {
    let w = keycap_width(ui, keys, KeycapSize::Regular);
    let (rect, response) = ui.allocate_exact_size(vec2(w, small_height()), Sense::hover());
    let said = keycap_parts(keys).into_iter().map(|k| key_word(ui, k)).collect::<Vec<_>>().join("+");
    accessible(&response, || WidgetInfo::labeled(Role::Label, true, &said), None);
    if ui.is_rect_visible(rect) {
        paint_keycap(ui, rect.min, keys, KeycapSize::Regular);
    }
    response
}

/// A key cap's size: in a row of text ([`keycap`]), or the mini cap at a ribbon button's icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeycapSize {
    Regular,
    Mini,
}

impl KeycapSize {
    /// The cap's height.
    pub fn height(self) -> f32 {
        match self {
            KeycapSize::Regular => small_height(),
            KeycapSize::Mini => MINI_KEYCAP,
        }
    }

    fn style(self) -> crate::tokens::ui_type::TypeStyle {
        match self {
            KeycapSize::Regular => ui_type::CAPTION,
            KeycapSize::Mini => MINI_KEYCAP_TYPE,
        }
    }

    fn pad(self) -> f32 {
        match self {
            KeycapSize::Regular => space::S,
            KeycapSize::Mini => space::XXS,
        }
    }

    /// The room between two caps of a chord.
    fn gap(self) -> f32 {
        match self {
            KeycapSize::Regular => space::XS,
            KeycapSize::Mini => space::XXS,
        }
    }
}

/// The mini key cap's height and letters.
const MINI_KEYCAP: f32 = 13.0;
const MINI_KEYCAP_TYPE: crate::tokens::ui_type::TypeStyle = crate::tokens::ui_type::TypeStyle { size: 9.0, line: 11.0, weight: 600 };

/// The keys of a shortcut, `Ctrl+K` as two caps.
fn keycap_parts(keys: &str) -> Vec<&str> {
    let mut parts: Vec<&str> = keys.split('+').filter(|k| !k.is_empty()).collect();
    if keys.ends_with("++") || keys == "+" {
        parts.push("+");
    }
    parts
}

/// The keys whose names a keyboard writes in its own language. Only these are looked up: `Home` is also a tab's name.
const NAMED_KEYS: [&str; 4] = ["Ctrl", "Del", "Enter", "Space"];

/// What the cap of `key` says in the language shown: `Strg` for `Ctrl` in German.
fn key_word<'a>(ui: &Ui, key: &'a str) -> &'a str {
    if NAMED_KEYS.contains(&key) { crate::i18n::t(ui.ctx(), key) } else { key }
}

/// The width of `keys`' caps.
pub fn keycap_width(ui: &Ui, keys: &str, size: KeycapSize) -> f32 {
    let h = size.height();
    let widths: Vec<f32> =
        keycap_parts(keys).iter().map(|k| (galley(ui, key_word(ui, k), size.style()).size().x + 2.0 * size.pad()).max(h)).collect();
    widths.iter().sum::<f32>() + size.gap() * (widths.len().saturating_sub(1)) as f32
}

/// Paint `keys`' caps from `at` (their top left); returns their rect. For a cap drawn on another
/// control (a ribbon button's key), which names its key itself.
pub fn paint_keycap(ui: &Ui, at: egui::Pos2, keys: &str, size: KeycapSize) -> Rect {
    let s = crate::SHELL;
    let h = size.height();
    let p = ui.painter();
    let mut x = at.x;
    for k in keycap_parts(keys).into_iter().map(|k| key_word(ui, k)) {
        let g = galley(ui, k, size.style());
        let w = (g.size().x + 2.0 * size.pad()).max(h);
        let cap = Rect::from_min_size(egui::pos2(x, at.y), vec2(w, h));
        // Outlined on the window's ground, the letter quiet: a hint beside the label, not a control.
        p.rect(cap, corner(radius::KEYCAP), color(s.bg), Stroke::new(line::HAIRLINE_PX, color(s.line_strong)), StrokeKind::Inside);
        // Centred on the ink, not the line box (which holds room for descenders). A word stands by its capitals, so
        // "Space" with its p is on one line with "Ctrl".
        let ink = g.mesh_bounds.center();
        let middle = if k.chars().nth(1).is_some() { galley(ui, "H", size.style()).mesh_bounds.center().y } else { ink.y };
        p.galley(cap.center() - vec2(ink.x, middle), g, color(s.text_3));
        x += w + size.gap();
    }
    Rect::from_min_max(at, egui::pos2(x - size.gap(), at.y + h))
}

/// What a chip reports.
#[derive(Debug)]
pub struct ChipResponse {
    /// The chip itself (clicked: toggle or open it).
    pub response: Response,
    /// Its close button was clicked.
    pub closed: bool,
}

/// A chip: a filter, a tag or a picked value, optionally removable.
#[derive(Clone, Debug)]
pub struct Chip<'a> {
    text: &'a str,
    selected: bool,
    closable: bool,
    off: Option<&'a str>,
    look: Look,
}

impl<'a> Chip<'a> {
    pub fn new(text: &'a str) -> Self {
        Self { text, selected: false, closable: false, off: None, look: Look::Auto }
    }
    /// Greyed: it can't be taken now, and a hover says why.
    pub fn off(mut self, why: Option<&'a str>) -> Self {
        self.off = why;
        self
    }
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// Show a close button (accessible label "Remove `<text>`").
    pub fn closable(mut self) -> Self {
        self.closable = true;
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// The width it takes in a row.
    pub fn width(&self, ui: &Ui) -> f32 {
        self.around(galley(ui, self.text, ui_type::SMALL).size().x)
    }

    /// Its width around text `text` wide.
    fn around(&self, text: f32) -> f32 {
        // The close button: an icon-sized square after the text.
        text + 2.0 * space::M + if self.closable { size::ICON } else { 0.0 }
    }

    pub fn show(self, ui: &mut Ui) -> ChipResponse {
        let s = crate::SHELL;
        let on = self.off.is_none();
        let ink = match (on, self.selected) {
            (false, _) => s.text_3,
            (true, true) => s.text,
            (true, false) => s.text_2,
        };
        let g = galley(ui, self.text, ui_type::SMALL);
        let h = size::CONTROL_SMALL;
        let (rect, response) = ui.allocate_exact_size(vec2(self.around(g.size().x), h), if on { Sense::click() } else { Sense::hover() });
        let (text, selected) = (self.text, self.selected);
        accessible(&response, || WidgetInfo::selected(Role::Button, on, selected, text), self.off);
        if ui.is_rect_visible(rect) {
            let hovered = on && self.look.hovered(&response);
            let (fill, stroke) = if self.selected {
                (s.accent_soft, Stroke::new(line::HAIRLINE_PX, color(s.accent_text)))
            } else if hovered {
                (s.hover, Stroke::NONE)
            } else {
                (s.raised, Stroke::NONE)
            };
            let p = ui.painter();
            p.rect(rect, corner(radius::CHIP), color(fill), stroke, StrokeKind::Inside);
            p.galley(egui::pos2(rect.left() + space::M, rect.center().y - g.size().y / 2.0), g, color(ink));
        }
        let mut closed = false;
        if self.closable {
            let side = size::ICON - space::XS;
            let close = Rect::from_center_size(egui::pos2(rect.right() - space::S - side / 2.0, rect.center().y), vec2(side, side));
            let close_response = ui.interact(close, response.id.with("close"), Sense::click());
            let name = crate::i18n::format(ui.ctx(), "Remove {text}", &[("text", text.to_string())]);
            accessible(&close_response, || WidgetInfo::labeled(Role::Button, true, &name), None);
            closed = close_response.clicked();
            if ui.is_rect_visible(close) {
                let ink = if close_response.hovered() { s.text } else { s.text_3 };
                icons::paint(ui.painter(), close, Icon::Close, color(ink));
            }
        }
        ChipResponse { response, closed }
    }
}

/// A plain chip.
pub fn chip(ui: &mut Ui, text: &str) -> Response {
    Chip::new(text).show(ui).response
}

impl Widget for Chip<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}
