//! An agent's work after its server ended badly: the next server has every change again, however many, with the
//! agent as their author, without a call and without a question. With writes off it is shown, and neither the
//! journal nor the file is changed.

use crate::mcp_contracts::{AGENT, Client, TempDir};
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Author;
use serde_json::json;

/// A project at `path`, then `n` wires by the agent, and the server is gone before they are in the file (dropped, as
/// a kill leaves it).
fn left_by_a_crash(path: &str, n: u32) {
    let mut c = Client::new(EcadMcp::create(path, Options { write: true, agent: None }).unwrap());
    c.ok("save", json!({}));
    for i in 0..n {
        let y = 10 * i;
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
}

/// `n` more wires in the project at `path`, all in its file.
fn left_after(path: &str, n: u32) {
    let mut c = Client::new(EcadMcp::open(path, Options { write: true, agent: None }).unwrap().0);
    for i in 0..n {
        let y = 100 + 10 * i;
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
    c.ok("save", json!({}));
}

fn journal(path: &str) -> std::path::PathBuf {
    ecad_file::journal::beside(std::path::Path::new(path))
}

#[test]
fn every_change_an_agent_made_is_there_again_with_its_author() {
    let dir = TempDir::new("journal-recover");
    let path = dir.file("j.ecad");
    left_by_a_crash(&path, 3);
    let (s, _) = EcadMcp::open(&path, Options { write: true, agent: None }).unwrap();
    let mut c = Client::new(s);
    let log = c.log();
    let last = &log[log.len() - 3..];
    assert!(last.iter().all(|t| t.author == Author::Agent(AGENT.into()) && t.label.as_str() == "Wire"), "{last:?}");
    // Saved, and nothing is put back twice.
    c.ok("save", json!({}));
    drop(c);
    let (s, summary) = EcadMcp::open(&path, Options { write: true, agent: None }).unwrap();
    assert!(!summary.contains("change"), "{summary}");
    assert_eq!(Client::new(s).log().len(), log.len());
}

#[test]
fn with_writes_off_the_work_is_shown_and_nothing_on_the_disk_changes() {
    let dir = TempDir::new("journal-read");
    let path = dir.file("j.ecad");
    left_by_a_crash(&path, 2);
    // Two more that only the journal has, as a kill before they are in the file leaves them.
    let read = |path: &str| ecad_file::disk::DiskProject::open_read_only(path.as_ref(), 1, "test").unwrap();
    let head = |path: &str| read(path).project.project().head();
    let (project, branch) = {
        let o = read(&path);
        (o.project.project().project_id(), o.project.project().branch().0)
    };
    let (base_seq, base_chain) = head(&path);
    let copy = dir.file("copy.ecad");
    std::fs::copy(&path, &copy).unwrap();
    left_after(&copy, 2);
    let txs: Vec<_> = read(&copy).ledger.log().iter().filter(|t| t.seq > base_seq).cloned().collect();
    let header = ecad_file::journal::Header { project, branch, base_seq, base_chain };
    ecad_file::journal::Writer::create(&journal(&path), &header).unwrap().append(&txs).unwrap();
    let disk = || (std::fs::read(&path).unwrap(), std::fs::read(journal(&path)).unwrap());
    let before = disk();
    let (s, summary) = EcadMcp::open(&path, Options::default()).unwrap();
    assert!(summary.contains("2 changes are not in the file yet"), "{summary}");
    let mut c = Client::new(s);
    assert_eq!(c.log().iter().filter(|t| t.label.as_str() == "Wire").count(), 4);
    drop(c);
    assert!(disk() == before, "the file and the journal are as they were");
}
