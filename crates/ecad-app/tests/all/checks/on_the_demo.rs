//! Checks that cry wolf, omap(|n| (l.clone(), n.rect().center(), p.unwrap())) the demo project, as the review saw them: a supply's line that ends free is where the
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
    crate::shell::on_the_demo::open_core(&mut h);
    let rows = checks(&mut h);
    let core = rows.iter().find(|c| c.kind == Kind::CoreOpen).expect("-W01 has a core not assigned");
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

/// Draw ▸ Check ▸ This page lists the checks of the page shown and says so; Project, and the button beside it, list them all.
#[test]
fn this_page_lists_the_checks_of_the_page_shown() {
    use crate::common::ById;
    use crate::shell::on_the_demo::ribbon;
    use ecad_app::shell::{ListsView, Tab, Workspace};
    use ecad_widgets::table::TableSource;
    let (_tmp, mut h) = demo("this-page");
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let page = h.state().panel.checks.rows().iter().find_map(|r| r.check.page).expect("a check on a page");
    let press = |h: &mut H, label: &str| {
        h.state_mut().choose_workspace(Workspace::Draw);
        h.state_mut().show_page(page).unwrap();
        h.state_mut().shell.state.set_tab(Tab::Check);
        h.run_steps(4);
        ribbon(h, label);
        assert_eq!(h.state().shell.lists, ListsView::Checks);
    };
    let listed = |h: &H| h.state().panel.checks.source.keys().len();
    let all = listed(&h);
    let here = h.state().panel.checks.source.rows().iter().filter(|r| r.check.page == Some(page)).count();
    assert!(here > 0 && here < all, "{here} of {all}");
    press(&mut h, "This page");
    assert_eq!(listed(&h), here);
    let says = |n: egui_kittest::Node<'_>| n.accesskit_node().value().is_some_and(|l| l.starts_with("Page "));
    assert_eq!(h.query_all_by_label_contains(" only").filter(|n| says(*n)).count(), 1);
    // A check put right leaves the list, and the page stays the one listed.
    let d = doc(&mut h);
    if let Some(at) = point_on(&d, page, false) {
        free_line(&mut h, at);
        h.run_steps(4);
        assert!(listed(&h) > here, "a new open end on the page is listed");
        ok(&mut h, "u");
        h.run_steps(4);
        assert_eq!(listed(&h), here);
    }
    h.get_by_id(ecad_app::checks::panel::WHOLE_PROJECT).click();
    h.run_steps(4);
    assert_eq!(listed(&h), all);
    press(&mut h, "This page");
    press(&mut h, "Project");
    assert_eq!(listed(&h), all);
}

/// F4 and F3 step through the checks from any workspace and stay in it, whatever kind of page each check is on.
#[test]
fn the_check_keys_walk_through_every_page_and_change_no_workspace() {
    use ecad_app::shell::{ListsView, Tab, Workspace};
    use eframe::egui::Key;
    let (_tmp, mut h) = demo("keys");
    let stops: Vec<_> = h.state().panel.checks.rows().iter().map(|r| r.check.clone()).filter(|c| c.page.is_some()).collect();
    let went = |h: &H| h.state().panel.checks.selected.map(|i| h.state().panel.checks.rows()[i].check.clone());
    let mut seen = std::collections::BTreeSet::new();
    for want in stops.iter().chain(&stops[..1]) {
        h.key_press(Key::F4);
        h.run_steps(3);
        assert_eq!(went(&h).as_ref(), Some(want));
        assert_eq!(h.state().panel.active, want.page);
        assert_eq!((h.state().shell.state.workspace, h.state().shell.no_page), (Workspace::Draw, false));
        seen.insert(h.state_mut().on_panel_page());
    }
    assert_eq!(seen.len(), 2, "the demo has checks on drawn pages and on a panel's");
    // From Panels, a check on a drawn page is shown in Layout.
    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::Layout);
    h.run_steps(4);
    let mut n = 0;
    while h.state_mut().on_panel_page() && n < stops.len() {
        h.key_press(Key::F4);
        h.run_steps(3);
        n += 1;
    }
    assert!(!h.state_mut().on_panel_page() && n > 0);
    let at = (h.state().shell.state.workspace, h.state().shell.state.tab(), h.state().shell.no_page);
    assert_eq!(at, (Workspace::Panels, Tab::Layout, false));
    // From a list too, and back.
    let here = stops.iter().position(|c| Some(c) == went(&h).as_ref()).unwrap();
    h.state_mut().show_list(ListsView::Wires);
    h.run_steps(4);
    h.key_press(Key::F3);
    h.run_steps(3);
    assert_eq!(went(&h).as_ref(), stops.iter().cycle().nth(here + stops.len() - 1));
    assert_eq!(h.state().shell.state.workspace, Workspace::Wiring);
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

/// On the Checks screen a click on a row picks it and the list stays; a click on its page goes there, in Draw or Panels.
#[test]
fn a_checks_page_link_leaves_the_list_for_the_page() {
    use ecad_app::shell::Workspace;
    let (_tmp, mut h) = demo("page-link");
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    let first = doc(&mut h).page_order()[0];
    h.state_mut().show_page(first).unwrap();
    h.state_mut().show_checks();
    h.run_steps(6);
    let screen = h.state().shell.state.workspace;
    assert!(!screen.shows_page(h.state().shell.state.tab()), "{screen:?}");
    let rows: Vec<_> = h.state().panel.checks.rows().iter().map(|r| (r.locator.clone(), r.check.page)).collect();
    // The first row drawn whose page is another one, and where its page's cell is.
    let (place, at, page) = rows
        .iter()
        .filter(|(_, p)| p.is_some_and(|p| p != first))
        .find_map(|(l, p)| h.query_all_by_label(l).next().map(|n| (l.clone(), n.rect().center(), p.unwrap())))
        .expect("a check on another page is on the screen");
    let click = |h: &mut H, at: eframe::egui::Pos2| {
        h.hover_at(at);
        h.step();
        for pressed in [true, false] {
            let button = eframe::egui::PointerButton::Primary;
            h.input_mut().events.push(eframe::egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() });
            h.step();
        }
        h.run_steps(4);
    };
    // The end of the row's message, to the left of its page.
    let beside = h.query_all_by_label_contains("").filter(|n| n.rect().y_range().contains(at.y) && n.rect().right() < at.x - 40.0).map(|n| n.rect());
    let beside = beside.filter(|r| r.height() < 60.0).max_by(|a, b| a.right().total_cmp(&b.right())).expect("a cell before the page");
    click(&mut h, beside.center());
    assert_eq!(h.state().shell.state.workspace, screen, "picking a row stays in the list");
    click(&mut h, at);
    assert_eq!(h.state().panel.active, Some(page), "its page is shown");
    let s = &h.state().shell.state;
    assert!(s.workspace.shows_page(s.tab()) && s.workspace != Workspace::Release, "{:?}", s.workspace);
    // The mark at the end of the page's cell is the same link.
    h.state_mut().show_page(first).unwrap();
    h.state_mut().show_checks();
    h.run_steps(6);
    let label = h.query_all_by_label(&place).next().expect("the page's cell").rect();
    let mut x = label.right() + 2.0;
    while !h.state().shell.state.workspace.shows_page(h.state().shell.state.tab()) && x < label.left() + 120.0 {
        click(&mut h, eframe::egui::pos2(x, at.y));
        x += 6.0;
    }
    assert_eq!(h.state().panel.active, Some(page), "the mark goes there too");
    let s = &h.state().shell.state;
    assert!(s.workspace.shows_page(s.tab()), "{:?}", s.workspace);
}
