//! MCP contract tests over the live bridge. Each test builds an app
//! headless (egui_kittest) with agent access on at a free port, runs an `ecad-mcp --connect`
//! server on a second thread, and pumps the app's frames until each reply arrives (10 s guard).
//!
//! They live in the app's test executable (not `ecad-mcp`'s) because they need a `App`;
//! `ecad-mcp` stays below the UI layer.
//!
//! The live MCP bridge, from outside.
//!
//! Harness: a headless `App` (egui_kittest) with agent access turned on at a free
//! port through the `agentaccess` command, as the ECAD Dev row does; an `ecad-mcp` server in
//! `--connect` mode on its own thread, served over a pipe exactly as over stdio (closing the pipe
//! is stdin closing); the test thread pumps the app's frames until each reply arrives (10 s
//! guard, longer only for the 5 s hold). Raw control lines go over a real socket with the token
//! read from the control channel's token file.
//!
//! `Agent::use_settings` gives each test its own settings folder.

use crate::common::free_port;
use crate::window::common::{self, Opts};
use ecad_app::agent::controls as ac;
use ecad_app::agent::panel as ap;
use ecad_app::agent::{self, AgentState};
use ecad_app::shell::app::App;
use ecad_engine::agent::control::{QUIET, READ_AGAIN, TAKEN_BACK, another_has_control};
use ecad_engine::cables::views::Settings;
use ecad_mcp::bridge::Mode;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Author;
use ecad_model::{Transaction, TxKind};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

pub(crate) type H = Harness<'static, App>;

/// An app with agent access on (Change the drawing) at a free port, its listener started and its token file written:
/// Windows starts other programs to make that file, which is no part of how long a reply takes.
pub(crate) fn live_app() -> (H, u16) {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    let port = free_port();
    t.agent.control_flag(port);
    t.agent.hold = Duration::from_millis(400);
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(eframe::egui::vec2(1280.0, 800.0))
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            t,
        );
    h.run_steps(3);
    assert!(matches!(h.state().agent.listen(), agent::Listen::Listening(p) if p == port), "{:?}", h.state().agent.listen());
    token(port);
    (h, port)
}

/// A dropped window takes its context with it, also one an agent worked in: the tests of a run share one program, and a
/// context holds the fonts it read.
#[test]
fn a_dropped_window_leaves_no_context_behind() {
    struct Held(#[expect(dead_code, reason = "held, never read")] std::sync::Arc<()>);
    impl eframe::egui::Plugin for Held {
        fn debug_name(&self) -> &'static str {
            "ecad test held"
        }
    }
    let gone = |what: &str, h: H| {
        let ours = std::sync::Arc::new(());
        h.ctx.add_plugin(Held(ours.clone()));
        drop(h);
        assert_eq!(std::sync::Arc::strong_count(&ours), 1, "{what}: the context, and the plugin in it, is gone");
    };
    gone("a plain window", common::harness(Opts::new()));
    let settings = tempfile::tempdir().unwrap();
    gone("Settings", crate::window::ui::app_with(settings.path()));
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    gone("a window an agent works in", h);
}

/// The longest any answer is waited for. A busy machine takes many times as long as a free one, and an answer waits for a
/// flush to the disk, so only something that hangs meets this.
pub(crate) const GUARD: Duration = Duration::from_secs(240);

/// An `ecad-mcp --connect` server on its own thread (it is not `Send`).
pub(crate) struct Server {
    tx: Sender<Value>,
    rx: Receiver<Value>,
    next: u64,
}

pub(crate) fn server(port: u16, write: bool, name: &str) -> Server {
    server_in(port, write, name, None)
}

/// [`server`], which may write files in `folder`.
pub(crate) fn server_in(port: u16, write: bool, name: &str, folder: Option<PathBuf>) -> Server {
    let (tx, req_rx) = channel::<Value>();
    let (rep_tx, rx) = channel::<Value>();
    let name = name.to_string();
    std::thread::spawn(move || {
        let opts = Options { write, agent: Some(name), ..Options::default() };
        let mut s = EcadMcp::connect(port, false, ecad_mcp::opener(None, false, write, Default::default()), opts).unwrap();
        s.set_roots(ecad_canvas::file_access::AutomationRoots::new(folder.as_deref(), folder.as_deref()).unwrap()).unwrap();
        for msg in req_rx {
            if msg == json!("mode") {
                let m = s.mode().map_or("none", Mode::word);
                let _ = rep_tx.send(json!(m));
                continue;
            }
            if msg == json!("bye") {
                s.bye();
                let _ = rep_tx.send(Value::Null);
                continue;
            }
            let r = s.handle_line(&msg.to_string()).map_or(Value::Null, |r| serde_json::from_str(&r).unwrap());
            if rep_tx.send(r).is_err() {
                break;
            }
        }
    });
    let srv = Server { tx, rx, next: 1 };
    let init = json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "x", "version": "1"}}});
    srv.tx.send(init).unwrap();
    srv.rx.recv_timeout(GUARD).unwrap();
    srv
}

impl Server {
    /// Send `msg` and pump the app's frames until the reply comes.
    pub(crate) fn send(&mut self, h: &mut H, msg: Value) -> Value {
        self.tx.send(msg).unwrap();
        let start = Instant::now();
        loop {
            if let Ok(v) = self.rx.try_recv() {
                return v;
            }
            assert!(start.elapsed() < GUARD, "no reply within {GUARD:?}");
            h.run_steps(1);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub(crate) fn tool(&mut self, h: &mut H, name: &str, args: Value) -> Value {
        let id = self.next;
        self.next += 1;
        let r = self.send(h, json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": name, "arguments": args}}));
        assert!(r.get("error").is_none(), "{name} {r}");
        r["result"].clone()
    }

    /// A tool's JSON when it worked.
    pub(crate) fn ok(&mut self, h: &mut H, name: &str, args: Value) -> Value {
        let r = self.tool(h, name, args.clone());
        assert_ne!(r["isError"], json!(true), "{name} {args}: {r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// A tool's refusal.
    pub(crate) fn refused(&mut self, h: &mut H, name: &str, args: Value) -> String {
        let r = self.tool(h, name, args.clone());
        assert_eq!(r["isError"], json!(true), "{name} {args} should be refused: {r}");
        r["content"][0]["text"].as_str().unwrap().to_string()
    }

    pub(crate) fn exec(&mut self, h: &mut H, command: &str, params: Value) -> Value {
        self.ok(h, "execute", json!({"command": command, "params": params}))
    }

    pub(crate) fn exec_refused(&mut self, h: &mut H, command: &str, params: Value) -> String {
        self.refused(h, "execute", json!({"command": command, "params": params}))
    }

    pub(crate) fn mode(&mut self) -> String {
        self.tx.send(json!("mode")).unwrap();
        self.rx.recv_timeout(GUARD).unwrap().as_str().unwrap().to_string()
    }

    pub(crate) fn bye(&mut self, h: &mut H) {
        self.send(h, json!("bye"));
    }
}

pub(crate) fn wire(y: f64) -> Value {
    json!({"points": [[0.0, y], [60.0, y]]})
}

/// The project's log as (label, author) pairs.
pub(crate) fn authors(h: &mut H) -> Vec<Author> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.log().iter().map(|t| t.author.clone()).collect()).unwrap()
}

pub(crate) fn log_len(h: &mut H) -> usize {
    authors(h).len()
}

/// The lines drawn: [`wire`]'s lines end free, so each is a route and carries no wire (a wire runs
/// between two connection points).
pub(crate) fn conductors(h: &mut H) -> usize {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().routes().len()).unwrap()
}

/// Do `edit` as the person: with an agent in control, they take it back first and let the agent go on after.
fn with_control<R>(h: &mut H, edit: impl FnOnce(&mut H) -> R) -> R {
    let agent = h.state().agent.control.holder().is_some();
    if agent {
        h.state_mut().agent_control_toggle();
    }
    let r = edit(h);
    if agent {
        h.state_mut().agent_control_toggle();
    }
    r
}

/// A person's edit, through the ECAD command field.
pub(crate) fn person_wire(h: &mut H, y: f64) {
    let line = format!("wire {}", wire(y));
    let failed = with_control(h, |h| h.state_mut().submit_command(&line));
    assert!(failed.is_none(), "{failed:?}");
    h.run_steps(1);
}

fn agent(name: &str) -> Author {
    Author::Agent(name.into())
}

// ---------- one transaction per call, by the agent; the person's edits are the person's ----------

#[test]
fn agent_wires_are_the_agents_and_a_persons_edit_between_them_is_the_persons() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    let before = log_len(&mut h);
    let r = a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(r["ecadTransactions"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["ecadTransactions"][0]["author"], json!("agent tester"));
    assert_eq!(a.mode(), "bridged");
    person_wire(&mut h, 5.0);
    a.exec(&mut h, "wire", wire(10.0));
    let log = authors(&mut h);
    assert_eq!(log[before..], [agent("tester"), Author::User, agent("tester")]);
    assert_eq!(conductors(&mut h), 3);
    // The Agent panel's newest change is the last one; the command history names it.
    let b = record(&h).unwrap();
    assert_eq!(b.agent, "tester");
    assert_eq!(b.newest().unwrap().seq as usize, log.len());
    assert!(h.state().cad.session.log.iter().any(|l| l.starts_with("Agent tester: WIRE  #")), "{:?}", h.state().cad.session.log);
    assert_eq!(h.state().agent.frame_fixes, 0);
}

#[test]
fn refusals_read_the_same_over_the_bridge_as_headless() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    let mut local = EcadMcp::in_memory("same", 1, Options { write: true, agent: Some("tester".into()), ..Options::default() }).unwrap();
    let headless = |s: &mut EcadMcp, cmd: &str, params: Value| -> String {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": cmd, "params": params}}});
        let r: Value = serde_json::from_str(&s.handle_line(&line.to_string()).unwrap()).unwrap();
        r["result"]["content"][0]["text"].as_str().unwrap().to_string()
    };
    for (cmd, params) in [
        ("saveas", json!({})),
        ("line", json!({"path": "x.dxf", "points": [[0, 0], [1, 1]]})),
        ("undo", json!({"count": 3})),
        ("agentaccess", json!({"mode": "write"})),
        ("setvar", json!({"name": "auditctl", "value": 1})),
    ] {
        let bridged = a.exec_refused(&mut h, cmd, params.clone());
        assert_eq!(bridged, headless(&mut local, cmd, params), "{cmd}");
    }
}

// ---------- the person is the author again after every agent call ----------

#[test]
fn the_person_is_the_author_after_a_refused_a_failing_and_a_panicking_agent_call() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    // Refused by policy.
    a.exec_refused(&mut h, "saveas", json!({}));
    person_wire(&mut h, 1.0);
    // Failing in the engine.
    a.exec_refused(&mut h, "wire", json!({"points": "no"}));
    person_wire(&mut h, 2.0);
    // Panicking inside the ECAD command (fault injection): caught, and the person is the author.
    {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.faults.panic_in_command = true).unwrap();
    }
    let e = a.exec_refused(&mut h, "wire", wire(3.0));
    assert!(!e.is_empty());
    person_wire(&mut h, 4.0);
    let log = authors(&mut h);
    let n = log.len();
    assert_eq!(log[n - 3..], [Author::User, Author::User, Author::User], "{log:?}");
    assert_eq!(h.state().agent.frame_fixes, 0, "the author never had to be reset between frames");
}

// ---------- the cap per call, a batch is one call ----------

