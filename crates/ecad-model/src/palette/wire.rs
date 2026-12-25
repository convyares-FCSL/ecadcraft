//! Default wire type colours on each sheet, and the two-colour dash. All are
//! defaults the user changes in Standards; these are the built-in values.

use crate::palette::Color;

/// A wire's look: the solid colour, and for a two-colour wire the colour laid over it as dashes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireColors {
    pub solid: Color,
    pub dashes: Option<Color>,
}

/// A wire type's default look on each sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireTypeColors {
    pub paper: WireColors,
    pub dark: WireColors,
}

/// Power: ink at 0.6 mm ([`crate::palette::line::POWER_WIRE_MM`]).
pub const POWER: WireTypeColors = WireTypeColors {
    paper: WireColors { solid: crate::palette::sheet::PAPER.ink, dashes: None },
    dark: WireColors { solid: crate::palette::sheet::DARK.ink, dashes: None },
};

/// 24 V DC and 0 V.
pub const DC_24V: WireTypeColors = WireTypeColors {
    paper: WireColors { solid: Color::hex(0x23408F), dashes: None },
    dark: WireColors { solid: Color::hex(0x8FB0FF), dashes: None },
};

/// PE: green with yellow dashes.
pub const PE: WireTypeColors = WireTypeColors {
    paper: WireColors { solid: Color::hex(0x2F8F3A), dashes: Some(Color::hex(0xE3B800)) },
    dark: WireColors { solid: Color::hex(0x6FD67A), dashes: Some(Color::hex(0xF2D34B)) },
};

/// A two-colour wire or core: the second colour's dashes, on, in mm.
pub const DASH_ON_MM: f32 = 2.0;
/// A two-colour wire or core: the gap between the second colour's dashes, in mm.
pub const DASH_OFF_MM: f32 = 2.0;

/// A busbar run's line weight, in hundredths of a millimetre (0.7 mm): heavier than a wire.
pub const BUSBAR_WEIGHT: u16 = 70;
/// A busbar run's dashes, on, in mm: short enough to show between breakers 5 mm apart.
pub const BUSBAR_DASH_ON_MM: f64 = 3.0;
/// The gap between a busbar run's dashes, in mm.
pub const BUSBAR_DASH_OFF_MM: f64 = 1.5;
/// The linetype a busbar run is drawn in.
pub const BUSBAR_LINETYPE: &str = "ECAD_BUSBAR";
