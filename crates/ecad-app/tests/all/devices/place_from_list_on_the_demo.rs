//! Placing from the Devices list on the demo, as a person does it: a row's click or its Place button and then the page, a
//! drag onto the page, the keyboard, and `place` with a device and no symbol for an agent. Each places the device's own
//! next symbol in one step; a device with nothing left to draw is greyed.

use crate::canvas::mouse::{doc, head, ok, prompt, screen, type_enter};
use crate::shell::on_the_demo::{H, button, demo, ribbon, ribbon_greyed};
use ecad_app::shell::ListsView;
use ecad_model::{DeviceId, Document, Subject};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

pub(crate) fn named(d: &Document, tag: &str) -> DeviceId {
    ecad_electrical::devices::tags::device_named(d, tag).unwrap_or_else(|e| panic!("{tag}: {e}"))
}

/// The drawing symbols of `tag`, by name, with the labels of their points.
pub(crate) fn drawn(h: &mut H, tag: &str) -> Vec<(String, Vec<String>)> {
    let d = doc(h);
    let mut v: Vec<(String, Vec<String>)> = d
        .representations_of(Subject::Device(named(&d, tag)))
        .filter_map(|(_, r)| {
            let (def, _) = ecad_electrical::devices::tags::rep_definition(&d, r)?;
            let mut labels: Vec<String> =
                r.connection_points.keys().filter_map(|t| d.connection_points()[t].label.as_ref().map(ToString::to_string)).collect();
            labels.sort();
            Some((def.name.to_string(), labels))
        })
        .collect();
    v.sort();
    v
}

/// The demo on an empty page of its own, with a copy of -K01 (-K12) on no page, and Draw's Devices panel open.
pub(crate) fn with_a_copy(name: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(name);
    let k01 = named(&doc(&mut h), "-K01");
    h.state_mut().cad.run("ecadduplicate", json!({"device": k01.hex()})).unwrap();
    empty_page(&mut h);
    (tmp, h)
}

