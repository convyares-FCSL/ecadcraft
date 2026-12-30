//! Default wire type colours on each sheet, and the dashes of a wire of two or three colours. All are
//! defaults the user changes in Standards; these are the built-in values.

use crate::palette::Color;

/// A wire's look: the solid colour, and for a wire of more colours those laid over it as dashes, in order along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireColors {
    pub solid: Color,
    /// The second colour.
    pub dashes: Option<Color>,
    /// The third colour, whose dashes follow the second's.
    pub third: Option<Color>,
}

impl WireColors {
    /// One colour.
    pub const fn one(solid: Color) -> WireColors {
        WireColors { solid, dashes: None, third: None }
    }

    /// The first three of `colours`, in order; `None` for none.
    ///
    /// # Example
    /// ```
    /// use ecad_model::palette::{Color, wire::WireColors};
    /// let (green, yellow) = (Color::hex(0x2F8F3A), Color::hex(0xE3B800));
    /// let of = WireColors::of([green, yellow]).unwrap();
    /// assert_eq!(of.list().collect::<Vec<_>>(), [green, yellow]);
    /// assert_eq!(WireColors::of([]), None);
    /// ```
    pub fn of(colours: impl IntoIterator<Item = Color>) -> Option<WireColors> {
        let mut c = colours.into_iter();
        Some(WireColors { solid: c.next()?, dashes: c.next(), third: c.next() })
    }

    /// The colours, in order.
    pub fn list(self) -> impl Iterator<Item = Color> {
        std::iter::once(self.solid).chain(self.dashes).chain(self.third)
    }
}

/// A wire type's default look on each sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WireTypeColors {
    pub paper: WireColors,
    pub dark: WireColors,
}

/// Power: ink at 0.6 mm ([`crate::palette::line::POWER_WIRE_MM`]).
pub const POWER: WireTypeColors =
    WireTypeColors { paper: WireColors::one(crate::palette::sheet::PAPER.ink), dark: WireColors::one(crate::palette::sheet::DARK.ink) };

/// 24 V DC and 0 V.
pub const DC_24V: WireTypeColors = WireTypeColors { paper: WireColors::one(Color::hex(0x23408F)), dark: WireColors::one(Color::hex(0x8FB0FF)) };

/// PE: green with yellow dashes.
pub const PE: WireTypeColors = WireTypeColors {
    paper: WireColors { solid: Color::hex(0x2F8F3A), dashes: Some(Color::hex(0xE3B800)), third: None },
    dark: WireColors { solid: Color::hex(0x6FD67A), dashes: Some(Color::hex(0xF2D34B)), third: None },
};

/// A wire or core of two or three colours: each dash, in mm.
pub const DASH_ON_MM: f32 = 2.0;
/// A wire or core of two or three colours: how much of its first colour shows between the dashes, in mm.
pub const DASH_OFF_MM: f32 = 2.0;

/// A busbar run's dashes, on, in mm: short enough to show between breakers 5 mm apart.
pub const BUSBAR_DASH_ON_MM: f64 = 3.0;
/// The gap between a busbar run's dashes, in mm.
pub const BUSBAR_DASH_OFF_MM: f64 = 1.5;
/// The linetype a busbar run is drawn in.
pub const BUSBAR_LINETYPE: &str = "ECAD_BUSBAR";
