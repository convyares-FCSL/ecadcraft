//! The check of an opened file's history ([`ecad_file::project::HistoryCheck`]): what opening takes on trust, main and
//! branches, sound and damaged.

use super::files::{Fixture2, build, flip_row_byte, log_of, rewrite, store};
use crate::common::*;
use ecad_file::{Damage, Project};
use ecad_model::Op;

/// Open the fixture's main, or its branch, and check its history.
fn check(f: &Fixture2, branch: bool) -> Option<Damage> {
    let mut o = Project::open(store(&f.path), 1, WRITER).unwrap();
    assert!(o.report.damage.is_none(), "opening finds nothing: {:?}", o.report.damage);
    if branch {
        o.project.switch_to(&o.ledger, f.branch, 2).unwrap();
    }
    o.project.history_check().expect("there are steps opening did not read").run(&|| false)
}

#[test]
fn the_history_of_a_sound_file_leads_to_its_drawing_on_every_branch() {
    let f = build("history-sound");
    assert_eq!(check(&f, false), None);
    assert_eq!(check(&f, true), None);
}

#[test]
fn a_step_before_the_snapshot_that_does_not_read_is_found() {
    let f = build("history-row");
    flip_row_byte(&f);
    assert!(check(&f, false).is_some());
    assert!(check(&f, true).is_some(), "the branch stands on that step too");
}

#[test]
fn a_history_rewritten_with_other_sound_steps_is_found() {
    let f = build("history-other");
    let mut log = log_of(&f.path, f.main);
    let step = log.iter_mut().find(|t| t.seq == f.note_at).unwrap();
    let Op::SetProperty { after, .. } = &mut step.ops[0] else { panic!("the note") };
    *after = Some("second".into());
    rewrite(&f.path, f.main, 1, &log);
    assert!(check(&f, false).is_some());
}

#[test]
fn a_check_whose_file_is_closed_says_nothing() {
    let f = build("history-closed");
    flip_row_byte(&f);
    let o = Project::open(store(&f.path), 1, WRITER).unwrap();
    let c = o.project.history_check().unwrap();
    drop(o);
    assert_eq!(c.run(&|| false), None);
}