pub(crate) fn empty_page(h: &mut H) {
    ok(h, r#"newpage {"title":"Placing"}"#);
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().set_left_tab(ecad_app::shell::LeftTab::Devices);
    h.run_steps(6);
}

pub(crate) fn contacts(h: &mut H, tag: &str, offer: &str) {
    h.state_mut().cad.run("setprop", json!({"device": tag, "key": "contacts", "value": offer})).unwrap();
    h.run_steps(4);
}

pub(crate) fn at(h: &mut H, p: Pos2) {
    h.event(Event::PointerMoved(p));
    h.run_steps(3);
}

pub(crate) fn press(h: &mut H, p: Pos2, pressed: bool) {
    h.event(Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    h.run_steps(3);
}

pub(crate) fn click(h: &mut H, p: Pos2) {
    at(h, p);
    press(h, p, true);
    press(h, p, false);
}

pub(crate) fn row(h: &H, tag: &str) -> Pos2 {
    let is = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with(&format!("Device {tag}: ")));
    let found = h.query_all_by_role(eframe::egui::accesskit::Role::Button).find(is);
    found.unwrap_or_else(|| panic!("{tag}")).rect().center()
}

/// What the tool shows at the cursor: how many drawn pieces, and the prompt that says what the click makes.
pub(crate) fn preview(h: &H, x: f64, y: f64) -> (usize, String) {
    let s = &h.state().cad.session;
    let at = ecad_canvas::geom::Vec2::new(x, y);
    (s.preview(at).len(), prompt(h))
}

/// Where the main symbols of `tag` stand.
pub(crate) fn origins(h: &mut H, tag: &str) -> Vec<(i64, i64)> {
    let d = doc(h);
    d.representations_of(Subject::Device(named(&d, tag)))
        .filter_map(|(_, r)| ecad_electrical::devices::device_list::position(&d, r))
        .map(|p| (p.x.round() as i64, p.y.round() as i64))
        .collect()
}

/// A device on no page is placed by a click on its row and a click on the page: itself, with its tag and parts, in one
/// step that undo takes back.
#[test]
fn a_click_then_a_click_places_an_undrawn_device_as_itself() {
    let (_t, mut h) = with_a_copy("place-click");
    let before = doc(&mut h);
    let id = named(&before, "-K12");
    let steps = head(&mut h);
    let r = row(&h, "-K12");
    click(&mut h, r);
    assert!(prompt(&h).contains("joins -K12"), "{}", prompt(&h));
    assert_eq!(head(&mut h), steps, "nothing changes before the page is clicked");
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let after = doc(&mut h);
    assert_eq!(named(&after, "-K12"), id);
    assert_eq!(after.devices().len(), before.devices().len(), "no new device");
    assert_eq!(after.devices()[&id], before.devices()[&id], "its tag, parts and location are as they were");
    assert_eq!(drawn(&mut h, "-K12"), [("Contactor / relay coil".to_string(), vec!["A1".to_string(), "A2".to_string()])]);
    assert!(h.state().cad.session.running.is_none(), "one symbol, then the tool ends");
    ok(&mut h, "u");
    assert!(drawn(&mut h, "-K12").is_empty(), "one undo takes the symbol back");
    assert_eq!(doc(&mut h).devices()[&id], before.devices()[&id]);
}

/// A drag shows and places what the two clicks do; let go off the page, or Esc on the way, it leaves all as it was.
#[test]
fn a_drag_places_as_the_clicks_do_and_esc_or_a_drop_elsewhere_changes_nothing() {
    let (_t, mut h) = with_a_copy("place-drag");
    let p = screen(&h, 100.0, 150.0);
    let r = row(&h, "-K12");
    click(&mut h, r);
    at(&mut h, p);
    let clicked = preview(&h, 100.0, 150.0);
    click(&mut h, p);
    let (by_click, stood) = (drawn(&mut h, "-K12"), origins(&mut h, "-K12"));
    assert!(clicked.0 > 0 && !by_click.is_empty());
    ok(&mut h, "u");
    h.run_steps(4);
    let steps = head(&mut h);

    let start = |h: &mut H| {
        let r = row(h, "-K12");
        at(h, r);
        press(h, r, true);
        at(h, r + eframe::egui::vec2(30.0, 4.0));
        assert!(prompt(h).contains("joins -K12"), "the drag starts the same tool: {}", prompt(h));
    };
    // Esc on the way, then letting go over the page.
    start(&mut h);
    at(&mut h, p);
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    press(&mut h, p, false);
    assert_eq!((head(&mut h), h.state().cad.session.running.is_none()), (steps, true), "Esc leaves all as it was");
    // Let go over the list.
    start(&mut h);
    let r = row(&h, "-K12");
    at(&mut h, r);
    press(&mut h, r, false);
    assert_eq!((head(&mut h), h.state().cad.session.running.is_none()), (steps, true), "a drop off the page changes nothing");
    // Over the page.
    start(&mut h);
    at(&mut h, p);
    assert_eq!(preview(&h, 100.0, 150.0), clicked, "the same preview");
    assert!(h.state().cad.canvas.cursor.is_some(), "the symbol follows the cursor while the button is down");
    press(&mut h, p, false);
    assert_eq!((drawn(&mut h, "-K12"), origins(&mut h, "-K12")), (by_click, stood), "the same symbol at the same place");
    assert!(h.state().cad.session.running.is_none());
    ok(&mut h, "u");
    assert!(drawn(&mut h, "-K12").is_empty(), "one step");
}

/// The row of a device on no page says what it is; the symbol a click places is read by resting the pointer on it.
#[test]
fn resting_on_an_undrawn_device_says_which_symbol_it_places() {
    let (_t, mut h) = with_a_copy("place-rest");
    let r = row(&h, "-K12");
    let words = "Place -K12: Contactor / relay coil A1/A2";
    let said = |h: &H| h.query_all_by_label(words).filter(|n| n.accesskit_node().role() != eframe::egui::accesskit::Role::Button).count();
    assert_eq!(said(&h), 0);
    at(&mut h, r);
    h.run_steps(60);
    assert_eq!(said(&h), 1);
}

/// A contactor offers its part's next contact and says which; with two that could be next the choice opens; with none
/// left its button is greyed and says why, and a click on the row still goes to it.
#[test]
fn a_partly_drawn_contactor_offers_its_next_contact_until_none_is_left() {
    let (_t, mut h) = with_a_copy("place-next");
    contacts(&mut h, "-K12", "1NO+1NC");
    let p = screen(&h, 100.0, 150.0);
    let r = row(&h, "-K12");
    click(&mut h, r);
    click(&mut h, p);
    // Two could be next: the row names both, and the choice opens.
    button(&h, "Place -K12: NO contact 13/14 or NC contact 21/22").click();
    h.run_steps(4);
    assert!(h.state().cad.session.running.is_none());
    h.get_by_label_contains("NC contact   ").click();
    h.run_steps(4);
    let q = screen(&h, 140.0, 150.0);
    click(&mut h, q);
    assert!(drawn(&mut h, "-K12").contains(&("NC contact".into(), vec!["21".into(), "22".into()])), "{:?}", drawn(&mut h, "-K12"));
    // One left: straight to the cursor.
    button(&h, "Place -K12: NO contact 13/14").click();
    h.run_steps(4);
    assert!(prompt(&h).contains("joins -K12 as 13/14"), "{}", prompt(&h));
    let q = screen(&h, 180.0, 150.0);
    click(&mut h, q);
    assert_eq!(drawn(&mut h, "-K12").len(), 3);
    // None left: greyed, and the row goes to the device as before.
    let steps = head(&mut h);
    assert!(button(&h, "Place -K12").accesskit_node().is_disabled());
    let away = doc(&mut h).page_order()[0];
    h.state_mut().show_page(away).unwrap();
    h.run_steps(4);
    let r = row(&h, "-K12");
    click(&mut h, r);
    assert_ne!(h.state().panel.active, Some(away), "a click goes to the device's page");
    assert!(h.state().cad.session.running.is_none());
    assert_eq!(head(&mut h), steps);
}

/// The demo's connector has one half drawn: its row places the other, pin for pin.
#[test]
fn a_connector_with_one_half_offers_the_other() {
    let (_t, mut h, _) = demo("place-half");
    empty_page(&mut h);
    let before = drawn(&mut h, "-B01 X01");
    assert_eq!(before.len(), 1);
    let place = "Place -B01 X01: M12 socket, 4-pin 1\u{2026}4";
    button(&h, place).click();
    h.run_steps(4);
    assert!(preview(&h, 100.0, 150.0).0 > 0);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let after = drawn(&mut h, "-B01 X01");
    assert_eq!(after.len(), 2, "{after:?}");
    assert_eq!(after[0].1, after[1].1, "both halves have the same pins");
    assert_eq!(h.query_all_by_label(place).count(), 0, "it is not offered again");
}

/// By keyboard: Enter on the row's Place button, then the point typed.
#[test]
fn the_keyboard_places_it_too() {
    let (_t, mut h) = with_a_copy("place-keys");
    button(&h, "Place -K12: Contactor / relay coil A1/A2").focus();
    h.run_steps(2);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert!(prompt(&h).contains("joins -K12"), "{}", prompt(&h));
    type_enter(&mut h, "100,150");
    h.run_steps(4);
    assert_eq!(origins(&mut h, "-K12"), [(100, 150)]);
}

/// Project ▸ Devices: the ribbon's Place, for the row picked, goes to a page and places it there.
#[test]
fn project_devices_places_the_row_picked() {
    let (_t, mut h) = with_a_copy("place-project");
    let (new, old) = (named(&doc(&mut h), "-K12"), named(&doc(&mut h), "-M01"));
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    h.state_mut().panel.devices.table.selection.set([old]);
    h.run_steps(4);
    assert!(ribbon_greyed(&h, "Place"), "a motor is fully drawn");
    h.state_mut().panel.devices.table.selection.set([new]);
    h.run_steps(4);
    let to_draw = |h: &H, d: DeviceId| {
        use ecad_widgets::table::{TableSource, Words};
        h.state().panel.devices.source.cell(d, ecad_app::devices::list::TO_DRAW).text(&Words::default()).into_owned()
    };
    assert_eq!((to_draw(&h, new).as_str(), to_draw(&h, old).as_str()), ("Contactor / relay coil", ""), "the row says what is next");
    ribbon(&mut h, "Place");
    assert!(prompt(&h).contains("joins -K12"), "{}", prompt(&h));
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(drawn(&mut h, "-K12").len(), 1);
}

/// With the page open beside Project ▸ Devices, a row dragged onto it, or the ribbon's Place, places it there.
#[test]
fn a_row_of_project_devices_is_dragged_onto_the_page_beside_it() {
    let (_t, mut h) = with_a_copy("place-beside");
    h.state_mut().shell.state.companion = Some(ecad_app::shell::state::Companion::default());
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    let is = |n: &egui_kittest::Node<'_>| n.accesskit_node().label().is_some_and(|l| l.starts_with("Device -K12: "));
    let r =
        h.query_all_by_role(eframe::egui::accesskit::Role::Row).find(is).expect("-K12's row").rect().left_center() + eframe::egui::vec2(60.0, 0.0);
    let steps = head(&mut h);
    let p = screen(&h, 100.0, 150.0);
    at(&mut h, r);
    press(&mut h, r, true);
    at(&mut h, r + eframe::egui::vec2(30.0, 4.0));
    assert!(prompt(&h).contains("joins -K12"), "{}", prompt(&h));
    at(&mut h, p);
    press(&mut h, p, false);
    assert_eq!((drawn(&mut h, "-K12").len(), head(&mut h)), (1, steps + 1), "one symbol, one step");
    assert_eq!(h.state().shell.lists, ListsView::Devices);
    ok(&mut h, "u");
    h.run_steps(4);
    let new = named(&doc(&mut h), "-K12");
    h.state_mut().panel.devices.table.selection.set([new]);
    h.run_steps(4);
    ribbon(&mut h, "Place");
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    assert_eq!(drawn(&mut h, "-K12").len(), 1);
    assert!(h.state().shell.state.companion.is_some(), "the list stays beside the page");
}

/// An agent: `place` with a device and no symbol draws the same next symbol, names the choices when there are several,
/// and is refused when none is left.
#[test]
fn place_without_a_symbol_draws_the_devices_next_one() {
    let (_t, mut h) = with_a_copy("place-agent");
    contacts(&mut h, "-K12", "1NO+1NC");
    let run = |h: &mut H, v: serde_json::Value| h.state_mut().cad.run("place", v).map_err(|e| e.to_string());
    run(&mut h, json!({"device": "-K12", "at": [100, 150]})).unwrap();
    let why = run(&mut h, json!({"device": "-K12", "at": [140, 150]})).unwrap_err();
    assert!(why.contains("no (NO contact, 13/14)") && why.contains("nc (NC contact, 21/22)"), "{why}");
    run(&mut h, json!({"device": "-K12", "symbol": "no", "at": [140, 150]})).unwrap();
    run(&mut h, json!({"tag": "-K12", "at": [180, 150]})).unwrap();
    assert_eq!(drawn(&mut h, "-K12").len(), 3);
    let steps = head(&mut h);
    let why = run(&mut h, json!({"device": "-K12", "at": [220, 150]})).unwrap_err();
    assert!(why.contains("fully drawn"), "{why}");
    assert_eq!(head(&mut h), steps);
}

/// The copy Duplicate makes of a sensor's plug, a sub-part on no page, waits with its device in both Devices lists and
/// is placed from its row as itself.
#[test]
fn a_sub_part_on_no_page_is_listed_and_placed_from_its_row() {
    let (_t, mut h, _) = demo("place-sub-part");
    let b01 = named(&doc(&mut h), "-B01");
    h.state_mut().cad.run("ecadduplicate", json!({"device": b01.hex()})).unwrap();
    empty_page(&mut h);
    let d = doc(&mut h);
    let plug =
        d.devices().iter().filter(|(_, x)| x.part_of.is_some()).map(|(c, _)| *c).find(|c| d.representations_of(Subject::Device(*c)).next().is_none());
    let plug = plug.expect("the copy's plug is on no page");
    let name = ecad_electrical::devices::tags::tag_shown_of(&d, plug).unwrap();

    let steps = head(&mut h);
    let r = row(&h, &name);
    click(&mut h, r);
    // Nothing says which half is drawn first: the choice opens.
    h.get_by_label_contains("M12 plug, 4-pin   ").click();
    h.run_steps(4);
    assert_eq!(head(&mut h), steps, "nothing changes before the page is clicked");
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let after = doc(&mut h);
    assert!(after.representations_of(Subject::Device(plug)).next().is_some(), "the row placed the plug");
    assert_eq!(after.devices().len(), d.devices().len(), "no new device");
    assert_eq!(after.devices()[&plug].part_of, d.devices()[&plug].part_of, "still its sensor's");

    ok(&mut h, "u");
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    let t = &mut h.state_mut().panel.devices;
    let waits = t.source.row(plug).is_some_and(|r| r.entry.symbols.is_empty());
    assert!(waits && t.table.view.visible_keys().contains(&plug), "listed in Project too");
}

/// A strip's undrawn terminals are placed from its row one after another, each as itself: a gap is filled before the end,
/// and each has the type its place on the strip was given.
#[test]
fn a_strips_undrawn_terminals_are_placed_from_its_row() {
    let (_t, mut h, _) = demo("place-terminals");
    let strip: DeviceId = {
        let v = h.state_mut().cad.run("stripnew", json!({"offer": "3+1PE"})).unwrap();
        serde_json::from_value(v["strip"].clone()).unwrap()
    };
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut h), strip);
    empty_page(&mut h);
    h.state_mut().cad.run("place", json!({"symbol": "terminal_block", "device": tag, "at": [40, 40]})).unwrap();
    h.state_mut().cad.run("place", json!({"symbol": "terminal_block", "device": tag, "at": [40, 60]})).unwrap();
    h.state_mut().cad.run("place", json!({"symbol": "terminal_block", "device": tag, "at": [40, 80]})).unwrap();
    // Terminal 2 goes off the page: it is a spare again.
    let d = doc(&mut h);
    let of_two = |r: &ecad_model::Representation| r.connection_points.keys().any(|t| d.connection_points()[t].label.as_deref() == Some("2"));
    let two = d.representations_of(Subject::Device(strip)).find(|(_, r)| of_two(r)).unwrap().0;
    h.state_mut().goto_symbol(two).unwrap();
    let picked: Vec<String> = h.state().cad.session.selection().iter().map(|x| x.hex()).collect();
    h.state_mut().cad.run("erase", json!({"handles": picked})).unwrap();
    h.run_steps(4);
    let labels = |h: &mut H| -> Vec<String> {
        ecad_electrical::terminal_strips::terminal_blocks::positions(&doc(h), strip).into_iter().map(|p| p.label).collect()
    };
    assert_eq!(labels(&mut h), ["1", "3"]);
    h.state_mut().panel.devices.filter = tag.clone();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains(&format!("Device {tag}")).count() > 0, "the strip's row is in sight");
    for (what, y) in [("Terminal 2", 120.0), ("PE terminal 4", 140.0)] {
        let steps = head(&mut h);
        button(&h, &format!("Place {tag}: {what}")).click();
        h.run_steps(4);
        assert!(prompt(&h).contains(&format!("joins {tag}")), "{}", prompt(&h));
        let p = screen(&h, 100.0, y);
        click(&mut h, p);
        assert_eq!(head(&mut h), steps + 1, "{what}: one step");
    }
    assert_eq!(labels(&mut h), ["1", "2", "3", "4"]);
    assert!(button(&h, &format!("Place {tag}")).accesskit_node().is_disabled(), "every terminal it offers is drawn");
}

