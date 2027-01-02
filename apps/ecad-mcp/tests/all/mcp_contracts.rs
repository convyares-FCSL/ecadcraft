//! Acceptance of ECAD over MCP, headless. Every test drives the server through JSON-RPC
//! lines (the stdio framing), in-process; `stdio_*` spawns the built binary.
//!
//! They cover: the tools and commands listed; the documented examples give the JSON forms'
//! transactions with an agent author, and `u` undoes each in one step; writes off refuse every
//! write; raw canvas commands cannot get round ECAD's refusals; save only with `--write`;
//! hostile input; the binary over real stdio (run by CI on Linux and Windows).

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

use crate::common::writer;
use ecad_canvas::Session;
use ecad_engine::agent::MAX_BATCH;
use ecad_engine::agent::MAX_REQUEST_BYTES;
use ecad_engine::agent::policy;
use ecad_engine::cables::views::{SETTINGS_ENV, Settings};
use ecad_engine::{Persistence, Project, ProjectHandle};
use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, Document, Transaction};
use serde_json::{Value, json};

pub(crate) const AGENT: &str = "test-agent";
const SEED: u64 = 0x0E_CAD0_0110;

pub(crate) struct Client {
    pub(crate) s: EcadMcp,
    next: u64,
}

impl Client {
    pub(crate) fn new(s: EcadMcp) -> Self {
        let mut c = Client { s, next: 1 };
        let r = c.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": AGENT, "version": "1"}}));
        assert!(r.get("result").is_some(), "{r}");
        assert!(c.s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        c.no_settings();
        c
    }

    /// Cable views are remembered nowhere in these tests.
    fn no_settings(&mut self) {
        self.s.with_session(|s, p| p.configure(s, |p| p.display.view_settings = ecad_engine::cables::views::Settings::none())).unwrap().unwrap();
    }

    pub(crate) fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let line = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string();
        let reply = self.s.handle_line(&line).expect("a reply");
        let v: Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(v["id"], json!(id));
        v
    }

    /// A tool call's `result` (the call must not be a protocol error).
    pub(crate) fn call(&mut self, tool: &str, args: Value) -> Value {
        let r = self.request("tools/call", json!({"name": tool, "arguments": args}));
        assert!(r.get("error").is_none(), "{tool} {r}");
        r["result"].clone()
    }

    /// A successful tool call's JSON.
    pub(crate) fn ok(&mut self, tool: &str, args: Value) -> Value {
        let r = self.call(tool, args.clone());
        assert_ne!(r["isError"], json!(true), "{tool} {args}: {r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// A refused tool call's message.
    pub(crate) fn refused(&mut self, tool: &str, args: Value) -> String {
        let r = self.call(tool, args.clone());
        assert_eq!(r["isError"], json!(true), "{tool} {args} should be refused: {r}");
        r["content"][0]["text"].as_str().unwrap().to_string()
    }

    /// Give device `component` (hex id) the tag state `state`, keeping its bare tag: the `tag` key takes the
    /// state and the tag as one value.
    pub(crate) fn set_tag_state(&mut self, component: &Value, state: &str) -> Value {
        let props = self.exec("deviceprops", json!({"device": component}));
        let value = json!({"state": state, "tag": props["tag"]["tag"]}).to_string();
        self.exec("setprop", json!({"device": component, "key": "tag", "value": value}))
    }

    pub(crate) fn exec(&mut self, command: &str, params: Value) -> Value {
        self.ok("execute", json!({"command": command, "params": params}))
    }

    pub(crate) fn log(&mut self) -> Vec<Transaction> {
        self.s.with_session(|s, p| p.read(s, |p, _| p.ledger.full_log().unwrap()).unwrap()).unwrap()
    }

    pub(crate) fn doc(&mut self) -> Document {
        self.s.with_session(|s, p| p.read(s, |p, _| p.ledger.document().clone()).unwrap()).unwrap()
    }

    /// Connection points at `at` on the active page (a wire runs between two connection points):
    /// one drawn device holding one point per place, committed straight to the ledger by the
    /// person. Returns the points, in the order given.
    pub(crate) fn points_at(&mut self, at: &[(f64, f64)]) -> Vec<ecad_model::ConnectionPointId> {
        use ecad_model::{ConnectionPoint, ConnectionPointId, Device, DeviceId, Form, Op, Pt, Representation, RepresentationId, Subject};
        let at = at.to_vec();
        self.s
            .with_session(|s, p| {
                p.configure(s, |p| {
                    let page = p.active_page().unwrap_or(p.ledger.document().page_order()[0]);
                    let device: DeviceId = p.ids.fresh();
                    let mut ops = vec![Op::CreateDevice { id: device, device: Device::default() }];
                    let mut cps = std::collections::BTreeMap::new();
                    let mut out = Vec::new();
                    for (i, (x, y)) in at.iter().enumerate() {
                        let t: ConnectionPointId = p.ids.fresh();
                        ops.push(Op::AddConnectionPoint {
                            id: t,
                            connection_point: ConnectionPoint {
                                owner: device.into(),
                                label: Some((i + 1).to_string().parse().unwrap()),
                                key: None,
                                accepts: Default::default(),
                                polarity: None,
                                protective_earth: false,
                                not_used: false,
                                heading: None,
                                seat: None,
                                test_pulse: None,
                                role: None,
                            },
                        });
                        cps.insert(t, Pt::new(*x, *y));
                        out.push(t);
                    }
                    let rep: RepresentationId = p.ids.fresh();
                    ops.push(Op::LinkRepresentation {
                        id: rep,
                        rep: Representation {
                            texts: Default::default(),
                            description: None,
                            subject: Subject::Device(device),
                            page,
                            form: Form::Drawn,
                            role: ecad_model::Role::Part(ecad_model::PartRole::Head),
                            items: Vec::new(),
                            connection_points: cps,
                            locked: false,
                            draws: Default::default(),
                        },
                    });
                    p.ledger.commit(Author::User, "points", ops).unwrap();
                    out
                })
                .unwrap()
            })
            .unwrap()
    }

    /// `wire` with `params` through `execute`, first putting a connection point at each end of its
    /// `points` that has none (a line with a free end carries no wire).
    pub(crate) fn wire_pp(&mut self, params: Value) -> Value {
        let pts: Vec<(f64, f64)> = params["points"].as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect();
        let doc = self.doc();
        let page = self.s.with_session(|s, p| p.read(s, |p, _| p.active_page()).unwrap()).unwrap().unwrap_or(doc.page_order()[0]);
        let shown: Vec<ecad_model::Pt> =
            ecad_model::connectivity::derive::connection_point_positions(&doc, page).into_iter().map(|(_, _, at)| at).collect();
        let ends: Vec<(f64, f64)> = [pts.first(), pts.last()]
            .into_iter()
            .flatten()
            .copied()
            .filter(|(x, y)| !shown.iter().any(|q| q.near(ecad_model::Pt::new(*x, *y), 1e-6)))
            .collect();
        if !ends.is_empty() {
            self.points_at(&ends);
        }
        self.exec("wire", params)
    }
}

pub(crate) fn reader() -> Client {
    Client::new(EcadMcp::in_memory("mcp", SEED, Options { write: false, ..Options::default() }).unwrap())
}

/// The same project driven directly through the JSON forms (as a person's typed commands are).
struct Direct {
    s: Session,
    p: ProjectHandle,
}

impl Direct {
    fn new() -> Self {
        ecad_engine::install();
        let mut s = Session::empty();
        let p = Project::create_with(&mut s, "mcp", SEED, Persistence::File).unwrap();
        p.configure(&mut s, |p| p.display.view_settings = ecad_engine::cables::views::Settings::none()).unwrap();
        Direct { s, p }
    }
    fn log(&mut self) -> Vec<Transaction> {
        self.p.read(&mut self.s, |p, _| p.ledger.full_log().unwrap()).unwrap()
    }
}

/// A folder of its own for one test, removed when it is dropped (also when an assertion fails).
pub(crate) struct TempDir(tempfile::TempDir);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        TempDir(tempfile::Builder::new().prefix(&format!("ecad-mcp-{tag}-")).tempdir().unwrap())
    }
    pub(crate) fn path(&self) -> &std::path::Path {
        self.0.path()
    }
    pub(crate) fn file(&self, name: &str) -> String {
        self.path().join(name).to_string_lossy().into_owned()
    }
}

// ---------- the commands and tools a client lists ----------

