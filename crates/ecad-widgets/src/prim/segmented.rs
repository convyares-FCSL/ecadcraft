//! Segmented control: one of a few choices, side by side (the workspace switch is one).
//!
//! A soft rounded track on the window ground with a
//! hairline edge, and the selected choice as a raised chip inside it. Every other choice is plain
//! secondary text that takes the hover ground under the pointer; the keyboard focus is the focus
//! ring around the focused choice.
//!
//! States:
//! - **Normal:** clicks and the keyboard (Tab to a choice, Space or Enter) select.
//! - **Read-only** ([`Segmented::read_only`]): the value is read from the drawing. The chip still
//!   shows it, in secondary text; nothing reacts to the pointer.
//! - **Disabled** (inside a disabled `Ui`, `add_enabled_ui(false, …)`): drawn as read-only and
//!   faded by egui's disabled opacity.

use egui::{Rect, Response, Role, Sense, Stroke, StrokeKind, Ui, Widget, WidgetInfo, pos2, vec2};
use {crate::tokens::Icon, crate::tokens::line, crate::tokens::radius, crate::tokens::size, crate::tokens::space, crate::tokens::ui_type};

use crate::color;
use crate::prim::{Look, accessible, author_id, galley};
use crate::style::corner;

/// A segmented control over `items`, the selected index in `selected`. Each segment is a radio
/// button labelled with its text; the response reports `changed` when the selection changes.
#[derive(Debug)]
pub struct Segmented<'a> {
    selected: &'a mut usize,
    items: &'a [&'a str],
    /// A forced look for one segment (the showcase's hovered segment).
    look: Option<(usize, Look)>,
    read_only: bool,
    fill: bool,
    name: Option<&'a str>,
    hover: Option<&'a str>,
    hovers: &'a [&'a str],
    icons: &'a [Option<Icon>],
}

/// What a segmented control did: its response (`changed` when the selection changed) and the
/// segment clicked this frame, if any, also when it was already the selected one, and the one held down.
#[derive(Debug)]
pub struct SegmentedResponse {
    pub response: Response,
    pub clicked: Option<usize>,
    /// The segment that the button of the mouse is held down on.
    pub pressed: Option<usize>,
}

impl<'a> Segmented<'a> {
    pub fn new(selected: &'a mut usize, items: &'a [&'a str]) -> Self {
        Self { selected, items, look: None, read_only: false, fill: false, name: None, hover: None, hovers: &[], icons: &[] }
    }
    pub fn look(mut self, segment: usize, look: Look) -> Self {
        self.look = Some((segment, look));
        self
    }
    /// Show the value without taking clicks: it is read from the drawing.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }
    /// Take the available width, the segments sharing it equally (an inspector row).
    pub fn fill_width(mut self) -> Self {
        self.fill = true;
        self
    }
    /// Give each segment the stable id `<name>.<its text in lower case>` for tests and the control channel
    /// ([`crate::prim::author_id`]); its accessible name stays its text.
    pub fn name(mut self, name: &'a str) -> Self {
        self.name = Some(name);
        self
    }
    /// A tooltip on every segment (why it is read-only, for example); empty shows none.
    pub fn hover_text(mut self, text: &'a str) -> Self {
        self.hover = Some(text).filter(|t| !t.is_empty());
        self
    }
    /// A tooltip of its own for each segment, in the segments' order.
    pub fn hover_texts(mut self, texts: &'a [&'a str]) -> Self {
        self.hovers = texts;
        self
    }
    /// An icon before the words of a segment, in the segments' order.
    pub fn icons(mut self, icons: &'a [Option<Icon>]) -> Self {
        self.icons = icons;
        self
    }

