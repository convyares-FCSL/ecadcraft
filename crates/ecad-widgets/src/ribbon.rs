//! The ribbon's pieces: a tool button (its icon, its label and its key cap) and a tab. The shell lays
//! them out at exact rects (the ribbon is placed by arithmetic) and runs what a click asks for; these
//! draw one piece in its state and report the click.
//!
//! - [`RibbonButton`]: in two rows the icon over its label, in one row the label beside it; the key's
//!   mini cap at the icon's corner; lit (`on`) while its tool runs or its mode is on; greyed in place
//!   when it cannot run. Its accessible name is its label with its key, `Wire (W)`.
//! - [`RibbonTab`]: a tab's label, the open one filled with the accent.

use egui::{Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use crate::prim::{KeycapSize, Look, accessible, paint_keycap};
use crate::style::corner;
use crate::tokens::ui_type::TypeStyle;
use crate::tokens::{Icon, line, radius, size, space, ui_type};
use crate::{color, icons};

/// A button's least width and its padding either side of its label.
const BUTTON_MIN_W: f32 = 56.0;
const BUTTON_PAD: f32 = 10.0;
/// A tab's padding either side of its label.
const TAB_PAD: f32 = 10.0;
/// The label under or beside a tool's icon.
const LABEL: TypeStyle = ui_type::SMALL;
/// A tab's label.
const TAB_LABEL: TypeStyle = ui_type::BODY_EMPHASIS;
/// The mini key cap's height, to centre it in one row.
const MINI_CAP: f32 = 13.0;

/// A ribbon tool button.
#[derive(Debug, Clone, Copy)]
pub struct RibbonButton<'a> {
    icon: Icon,
    label: &'a str,
    key: Option<&'a str>,
    enabled: bool,
    on: bool,
    one_row: bool,
    look: Look,
}

impl<'a> RibbonButton<'a> {
    pub fn new(icon: Icon, label: &'a str) -> Self {
        Self { icon, label, key: None, enabled: true, on: false, one_row: false, look: Look::Auto }
    }

