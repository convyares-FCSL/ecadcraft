//! The exchange folder: one folder per computer through which every project's panels go to the 3D program and their
//! drawings come back, so that a person approves it there once.
//!
//! # Semantics
//! - It is `ECADCraft/3D link` in the home folder ([`Folder::in_home`]); the program that has a home folder gives it to the
//!   app, and nothing here looks for one. It is made when needed ([`Folder::ensure`]) and never deleted.
//! - Each project has one subfolder, `<title> <the first 12 digits of the project's id>`, found again by those digits: two
//!   projects of one title have two, and a renamed project keeps the one it had. A copy of a project made with Save As is the
//!   same project here.
//! - A subfolder holds, per enclosure, `<code>.panel.json` (written here), and what the 3D program writes: `<code>.panel-drawing.json`, or
//!   `<code>.dxf` and `<code>.map.json`. Their names are [`ecad_electrical::panel::exchange_names`]'s.
//! - A panel drawing longer than [`PART_BYTES`] may come in parts: `<code>.panel-drawing.json`, `.panel-drawing.2.json` and so on. A part of
//!   exactly that length goes on in the next, and any other is the last ([`Folder::panel_drawing`]). A part missing, or one of another
//!   sending, is refused in words; half a drawing is never read.
//! - `index.json` in the root lists the panels waiting, because the 3D program's plugin cannot list a folder. It is built
//!   from the files that are there each time: a file that is damaged or belongs to another project is not in it.
//! - Every file is written beside its place and renamed into it, so a reader never sees part of one.
//!
//! This module excludes the files' own formats (`ecad_electrical::panel::{exchange, drawing_map}`) and the commands: those of
//! the underlay take paths and know no exchange folder ([`super::export`], [`super::commands`]), and an update from 3D finds its drawing here
//! ([`crate::from_3d`]).

use std::collections::BTreeSet;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ecad_electrical::CmdError;
use ecad_electrical::panel::drawing_file::{self, DrawingFile};
use ecad_electrical::panel::exchange_names::{holds, is_of, stem_of, subfolder_name};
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

const EXPORT: &str = ".panel.json";
const MAP: &str = ".map.json";
const DRAWING: &str = ".panel-drawing.json";
/// The length after which a program that cannot write a longer file cuts a panel drawing.
pub const PART_BYTES: usize = 1024 * 1024;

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

impl Folder {
    /// The exchange folder `file` lies in, when it is in `project`'s subfolder.
    pub(crate) fn of_file(file: &Path, project: ProjectId) -> Option<Folder> {
        holds(file, project).then(|| file.parent()?.parent().map(Folder::at))?
    }

    /// The subfolder `project` has, when there is one.
    fn subfolder(&self, project: ProjectId) -> Option<PathBuf> {
        let of_project = |f: &PathBuf| f.file_name().is_some_and(|n| is_of(&n.to_string_lossy(), project));
        disk::folders_in(&self.root).ok()?.into_iter().find(of_project)
    }

    /// Where `file`, once in `project`'s subfolder, is now: the subfolder may have been deleted and made again under the
    /// project's new title. `None` when `file` is still there, or the project has no subfolder.
    pub(crate) fn found_again(&self, file: &Path, project: ProjectId) -> Option<PathBuf> {
        if disk::is_file(file) {
            return None;
        }
        Some(self.subfolder(project)?.join(file.file_name()?))
    }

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
        let folder = self.subfolder(project).unwrap_or_else(|| self.root.join(subfolder_name(project, title)));
        folder.join(format!("{}{EXPORT}", stem_of(enclosure, code)))
    }

    /// The drawing that came back for `enclosure`: the DXF whose map names it, the newest if there are two (its location was
    /// renamed between them). `None` when none did.
    pub fn drawing(&self, project: ProjectId, enclosure: EnclosureId) -> Option<PathBuf> {
        let maps = disk::files_newest_first(&self.subfolder(project)?, MAP).ok()?;
        maps.into_iter().find_map(|map| {
            let bytes = disk::read_all(&map, drawing_map::MAX_BYTES as u64).ok()?;
            if drawing_map::read(&bytes).ok()?.map.enclosure != enclosure {
                return None;
            }
            let stem = map.file_name()?.to_string_lossy().strip_suffix(MAP)?.to_string();
            Some(map.with_file_name(format!("{stem}.dxf")))
        })
    }

    /// The panel drawing file 3D last sent of `enclosure`, whose location is `code`: the newest that names it (its location was renamed
    /// between two), its parts joined.
    ///
    /// # Errors
    /// None came; its parts are not all there or not of one sending; it cannot be read, or used ([`drawing_file::read`]).
    pub fn panel_drawing(&self, project: ProjectId, enclosure: EnclosureId, code: &str) -> Result<DrawingFile, CmdError> {
        let none = || CmdError::refused(format!("No drawing of {code} came from 3D yet. In SolidCraft, run Send to ECADCraft, then update again."));
        self.sent(project, enclosure, code).ok_or_else(none)?.drawing
    }

    /// The panel drawing file 3D last sent of `enclosure`, and when; `None` when none came. It reads the whole file.
    pub fn sent(&self, project: ProjectId, enclosure: EnclosureId, code: &str) -> Option<SentDrawing> {
        let files = self.subfolder(project).and_then(|f| disk::files_newest_first(&f, DRAWING).ok()).unwrap_or_default();
        let expected = format!("{}{DRAWING}", stem_of(enclosure, code));
        for first in files {
            let sent = Sent::at(&first);
            // One that does not say whose it is, is this panel's by its name.
            let named = first.file_name().is_some_and(|n| n.to_string_lossy() == expected);
            match sent.as_ref().ok().and_then(Sent::head).and_then(|h| exchange::enclosure_id(&h.enclosure.id)) {
                Some(e) if e != enclosure => {}
                None if !named => {}
                _ => return Some(SentDrawing { at: disk::modified(&first).ok().and_then(ms), drawing: sent.and_then(|s| s.read()) }),
            }
        }
        None
    }

    /// The panel drawing files of `project` as they lie there, without reading one: when nothing of it changed, none was sent since.
    pub fn drawings_now(&self, project: ProjectId) -> DrawingsNow {
        let files = self.subfolder(project).and_then(|f| disk::files_newest_first(&f, ".json").ok()).unwrap_or_default();
        let drawings = files.into_iter().filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().contains(".panel-drawing.")));
        DrawingsNow(drawings.map(|f| (disk::modified(&f).ok(), disk::len(&f).ok(), f)).collect())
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

