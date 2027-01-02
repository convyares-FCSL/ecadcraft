//! ecad-mcp: ECAD over the Model Context Protocol, headless.
//!
//! One drawing session without a window, with the ECAD commands installed and one ECAD project open, as the desktop
//! app has. The protocol is craft-libs' `craft-mcp-server`; the drawing tools (`execute`, `list_commands`,
//! `inspect_drawing`, `query_entities`, `find_text`, `render`) are [`ecad_engine::agent::drawing`]. On top:
//!
//! - **a write gate** ([`policy`](ecad_engine::agent::policy)): read-only unless started with `--write`, and read-only
//!   whatever the flag when the project opened read-only. Writes reach the project only through
//!   `execute`, so every refusal, check and transaction is the one a person gets;
//! - **dry runs**: `execute` with `dry_run: true` answers what a generic command would record (its
//!   ops, what they change, its reply) and records nothing, also with writes off;
//! - **agent authorship**: every transaction the agent makes (edits, undos, redos) is recorded as
//!   `Author::Agent(<client name>)`, from the client's `initialize` (or `--agent`);
//! - **the ECAD read tools** (`ecad_project`, `ecad_history`, `ecad_inspect`, `describe_command`) and **`save`**
//!   (only with `--write`; save-as, open, new and close stay with the person);
//! - **folders** ([`ecad_engine::agent::folders`]): the two folders the server is started with, and the ones the person set in the window.
//!   Every call runs within both, so the narrower counts;
//! - **caps**: request size ([`MAX_REQUEST_BYTES`]), batch length ([`MAX_BATCH`]) and
//!   transactions per call (`MAX_TRANSACTIONS_PER_CALL`).
//!
//! **Scripts** ([`script`]): with `--script` the commands come from a file or stdin instead of a client, one `execute` call each.
//!
//! No tool takes typed command lines or scripts, or opens a file: typed lines could reach file commands and several
//! commands per call.
//!
//! **Bridged mode** ([`bridge`]): with `--connect PORT` one server is headless until
//! the ECAD window answers on the port, and bridged once one does: every call then goes to the
//! window, which runs the same gate ([`gate`]) on the person's own session between two frames,
//! recording the agent as the author for that call only. `--launch` opens the window
//! ([`launch`]). `ecad_connection` says which mode is in use.
//!
//! Excluded on purpose: several agents changing one project at once, proposals held outside the
//! log, library tools, and anything beyond loopback on this machine.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod args;
pub mod bridge;
pub mod demo;
pub mod launch;
pub mod library;
mod print_file;
pub mod script;

use std::cell::RefCell;
use std::io::{BufRead, Write};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::time::{Duration, Instant};

use craft_mcp_server::{Contents, Info, Server, Tools};
use ecad_canvas::Session;
use ecad_canvas::file_access::AutomationRoots;
use ecad_engine::agent::control::Seen;
use ecad_engine::agent::folders::{self, Folders};
use ecad_engine::agent::{
    ErrorKind, MAX_BATCH, MAX_REQUEST_BYTES, Refused, UNNAMED_AGENT, access, agent_name, drawing, gate, lately, not_offered, tools,
};
use ecad_engine::cables::views::Settings;
use ecad_engine::underlay::exchange_folder::Folder;
use ecad_engine::{Persistence, Project, ProjectError, ProjectHandle};
use ecad_model::Author;
use serde_json::{Value, json};

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const INVALID_PARAMS: i64 = -32602;

/// How the server was asked to run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// Allow writes (`--write`): ECAD commands that change the project, and `save`.
    pub write: bool,
    /// The author name to record instead of the client's own name (`--agent`).
    pub agent: Option<String>,
    /// The settings folder a headless project keeps its views and its work with no file in. None unless one is given: this crate
    /// never looks for the person's own, which only the program does.
    pub settings: Settings,
}

/// Opens the headless session and its project when the first headless call needs it
/// (`--connect`: a project the window may have open is never locked before then).
pub type Opener = Box<dyn FnMut() -> Result<(Session, ProjectHandle), Refused>>;

/// The headless session and its project.
pub(crate) struct Local {
    pub(crate) session: Session,
    pub(crate) project: ProjectHandle,
}

impl Local {
    /// With writes on, the Checks list is built beside the first calls, so that a change's reply can name the problems it
    /// made as soon as the list is there; no call waits for it.
    fn begin(&mut self, write: bool) -> Result<(), Refused> {
        if !write {
            return Ok(());
        }
        self.project.configure(&mut self.session, |p| p.pump_checks()).map(drop).map_err(Refused::from)
    }
}