/// A PLC slot's undrawn channels are placed from its row one after another, each as the cell it is wired as.
#[test]
fn a_slots_undrawn_channels_are_placed_from_its_row() {
    let (_t, mut h, _) = demo("place-channels");
    empty_page(&mut h);
    let slot: DeviceId = {
        let v = h.state_mut().cad.run("plcadd", json!({"plc_type": "DQ", "node": null})).unwrap();
        serde_json::from_value(v["device"].clone()).unwrap()
    };
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut h), slot);
    let next = |h: &mut H| ecad_electrical::devices::next_symbol::next(&doc(h), slot).symbols().first().cloned();
    let channels = |h: &mut H| ecad_electrical::plc::channels::points(&doc(h), slot).len();
    // Its own symbol first, when it has one.
    while next(&mut h).is_some_and(|n| n.key() != "chdq") {
        h.state_mut().cad.run("place", json!({"device": tag, "at": [200, 60]})).unwrap();
    }
    h.run_steps(4);
    let n = next(&mut h).expect("a channel");
    let before = channels(&mut h);
    button(&h, &format!("Place {tag}: {} 0", n.name())).click();
    h.run_steps(4);
    let p = screen(&h, 200.0, 150.0);
    click(&mut h, p);
    assert_eq!(channels(&mut h), before + 1);
    assert_ne!(next(&mut h), Some(n), "the next one is offered");
    // An agent names the one it wants.
    h.state_mut().cad.run("place", json!({"device": tag, "pin": "5", "at": [200, 170]})).unwrap();
    assert_eq!(channels(&mut h), before + 2);
    let why = h.state_mut().cad.run("place", json!({"device": tag, "pin": "5", "at": [200, 190]})).unwrap_err().to_string();
    assert!(why.contains("no undrawn channel 5"), "{why}");
}