#[test]
fn a_batch_of_two_executes_on_one_line_records_at_most_one() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "ecadinspect", json!({}));
    let before = conductors(&mut h);
    let call = |id: u64, y: f64| json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": wire(y)}}});
    let r = a.send(&mut h, json!([call(10, 0.0), call(11, 5.0)]));
    let replies = r.as_array().unwrap();
    assert_eq!(replies.len(), 2);
    assert_ne!(replies[0]["result"]["isError"], json!(true), "{r}");
    assert_eq!(replies[1]["result"]["isError"], json!(true), "{r}");
    assert!(replies[1]["result"]["content"][0]["text"].as_str().unwrap().contains("at most"), "{r}");
    assert_eq!(conductors(&mut h), before + 1);
}

// ---------- writes off ----------

#[test]
fn read_only_access_or_a_server_without_write_refuses_every_change_and_save() {
    let (mut h, port) = live_app();
    h.state_mut().agent.pref.mode = ecad_engine::agent::access::Mode::Read;
    let mut a = server(port, true, "tester");
    let before = log_len(&mut h);
    assert_eq!(a.exec_refused(&mut h, "wire", wire(0.0)), agent::READ_ONLY);
    assert!(a.refused(&mut h, "save", json!({})).contains("Read only"));
    assert!(a.ok(&mut h, "ecad_project", json!({}))["head"].is_number());
    assert_eq!(log_len(&mut h), before);

    h.state_mut().agent.pref.mode = ecad_engine::agent::access::Mode::Write;
    let mut b = server(port, false, "reader");
    assert_eq!(b.exec_refused(&mut h, "wire", wire(0.0)), ecad_engine::agent::policy::WRITES_OFF);
    assert!(b.refused(&mut h, "save", json!({})).contains("read-only"));
    assert!(b.ok(&mut h, "ecad_history", json!({}))["count"].as_u64().is_some());
    assert_eq!(log_len(&mut h), before);
}

#[test]
fn the_pdf_of_the_windows_project_goes_to_the_servers_write_folder() {
    let dir = tempfile::tempdir().unwrap();
    let (mut h, port) = live_app();
    let mut a = server_in(port, true, "tester", Some(dir.path().into()));
    a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(a.mode(), "bridged");
    let target = dir.path().join("book.pdf");
    let path = target.to_string_lossy().into_owned();
    let v = a.exec(&mut h, "printbook", json!({"path": path}));
    assert_eq!((&v["files"][0]["path"], &v["files"][0]["data"]), (&json!(path), &Value::Null), "{v}");
    assert!(std::fs::read(&target).unwrap().starts_with(b"%PDF"));
    assert!(a.exec_refused(&mut h, "printbook", json!({"path": path})).contains("replace: true"));
    // Read only in the window is read only here too.
    h.state_mut().agent.pref.mode = ecad_engine::agent::access::Mode::Read;
    let other = dir.path().join("other.pdf");
    a.exec_refused(&mut h, "printbook", json!({"path": other.to_string_lossy()}));
    assert!(!other.exists());
}

// ---------- the busy rule ----------

#[test]
fn a_write_waits_while_the_person_is_in_the_middle_of_wire_then_is_refused_unrun() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "ecadinspect", json!({}));
    h.state_mut().cad.session.cmdline("wire").unwrap();
    h.run_steps(1);
    assert!(h.state().cad.session.running.is_some());
    let before = log_len(&mut h);
    // Reads are answered at once: not held. A read held like a write would take the whole hold, so
    // the hold is made long for this step and the read must come back inside it (no wall-time
    // guess that a loaded machine overruns).
    let hold = h.state().agent.hold;
    h.state_mut().agent.hold = Duration::from_secs(120);
    let start = Instant::now();
    a.ok(&mut h, "ecad_project", json!({}));
    assert!(start.elapsed() < h.state().agent.hold, "the read was held: {:?}", start.elapsed());
    h.state_mut().agent.hold = hold;
    let start = Instant::now();
    let e = a.exec_refused(&mut h, "wire", wire(0.0));
    assert!(start.elapsed() >= h.state().agent.hold, "held first");
    assert_eq!(e, agent::held_refusal(&agent::Busy::Running("WIRE".into())));
    assert_eq!(log_len(&mut h), before);
    h.state_mut().cad.session.cancel();
    a.exec(&mut h, "wire", wire(0.0));
}

// ---------- raw methods ----------

/// Send raw JSON lines with (or without) the token on one connection while the app runs.
fn raw(h: &mut H, port: u16, lines: Vec<Value>) -> Vec<Value> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let mut c = TcpStream::connect(("127.0.0.1", port)).unwrap();
        c.set_read_timeout(Some(GUARD)).unwrap();
        let mut r = BufReader::new(c.try_clone().unwrap());
        let mut out = Vec::new();
        for l in lines {
            if writeln!(c, "{l}").is_err() {
                break;
            }
            let mut s = String::new();
            if r.read_line(&mut s).unwrap_or(0) == 0 {
                break;
            }
            out.push(serde_json::from_str::<Value>(&s).unwrap());
        }
        tx.send(out).unwrap();
    });
    let start = Instant::now();
    loop {
        if let Ok(v) = rx.try_recv() {
            return v;
        }
        assert!(start.elapsed() < GUARD, "no raw replies within {GUARD:?}");
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn raw_methods_are_refused_and_change_nothing_and_a_request_without_the_token_is_unauthorized() {
    let (mut h, port) = live_app();
    let token = token(port);
    let before = log_len(&mut h);
    let reqs: Vec<Value> = [
        ("cmdline.input", json!({"text": "line 0,0 1,1"})),
        ("cmdline.script", json!({"text": "line 0,0 1,1\n"})),
        ("app.open", json!({"path": "x.ecadproj"})),
        ("app.save", json!({})),
        ("ui.click", json!({"x": 1, "y": 1})),
        ("ui.key", json!({"key": "Enter"})),
        ("engine.execute", json!({"command": "agentaccess", "params": {"mode": "write"}})),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (m, p))| json!({"id": i, "method": m, "params": p, "token": token}))
    .collect();
    for r in raw(&mut h, port, reqs) {
        assert_eq!(r["ok"], json!(false), "{r}");
        assert_eq!(r["state"], json!("not-run"), "{r}");
        assert!(r["error"].as_str().unwrap().starts_with("not offered over ECAD's port"), "{r}");
    }
    assert_eq!(log_len(&mut h), before);
    assert_eq!(h.state().agent.pref.mode, ecad_engine::agent::access::Mode::Write);
    let r = raw(&mut h, port, vec![json!({"id": 1, "method": "ping"})]);
    assert!(r[0]["error"].as_str().unwrap().starts_with("unauthorized"), "{r:?}");
}

// ---------- an agent undoes only its own steps ----------

#[test]
fn an_agent_undo_of_the_persons_step_is_refused_and_of_its_own_works() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    person_wire(&mut h, 5.0);
    let e = a.exec_refused(&mut h, "u", json!({}));
    assert!(e.contains("is the designer's; an agent undoes only its own steps"), "{e}");
    assert_eq!(conductors(&mut h), 2);
    a.exec(&mut h, "wire", wire(10.0));
    let r = a.exec(&mut h, "u", json!({}));
    assert_eq!(r["ecadTransactions"][0]["author"], json!("agent tester"));
    assert_eq!(conductors(&mut h), 2);
    let r = a.exec(&mut h, "redo", json!({}));
    assert_eq!(r["ecadTransactions"].as_array().unwrap().len(), 1);
    assert_eq!(conductors(&mut h), 3);
}

// ---------- one writer ----------

#[test]
fn a_second_writer_reads_until_the_first_says_bye() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "first");
    a.exec(&mut h, "wire", wire(0.0));
    let mut b = server(port, true, "second");
    let e = b.exec_refused(&mut h, "wire", wire(5.0));
    assert_eq!(e, another_has_control("first"));
    assert!(b.ok(&mut h, "ecad_project", json!({}))["head"].is_number());
    a.bye(&mut h);
    b.exec(&mut h, "wire", wire(5.0));
    assert_eq!(conductors(&mut h), 2);
}

// ---------- modes ----------

#[test]
fn headless_until_a_window_answers_then_bridged_and_headless_sticks_after_a_change() {
    let port = free_port();
    let mut a = server(port, true, "tester");
    let (tx, rx) = channel::<Value>();
    // No window: headless (no app frames needed).
    let call = |s: &mut Server, msg: Value| -> Value {
        s.tx.send(msg).unwrap();
        s.rx.recv_timeout(GUARD).unwrap()
    };
    let conn = |id: u64| json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "ecad_connection", "arguments": {}}});
    let r = call(&mut a, conn(1));
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("\"headless\""), "{r}");
    drop((tx, rx));
    // The window opens before anything was recorded headless: the next call is bridged.
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.agent.control_flag(port);
    let mut h: H = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        t,
    );
    h.run_steps(3);
    a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(a.mode(), "bridged");
    // A fresh server that records headless first stays headless when a window answers later.
    let port2 = free_port();
    let mut b = server(port2, true, "tester");
    let r = call(
        &mut b,
        json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": wire(0.0)}}}),
    );
    assert_ne!(r["result"]["isError"], json!(true), "{r}");
    assert_eq!(b.mode(), "headless");
    h.state_mut().agent = {
        let mut ag = agent::Agent::from_settings(ecad_engine::cables::views::Settings::none());
        ag.control_flag(port2);
        ag
    };
    h.run_steps(3);
    let r = call(&mut b, conn(3));
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("\"headless\""), "{r}");
}

// ---------- off by default ----------

#[test]
fn with_no_preference_and_no_control_flag_nothing_listens() {
    let tmp = tempfile::Builder::new().prefix("ecad-035-off-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.agent.use_settings(ecad_engine::cables::views::Settings::at(&dir));
    let mut h: H = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        t,
    );
    h.run_steps(3);
    assert_eq!(h.state().agent.listen(), agent::Listen::Off);
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    assert!(record(&h).is_none());
}

// ---------- the session record after scripted calls ----------

#[test]
fn the_session_record_follows_hello_writes_refusals_and_bye() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    let b = record(&h).unwrap();
    assert_eq!(b.steps, 1);
    assert!(matches!(h.state().agent.state(), AgentState::Changing { .. } | AgentState::Connected { .. }));
    a.exec_refused(&mut h, "saveas", json!({}));
    assert!(record(&h).unwrap().refusal.unwrap().text.contains("SAVEAS"));
    a.exec(&mut h, "wire", wire(5.0));
    assert!(record(&h).unwrap().refusal.is_none(), "cleared by the next accepted call");
    // A person's edit changes nothing in the record.
    let before = record(&h).unwrap();
    person_wire(&mut h, 9.0);
    h.run_steps(2);
    assert_eq!(record(&h).unwrap().steps, before.steps);
    assert_eq!(record(&h).unwrap().newest().map(|c| c.seq), before.newest().map(|c| c.seq));
    a.bye(&mut h);
    h.run_steps(2);
    assert!(!record(&h).unwrap().live(), "finished, kept until dismissed");
}

// ---------- the frame check resets a stray author and keeps access on ----------

#[test]
fn an_agent_author_found_between_frames_is_reset_and_access_stays_on() {
    let (mut h, port) = live_app();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.caller.author = Author::Agent("stray".into())).unwrap();
    }
    h.run_steps(1);
    assert_eq!(h.state().agent.frame_fixes, 1);
    assert!(!h.state().agent.author_pending);
    assert!(h.state().agent.on(), "access is not turned off");
    person_wire(&mut h, 5.0);
    assert_eq!(authors(&mut h).last(), Some(&Author::User));
    a.exec(&mut h, "wire", wire(10.0));
}