/// The session, the project, the gate's settings and the bridge, shared by the server and its
/// tools.
pub(crate) struct State {
    local: Option<Local>,
    opener: Option<Opener>,
    pub(crate) write: bool,
    pub(crate) agent: String,
    /// Whether the author name was taken from a client's `initialize` (later ones are ignored).
    pub(crate) named: bool,
    /// Transactions recorded so far by the request line being answered: a batch counts as one
    /// call (`MAX_TRANSACTIONS_PER_CALL`).
    pub(crate) line_transactions: usize,
    /// Request lines answered so far (sent with bridged calls: the window counts per line).
    line: u64,
    /// `--connect`: the window's port and the mode (headless or bridged).
    link: Option<bridge::Link>,
    /// The folder a headless project's panels come back from 3D through; bridged, the window's own is used.
    exchange: Option<Folder>,
    /// The folders this server may read and write files in; none: a command that names a file is refused.
    roots: Option<Arc<AutomationRoots>>,
    /// The person's settings folder, which holds the folders they let an agent use; none: nobody set any.
    settings: Option<Settings>,
    /// This server's row in the list of what agents did lately, for its headless project, and when it was last written.
    visit: Option<(lately::Visit, Option<Instant>)>,
}

/// The shortest time between two writes of the row of what this agent did lately.
const ROW_EVERY: Duration = Duration::from_secs(10);

/// The session of a headless project: this server's agent is the only one there.
const HEADLESS: &str = "headless";

/// Said when the headless project cannot be opened any more.
fn no_local() -> Refused {
    Refused::new(ErrorKind::Failed, "the headless ECAD project could not be opened")
}

impl State {
    /// The folders the person lets an agent use, as they are now, on this computer and, bridged, as the window last said. A window that
    /// said nothing readable of them lets it use none.
    fn folders(&self) -> Vec<Folders> {
        let set = self.settings.as_ref().map(|s| access::load(s).folders);
        let bridged = self.link.as_ref().filter(|l| l.mode == bridge::Mode::Bridged).and_then(|l| l.hello.as_ref());
        let window = bridged.map(|h| h.get("folders").and_then(Folders::from_json).unwrap_or_else(Folders::nothing));
        set.into_iter().chain(window).collect()
    }

    /// Run `f` on the headless session and project, within the folders.
    fn within<T>(&mut self, f: impl FnOnce(&mut Session, &ProjectHandle) -> T) -> Result<T, Refused> {
        let (set, roots) = (self.folders(), self.roots.clone());
        let l = self.local()?;
        let project = l.project.clone();
        folders::within(&set.iter().collect::<Vec<_>>(), roots.as_ref(), &mut l.session, Some(&project), |s| f(s, &project))
    }

    /// The headless project was just used, and `changes` more changes were made to it.
    fn visited(&mut self, changes: usize) {
        let Some(l) = self.local.as_mut().filter(|_| self.settings.is_some()) else { return };
        let Ok(project) = l.project.read(&mut l.session, |p, _| p.name.clone()) else { return };
        let now = ecad_engine::project::now_ms().unwrap_or(0);
        let (row, _) = self.visit.get_or_insert_with(|| {
            (lately::Visit { agent: self.agent.clone(), project: String::new(), changes: 0, began_ms: now, last_ms: now }, None)
        });
        (row.agent, row.project, row.last_ms) = (self.agent.clone(), project, now);
        row.changes += changes;
        self.note_visit(changes > 0 && row_due(self.visit.as_ref()));
    }

    /// Write the row of what this agent did, when it is `due` or was never written.
    fn note_visit(&mut self, due: bool) {
        let (Some(settings), Some((row, written))) = (&self.settings, self.visit.as_mut()) else { return };
        if due || written.is_none() {
            *written = Some(Instant::now());
            if let Err(e) = lately::note(settings, row.clone()) {
                eprintln!("ecad-mcp: the list of what agents did lately could not be written: {e}");
            }
        }
    }

    /// The headless session and project, opened on first use.
    fn local(&mut self) -> Result<&mut Local, Refused> {
        if self.local.is_none() {
            let open = self.opener.as_mut().ok_or_else(no_local)?;
            let (mut session, project) = open()?;
            let (name, exchange) = (self.agent.clone(), self.exchange.clone());
            project.configure(&mut session, |p| {
                p.caller.author = Author::Agent(name);
                p.storage.exchange_folder = exchange;
            })?;
            let mut local = Local { session, project };
            local.begin(self.write)?;
            self.local = Some(local);
        }
        self.local.as_mut().ok_or_else(no_local)
    }

    /// Whether the next call goes to the window (probing while undecided). Bridging closes the
    /// headless project, so its file's writer lock is released.
    fn bridged(&mut self) -> Result<bool, Refused> {
        let (agent, write) = (self.agent.clone(), self.write);
        let b = match self.link.as_mut() {
            None => false,
            Some(l) => l.decide(&agent, write)?,
        };
        if b {
            self.local = None;
        }
        Ok(b)
    }

    /// A `--connect` server keeps a headless project **file** open only once headless has
    /// recorded something (it then sticks). Until then the file is closed after every request
    /// line, so it is not locked while the person opens it in the window. A
    /// project in memory locks nothing and stays open.
    fn release_unstuck(&mut self) {
        if !self.link.as_ref().is_some_and(|l| l.mode != bridge::Mode::Headless { stuck: true }) {
            return;
        }
        let file = self.local.as_mut().is_some_and(|l| l.project.read(&mut l.session, |p, _| p.file_status().path.is_some()).unwrap_or(true));
        if file {
            self.local = None;
        }
    }

