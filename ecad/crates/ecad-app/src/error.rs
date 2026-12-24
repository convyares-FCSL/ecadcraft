//! Why something the app was asked to do could not be done ([`AppError`]): the app's error type,
//! wrapping the engine's and a command's.
//!
//! Excludes: why a project could not be opened from the shell ([`crate::shell::files::OpenProjectError`]).

use std::borrow::Cow;

use ecad_electrical::CmdError;
use ecad_engine::{ProjectError, ProjectFileError};

/// Why something the app was asked to do could not be done.
///
/// # Semantics
/// Nothing was changed by the failing call. The app shows it with `to_string()` (the command line,
/// a dialog's status); callers that act on it match the variant.
///
/// # Example
/// ```
/// use ecad_app::AppError;
/// assert_eq!(AppError::refused("No such symbol.").to_string(), "No such symbol.");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// The project could not be read or changed.
    #[error(transparent)]
    Project(#[from] ProjectError),
    /// A command or rule refused, in its own words.
    #[error(transparent)]
    Cmd(#[from] CmdError),
    /// A typed value does not read.
    #[error("{0}")]
    Input(#[from] ecad_electrical::fields::InputError),
    /// Save As did not save.
    #[error("{0}")]
    SaveAs(ecad_engine::file::SaveAsError),
}

impl From<ecad_engine::file::SaveAsError> for AppError {
    fn from(e: ecad_engine::file::SaveAsError) -> Self {
        AppError::SaveAs(e)
    }
}

impl AppError {
    /// A refusal in words.
    pub fn refused(why: impl Into<Cow<'static, str>>) -> Self {
        AppError::Cmd(CmdError::refused(why))
    }

    /// The command's own refusal, when it is one (directly or through the engine), to act on its kind.
    pub fn cmd(&self) -> Option<&CmdError> {
        match self {
            AppError::Cmd(e) | AppError::Project(ProjectError::Cmd(e)) => Some(e),
            _ => None,
        }
    }

    /// The taken tag this refuses, when it is one.
    pub fn tag_taken(&self) -> Option<&ecad_electrical::TagTaken> {
        match self.cmd() {
            Some(CmdError::TagTaken(t)) => Some(t),
            _ => None,
        }
    }
}

impl From<ProjectFileError> for AppError {
    fn from(e: ProjectFileError) -> Self {
        AppError::Project(e.into())
    }
}

impl From<ecad_file::binding::PathError> for AppError {
    fn from(e: ecad_file::binding::PathError) -> Self {
        AppError::Project(ProjectFileError::from(e).into())
    }
}

/// What the canvas's session said, in its words.
impl From<ecad_canvas::EngineError> for AppError {
    fn from(e: ecad_canvas::EngineError) -> Self {
        AppError::refused(e.to_string())
    }
}

impl From<ecad_model::ModelError> for AppError {
    fn from(e: ecad_model::ModelError) -> Self {
        AppError::Cmd(e.into())
    }
}

impl From<ecad_model::ParseError> for AppError {
    fn from(e: ecad_model::ParseError) -> Self {
        AppError::Cmd(e.into())
    }
}