// ---------- a headless read does not keep the file locked ----------

#[test]
fn a_headless_read_leaves_the_file_for_the_window_and_the_bridged_write_is_recorded() {
    let dir = std::env::temp_dir().join(format!("ecad-035-lock-{}", ecad_engine::session_seed()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("lock.ecadproj").to_string_lossy().into_owned();
    drop(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    let port = free_port();
    // The server is given the file, and its first call is a read while no window is open.
    let (tx, req_rx) = channel::<Value>();
    let (rep_tx, rx) = channel::<Value>();
    let file = path.clone();
    std::thread::spawn(move || {
        let opts = Options { write: true, agent: Some("tester".into()), ..Options::default() };
        let mut s = EcadMcp::connect(port, false, ecad_mcp::opener(Some(file), false, true, Default::default()), opts).unwrap();
        for msg in req_rx {
            let r = s.handle_line(&msg.to_string()).map_or(Value::Null, |r| serde_json::from_str(&r).unwrap());
            if rep_tx.send(r).is_err() {
                break;
            }
        }
    });
    let mut a = Server { tx, rx, next: 1 };
    a.tx.send(json!({"jsonrpc": "2.0", "id": 0, "method": "tools/call", "params": {"name": "ecad_project", "arguments": {}}})).unwrap();
    let r = a.rx.recv_timeout(GUARD).unwrap();
    assert!(r["result"]["content"][0]["text"].as_str().unwrap().contains("\"path\""), "a headless read: {r}");
    // The person opens the same file in the window, writable.
    ecad_engine::install();
    let mut t = App::with_file(None, &path).unwrap();
    assert!(t.notice().is_none(), "{:?}", t.notice());
    assert_eq!(t.status().unwrap().file.read_only, None, "the window has the file writable");
    t.agent.control_flag(port);
    let mut h: H = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        t,
    );
    h.run_steps(3);
    let before = conductors(&mut h);
    let w = a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(w["ecadTransactions"][0]["author"], json!("agent tester"), "{w}");
    assert_eq!(conductors(&mut h), before + 1);
    a.ok(&mut h, "save", json!({}));
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------- `restore` keeps to the agent's own steps ----------

#[test]
fn an_agent_restore_over_the_persons_steps_is_refused_and_over_its_own_works() {
    let (mut h, port) = live_app();
    // Restore works on a saved project (branches live in its file).
    let dir = std::env::temp_dir().join(format!("ecad-035-restore-{}", ecad_engine::session_seed()));
    std::fs::create_dir_all(&dir).unwrap();
    h.state_mut().save_as(&dir.join("restore.ecadproj").to_string_lossy()).unwrap();
    h.run_steps(1);
    let mut a = server(port, true, "tester");
    let start = log_len(&mut h) as u64;
    a.exec(&mut h, "wire", wire(0.0));
    person_wire(&mut h, 5.0);
    a.exec(&mut h, "wire", wire(10.0));
    let before = log_len(&mut h);
    let e = a.exec_refused(&mut h, "restore", json!({"seq": start}));
    assert_eq!(e, ecad_engine::agent::gate::not_own_step(start + 2, "Wire on page 1"), "the person's #{} is in the way", start + 2);
    assert_eq!(log_len(&mut h), before, "nothing recorded");
    assert_eq!(conductors(&mut h), 3);
    // Back to just before the agent's own last wire: only its own step is taken back.
    let r = a.exec(&mut h, "restore", json!({"seq": start + 2}));
    assert_eq!(r["ecadTransactions"][0]["author"], json!("agent tester"), "{r}");
    assert_eq!(conductors(&mut h), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

fn harness_with(deltas: Option<crate::window::common::Deltas>) -> Harness<'static, App> {
    common::harness(Opts::new().panels().deltas(deltas))
}

fn document(h: &mut Harness<'static, App>) -> ecad_model::Document {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

const AGENT: &str = "claude-code";

/// Each test has its own settings folder (`Agent::use_settings`), so tests run in parallel.
fn lock() {}

fn listening(port: u16) -> bool {
    TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)).is_ok()
}

fn settings_dir(what: &str) -> PathBuf {
    std::env::temp_dir().join(format!("ecad-t035-{what}-{}", ecad_engine::session_seed()))
}

/// An app whose agent access reads and writes `dir`.
fn app_in(dir: &std::path::Path) -> H {
    let mut h = harness_with(None);
    h.state_mut().agent.use_settings(Settings::at(dir));
    h.run_steps(2);
    h
}

/// The `agentaccess` command, run as the person does: `{}` reads, `{mode?, port?}` sets; replies
/// `{mode, port, listening, status}` (read again after the frame applied it).
fn agentaccess(h: &mut H, params: Value) -> Value {
    let r = h.state_mut().cad.run("agentaccess", params.clone()).unwrap_or_else(|e| panic!("agentaccess {params}: {e}"));
    h.run_steps(3);
    if params.as_object().is_some_and(|o| !o.is_empty()) {
        return h.state_mut().cad.run("agentaccess", json!({})).unwrap_or(r);
    }
    r
}

/// The frame-invariant diagnostic counter.
fn author_resets(h: &H) -> u64 {
    h.state().agent.frame_fixes
}

/// The agent session's record (live, or finished and kept), when there is one.
fn record(h: &H) -> Option<ecad_app::agent::AgentView> {
    h.state().agent_view().cloned()
}

fn access_file(dir: &std::path::Path) -> PathBuf {
    ecad_engine::agent::access::file(&Settings::at(dir)).unwrap()
}

/// An app with agent access set to `mode` at a fresh port. Dropping it turns access Off, removes
/// the settings folder and closes the app (token revoked).
struct Live {
    h: H,
    port: u16,
    dir: PathBuf,
    /// Close as the window closing does: no `agentaccess off` first.
    hard_close: bool,
}

impl Live {
    fn new(mode: &str) -> Self {
        let port = free_port();
        let dir = settings_dir(mode);
        let mut h = app_in(&dir);
        let r = agentaccess(&mut h, json!({"mode": mode, "port": port}));
        assert_eq!(r["mode"], json!(mode), "{r}");
        assert_eq!(r["port"], json!(port), "{r}");
        if mode != "off" {
            assert_eq!(r["listening"], json!(true), "{r}");
            assert!(listening(port), "{mode}: the app listens on {port}");
        }
        Live { h, port, dir, hard_close: false }
    }

    /// An app on `port` turned on to Change the drawing, as the person does.
    fn at(port: u16) -> Self {
        let dir = settings_dir("at");
        let mut h = app_in(&dir);
        let r = agentaccess(&mut h, json!({"mode": "write", "port": port}));
        assert_eq!(r["listening"], json!(true), "{r}");
        Live { h, port, dir, hard_close: false }
    }

    fn pump(&mut self) {
        self.h.run_steps(1);
        std::thread::sleep(Duration::from_millis(2));
    }

    fn log(&mut self) -> Vec<Transaction> {
        let t = self.h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.ledger.full_log().unwrap()).unwrap()
    }

    /// The lines drawn (the tests' lines end free: routes that carry no wire).
    fn wires(&mut self) -> usize {
        document(&mut self.h).routes().len()
    }

    /// The project's author and transaction budget now.
    fn author(&mut self) -> (Author, Option<usize>) {
        let t = self.h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| (p.caller.author.clone(), p.caller.tx_budget)).unwrap()
    }

    /// A person's edit, through the app's command path (the ECAD command field's path).
    fn person_wire(&mut self, y: f64) -> Transaction {
        let n = self.log().len();
        let line = format!("wire {}", json!({"points": [[0.0, y], [60.0, y]]}));
        let e = with_control(&mut self.h, |h| h.state_mut().submit_command(&line));
        assert!(e.is_none(), "{e:?}");
        self.h.run_steps(2);
        let log = self.log();
        assert_eq!(log.len(), n + 1, "the person's wire is one transaction");
        log.last().cloned().unwrap()
    }

    fn echoes(&self) -> Vec<String> {
        self.h.state().cad.session.log.clone()
    }

    /// The agent state's words now (the icon's name and tooltip).
    fn state_text(&self) -> String {
        self.h.state().agent.state().words()
    }

    /// Open the Agent panel and click its control named `name`.
    fn panel_click(&mut self, name: &str) {
        self.h.state_mut().set_agent_panel(true);
        self.h.run_steps(2);
        self.click(name);
    }

    /// Open the Agent panel and click Undo session (`Undo session (N)`).
    fn undo_session(&mut self) {
        let label = format!("Undo session ({})", record(&self.h).map_or(0, |b| b.steps));
        self.panel_click(&label);
    }

    fn click(&mut self, name: &str) {
        // Scrolled into view, past egui's double-click window (simulated time), so each click is
        // a single click.
        self.h.query_by_label(name).unwrap_or_else(|| self.h.get(crate::common::by_id(name))).scroll_to_me();
        self.h.run_steps(30);
        self.h.query_by_label(name).unwrap_or_else(|| self.h.get(crate::common::by_id(name))).click();
        self.h.run_steps(3);
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        if !self.hard_close {
            let _ = self.h.state_mut().cad.run("agentaccess", json!({"mode": "off"}));
            self.h.run_steps(1);
        }
        self.h.state_mut().on_exit();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// ---------- the agent: an `ecad-mcp --connect` server on its own thread ----------

/// stdin of the server: lines sent over a channel; dropping the sender is end of input.
struct Pipe {
    rx: Receiver<Vec<u8>>,
    buf: Vec<u8>,
    at: usize,
}

impl Read for Pipe {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        if self.at >= self.buf.len() {
            match self.rx.recv() {
                Ok(b) => {
                    self.buf = b;
                    self.at = 0;
                }
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.buf.len() - self.at);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// stdout of the server: every line goes back over a channel.
struct Lines {
    tx: Sender<String>,
    buf: Vec<u8>,
}

impl Write for Lines {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.buf.extend_from_slice(b);
        while let Some(i) = self.buf.iter().position(|c| *c == b'\n') {
            let line: Vec<u8> = self.buf.drain(..=i).collect();
            let _ = self.tx.send(String::from_utf8_lossy(&line).trim().to_string());
        }
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Agent {
    to: Option<Sender<Vec<u8>>>,
    from: Receiver<String>,
    next: u64,
    done: Option<std::thread::JoinHandle<()>>,
}

impl Agent {
    /// `ecad-mcp --connect <port> [--write]`, initialized as client `name`.
    fn start(live: &mut Live, name: &str, write: bool) -> Self {
        Self::start_at(live.port, name, write, Some(live))
    }

    /// The same, at `port`, pumping `live` (if any) while waiting.
    fn start_at(port: u16, name: &str, write: bool, live: Option<&mut Live>) -> Self {
        let (to, rx) = channel::<Vec<u8>>();
        let (tx, from) = channel::<String>();
        let done = std::thread::spawn(move || {
            let p = port.to_string();
            let mut args: Vec<String> =
                ["--automation-read-root", ".", "--automation-write-root", ".", "--connect"].map(String::from).into_iter().chain([p]).collect();
            if write {
                args.push("--write".into());
            }
            let Ok(ecad_mcp::args::Invocation::Serve { project, create, options, connect: Some(port), launch, .. }) =
                ecad_mcp::args::parse_args(args.iter().map(Into::into))
            else {
                return;
            };
            // As `main.rs` starts it for `--connect PORT`.
            let opener = ecad_mcp::opener(project, create, options.write, options.settings.clone());
            let Ok(mut s) = ecad_mcp::EcadMcp::connect(port, launch, opener, options) else { return };
            let _ = s.serve(BufReader::new(Pipe { rx, buf: Vec::new(), at: 0 }), Lines { tx, buf: Vec::new() });
        });
        let mut a = Agent { to: Some(to), from, next: 1, done: Some(done) };
        let init =
            a.request(live, "initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": name, "version": "1"}}));
        assert!(init.get("result").is_some(), "{init}");
        a.send_line(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string());
        a
    }

    fn send_line(&mut self, line: &str) {
        let mut b = line.as_bytes().to_vec();
        b.push(b'\n');
        self.to.as_ref().unwrap().send(b).unwrap();
    }

    /// Wait for the next reply, pumping the app's frames meanwhile.
    fn wait(&mut self, mut live: Option<&mut Live>) -> Value {
        let t0 = Instant::now();
        loop {
            if let Ok(line) = self.from.try_recv() {
                return serde_json::from_str(&line).unwrap_or_else(|e| panic!("not JSON-RPC: {line:?} ({e})"));
            }
            assert!(t0.elapsed() < GUARD, "no reply within {GUARD:?}");
            match live.as_deref_mut() {
                Some(l) => l.pump(),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }

    fn request(&mut self, live: Option<&mut Live>, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send_line(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}).to_string());
        let v = self.wait(live);
        assert_eq!(v["id"], json!(id), "{v}");
        v
    }

    fn call(&mut self, live: &mut Live, tool: &str, args: Value) -> Value {
        let r = self.request(Some(live), "tools/call", json!({"name": tool, "arguments": args}));
        r.get("result").cloned().unwrap_or_else(|| json!({"isError": true, "content": [{"type": "text", "text": r["error"]["message"]}]}))
    }

    fn ok(&mut self, live: &mut Live, tool: &str, args: Value) -> Value {
        let r = self.call(live, tool, args.clone());
        assert_ne!(r["isError"], json!(true), "{tool} {args}: {r}");
        serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap_or(Value::Null)
    }

    fn refused(&mut self, live: &mut Live, tool: &str, args: Value) -> String {
        let r = self.call(live, tool, args.clone());
        assert_eq!(r["isError"], json!(true), "{tool} {args} should be refused: {r}");
        r["content"][0]["text"].as_str().unwrap_or_default().to_string()
    }

    fn exec(&mut self, live: &mut Live, command: &str, params: Value) -> Value {
        self.ok(live, "execute", json!({"command": command, "params": params}))
    }

    fn exec_refused(&mut self, live: &mut Live, command: &str, params: Value) -> String {
        self.refused(live, "execute", json!({"command": command, "params": params}))
    }

    fn wire(&mut self, live: &mut Live, y: f64) -> Value {
        self.exec(live, "wire", json!({"points": [[0.0, y], [60.0, y]]}))
    }

    fn connection(&mut self, live: Option<&mut Live>) -> Value {
        let r = self.request(live, "tools/call", json!({"name": "ecad_connection", "arguments": {}}));
        serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// Close stdin (the server says `ecad.bye`) and wait for the server to end, pumping.
    fn close(mut self, live: Option<&mut Live>) {
        self.to = None;
        let t0 = Instant::now();
        let mut live = live;
        while !self.done.as_ref().is_some_and(std::thread::JoinHandle::is_finished) {
            assert!(t0.elapsed() < GUARD, "the server ends when stdin closes");
            match live.as_deref_mut() {
                Some(l) => l.pump(),
                None => std::thread::sleep(Duration::from_millis(5)),
            }
        }
    }
}

// ---------- raw control lines over the socket ----------

/// The window's token. The window writes it just after it takes the port.
/// Whether the listener on `port` takes `token`. It answers this itself, so no frame of the window is needed.
fn taken(port: u16, token: &str) -> bool {
    let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) else { return false };
    s.set_read_timeout(Some(GUARD)).unwrap();
    let mut line = String::new();
    let asked = writeln!(s, "{}", json!({"id": 0, "method": "control.running", "token": token}));
    asked.is_ok() && BufReader::new(s).read_line(&mut line).is_ok() && line.contains("\"ok\":true")
}

/// The token of the window on `port`, once the window takes it. Until its listener has written its own, the file can be
/// one that an earlier window on that port left behind, and a request with that is refused and its connection closed.
fn token(port: u16) -> String {
    let start = Instant::now();
    loop {
        if let Some(t) = ecad_engine::agent::channel::token(port).filter(|t| taken(port, t)) {
            return t;
        }
        assert!(start.elapsed() < GUARD, "no token file for port {port}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Send `lines` on one connection from another thread; collect one reply per line while pumping.
fn raw_live(live: &mut Live, lines: Vec<Value>) -> Vec<Value> {
    let port = live.port;
    let n = lines.len();
    let (tx, rx) = channel::<Value>();
    let sender = std::thread::spawn(move || {
        let Ok(mut s) = TcpStream::connect(("127.0.0.1", port)) else { return };
        let _ = s.set_read_timeout(Some(GUARD));
        let mut r = BufReader::new(s.try_clone().unwrap());
        for l in lines {
            if writeln!(s, "{l}").is_err() {
                return;
            }
            let mut line = String::new();
            if r.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let _ = tx.send(serde_json::from_str(&line).unwrap_or(json!({"unparsed": line})));
        }
    });
    let mut out = Vec::new();
    let t0 = Instant::now();
    while out.len() < n {
        let over = sender.is_finished();
        while let Ok(v) = rx.try_recv() {
            out.push(v);
        }
        if out.len() >= n {
            break;
        }
        assert!(!over, "the connection ended with {} replies of {n}: {out:?}", out.len());
        assert!(t0.elapsed() < GUARD, "raw replies: got {} of {n}: {out:?}", out.len());
        live.pump();
    }
    out
}

fn line(port: u16, id: u64, method: &str, params: Value) -> Value {
    json!({"id": id, "method": method, "params": params, "token": token(port)})
}

fn session_id(n: u64) -> String {
    format!("{n:016x}")
}

fn hello(port: u16, id: u64, session: &str, name: &str, write: bool) -> Value {
    line(port, id, "ecad.hello", json!({"session": session, "name": name, "write": write, "client_version": "t035"}))
}

fn assert_not_run(r: &Value, says: &str) {
    assert_eq!(r["ok"], json!(false), "{r}");
    assert_eq!(r["state"], json!("not-run"), "{r}");
    let e = r["error"].as_str().unwrap_or_default();
    assert!(e.contains(says), "{says:?} not in {e:?}");
}

fn logged_authors(log: &[Transaction]) -> Vec<String> {
    log.iter().map(|t| ecad_file::history::logged_author_text(&t.author)).collect()
}

fn agent_author() -> Author {
    Author::Agent(AGENT.into())
}

// ============================================================================================
// Off by default; the token is required
// ============================================================================================

#[test]
fn with_no_preference_nothing_listens() {
    lock();
    let dir = settings_dir("ac1");
    let default_before = listening(ecad_engine::agent::access::DEFAULT_PORT);
    let port = free_port();
    let mut h = app_in(&dir);
    h.run_steps(10);
    assert!(!listening(port), "a free port stays closed");
    if default_before {
        eprintln!("47823 was already in use before the app started (another ECAD?); only the free port is checked");
    } else {
        assert!(!listening(47823), "the default port is not opened without the preference");
    }
    h.state_mut().on_exit();
}

#[test]
fn access_is_off_by_default_and_the_reply_says_so() {
    lock();
    let dir = settings_dir("ac1b");
    let mut h = app_in(&dir);
    let r = agentaccess(&mut h, json!({}));
    assert_eq!(r["mode"], json!("off"), "{r}");
    assert_eq!(r["port"], json!(47823), "{r}");
    assert_eq!(r["listening"], json!(false), "{r}");
    assert!(!access_file(&dir).exists(), "reading the preference writes nothing");
    h.state_mut().on_exit();
}

#[test]
fn a_request_without_the_token_is_refused() {
    lock();
    let mut live = Live::new("write");
    let before = live.log();
    let p = live.port;
    let r = raw_live(&mut live, vec![json!({"id": 1, "method": "ping"})]);
    assert_eq!(r[0]["ok"], json!(false), "{r:?}");
    assert!(r[0]["error"].as_str().unwrap().contains("unauthorized"), "{r:?}");
    let r = raw_live(
        &mut live,
        vec![json!({"id": 2, "method": "ecad.hello", "params": {"session": session_id(1), "name": "x", "write": true}, "token": "0".repeat(64)})],
    );
    assert!(r[0]["error"].as_str().unwrap().contains("unauthorized"), "{r:?}");
    // With the token, ping answers.
    let r = raw_live(&mut live, vec![line(p, 3, "ping", json!({}))]);
    assert_ne!(r[0]["ok"], json!(false), "{r:?}");
    assert_eq!(live.log(), before);
}

// ============================================================================================
// Three wires by the agent, one transaction each, the Agent panel shows the last one
// ============================================================================================

#[test]
fn three_wires_by_the_agent_appear_in_the_agent_panel() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    let conn = a.connection(Some(&mut live));
    assert_eq!(conn["mode"], json!("bridged"), "{conn}");
    assert_eq!(conn["port"], json!(live.port), "{conn}");
    assert_eq!(conn["control"], json!("person"), "saying hello takes nothing: {conn}");
    assert_eq!(conn["app"]["writes"], json!(true), "{conn}");
    let start = live.log().len();
    let wires_before = live.wires();
    let mut last_seq = 0;
    for y in [0.0, 5.0, 10.0] {
        let n = live.log().len();
        let r = a.wire(&mut live, y);
        let log = live.log();
        assert_eq!(log.len(), n + 1, "one transaction per call: {r}");
        let t = log.last().unwrap();
        assert_eq!(t.author, agent_author(), "{}", t.label);
        assert_eq!(r["ecadTransactions"][0]["author"], json!(format!("agent {AGENT}")), "{r}");
        assert_eq!(r["ecadTransactions"][0]["seq"], json!(t.seq), "{r}");
        last_seq = t.seq;
    }
    assert_eq!(live.log().len(), start + 3);
    assert_eq!(live.wires(), wires_before + 3, "the wires are on the app's project");
    // The Agent panel.
    let b = record(&live.h).expect("a session record while an agent is connected");
    assert_eq!(b.agent, AGENT);
    assert_eq!(b.steps, 3);
    assert_eq!(b.newest().map(|c| c.seq), Some(last_seq));
    let state = live.state_text();
    assert!(state.contains("changing"), "{state}");
    live.h.state_mut().set_agent_panel(true);
    live.h.run_steps(2);
    let words = live.state_text();
    assert!(
        live.h.query_all_by_role_and_label(eframe::egui::accesskit::Role::Label, &words).next().is_some(),
        "the panel's state pill, named by the state's words"
    );
    let last = ap::change_text(b.newest().unwrap());
    assert!(last.contains(&format!("#{last_seq}")) && last.contains("Wire"), "{last}");
    assert!(live.h.query_all_by_label_contains(&last).next().is_some(), "the newest change's row");
    // The echo line in the command history.
    let echoes = live.echoes();
    assert!(
        echoes.iter().any(|e| e.starts_with(&format!("Agent {AGENT}: WIRE")) && e.contains(&format!("#{last_seq}"))),
        "{:?}",
        &echoes[echoes.len().saturating_sub(8)..]
    );
    // The frame invariant never had to act.
    assert_eq!(author_resets(&live.h), 0);
    assert_eq!(live.author(), (Author::User, None));
    a.close(Some(&mut live));
}

#[test]
fn bridged_replies_and_refusals_match_headless_byte_for_byte() {
    lock();
    // The agent refusals and an engine failure: the same words over the bridge and headless.
    let calls: Vec<(&str, Value)> = vec![
        ("open", json!({"path": "x.ecadproj"})),
        ("saveas", json!({"path": "y.ecadproj"})),
        ("new", json!({})),
        ("close", json!({})),
        ("export", json!({"path": "z.dxf"})),
        ("setvar", json!({"name": "AUDITCTL", "value": 1})),
        ("audit", json!({"fix": true})),
        ("undo", json!({"count": 2})),
        ("redo", json!({"count": 3})),
        ("agentaccess", json!({"mode": "write"})),
        ("wire", json!({"points": [[0, 0]]})),
        ("nosuchcommand", json!({})),
    ];
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    let bridged: Vec<String> = calls.iter().map(|(c, p)| a.exec_refused(&mut live, c, p.clone())).collect();
    a.close(Some(&mut live));
    drop(live);
    // Headless: the same server binary with nothing on its port.
    let mut h = Agent::start_at(free_port(), AGENT, true, None);
    let mut headless = Vec::new();
    for (c, p) in &calls {
        let r = h.request(None, "tools/call", json!({"name": "execute", "arguments": {"command": c, "params": p}}));
        assert_eq!(r["result"]["isError"], json!(true), "{c}: {r}");
        headless.push(r["result"]["content"][0]["text"].as_str().unwrap().to_string());
    }
    assert_eq!(h.connection(None)["mode"], json!("headless"));
    h.close(None);
    for ((c, _), (b, hl)) in calls.iter().zip(bridged.iter().zip(&headless)) {
        assert_eq!(b, hl, "{c}: bridged and headless differ");
    }
}

// ============================================================================================
// A person's edit is the person's, also after failed, refused and panicking agent calls
// ============================================================================================

#[test]
fn a_person_between_two_agent_calls_is_the_user() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    let p = live.person_wire(5.0);
    assert_eq!(p.author, Author::User);
    a.wire(&mut live, 10.0);
    let log = live.log();
    let tail = logged_authors(&log[log.len() - 3..]);
    assert_eq!(tail, vec![format!("agent {AGENT}"), "user".into(), format!("agent {AGENT}")]);
    // A person's mouse-driven wire (interactive, typed points) is the person's too.
    live.h.state_mut().agent_control_toggle();
    for l in ["wire", "0,20", "60,20", ""] {
        let _ = live.h.state_mut().submit_command(l);
        live.h.run_steps(2);
    }
    assert_eq!(live.log().last().unwrap().author, Author::User);
    assert_eq!(author_resets(&live.h), 0);
    a.close(Some(&mut live));
}

#[test]
fn refused_failed_and_panicking_agent_calls_leave_the_person_as_author() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    // Refused by policy.
    a.exec_refused(&mut live, "open", json!({"path": "x.ecadproj"}));
    assert_eq!(live.author(), (Author::User, None));
    assert_eq!(live.person_wire(0.0).author, Author::User, "after a refusal");
    // Failing in the engine.
    a.exec_refused(&mut live, "wire", json!({"points": [[0, 0]]}));
    assert_eq!(live.author(), (Author::User, None));
    assert_eq!(live.person_wire(5.0).author, Author::User, "after an engine failure");
    // Over the cap (rolled back): the roll-back's own steps are the agent's, the next is the user's.
    // (A batch of two wires on one line: the second is refused and taken back.)
    let batch = json!([
        {"jsonrpc": "2.0", "id": 900, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 30], [60, 30]]}}}},
        {"jsonrpc": "2.0", "id": 901, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 35], [60, 35]]}}}}
    ]);
    a.send_line(&batch.to_string());
    let _ = a.wait(Some(&mut live));
    assert_eq!(live.author(), (Author::User, None));
    assert_eq!(live.person_wire(40.0).author, Author::User, "after a rolled-back call");
    // Panicking inside the command.
    {
        let t = live.h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.faults.panic_in_command = true).unwrap();
    }
    let n = live.log().len();
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 45], [60, 45]]}));
    assert!(!m.is_empty());
    assert_eq!(live.log().len(), n, "the panicking call recorded nothing");
    assert_eq!(live.author(), (Author::User, None), "restored after the panic");
    assert_eq!(live.person_wire(50.0).author, Author::User, "after a panic");
    // The panic left the bridge usable.
    a.wire(&mut live, 55.0);
    assert_eq!(live.log().last().unwrap().author, agent_author());
    assert_eq!(author_resets(&live.h), 0, "the per-call scope restored it; the frame check never had to");
    a.close(Some(&mut live));
}

