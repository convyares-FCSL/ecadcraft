//! The engine boundary: the CADCraft engine types and functions that the
//! App and the Programs (ecad-app, ecad-desktop, ecad-mcp) may name. They reach the engine only through this
//! list, never through `cadcraft_engine` directly.
//!
//! # Semantics
//! Plain re-exports; nothing here wraps or changes the engine. A new engine type the App needs is
//! added here on purpose, in review.
//!
//! Excluded: everything else of `cadcraft_engine` (drawing internals, commands' own types,
//! rendering), and anything ECAD-specific.

pub use cadcraft_engine::doc::{Drawing, EntityKind, Handle, Space, entity_bounds, extent_bounds};
/// The folders an agent's files must lie in (`--automation-read-root`, `--automation-write-root`).
pub use cadcraft_engine::file_access;
pub use cadcraft_engine::fonts::ttf::installed as installed_fonts;
pub use cadcraft_engine::geom::{Bounds2, Vec2};
pub use cadcraft_engine::grips::GripMode;
pub use cadcraft_engine::{Input, Session, Settings, View, find_command};
