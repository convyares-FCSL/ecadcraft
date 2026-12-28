//! How strong a colour is that is drawn faded, from 0 to 1: a tint over a ground, or ink held back.
//! A fade that is one drawing's own (a jacket seen through, a band under a marker) is a named constant in its file.

/// A tint that only marks where something is: a warning's ground, a place to drop on.
pub const TINT: f32 = 0.12;
/// A tint that says "this one": the card or page being dragged over.
pub const SOFT: f32 = 0.18;
/// What is held back: unused, being dragged, under something else.
pub const HALF: f32 = 0.5;
/// Ink a little quieter than its neighbours.
pub const QUIET: f32 = 0.7;

/// Every step by its token name.
pub const ALL: [(&str, f32); 4] = [("fade.tint", TINT), ("fade.soft", SOFT), ("fade.half", HALF), ("fade.quiet", QUIET)];
