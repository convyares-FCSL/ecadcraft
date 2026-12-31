//! ECAD's panel plugin for SolidCraft: brings the data of an ECAD panel into a design of the finished cabinet, takes from the person
//! which part is which device, and exports the panel back as it stands in 3D, from which ECAD lays its panel out.
//!
//! The plugin is a SolidCraft command plugin (`craft:plugin@0.2.0`, world `ecad-panel`). Its entries:
//! - `import` reads a `*.panel.json` from the approved folder and keeps its data in the design (`entries`, `record`). It draws nothing.
//!   `import-text` is the same from the file's content. `refresh` lists the devices and their parts again. `import-refresh` is both, for the
//!   ribbon's button.
//! - `assign`, `unassign` and `auto-assign` say which part the enclosure, the door, the mounting plate, each fitted plate and each device is;
//!   `detail-outline` and `draw-as` choose how `export` draws one (`links`). `goto` shows it (`go`). `assign-unassign` is the
//!   ribbon's button, which does the one that fits what is selected.
//! - `location` sets where a device, a fitted plate, rails or trunking are located (`locate`, `location`), which `export` writes as their face.
//!   `auto-locate` measures them, and `auto-locate-with` is the same with the enclosure, the door and the plate picked first.
//! - `show-inside-outside` changes over between the inside and the outside of the cabinet, of which one is seen at a time (`seen`).
//! - The rails have a list of their own, by the names ECADCraft gives them (`rails`), to go to.
//! - `make-box` makes a device or a fitted plate with no part a box, the only shape the plugin makes (`boxes`).
//! - `put-on-rail` seats a device on a rail with a sliding joint (`put_on_rail`), by the faces it remembers for its part number (`seats`).
//! - `export` writes `<name>.panel-drawing.json`, which says where each part stands now and holds a view of each (`export`,
//!   `panel_drawing`). `export-with` is the same with its questions answered. ECAD's `panelfrom3d` takes this file.
//! - `open` is run by SolidCraft when the workspace opens.
//!
//! `devices`, `rails`, `messages` and `tags` are buttons that show or hide the list to assign from, the list of the rails, the panel Messages and the tag of each device at its part in
//! the 3D view, and `show-or-hide` sets any of them for an agent (`panels`). The entries that change what is assigned, or read the lists
//! again, keep the tags right (`tags`).
//!
//! What an entry says when it is done is shown to the person whole in SolidCraft's notice and in the panel Messages ([`Host::say`]) as
//! well as returned. That panel is open from the start.
//!
//! SolidCraft runs an entry straight from a ribbon button only when it has no parameters, so those take the row clicked last and what is
//! selected in 3D (`pick`). An agent does the same: `goto`, `select.set` and the button's entry.
//!
//! The plugin works in the cabinet's own directions, by the design's Front and Top (`front`), and all it asks of SolidCraft is turned on the way (`seam`).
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
mod export;
pub mod facing;
pub mod front;
mod go;
mod kept;
pub mod links;
pub mod list;
mod locate;
mod location;
pub mod panel_drawing;
pub mod panels;
pub mod part_view;
mod pick;
pub mod picture;
mod put_on_rail;
mod rails;
mod record;
mod role;
pub mod scan;
mod seam;
mod seats;
mod seen;
pub mod shape;
pub mod sheet;
pub mod silhouette;
pub mod standing;
mod stood;
mod studio;
mod tags;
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
    /// Run one SolidCraft command and return its reply as text, for a reply too long to take apart whole. Its places are the design's ([`Host::frame`]).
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
    /// Fill the plugin's two lists.
    fn show(&mut self, lists: &list::Lists);
    /// Show the panel `panel`, also when the person closed it, or hide it.
    fn show_panel(&mut self, panel: &str, is_shown: bool) -> Result<(), Error>;
    /// Fill the panel Messages with `message`.
    fn fill_messages(&mut self, message: &str);
    /// Keep which panels were chosen to be shown, in whatever design.
    fn keep_panels_shown(&mut self, shown: panels::Shown) -> Result<(), Error>;
    /// What [`Host::keep_panels_shown`] kept last.
    fn panels_shown(&mut self) -> Result<panels::Shown, Error>;
    /// Keep `value` in the plugin's own settings of this user, for the design that is open.
    fn remember(&mut self, value: &Value) -> Result<(), Error>;
    /// What [`Host::remember`] kept last, when it was for the design that is open.
    fn remembered(&mut self) -> Result<Option<Value>, Error>;
    /// Keep what is known of the Front and Top of the design that is open (`own`) and of the person's up axis (`up`), in the plugin's own settings.
    fn keep_known_view(&mut self, value: &Value) -> Result<(), Error>;
    /// What [`Host::keep_known_view`] kept last, without `own` when that was for another design.
    fn known_view(&mut self) -> Result<Option<Value>, Error>;
    /// The cabinet's directions, in which every command but [`Host::run_text`] is asked and answers.
    fn frame(&self) -> front::Frame {
        front::Frame::default()
    }
    /// Keep the faces by which each part number sits on a rail, in whatever design.
    fn keep_seats(&mut self, seats: &Value) -> Result<(), Error>;
    /// What [`Host::keep_seats`] kept last.
    fn seats(&mut self) -> Result<Option<Value>, Error>;
    /// Note a cause that SolidCraft adds to the error when it stops the run itself.
    fn note(&mut self, cause: &str);
    /// Open the form of `entry` in SolidCraft's window, filled in with `values`.
    fn open_form(&mut self, entry: &str, values: &Value) -> Result<(), Error>;
    /// Whether the person asked to stop.
    fn cancelled(&mut self) -> bool;
}