#[test]
fn a_client_lists_the_ecad_commands_with_their_docs_and_the_ecad_tools() {
    let mut c = reader();
    let tools = c.request("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    for want in ["ecad_project", "ecad_history", "ecad_inspect", "save", "execute", "list_commands", "inspect_drawing", "query_entities", "render"] {
        assert!(names.contains(&want), "{want} missing from {names:?}");
    }
    for hidden in ["command_line", "script", "cancel", "new_drawing", "open", "screenshot", "ui_click"] {
        assert!(!names.contains(&hidden), "{hidden} must not be offered: {names:?}");
    }
    for t in tools["result"]["tools"].as_array().unwrap() {
        assert!(t["description"].as_str().is_some_and(|d| !d.is_empty()), "{t}");
        assert_eq!(t["inputSchema"]["type"], json!("object"), "{t}");
    }
    let render = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "render").unwrap();
    assert!(render["inputSchema"]["properties"].get("path").is_none(), "render writes no file here");

    let catalog = c.ok("list_commands", json!({}));
    let catalog = catalog.as_array().unwrap();
    // Every ECAD command is listed but `agentaccess` and `agentsession`, which agents never run.
    let person_only = ["agentaccess", "agentsession"];
    assert!(!catalog.iter().any(|i| person_only.iter().any(|p| i["id"] == *p)));
    for spec in ecad_engine::commands::specs().into_iter().filter(|s| !person_only.contains(&s.id)) {
        let info = catalog.iter().find(|i| i["id"] == spec.id).unwrap_or_else(|| panic!("{} not listed", spec.id));
        assert_eq!(info["params"].as_str(), Some(spec.params), "{}", spec.id);
        assert!(info["params"].as_str().is_some_and(|p| !p.is_empty()), "{} has no parameter docs", spec.id);
    }
    // A generic command's docs are made from its schema.
    let connect = catalog.iter().find(|i| i["id"] == "connect").unwrap();
    assert_eq!(connect["params"].as_str(), Some(ecad_engine::commands::help_of("connect")));
    assert!(connect["params"].as_str().unwrap().starts_with(r#"{route: hex id, end: "A"|"B", connection_point: pin name or hex id} "#), "{connect}");
    let filtered = c.ok("list_commands", json!({"filter": "cable"}));
    let ids: Vec<&str> = filtered.as_array().unwrap().iter().filter_map(|i| i["id"].as_str()).collect();
    assert!(ids.contains(&"cableslash") && ids.contains(&"cableview") && ids.contains(&"cableadd"), "{ids:?}");

    // The read tools answer.
    let project = c.ok("ecad_project", json!({}));
    assert_eq!(c.exec("project", json!({}))["pages"].as_array().map(Vec::len), Some(1));
    assert_eq!(project["writes"], json!(false));
    assert_eq!(project["agent"], json!(AGENT));
    let history = c.ok("ecad_history", json!({}));
    assert_eq!(history["count"], json!(1));
    assert_eq!(history["transactions"][0]["author"], json!("user"), "the person created the project");
    assert!(c.ok("ecad_inspect", json!({})).is_object());

    // `initialize` names ECAD and says whether writes are on.
    let mut c2 = Client { s: EcadMcp::in_memory("x", 1, Options::default()).unwrap(), next: 1 };
    let init = c2.request("initialize", json!({"protocolVersion": "2025-06-18", "clientInfo": {"name": "probe"}}));
    assert_eq!(init["result"]["serverInfo"]["name"], json!("ecad"));
    assert!(init["result"]["instructions"].as_str().unwrap().contains("Writes are OFF"));
}

// ---------- the cable examples and the agent's name ----------

/// The cable examples as JSON forms: three wires and a plain line, a cable slashed across them,
/// then its view switched. `None` marks where the cable's ID is filled in.
fn examples(cable: Option<&str>) -> Vec<(&'static str, Value)> {
    let cable = cable.unwrap_or_default();
    vec![
        ("wire", json!({"points": [[0, 0], [60, 0]]})),
        ("wire", json!({"points": [[0, 5], [60, 5]]})),
        ("wire", json!({"points": [[0, 10], [60, 10]]})),
        // A plain canvas line on the page goes through ECAD's commit gate like a typed one.
        ("line", json!({"points": [[0, 15], [60, 15]]})),
        ("cableslash", json!({"from": [28, -3], "to": [32, 18]})),
        ("cableview", json!({"cable": cable, "view": "fan"})),
        ("cableview", json!({"cable": cable, "view": "traditional"})),
        ("cableview", json!({"cable": cable, "view": "fan"})),
    ]
}

#[test]
fn the_cable_examples_through_mcp_record_the_json_forms_transactions_as_the_agent() {
    // Directly, as a person's JSON forms.
    let mut d = Direct::new();
    let mut cable = None;
    for (cmd, params) in examples(None) {
        let params = if cmd == "cableview" { json!({"cable": cable.clone().unwrap(), "view": params["view"]}) } else { params };
        d.s.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        if cmd == "cableslash" {
            cable = d.p.read(&mut d.s, |p, _| p.ledger.document().cables().keys().next().unwrap().hex()).ok();
        }
    }
    let direct = d.log();

    // Through MCP.
    let mut c = writer(SEED);
    let mut docs = vec![c.doc()];
    for (cmd, params) in examples(cable.as_deref()) {
        let before = c.log().len();
        let r = c.exec(cmd, params.clone());
        let after = c.log();
        if cmd == "cableview" {
            assert_eq!(after.len(), before, "a view switch records nothing: {r}");
            assert!(r.get("ecadTransactions").is_none(), "{r}");
        } else {
            assert_eq!(after.len(), before + 1, "{cmd} records one transaction");
            let txs = r["ecadTransactions"].as_array().unwrap_or_else(|| panic!("{cmd}: {r}"));
            assert_eq!(txs.len(), 1);
            assert_eq!(txs[0]["author"], json!(format!("agent {AGENT}")));
            assert_eq!(txs[0]["seq"], json!(after.last().unwrap().seq));
            docs.push(c.doc());
        }
    }
    let agent = c.log();

    assert_eq!(agent.len(), direct.len(), "the same number of transactions");
    for (a, b) in agent.iter().zip(&direct) {
        assert_eq!((a.seq, &a.label, a.kind), (b.seq, &b.label, b.kind), "seq {}", a.seq);
        assert_eq!(a.ops, b.ops, "the same ops (IDs included) at seq {}", a.seq);
        if a.seq == 1 {
            assert_eq!(a.author, Author::User, "creating the project is the person's");
        } else {
            assert_eq!(a.author, Author::Agent(AGENT.into()), "seq {}", a.seq);
            assert_eq!(b.author, Author::User);
        }
    }
    let view = c.exec("cableview", json!({}));
    assert!(view.to_string().contains("fan"), "the cable is a fan: {view}");

    // `u` undoes each edit in one step, newest first, as the agent.
    docs.pop();
    while let Some(expected) = docs.pop() {
        let before = c.log().len();
        let r = c.exec("u", json!({}));
        let log = c.log();
        assert_eq!(log.len(), before + 1, "one undo transaction: {r}");
        let last = log.last().unwrap();
        assert!(matches!(last.kind, ecad_model::TxKind::Undo { .. }));
        assert_eq!(last.author, Author::Agent(AGENT.into()));
        assert_eq!(c.doc(), expected, "one step back");
    }
    // Every agent edit is undone; the project is as created.
    let mut fresh = Direct::new();
    let created = fresh.p.read(&mut fresh.s, |p, _| p.ledger.document().clone()).unwrap();
    assert_eq!(c.doc(), created);
    let history = c.ok("ecad_history", json!({"limit": 1000}));
    assert!(history["authors"].as_array().unwrap().contains(&json!(format!("agent {AGENT}"))));
}

#[test]
fn the_agent_name_comes_from_the_client_or_from_the_agent_option() {
    let mut c = writer(SEED);
    c.exec("wire", json!({"points": [[0, 0], [10, 0]]}));
    assert_eq!(c.log().last().unwrap().author, Author::Agent(AGENT.into()));

    let s = EcadMcp::in_memory("x", 2, Options { write: true, agent: Some("ci bot".into()), ..Options::default() }).unwrap();
    let mut c = Client::new(s);
    c.exec("wire", json!({"points": [[0, 0], [10, 0]]}));
    assert_eq!(c.log().last().unwrap().author, Author::Agent("ci bot".into()), "--agent wins over the client's name");

    // Before `initialize`, an agent's edit is still never recorded as the person's.
    let mut c = Client { s: EcadMcp::in_memory("x", 3, Options { write: true, ..Options::default() }).unwrap(), next: 1 };
    c.no_settings();
    c.exec("wire", json!({"points": [[0, 0], [10, 0]]}));
    assert_eq!(c.log().last().unwrap().author, Author::Agent(ecad_engine::agent::UNNAMED_AGENT.into()));
}

// ---------- writes off and read-only projects ----------

#[test]
fn with_writes_off_every_write_is_refused_and_the_head_is_unchanged() {
    let mut c = reader();
    let before = c.log();
    let doc = c.doc();
    let writes: &[(&str, Value)] = &[
        ("wire", json!({"points": [[0, 0], [60, 0]]})),
        ("line", json!({"points": [[0, 15], [60, 15]]})),
        ("circle", json!({"center": [0, 0], "radius": 5})),
        ("cableslash", json!({"from": [28, -3], "to": [32, 18]})),
        ("cableview", json!({})),
        ("cableadd", json!({"wires": []})),
        ("place", json!({"at": [100, 0]})),
        ("convertcomponent", json!({"handles": []})),
        ("addconnectionpoint", json!({"handle": "1", "at": [0, 0]})),
        ("connect", json!({"wire": "1", "end": "A", "connection_point": "2"})),
        ("disconnect", json!({"wire": "1", "end": "A"})),
        ("setprop", json!({"device": "1", "key": "tag", "value": "K1"})),
        ("ecaddelete", json!({"cable": "1"})),
        ("newpage", json!({"title": "2"})),
        ("u", json!({})),
        ("undo", json!({})),
        ("redo", json!({})),
        ("erase", json!({"handles": []})),
    ];
    for (cmd, params) in writes {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
        assert_eq!(c.log(), before, "{cmd} moved the head");
    }
    let m = c.refused("save", json!({}));
    assert_eq!(m, policy::WRITES_OFF);
    // File commands are refused in every mode, with their own message; opening and starting a file are no commands.
    for (cmd, params) in [("saveas", json!({})), ("open", json!({})), ("close", json!({})), ("new", json!({}))] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        let known = matches!(cmd, "saveas" | "close");
        assert!(m.starts_with("Refused:") && m.contains(if known { "not available to agents" } else { "is not a command" }), "{cmd}: {m}");
    }
    let m = c.refused("execute", json!({"command": "saveas", "params": {"path": "x.ecadproj"}}));
    assert!(m.contains("names a file"), "{m}");
    assert_eq!(c.log(), before);
    assert_eq!(c.doc(), doc);

    // Reading works.
    c.ok("ecad_project", json!({}));
    c.ok("ecad_history", json!({}));
    c.ok("ecad_inspect", json!({}));
    c.ok("inspect_drawing", json!({}));
    c.ok("query_entities", json!({}));
    c.exec("ecadinspect", json!({}));
    c.exec("entities", json!({}));
    assert_eq!(c.log(), before);
}

