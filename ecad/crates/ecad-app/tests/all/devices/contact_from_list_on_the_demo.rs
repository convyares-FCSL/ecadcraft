//! Placing a contact from the device's own list in its panel on the demo: the contact picked is the one drawn, with its
//! numbers, by click, drag, keyboard and command. A drawn one goes to its symbol; one that cannot be placed says why.

use super::place_from_list_on_the_demo::{at, click, contacts, drawn, empty_page, named, origins, press, with_a_copy};
use crate::canvas::mouse::{doc, head, prompt, screen, type_enter};
use crate::shell::on_the_demo::{H, button, demo};
use ecad_app::shell::cards::Card;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

/// The Device card alone, showing `tag` by its first symbol.
pub(crate) fn shown(h: &mut H, tag: &str) {
    for c in [Card::Page, Card::Symbol, Card::Checks] {
        h.state_mut().shell.state.card_open.close(c);
    }
    for s in ["identity", "parts"] {
        h.state_mut().settings.inspector.folded.set_folded(s, false, true);
    }
    let d = doc(h);
    let rep = ecad_electrical::symbols::reps::goto(&d, named(&d, tag), None).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
}

/// -K02 with its coil drawn on an empty page and `offer` as its contacts, its Device card open.
fn a_coil(name: &str, offer: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = with_a_copy(name);
    contacts(&mut h, "-K02", offer);
    h.state_mut().cad.run("place", json!({"device": "-K02", "symbol": "coil", "at": [60, 150]})).unwrap();
    shown(&mut h, "-K02");
    (tmp, h)
}

/// The row of the contact with these pins (`41–42`).
fn row<'a>(h: &'a H, pins: &str) -> egui_kittest::Node<'a> {
    let is = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with(&format!("{pins} ")));
    h.query_all_by_role(eframe::egui::accesskit::Role::Button).find(is).unwrap_or_else(|| panic!("no row {pins}"))
}

fn numbers(h: &mut H, tag: &str) -> Vec<String> {
    let mut v: Vec<String> = drawn(h, tag).into_iter().map(|(_, l)| l.join("/")).collect();
    v.sort();
    v
}

#[test]
fn the_contact_picked_in_the_list_is_the_one_drawn() {
    let (_t, mut h) = a_coil("contact-click", "2NO+2NC");
    let steps = head(&mut h);
    let r = row(&h, "41\u{2013}42").rect().center();
    click(&mut h, r);
    assert!(prompt(&h).contains("joins -K02 as 41/42"), "{}", prompt(&h));
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert!(drawn(&mut h, "-K02").contains(&("NC contact".into(), vec!["41".into(), "42".into()])), "{:?}", drawn(&mut h, "-K02"));
    assert_eq!((numbers(&mut h, "-K02").len(), head(&mut h)), (2, steps + 1), "one contact, one step");
    assert!(h.state().cad.session.running.is_none(), "the tool ends");
    // The ones before it are still to draw, by their own numbers.
    shown(&mut h, "-K02");
    let r = row(&h, "31\u{2013}32").rect().center();
    click(&mut h, r);
    let p = screen(&h, 140.0, 150.0);
    click(&mut h, p);
    assert_eq!(numbers(&mut h, "-K02"), ["31/32", "41/42", "A1/A2"]);
}

#[test]
fn a_contact_is_dragged_from_the_list_or_placed_by_keyboard() {
    let (_t, mut h) = a_coil("contact-drag", "2NO+2NC");
    let r = row(&h, "23\u{2013}24").rect().center();
    let p = screen(&h, 100.0, 150.0);
    at(&mut h, r);
    press(&mut h, r, true);
    at(&mut h, r + eframe::egui::vec2(-30.0, 4.0));
    at(&mut h, p);
    press(&mut h, p, false);
    assert_eq!(numbers(&mut h, "-K02"), ["23/24", "A1/A2"]);
    shown(&mut h, "-K02");
    row(&h, "41\u{2013}42").focus();
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert!(prompt(&h).contains("as 41/42"), "{}", prompt(&h));
    type_enter(&mut h, "140,150");
    h.run_steps(4);
    assert_eq!(numbers(&mut h, "-K02"), ["23/24", "41/42", "A1/A2"]);
    assert!(origins(&mut h, "-K02").contains(&(140, 150)));
}

/// A contact already drawn is gone to, on its own page, and nothing is placed.
#[test]
fn a_drawn_contact_goes_to_its_symbol() {
    let (_t, mut h) = a_coil("contact-goto", "2NO+2NC");
    h.state_mut().cad.run("place", json!({"device": "-K02", "symbol": "no", "at": [100, 150]})).unwrap();
    let there = h.state().panel.active.unwrap();
    empty_page(&mut h);
    h.state_mut().cad.run("place", json!({"device": "-K02", "symbol": "nc", "at": [100, 150]})).unwrap();
    let d = doc(&mut h);
    let here = h.state().panel.active.unwrap();
    let nc = d.representations_on(here).next().unwrap().0;
    h.state_mut().goto_symbols(&[nc]).unwrap();
    h.run_steps(6);
    let steps = head(&mut h);
    let r = row(&h, "13\u{2013}14").rect().center();
    click(&mut h, r);
    h.run_steps(4);
    assert_eq!(h.state().panel.active, Some(there));
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), steps);
}

