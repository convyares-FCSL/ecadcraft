//! The panels waiting in the exchange folder, from the list ECADCraft keeps there (`ecad.panel-index`, version 1,
//! `docs/reference/panel-exchange.md`), and where in the folder one panel's files are ([`Place`]).
//!
//! # Semantics
//! - The list is read, never the folder: SolidCraft gives a plugin no list of a folder's files.
//! - It is newest first, so the first entry is what an import with no file name takes.
//! - A list that is not there, cannot be read or holds no panel says to run Export for 3D in ECADCraft.
//!
//! Excludes: the panel exchange files themselves (`exchange`).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::entries::{GRANT, granted};
use crate::{Error, Host};

/// The list, in the root of the exchange folder.
pub const INDEX: &str = "index.json";
/// The list's `format` and the one version read.
pub const FORMAT: &str = "ecad.panel-index";
pub const VERSION: u64 = 1;
/// Largest list read when the workspace opens, in bytes: SolidCraft gives that run a small budget, and reading a longer one
/// would pass it.
pub const MAX_ON_OPENING: usize = 4608;
/// What an exchange file's name ends with; what is before it names the panel's files.
const EXPORT: &str = ".panel.json";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    format: String,
    version: u64,
    panels: Vec<Waiting>,
}

/// One panel waiting.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Waiting {
    pub project: Project,
    /// The enclosure's location (`+CP1`).
    pub designation: String,
    /// The panel exchange file from the folder's root, with `/`.
    pub file: String,
    /// When it was exported, with its offset (`2026-03-04T15:06:07+01:00`).
    pub exported: String,
    pub devices: u64,
}

/// The project a waiting panel is of.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub title: Option<String>,
}

impl Waiting {
    /// When it was exported, as the table shows it: to the minute, in the time of the computer that wrote it.
    pub fn exported_at(&self) -> String {
        let shown: String = self.exported.chars().take(16).collect();
        shown.replacen('T', " ", 1)
    }
}

/// `title` as a message or a table shows it.
pub fn project_word(title: Option<&str>) -> &str {
    title.map(str::trim).filter(|t| !t.is_empty()).unwrap_or("(no title)")
}

/// Where one panel's files are in the exchange folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// The project's subfolder, with `/`; empty for the root.
    folder: String,
    /// The name the panel's files share.
    stem: String,
}

impl Place {
    /// The place of the exchange file `file`, a path from the root.
    pub fn of(file: &str) -> Place {
        let (folder, name) = file.rsplit_once('/').unwrap_or(("", file));
        let name = name.strip_suffix(EXPORT).or_else(|| name.strip_suffix(".json")).unwrap_or(name);
        Place { folder: folder.to_string(), stem: name.to_string() }
    }

    /// The place a design keeps, as [`Place::to_json`] wrote it.
    pub fn kept(v: &Value) -> Option<Place> {
        let stem = v["name"].as_str().filter(|s| !s.is_empty())?;
        Some(Place { folder: v["folder"].as_str()?.to_string(), stem: stem.to_string() })
    }

    pub fn to_json(&self) -> Value {
        json!({"folder": self.folder, "name": self.stem})
    }

    /// The file `name` beside the panel's, from the root.
    pub fn beside(&self, name: &str) -> String {
        if self.folder.is_empty() { name.to_string() } else { format!("{}/{name}", self.folder) }
    }

    /// The panel's file ending in `ending`, from the root.
    pub fn file(&self, ending: &str) -> String {
        if self.folder.is_empty() { format!("{}{ending}", self.stem) } else { format!("{}/{}{ending}", self.folder, self.stem) }
    }
}

/// What the list holds: `Ok(Err(why))` when there is no list to be had, in words for the person. `opening` is the run on opening the
/// workspace, whose budget is too small for a long list and for finding out what is wrong with one.
///
/// # Errors
/// The folder is not approved, or whatever else SolidCraft refuses.
fn listed(host: &mut dyn Host, opening: bool) -> Result<Result<Vec<Waiting>, String>, Error> {
    let bytes = match host.read_file(GRANT, INDEX) {
        Err(Error::Invalid { .. }) => return Ok(Err("No panel is waiting: run Export for 3D in ECADCraft".into())),
        read => granted(read, Some("give the exchange file's content to the entry `import-text` as `exchange`"))?,
    };
    if opening && bytes.len() > MAX_ON_OPENING {
        return Ok(Err("Many panels are waiting: press Refresh to list them".into()));
    }
    Ok(match serde_json::from_slice::<Index>(&bytes) {
        Ok(x) if x.format == FORMAT && x.version == VERSION && x.panels.is_empty() => {
            Err("No panel is waiting: run Export for 3D in ECADCraft".into())
        }
        Ok(x) if x.format == FORMAT && x.version == VERSION => Ok(x.panels),
        _ if opening => Err("The list of panels waiting cannot be read: press Refresh to see why".into()),
        _ => Err(unread(&bytes).into()),
    })
}

/// Why a list is not one the plugin reads.
fn unread(bytes: &[u8]) -> &'static str {
    let v: Value = serde_json::from_slice(bytes).unwrap_or_default();
    if v["format"] == FORMAT && v["version"].is_u64() && v["version"] != VERSION {
        "The list of panels waiting was written for another version of ECAD Panel: install the one that belongs to your ECADCraft"
    } else {
        "The list of panels waiting is damaged: run Export for 3D in ECADCraft, which writes it again"
    }
}

/// The panels waiting, newest first, or in words why there is none.
///
/// # Errors
/// As [`listed`].
pub fn panels(host: &mut dyn Host) -> Result<Result<Vec<Waiting>, String>, Error> {
    listed(host, false)
}

/// `refresh`: list the panels waiting in the plugin's panel. SolidCraft runs it on opening the workspace too, naming the
/// workspace, and then a long list waits for the button.
///
/// # Errors
/// As [`listed`].
pub fn refresh(host: &mut dyn Host, params: &Value) -> Result<Value, Error> {
    let opening = params["workspace"].is_string();
    let (panels, said) = match listed(host, opening)? {
        Ok(panels) => {
            let n = panels.len();
            (panels, format!("{n} {} waiting. Pick one, then press Import selected.", if n == 1 { "panel is" } else { "panels are" }))
        }
        Err(why) => (Vec::new(), format!("{why}.")),
    };
    host.show(&crate::panel_lines(&said, crate::PANEL_LINE_CHARS), &panels);
    if opening {
        // Nobody reads that run's reply.
        return Ok(json!({"said": said}));
    }
    let rows: Vec<Value> = panels
        .iter()
        .map(|p| json!({"project": project_word(p.project.title.as_deref()), "panel": p.designation, "devices": p.devices, "exported": p.exported_at(), "file": p.file}))
        .collect();
    Ok(json!({"panels": rows, "said": said}))
}
