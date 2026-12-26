//! What a project's files in the exchange folder are called. The folder itself, and what is in it, is the engine's
//! (`ecad_engine::underlay::exchange_folder`).
//!
//! # Semantics
//! - A project's subfolder is `<title> <the first 12 digits of the project's id>` ([`subfolder_name`]) and is found again by
//!   those digits alone ([`is_of`]).
//! - An enclosure's files share its code as their name ([`stem_of`]).
//! - A title or code that cannot be a file name on Windows is changed so that it can on every system.

use std::path::Path;

use ecad_model::naming::text::strip_hidden;
use ecad_model::{EnclosureId, ProjectId};

/// How many digits of the project's id its subfolder's name ends with.
const ID_DIGITS: usize = 12;
/// Most characters of a title or a code in a name.
const MAX_NAME: usize = 60;
/// Names Windows keeps for devices, whatever follows the first dot.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

fn digits(project: ProjectId) -> String {
    project.hex().chars().take(ID_DIGITS).collect()
}

/// Whether a folder of name `name` is `project`'s.
pub fn is_of(name: &str, project: ProjectId) -> bool {
    name.strip_suffix(digits(project).as_str()).is_some_and(|title| title.ends_with(' '))
}

/// `text` as a name every system takes: what Windows refuses becomes `-`, blanks become one space, nothing hidden, no dot or
/// space at an end, no device's name. Empty when nothing is left.
fn name_of(text: &str) -> String {
    let spaced: String =
        text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).map(|c| if "\\/:*?\"<>|".contains(c) { '-' } else { c }).collect();
    let short: String = strip_hidden(&spaced).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    let name = short.trim_matches(['.', ' ']);
    let device = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let port = device.strip_prefix("COM").or_else(|| device.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1);
    if DEVICES.contains(&device.as_str()) || port { format!("_{name}") } else { name.to_string() }
}

/// The name an enclosure's files share: its code, with part of its id when the code alone cannot be one (two such codes could
/// come out the same).
pub fn stem_of(enclosure: EnclosureId, code: &str) -> String {
    let name = name_of(code);
    if name == code { name } else { format!("{name} {}", enclosure.hex().chars().take(ID_DIGITS).collect::<String>()).trim_start().to_string() }
}

/// The name of the subfolder of `project`, titled `title`.
pub fn subfolder_name(project: ProjectId, title: &str) -> String {
    let title = name_of(title);
    format!("{} {}", if title.is_empty() { "Project" } else { title.as_str() }, digits(project))
}

/// Whether `file` lies in `project`'s subfolder of an exchange folder: only there does a drawing without its map mean that
/// the 3D program has not finished writing.
pub fn holds(file: &Path, project: ProjectId) -> bool {
    file.parent().and_then(Path::file_name).is_some_and(|n| is_of(&n.to_string_lossy(), project))
}

/// `file` of `project`'s subfolder as the project keeps it: from the home folder (`~/ECADCraft/3D link/…`, with `/`), so that
/// it names no person and holds on another computer. `None` when it does not lie there.
pub fn from_home(file: &Path, project: ProjectId, home: Option<&Path>) -> Option<String> {
    if !holds(file, project) {
        return None;
    }
    let below = file.strip_prefix(home?).ok()?;
    Some(below.components().fold("~".to_string(), |path, c| format!("{path}/{}", c.as_os_str().to_string_lossy())))
}
