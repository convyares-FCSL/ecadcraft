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
//! - `displace`: MOVE, COPY and STRETCH; `stretch`: what the last does to a shape. `trim`: TRIM and EXTEND; `trim_shape`: what they do to a shape. `path`: a shape as one path.
//! - `explode`: EXPLODE. `join`: JOIN. `array`: ARRAY.
//! - `view`: ZOOM and PAN. `drafting`: ORTHO, GRID, SNAP, POLAR and DSETTINGS.
//! - `reads`: what an agent reads of the drawing. `closed_shapes`: SHAPES and LOOPS. `usage`: USAGE.
//! - `turn`: ROTATE, SCALE and MIRROR. `clipboard`: cut, copy and paste.

mod arc;
mod arcs;
mod array;
mod circle;
mod clipboard;
mod closed_shapes;
mod cloud;
mod displace;
mod drafting;
mod erase;
mod explode;
mod history;
mod join;
mod line;
mod params;
mod path;
mod pline;
mod pline_options;
mod reads;
mod rectangle;
mod select;
mod stretch;
mod tangent;
mod text;
mod then;
mod trim;
mod trim_shape;
mod turn;
mod usage;
mod view;

pub use clipboard::Clip;
pub(super) use erase::Taken;
pub(super) use rectangle::Rectangles;

use super::session::CommandSpec;

/// The canvas's own commands.
pub(super) fn specs() -> Vec<CommandSpec> {
    let drawing = [line::specs(), pline::specs(), circle::specs(), arc::specs(), rectangle::specs(), cloud::specs(), text::specs()];
    let editing = [erase::specs(), displace::specs(), turn::specs(), history::specs(), select::specs(), clipboard::specs()];
    let shaping = [trim::specs(), explode::specs(), join::specs(), array::specs()];
    let looking = [view::specs(), drafting::specs(), reads::specs(), closed_shapes::specs(), usage::specs()];
    drawing.into_iter().chain(editing).chain(shaping).chain(looking).flatten().collect()
}
