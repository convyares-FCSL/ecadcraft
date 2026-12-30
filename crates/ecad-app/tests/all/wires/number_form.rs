//! A wire's number above its wire or inline, on the demo (docs/user/wires.md, "Label form").

use std::collections::BTreeSet;

use ecad_app::commands::actions::Slot;
use ecad_electrical::wires::labels::{LabelShape, WireLabel, label_box};
use ecad_model::{PageId, Pt, RouteId, Subject, WireId};
use eframe::egui::{Key, PointerButton, Pos2, vec2};
use serde_json::json;

use super::number_run::{click, pick, press, run, said};
use crate::canvas::mouse::{Deltas, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn labels(h: &mut H, page: PageId) -> Vec<WireLabel> {
    ecad_engine::wires::draw::labels_on_page(&doc(h), page)
}

fn named(all: &[WireLabel], number: &str) -> WireLabel {
    all.iter().find(|l| l.text.starts_with(number)).unwrap().clone()
}

fn line(h: &mut H, l: &WireLabel) -> RouteId {
    match doc(h).representations()[&l.rep].subject {
        Subject::Route(r) => r,
        _ => panic!("a line"),
    }
}

/// Shows the page round `l`.
fn see(h: &mut H, l: &WireLabel) {
    run(h, "zoom", json!({"mode": "window", "p1": [l.at.x - 90.0, l.at.y - 50.0], "p2": [l.at.x + 90.0, l.at.y + 50.0]}));
}

/// The middle of number `l` on the screen, and a point of its line well away from it.
fn places(h: &mut H, l: &WireLabel) -> (Pos2, Pos2) {
    let (a, b) = label_box(l);
    let r = line(h, l);
    let d = doc(h);
    let (p, q, _) = d.routes()[&r].legs().into_iter().max_by(|x, y| x.0.dist(x.1).total_cmp(&y.0.dist(y.1))).unwrap();
    let on = |t: f64| ecad_model::Pt::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
    let far = [0.2, 0.35, 0.65, 0.8].map(on).into_iter().max_by(|x, y| x.dist(l.at).total_cmp(&y.dist(l.at))).unwrap();
    (screen(h, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0), screen(h, far.x, far.y))
}

/// The label of the slot on the left of the wheel open, or of another.
fn slot(h: &H, s: Slot) -> Option<&'static str> {
    h.state().shell.tools.wheel.as_ref().unwrap().slots[s.index()].map(|a| a.label)
}

fn is_inline(l: &WireLabel) -> bool {
    matches!(l.shape, LabelShape::Inline(_))
}

/// One click on the left of a wire's wheel puts its number inline, the next above again; the slot says which it will be. Only
/// that number changes, in one step of undo, and turned back it follows the setting as before.
#[test]
fn a_wires_number_is_turned_over_from_its_wheel() {
    let (_t, mut h, _) = demo("number-form");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    let before = doc(&mut h);
    let all = labels(&mut h, page);
    let l = named(&all, "L1-04");
    let r = line(&mut h, &l);
    see(&mut h, &l);
    let (_, wire) = places(&mut h, &l);
    let left = |h: &H| h.state().shell.tools.wheel.as_ref().unwrap().widget.center - vec2(60.0, 0.0);
    click(&mut h, wire, PointerButton::Secondary);
    assert_eq!(slot(&h, Slot::Left), Some("Inline"));
    let at = left(&h);
    click(&mut h, at, PointerButton::Primary);
    said(&h, "1 number inline.");
    let now = labels(&mut h, page);
    let turned: Vec<_> = now.iter().filter(|x| is_inline(x)).map(|x| x.rep).collect();
    assert_eq!(turned, [l.rep], "that number alone");
    // The number itself offers the same.
    let it = now.iter().find(|x| x.rep == l.rep).unwrap().clone();
    let (on, _) = places(&mut h, &it);
    click(&mut h, on, PointerButton::Secondary);
    assert_eq!(slot(&h, Slot::TopRight), Some("Above"));
    h.key_press(Key::Escape);
    h.run_steps(3);
    h.state_mut().cad.session.undo().unwrap();
    h.run_steps(3);
    assert_eq!(doc(&mut h).routes(), before.routes(), "one step");
    h.state_mut().cad.session.redo().unwrap();
    h.run_steps(3);
    let (_, wire) = places(&mut h, &it);
    click(&mut h, wire, PointerButton::Secondary);
    assert_eq!(slot(&h, Slot::Left), Some("Above"));
    let at = left(&h);
    click(&mut h, at, PointerButton::Primary);
    assert_eq!(doc(&mut h).routes()[&r].label_form, None, "as the setting has it: nothing of its own is kept");
}