    /// Its key, drawn as a mini cap at the icon.
    pub fn key(mut self, key: Option<&'a str>) -> Self {
        self.key = key;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Lit: its tool runs, or its mode is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// The label beside the icon (the ribbon in one row).
    pub fn one_row(mut self, one_row: bool) -> Self {
        self.one_row = one_row;
        self
    }

    /// A forced look (the gallery's hovered and focused buttons).
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// Its accessible name: the label, with the key when it has one.
    pub fn name(&self) -> String {
        match self.key {
            Some(k) => format!("{} ({k})", self.label),
            None => self.label.to_string(),
        }
    }

    /// The width it takes.
    pub fn width(&self, ui: &Ui) -> f32 {
        let label = crate::prim::galley(ui, self.label, LABEL).size().x;
        if self.one_row {
            // In one row the key's cap follows the label, so it never covers it.
            let cap = self.key.map_or(0.0, |k| crate::prim::keycap_width(ui, k, KeycapSize::Mini) + space::XS);
            label + cap + size::TOOL_ICON + 3.0 * BUTTON_PAD
        } else {
            // The icon and its cap side by side at the least, so a key of two caps stays on its own button.
            let cap = self.key.map_or(0.0, |k| size::TOOL_ICON + space::S + crate::prim::keycap_width(ui, k, KeycapSize::Mini) + 2.0 * space::XS);
            (label + 2.0 * BUTTON_PAD).max(BUTTON_MIN_W).max(cap)
        }
    }

    /// Draw it at `rect` with `id`.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, id: egui::Id) -> Response {
        let s = crate::SHELL;
        let sense = if self.enabled { Sense::click() } else { Sense::hover() };
        let resp = ui.interact(rect, id, sense);
        let name = self.name();
        accessible(&resp, || WidgetInfo::selected(Role::Button, self.enabled, self.on, &name), None);
        let hovered = self.enabled && (resp.hovered() || self.look == Look::Hover);
        let focused = resp.has_focus() || self.look == Look::Focus;
        let fill = if self.on {
            Some(s.accent_soft)
        } else if hovered {
            Some(s.hover)
        } else {
            None
        };
        let p = ui.painter();
        if let Some(f) = fill {
            p.rect_filled(rect, corner(radius::BUTTON), color(f));
        }
        if focused {
            p.rect_stroke(rect, corner(radius::BUTTON), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Inside);
        }
        let (icon_ink, text_ink) = match (self.enabled, self.on) {
            (false, _) => (s.text_3, s.text_3),
            (true, true) => (s.accent_text, s.text),
            (true, false) if hovered => (s.text, s.text),
            _ => (s.text_2, s.text),
        };
        let icon_at = if self.one_row {
            pos2(rect.left() + BUTTON_PAD + size::TOOL_ICON / 2.0, rect.center().y)
        } else {
            // Over the middle of the label, or further left when the cap beside it would run over the button's edge.
            let cap = self.key.map_or(0.0, |k| crate::prim::keycap_width(ui, k, KeycapSize::Mini) + space::S + space::XS);
            let x = rect.center().x.min(rect.right() - cap - size::TOOL_ICON / 2.0);
            pos2(x, rect.top() + 6.0 + size::TOOL_ICON / 2.0)
        };
        let icon = Rect::from_center_size(icon_at, vec2(size::TOOL_ICON, size::TOOL_ICON));
        icons::paint(p, icon, self.icon, color(icon_ink));
        let g = crate::prim::galley(ui, self.label, LABEL);
        let at = if self.one_row {
            pos2(icon.right() + BUTTON_PAD, rect.center().y - g.size().y / 2.0)
        } else {
            pos2(rect.center().x - g.size().x / 2.0, rect.bottom() - 6.0 - g.size().y)
        };
        let label_right = at.x + g.size().x;
        ui.painter().galley(at, g, color(text_ink));
        if let Some(k) = self.key {
            let cap = if self.one_row {
                pos2(label_right + space::XS, rect.center().y - MINI_CAP / 2.0)
            } else {
                pos2(icon.right() + space::S, icon.top() - space::XS)
            };
            paint_keycap(ui, cap, k, KeycapSize::Mini);
        }
        resp
    }
}

/// A ribbon tab.
#[derive(Debug, Clone, Copy)]
pub struct RibbonTab<'a> {
    label: &'a str,
    on: bool,
    look: Look,
}

impl<'a> RibbonTab<'a> {
    pub fn new(label: &'a str, on: bool) -> Self {
        Self { label, on, look: Look::Auto }
    }

    /// A forced look (the gallery's hovered tab).
    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    /// The width it takes.
    pub fn width(&self, ui: &Ui) -> f32 {
        crate::prim::galley(ui, self.label, TAB_LABEL).size().x + 2.0 * TAB_PAD
    }

    /// Draw it at `rect` with `id`.
    pub fn show_at(self, ui: &mut Ui, rect: Rect, id: egui::Id) -> Response {
        let s = crate::SHELL;
        let resp = ui.interact(rect, id, Sense::click());
        accessible(&resp, || WidgetInfo::selected(Role::Tab, true, self.on, self.label), None);
        let hovered = resp.hovered() || self.look == Look::Hover;
        let fill = if self.on {
            Some(s.accent)
        } else if hovered {
            Some(s.hover)
        } else {
            None
        };
        if let Some(f) = fill {
            ui.painter().rect_filled(rect, corner(radius::BUTTON), color(f));
        }
        if resp.has_focus() || self.look == Look::Focus {
            ui.painter().rect_stroke(rect, corner(radius::BUTTON), Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Outside);
        }
        let g = crate::prim::galley(ui, self.label, TAB_LABEL);
        let ink = if self.on { s.on_accent } else { s.text };
        ui.painter().galley(rect.center() - g.size() / 2.0, g, color(ink));
        resp
    }
}
