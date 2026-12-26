//! The list of the panels waiting: what the plugin's panel shows of it, and what it says when there is none or it is damaged.

use ecad_solidcraft_plugin::waiting::{MAX_ON_OPENING, Place};
use ecad_solidcraft_plugin::{Error, execute};
use serde_json::{Value, json};

use crate::common::{index_of, of_project};
use crate::entries::Stand;

const FILE: &str = "Pump 111111111111/+CP1.panel.json";

fn panel() -> String {
    of_project("prj-11111111111100000000000000000001", Some("Pump"))
}

/// What `refresh` shows with `index` in the folder: its words and how many rows.
fn shown(index: Option<&str>, params: Value) -> (String, usize) {
    let mut h = Stand::with_files(&index.map(|t| ("index.json", t)).into_iter().collect::<Vec<_>>());
    let reply: Value = serde_json::from_str(&execute(&mut h, "refresh", &params.to_string()).unwrap()).unwrap();
    let (lines, waiting) = h.shown.last().unwrap();
    if params["workspace"].is_null() {
        assert_eq!(reply["panels"].as_array().unwrap().len(), waiting.len());
    }
    assert!(h.said.is_empty(), "listing is no result to announce");
    (lines.join(" "), waiting.len())
}

#[test]
fn refresh_lists_each_panel_waiting_with_the_file_import_takes() {
    let mut h = Stand::with_files(&[("index.json", &index_of(&[(FILE, &panel())]))]);
    let reply: Value = serde_json::from_str(&execute(&mut h, "refresh", "{}").unwrap()).unwrap();
    let row = json!({"project": "Pump", "panel": "+CP1", "devices": 3, "exported": "2026-03-04 15:06", "file": FILE});
    assert_eq!(reply["panels"], json!([row]));
    assert_eq!(h.shown.last().unwrap().1[0].file, FILE);
}

#[test]
fn a_missing_empty_or_damaged_list_says_to_export_from_ecad() {
    let whole = index_of(&[(FILE, &panel())]);
    let half = &whole[..whole.len() / 2];
    let other = r#"{"format": "something else", "version": 1, "panels": []}"#;
    let unknown_shape = r#"{"format": "ecad.panel-index", "version": 1, "panels": [{"file": 7}]}"#;
    for index in [None, Some(index_of(&[]).as_str()), Some(half), Some(""), Some(other), Some(unknown_shape)] {
        let (said, rows) = shown(index, json!({}));
        assert!(said.contains("run Export for 3D in ECADCraft") && rows == 0, "{index:?}: {said}");
        let mut h = Stand::with_files(&index.map(|t| ("index.json", t)).into_iter().collect::<Vec<_>>());
        let r = execute(&mut h, "import", "{}");
        assert!(matches!(&r, Err(Error::Invalid { reason, .. }) if reason.contains("Export for 3D")), "{index:?}: {r:?}");
    }
    let newer = r#"{"format": "ecad.panel-index", "version": 2, "panels": []}"#;
    assert!(shown(Some(newer), json!({})).0.contains("another version"));
}

/// The run on opening the workspace has a small budget: a long list waits for the button.
#[test]
fn a_long_list_is_left_for_the_button_when_the_workspace_opens() {
    let panel = panel();
    let (short, long) = (index_of(&[(FILE, &panel)]), index_of(&[(FILE, panel.as_str()); 100]));
    assert!(long.len() > MAX_ON_OPENING);
    let opening = json!({"workspace": "ecad"});
    assert_eq!(shown(Some(&short), opening.clone()).1, 1);
    assert!(shown(Some(&short[..short.len() / 2]), opening.clone()).0.contains("press Refresh"), "a damaged one too");
    let (said, rows) = shown(Some(&long), opening);
    assert!(said.contains("press Refresh") && rows == 0, "{said}");
    assert_eq!(shown(Some(&long), json!({})).1, 100);
}

#[test]
fn a_panels_files_share_its_folder_and_name() {
    let place = Place::of(FILE);
    assert_eq!(place.file(".panel-drawing.json"), "Pump 111111111111/+CP1.panel-drawing.json");
    assert_eq!(Place::kept(&place.to_json()), Some(place));
    assert_eq!(Place::of("+CP1.panel.json").file(".panel-drawing.json"), "+CP1.panel-drawing.json", "a file in the folder itself");
    assert_eq!(Place::kept(&Value::Null), None);
}