/// All the wires picked change at once, whatever each was; the line's own choice wins over the project's, and As the setting
/// takes it away.
#[test]
fn the_numbers_picked_change_together_and_win_over_the_setting() {
    let (_t, mut h, _) = demo("number-forms");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    press(&mut h, "wire.turnnumber");
    said(&h, "Pick the wires first.");
    let all = labels(&mut h, page);
    let some: Vec<WireId> = all.iter().take(3).map(|l| l.conductor).collect();
    pick(&mut h, &some[..1]);
    press(&mut h, "wire.inline");
    pick(&mut h, &some);
    press(&mut h, "wire.turnnumber");
    let inline = |h: &mut H| labels(h, page).iter().filter(|l| is_inline(l)).map(|l| l.conductor).collect::<BTreeSet<_>>();
    assert_eq!(inline(&mut h), some.iter().copied().collect(), "one inline and two above: all inline");
    pick(&mut h, &some);
    press(&mut h, "wire.turnnumber");
    assert!(inline(&mut h).is_empty(), "then all above");
    run(&mut h, "setdefault", json!({"key": "wiring.label_form", "value": "inline"}));
    pick(&mut h, &some[..1]);
    press(&mut h, "wire.above");
    assert!(!inline(&mut h).contains(&some[0]) && inline(&mut h).len() + 1 == labels(&mut h, page).len());
    press(&mut h, "wire.formassetting");
    assert_eq!(inline(&mut h).len(), labels(&mut h, page).len());
}

/// A wire whose number is shown on another line of its net turns that number over.
#[test]
fn a_wire_without_the_number_turns_the_one_of_its_net() {
    let (_t, mut h, _) = demo("number-form-net");
    let d = doc(&mut h);
    let net = |w: &WireId| d.connectivity().net_of_conductor(*w);
    let found = d.page_order().iter().find_map(|page| {
        let shown = ecad_engine::wires::draw::labels_on_page(&d, *page);
        let bare = ecad_electrical::wires::commands::wires::wires_on(&d, *page).into_iter().find_map(|w| {
            let l = shown.iter().find(|l| net(&l.conductor) == net(&w) && l.conductor != w)?;
            (!shown.iter().any(|l| l.conductor == w)).then_some((w, l.rep))
        })?;
        Some((*page, bare))
    });
    let (page, (wire, rep)) = found.expect("a net with two wires and one number");
    let done = run(&mut h, "wirelabelform", json!({"wires": [wire], "form": "inline", "page": page}));
    assert_eq!(done["changed"], 1);
    assert!(labels(&mut h, page).iter().find(|l| l.rep == rep).is_some_and(is_inline));
}

/// One number of three wires 5 mm apart turned inline stands on the free straight between the arrow and the terminal, its size
/// and colour with it; only a number in its way moves, and no other.
#[test]
fn a_number_turned_inline_stands_clear() {
    let (_t, mut h, _) = demo("number-form-clear");
    // Three arrows close together over a breaker, and their partners on another page: each a net of its own.
    let xs = [320.0, 325.0, 330.0];
    let pages = [doc(&mut h).page_order()[0], doc(&mut h).page_order()[1]];
    for (page, tag) in pages.into_iter().zip(["Q91", "Q92"]) {
        h.state_mut().show_page(page).unwrap();
        run(&mut h, "place", json!({"symbol": "mpcb3", "at": [325, 240], "tag": tag}));
        for (x, name) in xs.into_iter().zip(["T1", "T2", "T3"]) {
            run(&mut h, "place", json!({"symbol": "continuation", "at": [x, 270], "rotation": 180, "name": name}));
            let line = run(&mut h, "wire", json!({"points": [[x, 270], [x, 250]]}));
            if !line["wire"].is_null() {
                run(&mut h, "setprop", json!({"wires": [line["wire"]], "key": "size", "value": "2.5"}));
                run(&mut h, "setprop", json!({"wires": [line["wire"]], "key": "colours", "value": "BN"}));
                run(&mut h, "wirenumber", json!({"wire": line["wire"], "value": format!("{name}-01")}));
            }
        }
    }
    let page = pages[1];
    let before = labels(&mut h, page);
    let mut three: Vec<WireLabel> = before.iter().filter(|l| l.at.x > 300.0).cloned().collect();
    three.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    assert_eq!(three.len(), 3);
    assert!(three.iter().all(|l| l.text.starts_with('T') && l.text.contains("2.5") && l.text.contains("BN")), "{three:?}");
    let meets = |a: (Pt, Pt), b: (Pt, Pt)| a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y;
    for l in &three {
        let number = l.text.as_str();
        run(&mut h, "wirelabelform", json!({"wires": [l.conductor], "form": "inline", "page": page}));
        let d = doc(&mut h);
        let now = labels(&mut h, page);
        let it = now.iter().find(|x| x.rep == l.rep).unwrap();
        assert!(is_inline(it));
        for x in now.iter().filter(|x| x.rep != it.rep) {
            assert!(!meets(label_box(it), label_box(x)), "{number} is clear of {}", x.text);
        }
        let points = &it.route(&d).unwrap().points;
        let (lo, hi) = points.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p.y), hi.max(p.y)));
        assert!(label_box(it).0.y > lo && label_box(it).1.y < hi, "{number}: between the arrow, where the line starts, and the terminal");
        for x in now.iter().filter(|x| three.iter().any(|l| l.rep == x.rep)) {
            assert!(label_box(x).0.y > lo, "{number}: {} is not beside the breaker", x.text);
        }
        for (x, was) in now.iter().filter(|x| !is_inline(x)).filter_map(|x| Some((x, before.iter().find(|p| p.rep == x.rep && p.which == x.which)?)))
        {
            let in_the_way = meets(label_box(it), label_box(was));
            assert_eq!(x.at.dist(was.at) > 1e-6, in_the_way, "{number}: {} moves when it is in the way, and only then", x.text);
        }
        run(&mut h, "wirelabelform", json!({"wires": [l.conductor], "form": "setting", "page": page}));
    }
}

