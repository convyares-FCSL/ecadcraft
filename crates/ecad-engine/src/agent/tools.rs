//! The ECAD tools: `ecad_project` (the file facts no command reads), `ecad_history` and
//! `ecad_inspect` (read), and `save` (write); and the command list as an agent sees it
//! ([`agent_commands`]), each command marked read or write and whether it can be dry-run.

use crate::ProjectError;
use ecad_model::Author;
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::ProjectHandle;
use ecad_canvas::Session;
use ecad_electrical::ErrorKind;

use crate::agent::control::Seen;
use crate::agent::gate::{self, Call, tx_summary};
use crate::agent::{MAX_TRANSACTIONS_PER_CALL, Refused};
use crate::agent::{canvas_commands, policy};
use ecad_file::history::logged_author_text;

/// Names of the tools this module answers.
pub(crate) const ECAD_TOOLS: &[&str] =
    &["ecad_project", "ecad_history", "ecad_inspect", "describe_command", "save", "hand_back", "ecad_connection", "screenshot"];

/// Said by `screenshot` when no ECAD window is connected.
pub const NO_WINDOW: &str = "No ECAD window is connected; use render.";

/// Where an ECAD tool runs: the session and project, the call's write gate and the agent's name.
pub struct Host<'a> {
    pub session: &'a mut Session,
    pub project: &'a ProjectHandle,
    pub call: Call<'a>,
    pub agent: &'a str,
}

/// Whether the ECAD tool `name` may change the project (the bridge holds it while the person is
/// busy).
pub fn is_write_tool(name: &str) -> bool {
    name == "save"
}

/// Default and largest `limit` of `ecad_history`.
const DEFAULT_HISTORY: u64 = 100;
const MAX_HISTORY: u64 = 1_000;

pub fn is_ecad_tool(name: &str) -> bool {
    ECAD_TOOLS.contains(&name)
}

/// What the server says about itself at `initialize`.
pub fn instructions(writes: bool, agent: &str, live: bool) -> String {
    let mode = if writes {
        "Writes are ON: ECAD commands through `execute` change the project, and `save` writes it to its file."
    } else {
        "Writes are OFF: the project can be read but not changed or saved (the server was started without --write, \
         or the project opened read-only)."
    };
    let where_ = if live { " ECAD may be headless (no window) or live (the person watches). Call ecad_connection to know which." } else { "" };
    format!(
        "ECAD electrical design project (headless).{where_} Read it with read commands through \
         `execute`: project (pages, folders, counts), devices (with their connection points), nets and net (wires, \
         connection points, numbers, potentials), references, cablelist; ecad_project gives the file facts, \
         ecad_history the transactions and their authors, and render, query_entities and inspect_drawing the active page. \
         Change it only with `execute` and an ECAD command (list_commands shows them with their parameters: \
         connectpoints, wire, place, setprop, connect, cablenew, newpage, ecaddelete, ...). `execute` with \
         `dry_run: true` answers what a command marked `dry_run` would record (its ops and what they change) and records \
         nothing. Each change is one transaction recorded as `agent {agent}`, and `execute u` undoes it in one step. {mode} \
         Work in this order: (1) plan the devices and their tags first (a terminal strip is one device: every terminal of \
         -X1 has the tag -X1, each placed terminal is its next position); (2) place them and wire them; (3) run `checks` \
         and fix every error and warning before you finish. A command that leaves new Checks errors or warnings says so \
         in its reply's `new_checks`. \
         The person cannot change the project while you do: call `hand_back` when you are done, and before any long wait. \
         A write refused because the designer took back control means stop: do not try again until they let you go on."
    )
}

/// The `execute` tool's description in ECAD's server.
pub fn execute_description(writes: bool) -> String {
    let mode = if writes { "Writes are on." } else { "Writes are off: only read-only commands run." };
    format!(
        "Run one command with JSON parameters (never prompts). Agents run ECAD's commands and a short list of drawing \
         commands (line, move, erase, u, ...); list_commands shows them with their parameter docs, each marked read or \
         write. They change the project exactly as for a person: the same checks and refusals, and each change is one \
         transaction authored by this agent and one step of `u` (undo) / `redo`. Read-only commands (ecadinspect, \
         entities, texts, openpage, nets, ...) run with writes off. Every other command is refused, and so are file \
         and document commands (open, new, close, saveas, export, lisp, ...); save with the `save` tool. At most \
         {MAX_TRANSACTIONS_PER_CALL} transaction per call. {mode} With `dry_run: true`, a command marked `dry_run` \
         answers what it would record (`label`, `ops`, `diff`, `reply`) and records nothing; it runs with writes off \
         too. Examples: connectpoints {{from:\"<id>\", to:\"<id>\"}}, wire {{points:[[0,0],[60,0]]}}, \
         cableview {{cable:\"<id>\", view:\"fan\"}}, u {{}}."
    )
}