// ============================================================================================
// Caps over the bridge
// ============================================================================================

#[test]
fn a_batch_is_one_call_and_records_at_most_one() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    let wires = live.wires();
    let batch = json!([
        {"jsonrpc": "2.0", "id": 900, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 0], [60, 0]]}}}},
        {"jsonrpc": "2.0", "id": 901, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 5], [60, 5]]}}}}
    ]);
    a.send_line(&batch.to_string());
    let replies = a.wait(Some(&mut live));
    let replies = replies.as_array().unwrap();
    assert_ne!(replies[0]["result"]["isError"], json!(true), "{}", replies[0]);
    assert_eq!(replies[1]["result"]["isError"], json!(true), "{}", replies[1]);
    let m = replies[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(m.contains("one request line, batches included") && m.contains("taken back"), "011's wording: {m}");
    assert_eq!(live.wires(), wires + 1, "only the first wire stays");
    // The next line is a new call.
    a.wire(&mut live, 10.0);
    assert_eq!(live.wires(), wires + 2);
    // Several steps in one call are refused before anything runs.
    let before = live.log();
    for (cmd, params) in [("undo", json!({"count": 2})), ("redo", json!({"count": 3}))] {
        let m = a.exec_refused(&mut live, cmd, params);
        assert_eq!(m, ecad_engine::agent::policy::one_step(cmd), "{cmd}");
    }
    assert_eq!(live.log(), before);
    // The Agent panel shows the refusal of the call, cleared by the next accepted one.
    let b = record(&live.h).unwrap();
    assert!(b.refusal.as_ref().is_some_and(|r| !r.text.is_empty()), "{:?}", b.refusal);
    a.wire(&mut live, 15.0);
    assert!(record(&live.h).unwrap().refusal.is_none());
    a.close(Some(&mut live));
}