/// The oldest SolidCraft the plugin runs in, as the manifest has it. SolidCraft itself refuses to install the plugin when it is older.
const OLDEST_HOST: &str = "0.72.0";

/// What to say when `what`, something of SolidCraft's interface, is not as this plugin knows it.
pub(crate) fn unfit(what: &str) -> Error {
    Error::Unsupported(format!(
        "{what}: this SolidCraft and the ECAD plugin {} do not fit together. The plugin needs SolidCraft {OLDEST_HOST} or newer: update SolidCraft when it is older. When it is newer, its interface has changed: install the plugin of the newest ECADCraft",
        env!("CARGO_PKG_VERSION")
    ))
}

/// `e`, or [`unfit`] when SolidCraft does not have the command.
fn of_interface(e: Error) -> Error {
    match e {
        Error::Command { command, reason } if reason.starts_with("unknown command") => unfit(&format!("SolidCraft has no command `{command}`")),
        other => other,
    }
}

/// The list `key` of the reply of `command`.
///
/// # Errors
/// `unsupported` ([`unfit`]) for a reply without it.
pub(crate) fn listed<'a>(reply: &'a Value, command: &str, key: &str) -> Result<&'a Vec<Value>, Error> {
    reply[key].as_array().ok_or_else(|| unfit(&format!("the reply of SolidCraft's command `{command}` has no `{key}`")))
}

/// The plugin's manifest.
pub const MANIFEST: &str = include_str!("../../package/plugin.json");

/// Say `message` to the person and keep it for the panel Messages.
fn say(host: &mut dyn Host, message: &str) -> Result<(), Error> {
    host.say(message);
    panels::show_messages_once(host)?;
    pick::change(host, |k| k.said = message.to_string())
}

/// The values SolidCraft fills the form of `entry` in with, as a JSON object of patches by field. `values` is what the form holds now.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub fn fields(host: &mut dyn Host, entry: &str, values: &str) -> Result<String, Error> {
    let values = &serde_json::from_str(values).unwrap_or_default();
    let patches = match entry {
        "location" => locate::now(host),
        "auto-locate-with" => locate::asked(host),
        "put-on-rail" => put_on_rail::present(host, values),
        _ => Ok(serde_json::json!({})),
    };
    patches.map(|p| p.to_string()).map_err(of_interface)
}