    /// Draw it.
    pub fn show(self, ui: &mut Ui) -> SegmentedResponse {
        let s = crate::SHELL;
        let enabled = !self.read_only && ui.is_enabled();
        let inset = space::XXS;
        // The room an icon takes before the words of segment `i`, and all of them.
        let icons = self.icons;
        let mark = |i: usize| if icons.get(i).is_some_and(Option::is_some) { size::ICON + space::XS } else { 0.0 };
        let marks: f32 = (0..self.items.len()).map(mark).sum();
        // Longer words (another language) take less padding, then a smaller type, so the segments fit the room they have
        // instead of widening the panel.
        let (mut pad, mut scale) = (space::L, 1.0_f32);
        if self.fill && !self.items.is_empty() {
            // The segments share the row; the type is made smaller when the words would not fit it even with the least padding.
            let avail = ui.available_width();
            let words: f32 = self.items.iter().map(|t| galley(ui, t, ui_type::BODY_EMPHASIS).size().x).sum::<f32>() + marks;
            let n = self.items.len() as f32;
            if words + 2.0 * space::XS * n + 2.0 * inset > avail && avail > 0.0 {
                scale = ((avail - 2.0 * inset - 2.0 * space::XS * n) / words).clamp(0.5, 1.0);
            }
        }
        if !self.fill && !self.items.is_empty() {
            let avail = ui.available_width();
            let words: f32 = self.items.iter().map(|t| galley(ui, t, ui_type::BODY_EMPHASIS).size().x).sum::<f32>() + marks;
            let n = self.items.len() as f32;
            if words + 2.0 * pad * n + 2.0 * inset > avail && avail > 0.0 {
                pad = space::XS;
                if words + 2.0 * pad * n + 2.0 * inset > avail {
                    scale = ((avail - 2.0 * inset - 2.0 * pad * n) / words).clamp(0.6, 1.0);
                }
            }
        }
        let emphasis = ui_type::TypeStyle { size: ui_type::BODY_EMPHASIS.size * scale, ..ui_type::BODY_EMPHASIS };
        let regular = ui_type::TypeStyle { size: ui_type::BODY.size * scale, ..ui_type::BODY };
        let bold: Vec<_> = self.items.iter().map(|t| galley(ui, t, emphasis)).collect();
        let mut widths: Vec<f32> = bold.iter().enumerate().map(|(i, g)| mark(i) + g.size().x + 2.0 * pad).collect();
        let total = if self.fill {
            let avail = ui.available_width().max(2.0 * inset);
            let inner = avail - 2.0 * inset;
            let each = inner / widths.len().max(1) as f32;
            if widths.iter().all(|w| *w <= each) {
                widths.iter_mut().for_each(|w| *w = each);
            } else {
                // A longer word (another language) takes more of the row than a short one; every segment keeps its words and
                // the same spare room, and under that the type is made smaller until they fit.
                let words: f32 = bold.iter().map(|g| g.size().x).sum::<f32>() + marks;
                let n = widths.len().max(1) as f32;
                let spare = ((inner - words) / n).max(0.0);
                widths.iter_mut().zip(&bold).enumerate().for_each(|(i, (w, g))| *w = mark(i) + g.size().x + spare);
            }
            avail
        } else {
            widths.iter().sum::<f32>() + 2.0 * inset
        };
        let (outer, mut response) = ui.allocate_exact_size(vec2(total, size::CONTROL), Sense::hover());
        let visible = ui.is_rect_visible(outer);
        let p = ui.painter().clone();
        if visible {
            p.rect(outer, corner(radius::BUTTON), color(s.bg), Stroke::new(line::HAIRLINE_PX, color(s.line)), StrokeKind::Inside);
        }
        // The chip stands out from the track: `active` with an edge that can be seen on every theme's track.
        let (chip, chip_edge) = (if s.dark { s.active } else { s.raised }, Stroke::new(line::HAIRLINE_PX, color(s.line_strong)));
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let mut x = outer.left() + inset;
        let before = *self.selected;
        let (mut clicked, mut held) = (None, None);
        for (i, (g, w)) in bold.into_iter().zip(widths).enumerate() {
            let seg = Rect::from_min_max(pos2(x, outer.top() + inset), pos2(x + w, outer.bottom() - inset));
            x += w;
            let mut r = ui.interact(seg, response.id.with(i), sense);
            let on = *self.selected == i;
            let text = self.items.get(i).copied().unwrap_or_default();
            accessible(&r, || WidgetInfo::selected(Role::RadioButton, enabled, on, text), None);
            if let Some(n) = self.name {
                author_id(&r, &format!("{n}.{}", text.to_lowercase()));
            }
            if let Some(why) = self.hovers.get(i).copied().filter(|why| !why.is_empty()).or(self.hover) {
                r = r.on_hover_text(why).on_disabled_hover_text(why);
            }
            if enabled && r.clicked() {
                *self.selected = i;
                clicked = Some(i);
            }
            if enabled && r.is_pointer_button_down_on() {
                held = Some(i);
            }
            if visible {
                let look = self.look.filter(|(n, _)| *n == i).map_or(Look::Auto, |(_, l)| l);
                let hovered = enabled && look.hovered(&r);
                let pressed = enabled && look.pressed(&r);
                let focused = enabled && look.focused(&r);
                let seg_corner = corner(radius::SEGMENT);
                if on {
                    p.rect(seg, seg_corner, color(chip), chip_edge, StrokeKind::Inside);
                } else if pressed {
                    p.rect_filled(seg, seg_corner, color(s.active));
                } else if hovered {
                    p.rect_filled(seg, seg_corner, color(s.hover));
                }
                if focused {
                    p.rect_stroke(seg, seg_corner, Stroke::new(line::FOCUS_RING_PX, color(s.accent_text)), StrokeKind::Inside);
                }
                let ink = match (enabled, on || hovered || pressed) {
                    (true, true) => s.text,
                    (true, false) | (false, true) => s.text_2,
                    (false, false) => s.text_3,
                };
                let g = if on { g } else { galley(ui, text, regular) };
                let left = seg.center().x - (mark(i) + g.size().x) / 2.0;
                if let Some(icon) = icons.get(i).copied().flatten() {
                    let at = pos2(left + size::ICON / 2.0, seg.center().y);
                    crate::icons::paint(&p, Rect::from_center_size(at, vec2(size::ICON, size::ICON)), icon, color(ink));
                }
                p.galley(pos2(left + mark(i), seg.center().y - g.size().y / 2.0), g, color(ink));
            }
        }
        if *self.selected != before {
            response.mark_changed();
        }
        SegmentedResponse { response, clicked, pressed: held }
    }
}

impl Widget for Segmented<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        self.show(ui).response
    }
}

/// A segmented control.
pub fn segmented(ui: &mut Ui, selected: &mut usize, items: &[&str]) -> Response {
    ui.add(Segmented::new(selected, items))
}
