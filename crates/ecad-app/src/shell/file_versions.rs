//! What is said of a project file that another ECADCraft saved, in the window's language.

use ecad_engine::ProjectFileError;
use ecad_file::disk::Updated;
use ecad_file::project::{Age, OtherVersion};
use ecad_text_macros::tr;

use crate::shell::files::OpenProjectError;

/// Why the project at `path` did not open.
pub(crate) fn why_not_open(e: &OpenProjectError, path: &str) -> String {
    let OpenProjectError::File(ProjectFileError::OtherVersion { which: Some(which), .. }) = e else { return e.to_string() };
    let OtherVersion { file, .. } = which;
    let (path, by, file) = (path.to_string(), which.saved_by(), *file);
    match which.age() {
        Age::BeforeFirst => tr!("shell.files.before_first_release", path = path, by = by, file = file).to_string(),
        Age::Newer => tr!("shell.files.from_newer", path = path, by = by, file = file).to_string(),
        Age::Older => e.to_string(),
    }
}

/// What became of an older project file that was opened.
pub(crate) fn brought_up_to_date(u: &Updated) -> String {
    let by = u.from.saved_by();
    match u.copy_name() {
        Some(copy) => tr!("shell.files.brought_up_to_date", by = by, copy = copy).to_string(),
        None => tr!("shell.files.shown_up_to_date", by = by).to_string(),
    }
}