    /// Headless recorded something: it never bridges from now on.
    fn stick_headless(&mut self) {
        if let Some(l) = self.link.as_mut() {
            l.stick_headless();
        }
    }

    /// Why the headless project cannot be written, if it cannot.
    ///
    /// # Errors
    /// [`UNREADABLE`](ecad_engine::agent::UNREADABLE) when the project cannot be read.
    pub(crate) fn read_only(&mut self) -> Result<Option<String>, Refused> {
        let l = self.local()?;
        Ok(gate::read_only(&mut l.session, &l.project)?)
    }

    /// Whether writes are on, without probing: the window's answer when bridged, else `--write`
    /// and a project known to be writable (before the headless project is open: `--write`).
    pub(crate) fn writes(&mut self) -> bool {
        if let Some(l) = &self.link {
            if l.mode == bridge::Mode::Bridged {
                return l.hello.as_ref().and_then(|h| h.get("writes")).and_then(Value::as_bool).unwrap_or(false);
            }
            if self.local.is_none() {
                return self.write;
            }
        }
        self.write && matches!(self.read_only(), Ok(None))
    }

    /// Record the agent's name as the author of the project's next transactions.
    pub(crate) fn set_agent(&mut self, name: &str) -> Result<(), Refused> {
        let name = agent_name(name);
        if let Some(l) = self.local.as_mut() {
            l.project.configure(&mut l.session, |p| p.caller.author = Author::Agent(name.clone()))?;
        }
        self.agent = name;
        Ok(())
    }

    /// `engine.execute` through the gate, headless.
    fn execute_local(&mut self, p: &Value) -> Result<Value, Refused> {
        let write = self.write;
        let mut used = self.line_transactions;
        let name = self.agent.clone();
        let mut call = gate::Call { session: HEADLESS, name: &name, write, refusal: None, line_transactions: &mut used, owned: None };
        let r = self.within(|s, project| gate::execute(s, project, &mut call, p));
        let changes = used.saturating_sub(self.line_transactions);
        if changes > 0 {
            self.stick_headless();
        }
        self.line_transactions = used;
        if r.is_ok() {
            self.visited(changes);
        }
        r?.map_err(Refused::from)
    }

    /// A command (`engine.execute`, through the gate) or a read of the drawing, headless or bridged.
    fn call(&mut self, method: &str, p: Value) -> Result<Value, Refused> {
        if self.bridged()? {
            let (agent, write, line) = (self.agent.clone(), self.write, self.line);
            let l = self.link.as_mut().ok_or_else(no_local)?;
            return l.call(method, p, &agent, write, line);
        }
        if method == "engine.execute" {
            return self.execute_local(&p);
        }
        let r = self.within(|s, _| drawing::read(s, method, &p))?;
        self.visited(0);
        r.map_err(Refused::from)
    }

    /// A drawing tool ([`drawing::TOOLS`]), headless or bridged. `Err` is a protocol error (its arguments); a failing
    /// tool is an `isError` result.
    fn drawing_tool(&mut self, name: &str, args: &Value) -> Result<Value, Refused> {
        let a = drawing::arguments(name, args)?;
        let command = |command: &str, params: Value| json!({"command": command, "params": params});
        let r = match name {
            "execute" => {
                let params = Some(&a["params"]).filter(|p| !p.is_null()).cloned().unwrap_or_else(|| json!({}));
                match print_file::asked(&a["command"], &params, &a["dry_run"]).filter(|_| self.roots.is_some()) {
                    Some(file) => self.print_to(file, params),
                    None => self.call("engine.execute", json!({"command": a["command"], "params": params, "dry_run": a["dry_run"]})),
                }
            }
            "query_entities" => self.call("engine.execute", command("entities", a)),
            "find_text" => self.call("engine.execute", command("texts", a)),
            "inspect_drawing" => self.call("drawing.inspect", a),
            "list_commands" => self.call("engine.commands", json!({})).map(|list| {
                let list = a["filter"].as_str().map_or_else(|| list.clone(), |f| drawing::matching(list.clone(), f));
                tools::agent_commands(list, a["all"].as_bool().unwrap_or(false))
            }),
            "render" if !a["path"].is_null() => {
                Err(Refused::new(ErrorKind::NotAllowed, "Refused: `render` returns the image; agents cannot write files. Nothing was written."))
            }
            "render" => return Ok(picture(self.call("ui.render", a))),
            other => return Err(unknown_tool(other)),
        };
        Ok(r.map_or_else(|e| tools::err_text(&e), |v| tools::text(&v)))
    }

    /// What `ecad_connection` says.
    fn connection(&mut self) -> Value {
        let agent = self.agent.clone();
        // A headless project that is not open yet is nobody's: the agent's next change takes control.
        let headless = self.local.as_mut().and_then(|l| l.project.read(&mut l.session, |p, _| p.caller.control.seen_by(HEADLESS)).ok());
        let headless = json!(headless.unwrap_or(Seen::Person));
        match &self.link {
            None => json!({"mode": "headless", "port": null, "app": null, "agent": agent, "session": null, "control": headless}),
            Some(l) => {
                let app = (l.mode == bridge::Mode::Bridged).then(|| l.hello.clone()).flatten();
                let control = app.as_ref().and_then(|h| h.get("control")).cloned().unwrap_or(headless);
                json!({"mode": l.mode.word(), "port": l.port, "app": app, "agent": agent, "session": l.session, "control": control})
            }
        }
    }

