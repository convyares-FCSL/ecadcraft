//! What the Device panel says of the device being placed on the demo, with another device selected: its name, function
//! and location, and that the click on the page stores what was shown.

use super::place_from_list_on_the_demo::{at, click, drawn, empty_page, named, row, with_a_copy};
use crate::canvas::mouse::{doc, head, ok, prompt, screen};
use crate::common::get_by_key;
use crate::shell::on_the_demo::{H, button, demo};
use ecad_app::inspector::HEAD_TITLE;
use ecad_app::shell::cards::Card;
use ecad_canvas::Input;
use ecad_model::DeviceId;
use eframe::egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

/// The open page gets a function and a location of its own, neither of them the ones -K01 has, and a lamp is selected.
fn a_lamp_selected(h: &mut H) {
    ok(h, r#"pageprops {"function":"=CONV","location":"+FIELD"}"#);
    let lamp = h.state_mut().cad.run("place", serde_json::json!({"symbol": "lamp", "at": [60, 220], "tag": "-H09"})).unwrap();
    assert_eq!(lamp["tag"], "-H09");
    let d = doc(h);
    let rep = ecad_electrical::symbols::reps::goto(&d, named(&d, "-H09"), None).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
    assert!(card_head(h).contains("-H09"), "{}", card_head(h));
}

/// What the Device card's header says beside its name.
fn card_head(h: &H) -> String {
    let head = h
        .query_all_by_role(Role::Button)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l == "Device properties") && n.accesskit_node().value().is_some());
    head.and_then(|n| n.accesskit_node().value()).unwrap_or_default()
}

/// The function and location shown for the device being placed.
fn said(h: &H) -> [String; 2] {
    ["function", "location"].map(|k| get_by_key(h, &format!("ecad.inspector.placing.{k}")).accesskit_node().value().unwrap_or_default())
}

/// The function and location of device `c` as its row in Project ▸ Devices has them: what is stored.
fn stored(h: &mut H, c: DeviceId) -> [String; 2] {
    let d = doc(h);
    [ecad_electrical::locations::resolve_function(&d, c), ecad_electrical::locations::resolve(&d, c)].map(|l| l.text())
}

fn place_new(h: &mut H, symbol: &str) {
    h.state_mut().cad.session.start("place").unwrap();
    h.state_mut().cad.session.input(Input::Text(symbol.into())).unwrap();
    h.run_steps(4);
}

#[test]
fn a_device_that_exists_shows_its_own_function_and_location_and_keeps_them() {
    let (_t, mut h) = with_a_copy("panel-joins");
    a_lamp_selected(&mut h);
    let k = named(&doc(&mut h), "-K12");
    let own = stored(&mut h, k);
    assert!(own[0].contains("PUMP") && own[1].contains("CP1"), "the copy is where -K01 is: {own:?}");
    let r = row(&h, "-K12");
    click(&mut h, r);
    let p = screen(&h, 100.0, 150.0);
    at(&mut h, p);
    let shown = said(&h);
    assert!(shown[0].contains(&own[0]) && shown[1].contains(&own[1]), "{shown:?} for {own:?}");
    assert!(card_head(&h).contains("-K12") && !card_head(&h).contains("-H09"), "{}", card_head(&h));
    click(&mut h, p);
    assert_eq!(drawn(&mut h, "-K12").len(), 1);
    assert_eq!(stored(&mut h, k), own, "a page only proposes: the device stays where it is");
}

/// An aspect a device has no value of is taken from the page by the click, so the page's is shown.
#[test]
fn a_device_with_no_function_shows_the_one_the_click_gives_it() {
    let (_t, mut h) = with_a_copy("panel-unset");
    let k = named(&doc(&mut h), "-K12");
    h.state_mut().cad.run("setprop", serde_json::json!({"device": "-K12", "key": "function", "value": null})).unwrap();
    a_lamp_selected(&mut h);
    let r = row(&h, "-K12");
    click(&mut h, r);
    let shown = said(&h);
    let p = screen(&h, 100.0, 150.0);
    click(&mut h, p);
    let now = stored(&mut h, k);
    assert!(now[0].contains("CONV") && now[1].contains("CP1"), "{now:?}");
    assert!(shown[0].contains(&now[0]) && shown[1].contains(&now[1]), "{shown:?} for {now:?}");
}

