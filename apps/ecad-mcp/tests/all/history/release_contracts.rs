//! Through `execute`, `prerelease` works with writes off,
//! records nothing and lists an `orphan-reference` row; `release` of the pending revision records
//! `Issue Rev B` with `rev.<n>.released` as the agent, writes the files and a manifest whose hashes
//! match, and is refused with writes off; with an error and no `accept` it refuses with the way
//! out, with `accept: "errors"` it succeeds; `release {rev: "A"}` with writes off writes the folder
//! and records nothing; an existing folder without `existing` refuses before any transaction; a
//! `folder` is refused (agents name no files).

use std::path::Path;

use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Author, Op};
use serde_json::{Value, json};

use crate::mcp_contracts::{AGENT, Client, TempDir};

/// A project saved as `<dir>/demo.ecadproj`: three loose wires, cable C1 with one reference end (an
/// orphan), an issued Rev A and a pending Rev B; returns the writer and the file.
fn project(dir: &TempDir) -> (Client, String) {
    let path = dir.file("demo.ecadproj");
    let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    crate::mcp_contracts::letters(&mut c);
    for y in [0, 5, 10] {
        c.exec("wire", json!({"points": [[60, y], [120, y]]}));
    }
    let cable = c.exec("cableslash", json!({"from": [88, -3], "to": [92, 18], "tag": "C1"}));
    // The cores run over loose wires on purpose; ticked Not used, they are no open-core errors, so
    // the release gate reads only this fixture's own.
    for l in ["1", "2", "3"] {
        c.exec("setprop", json!({"cable": cable["cable"], "key": format!("unused.{l}"), "value": "yes"}));
    }
    c.exec("addreference", json!({"cable": cable["cable"], "direction": "to", "at": [120, 5]}));
    c.exec("projectprops", json!({"drawing_number": "D-1001"}));
    c.exec("revision", json!({"description": "First issue", "drawn": "CVA"}));
    c.exec("issuerevision", json!({}));
    c.exec("revision", json!({"description": "Terminals added", "drawn": "CVA"}));
    c.ok("save", json!({}));
    (c, path)
}

/// The temporary folder itself.
fn root(dir: &TempDir) -> std::path::PathBuf {
    Path::new(&dir.file("demo.ecadproj")).parent().unwrap().to_path_buf()
}

fn manifest(dir: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join("release.json")).unwrap()).unwrap()
}

#[test]
fn release_records_the_issue_as_the_agent_and_prerelease_reads() {
    let dir = TempDir::new("027-go");
    let (mut c, _) = project(&dir);
    let before = c.log().len();
    let v = c.exec("prerelease", json!({}));
    assert_eq!(c.log().len(), before, "prerelease records nothing");
    let orphans = v["groups"].as_array().unwrap().iter().find(|g| g["group"] == "orphans").cloned().unwrap();
    assert_eq!(orphans["rows"][0]["kind"], "orphan-reference", "{v}");
    assert!(v.get("refusal").is_none(), "{v}");
    // A folder is a file: refused in every mode.
    let m = c.refused("execute", json!({"command": "release", "params": {"folder": "elsewhere"}}));
    assert!(m.contains("`folder` names a file"), "{m}");
    assert_eq!(c.log().len(), before);
    // Release: one transaction, as the agent, that records the release folder on the revision; the
    // project is saved.
    let r = c.exec("release", json!({}));
    let log = c.log();
    assert_eq!(log.len(), before + 1, "{r}");
    let t = log.last().unwrap();
    assert_eq!(t.label, "Issue Rev B: Terminals added");
    assert_eq!(t.author, Author::Agent(AGENT.into()));
    assert!(
        t.ops.iter().any(|o| matches!(o, Op::ModifyProject { after, .. }
        if ecad_electrical::releases::revisions::field_of(after, 2, "released").as_deref() == Some("release/Rev B"))),
        "{:?}",
        t.ops
    );
    assert_eq!(r["saved"], true);
    let out = root(&dir).join("release").join("Rev B");
    assert_eq!(r["folder"], json!(out.to_string_lossy()));
    for f in manifest(&out)["files"].as_array().unwrap() {
        let bytes = std::fs::read(out.join(f["name"].as_str().unwrap())).unwrap();
        assert_eq!(f["sha256"], ecad_engine::releases::release::sha256_hex(&bytes), "{f}");
    }
    // An existing folder without `existing`: refused before any transaction.
    c.exec("revision", json!({"description": "Again", "drawn": "CVA", "rev": "C"}));
    std::fs::create_dir_all(root(&dir).join("release").join("Rev C")).unwrap();
    let before = c.log().len();
    let m = c.refused("execute", json!({"command": "release", "params": {}}));
    assert!(m.contains("exists (This folder was not written by a release"), "{m}");
    assert!(m.contains("Give existing: \"add-missing\", \"replace\""), "{m}");
    assert_eq!(c.log().len(), before, "nothing issued");
    let r = c.exec("release", json!({"existing": "keep-both"}));
    assert!(r["folder"].as_str().unwrap().ends_with("Rev C (2)"), "{r}");
    assert_eq!(c.log().len(), before + 1);
}