/// The pictures, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_number_turned_inline() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(3);
    let shot = |h: &H, name: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    let all = labels(&mut h, page);
    let l = named(&all, "L1-04");
    see(&mut h, &l);
    let (_, wire) = places(&mut h, &l);
    click(&mut h, wire, PointerButton::Secondary);
    shot(&h, "1-wheel-on-wire.png");
    let left = h.state().shell.tools.wheel.as_ref().unwrap().widget.center - vec2(60.0, 0.0);
    click(&mut h, left, PointerButton::Primary);
    shot(&h, "2-inline.png");
    let now = labels(&mut h, page).into_iter().find(|x| x.rep == l.rep).unwrap();
    let on = places(&mut h, &now).0;
    click(&mut h, on, PointerButton::Secondary);
    shot(&h, "3-wheel-on-number.png");
    h.key_press(Key::Escape);
    h.run_steps(3);
    let wires: Vec<WireId> = all.iter().map(|l| l.conductor).collect();
    pick(&mut h, &wires);
    click(&mut h, wire, PointerButton::Secondary);
    shot(&h, "4-wheel-on-several.png");
    h.key_press(Key::Escape);
    h.run_steps(3);
    press(&mut h, "wire.turnnumber");
    h.state_mut().cad.session.set_selection(Vec::new());
    run(&mut h, "zoom", json!({"mode": "extents"}));
    shot(&h, "5-all-inline.png");
}

/// Pictures of inline numbers on wires of two colours, on the screen, in a PDF and in a DXF. Nothing is written unless
/// `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn pictures_of_inline_numbers_on_wires_of_two_colours() {
    let Some(to) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas = crate::pages::project_panel::Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let mut run = |cmd: &str, params: serde_json::Value| {
        let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        h.run_steps(2);
        v
    };
    let page = run("newpage", json!({"title": "Two colours", "number": "300"}))["page"].as_str().and_then(ecad_model::PageId::parse).unwrap();
    run("openpage", json!({"page": page.hex()}));
    for (y, colours, number) in [(180.0, "GNYE", "PE-91"), (160.0, "BUWH", "24V-94"), (140.0, "BK", "907")] {
        for x in [60.0, 160.0] {
            run("place", json!({"symbol": "terminal_block", "at": [x, y]}));
        }
        let w = run("wire", json!({"points": [[60, y], [160, y]]}))["wire"].as_str().unwrap().to_string();
        run("setprop", json!({"wire": w, "key": "colours", "value": colours}));
        run("wirenumber", json!({"wire": w, "value": number}));
        run("wirelabelform", json!({"wires": [w], "form": "inline"}));
    }
    run("zoom", json!({"mode": "window", "p1": [50, 125], "p2": [175, 195]}));
    let _ = crate::pages::project_panel::take(&h, &deltas, "two-colours-screen.png");
    for (name, colour) in [("colour", "colour"), ("black", "mono")] {
        let pdf = json!({"path": to.join(format!("two-colours-{name}.pdf")), "scope": {"pages": "300"}, "colour": colour});
        h.state_mut().cad.run("printbook", pdf).unwrap();
    }
    h.state_mut().cad.run("exportdxf", json!({"scope": {"pages": "300"}, "folder": to.join("dxf"), "colour": "colour"})).unwrap();
}
