//! How trunking runs and cut-outs look on one panel layout page: what fills them, and which of them lie on top.
//!
//! # Semantics
//! - The page keeps only what differs from how such a thing is drawn by itself ([`ItemLook::default`]): a trunking run hatched, a cut-out
//!   empty, each at its usual place in the drawing.
//! - It belongs to the page, as its labels do: the same run can be filled on one page and not on another.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::document::doc::drawing::ShapeFill;
use crate::naming::id::PanelItemId;

/// What fills a trunking run or a cut-out.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemFill {
    /// As such a thing is drawn by itself: a trunking run hatched, a cut-out empty.
    #[default]
    Usual,
    /// Empty.
    None,
    /// Filled as a shape drawn on a page is.
    Own(ShapeFill),
}

/// How one trunking run or cut-out looks.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemLook {
    #[serde(default, skip_serializing_if = "is_usual")]
    pub fill: ItemFill,
    /// Its place from back to front. At 0 it is where it stands: on the rails and under the devices, and a cut-out's fill under all of
    /// them; above 0 it is in front of the devices, below 0 behind everything.
    #[serde(default, skip_serializing_if = "is_usual")]
    pub order: i32,
}

fn is_usual<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// The looks of one page that differ, by what they are of.
pub type PanelLooks = BTreeMap<PanelItemId, ItemLook>;

/// Why `looks` are not well formed, if they are not: a fill whose lines or dots are too close.
pub fn problem(looks: &PanelLooks) -> Option<&'static str> {
    let bad = |l: &ItemLook| matches!(l.fill, ItemFill::Own(f) if !f.is_drawable());
    looks.values().any(bad).then_some("the lines or dots of a fill are at least 0.1 mm apart")
}