    /// An ECAD tool (or `ecad_connection` and `screenshot`), headless or bridged. `Err` is a
    /// protocol error; a failing tool is an `isError` result.
    fn tool(&mut self, name: &str, args: &Value) -> Result<Value, Refused> {
        if name == "ecad_connection" {
            // Asking which mode is in use decides it, as any other call would. The window is asked again: who has control
            // changes while the agent waits.
            let (agent, write) = (self.agent.clone(), self.write);
            let bridged = match self.bridged() {
                Ok(b) => b,
                Err(e) => return Ok(tools::err_text(&e)),
            };
            // A window that does not answer any more is said as no app, and nobody's control is known.
            let gone = self.link.as_mut().filter(|_| bridged).is_some_and(|l| l.say_hello(&agent, write).is_err());
            let mut said = self.connection();
            if gone {
                said["app"] = Value::Null;
                said["control"] = Value::Null;
            }
            return Ok(tools::text(&said));
        }
        let bridged = match self.bridged() {
            Ok(b) => b,
            Err(e) => return Ok(tools::err_text(&e)),
        };
        if name == "screenshot" {
            if !bridged {
                return Ok(tools::err_text(&Refused::new(ErrorKind::not_found("window"), tools::NO_WINDOW)));
            }
            return Ok(picture(self.call("ui.screenshot", json!({}))));
        }
        if bridged {
            let (agent, write, line) = (self.agent.clone(), self.write, self.line);
            let l = self.link.as_mut().ok_or_else(no_local)?;
            return match l.tool(name, args.clone(), &agent, write, line) {
                Ok(r) => r,
                Err(e) => Ok(tools::err_text(&e)),
            };
        }
        let (write, agent) = (self.write, self.agent.clone());
        let mut used = self.line_transactions;
        let call = gate::Call { session: HEADLESS, name: &agent, write, refusal: None, line_transactions: &mut used, owned: None };
        let r = self.within(|session, project| tools::call(&mut tools::Host { session, project, call, agent: &agent }, name, args));
        let r = match r {
            Ok(r) => r,
            Err(e) => return Ok(tools::err_text(&e)),
        };
        self.visited(0);
        if name == "save" && r.as_ref().is_ok_and(|v| v.get("isError").is_none()) {
            self.stick_headless();
        }
        r.map_err(Refused::from)
    }
}

/// A picture's reply (`pngBase64`) as a tool result.
fn picture(r: Result<Value, Refused>) -> Value {
    match r {
        Ok(v) => match v["pngBase64"].as_str() {
            Some(data) => json!({"content": [{"type": "image", "data": data, "mimeType": "image/png"}]}),
            None => tools::text(&v),
        },
        Err(e) => tools::err_text(&e),
    }
}

/// Said when a call arrives while another is still using the session (not expected over stdio).
const BUSY: &str = "the ECAD session is busy with another call";

fn busy() -> Refused {
    Refused::new(ErrorKind::Busy, BUSY)
}

fn unknown_tool(name: &str) -> Refused {
    Refused::new(ErrorKind::not_found("tool"), not_offered(name))
}

/// The resources: the active page's drawing, and the commands an agent may run.
const DRAWING_URI: &str = "ecad://drawing";
const COMMANDS_URI: &str = "ecad://commands";

/// The server's tools and resources, over the shared state.
struct Shared(Rc<RefCell<State>>);

impl Shared {
    /// Run tool `name`. `Err` is a protocol error: an unknown tool, or arguments that do not fit.
    fn run(&self, name: &str, args: &Value) -> Result<Value, Refused> {
        let mut st = self.0.try_borrow_mut().map_err(|_| busy())?;
        if tools::is_ecad_tool(name) && (name != "screenshot" || st.link.is_some()) {
            st.tool(name, args)
        } else if drawing::TOOLS.contains(&name) {
            st.drawing_tool(name, args)
        } else {
            Err(unknown_tool(name))
        }
    }
}

impl Tools for Shared {
    fn instructions(&self) -> String {
        self.0.try_borrow_mut().map_or_else(
            |_| BUSY.to_string(),
            |mut st| {
                let writes = st.writes();
                tools::instructions(writes, &st.agent, st.link.is_some())
            },
        )
    }
    fn list(&mut self) -> Vec<Value> {
        let Ok(mut st) = self.0.try_borrow_mut() else { return Vec::new() };
        let writes = st.writes();
        let mut list = drawing::definitions(writes);
        list.extend(tools::definitions(writes, st.link.is_some()));
        list
    }
    fn call(&mut self, name: &str, args: &Value) -> Value {
        self.run(name, args).unwrap_or_else(|e| tools::err_text(&e))
    }
    fn resources(&self) -> Vec<Value> {
        vec![
            json!({"uri": DRAWING_URI, "name": "Active drawing", "mimeType": "application/json"}),
            json!({"uri": COMMANDS_URI, "name": "Command catalog", "mimeType": "application/json"}),
        ]
    }
    fn read_resource(&mut self, uri: &str) -> Option<Result<Contents, String>> {
        let method = match uri {
            DRAWING_URI => "drawing.inspect",
            COMMANDS_URI => "engine.commands",
            _ => return None,
        };
        let read = self.0.try_borrow_mut().map_err(|_| busy()).and_then(|mut st| st.call(method, json!({})));
        Some(read.map_err(String::from).map(|v| Contents::json(&if uri == COMMANDS_URI { tools::agent_commands(v, false) } else { v })))
    }
}

fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// The ECAD MCP server: the ECAD project, gate and tools over MCP.
pub struct EcadMcp {
    inner: Server<Shared>,
    state: Rc<RefCell<State>>,
    agent_override: Option<String>,
}

/// Install the ECAD commands, or say why they are missing.
fn install() -> Result<(), Refused> {
    ecad_engine::install();
    if ecad_canvas::find_command("wire").is_none() {
        return Err(Refused::new(ErrorKind::Failed, "the ECAD commands could not be installed (the command list was built first)"));
    }
    Ok(())
}

/// Whether the row of what this agent did may be written again.
fn row_due(visit: Option<&(lately::Visit, Option<Instant>)>) -> bool {
    visit.is_some_and(|(_, written)| written.is_none_or(|w| w.elapsed() >= ROW_EVERY))
}

/// Open the project file at `path` headless; also what opening found, in words.
fn open_local(path: &str, write: bool, settings: Settings) -> Result<(Session, ProjectHandle, String), Refused> {
    install()?;
    let path = ecad_engine::normalize(path).map_err(|e| Refused::new(ErrorKind::NeedsValue, e.to_string()))?;
    let mut session = Session::empty();
    // Writes off: the file is opened for reading only, so it is never changed, not even by the
    // database's own bookkeeping (a project file is a redb database).
    let seed = ecad_engine::session_seed();
    let (project, summary) = if write {
        ProjectHandle::open_file_in(&mut session, &path, seed, settings.clone())
    } else {
        ProjectHandle::open_file_read_only(&mut session, &path, seed, settings.clone())
    }
    .map_err(ProjectError::from)?;
    project.configure(&mut session, |p| here(p, settings))?;
    Ok((session, project, summary))
}

/// Create the project file at `path` headless (it must not exist yet), saved straight away.
fn create_local(path: &str, settings: Settings) -> Result<(Session, ProjectHandle), Refused> {
    install()?;
    let path = ecad_engine::normalize(path).map_err(|e| Refused::new(ErrorKind::NeedsValue, e.to_string()))?;
    if std::path::Path::new(&path).exists() {
        return Err(Refused::new(ErrorKind::InUse { by: path.clone() }, format!("{path} already exists; open it without --create")));
    }
    if let Some(dir) = std::path::Path::new(&path).parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        return Err(Refused::new(
            ErrorKind::not_found("folder"),
            format!("the folder {} does not exist; create it first. Nothing was written.", dir.display()),
        ));
    }
    let mut session = Session::empty();
    let name = std::path::Path::new(&path).file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let project = Project::create_with(&mut session, &name, ecad_engine::session_seed(), Persistence::File)?;
    project.configure(&mut session, |p| here(p, settings))?;
    session.execute("saveas", &json!({ "path": path })).map_err(|e| Refused::new(ErrorKind::Failed, e.to_string()))?;
    Ok((session, project))
}

/// Gives `p` what this computer has: the person's settings and its libraries, which are read meanwhile.
fn here(p: &mut Project, settings: Settings) {
    let installed = std::env::current_exe().ok().and_then(|p| ecad_engine::libraries::installed_with(&p));
    let shelf = ecad_engine::libraries::Shelf::with_installed(settings.clone(), installed);
    shelf.look();
    (p.display.view_settings, p.display.libraries) = (settings, shelf);
}

/// A new project in memory, headless.
fn memory_local(name: &str, seed: u64, settings: Settings) -> Result<(Session, ProjectHandle), Refused> {
    install()?;
    let mut session = Session::empty();
    let project = Project::create_with(&mut session, name, seed, Persistence::File)?;
    project.configure(&mut session, |p| here(p, settings))?;
    Ok((session, project))
}

/// What opens the headless project for a `--connect` server: `project` (created first with
/// `create`), else an unsaved project in memory.
pub fn opener(project: Option<String>, create: bool, write: bool, settings: Settings) -> Opener {
    let mut created = false;
    Box::new(move || match project.as_deref() {
        Some(p) if create && !created => {
            created = true;
            create_local(p, settings.clone())
        }
        Some(p) => open_local(p, write, settings.clone()).map(|(h, pr, _)| (h, pr)),
        None => memory_local("Untitled", ecad_engine::session_seed(), settings.clone()),
    })
}

