//! Revisions and versions are data. A user version `B` and revision `B` are two points
//! that survive save, reopen, Restore and a branch merge; the revision scheme is the project's and
//! cannot change once something is issued; a rev outside the scheme is refused by name.

use super::branches_and_versions::{TempDir, raw, saved, verify, wire};
use crate::common::reopen;

use ecad_model::{PointName, Rev};
use serde_json::{Value, json};

fn b_points() -> (PointName, PointName) {
    (PointName::version("B").unwrap(), PointName::Revision(Rev { stage: 0, n: 2 }))
}

/// The two points `B` the document holds, with where each is.
fn points(h: &mut crate::common::H) -> std::collections::BTreeMap<PointName, u64> {
    h.doc().versions().clone()
}

#[test]
fn a_user_version_b_and_revision_b_both_survive_save_reopen_restore_and_a_branch_merge() {
    let d = TempDir::new("typed-b");
    let (mut h, path) = saved(&d, 0x0004_0001);
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    let (user_b, rev_b) = b_points();
    wire(&mut h, 10.0);
    h.run("checkpoint", json!({"name": "B"})).unwrap();
    wire(&mut h, 20.0);
    h.run("issuerevision", json!({"rev": "B", "description": "second", "drawn": "CV"})).unwrap();
    wire(&mut h, 30.0);
    let both = points(&mut h);
    assert_eq!(both.keys().cloned().collect::<Vec<_>>(), vec![user_b.clone(), rev_b.clone()], "two points named B");
    assert_ne!(both[&user_b], both[&rev_b]);

    // Save and reopen: both come back, each under its own kind, and the file verifies.
    h.run("qsave", Value::Null).unwrap();
    let reader_rows = |path: &str| {
        let v = ecad_file::Store::open(std::path::Path::new(path), false).unwrap();
        let r = v.reader().unwrap();
        let branch = r.branches().unwrap().into_iter().find(|(_, b)| b.name == "main").unwrap().0;
        let user = r.version(branch, ecad_file::schema::RowKind::VERSION, "B").unwrap().map(|v| v.point.seq);
        let rev = r.version(branch, ecad_file::schema::RowKind::REVISION, &Rev { stage: 0, n: 2 }.key()).unwrap().map(|v| v.point.seq);
        (user, rev)
    };
    assert_eq!(reader_rows(&path), (Some(both[&user_b]), Some(both[&rev_b])), "one row per kind and name");
    verify(&path);
    h.close_all();
    let mut h = reopen(&path, 0x0004_0001);
    assert_eq!(points(&mut h), both, "reopened");

    // Restore to the user's version B leaves both names as they are.
    h.run("restore", json!({"checkpoint": "B"})).unwrap();
    assert_eq!(points(&mut h), both, "restored");
    // Restore addressed by the revision reads the rev in the project's scheme.
    h.run("restore", json!({"revision": "B"})).unwrap();
    assert_eq!(points(&mut h), both, "restored to revision B");
    h.run("qsave", Value::Null).unwrap();

    // A branch merge: work on a branch, merge it back; both points are still main's.
    raw(&mut h, "branch", json!({"name": "X"})).unwrap();
    wire(&mut h, 40.0);
    raw(&mut h, "switchbranch", json!({"branch": "main", "save": true})).unwrap();
    raw(&mut h, "merge", json!({"from": "X"})).unwrap();
    assert_eq!(points(&mut h), both, "merged");
    h.run("qsave", Value::Null).unwrap();
    assert_eq!(reader_rows(&path), (Some(both[&user_b]), Some(both[&rev_b])), "after the merge");
    verify(&path);
}

#[test]
fn a_rev_outside_the_scheme_is_refused_naming_the_problem_and_the_scheme_is_locked_once_issued() {
    let d = TempDir::new("typed-scheme");
    let (mut h, path) = saved(&d, 0x0004_0002);
    // The default scheme: 1, 2, 3 ... A letter is not one.
    let e = h.run("revision", json!({"rev": "a"})).unwrap_err();
    assert!(e.contains("not a rev of this project") && e.contains("1, 2, 3"), "{e}");
    // A numbered scheme before anything is issued.
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}]}})).unwrap();
    let e = h.run("revision", json!({"rev": "A"})).unwrap_err();
    assert!(e.contains("not a rev of this project") && e.contains("P01"), "{e}");
    let e = h.run("revision", json!({"rev": "P1"})).unwrap_err();
    assert!(e.contains("P01"), "{e}");
    h.run("revision", json!({"description": "first", "drawn": "CV"})).unwrap();
    assert_eq!(h.run("projectprops", json!({})).unwrap()["pending_rev"], "P01", "the next rev comes from the scheme");
    wire(&mut h, 10.0);
    let r = h.run("issuerevision", json!({})).unwrap();
    assert_eq!(r["rev"], "P01");
    // Once issued the scheme is locked, and the refusal says so; nothing changes.
    let before = h.doc();
    let e = h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap_err();
    assert!(e.contains("cannot change once a revision is issued"), "{e}");
    assert_eq!(h.doc(), before);
    // The same scheme again is no change, and not a refusal.
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}]}})).unwrap();
    // A free-text date is refused naming the problem.
    let e = h.run("revision", json!({"date": "next week"})).unwrap_err();
    assert!(e.contains("not a date") && e.contains("YYYY-MM-DD"), "{e}");
    h.run("revision", json!({"description": "second"})).unwrap();
    h.run("revision", json!({"date": "2026-11-22"})).unwrap();
    h.run("qsave", Value::Null).unwrap();
    verify(&path);
}

