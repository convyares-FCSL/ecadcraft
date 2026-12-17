//! Line weights on the page: canvas lines are in mm on paper and scale
//! with zoom, with a floor of 1 px on screen (`ecad_widgets::tokens::line::SCREEN_FLOOR_PX`). The screen's own
//! strokes (px) are UI tokens, in `ecad-widgets`.

/// Symbol outline, mm.
pub const SYMBOL_MM: f32 = 0.35;
/// Control wire, mm.
pub const CONTROL_WIRE_MM: f32 = 0.4;
/// Power wire and PE, mm.
pub const POWER_WIRE_MM: f32 = 0.6;
/// Frame, mm.
pub const FRAME_MM: f32 = 0.5;
/// Title block and table rules, mm.
pub const RULE_MM: f32 = 0.2;
/// Mechanical link, mm.
pub const MECHANICAL_LINK_MM: f32 = 0.25;
/// Mechanical link dash on, mm.
pub const MECHANICAL_LINK_DASH_MM: f32 = 1.2;
/// Mechanical link gap, mm.
pub const MECHANICAL_LINK_GAP_MM: f32 = 1.0;
/// Cable slash, mm.
pub const CABLE_SLASH_MM: f32 = 0.5;
/// Jumper bar line, mm.
pub const JUMPER_BAR_MM: f32 = 0.6;
/// Jumper bar dash on, mm.
pub const JUMPER_BAR_DASH_MM: f32 = 1.8;
/// Jumper bar gap, mm.
pub const JUMPER_BAR_GAP_MM: f32 = 1.4;
/// Selection outline, mm.
pub const SELECTION_MM: f32 = 0.5;
/// Agent's last write outline, mm.
pub const AGENT_WRITE_MM: f32 = 0.6;

/// Every canvas line token as `(name, mm)`, names as in `tokens.md`.
pub const MM: [(&str, f32); 14] = [
    ("line.symbol", SYMBOL_MM),
    ("line.control_wire", CONTROL_WIRE_MM),
    ("line.power_wire", POWER_WIRE_MM),
    ("line.frame", FRAME_MM),
    ("line.rule", RULE_MM),
    ("line.mechanical_link", MECHANICAL_LINK_MM),
    ("line.mechanical_link_dash", MECHANICAL_LINK_DASH_MM),
    ("line.mechanical_link_gap", MECHANICAL_LINK_GAP_MM),
    ("line.cable_slash", CABLE_SLASH_MM),
    ("line.jumper_bar", JUMPER_BAR_MM),
    ("line.jumper_bar_dash", JUMPER_BAR_DASH_MM),
    ("line.jumper_bar_gap", JUMPER_BAR_GAP_MM),
    ("line.selection", SELECTION_MM),
    ("line.agent_write", AGENT_WRITE_MM),
];

/// ECAD's dashed linetype, one pattern in fine mm for every dashed line ECAD draws by a `dashed` line type (a wire style, a
/// location box style), so a repeat reads on a short run of the printed page; the CAD library's dashes are inch-based and
/// several times longer.
pub const DASHED: &str = "ECAD_DASHED";
/// [`DASHED`]'s dash, in mm.
pub const DASHED_ON_MM: f64 = 2.0;
/// [`DASHED`]'s gap, in mm.
pub const DASHED_OFF_MM: f64 = 0.8;
/// ECAD's dash-dot linetype: a short dash, a gap, a dot and a gap, for every `dashdot` line type (a wire style, a location
/// box style and its default, a box that carries a function).
pub const DASHDOT: &str = "ECAD_DASHDOT";
/// [`DASHDOT`]'s dash, in mm.
pub const DASHDOT_DASH_MM: f64 = 1.2;
/// [`DASHDOT`]'s gaps either side of its dot, in mm.
pub const DASHDOT_GAP_MM: f64 = 0.4;
