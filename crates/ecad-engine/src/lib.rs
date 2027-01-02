//! ecad-engine: the link between an ECAD project and the canvas's drawing engine.
//!
//! It draws each page from the model, turns canvas edits into ECAD transactions, owns undo, redo and save, and
//! runs the ECAD commands. It is the only ECAD crate that depends on the canvas; the rules themselves live in
//! `ecad-electrical`, and the engine holds only what needs the session (drawing, cursor, selection, entities).
//!
//! The project and its boundary:
//! - [`project`]: [`Project`], the canvas document owner: page drawings, the handle map, undo, redo and save,
//!   and redrawing every page after a failed commit so the drawing always matches the document.
//! - [`ProjectHandle`] (the `access` module): the only way to reach a project from outside, under its lock.
//! - [`cad`]: the canvas types and functions the app and the programs may name.
//! - [`commands`]: the command registry and the shared helpers of session commands.
//! - [`mod@pointer`]: what is under the cursor, the running tool's intent, the marks drawn over pages, the hover
//!   text, and what the click-based forms of the commands share (each form is in its feature's `interact` module).
//! - [`convert`] and each feature's `draw` module: building canvas entities, text styles and fonts from
//!   what the rules decide.
//! - [`mod@file`]: the project's `.ecadproj` file on disk, the home folder and path rules.
//! - [`history`]: the History tab: versions, points, restore, branches and merging.
//! - [`agent`]: what an agent may run, its caps, its author name and its read tools.
//! - [`recents`], [`samples`]: what Home shows of the projects on its list, and the sample projects.
//! - [`template`]: a new project started from another one, or from a sample.
//! - [`background`], [`warm`]: work off the UI thread, and the first builds of the kept views.
//! - [`mod@sketch`]: the page's drawing and edit tools on a symbol or a title block being drawn.
//! - [`export`]: export formats (Print Book PDF, DXF) and the `exportdxf` command.
//! - [`dev`]: the debugger, verify, the snapshot and test support.
//!
//! Feature areas, each the engine half of the same area in `ecad-electrical` (of [`simulation`], of `ecad-simulation`; its commands, drawing and click
//! forms): [`cables`], [`checks`], [`connectors`], [`continuations`], [`devices`], [`locations`], [`pages`],
//! [`plc`], [`properties`], [`references`], [`releases`], [`reports`], [`simulation`], [`styles`], [`symbols`],
//! [`terminal_strips`], [`title_blocks`], [`wires`].
//!
//! This crate contains **no** UI, no file encoding of its own (that is `ecad-file`) and no ECAD meaning inside
//! the canvas.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

mod access;
pub mod agent;
pub mod background;
pub mod cables;
pub mod checks;
pub mod commands;
pub mod connectors;
pub mod continuations;
pub mod convert;
pub mod copies;
pub mod dev;
pub mod devices;
mod error;
pub mod export;
pub mod file;
pub mod from_3d;
pub(crate) mod generic;
pub mod history;
pub mod images;
pub mod import;
pub mod libraries;
pub mod locations;
pub mod pages;
pub mod panel;
pub mod plc;
pub mod pointer;
pub mod problem_report;
pub mod project;
pub mod properties;
pub mod recents;
pub mod references;
pub mod releases;
pub mod reports;
pub mod samples;
pub mod simulation;
pub mod single_line;
pub mod sketch;
pub mod styles;
pub mod symbols;
pub mod template;
pub mod terminal_strips;
pub mod title_blocks;
mod translate;
pub mod underlay;
pub mod warm;
pub mod wires;
pub use crate::access::{PagesRef, ProjectHandle};
pub use crate::commands::write_project;
pub use crate::error::ProjectError;
pub use crate::file::{
    ProjectFileError, SaveAsError, SaveAsRefused, ensure_default_folder, home, normalize, normalize_resolved, save_project_as, without_extension,
};
pub use crate::project::autosave::Saving;
pub use crate::project::journal::Keeping;
pub use crate::project::{
    Change, Faults, HandleMap, Mapped, PageRow, PageView, Persistence, Project, SAVE_UNAVAILABLE, TreeRow, View, now_ms, project_page,
    project_page_with, session_seed, tree_rows, writer,
};

/// Install the ECAD commands into the engine's registry. Call once, before the engine's command
/// list is first used. Returns `false` if it was too late or already done.
pub fn install() -> bool {
    // The sheet font for every page drawn or printed, in the window or headless.
    styles::draw::register_sheet_font();
    ecad_canvas::cmd::set_extension_commands(commands::specs)
}

/// Fault injection (`Faults::panic_in_commit`): a deliberate panic inside a document owner callback,
/// to prove the engine's guard and the project's recovery. Compiled only with the
/// `fault-injection` feature, so normal builds contain no panic path.
#[cfg(feature = "fault-injection")]
#[allow(clippy::panic)]
pub(crate) fn fault_panic() -> ! {
    panic!("injected owner failure (experiment fault injection)")
}
