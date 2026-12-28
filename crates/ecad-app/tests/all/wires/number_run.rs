//! Number wires on the demo (docs/user/wires.md, "Wire numbers").

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::commands::actions;
use ecad_app::commands::ribbon::Run;
use ecad_app::shell::Workspace;
use ecad_electrical::wires::commands::wires::wires_on;
use ecad_model::{PageId, WireId};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

pub(super) fn run(h: &mut H, id: &str, p: Value) -> Value {
    let v = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(3);
    v
}

/// The demo's page 1 on Draw, numbered by a run only, with no number on any wire.
fn ready(h: &mut H) -> PageId {
    run(h, "setdefault", json!({"key": "wiring.number_auto", "level": "project", "value": "no"}));
    run(h, "renumberwires", json!({"take_off": true, "clear_fixed": true}));
    let page = doc(h).page_order()[0];
    h.state_mut().choose_workspace(Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(5);
    page
}

pub(super) fn pointer(h: &mut H, at: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

pub(super) fn click(h: &mut H, at: Pos2, button: PointerButton) {
    pointer(h, at, button, true);
    pointer(h, at, button, false);
    h.run_steps(4);
}

/// Right-click the page at `at`, then rest on the wheel's Edit number so its list opens.
fn wheel(h: &mut H, at: Pos2) {
    click(h, at, PointerButton::Secondary);
    let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).expect("a wheel");
    assert!(h.query_by_label("Edit number").is_some(), "no Edit number on {:?}", h.state().wheel_target());
    let slot = h.get_all_by_label("Edit number").map(|n| n.rect().center()).find(|p| (*p - c).length() < 200.0).expect("Edit number");
    h.event(Event::PointerMoved(slot));
    h.run_steps(3);
}

/// The number each wire shows, and whether it is fixed.
fn shown(h: &mut H) -> BTreeMap<WireId, Option<(String, bool)>> {
    let d = doc(h);
    d.wires().iter().map(|(w, x)| (*w, x.number_text().map(|n| (n.to_string(), x.number_fixed())))).collect()
}

/// The wires `a` and `b` show a different number on, or fix differently.
fn changed(a: &BTreeMap<WireId, Option<(String, bool)>>, b: &BTreeMap<WireId, Option<(String, bool)>>) -> BTreeSet<WireId> {
    a.iter().filter(|(w, n)| b.get(*w) != Some(n)).map(|(w, _)| *w).collect()
}

/// Whether the potential of `w` is numbered: one that is not, such as PE, gives its wires its name, which comes back when it is
/// taken off.
fn numbered(d: &ecad_model::Document, w: &WireId) -> bool {
    let net = d.connectivity().net(d.connectivity().net_of_conductor(*w).unwrap()).unwrap();
    ecad_model::connectivity::wiring::net_potential(d, net).numbered
}

/// Pick everything drawn of `wires` on the page shown.
pub(super) fn pick(h: &mut H, wires: &[WireId]) {
    let page = h.state().panel.active.unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let of = |w: &WireId| ecad_electrical::checks::Object::Wire(*w);
    let handles = p.read(&mut t.cad.session, |p, _| wires.iter().flat_map(|w| ecad_engine::checks::handles_of(p, page, of(w))).collect()).unwrap();
    t.cad.session.set_selection(handles);
    h.run_steps(3);
}

/// Start what the ribbon's button for action `id` starts.
pub(super) fn press(h: &mut H, id: &'static str) {
    h.state_mut().ribbon_run(Run::Action(id));
    h.run_steps(4);
}

/// What the bottom bar said last.
pub(super) fn said(h: &H, words: &str) {
    assert!(h.query_all_by_label_contains(words).next().is_some(), "the bottom bar says {words:?}");
}

/// One press numbers the wires picked, else every wire of the project; one undo takes a whole run back.
#[test]
fn number_wires_takes_the_wires_picked_or_the_project() {
    let (_t, mut h, _) = demo("number-run");
    h.set_size(vec2(1920.0, 1080.0));
    let page = ready(&mut h);
    let none = shown(&mut h);
    let on_page = wires_on(&doc(&mut h), page);
    let d = doc(&mut h);
    let one = *on_page.iter().find(|w| numbered(&d, w)).unwrap();
    pick(&mut h, &[one]);
    let button = h.get_all_by_label("Number wires").map(|n| n.rect().center()).next().expect("on the ribbon at 1920");
    click(&mut h, button, PointerButton::Primary);
    let picked = shown(&mut h);
    let net = |d: &ecad_model::Document, w: WireId| d.connectivity().net_of_conductor(w);
    let done = changed(&none, &picked);
    assert!(done.contains(&one) && done.iter().all(|w| net(&d, *w) == net(&d, one)), "the wire picked, with those that show its number");
    said(&h, "Numbered ");
    click(&mut h, button, PointerButton::Primary);
    assert_eq!(shown(&mut h), picked);
    said(&h, "Nothing to number: the picked wires have their numbers.");

    h.state_mut().cad.session.set_selection(Vec::new());
    press(&mut h, "numbering.wires.page");
    let paged = shown(&mut h);
    let nets: BTreeSet<_> = on_page.iter().map(|w| net(&d, *w)).collect();
    let done = changed(&picked, &paged);
    assert!(!done.is_empty() && done.iter().all(|w| nets.contains(&net(&d, *w))), "the nets of this page only");
    click(&mut h, button, PointerButton::Primary);
    let all = shown(&mut h);
    assert!(changed(&paged, &all).iter().any(|w| !on_page.contains(w)), "then the rest of the project");
    click(&mut h, button, PointerButton::Primary);
    said(&h, "Nothing to number: every wire has its number.");
    h.state_mut().cad.session.undo().unwrap();
    h.run_steps(3);
    assert_eq!(shown(&mut h), paged, "a whole run is one step, and one that numbers nothing is none");
}

/// A number fixed stays through Renumber all; freed, it goes with the rest. Take numbers off leaves the fixed ones unless asked.
#[test]
fn a_fixed_number_is_kept_until_it_is_freed_or_asked_for() {
    let (_t, mut h, _) = demo("number-fix");
    let page = ready(&mut h);
    press(&mut h, "wire.fix");
    said(&h, "Pick the wires first.");
    press(&mut h, "numbering.wires.unnumbered");
    let d = doc(&mut h);
    // The demo's wires have other IDs each time, so the first may be any of them.
    let one = wires_on(&d, page).into_iter().find(|w| numbered(&d, w)).unwrap();
    let before = shown(&mut h);
    pick(&mut h, &[one]);
    press(&mut h, "wire.fix");
    let fixed = shown(&mut h);
    said(&h, "Fixed 1 number.");
    assert_eq!(fixed[&one].clone().unwrap(), (before[&one].clone().unwrap().0, true), "the same number, fixed");
    press(&mut h, "wire.free");
    assert_eq!(shown(&mut h), before);
    press(&mut h, "wire.fix");

    press(&mut h, "numbering.wires.takeoff");
    assert!(h.state().dialogs.take_off.is_some() && shown(&mut h) == fixed, "it asks first");
    h.get_by_label("Whole project").click();
    h.run_steps(3);
    h.get_all_by_label_contains("Take ").last().unwrap().click();
    h.run_steps(4);
    let left = shown(&mut h);
    assert!(left[&one].as_ref().is_some_and(|n| n.1), "the fixed one stays");
    let net = |d: &ecad_model::Document, w: WireId| d.connectivity().net_of_conductor(w);
    let d = doc(&mut h);
    assert!(left.iter().any(|(w, n)| n.is_none() && fixed[w].is_some() && net(&d, *w) != net(&d, one)));
    press(&mut h, "numbering.wires.takeoff");
    h.get_by_label("Whole project").click();
    h.run_steps(3);
    h.get_by_label_contains("Fixed ones too").click();
    h.run_steps(4);
    assert!(shown(&mut h)[&one].is_none());

    run(&mut h, "setdefault", json!({"key": "wiring.number_auto", "level": "project", "value": "yes"}));
    press(&mut h, "numbering.wires.takeoff");
    assert!(h.state().dialogs.take_off.is_none());
    said(&h, "This project numbers wires as they are drawn");
}

/// A right-click on a wire's number has what its wire has: Edit number asks for that wire's number at once, and the list beside it
/// has Fix or Free, whichever the number is not.
#[test]
fn a_number_is_edited_and_fixed_from_its_own_wheel() {
    let (_t, mut h, _) = demo("number-wheel");
    let page = ready(&mut h);
    press(&mut h, "numbering.wires.unnumbered");
    let d = doc(&mut h);
    let l = ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().next().unwrap();
    let Some(ecad_model::Subject::Route(r)) = d.representations().get(&l.rep).map(|r| r.subject) else { panic!("a line") };
    let wire = ecad_electrical::wires::routes::wire_of_route(&d, r).unwrap();
    run(&mut h, "zoom", json!({"mode": "window", "p1": [l.at.x - 60.0, l.at.y - 35.0], "p2": [l.at.x + 60.0, l.at.y + 35.0]}));
    let (a, b) = ecad_electrical::wires::labels::label_box(&l);
    let at = screen(&h, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let rows = |h: &H| {
        let w = h.state().shell.tools.wheel.as_ref().unwrap();
        let i = w.slots.iter().position(|a| a.is_some_and(|a| a.label == "Edit number")).unwrap();
        w.also[i].iter().map(|a| a.label).collect::<Vec<_>>()
    };
    wheel(&mut h, at);
    assert_eq!(rows(&h), ["Fix number"]);
    let row = h.get_all_by_label("Fix number").last().unwrap().rect().center();
    click(&mut h, row, PointerButton::Primary);
    assert!(shown(&mut h)[&wire].as_ref().unwrap().1, "fixed");
    wheel(&mut h, at);
    assert_eq!(rows(&h), ["Free number"]);
    let slot = h.state().shell.tools.wheel.as_ref().unwrap().widget.center - vec2(0.0, 60.0);
    click(&mut h, slot, PointerButton::Primary);
    h.state_mut().cad.session.cmdline("905").unwrap();
    h.run_steps(3);
    assert_eq!(shown(&mut h)[&wire], Some(("905".into(), true)));
}

/// The words other programs use find Number wires.
#[test]
fn the_search_finds_number_wires_by_other_words() {
    for words in ["number wires", "wire tag", "assign", "update", "insert wire numbers"] {
        let found: Vec<&str> = actions::search(words, 20).iter().map(|a| a.id).collect();
        assert!(found.contains(&"numbering.wires.unnumbered"), "{words}: {found:?}");
    }
}

/// The pictures, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_a_numbering_run() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(3);
    let shot = |h: &H, name: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));
    let page = ready(&mut h);
    shot(&h, "1-page-before.png");
    let number = h.get_all_by_label("Number wires").map(|n| n.rect().center()).next().expect("on the ribbon");
    click(&mut h, number, PointerButton::Secondary);
    shot(&h, "2-ribbon-list.png");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    click(&mut h, number, PointerButton::Primary);
    h.run_steps(5);
    shot(&h, "3-page-after.png");
    let d = doc(&mut h);
    let l = ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().next().unwrap();
    run(&mut h, "zoom", json!({"mode": "window", "p1": [l.at.x - 60.0, l.at.y - 35.0], "p2": [l.at.x + 60.0, l.at.y + 35.0]}));
    let (a, b) = ecad_electrical::wires::labels::label_box(&l);
    let at = screen(&h, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    wheel(&mut h, at);
    shot(&h, "4-wheel-on-number.png");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    let Some(ecad_model::Subject::Route(r)) = d.representations().get(&l.rep).map(|r| r.subject) else { panic!("a line") };
    let leg = d.routes()[&r].points.clone();
    // On the straight its number stands on, 25 mm from the number towards the farther end, or halfway on a short one.
    let on = |p: ecad_model::Pt, q: ecad_model::Pt| {
        let k = ((l.at.x - p.x) * (q.x - p.x) + (l.at.y - p.y) * (q.y - p.y)) / p.dist(q).powi(2);
        let near = |k: f64| ecad_model::Pt::new(p.x + (q.x - p.x) * k, p.y + (q.y - p.y) * k);
        let k = k.clamp(0.0, 1.0);
        let step = 25.0 / p.dist(q);
        (near(k).dist(l.at), near(if k < 0.5 { k + step.min((1.0 - k) / 2.0) } else { k - step.min(k / 2.0) }))
    };
    let (_, wire) = leg.windows(2).map(|s| on(s[0], s[1])).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
    let at = screen(&h, wire.x, wire.y);
    wheel(&mut h, at);
    shot(&h, "5-wheel-on-wire.png");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    h.state_mut().start_tool(actions::find("numbering.wires.takeoff").unwrap());
    h.run_steps(5);
    shot(&h, "6-take-off.png");
    h.state_mut().dialogs.take_off = None;
    h.state_mut().choose_workspace(Workspace::Wiring);
    h.run_steps(5);
    shot(&h, "7-wiring.png");
}
