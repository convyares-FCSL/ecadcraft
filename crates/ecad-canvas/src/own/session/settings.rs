// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The settings of the canvas, by AutoCAD's names where it has one.

use serde::{Deserialize, Serialize};

use crate::own::geom::Vec2;

/// How the canvas draws, snaps and selects. The steps of snap and grid are the drawing's own
/// ([`super::Session::drafting_settings`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The snaps that are on, as the bits of `snap::mode`.
    pub osmode: u32,
    pub orthomode: bool,
    pub polarmode: bool,
    /// The step of polar tracking, in radians.
    pub polarang: f64,
    /// Points the cursor rested on send dotted paths to line up with.
    pub otrack: bool,
    pub gridmode: bool,
    pub snapmode: bool,
    pub snapunit: Vec2,
    pub gridunit: Vec2,
    /// Every how many grid lines one is stronger.
    pub gridmajor: u32,
    /// Prompts are shown beside the cursor.
    pub dynprompt: bool,
    /// Lines are shown as thick as they print.
    pub lwdisplay: bool,
    pub transparency_display: bool,
    /// How far from the cursor a click picks, in pixels.
    pub pickbox: f64,
    /// How far from the cursor a snap is found, in pixels.
    pub aperture: f64,
    /// A click adds to the selection and Shift takes away; off, a click selects anew and Shift adds.
    pub pickadd: bool,
    /// Pressing and dragging opens a selection window.
    pub pickdrag: bool,
    /// A click on a shape of a group selects the group.
    pub pickgroups: bool,
    /// COPY makes one copy instead of going on until Enter.
    pub copymode: bool,
    /// Most shapes that show their grips when selected; 0 is no limit.
    pub gripobjlimit: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            osmode: 4133,
            orthomode: false,
            polarmode: true,
            polarang: std::f64::consts::FRAC_PI_2,
            otrack: true,
            gridmode: true,
            snapmode: false,
            snapunit: Vec2::new(0.5, 0.5),
            gridunit: Vec2::new(0.5, 0.5),
            gridmajor: 5,
            dynprompt: true,
            lwdisplay: false,
            transparency_display: true,
            pickbox: 3.0,
            aperture: 10.0,
            pickadd: true,
            pickdrag: true,
            pickgroups: true,
            copymode: false,
            gripobjlimit: 100,
        }
    }
}
