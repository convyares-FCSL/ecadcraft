//! Cable marks on the demo (docs/user/cables.md, "Twist and screen marks"): two cores of a cable drawn as text, with
//! no slash, take a twist mark and a screen mark. Placing either leaves both nets and the wire list as they were and
//! the cores still list under the cable; under the twist the cores are drawn broken (the mark draws their crossing),
//! through the screen they run on; undo takes the mark away.

use ecad_canvas::doc::EntityKind;
use ecad_model::{CableId, PageId, Pt, Role, WireId};
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// Two parallel wires on page 1, clear of the demo's drawing, at x = 150 and 155 from y = 150 to 175, made into a new
/// cable with no slash and drawn as text. Returns the cable and its two wires.
fn text_pair(h: &mut H) -> (CableId, [WireId; 2]) {
    crate::common::points_at(h.state_mut(), &[(150.0, 150.0), (150.0, 175.0), (155.0, 150.0), (155.0, 175.0)]);
    let before: Vec<WireId> = doc(h).wires().keys().copied().collect();
    ok(h, r#"wire {"points":[[150,150],[150,175]]}"#);
    ok(h, r#"wire {"points":[[155,150],[155,175]]}"#);
    let d = doc(h);
    let mut new: Vec<WireId> = d.wires().keys().filter(|w| !before.contains(w)).copied().collect();
    new.sort_by(|a, b| x_of(h, *a).total_cmp(&x_of(h, *b)));
    let [a, b] = new.as_slice() else { panic!("two wires drawn: {new:?}") };
    let v = h.state_mut().cad.run("cableadd", json!({"wires": [a.hex(), b.hex()]})).unwrap();
    let k = doc(h).cables_of(*a).first().copied().unwrap_or_else(|| panic!("a cable: {v}"));
    h.state_mut().cad.run("cableview", json!({"cable": k.hex(), "view": "text"})).unwrap();
    h.run_steps(2);
    (k, [*a, *b])
}

/// Where wire `w` is drawn across the page (its first route point's x).
fn x_of(h: &mut H, w: WireId) -> f64 {
    let d = doc(h);
    d.routes()
        .iter()
        .find(|(id, _)| ecad_model::connectivity::wire_order::core_position(&d, **id).wire() == Some(w))
        .map_or(f64::NAN, |(_, r)| r.points[0].x)
}

/// Each wire's net and wire-list row, to compare before and after.
fn state(h: &mut H, wires: &[WireId]) -> Vec<(Option<String>, Value)> {
    let list = h.state_mut().cad.run("wirelist", json!({})).unwrap();
    let rows = list["rows"].as_array().cloned().unwrap_or_default();
    let d = doc(h);
    let conn = d.connectivity();
    wires
        .iter()
        .map(|w| {
            let row = rows.iter().find(|r| r["wire"].as_str() == Some(&w.hex())).cloned().unwrap_or(Value::Null);
            (conn.net_of_conductor(*w).map(|n| format!("{n:?}")), row)
        })
        .collect()
}

/// Whether a line drawn on page `page` passes through `at`.
fn drawn_through(h: &mut H, page: PageId, at: Pt) -> bool {
    let p = h.state_mut().project().unwrap().clone();
    let ents = p.read(&mut h.state_mut().cad.session, |p, pg| pg.entities_of(p, page)).unwrap();
    let on = |a: Pt, b: Pt| ecad_model::geometry::geom::nearest_on_segment(at, a, b).dist(at) < 1e-6;
    ents.iter().any(|e| match &e.kind {
        EntityKind::Line(l) => on(Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y)),
        EntityKind::LwPolyline(pl) => pl.vertices.windows(2).any(|w| on(Pt::new(w[0].p.x, w[0].p.y), Pt::new(w[1].p.x, w[1].p.y))),
        _ => false,
    })
}

fn marks(h: &mut H, k: CableId) -> usize {
    doc(h).representations_of(ecad_model::Subject::Cable(k)).filter(|(_, r)| r.role == Role::CableMark).count()
}

#[test]
fn a_twist_and_a_screen_on_a_text_cable_leave_nets_and_cores_as_they_were() {
    let (_tmp, mut h, _) = demo("cable-marks");
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let (k, wires) = text_pair(&mut h);
    let before = state(&mut h, &wires);
    let cores_before = doc(&mut h).cables()[&k].cores.clone();
    let middle = Pt::new(150.0, 155.0);
    assert!(drawn_through(&mut h, page, middle), "the core is drawn straight before the mark");

    // A twist between the two cores: they still list under the cable, on the same nets; under the mark the cores are
    // broken, so only the mark's crossing is drawn there.
    let v = h.state_mut().cad.run("cablemark", json!({"cable": k.hex(), "symbol": "twist", "at": [152.5, 155]})).unwrap();
    h.run_steps(2);
    assert_eq!(v["cores"].as_array().map(Vec::len), Some(2), "it sits on two cores: {v}");
    assert_eq!(marks(&mut h, k), 1);
    assert_eq!(state(&mut h, &wires), before, "nets and wire list as they were");
    assert_eq!(doc(&mut h).cables()[&k].cores, cores_before, "the cores still list under the cable");
    assert!(!drawn_through(&mut h, page, middle), "the core is broken under the twist");
    assert!(drawn_through(&mut h, page, Pt::new(150.0, 170.0)), "and drawn on past it");

    // A screen further along: the cores run on through it.
    let ring = Pt::new(150.0, 168.0);
    h.state_mut().cad.run("cablemark", json!({"cable": k.hex(), "symbol": "screen", "at": [152.5, 168]})).unwrap();
    h.run_steps(2);
    assert_eq!(marks(&mut h, k), 2);
    assert_eq!(state(&mut h, &wires), before, "nets and wire list as they were");
    assert!(drawn_through(&mut h, page, ring), "the cores run on through the screen");

    // Undo takes the screen, then the twist, away; the core is whole again.
    ok(&mut h, "u");
    ok(&mut h, "u");
    assert_eq!(marks(&mut h, k), 0);
    assert!(drawn_through(&mut h, page, middle), "whole again");
}

/// The Symbol library lists the twist and the screen; picking the twist starts Cable mark, and one click between the
/// two cores draws it.
#[test]
fn the_symbol_library_twist_starts_cable_mark_and_a_click_draws_it() {
    use ecad_electrical::symbols::StarterKey;
    let (_tmp, mut h, _) = demo("cable-marks-tool");
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let (k, _) = text_pair(&mut h);
    let found: Vec<StarterKey> =
        ecad_electrical::symbols::project::search(&ecad_model::Document::default(), "twisted pair").iter().map(|s| s.key).collect();
    assert!(found.contains(&StarterKey::Twist), "the library lists the twist: {found:?}");
    assert!(
        ecad_electrical::symbols::project::search(&ecad_model::Document::default(), "screen").iter().any(|s| s.key == StarterKey::Screen),
        "and the screen"
    );
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(StarterKey::Twist)).unwrap();
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase()), Some("cablemark".into()), "Cable mark runs");
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(ecad_canvas::geom::Vec2::new(152.5, 160.0))).unwrap();
    h.run_steps(2);
    assert_eq!(marks(&mut h, k), 1, "one click, one mark");
    h.state_mut().cad.session.cancel();
    // Erasing the mark takes only the mark: the cable and its cores stay.
    let cores = doc(&mut h).cables()[&k].cores.clone();
    let item =
        doc(&mut h).representations_of(ecad_model::Subject::Cable(k)).find(|(_, r)| r.role == Role::CableMark).map(|(_, r)| r.items[0]).unwrap();
    let p = h.state_mut().project().unwrap().clone();
    let handle = p.read(&mut h.state_mut().cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().expect("the mark is drawn");
    h.state_mut().cad.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    h.run_steps(2);
    assert_eq!(marks(&mut h, k), 0, "the mark is gone");
    assert_eq!(doc(&mut h).cables()[&k].cores, cores, "the cable keeps its cores");
}

