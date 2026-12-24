//! ECAD's own canvas, built beside CADCraft's until ECAD switches to it.
//!
//! # Semantics
//! The modules and types carry the names the doorway already uses ([`crate::doc`], [`crate::geom`]), so the switch
//! takes the doorway's list away and moves these up one level. Nothing outside this crate's tests and
//! the comparison tests uses them before that.
//!
//! - [`geom`]: points, boxes, transforms, lines, arcs, circles and where they cross.
//! - [`doc`]: a page's drawing: its shapes, layers, line types, text styles, blocks and groups.
//! - [`snap`]: the point a click means near a shape, ortho, polar and the grid.
//! - [`grips`]: what dragging a shape's grips does.
//! - [`text`]: fonts, how wide a text is, and where its characters are drawn.
//! - [`pick`]: what a click, a window or a fence selects.
//! - [`render`]: the picture of a drawing, for the page view, print and images.
//! - [`session`]: the open drawings, the command that runs and what it asks, the selection, undo and the owner hooks.
//! - [`cmd`]: the drawing and editing commands.
//! - `compare`: a CADCraft drawing read into ours, for the comparison tests (the `compare` feature).
//!
//! Excluded: what an ECAD page never holds. Layouts and viewports, 3D, splines and ellipses, dimensions, leaders,
//! tables, hatches, attributes, clipped or gridded block references, annotation scales.

pub mod cmd;
pub mod doc;
pub mod geom;
pub mod grips;
pub mod pick;
pub mod render;
pub mod session;
pub mod snap;
pub mod text;

#[cfg(feature = "compare")]
pub mod compare;