/// A panel drawing that came from 3D.
#[derive(Debug, Clone)]
pub struct SentDrawing {
    /// When its file was written, in ms since the epoch; `None` when the disk does not say.
    pub at: Option<u64>,
    /// The drawing, or why it cannot be used.
    pub drawing: Result<DrawingFile, CmdError>,
}

/// The panel drawing files of a project with the time and the length of each ([`Folder::drawings_now`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawingsNow(Vec<(Option<SystemTime>, Option<u64>, PathBuf)>);

fn ms(t: SystemTime) -> Option<u64> {
    u64::try_from(t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_millis()).ok()
}

/// A panel drawing file as it lies in the folder.
struct Sent {
    /// Its parts, one after the other.
    bytes: Vec<u8>,
    parts: usize,
}

/// What says whose a panel drawing file is and whether it is whole.
#[derive(Deserialize)]
struct Head {
    version: u32,
    fingerprint: String,
    enclosure: HeadEnclosure,
}

#[derive(Deserialize)]
struct HeadEnclosure {
    id: String,
}

impl Sent {
    /// The file whose first part is `first`.
    fn at(first: &Path) -> Result<Sent, CmdError> {
        let unread = |e: io::Error| CmdError::refused(format!("The drawing from 3D cannot be read: {e}."));
        let stem = first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let stem = stem.strip_suffix(".json").unwrap_or(&stem);
        let (mut bytes, mut parts) = (Vec::new(), 0usize);
        loop {
            parts += 1;
            let part = if parts == 1 { first.to_path_buf() } else { first.with_file_name(format!("{stem}.{parts}.json")) };
            if parts > 1 && !disk::is_file(&part) {
                return Err(CmdError::refused(format!("The drawing from 3D is not all there: part {parts} of it is missing. {AGAIN}")));
            }
            let left = drawing_file::MAX_BYTES.saturating_sub(bytes.len());
            let read = disk::read_up_to(&part, left as u64 + 1).map_err(unread)?;
            if read.len() > left {
                return Err(CmdError::refused(format!(
                    "The drawing from 3D cannot be used: it is larger than {} MiB.",
                    drawing_file::MAX_BYTES / (1024 * 1024)
                )));
            }
            bytes.extend_from_slice(&read);
            if read.len() != PART_BYTES {
                return Ok(Sent { bytes, parts });
            }
        }
    }

    fn head(&self) -> Option<Head> {
        serde_json::from_slice(&self.bytes).ok()
    }

    /// Whether its parts are one file, so that anything else wrong with it is said as it is.
    fn is_one(&self) -> bool {
        let Some(head) = self.head() else { return false };
        head.version != drawing_file::VERSION || drawing_file::fingerprint(&self.bytes).is_ok_and(|f| f.0 == head.fingerprint)
    }

    fn read(self) -> Result<DrawingFile, CmdError> {
        drawing_file::read(&self.bytes).map_err(|e| {
            if self.parts == 1 || self.is_one() {
                return e;
            }
            CmdError::refused(format!("The {} parts of the drawing from 3D do not belong together: they are of two sendings. {AGAIN}", self.parts))
        })
    }
}

/// What to do about a drawing that is not whole.
const AGAIN: &str = "The 3D program is still writing it, or stopped before the end. Send the panel again from the 3D program, then update again.";
