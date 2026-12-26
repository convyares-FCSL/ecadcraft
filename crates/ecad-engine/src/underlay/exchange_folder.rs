//! The exchange folder: one folder per computer through which every project's panels go to the 3D program and their
//! drawings come back, so that a person approves it there once.
//!
//! # Semantics
//! - It is `ECADCraft/3D link` in the home folder ([`Folder::in_home`]); the program that has a home folder gives it to the
//!   app, and nothing here looks for one. It is made when needed ([`Folder::ensure`]) and never deleted.
//! - Each project has one subfolder, `<title> <the first 12 digits of the project's id>`, found again by those digits: two
//!   projects of one title have two, and a renamed project keeps the one it had. A copy of a project made with Save As is the
//!   same project here.
//! - A subfolder holds, per enclosure, `<code>.panel.json` (written here), and `<code>.dxf` and `<code>.map.json` (written
//!   by the 3D program). A title or code that cannot be a file name on Windows is changed so that it can on every system.
//! - `index.json` in the root lists the panels waiting, because the 3D program's plugin cannot list a folder. It is built
//!   from the files that are there each time: a file that is damaged or belongs to another project is not in it.
//! - Every file is written beside its place and renamed into it, so a reader never sees part of one.
//!
//! This module excludes the files' own formats (`ecad_electrical::panel::{exchange, drawing_map}`) and the commands, which take
//! paths and know no exchange folder ([`super::export`], [`super::commands`]).

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ecad_electrical::panel::{drawing_map, exchange};
use ecad_model::{EnclosureId, ProjectId};
use ecad_store::disk;
use serde::{Deserialize, Serialize};

/// Its folders under the home folder.
pub const IN_HOME: [&str; 2] = ["ECADCraft", "3D link"];
/// The list of the panels waiting, in the root.
pub const INDEX: &str = "index.json";
/// The `format` word and the version of the list.
pub const INDEX_FORMAT: &str = "ecad.panel-index";
pub const INDEX_VERSION: u32 = 1;
/// Most panels the list holds, the newest: the plugin reads it in a run with a limit.
pub const MAX_LISTED: usize = 200;

/// How many digits of the project's id its subfolder's name ends with.
const ID_DIGITS: usize = 12;
/// Most characters of a title or a code in a name.
const MAX_NAME: usize = 60;
const EXPORT: &str = ".panel.json";
const MAP: &str = ".map.json";
/// Names Windows keeps for devices, whatever follows the first dot.
const DEVICES: [&str; 6] = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"];

/// The exchange folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    root: PathBuf,
}

/// The list of the panels waiting, newest first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub format: String,
    pub version: u32,
    pub panels: Vec<Waiting>,
}

/// One panel waiting in the exchange folder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waiting {
    pub project: IndexProject,
    /// The enclosure's location (`+CP1`).
    pub designation: String,
    /// The panel exchange file from the root, with `/`.
    pub file: String,
    /// When it was exported: this computer's time with its offset (`2026-03-04T15:06:07+01:00`).
    pub exported: String,
    /// How many devices it holds.
    pub devices: usize,
}

/// The project of a [`Waiting`] panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexProject {
    /// `prj-` and its 32 hex digits.
    pub id: String,
    /// The project's title when the panel was exported; `null` when it had none.
    pub title: Option<String>,
}

fn digits(project: ProjectId) -> String {
    project.hex().chars().take(ID_DIGITS).collect()
}

/// Whether a folder of name `name` is `project`'s.
fn is_of(name: &str, project: ProjectId) -> bool {
    name.strip_suffix(digits(project).as_str()).is_some_and(|title| title.ends_with(' '))
}

/// `text` as a name every system takes: what Windows refuses becomes `-`, blanks become one space, nothing hidden, no dot or
/// space at an end, no device's name. Empty when nothing is left.
fn name_of(text: &str) -> String {
    let hidden = |c: char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}');
    let shown: String = text
        .chars()
        .filter(|c| !hidden(*c))
        .map(|c| if c.is_whitespace() { ' ' } else { c })
        .map(|c| if c.is_control() || "\\/:*?\"<>|".contains(c) { '-' } else { c })
        .collect();
    let short: String = shown.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_NAME).collect();
    let name = short.trim_matches(['.', ' ']);
    let device = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let port = device.strip_prefix("COM").or_else(|| device.strip_prefix("LPT")).is_some_and(|n| n.chars().count() == 1);
    if DEVICES.contains(&device.as_str()) || port { format!("_{name}") } else { name.to_string() }
}

/// The name an enclosure's files share: its code, with part of its id when the code alone cannot be one (two such codes could
/// come out the same).
fn stem_of(enclosure: EnclosureId, code: &str) -> String {
    let name = name_of(code);
    if name == code { name } else { format!("{name} {}", enclosure.hex().chars().take(ID_DIGITS).collect::<String>()).trim_start().to_string() }
}

/// The subfolder of `project` in `root`, when there is one.
fn subfolder_in(root: &Path, project: ProjectId) -> Option<PathBuf> {
    let of_project = |f: &PathBuf| f.file_name().is_some_and(|n| is_of(&n.to_string_lossy(), project));
    disk::folders_in(root).ok()?.into_iter().find(of_project)
}

