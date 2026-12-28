//! Screen line weights, in px. Canvas lines are in mm on paper: they are
//! part of the drawing style (`ecad_model::palette::line`), and are drawn no thinner than
//! [`SCREEN_FLOOR_PX`] on screen.

/// UI hairline, px.
pub const HAIRLINE_PX: f32 = 1.0;
/// UI icon stroke, px, on a 16 px grid with round caps and joins.
pub const ICON_STROKE_PX: f32 = 1.5;
/// Focus ring, px, in `accent_text`.
pub const FOCUS_RING_PX: f32 = 2.0;
/// The outline of a chosen card, chip or row, px, in `accent`.
pub const SELECTED_PX: f32 = 1.5;
/// A line drawn to stand out: a branch lane, a drop marker, a selection on a preview, px.
pub const EMPHASIS_PX: f32 = 2.0;
/// The bar beside the current item of a list, px, in `accent`.
pub const CURRENT_BAR_PX: f32 = 3.0;
/// The thinnest a canvas line is drawn on screen, px.
pub const SCREEN_FLOOR_PX: f32 = 1.0;

/// Every screen token as `(name, px)`, names as in `tokens.md`.
pub const PX: [(&str, f32); 7] = [
    ("line.hairline", HAIRLINE_PX),
    ("line.icon_stroke", ICON_STROKE_PX),
    ("line.focus_ring", FOCUS_RING_PX),
    ("line.selected", SELECTED_PX),
    ("line.emphasis", EMPHASIS_PX),
    ("line.current_bar", CURRENT_BAR_PX),
    ("line.screen_floor", SCREEN_FLOOR_PX),
];
