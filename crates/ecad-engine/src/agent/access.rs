//! The agent access preference: whether the ECAD window lets an agent
//! connect over its loopback port, read only or to change the project, and on which port.
//!
//! # Semantics
//! - Stored per user in `agent-access.json` in the ECAD settings folder (the folder
//!   `cable-views.json` uses, [`Settings`]), format `ecad-agent-access/1`:
//!   `{"format": "ecad-agent-access/1", "mode": "off"|"read"|"write", "port": 1024..=65535[, "folders": ["…"]]}`; without `folders` none are set.
//! - Missing reads as Off with the default port. Unreadable, over 16 KiB, not JSON, or an unknown
//!   format, mode, port or list reads as **Off**, with no folder to use, and says so ([`Loaded::warning`]).
//! - The mode with the port, and the folders ([`Folders`]), are written apart ([`store`], [`store_folders`]): each leaves what the file
//!   holds of the other, so a second window never puts back an older list.
//! - Written atomically (write a temporary file, then rename), never into a project.
//! - `agentaccess {mode?, port?}` reads the preference (no fields) or asks the window to set it
//!   (`agent_access_request` in [`Project::asks`]); the window applies it and reports
//!   (`agent_access_status`). Agents never run it (`ecad-mcp`'s policy refuses it). Under
//!   `--control` the window holds a new mode for this run without writing it, and writes a new
//!   port for the next start. It has no field for the folders: those are set on the Settings page alone.
//!
//! Excluded: the listener, the gate and the Agent panel (the desktop app), and anything stored in a project.

use crate::ProjectError;
use std::path::PathBuf;

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::Said;
use ecad_electrical::commands::run::{Reply, Request};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::agent::folders::Folders;
use crate::cables::views::Settings;
use crate::commands::in_any_page;
use crate::commands::input::{Command, Typed};
use crate::project::Project;

/// The preference file's name in the settings folder.
pub const FILE_NAME: &str = "agent-access.json";
/// The preference file's format.
pub const FORMAT: &str = "ecad-agent-access/1";
/// The port when none is set. A per-user window setting, not a drawing default:
/// the project-scoped defaults registry does not hold it.
pub const DEFAULT_PORT: u16 = 47823;
/// The lowest port accepted (below are the system's).
pub(crate) const MIN_PORT: u16 = 1024;
/// Largest preference file read, in bytes; a larger one reads as Off.
pub const MAX_FILE_BYTES: u64 = 16 * 1024;
/// Said when the file cannot be used.
pub const UNREADABLE: &str = "Settings ▸ Agent could not be read: agent access is off, and an agent may use no folder.";

/// Also read as Read only when typed.
const READONLY: &str = "readonly";

/// Off, Read only, or Change the drawing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    Off,
    Read,
    Write,
}

impl Mode {
    /// The stored word.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Read => "read",
            Mode::Write => "write",
        }
    }

    /// The words the person sees.
    pub fn label(self) -> &'static str {
        match self {
            Mode::Off => "Off",
            Mode::Read => "Read only",
            Mode::Write => "Change the drawing",
        }
    }

    /// A stored or typed word (`off`, `read`, `write`, also the labels), without case.
    pub fn parse(s: &str) -> Option<Mode> {
        let t = s.trim();
        Mode::stored(&t.to_ascii_lowercase())
            .or_else(|| Mode::ALL.into_iter().find(|m| m.label().eq_ignore_ascii_case(t)))
            .or_else(|| t.eq_ignore_ascii_case(READONLY).then_some(Mode::Read))
    }

    /// Every mode, in order.
    pub const ALL: [Mode; 3] = [Mode::Off, Mode::Read, Mode::Write];

    /// The mode a stored word names, exactly.
    pub fn stored(word: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.word() == word)
    }
}

/// A mode as a reply names it: its stored word.
impl ecad_model::Word for Mode {
    const ALL: &'static [Mode] = &Mode::ALL;
    const WORDS: &'static [&'static str] = &["off", "read", "write"];

    fn word(self) -> &'static str {
        Mode::word(self)
    }

    fn parse(text: &str) -> Option<Mode> {
        Mode::parse(text)
    }
}

/// A mode as a call names it: its word or its label, in any case.
impl ecad_electrical::commands::input::Words for Mode {
    const WORDS: &'static [&'static str] = &["off", "read", "write"];

    fn read(text: &str) -> Option<Mode> {
        Mode::parse(text)
    }
}