#[test]
fn a_project_opened_read_only_refuses_writes_even_with_the_write_flag() {
    let dir = TempDir::new("readonly");
    let path = dir.file("held.ecadproj");
    let mut first = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    first.exec("wire", json!({"points": [[0, 0], [10, 0]]}));
    first.ok("save", json!({}));

    // A second server while the first still holds the writer lock.
    let (s, summary) = EcadMcp::open(&path, Options { write: true, ..Options::default() }).unwrap();
    assert!(summary.contains("read-only"), "{summary}");
    let mut second = Client::new(s);
    assert!(!second.s.writes());
    let before = second.log();
    let m = second.refused("execute", json!({"command": "wire", "params": {"points": [[0, 5], [10, 5]]}}));
    assert!(m.starts_with("Refused: the project opened read-only"), "{m}");
    let m = second.refused("save", json!({}));
    assert!(m.starts_with("Refused: the project opened read-only"), "{m}");
    assert_eq!(second.log(), before);
    assert_eq!(second.ok("ecad_project", json!({}))["writes"], json!(false));
}

#[test]
fn a_file_of_another_version_is_refused_in_words_and_left_as_it_was() {
    let dir = TempDir::new("other-version");
    let path = dir.file("newer.ecadproj");
    drop(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    let newer = ecad_file::SCHEMA_VERSION + 1;
    {
        let store = ecad_file::Store::open(std::path::Path::new(&path), true).unwrap();
        let mut w = store.writer().unwrap();
        w.set_meta("schema_version", &json!(newer)).unwrap();
        w.commit().unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    for write in [true, false] {
        let e = EcadMcp::open(&path, Options { write, ..Options::default() }).err().expect("refused");
        assert!(e.contains(&format!("which is newer than this one (file version {newer})")), "{e}");
    }
    assert!(std::fs::read(&path).unwrap() == bytes, "the file is kept as it was");
}

// ---------- the canvas's own commands ----------

#[test]
fn canvas_commands_cannot_get_round_ecads_refusals() {
    let mut c = writer(SEED);
    let before = c.log();
    for cmd in policy::NEVER_COMMANDS {
        let m = c.refused("execute", json!({"command": cmd, "params": {}}));
        assert_eq!(m, policy::never(cmd), "{cmd}: the gate refuses it before it runs for an agent");
        assert_eq!(c.log(), before, "{cmd} recorded nothing");
    }
    // Upper case or not, the same command.
    let m = c.refused("execute", json!({"command": "SAVEAS", "params": {}}));
    assert_eq!(m, policy::never("saveas"));

    // A raw drawing command still goes through ECAD's commit gate: one transaction, the agent's.
    let r = c.exec("line", json!({"points": [[0, 0], [10, 0]]}));
    assert_eq!(r["ecadTransactions"][0]["author"], json!(format!("agent {AGENT}")), "{r}");
    assert_eq!(c.log().len(), before.len() + 1);
    // The command line is not offered at all.
    let r = c.request("tools/call", json!({"name": "command_line", "arguments": {"text": "saveas"}}));
    assert_eq!(r["error"]["code"], json!(-32602));
    assert!(r["error"]["message"].as_str().unwrap().contains("`execute` only"), "{r}");
}

// ---------- saving ----------

#[test]
fn save_works_only_with_the_write_flag_and_reopening_shows_the_agents_edits() {
    let dir = TempDir::new("save");
    let path = dir.file("agent.ecadproj");
    {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        c.wire_pp(json!({"points": [[0, 0], [60, 0]]}));
        let m = c.refused("save", json!({"path": dir.file("other.ecadproj")}));
        assert!(m.contains("Save As stays"), "{m}");
        let saved = c.ok("save", json!({}));
        assert_eq!(saved["saved"], json!(true));
        assert_eq!(saved["unsaved"], json!(false));
    }
    {
        let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
        let mut c = Client::new(s);
        assert!(!c.s.writes());
        let h = c.ok("ecad_history", json!({}));
        let last = h["transactions"].as_array().unwrap().last().unwrap().clone();
        assert_eq!(last["label"], json!("Wire on page 1"), "{h}");
        assert_eq!(last["author"], json!(format!("agent {AGENT}")));
        assert_eq!(c.exec("project", json!({}))["wires"], json!(1));
        c.exec("ecadinspect", json!({}));
        assert_eq!(c.refused("save", json!({})), policy::WRITES_OFF);
    }
    // An unsaved project in memory has no file: Save As stays with the person.
    let mut c = writer(SEED);
    let m = c.refused("save", json!({}));
    assert!(m.contains("no file yet") && m.contains("Save As"), "{m}");
}

// ---------- hostile input ----------

#[test]
fn hostile_input_never_panics_and_gets_json_rpc_errors() {
    let mut c = writer(SEED);
    let before = c.log();
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    let too_many = Value::Array((0..=MAX_BATCH).map(|i| json!({"jsonrpc": "2.0", "id": i, "method": "ping"})).collect()).to_string();
    let lines: Vec<(&str, String, i64)> = vec![
        ("truncated", "{".into(), -32700),
        ("not json", "hello".into(), -32700),
        ("deep nesting", deep, -32700),
        ("empty batch", "[]".into(), -32600),
        ("batch too long", too_many, -32600),
        ("not an object", "42".into(), -32600),
        ("no method", r#"{"jsonrpc":"2.0","id":1}"#.into(), -32600),
        ("unknown method", r#"{"jsonrpc":"2.0","id":1,"method":"nope"}"#.into(), -32601),
        ("unknown tool", r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"nope"}}"#.into(), -32602),
        ("no tool name", r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{}}"#.into(), -32602),
        (
            "script tool",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"script","arguments":{"text":"line 0,0 1,1"}}}"#.into(),
            -32602,
        ),
        ("open tool", r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"open","arguments":{"path":"x.dxf"}}}"#.into(), -32602),
        (
            "arguments not an object",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ecad_project","arguments":"x"}}"#.into(),
            -32602,
        ),
        (
            "negative limit",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ecad_history","arguments":{"limit":-1}}}"#.into(),
            -32602,
        ),
        (
            "seq not a number",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"ecad_inspect","arguments":{"seq":"x"}}}"#.into(),
            -32602,
        ),
        ("execute without command", r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execute","arguments":{}}}"#.into(), -32602),
        (
            "command not a string",
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"execute","arguments":{"command":7}}}"#.into(),
            -32602,
        ),
    ];
    for (what, line, code) in lines {
        let reply = c.s.handle_line(&line).unwrap_or_else(|| panic!("{what}: no reply"));
        let v: Value = serde_json::from_str(&reply).unwrap();
        let v = if v.is_array() { v[0].clone() } else { v };
        assert_eq!(v["error"]["code"], json!(code), "{what}: {v}");
        assert!(v["error"]["message"].as_str().is_some_and(|m| !m.is_empty()), "{what}: {v}");
    }
    // Hostile parameters are refused by the commands, as for a person.
    let too_long: Vec<[f64; 2]> = (0..10_001).map(|i| [f64::from(i), 0.0]).collect();
    for (cmd, params) in [
        ("wire", json!({"points": too_long})),
        ("wire", json!({"points": "x"})),
        ("cableslash", json!({"from": [0, 0]})),
        ("cableview", json!({"cable": "not hex", "view": "fan"})),
        ("connect", json!({"wire": "ffffffffffffffffffffffffffffffffff", "end": "C"})),
        ("nosuchcommand", json!({})),
    ] {
        let r = c.call("execute", json!({"command": cmd, "params": params}));
        assert_eq!(r["isError"], json!(true), "{cmd}: {r}");
    }
    assert_eq!(c.log(), before, "nothing refused was recorded");
    // Extreme but finite coordinates: a result either way (the model decides), never a panic.
    let r = c.call("execute", json!({"command": "wire", "params": {"points": [[1e308, 0], [-1e308, 0]]}}));
    assert!(r["content"][0]["text"].as_str().is_some_and(|t| !t.is_empty()), "{r}");
    assert!(c.log().len() <= before.len() + 1);
    // Notifications and responses get no reply; the server keeps answering.
    assert!(c.s.handle_line(r#"{"jsonrpc":"2.0","method":"notifications/cancelled","params":{}}"#).is_none());
    assert!(c.s.handle_line(r#"{"jsonrpc":"2.0","id":9,"result":{}}"#).is_none());
    assert!(c.request("ping", json!({})).get("result").is_some());
}

#[test]
fn an_oversized_or_non_utf8_line_is_answered_and_skipped() {
    let mut c = writer(SEED);
    let mut input = Vec::new();
    input.extend(std::iter::repeat_n(b'x', MAX_REQUEST_BYTES + 10));
    input.push(b'\n');
    input.extend_from_slice(&[0xff, 0xfe, b'{', b'\n']);
    input.extend_from_slice(br#"{"jsonrpc":"2.0","id":3,"method":"ping"}"#);
    input.push(b'\n');
    let mut out = Vec::new();
    c.s.serve(std::io::Cursor::new(input), &mut out).unwrap();
    let replies: Vec<Value> = String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(replies.len(), 3, "{replies:?}");
    assert_eq!(replies[0]["error"]["code"], json!(-32600));
    assert!(replies[0]["error"]["message"].as_str().unwrap().contains("too large"));
    assert_eq!(replies[1]["error"]["code"], json!(-32700));
    assert_eq!(replies[2]["id"], json!(3));
    assert!(replies[2].get("result").is_some());
}

// ---------- the stdio binary ----------

/// The binary started with `args` after the two automation roots: the project's folder (the settings folder when
/// no project is given).
pub(crate) fn spawn(args: &[&str], settings: &TempDir) -> std::process::Child {
    Command::new(env!("CARGO_BIN_EXE_ecad-mcp"))
        .args(roots(args, settings.path()))
        .args(args)
        .env(ecad_engine::cables::views::SETTINGS_ENV, settings.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

/// Send `lines`, close stdin, and return the replies and whether the process exited cleanly.
fn session(args: &[&str], lines: &[Value]) -> (Vec<Value>, bool, String) {
    let settings = TempDir::new("stdio");
    let mut child = spawn(args, &settings);
    {
        let mut stdin = child.stdin.take().unwrap();
        for l in lines {
            writeln!(stdin, "{l}").unwrap();
        }
    }
    let replies: Vec<Value> = BufReader::new(child.stdout.take().unwrap()).lines().map(|l| serde_json::from_str(&l.unwrap()).unwrap()).collect();
    let out = child.wait_with_output().unwrap();
    (replies, out.status.success(), String::from_utf8_lossy(&out.stderr).into_owned())
}

/// `--automation-read-root` and `--automation-write-root` at the folder of the `.ecadproj` among `args`, else `dir`.
fn roots(args: &[&str], dir: &std::path::Path) -> Vec<String> {
    let folder = args
        .iter()
        .find(|a| a.ends_with(".ecadproj"))
        .and_then(|a| std::path::Path::new(a).parent().map(std::path::Path::to_path_buf))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| dir.to_path_buf());
    let f = folder.to_string_lossy().into_owned();
    vec!["--automation-read-root".into(), f.clone(), "--automation-write-root".into(), f]
}

fn rpc(id: u64, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

#[test]
fn stdio_the_binary_serves_a_headless_session_and_exits_cleanly() {
    let lines = vec![
        rpc(1, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "stdio-agent"}})),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        rpc(2, "tools/list", json!({})),
        rpc(3, "tools/call", json!({"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 0], [60, 0]]}}})),
        rpc(4, "tools/call", json!({"name": "ecad_history", "arguments": {}})),
        json!("garbage"),
    ];
    let (replies, ok, stderr) = session(&["--write"], &lines);
    assert!(ok, "exit status: {stderr}");
    assert!(stderr.contains("writes on"), "{stderr}");
    assert_eq!(replies.len(), 5, "{replies:?}");
    assert_eq!(replies[0]["result"]["serverInfo"]["name"], json!("ecad"));
    assert!(replies[1]["result"]["tools"].as_array().unwrap().iter().any(|t| t["name"] == "ecad_project"));
    assert_ne!(replies[2]["result"]["isError"], json!(true), "{}", replies[2]);
    let history: Value = serde_json::from_str(replies[3]["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let last = history["transactions"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(last["author"], json!("agent stdio-agent"), "{history}");
    assert_eq!(replies[4]["error"]["code"], json!(-32600), "a bare string is not a request");

    // Without --write the same call is refused.
    let (replies, ok, stderr) = session(&[], &lines[..4]);
    assert!(ok, "{stderr}");
    assert!(stderr.contains("writes off"), "{stderr}");
    assert_eq!(replies[2]["result"]["isError"], json!(true));
    assert_eq!(replies[2]["result"]["content"][0]["text"], json!(policy::WRITES_OFF));
}

#[test]
fn stdio_usage_errors_exit_with_a_message() {
    let settings = TempDir::new("usage");
    for args in [&["--nope"][..], &["--agent"][..], &["--create"][..], &["a.ecadproj", "b.ecadproj"][..]] {
        let out = spawn(args, &settings).wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("usage: ecad-mcp"), "{args:?}");
    }
    let missing = settings.file("missing.ecadproj");
    let out = spawn(&[&missing], &settings).wait_with_output().unwrap();
    assert!(!out.status.success(), "a missing project is an error, not a new project");
    let out = Command::new(env!("CARGO_BIN_EXE_ecad-mcp")).env(SETTINGS_ENV, settings.path()).arg("--help").output().unwrap();
    assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("--write"));
}

/// A server keeps the work of a project with no file in the settings folder it is handed, and keeps none when it is handed none.
#[test]
fn work_with_no_file_goes_only_in_the_folder_handed_over() {
    let dir = TempDir::new("handed");
    // Without [`Client`], which takes the folder away again.
    let kept = |settings: Settings| {
        let mut mcp = EcadMcp::in_memory("handed", SEED, Options { write: true, settings, ..Options::default() }).unwrap();
        mcp.with_session(|s, p| {
            s.execute("wire", &json!({"points": [[0, 0], [40, 0]]})).unwrap();
            p.configure(s, |p| p.journal_flush()).unwrap();
            p.read(s, |p, _| p.display.view_settings.dir().map(std::path::Path::to_path_buf)).unwrap()
        })
        .unwrap()
    };
    assert_eq!(kept(Settings::at(dir.path())).as_deref(), Some(dir.path()));
    assert!(dir.path().join(ecad_file::journal::RECOVERY_FOLDER).is_dir(), "kept there");
    assert_eq!(kept(Settings::none()), None);
    assert_eq!(kept(Options::default().settings), None, "and none is the default");
}

/// Which build it is: the version and the commit the app's About shows.
#[test]
fn stdio_the_binary_says_which_build_it_is() {
    let settings = TempDir::new("version");
    let out = Command::new(env!("CARGO_BIN_EXE_ecad-mcp")).env(SETTINGS_ENV, settings.path()).arg("--version").output().unwrap();
    assert!(out.status.success());
    let said = String::from_utf8(out.stdout).unwrap();
    assert_eq!(said.trim(), format!("ecad-mcp {}", ecad_app::shell::title_bar::VERSION));
    let about = ecad_app::shell::title_bar::build_line();
    let commit = said.trim().strip_suffix(')').and_then(|s| s.rsplit_once(" (")).map(|(_, commit)| commit);
    assert_eq!(commit, about.rsplit_once("build ").map(|(_, commit)| commit), "{said} and {about}");
}

/// The server refuses to start without both automation roots, and refuses a project outside them (AGENTS.md
/// rule 18): with writes, outside the write root.
#[test]
fn stdio_the_binary_needs_both_roots_and_a_project_inside_them() {
    let dir = TempDir::new("roots");
    let inside = dir.path().join("work");
    let out_dir = dir.path().join("out");
    std::fs::create_dir_all(&inside).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();
    let run = |args: &[&str]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_ecad-mcp"));
        c.env(ecad_engine::cables::views::SETTINGS_ENV, dir.path().join("settings"));
        c.args(args).stdin(Stdio::null()).output().unwrap()
    };
    let (i, o) = (inside.to_string_lossy().into_owned(), out_dir.to_string_lossy().into_owned());
    for args in [&[][..], &["--automation-read-root", &i][..], &["--automation-write-root", &o][..]] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(String::from_utf8_lossy(&out.stderr).contains("--automation-read-root"), "{args:?}");
    }
    // A project in the read root, created (a write): refused, nothing written.
    let p = inside.join("p.ecadproj").to_string_lossy().into_owned();
    let out = run(&["--automation-read-root", &i, "--automation-write-root", &o, "--create", &p]);
    assert_eq!(out.status.code(), Some(2), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(String::from_utf8_lossy(&out.stderr).contains("outside the automation roots"));
    assert!(!std::path::Path::new(&p).exists());
    // In the write root it is created.
    let p = out_dir.join("p.ecadproj").to_string_lossy().into_owned();
    let out = run(&["--automation-read-root", &i, "--automation-write-root", &o, "--create", &p]);
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(std::path::Path::new(&p).exists());
}

// ---------- the transaction cap, the author and the writer lock ----------

fn wire_call(id: u64, y: f64) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0.0, y], [60.0, y]]}}}})
}

