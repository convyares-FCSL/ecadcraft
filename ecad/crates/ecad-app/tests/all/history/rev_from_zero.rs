//! A revision scheme that starts at 0, on the demo project: numbered, one digit, from 0. The first revision reads 0,
//! the next 1.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;

#[test]
fn a_numbered_scheme_from_zero_issues_0_then_1() {
    let dir = std::env::temp_dir().join(format!("ecad-rev-zero-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"projectprops {"rev_scheme": {"stages": [{"kind": "numbers", "width": 1, "start": 0}]}}"#);
    for _ in 0..2 {
        ok(&mut h, r#"revision {"description": "Issue", "drawn": "CVA"}"#);
        ok(&mut h, "issuerevision {}");
    }
    let d = doc(&mut h);
    let mut revs: Vec<String> = ecad_electrical::releases::revisions::issued(&d).iter().map(|r| r.rev().to_string()).collect();
    revs.reverse();
    assert_eq!(revs, ["0", "1"]);
    let _ = std::fs::remove_dir_all(&dir);
}