impl EcadMcp {
    fn build(local: Option<Local>, opener: Option<Opener>, link: Option<bridge::Link>, opts: Options) -> Result<Self, String> {
        let state = Rc::new(RefCell::new(State {
            local,
            opener,
            write: opts.write,
            agent: String::new(),
            named: false,
            line_transactions: 0,
            line: 0,
            link,
            exchange: None,
            roots: None,
            settings: None,
            visit: None,
        }));
        let live = state.try_borrow().is_ok_and(|s| s.link.is_some());
        let info = Info {
            name: "ecad",
            title: if live { "ECAD" } else { "ECAD (headless)" },
            version: env!("CARGO_PKG_VERSION"),
            max_line: MAX_REQUEST_BYTES,
        };
        let inner = Server::new(info, Shared(Rc::clone(&state)));
        let mut me = EcadMcp { inner, state, agent_override: opts.agent.clone() };
        // No agent edit is ever recorded as the person's, even before `initialize`.
        let name = opts.agent.unwrap_or_else(|| UNNAMED_AGENT.to_string());
        me.state_mut()?.set_agent(&name)?;
        Ok(me)
    }

    fn with(session: Session, project: ProjectHandle, opts: Options) -> Result<Self, String> {
        let mut local = Local { session, project };
        local.begin(opts.write)?;
        Self::build(Some(local), None, None, opts)
    }

    /// A `--connect` server: headless until an ECAD window answers on `port`, bridged
    /// once one does; `opener` opens the headless project at the first headless call. With
    /// `launch`, a call that finds no window opens one first.
    ///
    /// # Errors
    /// The ECAD commands could not be installed.
    pub fn connect(port: u16, launch: bool, opener: Opener, opts: Options) -> Result<Self, String> {
        install()?;
        Self::build(None, Some(opener), Some(bridge::Link::new(port, launch)), opts)
    }

    /// Open the project file at `path` (`~` and a missing `.ecadproj` are handled as in the desktop app).
    /// Returns the server and what opening found, in words. A project another session is editing,
    /// or a damaged one, opens read-only: writes are then refused whatever `opts.write` says.
    ///
    /// # Errors
    /// The path is refused, or the file cannot be opened.
    pub fn open(path: &str, opts: Options) -> Result<(Self, String), String> {
        let (session, project, summary) = open_local(path, opts.write, opts.settings.clone())?;
        Ok((Self::with(session, project, opts)?, summary))
    }

    /// Create a new project and save it as `path` straight away (the person's explicit Save As,
    /// recorded as the person's). The file must not exist yet.
    ///
    /// # Errors
    /// The path is refused, the file exists, or creating or saving failed.
    pub fn create(path: &str, opts: Options) -> Result<Self, String> {
        let (session, project) = create_local(path, opts.settings.clone())?;
        Self::with(session, project, opts)
    }

    /// A new project in memory, never saved (`save` says it needs a file), with the ID seed given:
    /// two servers with the same seed allocate the same IDs.
    ///
    /// # Errors
    /// The project could not be created.
    pub fn in_memory(name: &str, seed: u64, opts: Options) -> Result<Self, String> {
        let (session, project) = memory_local(name, seed, opts.settings.clone())?;
        Self::with(session, project, opts)
    }

