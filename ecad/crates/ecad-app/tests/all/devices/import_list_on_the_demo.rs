//! A motor list imported on the demo: opened from the Devices list, its columns matched and one set by hand, a row left
//! out, imported in one step and undone.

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

#[test]
fn a_motor_list_is_previewed_imported_and_undone_from_the_devices_list() {
    let tmp = tempfile::Builder::new().prefix("ecad-import-list-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    // A device the demo has, whose description the list changes.
    let had = doc(&mut h).devices().values().find(|d| d.description.is_some()).and_then(|d| d.tag_shown()).unwrap();
    let list = tmp.path().join("motors.csv");
    let rows = format!(
        "Tag;Description;Location;Type;Rated power (kW);Manufacturer;Remarks\n\
         M41;Feed pump;+PUMPS;motor3;7,5;Acme;North side\nM42;Return pump;+PUMPS;motor3;5,5;Acme;North side\n\
         M43;Cooling fan;+ROOF;motor3;0,75;Acme;By the hatch\nM44;Spare;+ROOF;Turbine;;;Not ordered\n\
         {had};Changed in the list;;;;;\nM41;Feed pump again;;;;;\n;Agitator;+TANK;;;;No tag yet\n"
    );
    std::fs::write(&list, rows).unwrap();
    let (before, at) = (doc(&mut h), head(&mut h));

    ribbon(&mut h, "Import");
    h.state_mut().dialogs.import_list.as_mut().unwrap().path = list.to_string_lossy().into_owned();
    h.run_steps(4);
    let n = preview(&h).counts;
    assert_eq!((n.new, n.changed, n.unread), (4, 1, 2), "{:?}", preview(&h));
    assert!(h.get_by_id(dialog::DIALOG_ID).accesskit_node().bounding_box().is_some());
    picture(&h, &deltas, "import-preview.png");

    // Remarks becomes the description by hand; the column that was it is not used any more.
    h.get_by_id("ecad.importlist.column.G").click();
    h.run_steps(4);
    h.query_all_by_label("Description").last().unwrap().click();
    h.run_steps(4);
    assert_eq!(preview(&h).columns.iter().filter(|c| c.field.is_some()).count(), 6);
    assert!(preview(&h).rows[0].changes.iter().any(|c| c.to == "North side"));

    h.get_by_id("ecad.importlist.row.5").click();
    h.run_steps(4);
    assert_eq!(preview(&h).rows[3].state, RowState::LeftOut);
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
    picture(&h, &deltas, "import-after.png");

    ok(&mut h, "u");
    h.run_steps(4);
    assert_eq!(doc(&mut h), before);
}
