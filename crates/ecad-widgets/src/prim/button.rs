//! Button and icon button.

use egui::{Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, vec2};
use {crate::tokens::Icon, crate::tokens::line, crate::tokens::radius, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type};

use crate::prim::{Look, accessible, galley};
use crate::style::corner;
use {crate::color, crate::icons};

/// A button's kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// The one main action: accent ground, white text.
    Primary,
    /// Any other action: raised ground.
    #[default]
    Secondary,
    /// Delete or discard: error text.
    Danger,
    /// A light action: no ground until hovered.
    Quiet,
}

/// A text button. A disabled button keeps its reason, shown on hover and given to screen readers.
///
/// # Example
/// ```
/// # egui::__run_test_ui(|ui| {
/// use ecad_widgets::prim::{Button, Kind};
/// if ui.add(Button::new("Save").kind(Kind::Primary)).clicked() { /* save */ }
/// ui.add(Button::new("Release").disabled("Nothing changed since revision B"));
/// # });
/// ```
#[derive(Clone, Debug)]
pub struct Button<'a> {
    label: &'a str,
    kind: Kind,
    disabled: Option<&'a str>,
    small: bool,
    icon: Option<Icon>,
    selected: Option<bool>,
    width: Option<f32>,
    look: Look,
}

impl<'a> Button<'a> {
    pub fn new(label: &'a str) -> Self {
        Self { label, kind: Kind::Secondary, disabled: None, small: false, icon: None, selected: None, width: None, look: Look::Auto }
    }
    pub fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }
    /// Disable it, saying why.
    pub fn disabled(mut self, reason: &'a str) -> Self {
        self.disabled = Some(reason);
        self
    }
    /// The small control height (24 px) instead of 28 px.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    /// An icon before its words.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    /// One of a few that say which is chosen: lit softly when it is.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }
    /// This wide, whatever its words take.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
}

impl Widget for Button<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let s = crate::SHELL;
        let enabled = self.disabled.is_none() && ui.is_enabled();
        let lit = enabled && self.selected == Some(true);
        let text = if !enabled {
            s.text_3
        } else if lit {
            s.accent_text
        } else {
            match self.kind {
                Kind::Primary => s.on_accent,
                Kind::Secondary => s.text,
                Kind::Danger => s.error,
                Kind::Quiet => s.text_2,
            }
        };
        let g = galley(ui, self.label, ui_type::BODY_EMPHASIS);
        let h = if self.small { size::CONTROL_SMALL } else { size::CONTROL };
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let icon_w = if self.icon.is_some() { size::ICON + space::XS } else { 0.0 };
        let words = icon_w + g.size().x;
        let (rect, mut response) = ui.allocate_exact_size(vec2(self.width.unwrap_or(words + 2.0 * space::L), h), sense);
        let (label, selected) = (self.label, self.selected);
        let info = || match selected {
            Some(on) => WidgetInfo::selected(Role::Button, enabled, on, label),
            None => WidgetInfo::labeled(Role::Button, enabled, label),
        };
        accessible(&response, info, self.disabled);
        if let Some(reason) = self.disabled {
            response = response.on_hover_text(reason);
        }
        if ui.is_rect_visible(rect) {
            let (hovered, pressed, focused) =
                (enabled && self.look.hovered(&response), enabled && self.look.pressed(&response), self.look.focused(&response));
            let hair = |c| Stroke::new(line::HAIRLINE_PX, color(c));
            let (fill, stroke) = match (self.kind, enabled) {
                _ if lit => (s.accent_soft, hair(if hovered || pressed { s.accent_text } else { s.accent })),
                (Kind::Primary, true) if pressed => (s.accent, Stroke::new(line::FOCUS_RING_PX, color(s.accent_text))),
                (Kind::Primary, true) if hovered => (s.accent, hair(s.accent_text)),
                (Kind::Primary, true) => (s.accent, Stroke::NONE),
                (Kind::Quiet, _) if pressed => (s.active, Stroke::NONE),
                (Kind::Quiet, _) if hovered => (s.hover, Stroke::NONE),
                (Kind::Quiet, _) => (s.raised.at_percent(0), Stroke::NONE),
                (Kind::Danger, true) if hovered || pressed => (if pressed { s.active } else { s.hover }, hair(s.error)),
                (_, true) if pressed => (s.active, hair(s.line_strong)),
                (_, true) if hovered => (s.hover, hair(s.line_strong)),
                _ => (s.raised, hair(s.line)),
            };
            let p = ui.painter();
            p.rect(rect, corner(radius::BUTTON), color(fill), stroke, StrokeKind::Inside);
            if focused {
                p.rect_stroke(rect, corner(radius::BUTTON), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Outside);
            }
            let left = rect.center().x - words / 2.0;
            if let Some(icon) = self.icon {
                let at = egui::pos2(left + size::ICON / 2.0, rect.center().y);
                icons::paint(p, egui::Rect::from_center_size(at, vec2(size::ICON, size::ICON)), icon, color(text));
            }
            p.galley(egui::pos2(left + icon_w, rect.center().y - g.size().y / 2.0), g, color(text));
        }
        response
    }
}

