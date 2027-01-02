//! Why an operation on an open project failed ([`ProjectError`]): the engine's error type for what
//! is not a command's own refusal (taking the project, opening and saving its store, a page that
//! is not there), and the wrapper of the errors underneath.
//!
//! Excludes: why a project file could not be opened or saved ([`crate::ProjectFileError`], wrapped
//! here) and a command's refusal ([`CmdError`], wrapped here).

use std::borrow::Cow;

use ecad_electrical::{CmdError, ErrorKind};
use ecad_model::{ModelError, PageId, ParseError};

use crate::file::ProjectFileError;

/// Why an operation on an open project failed.
///
/// # Semantics
/// Nothing was changed by the failing call. Callers that only show the failure convert with
/// `to_string()`; callers that act on it match the variant (a busy project is not waited for).
///
/// # Example
/// ```
/// use ecad_engine::ProjectError;
/// assert_eq!(ProjectError::Busy.to_string(), "the ECAD project is busy (re-entrant call)");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProjectError {
    /// The project is already locked further up the call stack (a call from inside a project
    /// callback).
    #[error("the ECAD project is busy (re-entrant call)")]
    Busy,
    /// The session does not hold the project's open pages.
    #[error("the ECAD project is not attached to this session")]
    NotAttached,
    /// The page named is not in the project.
    #[error("page {0} does not exist")]
    NoPage(PageId),
    /// The project's file could not be opened, saved or switched to another branch.
    #[error(transparent)]
    File(#[from] ProjectFileError),
    /// The project's store could not be read or written.
    #[error(transparent)]
    Store(#[from] ecad_file::StoreError),
    /// The project's store does not open as a project this build reads.
    #[error(transparent)]
    Open(#[from] ecad_file::OpenError),
    /// The project file's data did not read, or could not be written.
    #[error(transparent)]
    Format(#[from] ecad_file::FileError),
    /// A text value is too long or empty.
    #[error(transparent)]
    Text(#[from] ecad_model::naming::text::TextError),
    /// A revision does not read or is not in the project.
    #[error(transparent)]
    Rev(#[from] ecad_model::RevError),
    /// A title block's layout does not fit its sheet.
    #[error(transparent)]
    Layout(#[from] ecad_model::objects::title_block::LayoutError),
    /// The project's store refused a save.
    #[error(transparent)]
    Save(#[from] ecad_file::SaveError),
    /// The model refused.
    #[error(transparent)]
    Model(#[from] ModelError),
    /// One of the model's readers refused.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The agent may not run the command.
    #[error(transparent)]
    Agent(#[from] crate::agent::policy::Refusal),
    /// A rule refused, in its own words, or a command's own refusal.
    #[error(transparent)]
    Cmd(#[from] CmdError),
}

impl ProjectError {
    /// A rule's refusal in words.
    pub fn refused(why: impl Into<Cow<'static, str>>) -> Self {
        ProjectError::Cmd(CmdError::refused(why))
    }

    /// A refusal in words, of a kind that is known.
    pub fn of(kind: ErrorKind, why: impl Into<Cow<'static, str>>) -> Self {
        ProjectError::Cmd(CmdError::Of { kind, said: why.into() })
    }

    /// The input names something, a `what` (`page`), that is not there, in words.
    pub fn not_found(what: &str, why: impl Into<Cow<'static, str>>) -> Self {
        ProjectError::Cmd(CmdError::not_found(what, why))
    }

    /// What sort of failure it is.
    pub fn kind(&self) -> ErrorKind {
        match self {
            ProjectError::Busy => ErrorKind::Busy,
            ProjectError::NotAttached => ErrorKind::Failed,
            ProjectError::NoPage(_) => ErrorKind::not_found("page"),
            ProjectError::File(e) => file_kind(e),
            ProjectError::Store(e) => e.into(),
            ProjectError::Open(e) => e.into(),
            ProjectError::Format(e) => e.into(),
            ProjectError::Text(_) | ProjectError::Rev(_) => ErrorKind::NeedsValue,
            ProjectError::Layout(_) => ErrorKind::NotAllowed,
            ProjectError::Save(e) => e.into(),
            ProjectError::Model(e) => CmdError::Model(e.clone()).kind(),
            ProjectError::Parse(e) => CmdError::Parse(e.clone()).kind(),
            ProjectError::Agent(e) => e.kind(),
            ProjectError::Cmd(e) => e.kind(),
        }
    }
}

fn file_kind(e: &ProjectFileError) -> ErrorKind {
    match e {
        ProjectFileError::Path(_) => ErrorKind::NeedsValue,
        ProjectFileError::NotFound(_) | ProjectFileError::NoFileYet(_) => ErrorKind::not_found("file"),
        ProjectFileError::NoStandard(_) => ErrorKind::not_found("standard"),
        ProjectFileError::NotAProject(_) | ProjectFileError::OtherVersion { .. } | ProjectFileError::Refused(_) => ErrorKind::NotAllowed,
        ProjectFileError::Damaged(_) => ErrorKind::DamagedFile,
        ProjectFileError::Locked(_) => ErrorKind::Busy,
        ProjectFileError::ReadOnly(_) => ErrorKind::ReadOnly,
        ProjectFileError::Denied(_)
        | ProjectFileError::Replaced(_)
        | ProjectFileError::Unconfirmed(_)
        | ProjectFileError::Io(_)
        | ProjectFileError::Other(_) => ErrorKind::Failed,
    }
}

impl From<ProjectError> for CmdError {
    fn from(e: ProjectError) -> Self {
        match e {
            ProjectError::Cmd(e) => e,
            ProjectError::Model(e) => CmdError::Model(e),
            ProjectError::Parse(e) => CmdError::Parse(e),
            other => CmdError::Of { kind: other.kind(), said: other.to_string().into() },
        }
    }
}
