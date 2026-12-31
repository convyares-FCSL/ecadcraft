//! The sample projects that lie in a folder of the program: listed, opened to look round, and used as the start of a
//! person's own project.
//!
//! # Semantics
//! - The folder's [`LIST`] names each sample's file and what it is called: a sample is added with its file and its entry.
//! - **Open** ([`open`]) reads the sample and never writes: no lock and no journal beside it, and every change is refused
//!   ([`REFUSAL`]).
//! - **Use** makes a project of one's own from it, as from any other project ([`crate::template`]).

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::cables::views::Settings;
use crate::project::Opening;
use crate::{Project, ProjectFileError};

/// The file in the samples' folder that lists them.
pub const LIST: &str = "samples.json";
/// The list's `format`.
const FORMAT: &str = "ecad-samples/1";
/// The largest list read.
const MAX_LIST: u64 = 256 * 1024;

/// Said to every change of a sample open to look at.
pub const REFUSAL: &str = "This is a sample, open to look at only, so nothing was changed. Use this sample makes a project of your own from it.";
/// Why a sample open to look at is read-only.
pub(crate) const WHY: &str = "it is a sample, open to look at only";

/// One sample, as the list names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub path: PathBuf,
    pub name: String,
    /// What it holds, in a sentence.
    pub about: String,
}

#[derive(Deserialize)]
struct List {
    format: String,
    samples: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    file: String,
    name: String,
    #[serde(default)]
    about: String,
}

/// Why the list of samples was not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ListError {
    #[error("The list of samples {} cannot be read: {why}", .path.display())]
    Unreadable { path: PathBuf, why: String },
    #[error("The list of samples {} has the format {found}, not {FORMAT}", .path.display())]
    Format { path: PathBuf, found: String },
}

/// The samples in `folder`, in the list's order: none without a list. An entry whose file is not there, or is not in the
/// folder itself, is left out.
///
/// # Errors
/// The list is there and cannot be read.
pub fn list(folder: &Path) -> Result<Vec<Sample>, ListError> {
    let at = folder.join(LIST);
    let unreadable = |why: String| ListError::Unreadable { path: at.clone(), why };
    let bytes = match ecad_store::disk::read_all(&at, MAX_LIST) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unreadable(e.to_string())),
    };
    let list: List = serde_json::from_slice(&bytes).map_err(|e| unreadable(e.to_string()))?;
    if list.format != FORMAT {
        return Err(ListError::Format { path: at, found: list.format });
    }
    let in_folder = |file: &str| Path::new(file).file_name().is_some_and(|n| n == file);
    let there = |e: Entry| Some(Sample { path: folder.join(&e.file), name: e.name, about: e.about }).filter(|s| ecad_store::disk::is_file(&s.path));
    Ok(list.samples.into_iter().filter(|e| in_folder(&e.file)).filter_map(there).collect())
}

/// Read the sample at `path` to look round in ([`Project::read_file`]).
///
/// # Errors
/// As [`Project::read_file`].
pub fn open(path: &str, seed: u64) -> Result<Opening, ProjectFileError> {
    let mut opening = Project::read_file(path, seed, Settings::none(), true)?;
    opening.as_sample()?;
    Ok(opening)
}
