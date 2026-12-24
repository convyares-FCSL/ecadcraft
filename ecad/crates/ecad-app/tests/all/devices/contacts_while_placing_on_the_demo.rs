//! The contacts of a device set in the Device panel while it is placed, on the demo: the first symbol drawn has the
//! right numbers, the tool goes on, and a device that exists has them set as its panel does afterwards.

use super::contact_from_list_on_the_demo::shown;
use super::place_from_list_on_the_demo::{click, contacts, drawn, empty_page, named, row, with_a_copy};
use crate::canvas::mouse::{doc, head, prompt, screen};
use crate::common::{get_by_key, has_key};
use crate::shell::on_the_demo::{H, button, demo};
use ecad_app::inspector::CONTACTS;
use ecad_engine::cad::Input;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;

/// Place Symbol with `symbol` as a new device, on an empty page of the demo.
fn placing(name: &str, symbol: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(name);
    empty_page(&mut h);
    h.state_mut().cad.session.start("place").unwrap();
    h.state_mut().cad.session.input(Input::Text(symbol.into())).unwrap();
    h.run_steps(4);
    (tmp, h)
}

/// Types `text` over what the contacts field holds, and leaves the keyboard in it.
fn type_contacts(h: &mut H, text: &str) {
    get_by_key(h, CONTACTS).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    get_by_key(h, CONTACTS).type_text(text);
    h.run_steps(1);
}

fn enter(h: &mut H) {
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn offered(h: &mut H, tag: &str) -> String {
    let d = doc(h);
    ecad_electrical::references::devices::parse::offer_of(&d, named(&d, tag)).map(|(text, _)| text).unwrap_or_default()
}

/// The labels of the points of the device placed last.
fn last_placed(h: &mut H) -> (String, Vec<String>) {
    let d = doc(h);
    let page = h.state().panel.active.unwrap();
    let (_, r) = d.representations_on(page).last().unwrap();
    let ecad_model::Subject::Device(c) = r.subject else { panic!("no device") };
    let mut v: Vec<String> = d.connection_points_of(c).filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect();
    v.sort();
    (ecad_electrical::devices::tags::tag_words(&d, c), v)
}

#[test]
fn a_new_devices_first_contact_takes_the_numbers_typed_before_the_click() {
    let (_t, mut h) = placing("offer-new", "no");
    let steps = head(&mut h);
    type_contacts(&mut h, "43/44 NO, 21/22 NC");
    enter(&mut h);
    assert!(prompt(&h).contains("with contacts 43/44 NO"), "{}", prompt(&h));
    assert_eq!(head(&mut h), steps, "nothing changes before the page is clicked");
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let (tag, labels) = last_placed(&mut h);
    assert_eq!(labels, ["43", "44"]);
    assert_eq!(offered(&mut h, &tag), "43/44 NO+21/22 NC");
    assert_eq!(head(&mut h), steps + 1, "the device and its contacts are one step");
}

/// Typed and not confirmed with Enter, they count all the same when the page is clicked.
#[test]
fn a_click_on_the_page_takes_what_was_typed() {
    let (_t, mut h) = placing("offer-unconfirmed", "no");
    type_contacts(&mut h, "43/44 NO");
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(last_placed(&mut h).1, ["43", "44"]);
}

/// A slip is said under the field and the tool goes on; emptied, the device lists none.
#[test]
fn contacts_that_do_not_read_are_refused_and_the_tool_goes_on() {
    let (_t, mut h) = placing("offer-slip", "no");
    type_contacts(&mut h, "3X");
    enter(&mut h);
    assert!(h.query_by_label_contains("is not a contact list").is_some());
    assert!(prompt(&h).contains("Specify insertion point (new device"), "{}", prompt(&h));
    type_contacts(&mut h, "43/44 NO");
    enter(&mut h);
    assert!(h.query_by_label_contains("is not a contact list").is_none());
    type_contacts(&mut h, "");
    enter(&mut h);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let (tag, labels) = last_placed(&mut h);
    assert_eq!((labels, offered(&mut h, &tag)), (vec!["13".to_string(), "14".to_string()], String::new()));
}

/// A device waiting under Not on a page yet: its contacts are set on it, its coil is still placed by the click, and its
/// list then offers them.
#[test]
fn an_undrawn_devices_contacts_are_set_while_it_is_placed() {
    let (_t, mut h) = with_a_copy("offer-undrawn");
    let r = row(&h, "-K02");
    click(&mut h, r);
    type_contacts(&mut h, "2NO+2NC");
    enter(&mut h);
    assert_eq!(offered(&mut h, "-K02"), "2NO+2NC");
    assert!(prompt(&h).contains("joins -K02 as A1/A2"), "the tool goes on: {}", prompt(&h));
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(drawn(&mut h, "-K02").len(), 1);
    shown(&mut h, "-K02");
    assert!(h.query_by_label_contains("41\u{2013}42").is_some());
}

/// A contact joining a device takes its numbers from the contacts as they are when the page is clicked.
#[test]
fn a_joining_contact_follows_the_contacts_typed_while_it_is_placed() {
    let (_t, mut h) = with_a_copy("offer-join");
    contacts(&mut h, "-K02", "1NO");
    h.state_mut().cad.run("place", serde_json::json!({"device": "-K02", "symbol": "coil", "at": [60, 150]})).unwrap();
    h.run_steps(4);
    button(&h, "Place -K02: NO contact 13/14").click();
    h.run_steps(4);
    type_contacts(&mut h, "53/54 NO");
    enter(&mut h);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert!(drawn(&mut h, "-K02").contains(&("NO contact".into(), vec!["53".into(), "54".into()])), "{:?}", drawn(&mut h, "-K02"));
}

/// A lamp has no contacts to set.
#[test]
fn a_device_without_contacts_is_not_asked_for_them() {
    let (_t, h) = placing("offer-lamp", "lamp");
    assert!(prompt(&h).contains("new device"), "{}", prompt(&h));
    assert!(!has_key(&h, CONTACTS));
    let (_t, h) = placing("offer-coil", "coil");
    assert!(has_key(&h, CONTACTS));
}
