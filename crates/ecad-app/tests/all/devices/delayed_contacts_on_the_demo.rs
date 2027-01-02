//! The delayed contacts of a timer on the demo, as a person places and changes them: from the device's own list, with the choice of what the
//! timer does where nothing says it, and by **Timer function** and **Timer time** in Device properties.
//! Follows "Say what contacts a device has" in `docs/user/references.md` and "A timer" in `docs/user/simulation.md`.

use super::contact_from_list_on_the_demo::{row, shown};
use super::place_from_list_on_the_demo::{click, contacts, drawn, empty_page, named};
use crate::canvas::mouse::{Deltas, doc, head, prompt, screen};
use crate::common::save_both;
use crate::pages::project_panel::shots;
use crate::plc::counts_on_the_demo::H;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

/// A copy of -K01 (-K12) with its coil on an empty page and `offer` as its contacts, its Device card open.
fn relay(deltas: &Deltas, offer: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let k01 = named(&doc(&mut h), "-K01");
    h.state_mut().cad.run("ecadduplicate", json!({"device": k01.hex()})).unwrap();
    empty_page(&mut h);
    contacts(&mut h, "-K12", offer);
    h.state_mut().cad.run("place", json!({"device": "-K12", "symbol": "coil", "at": [60, 150]})).unwrap();
    shown(&mut h, "-K12");
    (tmp, h)
}

/// A delayed contact of the list while nothing says what the timer does: a click asks which symbol, and the one chosen is
/// drawn and says it, in one step. The next delayed contact is then drawn without asking.
#[test]
fn a_delayed_contact_asks_once_what_the_timer_does() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = relay(&deltas, "1NO+1NO delayed+1CO delayed");
    let r = row(&h, "27\u{2013}28").rect().center();
    let steps = head(&mut h);
    click(&mut h, r);
    assert!(h.state().cad.session.running.is_none(), "nothing is placed before the choice");
    save_both(&mut h, &deltas, "asks");
    let choice = |h: &H, name: &str| {
        let is = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with(name) && l.ends_with("27/28"));
        h.query_all_by_role(eframe::egui::accesskit::Role::Button).find(is).map(|n| n.rect().center())
    };
    assert!(choice(&h, "NC contact").is_none());
    let off = choice(&h, "NO contact, off-delay").expect("the off-delay contact is offered");
    click(&mut h, off);
    assert!(prompt(&h).contains("joins -K12 as 27/28"), "{}", prompt(&h));
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert!(drawn(&mut h, "-K12").contains(&("NO contact, off-delay".into(), vec!["27".into(), "28".into()])), "{:?}", drawn(&mut h, "-K12"));
    assert_eq!(head(&mut h), steps + 1, "the contact and what the timer does are one step");
    shown(&mut h, "-K12");
    let r = row(&h, "35\u{2013}36\u{2013}38").rect().center();
    click(&mut h, r);
    let p = screen(&h, 140.0, 150.0);
    click(&mut h, p);
    let names: Vec<String> = drawn(&mut h, "-K12").into_iter().map(|(name, _)| name).collect();
    assert!(names.contains(&"Change-over contact, off-delay".to_string()), "{names:?}");
}

/// The function and the time are rows of Device properties; another function draws the delayed contacts anew. The pictures are of the
/// panel, and of the page as it is printed.
#[test]
fn a_timers_function_and_time_are_in_device_properties() {
    let deltas: Deltas = std::sync::Arc::default();
    let (tmp, mut h) = relay(&deltas, "1NO+1NC delayed+1NO delayed+1CO delayed+1CO+1NO delayed");
    let set = |h: &mut H, key: &str, value: &str| {
        h.state_mut().cad.run("setprop", json!({"device": "-K12", "key": key, "value": value})).unwrap();
        h.run_steps(4);
    };
    set(&mut h, "timer.function", "on_delay");
    set(&mut h, "timer.time", "5 s");
    for (i, pin) in ["13/14", "25/26", "37/38", "45/46/48", "51/52/54"].into_iter().enumerate() {
        h.state_mut().cad.run("place", json!({"device": "-K12", "pin": pin, "at": [100 + 30 * i, 150]})).unwrap();
    }
    shown(&mut h, "-K12");
    h.state_mut().settings.inspector.folded.set_folded("rating", false, false);
    h.run_steps(6);
    for label in ["Timer function", "Timer time"] {
        assert!(h.query_all_by_label_contains(label).next().is_some(), "{label} is shown");
    }
    save_both(&mut h, &deltas, "properties");
    let print = |h: &mut H, name: &str| {
        let Some(dir) = shots() else { return };
        h.state_mut().cad.run("printbook", json!({"path": dir.join(name).to_string_lossy(), "replace": true})).unwrap();
    };
    // The coils there are, side by side, for the picture of the page.
    for (i, symbol) in
        ["coil", "coil_on_delay", "coil_off_delay", "coil_pulse", "coil_latching", "coil_ac", "coil_set", "coil_reset"].into_iter().enumerate()
    {
        h.state_mut().cad.run("place", json!({"symbol": symbol, "at": [100 + 30 * i, 240]})).unwrap();
    }
    print(&mut h, "on-delay.pdf");
    set(&mut h, "timer.function", "off_delay");
    let names: Vec<String> = drawn(&mut h, "-K12").into_iter().map(|(name, _)| name).collect();
    assert_eq!(names.iter().filter(|n| n.ends_with("off-delay")).count(), 3, "{names:?}");
    print(&mut h, "off-delay.pdf");
    drop(tmp);
}
