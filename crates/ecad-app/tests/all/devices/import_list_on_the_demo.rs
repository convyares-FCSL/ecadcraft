//! A motor list imported on the demo: opened from the Devices list, its columns matched and one set by hand, a row left
//! out, imported in one step and undone. An I/O list imported from the PLC list, its slot made with it.

use std::sync::Arc;

use ecad_app::lists::import_dialog as dialog;
use ecad_app::shell::ListsView;
use ecad_electrical::devices::next_symbol::Next;
use ecad_electrical::lists::commands::RowState;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Deltas, doc, harness_with, shot};
use crate::checks::ui::demo_file;
use crate::common::ById;
use crate::pages::project_panel::{head, ok};
use crate::shell::on_the_demo::{H, ribbon};

/// The picture of what is shown, when `ECAD_TESTER_SHOTS` names a folder.
fn picture(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) {
        let _ = std::fs::create_dir_all(&dir);
        let _ = shot(h, deltas, &dir.join(name));
    }
}

/// The dialog's preview.
fn preview(h: &H) -> &ecad_electrical::lists::commands::ImportlistReply {
    h.state().dialogs.import_list.as_ref().unwrap().preview.as_ref().unwrap()
}

/// The demo opened, and the folder it is in.
fn open() -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix("ecad-import-list-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    (tmp, h, deltas)
}

/// Give the open dialog the file `list` holding `rows`.
fn choose(h: &mut H, list: &std::path::Path, rows: &str) {
    std::fs::write(list, rows).unwrap();
    h.state_mut().dialogs.import_list.as_mut().unwrap().path = list.to_string_lossy().into_owned();
    h.run_steps(4);
}

#[test]
fn a_motor_list_is_previewed_imported_and_undone_from_the_devices_list() {
    let (tmp, mut h, deltas) = open();
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    // A device the demo has, whose description the list changes.
    let had = doc(&mut h).devices().values().find(|d| d.description.is_some()).and_then(|d| d.tag_shown()).unwrap();
    let list = tmp.path().join("motors.csv");
    let rows = format!(
        "Tag;Duty;Location;Type;Rated power (kW);Manufacturer;Remarks\n\
         M41;Feed pump;+PUMPS;motor3;7,5;Acme;North side\nM42;Return pump;+PUMPS;motor3;5,5;Acme;North side\n\
         M43;Cooling fan;+ROOF;Turbine;;Acme;By the hatch\nM44;Spare fan;+ROOF;motor3;0,75;Acme;Not ordered\n\
         {had};Changed in the list;;;;;\nM41;Feed pump again;;;;;\n;Agitator;+TANK;;;;No tag yet\n"
    );
    let (before, at) = (doc(&mut h), head(&mut h));

    ribbon(&mut h, "Import");
    choose(&mut h, &list, &rows);
    let n = preview(&h).counts;
    assert_eq!((n.new, n.changed, n.unread), (4, 0, 2), "{:?}", preview(&h));
    assert!(h.get_by_id(dialog::DIALOG_ID).accesskit_node().bounding_box().is_some());

    // No field is called Duty: it is set to the description by hand.
    h.get_by_id("ecad.importlist.column.B").click();
    h.run_steps(4);
    h.query_all_by_label("Description").last().unwrap().click();
    h.run_steps(4);
    assert_eq!(preview(&h).columns.iter().filter(|c| c.field.is_some()).count(), 6);
    assert_eq!(preview(&h).counts.changed, 1);
    assert!(preview(&h).rows[0].changes.iter().any(|c| c.to == "Feed pump"));

    // The row with no tag does not go in, so its box is not ticked and cannot be.
    let boxed = |h: &H, row: u32| {
        let n = h.get_by_id(&format!("ecad.importlist.row.{row}"));
        (n.accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True), n.accesskit_node().is_disabled())
    };
    assert_eq!((boxed(&h, 2), boxed(&h, 8)), ((true, false), (false, true)));

    h.get_by_id("ecad.importlist.row.5").click();
    h.run_steps(4);
    assert_eq!(preview(&h).rows[3].state, RowState::LeftOut);
    picture(&h, &deltas, "import-preview.png");
    assert_eq!(head(&mut h), at, "nothing is made before Import");

    h.get_by_id(dialog::IMPORT).click();
    h.run_steps(8);
    assert!(h.state().dialogs.import_list.is_none());
    assert_eq!(head(&mut h), at + 1);
    let after = doc(&mut h);
    assert_eq!(after.devices().len(), before.devices().len() + 3);
    let new = after.devices().iter().find(|(_, d)| d.tag() == Some("-M41")).map(|(id, _)| *id).unwrap();
    let next = ecad_electrical::devices::next_symbol::next(&after, new);
    assert!(!matches!(next, Next::None(_)), "it waits to be placed, like any device that is not drawn");
    // Its row names the symbol the list gave it; the row whose symbol was not known names none.
    let symbol = |h: &H, tag: &str| {
        use ecad_widgets::table::{TableSource, Words};
        let c = after.devices().iter().find(|(_, d)| d.tag() == Some(tag)).map(|(id, _)| *id).unwrap();
        h.state().panel.devices.source.cell(c, ecad_app::devices::list::SYMBOL).text(&Words::default()).into_owned()
    };
    assert_eq!((symbol(&h, "-M41").as_str(), symbol(&h, "-M43").as_str()), ("Motor, 3-phase", ""));
    picture(&h, &deltas, "import-after.png");

    ok(&mut h, "u");
    h.run_steps(4);
    assert_eq!(doc(&mut h), before);
}

#[test]
fn an_io_list_is_imported_from_the_plc_list_with_the_slot_it_describes() {
    let (tmp, mut h, deltas) = open();
    // Into the demo's own node, the only one: its slots are 0 to 4.
    let node = doc(&mut h).devices().values().find(|d| matches!(d.device_type, ecad_model::DeviceType::PlcNode(_))).and_then(|d| d.tag_shown());
    h.state_mut().show_project_tab(ListsView::Plc);
    h.run_steps(6);
    let (before, at) = (doc(&mut h), head(&mut h));
    crate::shell::on_the_demo::in_plc(&mut h, "Slot", "Import");
    let rows = "Slot;Channel;Type;Address;Tag;Description;PLC variable;Wire colour\n\
                5;0;DI;;B51;Tank full;Tank_Full;BU\n5;1;DI;;B52;Tank empty;Tank_Empty;BU\n5;2;DI;;;Door shut;Door_Shut;BU\n\
                5;40;DI;;B53;;;BU\n9;0;;;B54;No type given;;\n;;;%I900.0;B55;Not in this PLC;;\n";
    choose(&mut h, &tmp.path().join("io.csv"), rows);
    let p = preview(&h);
    assert_eq!((p.slots.len(), p.counts.new), (1, 6), "{p:?}");
    assert_eq!(p.slots[0].node, node.unwrap());
    picture(&h, &deltas, "import-io.png");
    h.get_by_id(dialog::IMPORT).click();
    h.run_steps(8);
    assert_eq!((h.state().dialogs.import_list.is_none(), head(&mut h)), (true, at + 1));
    picture(&h, &deltas, "import-io-after.png");
    ok(&mut h, "u");
    assert_eq!(doc(&mut h), before);
}
