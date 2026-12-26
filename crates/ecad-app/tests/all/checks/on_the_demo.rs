//! Checks that cry wolf, on the demo project, as the review saw them: a supply's line that ends free is where the
//! supply goes on (no "Open end"), a spare cable core is a warning that does not block a release, and a check card
//! ends with one full stop.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_electrical::checks::{Kind, Object, Severity};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, ecad_app::shell::app::App>;

fn demo(tag: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-checks-demo-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn checks(h: &mut H) -> Vec<ecad_electrical::checks::Check> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| p.checks().rows().cloned().collect()).unwrap()
}

/// A connection point on page `page`, with where it is drawn, whose wires carry a potential (`true`) or none.
fn point_on(d: &ecad_model::Document, page: ecad_model::PageId, potential: bool) -> Option<ecad_model::Pt> {
    ecad_model::connectivity::derive::connection_point_positions(d, page).into_iter().find_map(|(t, _, at)| {
        let wires = d.ends_at(t);
        let carries = wires.iter().any(|(w, _)| d.wires().get(w).is_some_and(|x| x.potential.is_some()));
        (!wires.is_empty() && carries == potential).then_some(at)
    })
}

#[test]
fn a_supply_line_ending_free_is_no_open_end_but_another_is() {
    let (_tmp, mut h) = demo("feed");
    let d = doc(&mut h);
    let page = d
        .page_order()
        .iter()
        .copied()
        .find(|p| point_on(&d, *p, true).is_some() && point_on(&d, *p, false).is_some())
        .expect("a demo page with a supply wire and a plain one");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let (feed, plain) = (point_on(&d, page, true).unwrap(), point_on(&d, page, false).unwrap());
    let fr = free_line(&mut h, feed);
    let pr = free_line(&mut h, plain);
    let d = doc(&mut h);
    let open = |rows: &[ecad_electrical::checks::Check], r| rows.iter().any(|c| c.kind == Kind::OpenEnd && c.object == Object::Route(r));
    let rows = checks(&mut h);
    assert!(!open(&rows, fr), "a supply's line ending free is where the supply goes on");
    assert!(
        open(&rows, pr),
        "a plain line ending free is an open end: {:?} {:?}",
        d.routes()[&pr],
        rows.iter().filter(|c| c.object == Object::Route(pr)).collect::<Vec<_>>()
    );
}

#[test]
fn a_spare_core_is_a_warning_and_its_card_ends_with_one_stop() {
    let (_tmp, mut h) = demo("core");
    let rows = checks(&mut h);
    let core = rows.iter().find(|c| c.kind == Kind::CoreOpen).expect("the demo's -W01 has a core not assigned");
    assert_eq!(core.severity(), Severity::Warning);
    h.state_mut().show_checks();
    h.run_steps(6);
    let cards: Vec<String> = h.query_all_by_label_contains("mark it spare").filter_map(|n| n.accesskit_node().label()).collect();
    assert!(!cards.is_empty(), "the core's card");
    assert!(cards.iter().all(|c| !c.contains("., ") && !c.ends_with("..")), "{cards:?}");
}

/// The menu that chooses the kinds listed is there once.
#[test]
fn the_checks_screen_has_one_show_menu() {
    let (_tmp, mut h) = demo("one-show");
    h.state_mut().show_checks();
    h.run_steps(4);
    assert_eq!(h.query_all_by_label_contains("All kinds").count(), 1);
}

