//! The notes of one kind are one row that opens (docs/user/checks.md, "Where to see them"), on the demo: in the Checks
//! screen and in the right panel.

use ecad_app::checks::kind_words;
use ecad_app::checks::panel::{Row, row_label};
use ecad_app::shell::Workspace;
use ecad_app::shell::cards::Card;
use ecad_electrical::checks::{Kind, Severity};
use egui_kittest::kittest::Queryable;

use super::miswired::Drawn;
use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::H;

/// The open notes of the project by their kinds.
fn notes(d: &Drawn) -> std::collections::BTreeMap<Kind, Vec<Row>> {
    let mut by_kind = std::collections::BTreeMap::<Kind, Vec<Row>>::new();
    for r in d.h.state().panel.checks.rows().iter().filter(|r| r.check.severity() == Severity::Note) {
        by_kind.entry(r.check.kind).or_default().push(r.clone());
    }
    by_kind
}

fn heading(kind: Kind, n: usize) -> String {
    format!("{} \u{b7} {n} notes", kind_words(kind))
}

/// Open the row of the notes of the kind `row` is one of, on the Checks screen; nothing where it stands by itself.
pub(crate) fn open_notes_of(h: &mut H, row: &Row) {
    let same = |r: &&Row| r.check.severity() == Severity::Note && r.check.kind == row.check.kind;
    let n = h.state().panel.checks.rows().iter().filter(same).count();
    if n > 1 {
        h.get_by_label(&heading(row.check.kind, n)).click();
        h.run_steps(4);
    }
}

/// Coils on the new page with nothing wired to them: notes of one kind, on that page.
fn unwired(d: &mut Drawn) {
    for (i, x) in [100.0, 140.0, 180.0].into_iter().enumerate() {
        d.place("coil", &format!("K7{i}"), [x, 200.0]);
    }
    d.h.run_steps(4);
}

#[test]
fn the_notes_of_one_kind_are_one_row_that_opens_and_stays_open() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut d = Drawn::pictured("notes", deltas.clone());
    unwired(&mut d);
    d.h.state_mut().show_checks();
    d.h.run_steps(6);
    let by_kind = notes(&d);
    let (kind, rows) = by_kind.iter().find(|(_, r)| r.len() > 1).map(|(k, r)| (*k, r.clone())).expect("two notes of one kind");
    let all = d.h.state().panel.checks.rows().len();
    let shown = |d: &Drawn| d.h.state().panel.checks.table.view.visible_keys().len();
    let several: usize = by_kind.values().map(Vec::len).filter(|n| *n > 1).sum();
    assert_eq!(shown(&d), all - several, "errors, warnings and a note alone of its kind have rows of their own");
    for (k, r) in by_kind.iter().filter(|(_, r)| r.len() > 1) {
        assert_eq!(d.h.query_all_by_label(&heading(*k, r.len())).count(), 1, "{k:?}");
    }
    take(&d.h, &deltas, "checks-closed.png");
    d.h.get_by_label(&heading(kind, rows.len())).click();
    d.h.run_steps(4);
    assert_eq!(shown(&d), all - several + rows.len());
    assert!(d.h.query_all_by_label(&row_label(&rows[0])).count() >= 1);
    take(&d.h, &deltas, "checks-open.png");
    // Kept closed or not, an export has every row.
    let t = &d.h.state().panel.checks;
    assert_eq!(t.table.csv(&t.source).lines().count(), all + 1);

    // Still open after another screen and an edit; a note more is counted.
    d.h.state_mut().choose_workspace(Workspace::Draw);
    d.place("coil", "K79", [220.0, 200.0]);
    d.h.state_mut().show_checks();
    d.h.run_steps(6);
    let n = notes(&d)[&kind].len();
    assert!(d.h.query_by_label(&heading(kind, n)).is_some());
    assert!(d.h.query_all_by_label(&row_label(&rows[0])).count() >= 1, "still open");
    d.h.get_by_label(&heading(kind, n)).click();
    d.h.run_steps(4);
    assert_eq!(d.h.query_all_by_label(&row_label(&rows[0])).count(), 0, "closed again");
}

#[test]
fn a_page_with_many_notes_is_short_in_properties() {
    let deltas: Deltas = std::sync::Arc::default();
    let mut d = Drawn::pictured("notes-panel", deltas.clone());
    unwired(&mut d);
    let page = d.h.state().panel.active.unwrap();
    d.h.state_mut().cad.session.set_selection(Vec::new());
    crate::inspector::tabs::only(&mut d.h, Card::Checks);
    d.h.run_steps(6);
    let mut here = notes(&d);
    here.values_mut().for_each(|r| r.retain(|r| r.check.page == Some(page)));
    let (kind, rows) = here.into_iter().find(|(_, r)| r.len() > 1).expect("two notes of one kind on the page");
    let label = row_label(&rows[0]);
    assert!(d.h.query_by_label(&label).is_none(), "{label}: closed");
    take(&d.h, &deltas, "properties-closed.png");
    d.h.get_by_label(&heading(kind, rows.len())).click();
    d.h.run_steps(4);
    for r in &rows {
        assert!(d.h.query_by_label(&row_label(r)).is_some(), "{}", row_label(r));
    }
    take(&d.h, &deltas, "properties-open.png");
    // Another page and back: still open.
    let first = doc(&mut d.h).page_order()[0];
    d.h.state_mut().show_page(first).unwrap();
    d.h.run_steps(4);
    d.h.state_mut().show_page(page).unwrap();
    d.h.run_steps(4);
    assert!(d.h.query_by_label(&label).is_some(), "still open");
}
