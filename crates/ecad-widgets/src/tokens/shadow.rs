//! The one shadow style: dialogs, popovers and the sheet only. Its colour is each theme's own ([`crate::tokens::Shell::shadow`]).

use {crate::tokens::BLACK, crate::tokens::Color};

/// Horizontal offset, px.
pub const OFFSET_X: f32 = 0.0;
/// Vertical offset, px.
pub const OFFSET_Y: f32 = 8.0;
/// Blur, px.
pub const BLUR: f32 = 24.0;
/// The page behind a dialog: dimmed, black at 45 %.
pub const SCRIM: Color = BLACK.at_percent(45);
