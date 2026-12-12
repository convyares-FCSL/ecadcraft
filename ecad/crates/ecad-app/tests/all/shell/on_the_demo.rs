//! The hand test's steps, one by one, on the project it uses: the demo `ecad-demo` writes (the checked-in command
//! list, [`crate::checks::ui::demo_file`]), opened as a file, driven through the app's own commands and UI. Nothing is
//! added to the demo that would hide what the hand test saw.

use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_model::CableId;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::pages::project_panel::{doc, head, new_app, ok};

type H = Harness<'static, App>;

/// The demo, saved to a folder of its own and opened as the hand test opens it; its path.
fn demo(tag: &str) -> (H, std::path::PathBuf, String) {
    let dir = std::env::temp_dir().join(format!("ecad-on-demo-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            },
            new_app(),
        );
    h.run_steps(5);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    (h, dir, path)
}

/// Wiring ▸ Cables with cable `tag` picked.
fn cables_with(h: &mut H, tag: &str) -> CableId {
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = doc(h).cables_tagged(tag)[0];
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    k
}

/// A click on the Cores row of core `core`.
fn core_row(h: &mut H, core: &str) {
    let row = h
        .query_all_by_role(Role::Row)
        .find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(core)))
        .unwrap_or_else(|| panic!("the core row {core}"));
    row.click();
    h.run_steps(4);
}

fn ribbon(h: &mut H, label: &str) {
    h.query_all_by_label(label).find(|n| n.accesskit_node().role() == Role::Button).unwrap_or_else(|| panic!("{label}")).click();
    h.run_steps(6);
}

fn ribbon_greyed(h: &H, label: &str) -> bool {
    h.query_all_by_label(label)
        .find(|n| n.accesskit_node().role() == Role::Button)
        .unwrap_or_else(|| panic!("{label}"))
        .accesskit_node()
        .is_disabled()
}

fn refusal(h: &H) -> String {
    h.state().dialogs.reports.as_ref().unwrap().cables.core_refusal.clone().unwrap_or_default()
}