/// Whether `file` lies in `project`'s subfolder of an exchange folder: only there does a drawing without its map mean that
/// the 3D program has not finished writing.
pub(crate) fn holds(file: &Path, project: ProjectId) -> bool {
    file.parent().and_then(Path::file_name).is_some_and(|n| is_of(&n.to_string_lossy(), project))
}

/// Where `file`, once in `project`'s subfolder, is now: the subfolder may have been deleted and made again under the
/// project's new title.
pub(crate) fn found_again(file: PathBuf, project: ProjectId) -> PathBuf {
    if !holds(&file, project) || disk::is_file(&file) {
        return file;
    }
    let now = || Some(subfolder_in(file.parent()?.parent()?, project)?.join(file.file_name()?));
    now().unwrap_or(file)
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

impl Folder {
    /// The exchange folder at `root`.
    pub fn at(root: impl Into<PathBuf>) -> Folder {
        Folder { root: root.into() }
    }

    /// The exchange folder of the person whose home folder is `home`.
    pub fn in_home(home: &Path) -> Folder {
        Folder { root: IN_HOME.iter().fold(home.to_path_buf(), |p, f| p.join(f)) }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Make the folder if it is not there and its list from the files in it.
    ///
    /// # Errors
    /// The folder or the list cannot be written.
    pub fn ensure(&self) -> io::Result<()> {
        disk::create_dir_all(&self.root)?;
        self.write_index().map(drop)
    }

    /// Where the panel exchange file of `enclosure` goes: in the subfolder the project has, else in one named for `title`.
    pub fn export_path(&self, project: ProjectId, title: &str, enclosure: EnclosureId, code: &str) -> PathBuf {
        let folder = subfolder_in(&self.root, project).unwrap_or_else(|| {
            let title = name_of(title);
            let title = if title.is_empty() { "Project" } else { title.as_str() };
            self.root.join(format!("{title} {}", digits(project)))
        });
        folder.join(format!("{}{EXPORT}", stem_of(enclosure, code)))
    }

    /// The drawing that came back for `enclosure`: the DXF whose map names it, the newest if there are two (its location was
    /// renamed between them). `None` when none did.
    pub fn drawing(&self, project: ProjectId, enclosure: EnclosureId) -> Option<PathBuf> {
        let maps = disk::files_newest_first(&subfolder_in(&self.root, project)?, MAP).ok()?;
        maps.into_iter().find_map(|map| {
            let bytes = disk::read_all(&map, drawing_map::MAX_BYTES as u64).ok()?;
            if drawing_map::read(&bytes).ok()?.map.enclosure != enclosure {
                return None;
            }
            let stem = map.file_name()?.to_string_lossy().strip_suffix(MAP)?.to_string();
            Some(map.with_file_name(format!("{stem}.dxf")))
        })
    }

    /// Where the drawing of `enclosure` is expected when none came back yet, for the words that say so.
    pub fn expected_drawing(&self, project: ProjectId, title: &str, enclosure: EnclosureId, code: &str) -> PathBuf {
        self.export_path(project, title, enclosure, code).with_file_name(format!("{}.dxf", stem_of(enclosure, code)))
    }

    /// The panels waiting, from the files that are there: newest first, one per enclosure of a project, at most [`MAX_LISTED`].
    pub fn waiting(&self) -> Vec<Waiting> {
        let mut found: Vec<(SystemTime, Waiting, String)> = Vec::new();
        for folder in disk::folders_in(&self.root).unwrap_or_default() {
            let Some(name) = folder.file_name().map(|n| n.to_string_lossy().into_owned()) else { continue };
            for file in disk::files_newest_first(&folder, EXPORT).unwrap_or_default() {
                let Some(at) = disk::modified(&file).ok() else { continue };
                let Some(x) = disk::read_all(&file, exchange::MAX_BYTES as u64).ok().and_then(|b| exchange::read(&b).ok()) else { continue };
                if !exchange::project_id(&x.project.id).is_some_and(|p| is_of(&name, p)) {
                    continue;
                }
                let Some(file) = file.file_name().map(|n| format!("{name}/{}", n.to_string_lossy())) else { continue };
                let exported = chrono::DateTime::<chrono::Local>::from(at).to_rfc3339_opts(chrono::SecondsFormat::Secs, false);
                let project = IndexProject { id: x.project.id, title: x.project.name };
                let waiting = Waiting { project, designation: x.enclosure.location.designation, file, exported, devices: x.devices.len() };
                found.push((at, waiting, x.enclosure.id));
            }
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.file.cmp(&b.1.file)));
        let mut seen = BTreeSet::new();
        found.retain(|(_, w, enclosure)| seen.insert((w.project.id.clone(), enclosure.clone())));
        found.into_iter().map(|(_, w, _)| w).take(MAX_LISTED).collect()
    }

    /// Write the list of the panels waiting; how many it holds.
    ///
    /// # Errors
    /// It cannot be written; the one before is then still there, whole.
    pub fn write_index(&self) -> io::Result<usize> {
        let index = Index { format: INDEX_FORMAT.into(), version: INDEX_VERSION, panels: self.waiting() };
        let text = serde_json::to_vec_pretty(&index).map_err(io::Error::other)?;
        disk::write_replacing(&self.root.join(INDEX), &text)?;
        Ok(index.panels.len())
    }
}
