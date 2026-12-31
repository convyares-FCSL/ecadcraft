//! Wiring ▸ Cables sorts every cable, not those of the page shown, and has one page bar (docs/user/cables.md, "The
//! cable manager"). Headless on the demo project; a picture is written when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::shell::ListsView;
use ecad_widgets::table::{Dir, TableSource as _};
use egui_kittest::kittest::Queryable as _;

use crate::canvas::mouse::Deltas;
use crate::plc::counts_on_the_demo::{H, demo, run};
use crate::reports::orders::picture;

/// The cables as the table has them now, over all its pages.
fn listed(h: &H) -> Vec<String> {
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    v.table.view.visible_keys().iter().map(|k| v.source.rows.text(*k, "Tag")).collect()
}

#[test]
fn a_sort_goes_over_the_cables_of_every_page_and_one_bar_turns_them() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    for n in 20..32 {
        run(&mut h, "cablenew", serde_json::json!({"tag": format!("-W{n}")})).unwrap();
    }
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(8);
    let all = h.state().dialogs.reports.as_ref().unwrap().cables.ids.len();
    assert!(all > 10, "more than a page of cables: {all}");
    let before = listed(&h);
    assert_eq!(before.len(), all);
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().cables;
    let tag = v.source.columns()[0].id;
    v.table.view.set_sort(&v.source, Some((tag, Dir::Desc)));
    h.run_steps(4);
    let mut turned = before;
    turned.reverse();
    assert_eq!(listed(&h), turned, "the last cable of the list is the first of its first page");
    // One bar turns the pages, and the last page is one click away.
    assert_eq!(h.get_all_by_label("Next page").count(), 1);
    let last = all.div_ceil(10);
    h.get_by_label(&format!("Page {last}")).click();
    h.run_steps(4);
    assert!(h.query_all_by_label(&format!("Page {last} of {last}")).next().is_some(), "the last page is shown");
    picture(&h, &deltas, "cables-last-page.png");
}
