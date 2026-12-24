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
