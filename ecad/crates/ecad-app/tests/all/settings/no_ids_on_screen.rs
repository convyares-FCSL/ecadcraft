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

/// Whether an accessible name reads like an id (`ecad.props.title`, `settings.project.right`) rather than words: three
/// or more lower-case parts joined by dots, or two that start with `ecad` (a file name such as `demo.ecad` has two).
fn looks_like_an_id(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    (parts.len() >= 3 || (parts.len() == 2 && parts[0] == "ecad"))
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-'))
}

/// Every accessible name on screen that looks like an id.
fn ids_on_screen(h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>) -> Vec<String> {
    use egui_kittest::kittest::NodeT;
    let mut out: Vec<String> = h.query_all_by_label_contains("").filter_map(|n| n.accesskit_node().label()).filter(|l| looks_like_an_id(l)).collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn the_id_test_tells_ids_from_words() {
    for id in ["ecad.props.title", "settings.project.right", "ecad.settings.pages.tabs.page_types", "ecad.ok"] {
        assert!(looks_like_an_id(id), "{id}");
    }
    for words in ["Title", "Page 1 of 5", "e.g. -K01", "Rev. A", "1.5 mm", "-K01.A1", "demo.ecad", "Settings"] {
        assert!(!looks_like_an_id(words), "{words}");
    }
}

/// No accessible name on the demo's screens is an id: a screen reader reads each control's words, and tests and
/// the control channel find a control by its author id.
#[test]
fn no_accessible_name_on_the_demo_looks_like_an_id() {
    use ecad_app::reports::panel::Tab;
    use ecad_app::shell::tool_strip::GROUPS;
    let dir = std::env::temp_dir().join(format!("ecad-no-id-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    let mut seen = vec![("home", ids_on_screen(&h))];
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    seen.push(("page", ids_on_screen(&h)));
    for g in GROUPS.iter().skip(1) {
        let Some(at) = h.query_by_label(g.label).map(|n| n.rect().center()) else { continue };
        for _ in 0..2 {
            h.hover_at(at);
            h.run_steps(3);
        }
        seen.push((g.label, ids_on_screen(&h)));
    }
    h.hover_at(eframe::egui::pos2(900.0, 500.0));
    h.run_steps(2);
    // A device selected: Properties shows its fields.
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let coil = d.representations_of(ecad_model::Subject::Device(k01)).map(|(id, _)| id).next().unwrap();
    h.state_mut().goto_symbol(coil).unwrap();
    h.run_steps(4);
    seen.push(("a device's properties", ids_on_screen(&h)));
    h.state_mut().open_new_page_picker(None, false, None, None);
    h.run_steps(3);
    seen.push(("+ page", ids_on_screen(&h)));
    for section in Section::ALL.into_iter().chain([Section::TextStyles, Section::Developer]) {
        h.state_mut().open_settings(section);
        h.run_steps(4);
        seen.push(("settings", ids_on_screen(&h)));
    }
    h.state_mut().shell.settings_open = false;
    h.state_mut().reports_view();
    h.run_steps(4);
    for tab in [Tab::Bom, Tab::TerminalBlocks, Tab::Cables, Tab::Wires] {
        h.state_mut().dialogs.reports.as_mut().unwrap().tab = tab;
        h.run_steps(4);
        seen.push(("reports", ids_on_screen(&h)));
    }
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    seen.push(("title blocks", ids_on_screen(&h)));
    let left: Vec<_> = seen.into_iter().filter(|(_, l)| !l.is_empty()).collect();
    assert!(left.is_empty(), "ids as accessible names: {left:#?}");
    let _ = std::fs::remove_dir_all(&dir);
}
