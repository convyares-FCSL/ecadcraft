//! ECAD's panel plugin for SolidCraft: brings the data of an ECAD panel into a design of the finished cabinet, takes from the person
//! which part is which device, and sends the panel back as it stands in 3D, from which ECAD lays its panel out.
//!
//! The plugin is a SolidCraft command plugin (`craft:plugin@0.2.0`, world `ecad-panel`). Its entries:
//! - `import` reads a `*.panel.json` from the approved folder and keeps its data in the design (`entries`, `record`). It draws nothing.
//!   `import-picked` is the ribbon's button, and `import-text` is for agents.
//! - `assign`, `unassign` and `assign-by-name` say which part the mounting plate, the door, the enclosure and each device is;
//!   `detailed` and `outline` choose how `send` draws one (`links`). `goto` shows it (`go`), `refresh` lists them all again.
//! - `make-box` makes a device with no part a box, the only shape the plugin makes (`boxes`).
//! - `send` writes `<name>.panel-drawing.json`, which says where each part stands now and holds a view of each (`send`,
//!   `panel_drawing`). `send-with` is the same with its questions answered. ECAD's `panelfrom3d` takes this file.
//! - `open` is run by SolidCraft when the workspace opens.
//!
//! What an entry says when it is done is shown to the person whole in SolidCraft's notice and in the panel Messages ([`Host::say`]) as
//! well as returned. That panel is closed until `messages` opens it, and the status line under the list (`list`) has what must be seen at once.
//!
//! SolidCraft runs an entry straight from a ribbon button only when it has no parameters, so those take the row clicked last and what is
//! selected in 3D (`pick`). An agent does the same: `goto`, `select.set` and the button's entry.
//!
//! The entries run SolidCraft's commands through [`Host`], so everything but the WebAssembly glue (`bindings`, `guest`)
//! builds and tests natively. The contract with ECAD is the JSON formats only
//! (`docs/reference/panel-exchange.md`, `docs/reference/panel-drawing.md`); no ECAD crate is a dependency.
//!
//! Excludes: anything ECAD does (exporting, laying the panel out from the file).

pub mod block;
mod boxes;
mod design;
mod door;
pub mod entries;
pub mod exchange;
pub mod facing;
mod go;
mod kept;
pub mod links;
pub mod list;
pub mod panel_drawing;
pub mod panels;
pub mod part_view;
mod pick;
pub mod picture;
mod record;
mod role;
pub mod scan;
mod send;
pub mod shape;
pub mod silhouette;
pub mod standing;
mod stood;
mod studio;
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
    /// Run one SolidCraft command and return its reply as text, for a reply too long to take apart whole.
    fn run_text(&mut self, command: &str, args: &Value) -> Result<String, Error> {
        self.run(command, args).map(|v| v.to_string())
    }
    /// Read a file from the folder approved as `grant`.
    fn read_file(&mut self, grant: &str, path: &str) -> Result<Vec<u8>, Error>;
    /// Write a file into the folder approved as `grant`; it appears only if the whole run succeeds.
    fn write_file(&mut self, grant: &str, path: &str, data: &[u8]) -> Result<(), Error>;
    /// Read at most `len` bytes, 1 MiB at most, from `offset` of a file in the folder the parameter `field` names.
    fn read_piece(&mut self, field: &str, path: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error>;
    /// Write `data`, at most 1 MiB, as the plugin's file `name` in the design, or add it to its end.
    fn put_blob(&mut self, name: &str, data: &[u8], append: bool) -> Result<(), Error>;
    /// Read at most `len` bytes, 1 MiB at most, from `offset` of the plugin's file `name` in the design.
    fn get_blob(&mut self, name: &str, offset: u64, len: u32) -> Result<Vec<u8>, Error>;
    /// Report progress, 0 to 1.
    fn progress(&mut self, fraction: f32, message: &str);
    /// Show the person what a run did, in its finish message and in the panel Messages, open or not.
    fn say(&mut self, message: &str);
    /// Fill the plugin's list, with `status` under it.
    fn show(&mut self, status: &str, rows: &[list::Row]);
    /// Put `status` under the list and leave the list as it is.
    fn show_status(&mut self, status: &str);
    /// Open the panel with the list, also when the person closed it.
    fn open_list(&mut self) -> Result<(), Error>;
    /// Close both panels.
    fn close_panels(&mut self) -> Result<(), Error>;
    /// Open the panel Messages with `message` in it.
    fn open_messages(&mut self, message: &str) -> Result<(), Error>;
    /// Keep `value` in the plugin's own settings of this user, for the design that is open.
    fn remember(&mut self, value: &Value) -> Result<(), Error>;
    /// What [`Host::remember`] kept last, when it was for the design that is open.
    fn remembered(&mut self) -> Result<Option<Value>, Error>;
    /// Note a cause that SolidCraft adds to the error when it stops the run itself.
    fn note(&mut self, cause: &str);
    /// Open the form of `entry` in SolidCraft's window, filled in with `values`.
    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error>;
    /// Whether the person asked to stop.
    fn cancelled(&mut self) -> bool;
}

/// The plugin's manifest.
pub const MANIFEST: &str = include_str!("../../package/plugin.json");

/// Most characters on one line of the panel Messages, which lies along the bottom of the window, as a table does not wrap.
pub const LINE_CHARS: usize = 100;

/// `message` as lines for the panel Messages, broken between words.
pub fn message_lines(message: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut line = String::new();
    for word in message.split_whitespace() {
        let mut rest = word;
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > LINE_CHARS {
            lines.push(std::mem::take(&mut line));
        }
        // A path has no spaces to break at.
        while let Some((at, _)) = rest.char_indices().nth(LINE_CHARS).filter(|_| line.is_empty()) {
            let (first, after) = rest.split_at(at);
            lines.push(first.to_string());
            rest = after;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(rest);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Say `message` to the person and keep it for the panel Messages.
fn say(host: &mut dyn Host, message: &str) -> Result<(), Error> {
    host.say(message);
    pick::change(host, |k| k.said = message.to_string())
}

/// `messages`: open the panel Messages with what the last run said.
fn messages(host: &mut dyn Host) -> Result<Value, Error> {
    let said = pick::kept(host)?.said;
    host.open_messages(&said)?;
    Ok(serde_json::json!({"last": said}))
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
        "import-picked" => entries::import_picked(host)?,
        "open" => links::open(host)?,
        "leave" => {
            host.close_panels()?;
            serde_json::json!({})
        }
        "refresh" => links::show(host)?,
        "messages" => messages(host)?,
        "goto" => go::goto(host, &params)?,
        "assign" => links::assign(host)?,
        "unassign" => links::unassign(host)?,
        "assign-by-name" => links::assign_by_name(host)?,
        "make-box" => boxes::make_box(host)?,
        "send" | "send-with" => send::send(host, &params)?,
        "detailed" | "outline" => links::draw_as(host, entry)?,
        _ => {
            return Err(Error::invalid(
                "entry",
                format!(
                    "there is no entry `{entry}`; the entries are import, import-text, refresh, assign, unassign, assign-by-name, make-box, goto, detailed, outline, messages, send and send-with"
                ),
            ));
        }
    };
    if let Some(message) = reply["message"].as_str() {
        let list = links::show(host)?;
        say(host, format!("{message} {}", list["wrong"].as_str().unwrap_or_default()).trim_end())?;
    } else if let Some(said) = reply["said"].as_str() {
        say(host, said)?;
    }
    Ok(reply.to_string())
}
