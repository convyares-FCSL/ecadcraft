//! The Devices list's Size and Mounting columns: ticked on from its Columns button, and typed or picked in place.

use ecad_app::devices::list::{MOUNTING, MOUNTINGS, SIZE};
use ecad_model::objects::panel::{DeviceSize, Mounting};
use ecad_model::{DeviceId, Word as _};
use ecad_widgets::table::{ColumnId, TableSource as _};
use eframe::egui;
use egui_kittest::kittest::Queryable as _;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::{doc, head, take};
use crate::reports::part_lines::in_devices;
use crate::shell::on_the_demo::H;

const SIZE_TITLE: &str = "Size W \u{d7} H \u{d7} D (mm)";

fn edit(h: &mut H, d: DeviceId, col: ColumnId) {
    let list = &mut h.state_mut().panel.devices;
    list.table.selection.set([d]);
    assert!(list.table.start_edit(&list.source, d, col), "edited in place");
    h.run_steps(6);
}

fn type_size(h: &mut H, d: DeviceId, text: &str) {
    edit(h, d, SIZE);
    let mods = egui::Modifiers::COMMAND;
    h.key_press_modifiers(mods, egui::Key::A);
    h.run_steps(2);
    h.event(if text.is_empty() {
        egui::Event::Key { key: egui::Key::Delete, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::NONE }
    } else {
        egui::Event::Text(text.into())
    });
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
}

#[test]
fn size_and_mounting_are_ticked_on_and_edited_in_the_list() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let k = doc(&mut h).components_tagged("-K01")[0];
    in_devices(&mut h, k);
    assert_eq!(MOUNTINGS[0], "");
    assert_eq!(&MOUNTINGS[1..], Mounting::WORDS, "every way to mount is offered");
    // Off until they are ticked.
    assert!(h.state().panel.devices.source.columns().iter().filter(|c| [SIZE, MOUNTING].contains(&c.id)).all(|c| c.off));
    h.get_all_by_label("Columns").last().unwrap().click();
    h.run_steps(4);
    for title in [SIZE_TITLE, "Mounting"] {
        h.get_all_by_label(title).last().unwrap().click();
        h.run_steps(3);
    }
    h.get_by_label("Done").click();
    h.run_steps(4);

    let sheet = |h: &mut H| doc(h).devices()[&k].datasheet.clone();
    let before = head(&mut h);
    type_size(&mut h, k, "45x90x75");
    assert_eq!(sheet(&mut h).size, Some(DeviceSize::new(45.0, 90.0, Some(75.0))));
    assert_eq!(head(&mut h), before + 1, "one step");
    let word = |m: Option<Mounting>| m.map_or("", |m| m.word());
    let was = word(sheet(&mut h).mounting);
    let next = MOUNTINGS[MOUNTINGS.iter().position(|w| *w == was).unwrap() + 1];
    edit(&mut h, k, MOUNTING);
    h.key_press(egui::Key::ArrowDown);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
    assert_eq!(word(sheet(&mut h).mounting), next);
    let _ = take(&h, &deltas, "size-and-mounting.png");

    // What does not read is refused under its cell in the property's own words, and nothing changes.
    let kept = sheet(&mut h);
    type_size(&mut h, k, "wide");
    assert_eq!(sheet(&mut h), kept);
    assert!(h.query_all_by_label_contains("Size is width x height").next().is_some(), "it says why");
    // An empty cell clears it.
    type_size(&mut h, k, "");
    assert_eq!(sheet(&mut h).size, None);
}
