//! `recoverjournal` and `discardjournal` through MCP's `execute`: with writes off they are refused,
//! and a journal is neither read nor changed; with writes on, recovering records exactly the
//! journalled transactions with the authors they were recorded with (the agent's edits stay the
//! agent's), within the agent's cap of transactions per call (more is refused up front, and the
//! offer stays), and discarding records nothing and keeps the journal aside.

use crate::mcp_contracts::{AGENT, Client, TempDir};
use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Author;
use serde_json::json;

/// A project saved at `path` with a second branch, `side`, then `n` wires by the agent, and the
/// server ends without saving.
fn left_unsaved(path: &str, n: u32) {
    let mut c = Client::new(EcadMcp::create(path, Options { write: true, agent: None }).unwrap());
    c.ok("save", json!({}));
    c.exec("branch", json!({"name": "side", "switch": false}));
    for i in 0..n {
        let y = 10 * i;
        c.exec("wire", json!({"points": [[0, y], [60, y]]}));
    }
}

fn journal(path: &str) -> std::path::PathBuf {
    ecad_file::journal::beside(std::path::Path::new(path))
}

#[test]
fn recovering_records_the_journalled_transactions_with_their_authors_and_is_refused_with_writes_off() {
    let dir = TempDir::new("journal-recover");
    let path = dir.file("j.ecad");
    left_unsaved(&path, 1);
    let before = std::fs::read(journal(&path)).unwrap();

    // Writes off: refused in the gate's words, nothing recorded, the journal untouched.
    {
        let (s, summary) = EcadMcp::open(&path, Options::default()).unwrap();
        assert!(!summary.contains("unsaved work"), "{summary}");
        let mut c = Client::new(s);
        let log = c.log();
        for cmd in ["recoverjournal", "discardjournal"] {
            assert_eq!(c.refused("execute", json!({"command": cmd, "params": {}})), policy::WRITES_OFF, "{cmd}");
        }
        assert_eq!(c.log(), log);
    }
    assert_eq!(std::fs::read(journal(&path)).unwrap(), before);

    // Writes on: the wire comes back, as the agent's.
    let (s, summary) = EcadMcp::open(&path, Options { write: true, agent: None }).unwrap();
    assert!(summary.contains("1 change"), "{summary}");
    let mut c = Client::new(s);
    let log = c.log();
    let r = c.exec("recoverjournal", json!({}));
    assert_eq!(r["recovered"], json!(1));
    assert_eq!(r["refused"], json!(0));
    let after = c.log();
    assert_eq!(after.len(), log.len() + 1, "exactly the journalled transaction");
    for t in &after[log.len()..] {
        assert_eq!(t.author, Author::Agent(AGENT.into()), "{}", t.label);
        assert_eq!(t.label.as_str(), "Wire");
    }
    assert!(c.ok("save", json!({}))["saved"].as_bool().unwrap());
}

#[test]
fn recovering_more_than_one_call_may_record_is_refused_up_front_and_the_offer_stays() {
    let dir = TempDir::new("journal-cap");
    let path = dir.file("j.ecad");
    left_unsaved(&path, 2);
    let (s, summary) = EcadMcp::open(&path, Options { write: true, agent: None }).unwrap();
    assert!(summary.contains("2 changes"), "{summary}");
    let mut c = Client::new(s);
    let log = c.log();
    let m = c.refused("execute", json!({"command": "recoverjournal", "params": {}}));
    assert!(m.contains("2 changes") && m.contains("at most 1"), "{m}");
    assert_eq!(c.log(), log, "nothing recorded, nothing taken back");
    assert!(journal(&path).exists(), "the journal stays for the person to recover");
    // The offer is still waiting: discarding answers it.
    c.exec("discardjournal", json!({}));
    assert_eq!(c.log(), log);
}

#[test]
fn discarding_records_nothing_and_keeps_the_journal_aside() {
    let dir = TempDir::new("journal-discard");
    let path = dir.file("j.ecad");
    left_unsaved(&path, 1);
    let (s, _) = EcadMcp::open(&path, Options { write: true, agent: None }).unwrap();
    let mut c = Client::new(s);
    let log = c.log();
    // Nothing else can be changed until the offer is answered: no edit, no undo, no branch switch
    // or new branch (Save As is never open to agents; the engine's own tests cover it).
    for (cmd, params) in [
        ("wire", json!({"points": [[0, 20], [60, 20]]})),
        ("undo", json!({})),
        ("switchbranch", json!({"branch": "side"})),
        ("branch", json!({"name": "more"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert!(m.contains("Recover or discard"), "{cmd}: {m}");
    }
    assert_eq!(c.log(), log);
    let r = c.exec("discardjournal", json!({}));
    let kept = ecad_store::disk::sibling(&journal(&path), ecad_file::journal::DISCARDED);
    assert_eq!(r["kept_as"], json!(kept.display().to_string()));
    assert_eq!(c.log(), log, "discarding records nothing");
    assert!(kept.exists() && !journal(&path).exists());
}