/// A scheme of two stages (P01 …, then A, B …): revs run in the first stage until an issue starts the next
/// (`revision {next_stage: true}`), never go back, and the second issue in the new stage follows it.
#[test]
fn a_two_stage_scheme_moves_stage_only_when_an_issue_asks_and_never_goes_back() {
    let d = TempDir::new("typed-stages");
    let (mut h, path) = saved(&d, 0x0004_0003);
    let staged = json!({"stages": [{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}, {"kind": "letters"}]});
    h.run("projectprops", json!({"rev_scheme": staged})).unwrap();
    // A scheme whose stages could spell the same rev is refused, naming the problem.
    let e = h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "numbers"}, {"kind": "numbers", "width": 2}]}})).unwrap_err();
    assert!(e.contains("same rev"), "{e}");
    for at in [10.0, 20.0] {
        wire(&mut h, at);
        h.run("revision", json!({"description": "prototype", "drawn": "CV"})).unwrap();
        h.run("issuerevision", json!({})).unwrap();
    }
    assert_eq!(h.run("projectprops", json!({})).unwrap()["pending_rev"], "P03", "the first stage runs on");
    // Back to an issued stage-one rev, or both a rev and the next stage, is refused.
    let e = h.run("revision", json!({"rev": "P01"})).unwrap_err();
    assert!(e.contains("issued before") || e.contains("does not come after"), "{e}");
    let e = h.run("revision", json!({"rev": "A", "next_stage": true})).unwrap_err();
    assert!(e.contains("not both"), "{e}");
    // The next stage, at this issue.
    wire(&mut h, 30.0);
    let r = h.run("revision", json!({"next_stage": true, "description": "production", "drawn": "CV"})).unwrap();
    assert_eq!(r["pending_rev"], "A");
    assert_eq!(h.run("issuerevision", json!({})).unwrap()["rev"], "A");
    assert_eq!(h.run("projectprops", json!({})).unwrap()["pending_rev"], "B");
    // A stage-one rev no longer comes after the newest issue; there is no stage after letters.
    let e = h.run("revision", json!({"rev": "P05"})).unwrap_err();
    assert!(e.contains("does not come after Rev A") && e.contains("the next is B"), "{e}");
    let e = h.run("revision", json!({"next_stage": true})).unwrap_err();
    assert!(e.contains("no stage after"), "{e}");
    h.run("qsave", Value::Null).unwrap();
    verify(&path);
}

/// A re-issue (`issuerevision {reissue: true}`): Rev 1 names the drawing as it is now, keeps its number and is dated
/// today, in one transaction History shows as the re-issue. Only after a change, with no other field; a plain undo
/// across it asks first, and Undo Issue puts back the first issue.
#[test]
fn a_reissue_names_the_drawing_now_under_the_same_rev_and_undo_puts_back_the_first() {
    let d = TempDir::new("typed-reissue");
    let (mut h, path) = saved(&d, 0x0004_0004);
    let rev1 = PointName::Revision(Rev { stage: 0, n: 1 });
    let e = h.run("issuerevision", json!({"reissue": true})).unwrap_err();
    assert!(e.contains("No revision is issued yet"), "{e}");
    wire(&mut h, 10.0);
    h.run("issuerevision", json!({"date": "2026-11-01", "description": "first", "drawn": "CV"})).unwrap();
    let first = points(&mut h)[&rev1];
    let e = h.run("issuerevision", json!({"reissue": true})).unwrap_err();
    assert!(e.contains("Nothing has changed since Rev 1"), "{e}");
    // The text error put right, then the re-issue.
    wire(&mut h, 20.0);
    let e = h.run("issuerevision", json!({"reissue": true, "description": "x"})).unwrap_err();
    assert!(e.contains("takes no fields"), "{e}");
    let head = h.head();
    let r = h.run("issuerevision", json!({"reissue": true})).unwrap();
    assert_eq!((r["rev"].as_str(), r["at"].as_u64()), (Some("1"), Some(head)));
    assert_eq!(h.head(), head + 1, "one transaction");
    let label = h.p(|p| p.ledger.log().last().map(|t| t.label.clone()));
    assert_eq!(label.as_deref(), Some("Re-issue Rev 1"));
    assert_eq!(points(&mut h)[&rev1], head, "Rev 1 names the drawing now");
    let rows = ecad_electrical::releases::revisions::issued(&h.doc());
    assert_eq!(rows.len(), 1, "the same rev, not a second one");
    assert_ne!(rows[0].get("date"), "2026-11-01", "dated today");
    // A plain undo across it asks; Undo Issue puts back the first issue.
    let e = h.run("u", Value::Null).unwrap_err();
    assert!(e.contains("Undo the issue?"), "{e}");
    h.run("undoissue", json!({})).unwrap();
    assert_eq!(points(&mut h)[&rev1], first, "the first issue again");
    assert_eq!(ecad_electrical::releases::revisions::issued(&h.doc())[0].get("date"), "2026-11-01");
    h.run("qsave", Value::Null).unwrap();
    verify(&path);
}