    fn state_mut(&mut self) -> Result<std::cell::RefMut<'_, State>, String> {
        self.state.try_borrow_mut().map_err(|_| BUSY.to_string())
    }

    /// Run `f` with the headless session and the project, for embedders and tests (the agent
    /// never gets this). Opens the headless project if it is not open yet.
    ///
    /// # Errors
    /// The session is busy, or the headless project cannot be opened.
    pub fn with_session<R>(&mut self, f: impl FnOnce(&mut Session, &ProjectHandle) -> R) -> Result<R, String> {
        let mut st = self.state_mut()?;
        let l = st.local()?;
        Ok(f(&mut l.session, &l.project))
    }

    /// Take the drawings of panels from 3D from `folder`, laid out as the exchange folder is (`<project>/+CP1.panel-drawing.json`). The
    /// program sets it from `--automation-read-root`; an agent never names it.
    ///
    /// # Errors
    /// The session is busy, or the project cannot be reached.
    pub fn set_exchange_folder(&mut self, folder: &std::path::Path) -> Result<(), String> {
        let folder = Folder::at(folder);
        let mut st = self.state_mut()?;
        st.exchange = Some(folder.clone());
        match st.local.as_mut() {
            Some(l) => l.project.configure(&mut l.session, |p| p.storage.exchange_folder = Some(folder)).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Let commands write files under the write folder of `roots`: the PDF of `printbook`. The program sets it from
    /// `--automation-write-root`; an agent never names the folder.
    ///
    /// # Errors
    /// The session is busy.
    pub fn set_roots(&mut self, roots: Option<Arc<AutomationRoots>>) -> Result<(), String> {
        self.state_mut()?.roots = roots;
        Ok(())
    }

    /// Hold the agent to the folders the person set in the window, read from `settings` at every call, and keep there what it did
    /// lately. The program sets it; an agent never names either.
    ///
    /// # Errors
    /// The session is busy.
    pub fn use_settings(&mut self, settings: Settings) -> Result<(), String> {
        self.state_mut()?.settings = Some(settings);
        Ok(())
    }

    /// Whether writes are on (`--write` and a writable project; bridged: the window's answer).
    pub fn writes(&mut self) -> bool {
        self.state_mut().is_ok_and(|mut s| s.writes())
    }

    /// The author name the agent's transactions are recorded with.
    pub fn agent(&self) -> String {
        self.state.try_borrow().map(|s| s.agent.clone()).unwrap_or_default()
    }

    /// The mode of a `--connect` server (`None` for a headless-only server).
    pub fn mode(&self) -> Option<bridge::Mode> {
        self.state.try_borrow().ok().and_then(|s| s.link.as_ref().map(|l| l.mode))
    }

    /// Tell the window this server is going (`ecad.bye`, best effort). Called when input closes.
    pub fn bye(&mut self) {
        if let Err(e) = self.leave() {
            eprintln!("ecad-mcp: {e}");
        }
    }

    /// Write what the project's file lacks, and say `ecad.bye` when bridged.
    ///
    /// # Errors
    /// The file could not take the changes, in words that say where they are.
    pub(crate) fn leave(&mut self) -> Result<(), String> {
        let mut s = self.state_mut()?;
        s.note_visit(true);
        let written = match s.local.as_mut() {
            Some(l) => l.project.write_rest(&mut l.session).map_err(|e| l.project.left_with(&mut l.session, &e)),
            None => Ok(()),
        };
        if let Some(l) = s.link.as_mut() {
            l.bye();
        }
        written
    }

    /// The next line of `lines` and whether it was too long, `None` at the end; the project's file is written while waiting.
    pub(crate) fn next_line(&mut self, lines: &Receiver<ReadLine>) -> std::io::Result<Option<(Vec<u8>, bool)>> {
        loop {
            let next = match self.write_when_due() {
                None => lines.recv().map_err(|_| RecvTimeoutError::Disconnected),
                Some(again) => lines.recv_timeout(again),
            };
            match next {
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Ok(read) => return read,
            }
        }
    }

    /// Serve newline-delimited JSON-RPC until `input` closes, then write what the project's file lacks and say
    /// `ecad.bye` when bridged. A
    /// line longer than [`MAX_REQUEST_BYTES`] is answered with an Invalid Request error and
    /// skipped. `input` is read on a thread of its own, so that the project's file is written between requests too.
    ///
    /// # Errors
    /// Reading `input` or writing `output` failed.
    pub fn serve(&mut self, input: impl BufRead + Send + 'static, mut output: impl Write) -> std::io::Result<()> {
        let lines = read_ahead(input)?;
        while let Some((line, over)) = self.next_line(&lines)? {
            let reply = if over {
                Some(error(Value::Null, INVALID_REQUEST, format!("request too large (over {MAX_REQUEST_BYTES} bytes)")).to_string())
            } else {
                match std::str::from_utf8(&line) {
                    Ok(text) => self.handle_line(text),
                    Err(_) => Some(error(Value::Null, PARSE_ERROR, "parse error: the request is not UTF-8").to_string()),
                }
            };
            if let Some(reply) = reply {
                output.write_all(reply.as_bytes())?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
        }
        self.bye();
        Ok(())
    }

    /// A new request line starts: it is one call for the transaction cap, batches included.
    fn new_line(&mut self) {
        if let Ok(mut st) = self.state_mut() {
            st.line_transactions = 0;
            st.line = st.line.wrapping_add(1);
        }
    }

    /// Answer one request line (a message or a batch); `None` for notifications and responses.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let line = line.trim();
        if line.is_empty() {
            return None;
        }
        if line.len() > MAX_REQUEST_BYTES {
            return Some(error(Value::Null, INVALID_REQUEST, format!("request too large (over {MAX_REQUEST_BYTES} bytes)")).to_string());
        }
        self.new_line();
        let mut reply = match serde_json::from_str::<Value>(line) {
            Ok(Value::Array(batch)) if batch.is_empty() => Some(error(Value::Null, INVALID_REQUEST, "empty batch")),
            Ok(Value::Array(batch)) if batch.len() > MAX_BATCH => {
                Some(error(Value::Null, INVALID_REQUEST, format!("batch too long (at most {MAX_BATCH} messages)")))
            }
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.into_iter().filter_map(|m| self.handle_one(m)).collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(msg) => self.handle_one(msg),
            Err(e) => Some(error(Value::Null, PARSE_ERROR, format!("parse error: {e}"))),
        };
        self.end_line(reply.as_mut());
        reply.map(|r| r.to_string())
    }

    /// Answer one JSON-RPC message, as one call (its own request line).
    pub fn handle(&mut self, msg: Value) -> Option<Value> {
        self.new_line();
        let mut r = self.handle_one(msg);
        self.end_line(r.as_mut());
        r
    }

    /// A request line is about to be answered: what it changed is on the disk first, and `reply` says so when it cannot be.
    fn end_line(&mut self, reply: Option<&mut Value>) {
        if let Ok(mut st) = self.state_mut() {
            if let Some(l) = st.local.as_mut()
                && let Err(e) = l.project.keep_changes(&mut l.session)
                && let Some(reply) = reply
            {
                match reply {
                    Value::Array(batch) => batch.iter_mut().for_each(|r| tools::say_not_kept(r, &e.to_string())),
                    r => tools::say_not_kept(r, &e.to_string()),
                }
            }
            st.release_unstuck();
        }
        self.write_when_due();
    }

    /// Write the headless project's file when it is due, as the window does each frame. Returns when to look again.
    fn write_when_due(&mut self) -> Option<Duration> {
        let mut st = self.state_mut().ok()?;
        let l = st.local.as_mut()?;
        l.project.autosave(&mut l.session, Instant::now())
    }

    /// Answer one message of the request line being answered.
    fn handle_one(&mut self, msg: Value) -> Option<Value> {
        let method = msg.get("method").and_then(Value::as_str).map(str::to_string);
        let (Some(method), Some(id)) = (method, msg.get("id").cloned()) else { return self.inner.handle(msg) };
        let params = msg.get("params").cloned().unwrap_or(Value::Null);
        match method.as_str() {
            "initialize" => {
                // The first `initialize` names the author; later ones never rename it.
                let client = params.pointer("/clientInfo/name").and_then(Value::as_str).unwrap_or(UNNAMED_AGENT);
                let name = self.agent_override.clone().unwrap_or_else(|| client.to_string());
                let named = self.state_mut().and_then(|mut s| {
                    if s.named {
                        return Ok(());
                    }
                    s.set_agent(&name)?;
                    s.named = true;
                    Ok(())
                });
                if let Err(e) = named {
                    return Some(error(id, -32603, e));
                }
                self.inner.handle(msg)
            }
            "tools/call" => {
                // Answered here, as arguments that do not fit are a protocol error (-32602), not a tool's result.
                let Some(name) = params.get("name").and_then(Value::as_str) else { return self.inner.handle(msg) };
                let args = params.get("arguments").cloned().unwrap_or(Value::Null);
                Some(match self.inner.tools().run(name, &args) {
                    Ok(v) => craft_mcp_server::response(id, v),
                    Err(m) => {
                        let mut r = error(id, INVALID_PARAMS, m.error);
                        r["error"]["data"] = serde_json::to_value(m.kind).unwrap_or_default();
                        r
                    }
                })
            }
            _ => self.inner.handle(msg),
        }
    }
}

/// A line read from the input and whether it was too long, or `None` at its end.
pub(crate) type ReadLine = std::io::Result<Option<(Vec<u8>, bool)>>;

/// The lines of `input`, read on a thread of its own, one line ahead at most.
pub(crate) fn read_ahead(mut input: impl BufRead + Send + 'static) -> std::io::Result<Receiver<ReadLine>> {
    let (tx, lines) = sync_channel(0);
    std::thread::Builder::new().name("ecad-mcp-input".into()).spawn(move || {
        loop {
            let mut line = Vec::new();
            let read = read_line_capped(&mut input, &mut line, MAX_REQUEST_BYTES).map(|(read, over)| (read > 0).then_some((line, over)));
            let more = matches!(read, Ok(Some(_)));
            if tx.send(read).is_err() || !more {
                return;
            }
        }
    })?;
    Ok(lines)
}

/// Read one line into `buf` (newline included), keeping at most `max` bytes: a longer line is
/// still consumed, but dropped. Returns the bytes read (0 at the end of input) and whether the
/// line was too long.
fn read_line_capped(r: &mut impl BufRead, buf: &mut Vec<u8>, max: usize) -> std::io::Result<(usize, bool)> {
    let mut total = 0usize;
    let mut over = false;
    loop {
        let avail = match r.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        if avail.is_empty() {
            return Ok((total, over));
        }
        let (chunk, done) = match avail.iter().position(|b| *b == b'\n') {
            Some(i) => (avail.get(..=i).unwrap_or(avail), true),
            None => (avail, false),
        };
        let len = chunk.len();
        if !over {
            if buf.len().saturating_add(len) > max.saturating_add(1) {
                over = true;
                buf.clear();
                buf.shrink_to_fit();
            } else {
                buf.extend_from_slice(chunk);
            }
        }
        total = total.saturating_add(len);
        r.consume(len);
        if done {
            return Ok((total, over));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_lines_are_consumed_but_not_kept() {
        let input = format!("{}\n{{}}\n", "x".repeat(100));
        let mut r = std::io::Cursor::new(input.into_bytes());
        let mut buf = Vec::new();
        assert_eq!(read_line_capped(&mut r, &mut buf, 10).ok(), Some((101, true)));
        assert!(buf.is_empty());
        buf.clear();
        assert_eq!(read_line_capped(&mut r, &mut buf, 10).ok(), Some((3, false)));
        assert_eq!(buf, b"{}\n");
    }

    #[test]
    fn agent_names() {
        assert_eq!(agent_name("  claude-code\n"), "claude-code");
        assert_eq!(agent_name("\u{7}"), UNNAMED_AGENT);
        assert_eq!(agent_name(&"a".repeat(500)).chars().count(), ecad_engine::agent::MAX_AGENT_NAME);
    }
}