/// -W01's type is one thing: the demo's project cable type "H07RN-F 4G1.5", shown in the Cables table's Cable type
/// column and in Properties, and its cores are the type's; Mark spare follows it (Remove is greyed on its core).
/// Typing a name that is no cable type in that cell is refused, and leaves the type as it was.
#[test]
fn the_demo_cable_has_one_cable_type() {
    let (mut h, dir, _) = demo("s2");
    let w01 = cables_with(&mut h, "-W01");
    let d = doc(&mut h);
    let ty = d.cables()[&w01].cable_type.clone().expect("-W01 has a project cable type");
    assert_eq!(ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, &ty), "H07RN-F 4G1.5");
    assert!(ecad_model::registry::styles::rows(&d, &ecad_electrical::styles::cable::CATALOGUE).len() >= 3, "the demo ships cable types");
    let shown = h.state().dialogs.reports.as_ref().unwrap().cables.source.type_names.clone();
    assert!(shown.iter().any(|t| t == "H07RN-F 4G1.5"), "the Cable type column shows it: {shown:?}");
    core_row(&mut h, "2");
    assert!(!ribbon_greyed(&h, "Mark spare") && ribbon_greyed(&h, "Remove"), "a typed cable's core is marked spare");
    // A name that is no cable type: refused, the type unchanged.
    let n = head(&mut h);
    let e = h.state_mut().submit_command(&format!(r#"cableedit {{"cable":"{}","set":{{"cable_type":"4G1.5"}}}}"#, w01.hex()));
    assert!(e.is_some(), "a name that is no cable type is refused");
    assert_eq!(head(&mut h), n);
    assert_eq!(doc(&mut h).cables()[&w01].cable_type, Some(ty));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mark spare on a core of -W01 that carries a wire is refused naming the core and its wire, in plain
/// words (not a list of cores and a count).
#[test]
fn a_wired_core_is_refused_naming_its_wire() {
    let (mut h, dir, _) = demo("s2w");
    cables_with(&mut h, "-W01");
    core_row(&mut h, "1");
    let n = head(&mut h);
    ribbon(&mut h, "Mark spare");
    assert_eq!(head(&mut h), n, "nothing written");
    let said = refusal(&h);
    assert!(said.starts_with("Core 1 carries wire ") && !said.contains("cores"), "{said}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// a cable with no type and two cores: Remove on core 1 leaves core 2 (and core 2 works too), in one step each,
/// never nothing with no word.
#[test]
fn remove_takes_core_one_of_two() {
    let (mut h, dir, _) = demo("s3");
    ok(&mut h, r#"cablenew {"tag":"-W20","cores":"2"}"#);
    let k = cables_with(&mut h, "-W20");
    core_row(&mut h, "1");
    let n = head(&mut h);
    ribbon(&mut h, "Remove");
    assert_eq!(head(&mut h), n + 1, "one step: {}", refusal(&h));
    let labels = ecad_electrical::styles::cable::offer(&doc(&mut h), k).map(|o| o.0);
    assert_eq!(labels, Some(vec!["2".to_string()]), "core 2 stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// a change, Ctrl+S, then closing: the close writes nothing (the file's bytes and time are as the save left them).
#[test]
fn closing_after_a_save_writes_nothing() {
    let (mut h, dir, path) = demo("s5");
    ok(&mut h, r#"projectprops {"title": "Re-check"}"#);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::S);
    h.run_steps(4);
    assert_eq!(h.state_mut().status().unwrap().unsaved, 0, "saved");
    let stamp = |p: &str| (std::fs::read(p).unwrap(), std::fs::metadata(p).unwrap().modified().unwrap());
    let saved = stamp(&path);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    h.state_mut().close_project();
    h.run_steps(4);
    assert!(!h.state().project_open(), "nothing to ask about");
    let after = stamp(&path);
    assert!(saved.0 == after.0, "the bytes are as the save left them");
    assert_eq!(saved.1, after.1, "and the time");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Panels ▸ Panels in French: the counts line shown is the catalog's message (an id, its English in the
/// pending file until it is translated), and each word he saw in English is a catalog id, not a literal.
#[test]
fn the_panels_words_are_catalog_ids() {
    use ecad_app::text;
    let (mut h, dir, _) = demo("s6");
    h.state_mut().shell.state.language = ecad_app::languages::Language::French;
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Panels);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::PanelsManager);
    h.run_steps(6);
    let d = doc(&mut h);
    let (locations, enclosures) = (d.project().locations.len() as u64, d.enclosures().len());
    let want = text::scope("fr", || {
        format!(
            "{} \u{b7} {}",
            text::plural_id("devices.structure.n_location", locations, &[("n", locations.to_string())]),
            text::format_id("panels.n_with_an_enclosure", &[("n", enclosures.to_string())])
        )
    });
    let heads: Vec<String> = h.query_all_by_role(Role::Button).filter_map(|n| n.accesskit_node().description()).collect();
    assert!(heads.contains(&want), "the counts line is the catalog's: {want:?} in {heads:?}");
    for w in ["Enclosures", "To place", "Rails", "Fullest rail", "Fullest run", "Layout page", "no enclosure", "no size", "Contents"] {
        assert!(text::id_of(w).is_some(), "{w} is a catalog id");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// with Rev A open read-only, an edit of a Devices ▸ Structure cell is refused under the cell, whole: the reason is
/// drawn in full, never cut off with "…".
#[test]
fn a_table_refusal_is_shown_whole() {
    let (mut h, dir, _) = demo("s1");
    ok(&mut h, r#"revision {"description": "First issue", "drawn": "CVA"}"#);
    ok(&mut h, r#"issuerevision {}"#);
    ok(&mut h, r#"openrevision {"rev": "A"}"#);
    h.state_mut().open_structure(None);
    h.run_steps(6);
    let row = h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with('+'))).expect("a location row").rect();
    crate::common::click(&mut h, egui::pos2(row.left() + 24.0, row.center().y));
    h.key_press(Key::Enter);
    h.run_steps(3);
    let why = ecad_widgets::table::locked(&h.ctx).expect("the tables are locked");
    let mut drawn = Vec::new();
    for c in &h.output().shapes {
        texts(&c.shape, &mut drawn);
    }
    let note = drawn.iter().find(|(t, _)| *t == why).unwrap_or_else(|| panic!("the refusal is drawn: {why}"));
    assert!(!note.1, "whole, not cut off");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each text drawn, and whether it was cut off to fit.
fn texts(shape: &egui::Shape, out: &mut Vec<(String, bool)>) {
    match shape {
        egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
        egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.elided)),
        _ => {}
    }
}
