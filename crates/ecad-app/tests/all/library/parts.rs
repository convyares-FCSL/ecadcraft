//! docs/user/library.md, "Parts": the number of a part is typed on its device and the rest comes with it, out of ECM, the made-up maker of
//! samples/libraries; Library ▸ Parts lists the same parts, filters them and places one. `ECAD_TESTER_SHOTS` takes the pictures.

use std::path::Path;
use std::time::Duration;

use ecad_app::library::shelf_parts::{PLACE, SEARCH, TAKE};
use ecad_app::shell::cards::Card;
use ecad_app::shell::{Tab, Workspace};
use ecad_engine::cables::views::Settings;
use ecad_engine::dev::test_library::{MadeUp, built};
use ecad_engine::libraries::Shelf;
use ecad_model::{Device, DeviceId};
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;
use tempfile::TempDir;

use crate::canvas::mouse::Deltas;
use crate::common::{self, ById, H, Opts, click_page, doc, key, press_id, run, running, save_both, shots, type_enter};

const LONG: Duration = Duration::from_secs(120);
/// The field of the number, and its chevron.
const NUMBER: &str = "ecad.props.device.manufacturer_part_no";
const CHOOSE: &str = "ecad.props.device.manufacturer_part_no.choose";

/// The list's row of `number`.
fn listed(number: &str) -> String {
    format!("ecad.part_pick.row.{number}")
}

/// A new project, with the library ECM open.
pub(super) fn desk(w: f32, high: f32) -> (TempDir, H, Deltas) {
    let dir = tempfile::tempdir().unwrap();
    let mut app = crate::pages::project_panel::new_app();
    let shelf = Shelf::new(Settings::at(dir.path().join("settings")));
    app.library.libraries.shelf = shelf.clone();
    let project = app.project().unwrap().clone();
    project.configure(&mut app.cad.session, |p| p.display.libraries = shelf).unwrap();
    let deltas = Deltas::default();
    let mut h = common::harness(Opts::new().size(w, high).sixty().clipped().deltas(Some(deltas.clone())).app(app));
    h.run_steps(4);
    let file = dir.path().join("ecm.ecadlib");
    built(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/libraries/ecm"), &file).unwrap();
    open(&mut h, &file);
    (dir, h, deltas)
}

pub(super) fn open(h: &mut H, file: &Path) {
    h.state_mut().open_library(file.to_str().unwrap());
    assert!(h.state().library.libraries.shelf.wait(LONG));
    h.run_steps(4);
}

/// A device drawn by `symbol`, its Device card open.
fn a_device(h: &mut H, symbol: &str) -> DeviceId {
    let id = common::hex_id(&run(h, "place", json!({"symbol": symbol, "at": [100, 150]})), "device");
    shown(h, id);
    id
}

fn shown(h: &mut H, id: DeviceId) {
    for c in [Card::Page, Card::Symbol, Card::Checks] {
        h.state_mut().shell.state.card_open.close(c);
    }
    let folded = &mut h.state_mut().settings.inspector.folded;
    folded.set_folded("parts", false, false);
    folded.set_folded("rating", false, true);
    h.state_mut().open_inspector();
    h.state_mut().shell.state.card_open.open[Card::Device.index()] = true;
    let rep = ecad_electrical::symbols::reps::goto(&doc(h), id, None).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
}

fn device(h: &mut H, id: DeviceId) -> Device {
    doc(h).devices()[&id].clone()
}

/// `text` in the number's field, which keeps the keyboard.
fn type_number(h: &mut H, text: &str) {
    h.get_by_id(NUMBER).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_id(NUMBER).type_text(text);
    h.run_steps(4);
}

fn undo(h: &mut H) {
    h.state_mut().cad.run("undo", json!({})).unwrap();
    h.run_steps(4);
}

#[test]
fn a_number_typed_on_a_device_brings_the_rest() {
    let (_dir, mut h, _) = desk(1920.0, 1080.0);
    let k = a_device(&mut h, "coil");
    let was = device(&mut h, k);
    type_number(&mut h, "ecm-c09");
    assert!(h.query_by_id(&listed("ECM-C09-DC24")).is_some(), "the parts that fit what is typed");
    assert!(h.query_by_label_contains("24 V DC, 3 W").is_some(), "what the first would bring");
    assert_eq!(device(&mut h, k), was, "nothing is taken while it is typed");
    press_id(&mut h, &listed("ECM-C09-DC24"));
    let now = device(&mut h, k);
    assert_eq!((now.manufacturer(), now.manufacturer_part_no()), (Some("ECM"), Some("ECM-C09-DC24")));
    assert_ne!(now.device_type, was.device_type);
    assert!(h.query_by_id(&listed("ECM-C09-DC24")).is_none(), "the list closes");

    press_id(&mut h, "ecad.part_pick.fits.ECM-C09-A11");
    let with = device(&mut h, k);
    assert!(with.accessories.iter().any(|a| a.line.manufacturer_part_no() == Some("ECM-C09-A11")), "{:?}", with.accessories);
    assert!(h.query_by_id("ecad.part_pick.fits.ECM-C09-A11").is_none(), "it is there");
    undo(&mut h);
    undo(&mut h);
    assert_eq!(device(&mut h, k), was, "each is one step");
}

#[test]
fn a_whole_number_and_the_arrows_take_a_part_and_any_other_text_is_a_number() {
    let (_dir, mut h, _) = desk(1920.0, 1080.0);
    let k = a_device(&mut h, "coil");
    type_number(&mut h, "ecm-c09-dc24");
    key(&mut h, Key::Enter);
    h.run_steps(4);
    assert_eq!(device(&mut h, k).manufacturer(), Some("ECM"), "a whole number is the part");
    undo(&mut h);

    type_number(&mut h, "ecm-c09");
    key(&mut h, Key::Enter);
    h.run_steps(4);
    let now = device(&mut h, k);
    assert_eq!((now.manufacturer(), now.manufacturer_part_no()), (None, Some("ecm-c09")), "half a number is what was typed");
    undo(&mut h);

    press_id(&mut h, CHOOSE);
    assert!(h.query_by_id(&listed("ECM-CR31-DC24")).is_some(), "with nothing typed, what the device can have");
    assert!(h.query_by_id(&listed("ECM-MS25-3P")).is_none(), "a switch is no coil");
    assert!(h.query_by_id(&listed("ECM-PB-WH-11")).is_none(), "and so is a push button");
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::Enter);
    h.run_steps(4);
    assert!(device(&mut h, k).manufacturer_part_no().is_some_and(|n| n.starts_with("ECM-")), "the one picked with the arrows");
    undo(&mut h);

    type_number(&mut h, "ecm-c09");
    key(&mut h, Key::Escape);
    h.run_steps(4);
    assert_eq!(device(&mut h, k).manufacturer_part_no(), None, "Escape leaves it as it was");
}

