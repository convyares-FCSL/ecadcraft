//! ECAD's panel plugin for SolidCraft: builds an enclosure in 3D from ECAD's panel exchange file, then draws it
//! back as a sheet's DXF and its drawing map, which ECAD places as an underlay page.
//!
//! The plugin is a SolidCraft command plugin (`craft:plugin@0.2.0`, world `panel-plugin`) with two entries:
//! - `import`: reads a `*.panel.json` (as text, or from the approved folder) and makes the enclosure, the plate,
//!   the door, the rails and trunking and one box per device, named by tag and carrying `ecad.device`.
//! - `drawing`: keeps a sheet with the plate and door views (`page`), as plain shapes (`outline`) or in full detail,
//!   projects each device's box to an outline on the face it stands on now, and writes `<name>.dxf` and
//!   `<name>.map.json` (and returns the map, and the DXF on request).
//!
//! `import-text` is `import` for agents, and `open-import` and `open-drawing` are the workspace's buttons, which open the two
//! forms. What `import` and `drawing` say when they are done is shown to the person as well as returned ([`Host::say`]).
//!
//! The entries run SolidCraft's commands through [`Host`], so everything but the WebAssembly glue (`bindings`, `guest`)
//! builds and tests natively. The contract with ECAD is the two JSON formats only
//! (`docs/reference/panel-exchange.md`); no ECAD crate is a dependency.
//!
//! Excludes: anything ECAD does (exporting, placing the underlay, telling it is out of date) and cut-outs in 3D.

mod design;
pub mod drawing_map;
pub mod dxf_tags;
pub mod entries;
pub mod exchange;
pub mod layout;
mod outline;
mod page;
pub mod projection;
pub mod standing;
pub mod waiting;

// The only `unsafe` in the plugin: the Component Model glue wit-bindgen generates, alone in its module, which
// allows it itself (`cargo xtask layers` refuses an allowance anywhere else).
#[cfg(target_arch = "wasm32")]
mod bindings;
#[cfg(target_arch = "wasm32")]
mod guest;

use serde_json::Value;

/// A failure, as SolidCraft's plugin interface names its kinds; the text is what the person reads.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Input that is broken: the field and why.
    Invalid { field: String, reason: String },
    /// Valid input this plugin does not handle.
    Unsupported(String),
    /// A SolidCraft command failed.
    Command { command: String, reason: String },
    /// SolidCraft refused a command or a file: a grant is missing.
    Permission(String),
    /// A budget ran out.
    Limit(String),
    /// The person stopped the run.
    Cancelled,
    /// Anything else the host reported.
    Other(String),
}

impl Error {
    pub fn invalid(field: &str, reason: impl Into<String>) -> Error {
        Error::Invalid { field: field.into(), reason: reason.into() }
    }

    pub fn command(command: &str, reason: impl Into<String>) -> Error {
        Error::Command { command: command.into(), reason: reason.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Invalid { field, reason } => write!(f, "{field}: {reason}"),
            Error::Unsupported(s) | Error::Permission(s) | Error::Limit(s) | Error::Other(s) => f.write_str(s),
            Error::Command { command, reason } => write!(f, "{command}: {reason}"),
            Error::Cancelled => f.write_str("cancelled"),
        }
    }
}

/// What the plugin needs from SolidCraft: its commands, the approved folder, progress and cancelling.
pub trait Host {
    /// Run one SolidCraft command and return its reply.
    fn run(&mut self, command: &str, args: &Value) -> Result<Value, Error>;
    /// Read a file from the folder approved as `grant`.
    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error>;
    /// Write a file into the folder approved as `grant`; it appears only if the whole run succeeds.
    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error>;
    /// Report progress, 0 to 1.
    fn progress(&mut self, fraction: f32, message: &str);
    /// Show the person what a run did, in its finish message.
    fn say(&mut self, message: &str);
    /// Fill the plugin's panel: the last result as `lines` and the table of the panels waiting.
    fn show(&mut self, lines: &[String], waiting: &[waiting::Waiting]);
    /// Note a cause that SolidCraft adds to the error when it stops the run itself.
    fn note(&mut self, cause: &str);
    /// Open the form of `entry` in SolidCraft's window, as it opens from the Plugins menu.
    fn open_form(&mut self, entry: &str) -> Result<(), Error>;
    /// Whether the person asked to stop.
    fn cancelled(&mut self) -> bool;
}

/// The plugin's manifest, which declares its panel and its workspace.
pub const MANIFEST: &str = include_str!("../../package/plugin.json");

/// The manifest's `runtime.ui`, which SolidCraft asks the plugin to give again on every run. Only that part is parsed: the whole
/// manifest would take most of the budget of the run on opening the workspace. `null` if it is not found, which SolidCraft refuses.
pub fn manifest_ui() -> Value {
    let key = "\"ui\": {";
    let part = MANIFEST.find(key).and_then(|at| MANIFEST.get(at + key.len() - 1..)).unwrap_or_default();
    serde_json::Deserializer::from_str(part).into_iter().next().and_then(Result::ok).unwrap_or_default()
}

/// Most characters on one line of the plugin's panel, which draws each in one row and does not wrap it.
const PANEL_LINE_CHARS: usize = 44;

/// `message` as lines for the plugin's panel: a new one after each `;`, broken between words.
fn panel_lines(message: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in message.split_inclusive("; ") {
        let mut line = String::new();
        for word in part.split_whitespace() {
            if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > PANEL_LINE_CHARS {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines
}

/// Run entry `entry` with its JSON parameters.
///
/// # Errors
/// `invalid-input` for an unknown entry or bad parameters; whatever the entry refuses, in words.
pub fn execute(host: &mut dyn Host, entry: &str, params: &str) -> Result<String, Error> {
    let params: Value = if params.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(params).map_err(|e| Error::invalid("params", e.to_string()))?
    };
    let reply = match entry {
        "import" | "import-text" => entries::import(host, &params)?,
        "import-selected" => entries::import_selected(host, &params)?,
        "refresh" => waiting::refresh(host, &params)?,
        "drawing" => entries::drawing(host, &params)?,
        "open-import" | "open-drawing" => {
            host.open_form(entry.trim_start_matches("open-"))?;
            Value::Object(Default::default())
        }
        _ => return Err(Error::invalid("entry", format!("there is no entry `{entry}`; the entries are import, import-text, drawing and refresh"))),
    };
    if let Some(message) = reply["message"].as_str() {
        host.say(message);
        // Filling the panel takes out what it showed, so the table is filled again. A run that did without the folder may do
        // without its approval, and SolidCraft ends a run that asks for a file with none.
        let used_folder = match entry {
            "import" | "import-text" => params["exchange"].is_null(),
            "drawing" => params["files"] != false,
            _ => true,
        };
        let waiting = if used_folder { waiting::panels(host)?.unwrap_or_default() } else { Vec::new() };
        host.show(&panel_lines(message), &waiting);
    }
    Ok(reply.to_string())
}
