//! The drawing canvas: a page's shapes, picking and drawing them, the commands that change them, and the page view.
//!
//! The rest of ECAD reaches the canvas only by the names here.
//!
//! # Semantics
//! - A drawing is a view of a project's page: the project keeps the model and is asked about every change ([`ext`]).
//! - A command runs from the keyboard and the mouse one question at a time, or whole from JSON; both end in the same change.
//!
//! Excluded: what an electrical shape means, and project files.

pub mod atomic_write;
pub mod file_access;
pub mod fonts;
pub mod own;
#[cfg(feature = "view")]
pub mod view;

pub use own::session::{
    Accept, CommandSpec, DocState, Drag, EngineError, Input, Interactive, Measured, Prompt, ReadIn, Result, Says, Session, Settings, Step, TypedFrom,
    View, command_specs, find_command,
};
pub use own::{doc, geom, grips, pick, pictures, render, session, snap, text};

/// The commands and the registry they are listed in.
pub mod cmd {
    pub use crate::own::cmd::*;
    pub use crate::own::session::{Factory, Run, set_extension_commands};
}

/// What an owner of drawings, such as a project, answers and is told.
pub mod ext {
    pub use crate::own::session::{Commit, DocumentOwner, Mark, MarkShape, OwnerRef, Provenance, Source, Standing, Start, Verdict};
}
