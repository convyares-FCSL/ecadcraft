//! Align on the demo: the tag to line up with, then the others, by clicks, by a box, from the wheel and with several selected.

use ecad_canvas::Input;
use ecad_canvas::doc::Handle;
use ecad_electrical::wires::labels::{WireLabel, label_box};
use ecad_model::{PageId, Pt, WireId};
use eframe::egui::{Key, PointerButton, Pos2, vec2};
use serde_json::json;

use super::number_run::{click, pick, press, run};
use crate::canvas::mouse::{Deltas, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn labels(h: &mut H, page: PageId) -> Vec<WireLabel> {
    ecad_engine::wires::draw::labels_on_page(&doc(h), page)
}

/// The numbers of the three wires from the breaker down to the contactor, on page 2; the first moved down its wire, below the middle and whole
/// beside it, where the others have room too.
fn three(h: &mut H) -> (PageId, [WireLabel; 3]) {
    let page = doc(h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    let find = |h: &mut H| ["L1-04", "L2-03", "L3-03"].map(|n| labels(h, page).into_iter().find(|l| l.text.starts_with(n)).unwrap());
    let l = find(h);
    let points = l[0].route(&doc(h)).unwrap().points.clone();
    let down = points.iter().map(|p| p.y).sum::<f64>() / points.len() as f64 - 4.0;
    run(h, "textplace", json!({"kind": "wire_label", "representation": l[0].rep, "at": [l[0].at.x, down]}));
    let l = find(h);
    run(h, "zoom", json!({"mode": "window", "p1": [l[1].at.x - 80.0, l[1].at.y - 45.0], "p2": [l[1].at.x + 80.0, l[1].at.y + 45.0]}));
    (page, l)
}

fn on(h: &mut H, l: &WireLabel) -> Pos2 {
    let (a, b) = label_box(l);
    screen(h, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0)
}

fn low(h: &mut H, page: PageId, l: &WireLabel) -> f64 {
    let now = labels(h, page).into_iter().find(|x| x.rep == l.rep).unwrap();
    label_box(&now).0.y
}

/// What the command said last.
fn said(h: &H, words: &str) {
    assert_eq!(h.state().cad.session.log.last().map(String::as_str), Some(words));
}

fn is_running(h: &H) -> bool {
    h.state().cad.session.running.is_some()
}

#[test]
fn numbers_clicked_one_after_the_other_line_up_at_enter() {
    let (_t, mut h, _) = demo("align-clicks");
    let (page, l) = three(&mut h);
    let to = low(&mut h, page, &l[0]);
    let before = doc(&mut h);
    press(&mut h, "text.aligntool");
    for x in &l {
        let at = on(&mut h, x);
        click(&mut h, at, PointerButton::Primary);
    }
    assert_eq!(doc(&mut h).routes(), before.routes(), "shown, not set yet");
    h.key_press(Key::Enter);
    h.run_steps(3);
    said(&h, "2 tags lined up.");
    assert!(!is_running(&h));
    assert!(l.iter().all(|x| (low(&mut h, page, x) - to).abs() < 1e-6));
    h.state_mut().cad.session.undo().unwrap();
    h.run_steps(3);
    assert_eq!(doc(&mut h).routes(), before.routes(), "one step");
    // Esc leaves them where they are.
    press(&mut h, "text.aligntool");
    for x in &l {
        let at = on(&mut h, x);
        click(&mut h, at, PointerButton::Primary);
    }
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!is_running(&h));
    assert_eq!(doc(&mut h).routes(), before.routes());
}

/// Opened on a number, the wheel's Align has that one first; a box then takes the numbers of the wires in it, not the
/// devices' tags.
#[test]
fn a_box_after_the_wheel_takes_the_numbers_of_the_wires_in_it() {
    let (_t, mut h, _) = demo("align-box");
    let (page, l) = three(&mut h);
    let to = low(&mut h, page, &l[0]);
    let at = on(&mut h, &l[0]);
    click(&mut h, at, PointerButton::Secondary);
    let c = h.state().shell.tools.wheel.as_ref().unwrap().widget.center;
    click(&mut h, c + vec2(-44.0, -44.0), PointerButton::Primary);
    assert!(is_running(&h), "Align runs");
    assert_eq!(h.state().shell.tools.intent.refusal, None, "the number clicked is the first");
    let (d, tags) = (doc(&mut h), doc(&mut h).representations().clone());
    // A box over the breaker and the wires under it.
    let handles: Vec<Handle> = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let of = |x: &WireLabel| ecad_electrical::checks::Object::Wire(x.conductor);
        let mut v: Vec<Handle> =
            p.read(&mut t.cad.session, |p, _| l.iter().flat_map(|x| ecad_engine::checks::handles_of(p, page, of(x))).collect()).unwrap();
        let symbols = d.representations_on(page).filter_map(|(_, r)| if let ecad_model::Subject::Device(c) = r.subject { Some(c) } else { None });
        for c in symbols {
            v.extend(
                p.read(&mut t.cad.session, |p, _| ecad_engine::checks::handles_of(p, page, ecad_electrical::checks::Object::Device(c))).unwrap(),
            );
        }
        v
    };
    h.state_mut().cad.session.input(Input::Pick(handles)).unwrap();
    h.key_press(Key::Enter);
    h.run_steps(3);
    said(&h, "2 tags lined up.");
    assert!(l.iter().all(|x| (low(&mut h, page, x) - to).abs() < 1e-6));
    assert_eq!(doc(&mut h).representations(), &tags, "no device's tag moved");
}