#[test]
fn errors_need_accept_through_mcp() {
    let dir = TempDir::new("027-err");
    let (mut c, _) = project(&dir);
    c.exec("place", json!({"symbol": "continuation", "at": [300, 100], "name": "24V"}));
    c.exec("place", json!({"symbol": "continuation", "at": [300, 140], "rotation": 180, "name": "0V"}));
    c.exec("wire", json!({"points": [[300, 100], [300, 140]]}));
    let before = c.log().len();
    let pre = c.exec("prerelease", json!({}));
    assert!(pre["refusal"].as_str().unwrap().starts_with("1 error is open"), "{pre}");
    let m = c.refused("execute", json!({"command": "release", "params": {}}));
    assert!(m.contains("give accept: \"errors\" to release with it"), "{m}");
    assert_eq!(c.log().len(), before);
    c.exec("release", json!({"accept": "errors"}));
    assert_eq!(c.log().len(), before + 1);
    let out = root(&dir).join("release").join("Rev B");
    assert_eq!(manifest(&out)["checks"]["accepted_errors"], true);
}

#[test]
fn with_writes_off_release_of_the_pending_revision_is_refused_and_an_issued_one_is_written() {
    let dir = TempDir::new("027-off");
    let (c, path) = project(&dir);
    drop(c);
    let (s, _) = EcadMcp::open(&path, Options { write: false, ..Options::default() }).unwrap();
    let mut r = Client::new(s);
    let before = r.log();
    r.exec("prerelease", json!({}));
    r.exec("prerelease", json!({"rev": "A"}));
    let m = r.refused("execute", json!({"command": "release", "params": {}}));
    assert!(m.contains("read-only"), "{m}");
    let v = r.exec("release", json!({"rev": "A"}));
    let a = root(&dir).join("release").join("Rev A");
    assert_eq!(v["folder"], json!(a.to_string_lossy()));
    assert_eq!(v["transactions"], json!([]));
    assert!(a.join("D-1001 Rev A.pdf").exists());
    assert_eq!(manifest(&a)["rev"], "A");
    // Again: the same CSVs, byte for byte.
    let csv = std::fs::read(a.join("D-1001 Rev A wires.csv")).unwrap();
    // Replace moves a folder aside: a write, refused with writes off.
    let m = r.refused("execute", json!({"command": "release", "params": {"rev": "A", "existing": "replace"}}));
    assert!(m.contains("read-only"), "{m}");
    let v = r.exec("release", json!({"rev": "A", "existing": "keep-both"}));
    assert_eq!(v["compare"]["different"], json!([]), "{v}");
    assert_eq!(std::fs::read(root(&dir).join("release").join("Rev A (2)").join("D-1001 Rev A wires.csv")).unwrap(), csv);
    // The pending one cannot be named.
    let m = r.refused("execute", json!({"command": "release", "params": {"rev": "B"}}));
    assert!(m.contains("Rev B is not issued yet"), "{m}");
    assert_eq!(r.log(), before, "nothing recorded with writes off");
}

/// What is on disk for a project: the `.ecadproj` file's size and time, the versions it names (read by
/// a fresh read-only server), and every path under `release/`.
fn on_disk(dir: &TempDir, path: &str) -> (u64, std::time::SystemTime, Vec<String>, Vec<String>) {
    let meta = std::fs::metadata(path).unwrap();
    let (s, _) = EcadMcp::open(path, Options { write: false, ..Options::default() }).unwrap();
    let mut r = Client::new(s);
    let versions: Vec<String> = r.doc().versions().keys().map(|k| format!("{k:?}")).collect();
    drop(r);
    let mut files = Vec::new();
    let mut todo = vec![root(dir).join("release")];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            files.push(p.to_string_lossy().into_owned());
            if p.is_dir() {
                todo.push(p);
            }
        }
    }
    files.sort();
    (meta.len(), meta.modified().unwrap(), versions, files)
}