/// The preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Preference {
    pub mode: Mode,
    pub port: u16,
}

impl Default for Preference {
    fn default() -> Self {
        Preference { mode: Mode::Off, port: DEFAULT_PORT }
    }
}

/// A port typed or stored, when it is in range.
pub fn parse_port(s: &str) -> Option<u16> {
    s.trim().parse::<u16>().ok().filter(|p| *p >= MIN_PORT)
}

/// What reading the file found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    pub preference: Preference,
    /// The folders an agent may use.
    pub folders: Folders,
    /// There is a file.
    pub found: bool,
    /// [`UNREADABLE`] when the file exists but could not be used.
    pub warning: Option<&'static str>,
}

/// The preference file in `settings`, if there is a folder.
pub fn file(settings: &Settings) -> Option<PathBuf> {
    settings.dir().map(|d| d.join(FILE_NAME))
}

/// Read the preference. Never fails: anything unusable reads as Off (with [`Loaded::warning`]).
pub fn load(settings: &Settings) -> Loaded {
    let bad = Loaded { preference: Preference::default(), folders: Folders::nothing(), found: true, warning: Some(UNREADABLE) };
    let Some(path) = file(settings) else { return Loaded::default() };
    let bytes = match ecad_store::limit::own(|| ecad_store::disk::read_all(&path, MAX_FILE_BYTES)) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Loaded::default(),
        Err(_) => return bad,
    };
    let Ok(Value::Object(top)) = serde_json::from_slice::<Value>(&bytes) else { return bad };
    if top.get("format").and_then(Value::as_str) != Some(FORMAT) {
        return bad;
    }
    let mode = top.get("mode").and_then(Value::as_str).and_then(Mode::stored);
    let port = match top.get("port") {
        None | Some(Value::Null) => Some(DEFAULT_PORT),
        Some(v) => v.as_u64().and_then(|p| u16::try_from(p).ok()).filter(|p| *p >= MIN_PORT),
    };
    let folders = top.get("folders").map_or(Some(Folders::OpenProject), Folders::from_json);
    match (mode, port, folders) {
        (Some(mode), Some(port), Some(folders)) => Loaded { preference: Preference { mode, port }, folders, found: true, warning: None },
        _ => bad,
    }
}

/// Write the mode and the port, and leave the folders the file holds: a temporary file renamed over it
/// (`ecad_store::disk::write_replacing`).
///
/// # Errors
/// No settings folder, or the folder or file cannot be written; in words.
pub fn store(settings: &Settings, p: &Preference) -> Result<(), ProjectError> {
    write(settings, p, &load(settings).folders)
}

/// Write the folders an agent may use, and leave the mode and the port the file holds.
///
/// # Errors
/// As [`store`].
pub fn store_folders(settings: &Settings, folders: &Folders) -> Result<(), ProjectError> {
    write(settings, &load(settings).preference, folders)
}

fn write(settings: &Settings, p: &Preference, folders: &Folders) -> Result<(), ProjectError> {
    let Some(path) = file(settings) else { return Err(ProjectError::refused("no settings folder")) };
    let mut kept = json!({"format": FORMAT, "mode": p.mode.word(), "port": p.port});
    if !folders.open() {
        kept["folders"] = folders.json();
    }
    let text = format!("{kept}\n");
    ecad_store::limit::own(|| ecad_store::disk::write_replacing(&path, text.as_bytes())).map_err(|e| ProjectError::refused(e.to_string()))
}

/// The window's agent access state, as `agentaccess` reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    pub preference: Preference,
    /// Something listens on the port now.
    pub listening: bool,
    /// The status text the person sees (`Off: nothing listens`, `Listening on port 47823`, …).
    pub text: String,
    /// Set by `--control` for this run (the mode in the file is not changed by it).
    pub this_run: bool,
}

/// The commands of this module with a typed input.
pub const TYPED: &[Typed] = &[Typed::of::<Agentaccess>()];

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Agentaccess::ID, "Agent Access", crate::commands::input::typed::<Agentaccess>).noundo()]
}

/// What `agentaccess` answers: the preference (as asked for, when it sets one) and the window's state now.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AgentaccessReply {
    /// Off, read or write.
    pub mode: Said<Mode>,
    /// The port.
    pub port: u16,
    /// Something listens on the port now.
    pub listening: bool,
    /// The status text the person sees (`Off` when the window has not reported one).
    pub status: String,
    /// Set by `--control` for this run.
    pub this_run: bool,
}
impl Reply for AgentaccessReply {}

