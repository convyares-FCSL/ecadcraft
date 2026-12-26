//! Update from 3D: `panelfrom3dinfo` says what taking a panel's drawing would do, and `panelfrom3d` does it.
//!
//! # Semantics
//! - Nobody names a file. The drawing is the panel's own in this machine's exchange folder
//!   ([`Folder::panel_drawing`](crate::underlay::exchange_folder::Folder::panel_drawing)), which the program that opened the project
//!   sets on it ([`Storage::exchange_folder`](crate::project::parts::Storage)).
//! - `panelfrom3dinfo` records nothing ([`look`]).
//! - `panelfrom3d` is one undo step. When something is to be answered and no answers came it records nothing and returns the questions.
//!   Answers come with the fingerprint of the drawing they are for, one for each question, so that none is settled unseen and none
//!   is taken for another drawing.
//! - The part views the panel then shows are kept in the project with the step. One the file has lost is put back, also when there
//!   is nothing new.
//!
//! This module excludes comparing the drawing with the panel and making the step ([`ecad_electrical::panel::from_3d`], with the two link
//! commands), and the drawing as a DXF underlay ([`crate::underlay`]).

pub mod commands;

use ecad_canvas::CommandSpec;
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::Request;
use ecad_electrical::panel::checks::code;
use ecad_electrical::panel::drawing_file::DrawingFile;
use ecad_electrical::panel::from_3d::{Plan, plan};
use ecad_model::EnclosureId;

use crate::commands::input::Typed;
use crate::project::Project;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<commands::Panelfrom3dinfo>(), Typed::of::<commands::Panelfrom3d>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    use crate::commands::input::typed;
    vec![
        CommandSpec::new(commands::Panelfrom3dinfo::ID, "What an update from 3D would do", typed::<commands::Panelfrom3dinfo>).noundo(),
        CommandSpec::new(commands::Panelfrom3d::ID, "Update from 3D", typed::<commands::Panelfrom3d>),
    ]
}

/// The drawing 3D last sent of `enclosure`, and what taking it would do. Nothing is recorded.
///
/// # Errors
/// This machine has no exchange folder; no drawing came, or one that is not whole or cannot be used; as [`plan`].
pub fn look(p: &Project, enclosure: EnclosureId) -> Result<(DrawingFile, Plan), CmdError> {
    let doc = p.ledger.document();
    let enc = doc.enclosures().get(&enclosure).ok_or(CmdError::refused("No such enclosure."))?;
    let folder = p.storage.exchange_folder.as_ref().ok_or(CmdError::refused(
        "This computer has no folder for the 3D link, so no drawing can be found. A person sets it, never an agent: the ECADCraft window uses the \
         one in the home folder, and ecad-mcp the folder it was started with.",
    ))?;
    let file = folder.panel_drawing(p.id, enclosure, &code(doc, enc))?;
    let plan = plan(doc, p.id, enclosure, &file)?;
    Ok((file, plan))
}
