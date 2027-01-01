//! Lines that the screen alone draws over a page: in mm on paper and scale
//! with zoom, with a floor of 1 px on screen (`ecad_widgets::tokens::line::SCREEN_FLOOR_PX`). The screen's own
//! strokes (px) are UI tokens, in `ecad-widgets`.

/// Symbol outline in the simulation, mm.
pub const SYMBOL_MM: f32 = 0.35;
/// Selection outline, mm.
pub const SELECTION_MM: f32 = 0.5;

/// Every line token of the canvas as `(name, mm)`, names as in `tokens.md`.
pub const MM: [(&str, f32); 2] = [("line.symbol", SYMBOL_MM), ("line.selection", SELECTION_MM)];

/// ECAD's dashed linetype, one pattern in fine mm for every dashed line ECAD draws by a `dashed` line type (a wire type, a
/// location box style), so a repeat reads on a short run of the printed page; the CAD library's dashes are inch-based and
/// several times longer.
pub const DASHED: &str = "ECAD_DASHED";
/// ECAD's dash-dot linetype: a short dash, a gap, a dot and a gap, for every `dashdot` line type (a wire type, a location
/// box style and its default, a box that carries a function).
pub const DASHDOT: &str = "ECAD_DASHDOT";