#[test]
fn a_burst_is_answered_at_most_eight_per_frame() {
    lock();
    let mut live = Live::new("write");
    let p = live.port;
    // 12 connections, one ping each, all queued before the next frame.
    let (tx, rx) = channel::<Value>();
    for i in 0..12u64 {
        let tx = tx.clone();
        let l = line(p, i, "ping", json!({}));
        std::thread::spawn(move || {
            let mut s = TcpStream::connect(("127.0.0.1", p)).unwrap();
            writeln!(s, "{l}").unwrap();
            let mut r = BufReader::new(s);
            let mut out = String::new();
            let _ = r.read_line(&mut out);
            let _ = tx.send(serde_json::from_str(&out).unwrap_or(json!(null)));
        });
    }
    std::thread::sleep(Duration::from_millis(500));
    live.h.run_steps(1);
    std::thread::sleep(Duration::from_millis(200));
    let first: Vec<Value> = rx.try_iter().collect();
    assert!(first.len() <= 8, "one frame answers at most 8 agent requests: {}", first.len());
    let mut all = first.len();
    let t0 = Instant::now();
    while all < 12 {
        assert!(t0.elapsed() < GUARD, "the rest are answered in the next frames ({all}/12)");
        live.pump();
        all += rx.try_iter().count();
    }
}

// ============================================================================================
// Busy rule
// ============================================================================================

#[test]
fn an_agent_write_waits_five_seconds_then_is_refused_while_the_person_draws_a_wire() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    let mut reader = Agent::start(&mut live, "reader", false);
    // The person starts WIRE and leaves it half done.
    let _ = live.h.state_mut().submit_command("wire");
    live.h.run_steps(2);
    let _ = live.h.state_mut().submit_command("0,0");
    live.h.run_steps(2);
    assert!(live.h.state().cad.session.running.is_some(), "WIRE is running");
    let before = live.log();
    // The hold runs on a simulated clock that moves only when the test says (the machine's load
    // decides nothing): it stands still until the write is in.
    let clock = ecad_app::agent::Clock::simulated();
    live.h.state_mut().agent.use_clock(clock.clone());
    // The write is held, the icon says so, reads from another session are answered at once.
    a.send_line(&json!({"jsonrpc": "2.0", "id": 777, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 5], [60, 5]]}}}}).to_string());
    let t0 = Instant::now();
    while !live.state_text().contains("waiting for you to finish WIRE") {
        assert!(t0.elapsed() < GUARD, "the icon says the write waits: {}", live.state_text());
        live.pump();
    }
    let project = reader.ok(&mut live, "ecad_project", json!({}));
    assert!(project.is_object(), "a read is answered while the write is still held");
    let port = live.port;
    let raw_ping = raw_live(&mut live, vec![line(port, 1, "ping", json!({}))]);
    assert_ne!(raw_ping[0]["ok"], json!(false), "{raw_ping:?}");
    // Just short of 5 s the write is still held, however many frames pass.
    clock.advance(Duration::from_millis(4_999));
    for _ in 0..20 {
        live.pump();
    }
    assert!(a.from.try_recv().is_err(), "held until the full 5 s");
    assert!(live.state_text().contains("waiting for you to finish WIRE"), "{}", live.state_text());
    // The held write: refused at 5 s, not-run, nothing changed, the person's WIRE intact.
    clock.advance(Duration::from_millis(1));
    let r = a.wait(Some(&mut live));
    assert_eq!(r["id"], json!(777));
    let m = r["result"]["content"][0]["text"].as_str().or(r["error"]["message"].as_str()).unwrap().to_string();
    assert!(m.contains("Refused: the designer is in the middle of WIRE; nothing was changed. Try again when they finish."), "{m}");
    assert_eq!(live.log(), before, "history unchanged");
    assert!(live.h.state().cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case("wire")), "the person's WIRE was not interrupted");
    // The person takes back the point given and leaves the tool; the agent's next write runs.
    for _ in 0..2 {
        live.h.key_press(eframe::egui::Key::Escape);
        live.h.run_steps(3);
    }
    assert!(live.h.state().cad.session.running.is_none());
    a.wire(&mut live, 5.0);
    assert_eq!(live.log().last().unwrap().author, agent_author());
    reader.close(Some(&mut live));
    a.close(Some(&mut live));
}

#[test]
fn held_over_the_wire_carries_not_run() {
    lock();
    let mut live = Live::new("write");
    let p = live.port;
    let s = session_id(0x35);
    let _ = live.h.state_mut().submit_command("wire");
    live.h.run_steps(2);
    let r = raw_live(
        &mut live,
        vec![
            hello(p, 1, &s, AGENT, true),
            line(p, 2, "ecad.execute", json!({"session": s, "name": AGENT, "line": 1, "command": "wire", "params": {"points": [[0, 0], [9, 0]]}})),
        ],
    );
    // raw_live() uses the 10 s guard: the hold is 5 s.
    assert_not_run(&r[1], "the designer is in the middle of WIRE");
}

// ============================================================================================
// Raw methods refused over the port
// ============================================================================================