fn batch(c: &mut Client, msgs: Vec<Value>) -> Vec<Value> {
    let reply = c.s.handle_line(&Value::Array(msgs).to_string()).expect("a reply");
    serde_json::from_str::<Value>(&reply).unwrap().as_array().unwrap().clone()
}

#[test]
fn a_batch_is_one_call_for_the_transaction_cap() {
    let mut c = writer(SEED);
    let before = c.doc();
    let replies = batch(&mut c, vec![wire_call(1, 0.0), wire_call(2, 5.0)]);
    assert_ne!(replies[0]["result"]["isError"], json!(true), "the first edit of the line runs: {}", replies[0]);
    assert_eq!(replies[1]["result"]["isError"], json!(true), "{}", replies[1]);
    let m = replies[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(m.contains("one request line, batches included") && m.contains("taken back"), "{m}");
    assert_eq!(c.doc().routes().len(), before.routes().len() + 1, "only the first wire stays");
    // The next line is a new call.
    c.exec("wire", json!({"points": [[0, 10], [60, 10]]}));
    assert_eq!(c.doc().routes().len(), before.routes().len() + 2);
}

#[test]
fn an_overflowing_undo_is_taken_back_by_a_redo_never_by_undoing_more() {
    let mut c = writer(SEED);
    for y in [0, 5, 10] {
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
    let undo = |id: u64| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
        "params": {"name": "execute", "arguments": {"command": "u", "params": {}}}})
    };
    let replies = batch(&mut c, vec![undo(1), undo(2)]);
    assert_ne!(replies[0]["result"]["isError"], json!(true), "{}", replies[0]);
    assert_eq!(replies[1]["result"]["isError"], json!(true), "{}", replies[1]);
    assert_eq!(c.doc().routes().len(), 2, "exactly one wire undone; the others untouched");
    let log = c.log();
    let last = log.last().unwrap();
    assert!(matches!(last.kind, ecad_model::TxKind::Redo { .. }), "the overflowing undo was redone: {:?}", last.kind);
    // Several steps in one call are refused before anything runs.
    let before = c.log();
    for (cmd, params) in
        [("undo", json!({"count": 2})), ("undo", json!({"mode": "back"})), ("redo", json!({"count": 3})), ("mredo", json!({"all": true}))]
    {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::one_step(cmd), "{cmd}");
        assert_eq!(c.log(), before, "{cmd}");
    }
    for (cmd, params) in [("audit", json!({"fix": true})), ("setvar", json!({"name": "AUDITCTL", "value": 1}))] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert!(m.contains("is not a command"), "{cmd}: {m}");
    }
}

