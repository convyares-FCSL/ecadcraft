//! The panels waiting: what the list shows of them in a design with no panel, and what is said when there is none or the file is damaged.

use ecad_solidcraft_plugin::waiting::{MAX_ON_OPENING, Place};
use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::common::{index_of, of_project};
use crate::entries::Stand;

const FILE: &str = "Pump 111111111111/+CP1.panel.json";

fn panel() -> String {
    of_project("prj-11111111111100000000000000000001", Some("Pump"))
}

/// What `entry` says with `index` in the folder, in the notice and then above the list, and how many panels it lists.
fn shown(index: Option<&str>, entry: &str) -> (String, usize) {
    let mut h = Stand::with_files(&index.map(|t| ("index.json", t)).into_iter().collect::<Vec<_>>());
    let reply: Value = serde_json::from_str(&execute(&mut h, entry, "{}").unwrap()).unwrap();
    let (top, waiting) = h.shown.last().unwrap().split_first().unwrap();
    if entry == "refresh" {
        assert_eq!(reply["panels"].as_array().unwrap().len(), waiting.len());
    }
    // SolidCraft shows no notice of the run on opening the workspace.
    assert_eq!(h.said.len(), usize::from(entry == "refresh"));
    assert!(top.text().chars().count() <= 30, "it fits a narrow panel: {}", top.text());
    (h.said.iter().cloned().chain([top.text()]).collect::<Vec<_>>().join(" "), waiting.len())
}

#[test]
fn refresh_lists_each_panel_waiting_with_the_file_import_takes() {
    let mut h = Stand::with_files(&[("index.json", &index_of(&[(FILE, &panel())]))]);
    let reply: Value = serde_json::from_str(&execute(&mut h, "refresh", "{}").unwrap()).unwrap();
    let row = json!({"project": "Pump", "panel": "+CP1", "devices": 3, "exported": "2026-03-04 15:06", "file": FILE});
    assert_eq!(reply["panels"], json!([row]));
    let list = h.shown.last().unwrap();
    assert_eq!(
        [list[0].text(), list[1].id(), list[1].text()],
        ["1 waiting: press Import".into(), format!("panel:{FILE}"), "+CP1  Pump  3 devices".into()]
    );
}

/// The folder approved may be the wrong one, so it is named, with how to approve another.
#[test]
fn with_nothing_waiting_the_folder_looked_in_is_named_and_how_to_change_it() {
    for index in [None, Some(index_of(&[]).as_str())] {
        let (said, rows) = shown(index, "refresh");
        let parts = ["D:/Panels/Line 3", "Panels > 3D", "press Export for 3D", "Remove ECAD Panel first, then Install", "restart SolidCraft"];
        assert!(rows == 0 && parts.iter().all(|p| said.contains(p)), "{said}");
        // SolidCraft does not say it to the run on opening the workspace.
        assert!(shown(index, "open").0.contains("press Refresh"));
    }
}

#[test]
fn a_damaged_list_or_a_newer_one_is_said_to_be_so() {
    let whole = index_of(&[(FILE, &panel())]);
    let half = &whole[..whole.len() / 2];
    let other = r#"{"format": "something else", "version": 1, "panels": []}"#;
    let unknown_shape = r#"{"format": "ecad.panel-index", "version": 1, "panels": [{"file": 7}]}"#;
    for index in [half, "", other, unknown_shape] {
        let (said, rows) = shown(Some(index), "refresh");
        assert!(said.contains("press Export for 3D in ECADCraft") && rows == 0, "{index:?}: {said}");
        let r = execute(&mut Stand::with_files(&[("index.json", index)]), "import", "{}");
        assert!(matches!(&r, Err(Error::Invalid { reason, .. }) if reason.contains("Export for 3D")), "{index:?}: {r:?}");
    }
    let newer = r#"{"format": "ecad.panel-index", "version": 2, "panels": []}"#;
    assert!(shown(Some(newer), "refresh").0.contains("another version"));
}

/// The run on opening the workspace has a small budget: a long list waits for the button.
#[test]
fn a_long_list_is_left_for_the_button_when_the_workspace_opens() {
    let panel = panel();
    let (short, long) = (index_of(&[(FILE, &panel)]), index_of(&[(FILE, panel.as_str()); 100]));
    assert!(long.len() > MAX_ON_OPENING);
    assert_eq!(shown(Some(&short), "open").1, 1);
    assert!(shown(Some(&short[..short.len() / 2]), "open").0.contains("press Refresh"), "a damaged one too");
    let (said, rows) = shown(Some(&long), "open");
    assert!(said.contains("press Refresh") && rows == 0, "{said}");
    assert_eq!(shown(Some(&long), "refresh").1, 100);
}

#[test]
fn a_panels_files_share_its_folder_and_name() {
    let place = Place::of(FILE);
    assert_eq!(place.file(".panel-drawing.json"), "Pump 111111111111/+CP1.panel-drawing.json");
    assert_eq!(Place::kept(&place.to_json()), Some(place));
    assert_eq!(Place::of("+CP1.panel.json").file(".panel-drawing.json"), "+CP1.panel-drawing.json", "a file in the folder itself");
    assert_eq!(Place::kept(&Value::Null), None);
}