/// With the wires selected first, Align asks only which one to line up with.
#[test]
fn several_selected_ask_only_for_the_first() {
    let (_t, mut h, _) = demo("align-selected");
    let (page, l) = three(&mut h);
    let to = low(&mut h, page, &l[0]);
    let wires: Vec<WireId> = l.iter().map(|x| x.conductor).collect();
    pick(&mut h, &wires);
    press(&mut h, "text.aligntool");
    let asks = h.state_mut().cad.session.current_prompt().unwrap().message;
    assert_eq!(asks, "Select which of them to line up with");
    let at = on(&mut h, &l[0]);
    click(&mut h, at, PointerButton::Primary);
    assert!(!is_running(&h), "that click sets them");
    said(&h, "2 tags lined up.");
    assert!(l.iter().all(|x| (low(&mut h, page, x) - to).abs() < 1e-6));
}

/// The pictures, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_tags_lined_up() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(3);
    let shot = |h: &H, name: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));
    let (page, l) = three(&mut h);
    let at = on(&mut h, &l[0]);
    click(&mut h, at, PointerButton::Secondary);
    shot(&h, "1-wheel-on-number.png");
    let c = h.state().shell.tools.wheel.as_ref().unwrap().widget.center;
    click(&mut h, c + vec2(-44.0, -44.0), PointerButton::Primary);
    for x in &l[1..] {
        let at = on(&mut h, x);
        click(&mut h, at, PointerButton::Primary);
    }
    shot(&h, "2-before-enter.png");
    h.key_press(Key::Enter);
    h.run_steps(3);
    shot(&h, "3-lined-up.png");
    // Every device's tag on the page, to the breaker's.
    let d = doc(&mut h);
    let tags: Vec<Pt> = ecad_engine::devices::draw::texts_on_page(&d, page)
        .into_iter()
        .filter(|t| t.of == ecad_electrical::devices::texts::TextOf::Tag)
        .map(|t| t.at)
        .collect();
    run(&mut h, "zoom", json!({"mode": "extents"}));
    press(&mut h, "text.aligntool");
    for p in tags {
        let r = ecad_canvas::geom::Vec2::new(p.x - 1.0, p.y + 1.0);
        let _ = h.state_mut().cad.session.input(Input::Point(r));
    }
    h.run_steps(3);
    shot(&h, "4-device-tags.png");
}
