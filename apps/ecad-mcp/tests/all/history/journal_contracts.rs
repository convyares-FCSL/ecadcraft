//! An agent's work after its server ended badly: the next server has every change again, however many, with the
//! agent as their author, without a call and without a question. With writes off it is shown, and neither the
//! journal nor the file is changed.

use crate::mcp_contracts::{AGENT, Client, TempDir};
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Author;
use serde_json::json;
use std::io::{BufRead as _, Write as _};

/// A project at `path`, then `n` wires by the agent, and the server is gone before they are in the file (dropped, as
/// a kill leaves it).
fn left_by_a_crash(path: &str, n: u32) {
    let mut c = Client::new(EcadMcp::create(path, Options { write: true, ..Options::default() }).unwrap());
    c.ok("save", json!({}));
    for i in 0..n {
        let y = 10 * i;
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
}

fn journal(path: &str) -> std::path::PathBuf {
    ecad_file::journal::beside(std::path::Path::new(path))
}

#[test]
fn every_change_an_agent_made_is_there_again_with_its_author() {
    let dir = TempDir::new("journal-recover");
    let path = dir.file("j.ecadproj");
    left_by_a_crash(&path, 3);
    let (s, _) = EcadMcp::open(&path, Options { write: true, ..Options::default() }).unwrap();
    let mut c = Client::new(s);
    let log = c.log();
    let last = &log[log.len() - 3..];
    assert!(last.iter().all(|t| t.author == Author::Agent(AGENT.into()) && t.label.as_str() == "Wire on page 1"), "{last:?}");
    // Saved, and nothing is put back twice.
    c.ok("save", json!({}));
    drop(c);
    let (s, summary) = EcadMcp::open(&path, Options { write: true, ..Options::default() }).unwrap();
    assert!(!summary.contains("change"), "{summary}");
    assert_eq!(Client::new(s).log().len(), log.len());
}

#[test]
fn with_writes_off_the_work_is_shown_and_nothing_on_the_disk_changes() {
    let dir = TempDir::new("journal-read");
    let path = dir.file("j.ecadproj");
    left_by_a_crash(&path, 2);
    let disk = || (std::fs::read(&path).unwrap(), std::fs::read(journal(&path)).unwrap());
    let before = disk();
    let (s, summary) = EcadMcp::open(&path, Options::default()).unwrap();
    assert!(summary.contains("2 changes are not in the file yet"), "{summary}");
    let mut c = Client::new(s);
    assert_eq!(c.log().iter().filter(|t| t.label.as_str() == "Wire on page 1").count(), 2);
    drop(c);
    assert!(disk() == before, "the file and the journal are as they were");
}

/// The built server on the project at `path`, initialized; `request` answers one tool call.
struct Process {
    child: std::process::Child,
    out: std::io::BufReader<std::process::ChildStdout>,
}

impl Process {
    fn start(path: &str, settings: &TempDir) -> Self {
        let mut child = crate::mcp_contracts::spawn(&["--write", path], settings);
        let out = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut p = Process { child, out };
        p.request("initialize", json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": AGENT, "version": "1"}}));
        p
    }

    fn request(&mut self, method: &str, params: serde_json::Value) -> serde_json::Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        writeln!(self.child.stdin.as_mut().unwrap(), "{line}").unwrap();
        let mut reply = String::new();
        self.out.read_line(&mut reply).unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    fn wire(&mut self, y: u32) {
        let args = json!({"command": "wire", "params": {"points": [[0, y], [60, y]]}});
        let r = self.request("tools/call", json!({"name": "execute", "arguments": args}));
        assert!(r["result"]["content"].is_array() && r["result"]["isError"].is_null(), "{r}");
    }
}

/// How many wires the project at `path` has, opened for reading by another program.
fn wires(path: &str) -> usize {
    let (s, _) = EcadMcp::open(path, Options::default()).unwrap();
    Client::new(s).log().iter().filter(|t| t.label.as_str() == "Wire on page 1").count()
}

#[test]
fn a_change_that_was_answered_is_there_after_the_server_is_killed_on_the_reply() {
    let dir = TempDir::new("journal-kill");
    let path = dir.file("j.ecadproj");
    left_by_a_crash(&path, 0);
    let mut answered = 0;
    for round in 0..8 {
        let mut p = Process::start(&path, &dir);
        // The first change makes the journal, a later one goes on in it.
        for _ in 0..=round % 3 {
            answered += 1;
            p.wire(10 * answered as u32);
        }
        p.child.kill().unwrap();
        p.child.wait().unwrap();
        assert_eq!(wires(&path), answered, "round {round}");
    }
}

#[test]
fn the_file_gets_the_last_change_though_no_other_call_comes() {
    let dir = TempDir::new("journal-idle");
    let path = dir.file("j.ecadproj");
    left_by_a_crash(&path, 0);
    let mut p = Process::start(&path, &dir);
    p.wire(10);
    let copy = dir.file("copy.ecadproj");
    let start = std::time::Instant::now();
    loop {
        // The file alone, without its journal. On Windows it cannot be copied while it is written: the next round does.
        let copied = std::fs::copy(&path, &copy).is_ok();
        if copied && EcadMcp::open(&copy, Options::default()).is_ok() && wires(&copy) == 1 {
            break;
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "never written");
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    drop(p.child.stdin.take());
    assert!(p.child.wait().unwrap().success());
}
