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
//! - Reading and comparing can run off the window's thread: a [`Source`] is copied from the project and looks on its own. The window then
//!   hands the drawing it read to the command ([`Handover`]), which reads the folder only when it was given none.
//!
//! This module excludes comparing the drawing with the panel and making the step ([`ecad_electrical::panel::from_3d`], with the two link
//! commands), and the drawing as a DXF underlay ([`crate::underlay`]).

pub mod commands;

use std::sync::Arc;

use ecad_canvas::CommandSpec;
use ecad_electrical::CmdError;
use ecad_electrical::checks::Sentence;
use ecad_electrical::commands::request::Request;
use ecad_electrical::panel::checks::code;
use ecad_electrical::panel::drawing_file::DrawingFile;
use ecad_electrical::panel::from_3d::{Plan, plan};
use ecad_model::{Document, EnclosureId, ProjectId};

use crate::commands::input::Typed;
use crate::project::Project;
use crate::underlay::exchange_folder::{DrawingsNow, Folder, SentDrawing};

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

/// What the window and `panelfrom3d` pass each other about one run of the command.
#[derive(Debug, Default)]
pub struct Handover {
    /// The drawing as the window read it off its thread. The next run takes it out, and uses it when it is the one the run names.
    pub drawing: Option<Arc<DrawingFile>>,
    /// What the last run did, for the window to say in its own language.
    pub said: Option<Sentence>,
}

/// What looking at an enclosure's drawing needs of the project, copied: the project may change while [`Source::look`] runs.
#[derive(Debug, Clone)]
pub struct Source {
    folder: Option<Folder>,
    project: ProjectId,
    enclosure: EnclosureId,
    doc: Arc<Document>,
}

impl Source {
    pub fn of(p: &Project, enclosure: EnclosureId) -> Source {
        Source { folder: p.storage.exchange_folder.clone(), project: p.id, enclosure, doc: p.ledger.shared() }
    }

    /// The drawing 3D last sent of the enclosure, and when; `None` when none came, or there is no folder to look in.
    pub fn sent(&self) -> Option<SentDrawing> {
        let enc = self.doc.enclosures().get(&self.enclosure)?;
        self.folder.as_ref()?.sent(self.project, self.enclosure, &code(&self.doc, enc))
    }

    /// Whether this machine has a folder for the 3D link.
    pub fn has_folder(&self) -> bool {
        self.folder.is_some()
    }

    /// The project's drawing files as they lie in the folder ([`Folder::drawings_now`]).
    pub fn drawings_now(&self) -> DrawingsNow {
        self.folder.as_ref().map(|f| f.drawings_now(self.project)).unwrap_or_default()
    }

    /// What taking `file` would do.
    ///
    /// # Errors
    /// As [`plan`].
    pub fn plan(&self, file: &DrawingFile) -> Result<Plan, CmdError> {
        plan(&self.doc, self.project, self.enclosure, file)
    }

    /// The drawing 3D last sent of the enclosure, and what taking it would do. Nothing is recorded.
    ///
    /// # Errors
    /// This machine has no exchange folder; no drawing came, or one that is not whole or cannot be used; as [`plan`].
    pub fn look(&self) -> Result<(Arc<DrawingFile>, Plan), CmdError> {
        let enc = self.doc.enclosures().get(&self.enclosure).ok_or(CmdError::refused("No such enclosure."))?;
        let folder = self.folder.as_ref().ok_or(CmdError::refused(
            "This computer has no folder for the 3D link, so no drawing can be found. A person sets it, never an agent: the ECADCraft window uses \
             the one in the home folder, and ecad-mcp the folder it was started with.",
        ))?;
        let file = folder.panel_drawing(self.project, self.enclosure, &code(&self.doc, enc))?;
        let plan = self.plan(&file)?;
        Ok((Arc::new(file), plan))
    }
}

/// [`Source::look`] on the project as it is.
///
/// # Errors
/// As [`Source::look`].
pub fn look(p: &Project, enclosure: EnclosureId) -> Result<(Arc<DrawingFile>, Plan), CmdError> {
    Source::of(p, enclosure).look()
}
