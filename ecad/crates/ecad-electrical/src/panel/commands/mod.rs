//! The panel layout's generic commands: `enclosure` makes or changes the enclosure of a location; `rail`,
//! `trunking`, `cutout` and `dimension` draw or change a panel item; `deletepanelitem` deletes one.
//!
//! # Semantics
//! - Each is one transaction. Nothing placed moves when an item or the enclosure changes: what ends up off a
//!   face, over a run or past a rail's end is listed by Checks, never refused.
//! - Positions and sizes are face millimetres, from the face's bottom-left corner.

mod enclosure;
mod items;

pub use enclosure::*;
pub use items::*;