#[test]
fn raw_methods_are_refused_and_change_nothing() {
    let tmp = tempfile::Builder::new().prefix("t035-raw-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    lock();
    let mut live = Live::new("write");
    let p = live.port;
    let before = live.log();
    let target = dir.join("evil.ecadproj").to_string_lossy().into_owned();
    let cases: Vec<(&str, Value, &str)> = vec![
        ("cmdline.input", json!({"text": "line 0,0 10,0 "}), "ECAD changes go through"),
        ("cmdline.script", json!({"script": "LINE 0,0 10,0\n"}), "ECAD changes go through"),
        ("cmdline.key", json!({"key": "Escape"}), "not offered over ECAD's port"),
        ("app.open", json!({"path": target}), "files stay with the person"),
        ("app.save", json!({}), "files stay with the person"),
        ("ui.click", json!({"label": "agent.access.mode"}), "the agent does not use the person's mouse and keyboard"),
        ("ui.key", json!({"key": "Escape"}), "the agent does not use the person's mouse and keyboard"),
        ("engine.execute", json!({"command": "agentaccess", "params": {"mode": "write", "port": 1025}}), "not offered over ECAD's port"),
        ("engine.execute", json!({"command": "wire", "params": {"points": [[0, 0], [9, 0]]}}), "not offered over ECAD's port"),
        ("ui.render", json!({"path": target}), "not offered over ECAD's port"),
        ("ui.screenshot", json!({"path": target}), "not offered over ECAD's port"),
        ("app.quit", json!({}), "not offered over ECAD's port"),
        ("ecad.nosuch", json!({}), "not offered over ECAD's port"),
    ];
    let lines: Vec<Value> = cases.iter().enumerate().map(|(i, (m, params, _))| line(p, i as u64, m, params.clone())).collect();
    let replies = raw_live(&mut live, lines);
    for ((m, _, says), r) in cases.iter().zip(&replies) {
        assert_eq!(r["ok"], json!(false), "{m}: {r}");
        assert_eq!(r["state"], json!("not-run"), "{m}: {r}");
        let e = r["error"].as_str().unwrap_or_default();
        assert!(e.starts_with("not offered over ECAD's port") || e.contains("not offered over ECAD's port"), "{m}: {e}");
        assert!(e.contains(says), "{m}: {says:?} not in {e:?}");
    }
    assert_eq!(live.log(), before, "nothing recorded");
    assert!(!std::path::Path::new(&target).exists(), "no file written");
    assert_eq!(agentaccess(&mut live.h, json!({}))["mode"], json!("write"), "the preference is unchanged");
    assert_eq!(agentaccess(&mut live.h, json!({}))["port"], json!(p));
    assert!(live.h.state().cad.session.running.is_none(), "no command was started");
    // The allowlist answers.
    let ok = raw_live(
        &mut live,
        vec![
            line(p, 50, "ping", json!({})),
            line(p, 51, "engine.commands", json!({})),
            line(p, 52, "drawing.inspect", json!({})),
            line(p, 53, "control.methods", json!({})),
        ],
    );
    for r in &ok {
        assert_ne!(r["ok"], json!(false), "{r}");
    }
    let methods = ok[3].to_string();
    for m in ["ecad.hello", "ecad.execute", "ecad.tool", "ecad.bye", "drawing.inspect", "engine.commands", "ui.render", "ui.screenshot", "ping"] {
        assert!(methods.contains(m), "control.methods lists {m}: {methods}");
    }
    for m in ["cmdline.input", "app.open", "ui.click"] {
        assert!(!methods.contains(m), "control.methods must not list {m}: {methods}");
    }
}

// ============================================================================================
// Read only preference, or a server without --write
// ============================================================================================

#[test]
fn read_only_preference_refuses_every_change_and_save() {
    lock();
    let mut live = Live::new("read");
    let mut a = Agent::start(&mut live, AGENT, true);
    let before = live.log();
    let history = a.ok(&mut live, "ecad_history", json!({}));
    for (cmd, params) in
        [("wire", json!({"points": [[0, 0], [60, 0]]})), ("newpage", json!({})), ("u", json!({})), ("setprop", json!({"key": "x", "value": "y"}))]
    {
        let m = a.exec_refused(&mut live, cmd, params);
        assert!(m.contains("Agent access in the ECAD window is Read only."), "{cmd}: {m}");
    }
    let m = a.refused(&mut live, "save", json!({}));
    assert!(m.contains("Read only"), "{m}");
    assert_eq!(live.log(), before);
    assert_eq!(a.ok(&mut live, "ecad_history", json!({})), history, "history unchanged");
    // Reads work.
    assert!(a.ok(&mut live, "ecad_project", json!({})).is_object());
    assert!(a.ok(&mut live, "ecad_inspect", json!({})).is_object());
    a.exec(&mut live, "ecadinspect", json!({}));
    let conn = a.connection(Some(&mut live));
    assert_eq!(conn["mode"], json!("bridged"));
    assert_eq!(conn["app"]["writes"], json!(false), "{conn}");
    assert!(conn["app"]["why"].as_str().is_some_and(|w| w.contains("Read only")), "{conn}");
    let state = live.state_text();
    assert!(state.contains("reading"), "{state}");
    a.close(Some(&mut live));
}

#[test]
fn a_server_without_write_is_refused_in_the_gates_words() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, false);
    let before = live.log();
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 0], [60, 0]]}));
    assert_eq!(m, ecad_engine::agent::policy::WRITES_OFF);
    let m = a.refused(&mut live, "save", json!({}));
    assert!(m.contains("--write"), "{m}");
    assert_eq!(live.log(), before);
    assert!(a.ok(&mut live, "ecad_project", json!({})).is_object());
    a.close(Some(&mut live));
}

#[test]
fn turning_access_off_refuses_and_ends_the_session() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    agentaccess(&mut live.h, json!({"mode": "off"}));
    let before = live.log();
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 5], [60, 5]]}));
    assert!(m.contains("agent access is off in the ECAD window") || m.contains("agent access was turned off in the ECAD window"), "{m}");
    assert_eq!(live.log(), before);
    assert!(!live.h.state().agent.state().connected(), "the session ended");
    // Change the drawing → Read only takes effect at the next call.
    agentaccess(&mut live.h, json!({"mode": "write"}));
    agentaccess(&mut live.h, json!({"mode": "read"}));
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 5], [60, 5]]}));
    assert!(!m.is_empty());
    assert_eq!(live.log(), before);
    a.close(Some(&mut live));
}

// ============================================================================================
// An agent's u/redo act only on its own steps
// ============================================================================================

#[test]
fn an_agent_undoes_only_its_own_steps() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    let person = live.person_wire(5.0);
    let before = live.log();
    let m = a.exec_refused(&mut live, "u", json!({}));
    assert!(m.starts_with(&format!("Refused: the last step (#{} \"", person.seq)), "{m}");
    assert!(m.ends_with("is the designer's; an agent undoes only its own steps."), "{m}");
    assert_eq!(live.log(), before, "nothing undone");
    // Its own step on top: undone, one Undo transaction by the agent.
    a.wire(&mut live, 10.0);
    let wires = live.wires();
    a.exec(&mut live, "u", json!({}));
    let last = live.log().last().cloned().unwrap();
    assert!(matches!(last.kind, TxKind::Undo { .. }), "{:?}", last.kind);
    assert_eq!(last.author, agent_author());
    assert_eq!(live.wires(), wires - 1);
    // Its own redo.
    a.exec(&mut live, "redo", json!({}));
    assert_eq!(live.wires(), wires);
    // A redo of the person's undo is refused. The person is asked before an agent's step is undone; the agent was not.
    let wired = live.log();
    let asked = with_control(&mut live.h, |h| h.state_mut().submit_command("u")).unwrap_or_default();
    assert!(asked.contains(AGENT) && asked.contains("Press again"), "{asked}");
    assert_eq!(live.log(), wired, "nothing undone yet");
    with_control(&mut live.h, |h| h.state_mut().submit_command("u"));
    assert_eq!(live.wires(), wires - 1);
    live.h.run_steps(2);
    let before = live.log();
    let m = a.exec_refused(&mut live, "redo", json!({}));
    assert!(m.contains("an agent undoes only its own steps") || m.contains("designer"), "{m}");
    assert_eq!(live.log(), before);
    a.close(Some(&mut live));
}

// ============================================================================================
// Undo session
// ============================================================================================

#[test]
fn undo_session_takes_back_the_agents_steps_as_the_person() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    let wires = live.wires();
    let first = live.log().len();
    for y in [0.0, 5.0, 10.0] {
        a.wire(&mut live, y);
    }
    let seqs: Vec<u64> = live.log()[first..].iter().map(|t| t.seq).collect();
    live.undo_session();
    assert!(live.h.query_by_label("agent.undo.confirm").is_none(), "nothing of the person on top: no question");
    let log = live.log();
    let undos = &log[log.len() - 3..];
    assert!(undos.iter().all(|t| matches!(t.kind, TxKind::Undo { .. }) && t.author == Author::User), "{:?}", logged_authors(undos));
    assert_eq!(live.wires(), wires);
    let said = format!("Undid 3 agent steps (#{}–#{}).", seqs[0], seqs[2]);
    assert!(live.echoes().iter().any(|e| e == &said), "{said}");
    assert_eq!(record(&live.h).unwrap().steps, 0);
    {
        use egui_kittest::kittest::NodeT;
        assert!(live.h.get_by_label("Undo session (0)").accesskit_node().is_disabled(), "disabled at 0 steps");
    }
    a.close(Some(&mut live));
}

#[test]
fn undo_session_asks_first_when_the_persons_steps_are_on_top() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    a.wire(&mut live, 5.0);
    let mine = live.person_wire(10.0);
    a.wire(&mut live, 15.0);
    let before = live.log();
    // Cancel: nothing happens.
    live.undo_session();
    assert!(live.h.query(crate::common::by_id(ecad_app::agent::undo_session::CONFIRM)).is_some(), "the confirmation is shown");
    let all_text = live.h.state().agent.undo_confirm.as_ref().map(|c| c.text()).unwrap_or_default();
    assert!(all_text.contains(&format!("#{}", mine.seq)), "the person's step is named: {all_text}");
    live.click("agent.undo.cancel");
    assert!(live.h.query_by_label("agent.undo.confirm").is_none());
    assert_eq!(live.log(), before, "Cancel undoes nothing");
    // Esc cancels too.
    live.undo_session();
    live.h.key_press(eframe::egui::Key::Escape);
    live.h.run_steps(3);
    assert!(live.h.query_by_label("agent.undo.confirm").is_none());
    assert_eq!(live.log(), before);
    // "after my last one": only the agent's step after the person's (1).
    live.undo_session();
    live.click("agent.undo.after");
    let log = live.log();
    assert_eq!(log.len(), before.len() + 1);
    assert_eq!(log.last().unwrap().author, Author::User);
    assert!(log.iter().rev().nth(1).is_some_and(|t| t.seq == before.last().unwrap().seq));
    // "Undo all": the person's own step goes too, then the agent's two.
    live.undo_session();
    let n = live.log().len();
    live.click("agent.undo.all");
    let log = live.log();
    assert_eq!(log.len(), n + 3, "the person's step and the agent's two");
    assert!(log[n..].iter().all(|t| matches!(t.kind, TxKind::Undo { .. }) && t.author == Author::User));
    a.close(Some(&mut live));
}

// ============================================================================================
// Disconnect, one writer
// ============================================================================================

