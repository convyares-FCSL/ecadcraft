//! The agent gate: what an agent may run, the
//! per-call caps, the agent's author name, the ECAD read tools and the agent access preference.
//! The headless server (`ecad-mcp`) and the ECAD window's live bridge (the desktop app) both use it, on
//! whatever session and project they pass, so the same project state gives the same reply.
//!
//! - [`policy`]: the allowlist of commands an agent may run, which run with writes off or on, and
//!   the refusals.
//! - [`upstream`]: the reviewed canvas drawing commands offered to agents.
//! - [`gate`]: one `execute` call through the policy, its transaction cap and roll-back, and the
//!   agent as the author.
//! - [`tools`]: the ECAD tools (`ecad_project`, `ecad_history`, `ecad_inspect`, `describe_command`, `save`).
//! - [`bridge`]: the words both ends of the live bridge share.
//! - [`channel`]: the loopback channel to an ECAD window: its token file and its listening end.
//! - [`drawing`]: the drawing tools' definitions, and the reads they answer.
//! - [`control`]: who may change the project now, the person or one agent, on [`clock`].
//! - [`access`]: the per-user agent access preference.
//! - [`folders`]: the folders an agent may use, and running its call within them.
//! - [`lately`]: what agents did lately on this computer.
//! - [`session`]: `agentsession`, the person's controls of the agent session the window shows.
//!
//! Excluded: the MCP protocol, its server and the client's end of the channel (`ecad-mcp`), launching the
//! window, and anything a host shows.

use ecad_canvas::{EngineError, Session};
pub use ecad_electrical::ErrorKind;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::ProjectError;
use crate::commands::take_refusal;

pub mod access;
pub mod bridge;
pub(crate) mod canvas_commands;
pub mod canvas_replies;
pub mod channel;
pub mod clock;
pub mod control;
pub mod drawing;
pub mod folders;
pub mod gate;
pub mod lately;
pub mod policy;
pub mod session;
pub mod tools;

/// Longest request line, in bytes; a longer line is answered with an Invalid Request error and
/// skipped without being kept in memory.
pub const MAX_REQUEST_BYTES: usize = 4 * 1024 * 1024;
/// Most messages in one JSON-RPC batch.
pub const MAX_BATCH: usize = 64;
/// Most transactions one tool call may record. One `execute` runs one command, which records at
/// most one; a call that records more is undone and refused.
pub(crate) const MAX_TRANSACTIONS_PER_CALL: usize = 1;
/// Longest agent name recorded as an author, in characters.
pub const MAX_AGENT_NAME: usize = 64;
/// The author name before (or without) a client name.
pub const UNNAMED_AGENT: &str = "unnamed MCP client";

/// A call that failed, as an agent reads it: `{"error": "No such wire.", "kind": "not_found", "what": "wire"}`. The same
/// value goes over the window's port and stands in a tool result's `structuredContent`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, thiserror::Error)]
#[error("{error}")]
pub struct Refused {
    /// What happened and what to do about it, in words.
    pub error: String,
    /// What sort of failure it is, with what it holds.
    #[serde(flatten)]
    pub kind: ErrorKind,
}

impl Refused {
    /// A refusal of `kind`, in words.
    pub fn new(kind: ErrorKind, error: impl Into<String>) -> Self {
        Refused { error: error.into(), kind }
    }

    /// As JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        serde_json::to_value(self).unwrap_or_else(|_| json!({ "error": self.error }))
    }
}

impl From<ProjectError> for Refused {
    fn from(e: ProjectError) -> Self {
        Refused::new(e.kind(), e.to_string())
    }
}

/// Where only the words are said (the server's start).
impl From<Refused> for String {
    fn from(r: Refused) -> String {
        r.error
    }
}

impl From<Refused> for ProjectError {
    fn from(r: Refused) -> Self {
        ProjectError::of(r.kind, r.error)
    }
}

/// The session's error `e` of a command just run, of the kind the command refused with ([`take_refusal`]). A command of
/// the canvas keeps no kind, so its error says what it can.
pub(crate) fn of_command(s: &mut Session, e: &EngineError) -> ProjectError {
    let kind = take_refusal(s).map_or_else(
        || match e {
            EngineError::UnknownCommand(_) => ErrorKind::not_found("command"),
            EngineError::BadParams { .. } => ErrorKind::NeedsValue,
            EngineError::NoDocument => ErrorKind::not_found("page"),
            EngineError::Disabled(..) | EngineError::Other(_) => ErrorKind::NotAllowed,
            EngineError::Internal(..) => ErrorKind::Failed,
        },
        |r| r.kind(),
    );
    ProjectError::of(kind, e.to_string())
}

/// Run command `id`, and say why it failed with its kind.
pub(crate) fn run(s: &mut Session, id: &str, params: &Value) -> Result<Value, ProjectError> {
    // A canvas command does not forget the refusal of the command before it.
    let _ = take_refusal(s);
    s.execute(id, params).map_err(|e| of_command(s, &e))
}

/// Said when an agent asks for a tool ECAD's server does not offer.
pub fn not_offered(name: &str) -> String {
    let why = match name {
        "command_line" | "script" | "cancel" => " ECAD changes go through `execute` only (one command with JSON parameters per call).",
        "new_drawing" | "open" => " The project is opened by the person who starts the server.",
        _ => "",
    };
    format!("unknown tool `{name}`.{why} `tools/list` shows the tools this server offers.")
}

/// An author name as recorded: hidden characters (control, bidirectional, zero-width: the one
/// rule in `ecad_model::naming::words`) dropped, so a name cannot pose as another; spaces trimmed,
/// at most [`MAX_AGENT_NAME`] characters; empty becomes [`UNNAMED_AGENT`].
pub fn agent_name(given: &str) -> String {
    let s: String = ecad_model::naming::text::strip_hidden(given).chars().take(MAX_AGENT_NAME).collect();
    let s = s.trim();
    if s.is_empty() { UNNAMED_AGENT.to_string() } else { s.to_string() }
}

/// Said when the project cannot be read to check a call; the call is refused (fail closed).
pub const UNREADABLE: &str = "Refused: the project could not be checked just now (it is busy). Nothing was changed; try again.";

/// A pathless screenshot's reply (a private file upstream) turned into the PNG inline, as `ui.render`
/// replies: reads the file back and removes it, so the app never touches the disk.
///
/// # Errors
/// An unreadable file gives `{"ok": false}` with the [`Refused`].
#[must_use]
pub fn inline_screenshot(v: Value) -> Value {
    let Some(path) = v.pointer("/result/path").and_then(Value::as_str).map(str::to_string) else { return v };
    let bytes = match ecad_store::disk::read(std::path::Path::new(&path)) {
        Ok(b) => b,
        Err(e) => return channel::failed(&format!("the screenshot could not be read back: {e}"), ErrorKind::Failed),
    };
    let _ = ecad_store::disk::remove_file(std::path::Path::new(&path));
    let w = v.pointer("/result/width").cloned().unwrap_or(Value::Null);
    let h = v.pointer("/result/height").cloned().unwrap_or(Value::Null);
    json!({"ok": true, "result": {"pngBase64": crate::export::printbook::base64(&bytes), "width": w, "height": h, "bytes": bytes.len()}})
}
