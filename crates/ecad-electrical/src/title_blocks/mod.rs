//! Title blocks: the values a frame's block fields show, what an op changes of the pages' frames,
//! and the checks. The block's layout on a sheet and the title block commands are
//! `ecad_drawing_style::title_blocks`; the page reaches them through
//! [`ecad_model::look::Look::title_block`].
//!
//! # Semantics
//! - A page's frame is its resolved `print.frame.style` (`ecad_model::document::sheet::frame_style`).
//! - Fields show values read when the frame's input is worked out ([`crate::pages::frames::FrameInput`]):
//!   project properties and the newest issued revision's fields only for the keys the block
//!   reads, so the frame's update map ([`crate::pages::frames::touches`]) redraws it only when one of them
//!   changes ([`bind`]).
//! - Drawing never fails: items breaking a bound are skipped and counted (`layout`).
//!
//! This module records nothing.

pub mod bind;
pub mod checks;
pub(crate) mod reach;

use std::sync::OnceLock;

use ecad_model::document::sheet::{self, SheetSpec};

use crate::defaults::unlisted;
pub(crate) use crate::title_blocks::reach::{Reach, frame_reach_of};

/// The text sizes offered for a title block (cap height, mm), the smallest first. Any other is typed.
pub fn text_sizes() -> &'static [f64] {
    static ALL: OnceLock<Vec<f64>> = OnceLock::new();
    unlisted::figures(&unlisted::TEXT_SIZES, &ALL)
}

/// Inset of a caption and of a value from its box's edge, mm.
pub const INSET_MM: f64 = 1.0;
/// Gap under a caption before the value area, mm.
pub const CAPTION_GAP_MM: f64 = 1.5;

/// The height a field's caption `label` takes from its box, mm.
pub fn caption_room(input: &crate::pages::frames::FrameInput, label: Option<&str>) -> f64 {
    label.filter(|l| !l.is_empty()).map_or(0.0, |_| input.text.caption.mm + CAPTION_GAP_MM)
}

/// `A3`, `A4 portrait`, or `600×420`: a sheet by its name.
pub fn sheet_name(spec: &SheetSpec) -> String {
    spec.preset_name().map_or_else(|| spec.size_name(), str::to_string)
}

/// The block area of a frame on `spec`: the frame's width and half its height (mm).
pub fn block_area(spec: &SheetSpec, margins: &ecad_model::document::sheet::Margins) -> (f64, f64) {
    let w = sheet::frame_width(spec, margins);
    let h = ((f64::from(spec.height) - margins.top - margins.bottom) / 2.0).min(ecad_model::objects::title_block::MAX_BLOCK_HEIGHT_MM);
    (w, h)
}
