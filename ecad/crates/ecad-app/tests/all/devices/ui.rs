//! Headless in the app: the
//! Components group's new buttons, the Find Symbol window, Place Symbol from a search row, the
//! device lens, and a duplicate refusal at the command line. Screenshots are written when
//! `ECAD_TESTER_SHOTS` names a folder and a wgpu adapter exists; they are
//! never committed.

use std::path::PathBuf;
use std::sync::Arc;

use ecad_model::{DeviceId, Subject};
use eframe::egui::{self, Event};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use {ecad_app::commands::tools, ecad_app::library::search};

use crate::canvas::mouse::{Deltas, button, doc, harness_with, ok, prompt, screen, shot, type_enter};
use crate::common::pointer_to;

type H = Harness<'static, ecad_app::shell::app::App>;

fn out() -> Option<PathBuf> {
    let dir = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn save(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = out()
        && shot(h, deltas, &dir.join(name)).is_none()
    {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn device(h: &mut H, tag: &str) -> DeviceId {
    let d = doc(h);
    d.components_tagged(tag).first().copied().unwrap_or_else(|| panic!("no device {tag}"))
}

fn zoom(h: &mut H) {
    assert!(h.state_mut().zoom_to_drawing(), "zoom to the drawing");
    h.run_steps(3);
}

#[test]
fn every_starter_symbol_on_one_page() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    // The 19 device symbols of the Basic family; tagless symbols such as the continuation are not
    // devices, and the other families have their own tests.
    let devices = ecad_electrical::symbols::catalogue::STARTERS
        .iter()
        // Level starters join strips as positions (tested in `levels_contracts`).
        .filter(|s| {
            s.kind != ecad_electrical::symbols::Kind::Tagless
                && s.family == ecad_electrical::symbols::Family::Basic
                && !ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(s.key)
        });
    for (i, s) in devices.enumerate() {
        let (x, y) = (60 * (i % 6), -60 * (i / 6) as i64);
        ok(&mut h, &format!(r#"place {{"symbol":"{}","at":[{x},{y}]}}"#, s.key));
    }
    let d = doc(&mut h);
    assert_eq!(d.devices().len(), 19);
    zoom(&mut h);
    save(&h, &deltas, "018-symbols-all.png");
}

#[test]
fn search_place_hover_and_duplicate_by_the_ui() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    // Check J: the Components group has the new buttons.
    button(&mut h, tools::TAB);
    for label in ["Find Symbol", "Place Symbol", "Device Properties", "Delete Device"] {
        assert!(h.query_by_label(label).is_some(), "{label}");
    }
    // Page 1: -K01's coil.
    ok(&mut h, r#"place {"symbol":"coil","at":[0,0]}"#);
    let k1 = device(&mut h, "-K01");
    zoom(&mut h);
    ok(&mut h, "zoom s 0.5x");
    save(&h, &deltas, "018-k1-page1.png");
    // Page 2: its NO and NC contacts.
    ok(&mut h, r#"newpage {"title":"Control"}"#);
    ok(&mut h, &format!(r#"place {{"symbol":"no","at":[0,0],"device":"{}"}}"#, k1.hex()));
    ok(&mut h, &format!(r#"place {{"symbol":"nc","at":[30,0],"device":"{}"}}"#, k1.hex()));
    assert_eq!(doc(&mut h).representations_of(Subject::Device(k1)).count(), 3);
    zoom(&mut h);
    ok(&mut h, "zoom s 0.5x");
    save(&h, &deltas, "018-k1-page2.png");

    // Find Symbol: the window and its field.
    button(&mut h, "Find Symbol");
    assert!(h.state().search.open);
    h.get_by_label(search::FIELD_LABEL).click();
    h.run_steps(2);
    h.event(Event::Text("cont".into()));
    h.run_steps(3);
    assert_eq!(h.state().search.query, "cont");
    let rows = search::rows(Some(&doc(&mut h)), "cont").0;
    assert!(rows.iter().any(|r| r.pick == search::Pick::Symbol(ecad_electrical::symbols::StarterKey::No)));
    save(&h, &deltas, "018-search.png");

    // A symbol row starts Place Symbol at the insertion point; D and Enter join -K01.
    h.state_mut().start_pick(search::Pick::Symbol(ecad_electrical::symbols::StarterKey::No)).unwrap();
    h.run_steps(2);
    assert!(prompt(&h).starts_with("Specify insertion point (new device -K02"), "{}", prompt(&h));
    type_enter(&mut h, "D");
    type_enter(&mut h, "");
    assert!(prompt(&h).starts_with("Specify insertion point (joins -K01 as 33/34"), "{}", prompt(&h));
    let at = screen(&h, 60.0, 0.0);
    pointer_to(&mut h, at);
    h.run_steps(3);
    save(&h, &deltas, "018-place-preview.png");
    h.event(Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(2);
    h.state_mut().cad.session.cancel();
    h.state_mut().search.open = false;
    h.run_steps(2);

    // The lens on the NO contact (its upper lead).
    let lead = screen(&h, 0.0, 7.0);
    pointer_to(&mut h, lead);
    h.run_steps(3);
    let lines = h.state().hover_lines().map(|l| l.iter().map(|x| x.text.clone()).collect::<Vec<String>>()).unwrap_or_default();
    assert_eq!(lines.first().map(String::as_str), Some("Device -K01   Contactor / relay coil"), "{lines:?}");
    assert!(lines.iter().any(|l| l.starts_with("This symbol: NO contact 13/14")), "{lines:?}");
    save(&h, &deltas, "018-hover.png");

    // A duplicate: a second coil tagged -K01 is refused, naming -K01.
    ok(&mut h, r#"place {"symbol":"coil","at":[0,-40]}"#);
    let k2 = device(&mut h, "-K02");
    let e = h.state_mut().submit_command(&format!(r#"setprop {{"device":"{}","key":"tag","value":"K01"}}"#, k2.hex()));
    let e = e.unwrap_or_default();
    // The three ways, Swap first.
    assert!(e.contains("-K01 is used by -K01"), "{e}");
    let away = screen(&h, 200.0, 200.0);
    pointer_to(&mut h, away);
    h.run_steps(3);
    save(&h, &deltas, "018-duplicate.png");
}

/// Picking a symbol in Find Symbol lists "New device" and the devices
/// it can join; one click picks, the next click on the page places. No Enter.
#[test]
fn find_symbol_offers_new_device_and_the_devices_to_join_by_click() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    ok(&mut h, r#"place {"symbol":"coil","at":[0,0]}"#);
    ok(&mut h, r#"place {"symbol":"fuse","at":[40,0]}"#);
    zoom(&mut h);
    let k1 = device(&mut h, "-K01");
    let choices = |h: &mut H, pick: search::Pick| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| search::choices(p, &pick)).unwrap()
    };
    let c = choices(&mut h, search::Pick::Symbol(ecad_electrical::symbols::StarterKey::No));
    assert_eq!(c[0].text, "New device (-K02)");
    assert_eq!(c[0].device, None);
    assert_eq!(c[1].device.as_deref(), Some("-K01"), "the coil's device comes next: {c:?}");
    assert!(c[1].text.ends_with("13/14"), "{c:?}");
    assert_eq!(c.iter().filter(|x| x.device.is_some()).count(), 2, "the fuse can take a contact too, after: {c:?}");
    // A second coil cannot join -K01: it is not offered.
    let coil = choices(&mut h, search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil));
    assert!(coil.iter().all(|x| x.device.as_deref() != Some("-K01")), "{coil:?}");
    // A device row lists what it can take, its own prefix's symbols first.
    let d = choices(&mut h, search::Pick::Device("-K01".into()));
    assert!(
        d.iter().all(|x| x.symbol != ecad_electrical::symbols::StarterKey::Coil)
            && d.first().is_some_and(|x| x.symbol == ecad_electrical::symbols::StarterKey::No),
        "{d:?}"
    );

    // The window: a row click shows the second step; one click on a choice starts placing.
    button(&mut h, tools::TAB);
    button(&mut h, "Find Symbol");
    h.state_mut().search.picked = Some(search::Pick::Symbol(ecad_electrical::symbols::StarterKey::No));
    h.run_steps(3);
    let label = c[1].text.clone();
    h.get_by_label(&label).click();
    h.run_steps(3);
    assert!(prompt(&h).starts_with("Specify insertion point (joins -K01 as 13/14"), "{}", prompt(&h));
    assert!(h.state().search.picked.is_none() && !h.state().search.open, "a choice closes the window");
    let at = screen(&h, 20.0, 0.0);
    crate::common::click(&mut h, at);
    let log: Vec<String> = h.state().cad.session.log.iter().rev().take(4).cloned().collect();
    assert_eq!(doc(&mut h).representations_of(Subject::Device(k1)).count(), 2, "the click placed it: {} {log:?}", prompt(&h));
    save(&h, &deltas, "018-choices.png");
    // The prompt's default device is a keyword: a click on it (sent as the keyword) answers.
    type_enter(&mut h, "D");
    assert_eq!(prompt(&h), "Enter device to join or [-K01/New] <-K01>:");
    h.state_mut().cad.session.input(cadcraft_engine::Input::Keyword("-K01".into())).unwrap();
    h.run_steps(2);
    assert!(prompt(&h).starts_with("Specify insertion point (joins -K01 as 23/24"), "{}", prompt(&h));
}

/// A click on "New device" in Find Symbol's second step starts placing and closes the window, and
/// that click never reaches the page behind the window: nothing is placed until the next click on
/// the page.
#[test]
fn a_choice_in_find_symbol_closes_it_and_its_click_places_nothing() {
    let mut h = crate::common::harness(crate::common::Opts::new().panels().chrome(false));
    ok(&mut h, r#"place {"symbol":"coil","at":[0,0]}"#);
    zoom(&mut h);
    let devices = doc(&mut h).devices().len();
    // Find Symbol (Ctrl+K opens the same window).
    h.state_mut().search.toggle();
    h.state_mut().search.picked = Some(search::Pick::Symbol(ecad_electrical::symbols::StarterKey::No));
    h.run_steps(3);
    // A real press and release on the button, where the page lies behind the window.
    let at = h.get_by_label("New device (-K02)").rect().center();
    crate::common::click(&mut h, at);
    h.run_steps(3);
    assert!(!h.state().search.open, "the window closes once placing starts");
    assert!(prompt(&h).starts_with("Specify insertion point (new device -K02"), "{}", prompt(&h));
    assert_eq!(doc(&mut h).devices().len(), devices, "the button's click placed nothing on the page");
    // The next click on the page places.
    let page = h.state().shell.page_rect.expect("the page is shown");
    let on_page = page.center() + egui::vec2(page.width() / 4.0, 0.0);
    crate::common::click(&mut h, on_page);
    assert_eq!(doc(&mut h).devices().len(), devices + 1, "{}", prompt(&h));
}

/// Project ▸ Devices shows a device's location and function as their codes (`+CP1`, `=F1`), not
/// the keys they are stored by.
#[test]
fn the_devices_list_shows_location_and_function_codes() {
    let mut h = harness_with(None);
    ok(&mut h, r#"place {"symbol":"coil","at":[0,0]}"#);
    let k1 = device(&mut h, "-K01");
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"location","value":"+CP1"}}"#, k1.hex()));
    ok(&mut h, &format!(r#"setprop {{"device":"{}","key":"function","value":"=F1"}}"#, k1.hex()));
    let d = doc(&mut h);
    let stored = d.devices()[&k1].value("location").unwrap_or_default();
    assert_ne!(stored, "+CP1", "stored by its key");
    let e = ecad_electrical::devices::device_list::device_entry(&d, k1).unwrap();
    let at = |key: &str| ecad_electrical::devices::PROPERTIES.iter().position(|(k, _)| *k == key).unwrap();
    assert_eq!(e.properties[at("location")].as_deref(), Some("+CP1"));
    assert_eq!(e.properties[at("function")].as_deref(), Some("=F1"));
}

/// A filter on Devices: the head counts what it shows of all (`1 of 3 devices`), and a filter that hides
/// every row says nothing matches it, not that there are no devices.
#[test]
fn a_filter_on_devices_counts_what_it_shows_and_says_when_nothing_matches() {
    let mut h = harness_with(None);
    for x in [0, 40, 80] {
        ok(&mut h, &format!(r#"place {{"symbol":"coil","at":[{x},0]}}"#));
    }
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Devices);
    h.run_steps(4);
    assert!(h.query_by_label("3 devices").is_some(), "every device, no filter");
    let filter = "Filter Devices";
    h.get_by_label(filter).focus();
    h.run_steps(1);
    h.get_by_label(filter).type_text("-K02");
    h.run_steps(4);
    assert!(h.query_by_label("1 of 3 devices").is_some(), "what the filter shows of all");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get_by_label(filter).type_text("no such device");
    h.run_steps(4);
    assert!(h.query_by_label(ecad_widgets::table::NO_MATCH).is_some(), "the filter hides every row");
    assert!(h.query_by_label("0 of 3 devices").is_some());
}