#[test]
fn control_taken_back_refuses_writes_until_the_agent_may_go_on() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    live.h.key_press(eframe::egui::Key::F6);
    live.h.run_steps(2);
    let before = live.log();
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 5], [60, 5]]}));
    assert_eq!(m, TAKEN_BACK);
    assert_eq!(live.log(), before);
    assert!(a.ok(&mut live, "ecad_history", json!({})).is_object(), "reads continue");
    let state = live.state_text();
    assert!(state.contains("you have control"), "{state}");
    live.h.key_press(eframe::egui::Key::F6);
    live.h.run_steps(2);
    a.wire(&mut live, 5.0);
    assert_eq!(live.log().last().unwrap().author, agent_author());
    a.close(Some(&mut live));
}

#[test]
fn disconnect_ends_the_session_and_releases_the_writer() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    // The panel's Stop disconnects the agent.
    live.panel_click(ac::STOP);
    let before = live.log();
    let m = a.exec_refused(&mut live, "wire", json!({"points": [[0, 5], [60, 5]]}));
    assert!(m.contains("the designer disconnected this agent; restart the MCP server to connect again"), "{m}");
    assert_eq!(live.log(), before);
    let mut b = Agent::start(&mut live, "second", true);
    b.wire(&mut live, 10.0);
    assert_eq!(live.log().last().unwrap().author, Author::Agent("second".into()), "control was released");
    b.close(Some(&mut live));
    a.close(Some(&mut live));
}

#[test]
fn one_writer_at_a_time_the_second_reads_until_the_first_says_bye() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    let mut b = Agent::start(&mut live, "second", true);
    let before = live.log();
    let m = b.exec_refused(&mut live, "wire", json!({"points": [[0, 5], [60, 5]]}));
    assert!(m.contains(&format!("another agent ({AGENT}) is changing this project; this session can read")), "{m}");
    assert_eq!(live.log(), before);
    assert!(b.ok(&mut live, "ecad_project", json!({})).is_object());
    assert_eq!(b.connection(Some(&mut live))["control"], json!("another_agent"));
    assert_eq!(record(&live.h).unwrap().others, 1);
    a.close(Some(&mut live));
    b.wire(&mut live, 5.0);
    assert_eq!(live.log().last().unwrap().author, Author::Agent("second".into()));
    b.close(Some(&mut live));
    assert!(record(&live.h).is_some_and(|b| b.finished_ms.is_some()), "finished, kept");
    live.panel_click(ap::DISMISS);
    assert!(record(&live.h).is_none());
}

// ============================================================================================
// Mode
// ============================================================================================

#[test]
fn headless_until_the_window_answers_then_bridged() {
    lock();
    let port = free_port();
    let mut a = Agent::start_at(port, AGENT, true, None);
    assert_eq!(a.connection(None)["mode"], json!("headless"));
    // A read headless does not stick.
    let _ = a.request(None, "tools/call", json!({"name": "ecad_project", "arguments": {}}));
    // The window opens on that port before anything was recorded.
    let mut live = Live::at(port);
    let conn = a.connection(Some(&mut live));
    assert_eq!(conn["mode"], json!("bridged"), "{conn}");
    a.wire(&mut live, 0.0);
    assert_eq!(live.log().last().unwrap().author, agent_author(), "the write reached the window");
    a.close(Some(&mut live));
}