/// The `list_commands` description in ECAD's server.
pub const LIST_COMMANDS: &str = "List the commands this agent may run, with ids, labels, aliases and parameter docs; each is \
     marked `agent`: `read` (runs with writes off) or `write` (only with writes on), and `dry_run`: whether execute can \
     dry-run it. Optional `filter`: a substring of the id, label or an alias. `all: true` lists every command of the engine instead, the refused ones marked `agent: \
     \"refused\"` and `enabled: false` with the reason.";

/// Why a refused command is disabled in the full list (the refusal itself says more).
const NEVER_REASON: &str = "not available to agents: files, documents and the process stay with the person";
const NOT_OFFERED_REASON: &str = "not available to agents";

/// The engine's command list (`engine.commands`, an array of command entries) as an agent sees it:
/// by default only the commands the gate offers ([`policy::offered`]), each marked `"agent": "read"`
/// or `"write"`; with `all`, every command, the refused ones marked `"agent": "refused"` and
/// `"enabled": false` with a short reason as `disabled_reason`.
pub fn agent_commands(list: Value, all: bool) -> Value {
    let Value::Array(items) = list else { return list };
    let items = items.into_iter().filter_map(|mut c| {
        let id = c.get("id").and_then(Value::as_str).unwrap_or_default().to_string();
        let offer = policy::offered(&id);
        if offer.is_none() && !all {
            return None;
        }
        if let Some(o) = c.as_object_mut() {
            match offer {
                Some(offer) => {
                    o.insert("agent".into(), json!(offer.word()));
                    o.insert("dry_run".into(), json!(crate::commands::is_generic(&id)));
                }
                None => {
                    let why = if policy::NEVER_COMMANDS.contains(&id.as_str()) { NEVER_REASON } else { NOT_OFFERED_REASON };
                    o.insert("agent".into(), json!("refused"));
                    o.insert("enabled".into(), json!(false));
                    o.insert("disabled_reason".into(), json!(why));
                }
            }
        }
        Some(c)
    });
    Value::Array(items.collect())
}