/// A secondary, primary, danger or quiet button.
pub fn button(ui: &mut Ui, label: &str, kind: Kind) -> Response {
    ui.add(Button::new(label).kind(kind))
}

/// A square button showing an icon; its label is its accessible name and its tooltip.
#[derive(Clone, Debug)]
pub struct IconButton<'a> {
    icon: Icon,
    label: &'a str,
    selected: bool,
    soft: bool,
    tool: bool,
    framed: bool,
    disabled: Option<&'a str>,
    look: Look,
}

impl<'a> IconButton<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self { icon, label, selected: false, soft: false, tool: false, framed: false, disabled: None, look: Look::Auto }
    }
    /// Drawn selected (the active tool or mode): accent ground, white icon.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }
    /// Selected, it is lit softly: one of a few beside each other of which several are on at a time.
    pub fn soft(mut self) -> Self {
        self.soft = true;
        self
    }
    /// With a ground and an edge at rest, as a text button has: for one that stands alone or beside a field.
    pub fn framed(mut self) -> Self {
        self.framed = true;
        self
    }
    /// The tool strip's size: a 36 px square with a 20 px icon (else 28 px with 16 px).
    pub fn tool(mut self) -> Self {
        self.tool = true;
        self
    }
    pub fn disabled(mut self, reason: &'a str) -> Self {
        self.disabled = Some(reason);
        self
    }
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }
}

impl Widget for IconButton<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let s = crate::SHELL;
        let enabled = self.disabled.is_none() && ui.is_enabled();
        let (side, icon_side, r) =
            if self.tool { (size::TOOL_BUTTON, size::TOOL_ICON, radius::TOOL) } else { (size::ICON_BUTTON, size::ICON, radius::BUTTON) };
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let (rect, response) = ui.allocate_exact_size(vec2(side, side), sense);
        let (label, selected) = (self.label, self.selected);
        accessible(&response, || WidgetInfo::selected(Role::Button, enabled, selected, label), self.disabled);
        let response = response.on_hover_text(self.disabled.map_or_else(|| label.to_string(), |why| format!("{label}: {why}")));
        if ui.is_rect_visible(rect) {
            let (hovered, pressed, focused) =
                (enabled && self.look.hovered(&response), enabled && self.look.pressed(&response), self.look.focused(&response));
            let (fill, ink) = if !enabled {
                (None, s.text_3)
            } else if self.selected && self.soft {
                (Some(s.accent_soft), s.accent_text)
            } else if self.selected {
                (Some(s.accent), s.on_accent)
            } else if pressed {
                (Some(s.active), s.text)
            } else if hovered {
                (Some(s.hover), s.text)
            } else {
                (self.framed.then_some(s.raised), s.text_2)
            };
            let p = ui.painter();
            if let Some(fill) = fill {
                p.rect_filled(rect, corner(r), color(fill));
            }
            if self.framed {
                let edge = if self.selected && enabled {
                    s.accent
                } else if hovered || pressed {
                    s.line_strong
                } else {
                    s.line
                };
                p.rect_stroke(rect, corner(r), Stroke::new(line::HAIRLINE_PX, color(edge)), StrokeKind::Inside);
            }
            if focused {
                p.rect_stroke(rect, corner(r), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Outside);
            }
            let icon_rect = egui::Rect::from_center_size(rect.center(), vec2(icon_side, icon_side));
            icons::paint(p, icon_rect, self.icon, color(ink));
        }
        response
    }
}

/// An icon button at the ordinary size (28 px).
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    ui.add(IconButton::new(icon, label))
}