/// Every way an agent's release is refused leaves the `.ecadproj` file and the release folder exactly
/// as they were: an error without `accept`, provisional items without a choice, an existing folder
/// without `existing`, a release after another write on the same request line, and Finalise with
/// the issue after another write (over the cap before anything is written).
#[test]
fn every_refused_release_leaves_the_file_and_the_folder_untouched() {
    let dir = TempDir::new("027-refusals");
    let (mut c, path) = project(&dir);
    // An existing foreign folder for Rev B.
    let b = root(&dir).join("release").join("Rev B");
    std::fs::create_dir_all(&b).unwrap();
    std::fs::write(b.join("notes.txt"), "mine").unwrap();
    // Every change is in the file, so whatever changes on the disk next is the release's doing.
    let settled = |c: &mut Client| {
        c.ok("save", json!({}));
        on_disk(&dir, &path)
    };
    let before = settled(&mut c);
    let log = c.log().len();
    let line = |c: &mut Client, msgs: Vec<Value>| -> Vec<Value> {
        let reply = c.s.handle_line(&Value::Array(msgs).to_string()).expect("a reply");
        serde_json::from_str::<Value>(&reply).unwrap().as_array().unwrap().clone()
    };
    let call = |id: u64, command: &str, params: Value| json!({"jsonrpc": "2.0", "id": id, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": command, "params": params}}});
    // The folder exists and no choice is given.
    let m = c.refused("execute", json!({"command": "release", "params": {}}));
    assert!(m.contains("Give existing:"), "{m}");
    assert_eq!(on_disk(&dir, &path), before, "existing folder");
    // After another write on the same line, release may record nothing more: refused up front.
    let r = line(&mut c, vec![call(1, "wire", json!({"points": [[0, 60], [40, 60]]})), call(2, "release", json!({"existing": "keep-both"}))]);
    assert_eq!(r[1]["result"]["isError"], json!(true), "{}", r[1]);
    let text = r[1]["result"]["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("Release refused: it records the issue (1 step), and the caller allows no more steps"), "{text}");
    assert_eq!(c.log().len(), log + 1, "only the wire");
    let mid = settled(&mut c);
    assert_eq!((&mid.2, &mid.3), (&before.2, &before.3), "only the wire went into the file");
    // An error without accept.
    c.exec("place", json!({"symbol": "continuation", "at": [300, 100], "name": "24V"}));
    c.exec("place", json!({"symbol": "continuation", "at": [300, 140], "rotation": 180, "name": "0V"}));
    c.exec("wire", json!({"points": [[300, 100], [300, 140]]}));
    let before = settled(&mut c);
    let m = c.refused("execute", json!({"command": "release", "params": {"existing": "keep-both"}}));
    assert!(m.contains("give accept: \"errors\""), "{m}");
    assert_eq!(on_disk(&dir, &path), before, "errors not accepted");
    // Provisional items without a choice; then Finalise after another write on the line.
    c.exec("numbering", json!({"provisional": true}));
    c.exec("place", json!({"symbol": "coil", "at": [250, 150]}));
    let before = settled(&mut c);
    let m = c.refused("execute", json!({"command": "release", "params": {"existing": "keep-both", "accept": "errors"}}));
    assert!(m.contains("Give provisional:"), "{m}");
    assert_eq!(on_disk(&dir, &path), before, "provisional items");
    let r = line(
        &mut c,
        vec![
            call(3, "wire", json!({"points": [[0, 80], [40, 80]]})),
            call(4, "release", json!({"existing": "keep-both", "accept": "errors", "provisional": "finalise"})),
        ],
    );
    assert_eq!(r[1]["result"]["isError"], json!(true), "{}", r[1]);
    let after = settled(&mut c);
    assert_eq!((&after.2, &after.3), (&before.2, &before.3), "only the wire went into the file");
    assert!(c.log().iter().all(|t| t.label != "Finalise numbering" && !t.label.starts_with("Issue Rev B")));
    // Allowed on its own: Finalise and the issue, saved, the folder beside the foreign one.
    let v = c.exec("release", json!({"existing": "keep-both", "accept": "errors", "provisional": "finalise"}));
    assert!(v["folder"].as_str().unwrap().ends_with("Rev B (2)"), "{v}");
    assert_eq!(std::fs::read_to_string(b.join("notes.txt")).unwrap(), "mine");
}

/// `prerelease` and `release` describe their params and reply, and answer as their reply types.
#[test]
fn the_release_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::releases::release::Group;
    use ecad_engine::releases::commands::{PrereleaseReply, ReleaseReply, RevState};
    fn read<T: ecad_electrical::commands::run::Reply>(v: Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let dir = TempDir::new("typed-release");
    let (mut c, _) = project(&dir);
    for id in ["prerelease", "release"] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    let check: PrereleaseReply = read(c.exec("prerelease", json!({})));
    assert!(check.state == RevState::Pending && check.rev == "B" && check.refusal.is_none(), "{check:?}");
    let orphans = check.groups.iter().find(|g| g.group == Group::Orphans).unwrap();
    assert_eq!(orphans.rows[0].kind, "orphan-reference");
    let done: ReleaseReply = read(c.exec("release", json!({})));
    assert!(done.finished && done.rev == "B" && done.transactions.len() == 1 && done.files.iter().any(|f| f.slot == "book"), "{done:?}");
    let again: ReleaseReply = read(c.exec("release", json!({"rev": "B", "existing": "replace"})));
    assert!(again.finished && again.transactions.is_empty() && again.compare.is_some(), "{again:?}");
}
