//! The inspector shows a project's revision scheme of stages and a rev in a later stage: the Readable views give
//! the stages and the rev in words (`Rev A`), the Raw view the stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::{Author, LetterSet, Op, Project, Rev, RevKind, RevPrefix, RevScheme, RevStage, Revision};

use crate::common::*;

#[test]
fn a_scheme_of_stages_and_a_rev_in_the_second_are_shown_raw_and_readable() {
    let dir = TempDir::new("rev-scheme");
    let mut l = history();
    let scheme = RevScheme::new(vec![
        RevStage::numbers(2, 1).with_prefix(RevPrefix::new("P").ok()),
        RevStage { prefix: None, kind: RevKind::Letters { dash_first: false, skip: LetterSet::parse("IO").unwrap() } },
    ])
    .unwrap();
    let rev = Rev { stage: 1, n: 1 };
    let row = Revision { rev: Some(rev), issued: true, ..Revision::default() };
    let project = Project { rev_scheme: scheme, revisions: vec![row], ..Project::default() };
    l.commit(Author::User, "scheme", vec![Op::ModifyProject { before: Project::default(), after: project }]).unwrap();
    l.commit(Author::User, "Issue Rev A", vec![Op::NameVersion { name: ecad_model::PointName::Revision(rev), at: 1, description: None }]).unwrap();
    let path = written(&dir, &l);

    // Readable: the CLI log names the stages as they are written.
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "2"]).unwrap();
    for want in ["ModifyProject", "\"numbers\"", "\"letters\"", "\"IO\""] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);

    // The project view: the rev as stored (stage and place) and the point shown in words.
    let pr = ask(s, serde_json::json!({"op": "project"}));
    assert_eq!(pr["ok"]["revisions"]["1"]["rev"], serde_json::json!({"stage": 1, "n": 1}), "{pr}");
    let points = pr["ok"]["versions"].as_array().cloned().unwrap_or_default();
    assert!(points.iter().any(|p| p["shown"] == "Rev A" && p["name"] == "1:1"), "{points:#?}");

    // Raw: the transaction's stored bytes.
    let all = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = all["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_string())
        .find(|k| {
            ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": k, "form": "readable"}))["ok"]["decoded"]
                .to_string()
                .contains("stages")
        })
        .expect("the transaction with the scheme");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "{raw}");
}