#[test]
fn the_first_initialize_names_the_author_and_later_ones_do_not() {
    let mut c = writer(SEED);
    let again = c.request("initialize", json!({"protocolVersion": "2025-06-18", "clientInfo": {"name": "someone else"}}));
    assert!(again.get("result").is_some(), "{again}");
    c.exec("wire", json!({"points": [[0, 0], [10, 0]]}));
    assert_eq!(c.log().last().unwrap().author, Author::Agent(AGENT.into()));
    // Invisible characters never reach a recorded name.
    assert_eq!(ecad_engine::agent::agent_name("ad\u{202E}min\u{200B}"), "admin");
}

#[test]
fn create_in_a_missing_folder_says_so() {
    let dir = TempDir::new("nofolder");
    let path = dir.path().join("not-there").join("p.ecadproj");
    let e = EcadMcp::create(&path.to_string_lossy(), Options { write: true, ..Options::default() }).err().unwrap();
    assert!(e.contains("does not exist") && e.contains("not-there"), "{e}");
    assert!(!path.exists());
}

#[test]
fn stdio_a_clean_exit_releases_the_writer_lock() {
    let dir = TempDir::new("lock");
    let path = dir.file("locked.ecadproj");
    let (_, ok, stderr) = session(&["--write", "--create", &path], &[rpc(1, "ping", json!({}))]);
    assert!(ok, "{stderr}");
    let lock = format!("{path}.lock");
    assert!(!std::path::Path::new(&lock).exists(), "a clean exit deletes the lock file");
    let (s, summary) = EcadMcp::open(&path, Options { write: true, ..Options::default() }).unwrap();
    assert!(!summary.contains("read-only") && !summary.contains("reclaimed"), "{summary}");
    drop(s);
}

// ---------- one active page ----------

/// Through `execute`, `openpage` switches the session's one active page and an edit after it is
/// recorded on that page as the agent; `u` of an edit made on another page brings that page back to
/// the front of the session; with writes off `openpage` still works and edits are refused.
#[test]
fn openpage_switches_the_one_active_page_and_undo_brings_back_the_page_it_changes() {
    let mut c = writer(SEED);
    let first = c.doc().page_order()[0];
    let p2 = c.exec("newpage", json!({"title": "Field"}));
    let field: ecad_model::PageId = ecad_model::PageId(u128::from_str_radix(p2["page"].as_str().unwrap(), 16).unwrap());
    let active = |c: &mut Client| c.s.with_session(|s, p| p.read(s, |p, _| p.active_page()).unwrap()).unwrap();
    let windows = |c: &mut Client| c.s.with_session(|s, _| s.docs.len()).unwrap();
    assert_eq!((active(&mut c), windows(&mut c)), (Some(field), 1));
    c.exec("openpage", json!({"page": first.hex()}));
    assert_eq!((active(&mut c), windows(&mut c)), (Some(first), 1), "one page window");
    let w = c.wire_pp(json!({"points": [[0, 0], [60, 0]]}));
    let conductor = w["wire"].as_str().unwrap().to_string();
    let last = c.log().last().cloned().unwrap();
    assert_eq!(last.author, Author::Agent(AGENT.into()));
    let doc = c.doc();
    assert!(doc.items().values().any(|i| i.page == first), "the wire is on the page made active");
    assert!(doc.items().values().all(|i| i.page != field));
    // Undo from Field of the wire on page 1: page 1 is active again in the agent's session.
    c.exec("openpage", json!({"page": field.hex()}));
    c.exec("u", json!({}));
    assert_eq!(active(&mut c), Some(first), "the undo brought page 1 back");
    assert!(c.doc().wires().keys().all(|k| k.hex() != conductor));
    assert_eq!(c.log().last().unwrap().author, Author::Agent(AGENT.into()));

    // Writes off: openpage works, edits are refused.
    let mut r = reader();
    let first = r.doc().page_order()[0];
    r.exec("openpage", json!({"page": first.hex()}));
    let before = r.log();
    assert_eq!(r.refused("execute", json!({"command": "wire", "params": {"points": [[0, 0], [9, 0]]}})), policy::WRITES_OFF);
    assert_eq!(r.log(), before);
}

