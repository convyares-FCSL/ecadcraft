//! Going to a cable from Checks or from the Cables list shows its first drawing in the book (docs/user/cables.md, "The
//! Cables workspace"), on the demo's -W01, which is drawn on two pages.

use ecad_app::reports::panel::Tab;
use ecad_app::shell::ListsView;
use ecad_electrical::checks::{Check, Object};
use ecad_model::{CableId, PageId, Subject};
use serde_json::json;

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, cmd: &str, p: serde_json::Value) {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    h.run_steps(4);
}

/// The pages `k` is drawn on, in book order.
fn drawn_on(h: &mut H, k: CableId) -> Vec<PageId> {
    let d = doc(h);
    d.page_order().iter().copied().filter(|p| d.representations_of(Subject::Cable(k)).any(|(_, r)| r.page == *p)).collect()
}

fn page_shown(h: &mut H) -> PageId {
    let t = h.state_mut();
    let uid = t.cad.session.state().unwrap().uid;
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.page_of(uid)).unwrap().expect("a page is shown")
}

/// Every way to `k` from Checks and from the list shows its first page; the checks gone to, by name.
fn goes_to_the_first(h: &mut H, k: CableId) -> Vec<&'static str> {
    let pages = drawn_on(h, k);
    assert_eq!(pages.len(), 2, "drawn on two pages");
    h.state_mut().show_list(ListsView::Checks);
    h.run_steps(4);
    let checks: Vec<Check> = h.state().panel.checks.rows().iter().map(|r| r.check.clone()).filter(|c| c.object == Object::Cable(k)).collect();
    let mut elsewhere = Vec::new();
    for c in &checks {
        let _ = h.state_mut().show_page(pages[1]);
        let went = h.state_mut().open_check(c);
        h.run_steps(2);
        if went.is_err() || page_shown(h) != pages[0] {
            elsewhere.push(format!("{} {}: {went:?}", c.kind.name(), c.which()));
        }
    }
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let row = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|x| *x == k).unwrap();
    if h.state().dialogs.reports.as_ref().unwrap().cables.gos[row].map(|(p, _)| p) != Some(pages[0]) {
        elsewhere.push("the Cables list".into());
    }
    h.state_mut().goto_report_row(Tab::Cables, row);
    h.run_steps(2);
    if page_shown(h) != pages[0] {
        elsewhere.push("a row of the cable report".into());
    }
    let _ = h.state_mut().show_page(pages[1]);
    h.state_mut().focus_cable_cores(k);
    h.run_steps(2);
    if page_shown(h) != pages[0] {
        elsewhere.push("Set cores".into());
    }
    assert!(elsewhere.is_empty(), "not gone to on the first page: {elsewhere:#?}");
    checks.iter().map(|c| c.kind.name()).collect()
}

#[test]
fn a_cable_on_two_pages_is_gone_to_on_the_first() {
    let (_tmp, mut h, _) = demo("cable-first-drawing");
    let k = doc(&mut h).cables_tagged("-W01")[0];
    // A drain with no screen, for a row about the cable itself.
    run(&mut h, "setprop", json!({"cable": k.hex(), "key": "drain.GNYE", "value": "yes"}));
    // More than the cable takes, for a row of its rating.
    run(&mut h, "rating", json!({"cable": k.hex(), "basis": "manual", "manual": "1", "current_drawn": "20", "system": "ac3", "voltage": 400}));
    let pages = drawn_on(&mut h, k);
    let kinds = goes_to_the_first(&mut h, k);
    for kind in ["cable-no-length", "cable-drain-unshielded", "rating-under"] {
        assert!(kinds.contains(&kind), "{kind}: {kinds:?}");
    }
    // The second page moved before the first: it has the first drawing now.
    let first = doc(&mut h).page_order().iter().position(|p| *p == pages[0]).unwrap() + 1;
    run(&mut h, "movepage", json!({"page": pages[1].hex(), "index": first}));
    assert_eq!(drawn_on(&mut h, k), [pages[1], pages[0]]);
    assert_eq!(goes_to_the_first(&mut h, k), kinds);
}