/// The entries after which the tags in 3D are put right, when they are on: those that read the list again, change what is assigned, move a part or
/// change what is seen. A drag with the mouse runs nothing of the plugin, so a click on a row does it too.
const RIGHTS_TAGS: [&str; 14] = [
    "import",
    "import-text",
    "import-refresh",
    "refresh",
    "assign",
    "unassign",
    "assign-unassign",
    "auto-assign",
    "location",
    "auto-locate",
    "auto-locate-with",
    "make-box",
    "goto",
    "show-inside-outside",
];

/// Run entry `entry` with its JSON parameters.
///
/// # Errors
/// `invalid-input` for an unknown entry or bad parameters; `unsupported` for a SolidCraft without a command the entry needs; whatever the
/// entry refuses, in words.
pub fn execute(host: &mut dyn Host, entry: &str, params: &str) -> Result<String, Error> {
    seam::Seam::of(host, entry).and_then(|mut host| ran(&mut host, entry, params)).map_err(of_interface)
}

fn ran(host: &mut dyn Host, entry: &str, params: &str) -> Result<String, Error> {
    let params: Value = if params.trim().is_empty() {
        Value::Object(Default::default())
    } else {
        serde_json::from_str(params).map_err(|e| Error::invalid("params", e.to_string()))?
    };
    let reply = match entry {
        "import" | "import-text" => entries::import(host, &params)?,
        "import-refresh" => entries::import_or_refresh(host)?,
        "devices" | "rails" | "messages" | "tags" => panels::change_over(host, entry)?,
        "show-or-hide" => panels::set(host, &params)?,
        "refresh" => links::show(host)?,
        "goto" => go::goto(host, &params)?,
        "assign" => links::assign(host)?,
        "unassign" => links::unassign(host)?,
        "assign-unassign" => links::assign_or_unassign(host)?,
        "auto-assign" => links::auto_assign(host)?,
        "location" => locate::set(host, &params)?,
        "auto-locate" => locate::auto_locate(host)?,
        "auto-locate-with" => locate::auto_locate_with(host, &params)?,
        "show-inside-outside" => seen::change_over(host)?,
        "make-box" => boxes::make_box(host)?,
        // No long job, so it reads and shows no more than it needs.
        "put-on-rail" => return Ok(put_on_rail::put_on_rail(host, &params)?.to_string()),
        "export" | "export-with" => export::export(host, &params)?,
        "detail-outline" => links::swap_detail(host)?,
        "draw-as" => links::draw_as(host, &params)?,
        _ => {
            return Err(Error::invalid(
                "entry",
                format!(
                    "there is no entry `{entry}`; for agents these are show-or-hide, import, import-text, refresh, assign, unassign, auto-assign, location, auto-locate, auto-locate-with, make-box, put-on-rail, goto, show-inside-outside, draw-as, export and export-with"
                ),
            ));
        }
    };
    // A click that opens a group of the list says nothing and leaves 3D alone.
    let is_group = entry == "goto" && reply["said"].is_null();
    // Nor does a button that did nothing change the design.
    let is_idle = is_group || reply["done"] == false;
    let tags = if RIGHTS_TAGS.contains(&entry) && !is_idle { tags::put_right(host)? } else { tags::Done::default() };
    // Else the person would not know what there is to undo.
    let is_news = tags.is_changed && matches!(entry, "import-refresh" | "refresh");
    let about_tags =
        [is_news.then(|| "The tags in 3D were put right.".to_string()), tags.trouble].into_iter().flatten().collect::<Vec<_>>().join(" ");
    if let Some(message) = reply["message"].as_str() {
        let list = links::show(host)?;
        let words = [message, list["wrong"].as_str().unwrap_or_default(), &about_tags];
        say(host, &words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))?;
    } else if let Some(said) = reply["said"].as_str() {
        say(host, format!("{said} {about_tags}").trim_end())?;
    }
    Ok(reply.to_string())
}
