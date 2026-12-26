//! The panels waiting in the exchange folder, from the list ECADCraft keeps there (`ecad.panel-index`, version 1,
//! `docs/reference/panel-exchange.md`), and where in the folder one panel's files are ([`Place`]).
//!
//! # Semantics
//! - The list is read, never the folder: SolidCraft gives a plugin no list of a folder's files.
//! - It is newest first, so the first entry is what an import with no file name takes.
//! - While the design holds no panel, the plugin's own list shows the panels waiting instead of the devices.
//! - A list that is not there or holds no panel names the folder looked in, as it may not be the one ECADCraft writes to.
//!
//! Excludes: the panel exchange files themselves (`exchange`).

use serde::Deserialize;
use serde_json::{Value, json};

use crate::entries::{GRANT, count, granted};
use crate::links::Row;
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
/// What the id of a panel's row starts with; its file follows.
const PANEL_ROW: &str = "panel:";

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

/// What to do about a wrong folder: SolidCraft keeps the one approved first when the plugin is only installed over.
pub(crate) const REINSTALL: &str =
    "in SolidCraft's Plugins, Remove ECAD Panel first, then Install it and approve that folder, then restart SolidCraft";

/// The approved folder's path, for a message, or its name in the approval when SolidCraft does not say it.
pub(crate) fn approved_folder(host: &mut dyn Host) -> String {
    // Only its reply's `folder` is of use: the command lists the lock files in it.
    let listed = host.run("file.locks", &json!({"folder": format!("grant:{GRANT}/")}));
    let path = listed.ok().and_then(|r| r["folder"].as_str().map(str::to_string));
    path.unwrap_or_else(|| format!("approved as `{GRANT}`"))
}

/// Why no panel can be listed.
pub(crate) struct NoList {
    /// In whole sentences but for the last full stop.
    pub(crate) why: String,
    /// The lines of the panel.
    brief: [&'static str; 2],
}

impl NoList {
    fn new(why: impl Into<String>, brief: [&'static str; 2]) -> NoList {
        NoList { why: why.into(), brief }
    }
}

/// That no panel is waiting, and where that was looked up. SolidCraft does not say it to the run on opening the workspace, which may only read.
fn none_waiting(host: &mut dyn Host, opening: bool) -> NoList {
    const NONE: &str = "No panel is waiting";
    if opening {
        return NoList::new("No panel is waiting: press Refresh to see which folder was looked in", [NONE, "Press Refresh to see why"]);
    }
    // Asking for the folder ends the run when the `file` commands are not approved, and then this is what says why.
    host.note("no panel is waiting in the approved folder");
    let folder = approved_folder(host);
    let why = format!(
        "No panel is waiting in {folder}. That must be the folder ECADCraft shows under Panels > 3D. If it is, press Export for 3D there. If it is not: {REINSTALL}"
    );
    NoList::new(why, [NONE, "Press Export for 3D in ECAD"])
}

/// What the list holds: `Ok(Err(_))` when there is no list to be had. `opening` is the run on opening the
/// workspace, whose budget is too small for a long list and for finding out what is wrong with one.
///
/// # Errors
/// The folder is not approved, or whatever else SolidCraft refuses.
fn listed(host: &mut dyn Host, opening: bool) -> Result<Result<Vec<Waiting>, NoList>, Error> {
    let bytes = match host.read_file(GRANT, INDEX) {
        Err(Error::Invalid { .. }) => return Ok(Err(none_waiting(host, opening))),
        read => granted(read, Some("give the exchange file's content to the entry `import-text` as `exchange`"))?,
    };
    if opening && bytes.len() > MAX_ON_OPENING {
        return Ok(Err(NoList::new(
            "Many panels are waiting: press Refresh to list them",
            ["Many panels are waiting", "Press Refresh to list them"],
        )));
    }
    Ok(match serde_json::from_slice::<Index>(&bytes) {
        Ok(x) if x.format == FORMAT && x.version == VERSION && x.panels.is_empty() => Err(none_waiting(host, opening)),
        Ok(x) if x.format == FORMAT && x.version == VERSION => Ok(x.panels),
        _ if opening => Err(NoList::new("The list of panels waiting cannot be read: press Refresh to see why", [UNREAD, "Press Refresh to see why"])),
        _ => Err(unread(&bytes)),
    })
}

const UNREAD: &str = "The list cannot be read";

/// Why a list is not one the plugin reads.
fn unread(bytes: &[u8]) -> NoList {
    let v: Value = serde_json::from_slice(bytes).unwrap_or_default();
    if v["format"] == FORMAT && v["version"].is_u64() && v["version"] != VERSION {
        let why = "The list of panels waiting was written for another version of ECAD Panel: install the one that belongs to your ECADCraft";
        NoList::new(why, [UNREAD, "Another ECAD Panel is needed"])
    } else {
        let why = "The list of panels waiting is damaged: press Export for 3D in ECADCraft, which writes it again";
        NoList::new(why, [UNREAD, "Press Export for 3D in ECAD"])
    }
}

/// The panels waiting, newest first, or why there is none.
///
/// # Errors
/// As [`listed`].
pub(crate) fn panels(host: &mut dyn Host) -> Result<Result<Vec<Waiting>, NoList>, Error> {
    listed(host, false)
}

/// The file of the panel whose row in the list is `row`.
pub(crate) fn file_of(row: &str) -> Option<&str> {
    row.strip_prefix(PANEL_ROW)
}

/// Fill the panel, in a design that holds none, with the panels waiting.
///
/// # Errors
/// As [`listed`].
pub(crate) fn show(host: &mut dyn Host, opening: bool) -> Result<Value, Error> {
    let (panels, said, brief) = match listed(host, opening)? {
        Ok(panels) => {
            let (said, brief) = match panels.len() {
                1 => (
                    "1 panel is waiting. Press Import to bring its devices into this design.".to_string(),
                    ["1 panel is waiting", "Press Import"].map(String::from),
                ),
                n => (
                    format!("{n} panels are waiting. Click one, then press Import."),
                    [format!("{n} panels are waiting"), "Click one, press Import".into()],
                ),
            };
            (panels, said, brief)
        }
        Err(none) => (Vec::new(), format!("{}.", none.why), none.brief.map(String::from)),
    };
    let rows: Vec<Row> = (panels.iter())
        .map(|p| Row {
            id: format!("{PANEL_ROW}{}", p.file),
            tag: p.designation.clone(),
            part_number: project_word(p.project.title.as_deref()).to_string(),
            part: count(usize::try_from(p.devices).unwrap_or(usize::MAX), "device", "devices"),
        })
        .collect();
    host.show(&crate::panel_lines(&brief.each_ref().map(String::as_str)), &rows);
    if opening {
        // Nobody reads that run's reply.
        return Ok(json!({}));
    }
    let waiting: Vec<Value> = panels
        .iter()
        .map(|p| json!({"project": project_word(p.project.title.as_deref()), "panel": p.designation, "devices": p.devices, "exported": p.exported_at(), "file": p.file}))
        .collect();
    Ok(json!({"panels": waiting, "said": said}))
}