/// `openpage` with `sheet` shows that sheet of a report page of several and says which it shows
/// and how many there are; past the last it shows the last. Display only: it records nothing,
/// and works with writes off.
#[test]
fn openpage_with_a_sheet_shows_that_sheet_and_records_nothing() {
    let mut c = writer(SEED);
    let first = c.doc().page_order()[0];
    let bom = c.exec("newpage", json!({"report": "Parts list"}))["page"].as_str().unwrap().to_string();
    c.exec("openpage", json!({"page": first.hex()}));
    // One heading and 50 rows: two sheets.
    for i in 0..50 {
        let d = c.exec("place", json!({"symbol": "coil", "at": [10 + (i % 12) * 30, 40 + (i / 12) * 30]}));
        // Bought, so each coil has its BOM row.
        c.exec("partset", json!({"device": d["device"], "manufacturer_part_no": format!("CT-{i}")}));
    }
    let before = c.log();
    let reply = c.exec("openpage", json!({"page": bom, "sheet": 2}));
    assert_eq!((reply["sheet"].as_u64(), reply["sheets"].as_u64()), (Some(2), Some(2)), "{reply}");
    let reply = c.exec("openpage", json!({"page": bom, "sheet": 7}));
    assert_eq!(reply["sheet"].as_u64(), Some(2), "{reply}");
    assert_eq!(c.log(), before, "showing a sheet records nothing");

    // Writes off: it still works (an ordinary page has one sheet).
    let mut r = reader();
    let first = r.doc().page_order()[0];
    let before = r.log();
    let reply = r.exec("openpage", json!({"page": first.hex(), "sheet": 3}));
    assert_eq!((reply["sheet"].as_u64(), reply["sheets"].as_u64()), (Some(1), Some(1)), "{reply}");
    assert_eq!(r.log(), before);
}

// ---------- devices, tags and starter symbols ----------

/// `place` (a new device and a join) and `setprop` on a tag record the JSON forms' transactions as
/// the agent; a duplicate tag is refused with the way forward; `symbols` and `devices` read; with
/// writes off every device write is refused.
#[test]
fn devices_through_mcp_record_the_json_forms_transactions_as_the_agent() {
    let steps = |coil: &str| -> Vec<(&'static str, Value)> {
        vec![
            ("place", json!({"symbol": "coil", "at": [0, 0]})),
            ("place", json!({"symbol": "no", "at": [40, 0], "device": coil})),
            ("setprop", json!({"device": coil, "key": "tag", "value": "k5"})),
        ]
    };
    // Directly, as a person's JSON forms.
    let mut d = Direct::new();
    let coil = d.s.execute("place", &json!({"symbol": "coil", "at": [0, 0]})).unwrap()["device"].clone();
    let coil = coil.as_str().unwrap().to_string();
    for (cmd, params) in steps(&coil).into_iter().skip(1) {
        d.s.execute(cmd, &params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    }
    let direct = d.log();

    // Through MCP.
    let mut c = writer(SEED);
    for (cmd, params) in steps(&coil) {
        let before = c.log().len();
        let r = c.exec(cmd, params.clone());
        assert_eq!(c.log().len(), before + 1, "{cmd} records one transaction: {r}");
        let txs = r["ecadTransactions"].as_array().unwrap_or_else(|| panic!("{cmd}: {r}"));
        assert_eq!(txs[0]["author"], json!(format!("agent {AGENT}")));
    }
    let agent = c.log();
    assert_eq!(agent.len(), direct.len());
    for (a, b) in agent.iter().zip(&direct).skip(1) {
        assert_eq!((&a.label, &a.ops), (&b.label, &b.ops), "seq {}", a.seq);
        assert_eq!(a.author, Author::Agent(AGENT.into()));
    }
    assert_eq!(agent.last().unwrap().label, "Set tag: -K05");

    // A duplicate tag is refused, naming the device and the ways forward; nothing is written.
    let other = c.exec("place", json!({"symbol": "coil", "at": [0, 60]}));
    let before = c.log();
    let m = c.refused("execute", json!({"command": "setprop", "params": {"device": other["device"], "key": "tag", "value": "-K05"}}));
    // The three ways, Swap first.
    assert!(m.contains("-K05 is used by -K05") && m.contains(r#""swap""#) && m.contains(r#""merge""#), "{m}");
    assert_eq!(c.log(), before);

    // Reading.
    let s = c.exec("symbols", json!({"query": "-Q"}));
    let keys: Vec<&str> = s["symbols"].as_array().unwrap().iter().map(|x| x["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["mcb1", "rcbo2", "mpcb3", "mcb1n", "mccb", "isolator", "isolatorfuse", "rcd"]);
    let devices = c.exec("devices", json!({"tag": "-K05"}));
    assert_eq!(devices["devices"][0]["representations"].as_array().unwrap().len(), 2);

    // The tag settings are a recorded transaction of the agent too.
    let before = c.log().len();
    c.exec("tagsettings", json!({"padding": 3}));
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()));
    assert_eq!(c.exec("place", json!({"symbol": "coil", "at": [0, 120]}))["tag"], json!("-K007"));

    // Writes off: every device write is refused, reading works.
    let mut r = reader();
    let before = r.log();
    for (cmd, params) in [
        ("place", json!({"symbol": "coil", "at": [0, 0]})),
        ("setprop", json!({"device": "1", "key": "tag", "value": "-K01"})),
        ("devicedelete", json!({"device": "1"})),
        ("tagsettings", json!({"padding": 3})),
    ] {
        let m = r.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.log(), before);
    r.exec("symbols", json!({}));
    r.exec("devices", json!({}));
}

// ---------- sheets, properties, folders, revisions ----------

/// Every new or changed write command through `execute` records one transaction as the agent and is
/// refused with writes off; `openrevision` and the no-field forms of `pageprops` and `projectprops`
/// read with writes off and record nothing.
#[test]
fn sheets_through_mcp_record_as_the_agent_and_read_with_writes_off() {
    let mut c = writer(SEED);
    let page = c.doc().page_order()[0].hex();
    let steps: Vec<(&str, Value)> = vec![
        ("pageprops", json!({"number": "100", "title": "Supply"})),
        ("projectprops", json!({"title": "Panel 7", "customer": "ACME", "site": "Leeds"})),
        // Project settings: sheet, reference style, page-number step and tag settings.
        ("projectprops", json!({"sheet": "A2", "reference_style": "page-column", "page_number_step": 5, "tag_padding": 3})),
        ("newfolder", json!({"name": "Schematic layouts"})),
    ];
    for (cmd, params) in steps {
        let before = c.log().len();
        c.exec(cmd, params);
        let log = c.log();
        assert_eq!(log.len(), before + 1, "{cmd}: one transaction");
        assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()), "{cmd}");
    }
    let folder = c.doc().folder_order()[0].hex();
    let more: Vec<(&str, Value)> = vec![
        ("newfolder", json!({"name": "Spare", "parent": folder})),
        ("renamefolder", json!({"folder": folder, "name": "Layouts"})),
        ("newpage", json!({"title": "Field", "number": "105", "folder": folder})),
        ("movepage", json!({"page": page, "folder": folder})),
        ("revision", json!({"description": "First issue", "drawn": "CVA"})),
        ("issuerevision", json!({})),
    ];
    for (cmd, params) in more {
        let before = c.log().len();
        c.exec(cmd, params);
        let log = c.log();
        assert_eq!(log.len(), before + 1, "{cmd}: one transaction");
        assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()), "{cmd}");
    }
    let spare = c.doc().folder_order()[1].hex();
    for (cmd, params) in [("movefolder", json!({"folder": spare, "parent": null})), ("deletefolder", json!({"folder": spare}))] {
        let before = c.log().len();
        c.exec(cmd, params);
        assert_eq!(c.log().len(), before + 1, "{cmd}");
    }
    assert_eq!(c.exec("openrevision", json!({"rev": "1"}))["rev"], json!("1"));
    // An opened revision is read-only: the agent goes back to the current project before it writes.
    assert_eq!(c.exec("closerevision", json!({}))["closed"], json!("1"));
    // Review W4: a plain undo by the agent across the issue is refused with the question; the
    // agent confirms with `undoissue`, recorded as the agent.
    c.exec("revision", json!({"description": "Second issue", "drawn": "CVA"}));
    c.exec("issuerevision", json!({}));
    let before = c.log().len();
    let m = c.refused("execute", json!({"command": "u", "params": {}}));
    assert!(m.contains("Undo the issue?"), "{m}");
    assert_eq!(c.log().len(), before, "nothing undone");
    c.exec("undoissue", json!({}));
    let log = c.log();
    assert_eq!(log.len(), before + 1);
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()));
    assert!(
        !c.doc().versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 2 }))
            && c.doc().versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 }))
    );
    // `setprop {components}`: two devices in one transaction, as the agent.
    let a = c.exec("place", json!({"symbol": "coil", "at": [200, 200]}))["device"].clone();
    let b = c.exec("place", json!({"symbol": "coil", "at": [250, 200]}))["device"].clone();
    let before = c.log().len();
    let v = c.exec("setprop", json!({"devices": [a, b], "key": "description", "value": "Pump contactor"}));
    assert_eq!(v["devices"], json!(2));
    let log = c.log();
    assert_eq!(log.len(), before + 1, "one transaction for both");
    assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()));
    assert_eq!(c.exec("pageprops", json!({"page": page}))["number"], json!("100"));

    // Writes off: every write refused, the reads work and record nothing.
    let mut r = reader();
    let before = r.log();
    let page = r.doc().page_order()[0].hex();
    for (cmd, params) in [
        ("pageprops", json!({"number": "7"})),
        ("projectprops", json!({"title": "x"})),
        ("newfolder", json!({"name": "x"})),
        ("renamefolder", json!({"folder": "1", "name": "x"})),
        ("movefolder", json!({"folder": "1", "parent": null})),
        ("deletefolder", json!({"folder": "1"})),
        ("movepage", json!({"page": page, "folder": null})),
        ("newpage", json!({"title": "x", "number": "9"})),
        ("revision", json!({"description": "x"})),
        ("issuerevision", json!({})),
        ("undoissue", json!({})),
        ("setprop", json!({"devices": ["1", "2"], "key": "description", "value": "x"})),
    ] {
        let m = r.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.exec("pageprops", json!({"page": page}))["number"], json!("1"));
    assert!(r.exec("projectprops", json!({}))["revisions"].is_array());
    assert_eq!(r.log(), before, "reads record nothing");
}