/// Main contacts are drawn together, whichever is picked; when too few are left for a symbol the row is greyed and
/// says so.
#[test]
fn a_main_contact_comes_with_its_symbol_or_says_why_not() {
    let (_t, mut h) = a_coil("contact-main", "3P+1NO");
    let r = row(&h, "3\u{2013}4").rect().center();
    click(&mut h, r);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(numbers(&mut h, "-K02"), ["1/2/3/4/5/6", "A1/A2"]);
    let (_t, mut h) = a_coil("contact-few", "2P+1NO");
    let steps = head(&mut h);
    let greyed = row(&h, "1\u{2013}2");
    assert!(greyed.accesskit_node().is_disabled());
    let r = greyed.rect().center();
    click(&mut h, r);
    h.run_steps(60);
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), steps);
    at(&mut h, r + eframe::egui::vec2(0.0, 200.0));
    at(&mut h, r);
    h.run_steps(60);
    assert!(h.query_all_by_label_contains("three or four together").count() > 0, "the reason is read on it");
}

/// A switch worked by hand has no coil to list its contacts under: its blocks are placed the same way, two of them
/// marked alike included.
#[test]
fn an_emergency_stops_second_block_is_placed_from_its_list() {
    let (_t, mut h, _) = demo("contact-estop");
    empty_page(&mut h);
    let r = h.state_mut().cad.run("place", json!({"symbol": "pbnc", "at": [60, 150], "contacts": "1/2 NC, 1/2 NC"})).unwrap();
    let tag = r["tag"].as_str().unwrap().to_string();
    shown(&mut h, &tag);
    let spare = h
        .query_all_by_role(eframe::egui::accesskit::Role::Button)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("1\u{2013}2 ") && l.contains("not used yet")));
    let r = spare.expect("the block not drawn yet").rect().center();
    click(&mut h, r);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(drawn(&mut h, &tag).len(), 2);
    let d = doc(&mut h);
    let mut points: Vec<String> = d.connection_points_of(named(&d, &tag)).filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect();
    points.sort();
    assert_eq!(points, ["1", "1", "2", "2"], "both blocks keep the numbers they are marked with");
}

/// An agent names the contact by its numbers; one drawn already, or not listed, is refused and nothing changes.
#[test]
fn place_takes_a_contact_by_its_numbers() {
    let (_t, mut h) = a_coil("contact-agent", "2NO+2NC");
    let run = |h: &mut H, v: serde_json::Value| h.state_mut().cad.run("place", v).map_err(|e| e.to_string());
    run(&mut h, json!({"device": "-K02", "pin": "41/42", "at": [100, 150]})).unwrap();
    assert_eq!(numbers(&mut h, "-K02"), ["41/42", "A1/A2"]);
    let steps = head(&mut h);
    let why = |h: &mut H, pin: &str, symbol: Option<&str>| {
        let mut v = json!({"device": "-K02", "pin": pin, "at": [140, 150]});
        if let Some(s) = symbol {
            v["symbol"] = json!(s);
        }
        run(h, v).unwrap_err()
    };
    assert!(why(&mut h, "41/42", None).contains("drawn already"));
    assert!(why(&mut h, "51/52", None).contains("lists no contact 51/52"));
    assert!(why(&mut h, "31/32", Some("no")).contains("`nc`"));
    assert_eq!(head(&mut h), steps);
}

/// A contactor's main contacts left without a symbol are never drawn as an SSR's output: with nothing else to draw the
/// Devices list greys its Place and names the symbol that is missing, and so does the command. An SSR still gets its output.
#[test]
fn main_contacts_with_no_symbol_are_not_offered_as_an_ssr_output() {
    let run = |h: &mut H, v: serde_json::Value| h.state_mut().cad.run("place", v).map_err(|e| e.to_string());
    // A two-pole contactor, and the fourth pole of a four-pole one with three drawn.
    for (offer, symbol) in [("2P", "coil"), ("4P", "power3")] {
        let (_t, mut h) = a_coil("contact-poles", offer);
        if symbol != "coil" {
            run(&mut h, json!({"device": "-K02", "symbol": symbol, "at": [100, 150]})).unwrap();
        }
        h.run_steps(6);
        let place = button(&h, "Place -K02");
        assert!(place.accesskit_node().is_disabled(), "{offer}: nothing the library has draws what is left");
        let r = place.rect().center();
        at(&mut h, r);
        h.run_steps(60);
        assert!(h.query_all_by_label_contains("no 1-pole or 2-pole power contacts").count() > 0, "{offer}: the reason names the symbol");
        let steps = head(&mut h);
        let why = run(&mut h, json!({"device": "-K02", "at": [140, 150]})).unwrap_err();
        assert!(why.contains("1-pole or 2-pole power contacts") && !why.contains("fully drawn"), "{offer}: {why}");
        assert_eq!(head(&mut h), steps);
    }
    // With an auxiliary contact left too, that one is offered alone.
    let (_t, mut h) = a_coil("contact-poles-aux", "2P+1NO");
    button(&h, "Place -K02: NO contact 13/14").click();
    h.run_steps(4);
    assert!(prompt(&h).contains("as 13/14"), "{}", prompt(&h));
    // An SSR's output is its main contact.
    let (_t, mut h, _) = demo("contact-ssr");
    empty_page(&mut h);
    let ssr = run(&mut h, json!({"symbol": "ssrin", "at": [60, 150], "contacts": "1P"})).unwrap();
    let r = run(&mut h, json!({"device": ssr["device"], "at": [100, 150]})).unwrap();
    assert_eq!(r["symbol"], "ssrout", "{r}");
}
