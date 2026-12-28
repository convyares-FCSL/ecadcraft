//! The edges and corners a window is resized from while ECAD draws its frame.
//!
//! # Semantics
//! - A window with the desktop's own frame is resized by that frame, so there are none ([`crate::shell::Shell::window_buttons`]).
//!   Nor are there any while the window is maximized or full screen.
//! - A band [`EDGE`] wide along each side, and a square [`CORNER`] wide in each corner, lie over everything the window shows, a dialog
//!   too. A press there goes to the desktop, which resizes the window, and to nothing under it.
//!
//! Excludes: moving the window ([`crate::shell::title_bar`]) and its least size, which the desktop program sets.

use craft_ui::runtime::windows::{ResizeEdge, WindowAction, act};
use eframe::egui::{self, CursorIcon, Rect, pos2, vec2};

/// How far in from a side a press resizes, in points.
pub const EDGE: f32 = 5.0;
/// The same from a corner, both ways.
pub const CORNER: f32 = 12.0;

/// The bands of a window that covers `w`, the corners last: they lie over the sides.
fn bands(w: Rect) -> [(ResizeEdge, Rect, CursorIcon); 8] {
    let side = |a: egui::Pos2, b: egui::Pos2| Rect::from_min_max(a, b);
    let corner = |at: egui::Pos2| {
        let inwards = w.center() - at;
        Rect::from_two_pos(at, at + vec2(CORNER.copysign(inwards.x), CORNER.copysign(inwards.y)))
    };
    [
        (ResizeEdge::Top, side(w.min, pos2(w.right(), w.top() + EDGE)), CursorIcon::ResizeVertical),
        (ResizeEdge::Bottom, side(pos2(w.left(), w.bottom() - EDGE), w.max), CursorIcon::ResizeVertical),
        (ResizeEdge::Left, side(w.min, pos2(w.left() + EDGE, w.bottom())), CursorIcon::ResizeHorizontal),
        (ResizeEdge::Right, side(pos2(w.right() - EDGE, w.top()), w.max), CursorIcon::ResizeHorizontal),
        (ResizeEdge::TopLeft, corner(w.left_top()), CursorIcon::ResizeNwSe),
        (ResizeEdge::TopRight, corner(w.right_top()), CursorIcon::ResizeNeSw),
        (ResizeEdge::BottomLeft, corner(w.left_bottom()), CursorIcon::ResizeNeSw),
        (ResizeEdge::BottomRight, corner(w.right_bottom()), CursorIcon::ResizeNwSe),
    ]
}

/// Puts the bands over the window `ui` fills.
pub fn show(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let is_whole = ctx.input(|i| i.viewport().maximized == Some(true) || i.viewport().fullscreen == Some(true));
    if is_whole {
        return;
    }
    let window = ctx.content_rect();
    let layer = egui::LayerId::new(egui::Order::Debug, egui::Id::unique("ecad.window_edges"));
    let over = ui.new_child(egui::UiBuilder::new().layer_id(layer).max_rect(window));
    for (i, (edge, band, cursor)) in bands(window).into_iter().enumerate() {
        let r = over.interact(band, egui::Id::unique(("ecad.window_edge", i)), egui::Sense::DRAG).on_hover_cursor(cursor);
        if r.drag_started_by(egui::PointerButton::Primary) {
            act(&ctx, ctx.viewport_id(), WindowAction::StartResize(edge));
        }
    }
}
