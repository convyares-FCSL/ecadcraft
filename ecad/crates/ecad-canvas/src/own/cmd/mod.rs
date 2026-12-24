// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The drawing and editing commands.
//!
//! # Semantics
//! - Every command runs from its parameters, and most also by asking; both do the same.
//! - A command takes the shapes that are selected, or asks for them; shapes named by `handles` come before both.
//! - Shapes on a locked layer are not changed; they can be copied.
//!
//! - `params`: reading parameters.
//! - `select`: "Select objects", and the commands that only select.
//! - `then`: "Select objects" and then something done with them.
//! - `history`: undo and redo.
//! - `line`: LINE. `pline`: PLINE; `pline_options`: its options that ask for more. `circle`: CIRCLE. `arc`: ARC.
//! - `rectangle`: RECTANG. `cloud`: REVCLOUD. `text`: TEXT and TEXTEDIT.
//! - `arcs`: arcs from what is known of them. `tangent`: circles that touch shapes.
//! - `erase`: ERASE and OOPS.
//! - `displace`: MOVE, COPY and STRETCH; `stretch`: what the last does to a shape. `turn`: ROTATE, SCALE and MIRROR. `clipboard`: cut, copy and paste.

mod arc;
mod arcs;
mod circle;
mod clipboard;
mod cloud;
mod displace;
mod erase;
mod history;
mod line;
mod params;
mod pline;
mod pline_options;
mod rectangle;
mod select;
mod stretch;
mod tangent;
mod text;
mod then;
mod turn;

pub use clipboard::Clip;
pub(super) use erase::Taken;
pub(super) use rectangle::Rectangles;

use super::session::CommandSpec;

/// The canvas's own commands.
pub(super) fn specs() -> Vec<CommandSpec> {
    let drawing = [line::specs(), pline::specs(), circle::specs(), arc::specs(), rectangle::specs(), cloud::specs(), text::specs()];
    let editing = [erase::specs(), displace::specs(), turn::specs(), history::specs(), select::specs(), clipboard::specs()];
    drawing.into_iter().chain(editing).flatten().collect()
}