impl AgentaccessReply {
    fn of(st: Option<&Status>, pref: Preference) -> AgentaccessReply {
        AgentaccessReply {
            mode: Said(pref.mode),
            port: pref.port,
            listening: st.is_some_and(|s| s.listening),
            status: st.map_or_else(|| "Off".to_string(), |s| s.text.clone()),
            this_run: st.is_some_and(|s| s.this_run),
        }
    }
}

/// The window's agent access: no fields reads it; `mode` and `port` set it. Set by the person only: agents are
/// refused.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Default, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AgentaccessParams {
    /// Off, read or write (also the labels: "Read only", "Change the drawing").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Said<Mode>>,
    /// The port, from 1024 to 65535.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<u64>,
}

/// `agentaccess`.
pub enum Agentaccess {}
impl Request for Agentaccess {
    const ID: &'static str = "agentaccess";
    type Params = AgentaccessParams;
    type Reply = AgentaccessReply;
}

impl Command for Agentaccess {
    fn run(p: AgentaccessParams, s: &mut Session) -> Result<AgentaccessReply, CmdError> {
        let mode = p.mode.map(|m| m.0);
        let port = p
            .port
            .map(|p| u16::try_from(p).ok().filter(|p| *p >= MIN_PORT).ok_or_else(|| CmdError::input("`port` must be a port from 1024 to 65535")))
            .transpose()?;
        in_any_page(s, |p: &mut Project, _| {
            let current = p.asks.agent_access_status.as_ref().map_or_else(|| load(&p.display.view_settings).preference, |s| s.preference);
            if mode.is_none() && port.is_none() {
                return Ok(AgentaccessReply::of(p.asks.agent_access_status.as_ref(), current));
            }
            let want = Preference { mode: mode.unwrap_or(current.mode), port: port.unwrap_or(current.port) };
            p.asks.agent_access_request = Some(want);
            Ok(AgentaccessReply::of(p.asks.agent_access_status.as_ref(), want))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_round_trips_and_anything_unusable_reads_as_off() {
        let dir = std::env::temp_dir().join(format!("ecad-agent-access-{}", crate::session_seed()));
        let settings = Settings::at(&dir);
        assert_eq!(load(&settings), Loaded::default(), "missing: off, no warning");
        let p = Preference { mode: Mode::Write, port: 50000 };
        store(&settings, &p).unwrap();
        assert_eq!(load(&settings), Loaded { preference: p, folders: Folders::OpenProject, found: true, warning: None });
        // The mode and the folders are written apart, and neither puts the other back.
        let only = Folders::Only(vec![dir.clone()]);
        store_folders(&settings, &only).unwrap();
        assert_eq!(load(&settings).preference, p);
        store(&settings, &Preference { mode: Mode::Read, ..p }).unwrap();
        assert_eq!((load(&settings).preference.mode, load(&settings).folders), (Mode::Read, only));
        let path = file(&settings).unwrap();
        for bad in [
            "not json",
            r#"{"format":"ecad-agent-access/2","mode":"write","port":50000}"#,
            r#"{"format":"ecad-agent-access/1","mode":"all","port":50000}"#,
            r#"{"format":"ecad-agent-access/1","mode":"write","port":80}"#,
            r#"{"format":"ecad-agent-access/1","mode":"write","port":70000}"#,
            r#"{"format":"ecad-agent-access/1","mode":"write","port":50000,"folders":["here"]}"#,
            r#"{"format":"ecad-agent-access/1","mode":"write","port":50000,"folders":"/"}"#,
        ] {
            std::fs::write(&path, bad).unwrap();
            let l = load(&settings);
            assert_eq!(l.preference.mode, Mode::Off, "{bad}");
            assert_eq!(l.warning, Some(UNREADABLE), "{bad}");
            assert_eq!(l.folders, Folders::nothing(), "{bad}: no folder rather than all");
        }
        std::fs::write(&path, vec![b' '; 20000]).unwrap();
        assert_eq!(load(&settings).warning, Some(UNREADABLE), "over 16 KiB");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn modes_and_ports_parse() {
        assert_eq!(Mode::parse("Change the drawing"), Some(Mode::Write));
        assert_eq!(Mode::parse("read"), Some(Mode::Read));
        assert_eq!(Mode::parse("x"), None);
        assert_eq!(parse_port("47823"), Some(47823));
        assert_eq!(parse_port("80"), None);
        assert_eq!(parse_port("x"), None);
    }
}