#[test]
fn after_a_headless_change_the_server_stays_headless() {
    lock();
    let port = free_port();
    let mut a = Agent::start_at(port, AGENT, true, None);
    let r = a.request(None, "tools/call", json!({"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 0], [60, 0]]}}}));
    assert_ne!(r["result"]["isError"], json!(true), "{r}");
    let mut live = Live::at(port);
    let before = live.log();
    let conn = a.connection(Some(&mut live));
    assert_eq!(conn["mode"], json!("headless"), "work is never split: {conn}");
    a.wire(&mut live, 5.0);
    assert_eq!(live.log(), before, "the window got nothing");
    assert!(record(&live.h).is_none(), "no session said hello");
    a.close(Some(&mut live));
}

#[test]
fn bridged_sticks_and_a_closed_window_is_said_in_words() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    // The app closes with a call in flight (never pumped again).
    a.send_line(&json!({"jsonrpc": "2.0", "id": 4242, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": [[0, 5], [60, 5]]}}}}).to_string());
    std::thread::sleep(Duration::from_millis(300));
    live.hard_close = true;
    drop(live);
    let r = a.wait(None);
    assert_eq!(r["id"], json!(4242));
    let m = r["result"]["content"][0]["text"].as_str().or(r["error"]["message"].as_str()).unwrap_or_default().to_string();
    assert!(r["result"]["isError"] == json!(true) || r.get("error").is_some(), "{r}");
    assert!(m.contains("The ECAD window at") && m.contains("nothing was changed"), "{m} | full reply: {r}");
    // The next call after a real close (the process gone, the socket closed) cannot be made
    // in-process: the listener thread outlives the dropped window. By hand.
    assert_eq!(a.connection(None)["mode"], json!("bridged"));
    a.close(None);
}

// ============================================================================================
// Disconnect mid-call, hostile and oversized input on the port
// ============================================================================================

#[test]
fn a_client_that_vanishes_mid_call_leaves_the_person_as_author() {
    lock();
    let mut live = Live::new("write");
    let p = live.port;
    let s = session_id(0xD15C);
    let lines = [
        hello(p, 1, &s, AGENT, true).to_string(),
        line(p, 2, "ecad.execute", json!({"session": s, "name": AGENT, "line": 1, "command": "wire", "params": {"points": [[0, 0], [9, 0]]}}))
            .to_string(),
    ];
    {
        // Send hello and execute, then close the socket before any frame runs.
        let mut sock = TcpStream::connect(("127.0.0.1", p)).unwrap();
        for l in &lines {
            writeln!(sock, "{l}").unwrap();
        }
    }
    for _ in 0..30 {
        live.pump();
    }
    assert_eq!(live.author(), (Author::User, None));
    assert_eq!(live.person_wire(20.0).author, Author::User);
    assert_eq!(author_resets(&live.h), 0);
}

#[test]
fn hostile_ecad_requests_are_refused_without_running() {
    lock();
    let mut live = Live::new("write");
    let p = live.port;
    let s = session_id(0xBAD);
    let before = live.log();
    let deep = (0..1000).fold(json!(0), |v, _| json!([v]));
    let exec = |id: u64, extra: Value| {
        let mut params = json!({"session": s, "name": AGENT, "line": 1, "command": "wire", "params": {"points": [[0, 0], [9, 0]]}});
        for (k, v) in extra.as_object().unwrap() {
            params[k] = v.clone();
        }
        line(p, id, "ecad.execute", params)
    };
    // Before hello: refused.
    let r = raw_live(&mut live, vec![exec(1, json!({}))]);
    assert_not_run(&r[0], "say ecad.hello first");
    // Malformed hellos: refused or answered, never a session that writes as someone else.
    let bad_hellos = vec![
        line(p, 2, "ecad.hello", json!({})),
        line(p, 3, "ecad.hello", json!({"session": "xyz", "name": AGENT, "write": true})),
        line(p, 4, "ecad.hello", json!({"session": "0123456789abcdef0", "name": AGENT, "write": true})),
        line(p, 5, "ecad.hello", json!({"session": 12, "name": AGENT, "write": true})),
        line(p, 6, "ecad.hello", json!({"session": session_id(7), "name": [1], "write": "yes"})),
        line(p, 7, "ecad.hello", json!({"session": session_id(8), "name": "x".repeat(1 << 20), "write": true})),
    ];
    let r = raw_live(&mut live, bad_hellos);
    assert_eq!(r.len(), 6);
    // Nesting past the JSON parser's limit: refused on its own connection, nothing runs.
    let r = raw_live(&mut live, vec![exec(9, json!({"params": deep}))]);
    assert_eq!(r[0]["ok"], json!(false), "{r:?}");
    // A good hello, then hostile executes.
    let r = raw_live(&mut live, vec![hello(p, 10, &s, AGENT, true)]);
    assert_ne!(r[0]["ok"], json!(false), "{r:?}");
    let hostile = vec![
        exec(11, json!({"name": "someone else"})),
        exec(12, json!({"command": 5})),
        exec(13, json!({"command": "open", "params": {"path": "x.ecadproj"}})),
        exec(14, json!({"params": {"points": [[[[[[0]]]]]]}})),
        exec(15, json!({"line": -1})),
        exec(16, json!({"line": "x"})),
        exec(17, json!({"params": {"points": [[0, 0], [1e308, 1e308]]}})),
        exec(18, json!({"command": "agentaccess", "params": {"mode": "write"}})),
        line(p, 19, "ecad.tool", json!({"session": s, "name": AGENT, "line": 2, "tool": "save", "arguments": {"path": "elsewhere.ecadproj"}})),
        line(p, 20, "ecad.tool", json!({"session": s, "name": AGENT, "line": 3, "tool": "nosuchtool", "arguments": {}})),
        line(p, 21, "ecad.tool", json!({"session": s, "name": AGENT, "line": 4, "tool": "ecad_history", "arguments": {"limit": u64::MAX}})),
        line(p, 22, "ecad.bye", json!({"session": session_id(0xFFFF)})),
    ];
    let r = raw_live(&mut live, hostile);
    assert_eq!(r.len(), 12, "every line answered: {r:?}");
    assert_not_run(&r[0], "");
    // Refused: non-string command, a never command, odd points, agentaccess, save with a path, an
    // unknown tool. A `line` that is not a number counts as line 0 (the cap still applies), so
    // those wires (and the 1e308 one) may run, as the hello's agent.
    for i in [1, 2, 3, 7, 8, 9] {
        // `ecad.tool` answers with the tool's own MCP result: `isError` there.
        assert!(
            r[i]["ok"] == json!(false) || r[i]["result"]["isError"] == json!(true) || r[i]["result"]["protocolError"]["kind"].is_string(),
            "line {i}: {}",
            r[i]
        );
    }
    let log = live.log();
    assert!(
        log.len() <= before.len() + 3 && log[before.len()..].iter().all(|t| t.author == agent_author()),
        "only the hello's name records: {:?}",
        logged_authors(&log[before.len()..])
    );
    // A name with invisible characters is recorded cleaned.
    let s2 = session_id(0x5EC0);
    let r = raw_live(
        &mut live,
        vec![
            hello(p, 30, &s2, "ad\u{202E}min\u{200B}\u{7}", true),
            line(
                p,
                31,
                "ecad.execute",
                json!({"session": s2, "name": "ad\u{202E}min\u{200B}\u{7}", "line": 1, "command": "wire", "params": {"points": [[0, 40], [9, 40]]}}),
            ),
        ],
    );
    let _ = r;
    let last = live.log().last().cloned().unwrap();
    if last.seq > log.last().unwrap().seq {
        assert_eq!(last.author, Author::Agent("admin".into()));
    }
    assert_eq!(live.author(), (Author::User, None));
    assert_eq!(author_resets(&live.h), 0);
    assert_eq!(live.person_wire(50.0).author, Author::User);
}

// ============================================================================================
// Update maps: no rebuild per agent write beyond what a person's write costs
// ============================================================================================

#[test]
fn an_agent_write_costs_the_panels_no_more_than_a_persons_and_a_person_edit_leaves_the_record() {
    lock();
    let mut live = Live::new("write");
    let mut a = Agent::start(&mut live, AGENT, true);
    a.wire(&mut live, 0.0);
    for _ in 0..5 {
        live.pump();
    }
    let counts = |live: &Live| {
        let t = live.h.state();
        (t.panel.rebuilds, t.panel.history.builds, t.seen.props_rebuilds)
    };
    let c0 = counts(&live);
    for y in [5.0, 10.0, 15.0] {
        a.wire(&mut live, y);
        for _ in 0..3 {
            live.pump();
        }
    }
    let c1 = counts(&live);
    for y in [20.0, 25.0, 30.0] {
        live.person_wire(y);
        for _ in 0..3 {
            live.pump();
        }
    }
    let c2 = counts(&live);
    let agent = (c1.0 - c0.0, c1.1 - c0.1, c1.2 - c0.2);
    let person = (c2.0 - c1.0, c2.1 - c1.1, c2.2 - c1.2);
    assert!(agent.0 <= person.0 && agent.1 <= person.1 && agent.2 <= person.2, "agent {agent:?} vs person {person:?}");
    assert!(agent.0 <= 3 && agent.1 <= 3, "at most one rebuild per write: {agent:?}");
    // The person's edits changed nothing in the session's record.
    let b_before = record(&live.h).unwrap();
    live.person_wire(35.0);
    live.pump();
    let b_after = record(&live.h).unwrap();
    assert_eq!(b_before.steps, b_after.steps);
    assert_eq!(b_before.newest().map(|c| c.seq), b_after.newest().map(|c| c.seq));
    // Idle frames do not rebuild.
    let c3 = counts(&live);
    for _ in 0..20 {
        live.pump();
    }
    assert_eq!(counts(&live), c3, "idle frames rebuild nothing");
    a.close(Some(&mut live));
}

// ============================================================================================
// The preference and the ECAD Dev row
// ============================================================================================

#[test]
fn the_preference_is_written_once_and_read_back() {
    let mut live = Live::new("read");
    let port = live.port;
    // Remember this choice is off at first (Off is written); turned on, the mode is written.
    let off: Value = serde_json::from_str(&std::fs::read_to_string(access_file(&live.dir)).unwrap()).unwrap();
    assert_eq!(off["mode"], json!("off"), "not remembered until asked");
    live.h.state_mut().agent_set_remember(true);
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(access_file(&live.dir)).unwrap()).unwrap();
    assert_eq!(saved, json!({"format": "ecad-agent-access/1", "mode": "read", "port": port}));
    // A second window reads it (its listener finds the port taken: the first window has it).
    let mut h2 = app_in(&live.dir);
    let r = agentaccess(&mut h2, json!({}));
    assert_eq!(r["mode"], json!("read"), "{r}");
    assert_eq!(r["port"], json!(port), "{r}");
    assert!(r["status"].as_str().unwrap().contains(&format!("Port {port} is in use")), "{r}");
    h2.state_mut().on_exit();
}

#[test]
fn an_unreadable_preference_reads_as_off_with_one_line() {
    let port = free_port();
    let bad: Vec<Vec<u8>> = vec![
        b"not json".to_vec(),
        vec![0xff, 0xfe, 0x00],
        format!(r#"{{"format":"ecad-agent-access/2","mode":"write","port":{port}}}"#).into_bytes(),
        format!(r#"{{"format":"ecad-agent-access/1","mode":"admin","port":{port}}}"#).into_bytes(),
        br#"{"format":"ecad-agent-access/1","mode":"write","port":80}"#.to_vec(),
        br#"{"format":"ecad-agent-access/1","mode":"write","port":70000}"#.to_vec(),
        br#"{"format":"ecad-agent-access/1","mode":"write","port":"47823"}"#.to_vec(),
        format!(
            r#"{{"format":"ecad-agent-access/1","mode":"write","port":{port},"pad":"{}"}}"#,
            "x".repeat(ecad_engine::agent::access::MAX_FILE_BYTES as usize)
        )
        .into_bytes(),
    ];
    for (i, bytes) in bad.iter().enumerate() {
        let dir = settings_dir(&format!("bad{i}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(access_file(&dir), bytes).unwrap();
        let mut h = app_in(&dir);
        h.run_steps(5);
        let r = agentaccess(&mut h, json!({}));
        assert_eq!(r["mode"], json!("off"), "case {i}: {r}");
        assert_eq!(r["listening"], json!(false), "case {i}: {r}");
        assert!(!listening(port), "case {i}: nothing listens");
        let log = &h.state().cad.session.log;
        assert_eq!(log.iter().filter(|l| l.as_str() == ecad_engine::agent::access::UNREADABLE).count(), 1, "case {i}: one line: {log:?}");
        h.state_mut().on_exit();
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn the_settings_page_shows_mode_port_and_status() {
    let dir = settings_dir("row");
    let mut h = app_in(&dir);
    // Settings ▸ Agent.
    h.state_mut().open_settings(ecad_app::settings::Section::Agent);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(eframe::egui::accesskit::Role::RadioGroup, ac::AGENT_MODE).is_some());
    assert!(h.query_by_label(&h.state().agent.status_text()).is_some(), "the status, named by its words");
    assert_eq!(h.state().agent.status_text(), "Off: nothing listens");
    let port = free_port();
    agentaccess(&mut h, json!({"mode": "write", "port": port}));
    assert_eq!(h.state().agent.status_text(), format!("Listening on port {port}"));
    // An invalid port in the field (applied as Enter or focus loss applies it): warning under it,
    // old port kept. Typing through kittest did not reach the field in this harness.
    h.get(crate::common::by_id(ecad_app::settings::agent::MORE)).click();
    h.state_mut().agent.port_text = "80".into();
    h.state_mut().agent_run_port();
    h.run_steps(3);
    assert!(h.query_by_label(ac::AGENT_PORT_RANGE).is_some(), "the range is shown");
    assert_eq!(agentaccess(&mut h, json!({}))["port"], json!(port), "the old port is kept");
    agentaccess(&mut h, json!({"mode": "off"}));
    h.state_mut().on_exit();
    // Port in use: a window on a port someone else holds.
    let held = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let busy = held.local_addr().unwrap().port();
    let dir2 = settings_dir("row2");
    let mut h2 = app_in(&dir2);
    agentaccess(&mut h2, json!({"mode": "write", "port": busy}));
    h2.run_steps(5);
    assert_eq!(h2.state().agent.status_text(), format!("Port {busy} is in use"));
    agentaccess(&mut h2, json!({"mode": "off"}));
    h2.state_mut().on_exit();
    drop(held);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
}

// Control: it passes with the first write, and goes back after a quiet minute
// ============================================================================================

/// A live app on a simulated clock: the quiet minute passes when the test says.
fn timed_app() -> (H, u16, ecad_app::agent::Clock) {
    let (mut h, port) = live_app();
    let clock = ecad_app::agent::Clock::simulated();
    h.state_mut().agent.use_clock(clock.clone());
    h.run_steps(1);
    (h, port, clock)
}

/// The name of the agent in control.
fn in_control(h: &H) -> Option<String> {
    h.state().agent.control.holder().map(|a| a.name)
}

/// An agent takes control with its first write, not by connecting or reading. Quiet for a minute it has it no more: the
/// person can draw, and its next write takes control again.
#[test]
fn control_passes_with_the_first_write_and_goes_back_after_a_quiet_minute() {
    let (mut h, port, clock) = timed_app();
    let mut a = server(port, true, "first");
    a.ok(&mut h, "ecad_project", json!({}));
    a.exec(&mut h, "project", json!({}));
    assert_eq!(in_control(&h), None, "reading takes nothing");
    a.exec(&mut h, "wire", wire(0.0));
    assert_eq!(in_control(&h).as_deref(), Some("first"));
    clock.advance(QUIET);
    h.run_steps(2);
    assert_eq!(in_control(&h), None);
    let mine = h.state_mut().submit_command(&format!("wire {}", wire(5.0)));
    assert!(mine.is_none(), "the person draws: {mine:?}");
    a.exec(&mut h, "wire", wire(10.0));
    assert_eq!(in_control(&h).as_deref(), Some("first"));
}

/// Another agent's write is refused while the first has control, not a moment less than the quiet minute; then it takes
/// control, the panel shows it and says so, and the first is told once to read the project again.
#[test]
fn a_waiting_agent_takes_control_once_the_first_is_quiet() {
    let (mut h, port, clock) = timed_app();
    let mut a = server(port, true, "first");
    a.exec(&mut h, "wire", wire(0.0));
    let mut b = server(port, true, "second");
    b.ok(&mut h, "ecad_project", json!({}));
    clock.advance(QUIET - Duration::from_secs(1));
    let early = b.exec_refused(&mut h, "wire", wire(5.0));
    assert_eq!(early, another_has_control("first"), "a second before the minute: refused");
    clock.advance(Duration::from_secs(1));
    b.exec(&mut h, "wire", wire(5.0));
    h.run_steps(2);
    assert_eq!(in_control(&h).as_deref(), Some("second"));
    let v = h.state().agent_view().unwrap();
    assert_eq!(v.agent, "second", "the panel shows the agent in control");
    let note = v.role_note.clone().unwrap_or_default();
    assert_eq!(note, "Control passed from first to second.");
    h.state_mut().set_agent_panel(true);
    h.run_steps(2);
    assert!(h.query_by_label(&note).is_some(), "shown in the Now section");
    b.ok(&mut h, "hand_back", json!({}));
    assert_eq!(a.exec_refused(&mut h, "wire", wire(10.0)), READ_AGAIN);
    a.exec(&mut h, "wire", wire(10.0));
    assert_eq!(b.exec_refused(&mut h, "wire", wire(15.0)), another_has_control("first"));
}

/// An agent that keeps writing keeps control, however long another one waits.
#[test]
fn an_agent_that_keeps_writing_keeps_control() {
    let (mut h, port, clock) = timed_app();
    let mut a = server(port, true, "first");
    a.exec(&mut h, "wire", wire(0.0));
    let mut b = server(port, true, "second");
    for i in 1..=5 {
        clock.advance(QUIET * 2 / 3);
        a.exec(&mut h, "wire", wire(f64::from(i) * 5.0));
        assert_eq!(b.exec_refused(&mut h, "wire", wire(50.0)), another_has_control("first"), "round {i}");
    }
    assert_eq!(in_control(&h).as_deref(), Some("first"));
}

/// An agent's change is answered once it is on the disk, and the window goes on meanwhile.
#[test]
fn an_agents_change_is_answered_once_the_journal_has_it_and_no_frame_waits_for_that() {
    use ecad_store::dev::drive::{Drive, Held};
    let mut live = Live::new("write");
    let work = live.dir.join("work");
    std::fs::create_dir_all(&work).unwrap();
    let drive = Drive::at(&work);
    live.h.state_mut().save_as(&work.join("busy.ecadproj").to_string_lossy()).unwrap();
    let mut a = Agent::start(&mut live, "x", true);
    let busy = drive.hold(Held::JournalFlushes);
    let before = live.wires();
    let args = json!({"command": "wire", "params": {"points": [[0, 10], [60, 10]]}});
    a.send_line(&json!({"jsonrpc": "2.0", "id": 77, "method": "tools/call", "params": {"name": "execute", "arguments": args}}).to_string());
    let start = Instant::now();
    while live.wires() == before {
        assert!(start.elapsed() < GUARD, "the call never ran");
        live.pump();
    }
    for _ in 0..50 {
        live.pump();
    }
    assert!(a.from.try_recv().is_err(), "answered before the change is on the disk");
    drop(busy);
    let r = a.wait(Some(&mut live));
    assert_eq!((r["id"].clone(), r["result"]["isError"].clone()), (json!(77), Value::Null), "{r}");
    a.close(Some(&mut live));
}
