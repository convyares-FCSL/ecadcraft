//! What a potential follows, its description, whether it is left out of the checks and a split-phase supply are shown by name in the
//! Readable view of the transaction that sets them, with what a release's record says was left out; the Raw view is the
//! stored bytes.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::connectivity::supply::Supply;
use ecad_model::document::project::{ChecksLeftOut, Revision};
use ecad_model::geometry::units::{Hertz, Volts};
use ecad_model::{Author, Op};

use crate::common::*;

#[test]
fn a_potentials_choices_and_what_a_release_left_out_are_shown_raw_and_readable() {
    let dir = TempDir::new("potential-choices");
    let mut l = history();
    let before = l.document().settings().clone();
    let mut after = before.clone();
    let split = Supply::Ac1 { line_to_neutral: Volts(120.0), line_to_line: Some(Volts(240.0)), frequency: Some(Hertz(60.0)) };
    let p = after.wiring.potentials.first_mut().unwrap();
    (p.supply, p.follows_incoming, p.checked) = (Some(split), true, false);
    p.name_at_ends = true;
    p.description = ecad_model::connectivity::wiring::PotentialText::new("55-0-55, centre tapped").ok();
    let info = l.document().project().clone();
    let mut released = info.clone();
    let left = ChecksLeftOut { potentials: [p.name.clone()].into_iter().collect(), ..ChecksLeftOut::default() };
    released.revisions.push(Revision { left_out: Some(left), ..Revision::default() });
    let name = p.name.to_string();
    l.commit(Author::User, "potentials", vec![Op::SetProjectSettings { before, after }, Op::ModifyProject { before: info, after: released }])
        .unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    let not_checked = format!("\"potentials\":[\"{name}\"]");
    for want in [
        "\"checked\":false",
        "\"follows_incoming\":true",
        "\"name_at_ends\":true",
        "\"line_to_line\":240",
        "\"line_to_neutral\":120",
        not_checked.as_str(),
        "\"description\":\"55-0-55, centre tapped\"",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