/// The screens of one cable's pairs are joined by a line at each end, and a drain line stands out from the outer oval
/// and runs along the cable to the other end; the ovals themselves stay one per pair.
#[test]
fn the_screens_of_one_cables_pairs_are_joined_and_drain_along_the_cable() {
    let (_tmp, mut h, _) = demo("cable-marks-joined");
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let xs = [150.0, 155.0, 165.0, 170.0];
    let pts: Vec<(f64, f64)> = xs.iter().flat_map(|x| [(*x, 150.0), (*x, 175.0)]).collect();
    crate::common::points_at(h.state_mut(), &pts);
    let before: Vec<WireId> = doc(&mut h).wires().keys().copied().collect();
    for x in xs {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},150],[{x},175]]}}"#));
    }
    let new: Vec<String> = doc(&mut h).wires().keys().filter(|w| !before.contains(w)).map(|w| w.hex()).collect();
    let cables_before: Vec<CableId> = doc(&mut h).cables().keys().copied().collect();
    h.state_mut().cad.run("cableadd", json!({"wires": new})).unwrap();
    let k = doc(&mut h).cables().keys().find(|c| !cables_before.contains(c)).copied().unwrap();
    h.state_mut().cad.run("cableview", json!({"cable": k.hex(), "view": "text"})).unwrap();
    for y in [170.0, 155.0] {
        for x in [152.5, 167.5] {
            h.state_mut().cad.run("cablemark", json!({"cable": k.hex(), "symbol": "screen", "at": [x, y]})).unwrap();
        }
    }
    h.run_steps(3);
    assert!(drawn_through(&mut h, page, Pt::new(160.0, 170.0)), "the two ovals at one end are joined by a line");
    assert!(drawn_through(&mut h, page, Pt::new(160.0, 155.0)), "and at the other end");
    assert!(
        drawn_through(&mut h, page, Pt::new(143.5, 162.5)) || drawn_through(&mut h, page, Pt::new(143.5, 163.0)),
        "the drain runs along the cable"
    );
}