/// The ECAD tool definitions (`live`: a `--connect` server, which also lists `screenshot`).
pub fn definitions(writes: bool, live: bool) -> Vec<Value> {
    let save = if writes {
        "Answers once the project's .ecadproj file has every change. Changes go into the file by themselves shortly after each call, so this is only needed before you hand the file to another program. Save As, open, new and close stay with the person who started the server."
    } else {
        "Answers once the project's .ecadproj file has every change. Refused now: writes are off (start the server with --write)."
    };
    let mut v = vec![
        json!({"name": "ecad_project", "description": "The open project's file facts: name, file, why it is read-only, whether this agent may write now, who has control, the agent name, head and unsaved changes. What is in the project is read with commands through execute: project (pages, folders, counts), devices (with their connection points), nets, references, cablelist.",
            "inputSchema": {"type": "object", "properties": {}}}),
        json!({"name": "ecad_history", "description": "The project's transactions in order: seq, id, label, kind (edit, undo of #n, redo of #n), author (`user` or `agent <name>`), time and op count. Page with offset and limit (default: the last 100).",
            "inputSchema": {"type": "object", "properties": {"offset": {"type": "integer", "minimum": 0}, "limit": {"type": "integer", "minimum": 0}}}}),
        json!({"name": "ecad_inspect", "description": "ecadinspect's read-only JSON snapshot of the project (live, or at transaction `seq`).",
            "inputSchema": {"type": "object", "properties": {"seq": {"type": "integer", "minimum": 0}}}}),
        json!({"name": "describe_command", "description": "One command offered to agents: its parameters text, the JSON Schema of its parameters (`params`; null for a drawing command, whose text says them), of its reply (`reply`), of what a change adds to it (`recorded`) and of a failed call's `structuredContent` (`refusal`), whether it reads or writes (`agent`), and whether execute can dry-run it (`dry_run`).",
            "inputSchema": {"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}}),
        json!({"name": "save", "description": save, "inputSchema": {"type": "object", "properties": {}}}),
        json!({"name": "hand_back", "description": "Say you are done changing the project: the person has control of it again. Your first change took control, and while you have it the person can only look. It goes back by itself after a minute without a change. A later change takes it again.",
            "inputSchema": {"type": "object", "properties": {}}}),
        json!({"name": "ecad_connection", "description": "Where this server's calls go: `mode` headless (no window) or bridged (the ECAD window, the person watches), the port, the window's project and whether it lets this agent write (`app.writes`, `app.why`), the agent name, the session id and who has `control`: `you`, `person` (your next change takes it), `taken_back` (the person took it back: do not write) or `another_agent`.",
            "inputSchema": {"type": "object", "properties": {}}}),
    ];
    if live {
        // A `--connect` server lists it in both modes, so its tool list never changes with the mode.
        v.push(json!({"name": "screenshot", "description": "A PNG of the ECAD window (live mode only; headless, use render).", "inputSchema": {"type": "object", "properties": {}}}));
    }
    v
}

/// A JSON value as a text tool result.
pub fn text(v: &Value) -> Value {
    json!({"content": [{"type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default()}]})
}

/// An `isError` tool result: the sentence as text, and the sentence with its kind in `structuredContent`.
pub fn err_text(e: &Refused) -> Value {
    json!({"content": [{"type": "text", "text": e.error}], "structuredContent": e.json(), "isError": true})
}

/// How the words of [`say_not_kept`] begin.
pub const NOT_SAVED: &str = "Not saved:";

/// Add to `reply`, the answer to a call, that the project's changes are only in ECAD's memory, because neither a recovery
/// journal nor the file takes them (`why`): one more text of a tool's result, or `not_saved` in a command's reply. An error
/// stays as it is.
pub fn say_not_kept(reply: &mut Value, why: &str) {
    let said =
        format!("{NOT_SAVED} the changes are only in ECAD's memory, because they could not be written ({why}). Tell the person; ECAD tries again.");
    let Some(result) = reply.get_mut("result").and_then(Value::as_object_mut) else { return };
    match result.get_mut("content").and_then(Value::as_array_mut) {
        Some(content) => content.push(json!({"type": "text", "text": said})),
        None => {
            result.insert("not_saved".into(), json!(said));
        }
    }
}

/// The arguments as an object, with each named integer argument checked (absent or `null` is not
/// given). `Err` is the invalid-params message.
fn object(name: &str, args: &Value, ints: &[&str]) -> Result<Map<String, Value>, ProjectError> {
    let o = match args {
        Value::Null => Map::new(),
        Value::Object(o) => o.clone(),
        _ => return Err(ProjectError::of(ErrorKind::NeedsValue, format!("`arguments` of `{name}` must be an object"))),
    };
    for k in ints {
        if let Some(v) = o.get(*k).filter(|v| !v.is_null())
            && v.as_u64().is_none()
        {
            return Err(ProjectError::of(ErrorKind::NeedsValue, format!("`{k}` of `{name}` must be a non-negative integer")));
        }
    }
    Ok(o)
}

fn int(o: &Map<String, Value>, k: &str) -> Option<u64> {
    o.get(k).and_then(Value::as_u64)
}

/// Run an ECAD tool. `Err` is a protocol error (invalid arguments); a failing tool is an
/// `isError` result.
pub fn call(st: &mut Host<'_>, name: &str, args: &Value) -> Result<Value, ProjectError> {
    match name {
        "ecad_project" => {
            object(name, args, &[])?;
            Ok(match project(st) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        "ecad_history" => {
            let o = object(name, args, &["offset", "limit"])?;
            Ok(match history(st, int(&o, "offset"), int(&o, "limit")) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        "ecad_inspect" => {
            let o = object(name, args, &["seq"])?;
            let params = int(&o, "seq").map_or_else(|| json!({}), |s| json!({ "seq": s }));
            Ok(match crate::agent::run(st.session, "ecadinspect", &params) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        "describe_command" => {
            let o = object(name, args, &[])?;
            let id = o
                .get("id")
                .and_then(Value::as_str)
                .ok_or(ProjectError::of(ErrorKind::NeedsValue, "`id` of `describe_command` must be a command id"))?;
            Ok(match describe(id) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        "save" => {
            let o = object(name, args, &[])?;
            if o.get("path").is_some_and(|v| !v.is_null()) {
                return Ok(err_text(&Refused::new(
                    ErrorKind::NotAllowed,
                    "Refused: `save` writes the project to its own file; Save As stays with the person who started the \
                     server. Nothing was written.",
                )));
            }
            Ok(match save(st) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        "hand_back" => {
            object(name, args, &[])?;
            Ok(match hand_back(st) {
                Ok(v) => text(&v),
                Err(e) => err_text(&e.into()),
            })
        }
        other => Err(ProjectError::not_found("tool", crate::agent::not_offered(other))),
    }
}

/// `describe_command`: an offered command's parameters text, its params schema, its reply schema, its access and whether
/// it can be dry-run. A command of the canvas has the text alone for its parameters.
///
/// # Errors
/// A command that is not offered to agents.
fn describe(id: &str) -> Result<Value, ProjectError> {
    let offer = policy::offered(id).ok_or_else(|| ProjectError::not_found("command", crate::agent::not_offered(id)))?;
    let canvas = ecad_canvas::find_command(id).filter(|_| crate::commands::schema_of(id).is_none());
    let mut v = json!({
        "id": id,
        "agent": offer.word(),
        "help": canvas.map_or_else(|| crate::commands::help_of(id), |c| c.params),
        "params": crate::commands::schema_of(id),
        "reply": crate::commands::reply_schema_of(id).or_else(|| canvas_commands::reply_schema_of(id)),
        "refusal": ecad_electrical::commands::input::schema::<Refused>(),
        "dry_run": crate::commands::is_generic(id),
    });
    if offer == policy::Offered::Write {
        v["recorded"] = ecad_electrical::commands::input::schema::<gate::Recorded>();
    }
    Ok(v)
}

fn hand_back(st: &mut Host<'_>) -> Result<Value, ProjectError> {
    let control = gate::control(st.session, st.project)?;
    control.hand_back(st.call.session);
    Ok(json!({ "control": control.seen_by(st.call.session) }))
}

fn save(st: &mut Host<'_>) -> Result<Value, ProjectError> {
    gate::may_write(st.session, st.project, &st.call)?;
    gate::focus_project(st.session)?;
    crate::write_project(st.session)?;
    st.project.read(st.session, |p, _| {
        json!({
            "saved": true,
            "path": p.file_status().path,
            "head": p.ledger.head(),
            "unsaved": p.unsaved(),
        })
    })
}

/// What `ecad_project` answers: the facts about the open project that are not in its document, so
/// no command reads them. What is in the document is read with commands (`project`, `devices`,
/// `nets`, `references`, `cablelist`).
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSession {
    /// The project's name.
    pub name: String,
    /// Its file (none: a project in memory, with no file).
    pub path: Option<String>,
    /// Why it opened read-only (none: it did not).
    pub read_only: Option<String>,
    /// Whether this agent may change it now.
    pub writes: bool,
    /// Who has control of the project.
    pub control: Seen,
    /// The name its changes are recorded under.
    pub agent: String,
    /// The sequence number of the last transaction (0: none yet).
    pub head: u64,
    /// Whether its file does not have every change yet (they are in the recovery journal).
    pub unsaved: bool,
    /// How many changes the file does not have yet.
    pub unsaved_transactions: u64,
}

fn project(st: &mut Host<'_>) -> Result<Value, ProjectError> {
    let write = st.call.write;
    let read_only = gate::read_only(st.session, st.project)?;
    let agent = st.agent.to_string();
    let control = gate::control(st.session, st.project)?;
    let refused = control.agent_refusal(st.call.session).is_some();
    let control = control.seen_by(st.call.session);
    let v = st.project.read(st.session, |p, _| ProjectSession {
        name: p.name.clone(),
        path: p.file_status().path,
        writes: write && read_only.is_none() && !refused,
        control,
        read_only,
        agent,
        head: p.ledger.head(),
        unsaved: p.unsaved(),
        unsaved_transactions: p.unsaved_transactions(),
    })?;
    serde_json::to_value(v).map_err(|e| ProjectError::refused(format!("the project could not be written: {e}")))
}

fn history(st: &mut Host<'_>, offset: Option<u64>, limit: Option<u64>) -> Result<Value, ProjectError> {
    st.project.read(st.session, |p, _| {
        let log = p.ledger.log();
        let n = log.len();
        let limit = usize::try_from(limit.unwrap_or(DEFAULT_HISTORY).min(MAX_HISTORY)).unwrap_or(usize::MAX);
        let offset = match offset {
            Some(o) => usize::try_from(o).unwrap_or(usize::MAX).min(n),
            None => n.saturating_sub(limit),
        };
        let txs: Vec<Value> = log
            .iter()
            .skip(offset)
            .take(limit)
            .map(|t| {
                let mut v = json!(tx_summary(t));
                if let Some(o) = v.as_object_mut() {
                    o.insert("kind".into(), json!(ecad_file::history::tx_kind(t, log)));
                    o.insert("timeMs".into(), json!(t.time_ms));
                    o.insert("byAgent".into(), json!(matches!(t.author, Author::Agent(_))));
                }
                v
            })
            .collect();
        json!({
            "count": n,
            "offset": offset,
            "head": p.ledger.head(),
            "persisted": p.ledger.persisted(),
            "authors": log.iter().map(|t| logged_author_text(&t.author)).collect::<std::collections::BTreeSet<_>>(),
            "transactions": txs,
        })
    })
}