/// A new device takes the page's, and inside a location box the box's: shown where the pointer is, and stored there.
#[test]
fn a_new_device_shows_the_pages_function_and_location_or_the_boxs() {
    let (_t, mut h, _) = demo("panel-new");
    empty_page(&mut h);
    a_lamp_selected(&mut h);
    ok(&mut h, r#"locationbox {"location":"+JB1","corners":[[140,120],[200,180]]}"#);
    for (x, location) in [(100.0, "FIELD"), (170.0, "JB1")] {
        let steps = head(&mut h);
        place_new(&mut h, "coil");
        assert!(prompt(&h).contains("new device"), "{}", prompt(&h));
        let p = screen(&h, x, 150.0);
        at(&mut h, p);
        let (shown, tag) = (said(&h), get_by_key(&h, HEAD_TITLE).accesskit_node().value().unwrap());
        assert!(shown[1].contains(location), "{shown:?}");
        assert!(card_head(&h).contains(&tag) && !card_head(&h).contains("-H09"), "{} for {tag}", card_head(&h));
        click(&mut h, p);
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        assert_eq!(head(&mut h), steps + 1);
        let c = named(&doc(&mut h), &tag);
        let now = stored(&mut h, c);
        assert!(now[0].contains("CONV"), "{now:?}");
        assert!(shown[0].contains(&now[0]) && shown[1].contains(&now[1]), "{shown:?} for {now:?}");
        let d = doc(&mut h);
        let rep = ecad_electrical::symbols::reps::goto(&d, named(&d, "-H09"), None).unwrap();
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.run_steps(4);
    }
}

/// A sub-part is named in full, and is where its device is.
#[test]
fn a_sub_part_being_placed_is_named_in_full_and_is_where_its_device_is() {
    let (_t, mut h, _) = demo("panel-sub-part");
    empty_page(&mut h);
    a_lamp_selected(&mut h);
    let (b, x) = (named(&doc(&mut h), "-B01"), named(&doc(&mut h), "-B01 X01"));
    let of = stored(&mut h, b);
    let place = h.query_all_by_role(Role::Button).find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(": M12 socket, 4-pin")));
    place.expect("its Place button").click();
    h.run_steps(4);
    assert_eq!(get_by_key(&h, HEAD_TITLE).accesskit_node().value().as_deref(), Some("-B01 X01"));
    assert!(card_head(&h).contains("-B01 X01"), "{}", card_head(&h));
    assert!(said(&h)[1].contains(&of[1]), "{:?} for {of:?}", said(&h));
    let p = screen(&h, 100.0, 150.0);
    let shown = said(&h);
    click(&mut h, p);
    let now = stored(&mut h, x);
    assert!(now.iter().zip(&shown).all(|(n, s)| s.contains(n) || n == "?"), "{shown:?} for {now:?}");
    assert_eq!(now[1], of[1]);
}

/// The Device card closed: its header still names the device being placed.
#[test]
fn a_closed_card_names_the_device_being_placed() {
    let (_t, mut h) = with_a_copy("panel-closed");
    a_lamp_selected(&mut h);
    h.state_mut().shell.state.card_open.close(Card::Device);
    h.state_mut().set_left_tab(ecad_app::shell::LeftTab::Devices);
    h.run_steps(4);
    button(&h, "Place -K12: Contactor / relay coil A1/A2").click();
    h.run_steps(4);
    assert!(card_head(&h).contains("-K12"), "{}", card_head(&h));
}