// ---------- connectivity and wire numbers ----------

/// Every wiring command (wires, wire numbers, potentials, wiring settings, continuations, nets and
/// checks) through `execute`: each write is one transaction of the agent, the numbering pass inside
/// it; with writes off every write is refused and the reads answer.
#[test]
fn wiring_through_mcp_records_the_json_forms_transactions_as_the_agent() {
    use ecad_model::Op;
    let mut c = writer(SEED);
    // Numbered as wires are drawn (new projects leave it off).
    c.exec("setdefault", json!({"key": "wiring.number_auto", "value": "yes"}));
    let one = |c: &mut Client, cmd: &str, params: Value| -> (Value, Transaction) {
        let before = c.log().len();
        let r = c.exec(cmd, params.clone());
        let log = c.log();
        assert_eq!(log.len(), before + 1, "{cmd} {params} records one transaction: {r}");
        let t = log.last().unwrap().clone();
        assert_eq!(t.author, Author::Agent(AGENT.into()), "{cmd}");
        (r, t)
    };
    let sets = |t: &Transaction, key: &str| {
        // A wire's value written: the `ModifyWire` ops that change it.
        t.ops
            .iter()
            .filter(|op| match op {
                Op::ModifyWire { before, after, .. } => match key {
                    "wire_number" => before.number_text() != after.number_text(),
                    "wire_number_fixed" => before.number_fixed() != after.number_fixed(),
                    "potential" => before.potential != after.potential,
                    _ => false,
                },
                _ => false,
            })
            .count()
    };

    // A wire runs between two connection points; terminals give the lines their ends.
    for at in [[0, 0], [60, 0], [45, 30], [100, 40], [200, 40]] {
        c.exec("place", json!({"symbol": "terminal_block", "at": at}));
    }

    // `wire` with a potential: the route, the wire and its number in the same transaction.
    let (r, t) = one(&mut c, "wire", json!({"points": [[0, 0], [60, 0]], "potential": "24V"}));
    assert_eq!(r["number"], json!("24V-01"), "{r}");
    assert_eq!(r["potential"], json!("24V"));
    assert!(t.ops.iter().any(|op| matches!(op, Op::AddRoute { .. })), "{:?}", t.ops);
    assert!(t.ops.iter().any(|op| matches!(op, Op::CreateWire { .. })), "{:?}", t.ops);
    let first = r["wire"].as_str().unwrap().to_string();
    let wire_potential = |c: &mut Client, w: &str| {
        c.doc().wires().get(&ecad_model::WireId::parse(w).unwrap()).and_then(|x| x.potential).map(|p| c.doc().settings().wiring.potential_name(p))
    };
    assert_eq!(wire_potential(&mut c, &first).as_deref(), Some("24V"));

    // A line ending on another line's interior lands there (a T), in its own transaction; no
    // junction device: the new point joins the net.
    let (r, t) = one(&mut c, "wire", json!({"points": [[45, 30], [45, 0]]}));
    assert!(
        t.ops.iter().any(|op| matches!(op, Op::AddRoute { route, .. } if route.ends.iter().any(|e| e.route().is_some()))),
        "the end lands on the line: {:?}",
        t.ops
    );
    assert!(t.ops.iter().all(|op| !matches!(op, Op::CreateDevice { .. })), "no junction device");
    assert_eq!(r["number"], json!("24V-01"), "{r}");
    let net = c.exec("net", json!({"wire": first}));
    assert_eq!(net["number"], json!("24V-01"));
    assert_eq!(net["wires"].as_array().unwrap().len(), 2, "three points, two wires: {net}");

    // `place` a continuation.
    let (r, t) = one(&mut c, "place", json!({"symbol": "continuation", "at": [100, 0], "name": "0V"}));
    assert_eq!(r["name"], json!("0V"));
    assert!(t.ops.iter().any(|op| matches!(op, Op::CreateAid { aid, .. } if aid.continuation_name().map(|n| n.as_str()) == Some("0V"))));
    // A continuation is a named point, so the wire runs through a pair of them, from one
    // terminal to the other; its partner's line is drawn first and carries no wire yet.
    one(&mut c, "place", json!({"symbol": "continuation", "at": [200, 0], "name": "0V"}));
    let (r, _) = one(&mut c, "wire", json!({"points": [[200, 0], [200, 40]]}));
    assert!(r["wire"].is_null(), "no wire to a lonely continuation: {r}");
    let (r, _) = one(&mut c, "wire", json!({"points": [[100, 0], [100, 40]]}));
    assert_eq!(r["number"], json!("0V-01"), "a net named by a continuation takes its potential");
    let zero = r["wire"].as_str().unwrap().to_string();

    // `wirenumber`: fixes the number on the whole net; a number another net uses offers choices.
    let (r, t) = one(&mut c, "wirenumber", json!({"wire": first, "value": "24V-50"}));
    assert_eq!(r["fixed"], json!(true));
    assert_eq!(sets(&t, "wire_number"), 2, "the net's two wires");
    assert_eq!(sets(&t, "wire_number_fixed"), 2);
    let before = c.log();
    let m = c.refused("execute", json!({"command": "wirenumber", "params": {"wire": zero, "value": "24V-50"}}));
    assert!(m.contains("24V-50 is used by another net") && m.contains("\"swap\"") && m.contains("\"another\""), "{m}");
    assert!(m.contains("not \"merge\": they carry different potentials"), "{m}");
    assert_eq!(c.log(), before, "the refusal writes nothing");
    let (r, _) = one(&mut c, "wirenumber", json!({"wire": zero, "value": "24V-50", "conflict": "another"}));
    assert_eq!(r["number"], json!("24V-51"));
    let (r, _) = one(&mut c, "wirenumber", json!({"wire": zero, "value": "24V-50", "conflict": "swap"}));
    assert_eq!(r["swapped"], json!("24V-51"));
    assert_eq!(c.exec("net", json!({"wire": first}))["number"], json!("24V-51"));

    // `potential` sets the whole net's potential.
    let (r, t) = one(&mut c, "potential", json!({"wire": zero, "value": "0V"}));
    assert_eq!(r["potential"], json!("0V"));
    assert_eq!(sets(&t, "potential"), 1);

    // `wiresettings` and `renumberwires`.
    let (r, t) = one(&mut c, "wiresettings", json!({"scheme": "page", "digits": 3}));
    assert_eq!(r["scheme"], json!("page"));
    assert!(matches!(t.ops.as_slice(), [Op::SetProjectSettings { .. }]));
    c.exec("wirenumber", json!({"wire": first, "value": null}));
    c.exec("wirenumber", json!({"wire": zero, "value": null}));
    let (r, _) = one(&mut c, "renumberwires", json!({"scope": "all"}));
    assert_eq!(r["renumbered"], json!(2), "{r}");
    assert_eq!(c.exec("net", json!({"wire": zero}))["number"], json!("0V-1.001"));

    // Reads.
    let nets = c.exec("nets", json!({}));
    assert_eq!(nets["nets"].as_array().unwrap().len(), 2, "{nets}");
    // The continuation pair is one net, and `project` counts the same nets.
    assert!(nets["nets"].as_array().unwrap().iter().any(|n| n["continuations"].as_array().is_some_and(|a| !a.is_empty())), "{nets}");
    assert_eq!(c.exec("project", json!({}))["nets"], json!(2));
    let checks = c.exec("checks", json!({}));
    // The 0V continuation has its partner now, so no lonely-continuation row; the list answers.
    let rows = checks["checks"].as_array().unwrap();
    assert!(rows.iter().all(|x| x["kind"] != json!("lonely-continuation")), "{checks}");
    assert!(rows.iter().any(|x| x["kind"] == json!("required-blank")), "{checks}");

    // Writes off: every wiring write is refused; nets, net and checks answer.
    let mut r = reader();
    let before = r.log();
    for (cmd, params) in [
        ("wire", json!({"points": [[0, 0], [10, 0]], "potential": "24V"})),
        ("wirenumber", json!({"number": "01", "value": "X"})),
        ("potential", json!({"wire": "1", "value": "24V"})),
        ("wiresettings", json!({"scheme": "page"})),
        ("renumberwires", json!({})),
        ("place", json!({"symbol": "continuation", "at": [0, 0], "name": "24V"})),
    ] {
        let m = r.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.log(), before);
    r.exec("nets", json!({}));
    r.exec("checks", json!({}));
    let m = r.refused("execute", json!({"command": "net", "params": {"number": "24V-99"}}));
    assert!(m.contains("no net has number 24V-99"), "{m}");
    assert_eq!(r.log(), before);
}

