//! Words, not ids, on the demo project: Properties says what part of its device a symbol is in words, and
//! Settings' tag prefix table names each symbol as the library does.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_app::settings::Section;
use egui_kittest::kittest::Queryable;

#[test]
fn symbol_type_and_prefixes_are_in_words() {
    let dir = std::env::temp_dir().join(format!("ecad-no-ids-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    // -K01's coil.
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let coil = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(id, _)| id)
        .unwrap();
    h.state_mut().goto_symbol(coil).unwrap();
    h.run_steps(4);
    let rows: Vec<(String, String)> = {
        let p = h.state().props.lock().unwrap();
        p.view.sections.iter().flat_map(|s| s.rows.iter()).map(|r| (r.key.to_string(), r.value.clone())).collect()
    };
    let ty = rows.iter().find(|(k, _)| k == ecad_electrical::properties::REP_TYPE_KEY).map(|(_, v)| v.clone());
    assert_eq!(ty.as_deref(), Some("Main symbol"), "{rows:?}");
    // Settings: the prefix table by symbol name.
    h.state_mut().open_settings(Section::Pages);
    h.run_steps(6);
    assert!(h.query_by_label("Contactor / relay coil").is_some(), "the coil's prefix row by its name");
    assert!(h.query_by_label("coil").is_none(), "no symbol key as a row name");
    let _ = std::fs::remove_dir_all(&dir);
}
