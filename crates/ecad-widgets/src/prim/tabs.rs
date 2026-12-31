//! [`tabs`]: the named tabs across the top of a page or a panel with several subjects.

use egui::{Response, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2};

use crate::prim::{accessible, author_id, galley};
use crate::style::corner;
use crate::tokens::{line, radius, space, ui_type};

/// A tab: its stable id for tests and the control channel ([`author_id`]), and its words.
pub type Tab<'a> = (&'a str, &'a str);

/// The tabs in a row `height` high, on another row where the words need it; the one at `shown` is underlined in the accent.
/// Each is reached with Tab and picked with Enter or Space. The tab clicked, when it is not the one shown.
pub fn tabs(ui: &mut Ui, height: f32, tabs: &[Tab<'_>], shown: usize) -> Option<usize> {
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(space::XS, 0.0);
        for (i, (id, words)) in tabs.iter().enumerate() {
            if tab(ui, height, id, words, i == shown).clicked() && i != shown {
                picked = Some(i);
            }
        }
    });
    picked
}

fn tab(ui: &mut Ui, height: f32, id: &str, words: &str, on: bool) -> Response {
    let s = crate::SHELL;
    // As wide as it is when it is the one shown, so that a click moves nothing.
    let width = galley(ui, words, ui_type::BODY_EMPHASIS).size().x + 2.0 * space::M;
    let (r, resp) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    accessible(&resp, || WidgetInfo::selected(Role::Tab, true, on, words), None);
    author_id(&resp, id);
    if !ui.is_rect_visible(r) {
        return resp;
    }
    let ink = crate::color(if on || resp.hovered() { s.text } else { s.text_2 });
    let g = galley(ui, words, if on { ui_type::BODY_EMPHASIS } else { ui_type::BODY });
    ui.painter().galley(pos2(r.left() + space::M, r.center().y - g.size().y / 2.0), g, ink);
    if on {
        ui.painter().hline(r.x_range(), r.bottom() - 1.0, Stroke::new(line::EMPHASIS_PX, crate::color(s.accent)));
    }
    if resp.has_focus() {
        let ring = Stroke::new(line::FOCUS_RING_PX, crate::color(s.accent_text));
        ui.painter().rect_stroke(r, corner(radius::SEGMENT), ring, StrokeKind::Inside);
    }
    resp
}