#[test]
fn library_parts_filters_places_one_and_gives_one_to_the_device() {
    let (_dir, mut h, _) = desk(1920.0, 1080.0);
    let k = a_device(&mut h, "coil");
    to_parts(&mut h);
    assert!(in_list(&h, "ECM-C09-A11").is_some());
    h.get_by_id(SEARCH).focus();
    h.run_steps(1);
    h.get_by_id(SEARCH).type_text("contactor coil");
    h.run_steps(6);
    assert!(in_list(&h, "ECM-C09-A11").is_none());
    in_list(&h, "ECM-C09-DC24").unwrap().click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("13/14 NO").is_some(), "Properties shows what it brings");
    press_id(&mut h, TAKE);
    assert_eq!(device(&mut h, k).manufacturer_part_no(), Some("ECM-C09-DC24"));

    press_id(&mut h, PLACE);
    assert_eq!(running(&h).as_deref(), Some("place"));
    assert_eq!(h.state().shell.state.workspace, Workspace::Draw);
    let before = doc(&mut h).devices().len();
    for x in [200.0, 240.0] {
        click_page(&mut h, x, 150.0);
    }
    type_enter(&mut h, "");
    let d = doc(&mut h);
    let of: Vec<&Device> = d.devices().values().filter(|d| d.manufacturer_part_no() == Some("ECM-C09-DC24")).collect();
    assert_eq!((d.devices().len(), of.len()), (before + 2, 3), "each click is a device of the part");
}

/// The row of `number` in the first list of Library ▸ Parts.
pub(super) fn in_list<'a>(h: &'a H, number: &str) -> Option<egui_kittest::Node<'a>> {
    h.query_all_by_role(eframe::egui::accesskit::Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(number)))
}

fn to_parts(h: &mut H) {
    h.state_mut().set_workspace(Workspace::Library);
    h.run_steps(3);
    h.state_mut().shell.state.set_tab(Tab::Parts);
    h.run_steps(6);
}

/// The list asks for a page of rows, however many parts there are.
#[test]
#[ignore = "slow: builds and opens a library of 50,000 parts"]
fn fifty_thousand_parts_are_searched_with_no_wait() {
    let (dir, mut h, _) = desk(1920.0, 1080.0);
    let file = dir.path().join("large.ecadlib");
    MadeUp { parts: 50_000, ..MadeUp::default() }.write(&file).unwrap();
    open(&mut h, &file);
    a_device(&mut h, "coil");
    let mut times = Vec::new();
    for text in ["E", "EX", "EX-4", "EX-49", "EX-499", "EX-4999", "relay 7"] {
        let at = std::time::Instant::now();
        type_number(&mut h, text);
        times.push((text, at.elapsed() / 7));
    }
    println!("a frame while typing: {times:?}");
    let at = std::time::Instant::now();
    to_parts(&mut h);
    println!("Library Parts, 9 frames: {:?}", at.elapsed());
    assert!(times.iter().all(|t| t.1 < Duration::from_millis(250)), "{times:?}");
}

#[test]
fn the_pictures() {
    if shots().is_none() {
        return;
    }
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let (_dir, mut h, deltas) = desk(w, high);
        let k = a_device(&mut h, "coil");
        type_number(&mut h, "ecm-c");
        save_both(&mut h, &deltas, &format!("01-typed-{w}"));
        press_id(&mut h, &listed("ECM-C09-DC24"));
        save_both(&mut h, &deltas, &format!("02-taken-{w}"));
        press_id(&mut h, CHOOSE);
        key(&mut h, Key::ArrowDown);
        save_both(&mut h, &deltas, &format!("03-list-{w}"));
        key(&mut h, Key::Escape);
        run(&mut h, "setprop", json!({"device": k.hex(), "key": "rating.ac3_current", "value": "12 A"}));
        h.state_mut().shell.state.card_open.open[Card::Checks.index()] = true;
        h.run_steps(30);
        save_both(&mut h, &deltas, &format!("05-check-{w}"));
        to_parts(&mut h);
        in_list(&h, "ECM-C09-DC24").unwrap().click();
        h.run_steps(4);
        save_both(&mut h, &deltas, &format!("04-library-parts-{w}"));
    }
}