// ---------- the canvas's OOPS, TRIM and -ARRAY on ECAD pages ----------

/// The handles of the lines and polylines on the active page (the sheet frame's included).
fn page_handles(c: &mut Client) -> Vec<String> {
    let mut out = Vec::new();
    for ty in ["line", "lwpolyline"] {
        let r = c.exec("entities", json!({"type": ty}));
        out.extend(r["entities"].as_array().into_iter().flatten().filter_map(|e| e["handle"].as_str().map(str::to_string)));
    }
    out
}

/// OOPS, TRIM and ARRAY through `execute`: OOPS of plain drawing and ARRAY copies are recorded
/// as the agent; OOPS of a wire and TRIM through a wire are refused with their reasons; with writes
/// off all three are refused before anything runs.
#[test]
fn oops_trim_and_classic_array_from_an_agent_are_recorded_or_refused() {
    let mut c = writer(SEED);
    let frame = page_handles(&mut c);
    c.exec("wire", json!({"points": [[0, 0], [60, 0]]}));
    let wire: Vec<String> = page_handles(&mut c).into_iter().filter(|h| !frame.contains(h)).collect();
    assert_eq!(wire.len(), 1, "the wire's route");
    c.exec("line", json!({"points": [[0, 15], [60, 15]]}));
    let line: Vec<String> = page_handles(&mut c).into_iter().filter(|h| !wire.contains(h) && !frame.contains(h)).collect();
    assert_eq!(line.len(), 1);
    // OOPS of a plain line: one transaction, the agent's.
    c.exec("erase", json!({"handles": line}));
    let n = c.log().len();
    c.exec("oops", json!({}));
    let log = c.log();
    assert_eq!(log.len(), n + 1);
    assert_eq!((log.last().unwrap().label.as_str(), &log.last().unwrap().author), ("Bring back erased on page 1", &Author::Agent(AGENT.into())));
    // ARRAY of the line: one transaction, the agent's.
    c.exec("array", json!({"handles": line, "rows": 2, "cols": 1, "rowSpacing": 10}));
    let log = c.log();
    assert_eq!(
        (log.len(), log.last().unwrap().label.as_str(), &log.last().unwrap().author),
        (n + 2, "Array on page 1", &Author::Agent(AGENT.into()))
    );
    // TRIM through the wire's middle, between two cutting edges, leaves a line at each side: one transaction, and one undo.
    let before = page_handles(&mut c);
    c.exec("line", json!({"points": [[20, -5], [20, 20]]}));
    c.exec("line", json!({"points": [[40, -5], [40, 20]]}));
    let edges: Vec<String> = page_handles(&mut c).into_iter().filter(|h| !before.contains(h)).collect();
    let (doc, n) = (c.doc(), c.log().len());
    c.exec("trim", json!({"handle": wire[0], "pick": [30, 0], "edges": edges}));
    let log = c.log();
    assert_eq!((log.len(), log.last().unwrap().label.as_str(), &log.last().unwrap().author), (n + 1, "Trim on page 1", &Author::Agent(AGENT.into())));
    assert_eq!(c.doc().routes().len(), doc.routes().len() + 1);
    c.exec("u", json!({}));
    assert_eq!(c.doc(), doc);
    let n = c.log().len();
    // OOPS of an erased wire is refused with its reason.
    c.exec("erase", json!({"handles": [wire[0]]}));
    let doc_erased = c.doc();
    let m = c.refused("execute", json!({"command": "oops", "params": {}}));
    assert!(m.contains("use UNDO"), "{m}");
    assert_eq!(c.doc(), doc_erased);
    c.exec("u", json!({}));
    assert_eq!(c.doc(), doc);
    assert_eq!(c.log().len(), n + 2, "the erase and its undo; nothing for the refusals");

    let mut r = reader();
    let before = r.log();
    for (cmd, params) in [("oops", json!({})), ("trim", json!({"handle": "1", "pick": [0, 0]})), ("-array", json!({"handles": [], "rows": 2}))] {
        let m = r.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
        assert_eq!(r.log(), before, "{cmd}");
    }
}

/// `list_commands` lists only what the gate offers, each marked read or write; `all: true` lists every
/// command with the refused ones marked and disabled; the filter still applies; the commands resource
/// says the same as the default list.
#[test]
fn list_commands_lists_what_the_gate_offers_each_marked() {
    let mut c = reader();
    let text = |r: &Value| r["content"][0]["text"].as_str().unwrap().to_string();
    let listed = c.call("list_commands", json!({}));
    let full = c.call("list_commands", json!({"all": true}));
    let (listed_text, full_text) = (text(&listed), text(&full));
    let listed: Vec<Value> = serde_json::from_str(&listed_text).unwrap();
    let full: Vec<Value> = serde_json::from_str(&full_text).unwrap();
    eprintln!("list_commands: {} entries, {} bytes; all: {} entries, {} bytes", listed.len(), listed_text.len(), full.len(), full_text.len());
    for e in &listed {
        let id = e["id"].as_str().unwrap();
        let offer = policy::offered(id).unwrap_or_else(|| panic!("{id} is listed but not offered"));
        assert_eq!(e["agent"], json!(offer.word()), "{id}");
    }
    for id in ["wire", "place", "line", "move", "u", "entities", "nets"] {
        assert!(listed.iter().any(|e| e["id"] == json!(id)), "{id} is offered");
    }
    assert_eq!(listed.iter().find(|e| e["id"] == json!("entities")).unwrap()["agent"], json!("read"));
    assert_eq!(listed.iter().find(|e| e["id"] == json!("wire")).unwrap()["agent"], json!("write"));
    for id in ["open", "lisp", "appload", "script", "audit", "layer", "3dorbit"] {
        assert!(!full.iter().any(|e| e["id"] == json!(id)), "{id} is no command");
    }
    for id in ["saveas", "qsave", "close"] {
        assert!(!listed.iter().any(|e| e["id"] == json!(id)), "{id} is not offered");
        let e = full.iter().find(|e| e["id"] == json!(id)).unwrap_or_else(|| panic!("{id} in the full list"));
        assert_eq!((&e["agent"], &e["enabled"]), (&json!("refused"), &json!(false)), "{id}");
        assert!(e["disabled_reason"].as_str().unwrap().contains("not available to agents"), "{id}");
    }
    assert!(full.len() > listed.len());
    assert_eq!(full.iter().filter(|e| e["agent"] != json!("refused")).count(), listed.len());
    // The filter applies to the offered list.
    let lines: Vec<Value> = serde_json::from_str(&text(&c.call("list_commands", json!({"filter": "pline"})))).unwrap();
    assert!(lines.iter().all(|e| e["agent"].is_string()) && lines.iter().any(|e| e["id"] == json!("pline")), "{lines:?}");
    // The command catalog resource is the offered list too.
    let r = c.request("resources/read", json!({"uri": "ecad://commands"}));
    let catalog: Vec<Value> = serde_json::from_str(r["result"]["contents"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(catalog.len(), listed.len());
}

/// Revs by letter (A, B …) for a test written with letter revs: the project's scheme set through `projectprops`.
pub(crate) fn letters(c: &mut Client) {
    c.exec("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}}));
}

/// A failed call says its sentence and its kind in fields too, so an agent need not parse prose; a
/// call that succeeds keeps its shape.
#[test]
fn a_failed_call_says_its_sentence_in_a_field_too() {
    let mut c = writer(91);
    let failing = [
        ("execute", json!({"command": "open", "params": {"path": "x.ecadproj"}})),
        ("execute", json!({"command": "wire", "params": {"points": [[0, 0]]}})),
        ("execute", json!({"command": "wire", "params": {"points": [[0, 0], [10, 0]]}, "dry_run": true})),
        ("save", json!({"path": "y.ecadproj"})),
        ("render", json!({"path": "z.png"})),
    ];
    for (tool, args) in failing {
        let r = c.call(tool, args.clone());
        assert_eq!(r["isError"], json!(true), "{tool} {args}: {r}");
        assert!(!r["content"][0]["text"].as_str().unwrap().is_empty(), "{r}");
        assert_eq!(r["structuredContent"]["error"], r["content"][0]["text"], "{tool} {args}: {r}");
        assert!(r["structuredContent"]["kind"].is_string(), "{tool} {args}: {r}");
    }
    let r = c.call("execute", json!({"command": "place", "params": {"symbol": "fuse", "at": [50, 50]}}));
    assert!(r.get("isError").is_none() && r.get("structuredContent").is_none(), "{r}");
}