/// A line from `at` to a point 7.5 mm away where nothing is, trying each direction in turn (a try whose end lands on
/// another line, or on a line's free end so that it joins that line, is undone); the new line.
fn free_line(h: &mut H, at: ecad_model::Pt) -> ecad_model::RouteId {
    for (dx, dy) in [(0.0, -7.5), (0.0, 7.5), (7.5, 0.0), (-7.5, 0.0)] {
        let before: std::collections::BTreeSet<_> = doc(h).routes().keys().copied().collect();
        ok(h, &format!(r#"wire {{"points":[[{},{}],[{},{}]]}}"#, at.x, at.y, at.x + dx, at.y + dy));
        let d = doc(h);
        let new = d.routes().keys().copied().find(|r| !before.contains(r));
        if let Some(new) = new
            && d.routes()[&new].ends.contains(&ecad_model::RouteEnd::Free)
        {
            return new;
        }
        ok(h, "u");
    }
    panic!("no free direction from {at:?}");
}

/// Draw ▸ Check ▸ Next and Previous go through the checks in the order of the Checks list: each shows its place, is the row
/// picked in the list and is said on the command line. They go round at the ends, follow the list's chips, and go on from the
/// same place when the check gone to is put right.
#[test]
fn next_and_previous_step_through_the_checks() {
    use crate::shell::on_the_demo::ribbon;
    use ecad_app::shell::{Tab, Workspace};
    let (_tmp, mut h) = demo("step");
    // The width the ribbon shows every group at.
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let d = doc(&mut h);
    let page = d.page_order()[2];
    h.state_mut().show_page(page).unwrap();
    // A second free line, so that one can go while there are more.
    let at = point_on(&d, page, false).unwrap();
    let line = free_line(&mut h, at);
    h.state_mut().shell.state.set_tab(Tab::Check);
    h.run_steps(4);
    let on_check = |h: &mut H| {
        h.state_mut().choose_workspace(Workspace::Draw);
        h.state_mut().shell.state.set_tab(Tab::Check);
        h.run_steps(3);
    };
    let stops: Vec<_> = h.state().panel.checks.rows().iter().map(|r| r.check.clone()).filter(|c| c.page.is_some()).collect();
    assert!(stops.len() > 3, "{}", stops.len());
    let went = |h: &H| h.state().panel.checks.selected.map(|i| h.state().panel.checks.rows()[i].check.clone());
    for want in stops.iter().chain(&stops[..1]) {
        on_check(&mut h);
        ribbon(&mut h, "Next");
        assert_eq!(went(&h).as_ref(), Some(want));
        assert_eq!(h.state().panel.active, want.page);
    }
    let said = format!("Check 1 of {}: ", stops.len());
    assert!(h.state().cad.session.log_since(0).iter().any(|l| l.contains(&said)), "{said}");
    on_check(&mut h);
    ribbon(&mut h, "Previous");
    assert_eq!(went(&h).as_ref(), stops.last(), "round to the last");

    // The free line's check goes with the line: Next is the one that was after it.
    let i = stops.iter().position(|c| c.object == Object::Route(line)).expect("its open end");
    while went(&h).as_ref() != Some(&stops[i]) {
        on_check(&mut h);
        ribbon(&mut h, "Next");
    }
    ok(&mut h, "u");
    h.run_steps(4);
    on_check(&mut h);
    ribbon(&mut h, "Next");
    assert_eq!(went(&h).as_ref(), stops.get(i + 1).or(stops.first()));

    // A chip of the list: its rows only.
    let placed = |h: &H, s: Severity| h.state().panel.checks.rows().iter().filter(|r| r.check.page.is_some() && r.check.severity() == s).count();
    let all = [(Severity::Error, "Errors"), (Severity::Warning, "Warnings"), (Severity::Note, "Notes")];
    let (severity, chip) = all.into_iter().filter(|(s, _)| placed(&h, *s) > 0).min_by_key(|(s, _)| placed(&h, *s)).unwrap();
    assert!(placed(&h, severity) < stops.len() - 1, "the demo has checks of two severities with a place");
    let rows = h.state().panel.checks.rows().iter().filter(|r| r.check.severity() == severity).count();
    h.state_mut().show_checks();
    h.run_steps(4);
    h.get_by_label(&format!("{chip} {rows}")).click();
    h.run_steps(4);
    for _ in 0..3 {
        on_check(&mut h);
        ribbon(&mut h, "Next");
        assert_eq!(went(&h).unwrap().severity(), severity);
    }
}

/// A Checks list longer than its room has pages and a page bar, and shows the page of the check a step went to. With Long
/// lists on Scroll it is one column.
#[test]
fn a_long_checks_list_has_pages_and_shows_the_check_stepped_to() {
    use crate::shell::on_the_demo::ribbon;
    use ecad_app::shell::{Tab, Workspace};
    let (_tmp, mut h) = demo("pages");
    h.set_size(eframe::egui::vec2(1600.0, 420.0));
    h.state_mut().show_checks();
    h.run_steps(4);
    let rows = h.state().panel.checks.rows().len();
    assert!(h.query_all_by_label_contains("Page 1 of ").count() == 1, "{rows} rows in {} of room", h.state().panel.checks.rows_drawn);
    assert!(h.state().panel.checks.rows_drawn < rows);
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().shell.state.set_tab(Tab::Check);
    h.run_steps(3);
    ribbon(&mut h, "Previous");
    let label = ecad_app::checks::panel::row_label(&h.state().panel.checks.rows()[h.state().panel.checks.selected.unwrap()]);
    h.state_mut().show_checks();
    h.run_steps(4);
    assert_eq!(h.query_all_by_label_contains("Page 1 of ").count(), 0, "turned to its page");
    assert!(h.query_all_by_label(&label).count() >= 1, "{label}");
    h.state_mut().shell.state.long_lists = ecad_app::shell::state::LongLists::Scroll;
    h.run_steps(4);
    assert_eq!(h.query_all_by_label_contains("Page ").filter(|n| n.accesskit_node().label().is_some_and(|l| l.contains(" of "))).count(), 0);
}
