//! In the app, headless with
//! egui_kittest in a 1280×800 window: the Pages tree with folders, the Properties section drawn
//! through the page view's seam, the Project Properties and Revisions dialogs, opening Rev 1
//! read-only, and the question a plain `u` across an issue stops at. The reference screenshots
//! are written to `$ECAD_TESTER_SHOTS` when it is set and a wgpu adapter exists: the sheet,
//! title block, tree, page and device properties, project info, project settings, revisions
//! and an opened revision.

use crate::common::ById;
use crate::pages::project_panel::{Deltas, active, build, click, doc, fixture_p, head, new_app, ok, take};

use ecad_app::pages::project_panel::{self, Action};
use ecad_model::{FolderId, Op};
use eframe::egui::{self, Key};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use {ecad_app::settings::sheets, ecad_app::shell::app::App};

fn enter(h: &mut Harness<'static, App>) {
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// Type into the field labelled `label` (replacing its text) and press Enter.
fn type_into(h: &mut Harness<'static, App>, label: &str, text: &str) {
    let n = crate::common::get_by_key(h, label);
    n.focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    crate::common::get_by_key(h, label).type_text(text);
    h.run_steps(1);
    enter(h);
}

/// Type into the field that has the keyboard (a field opened in place takes it), replacing its
/// text, and press Enter.
fn type_focused(h: &mut Harness<'static, App>, text: &str) {
    h.event(egui::Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: egui::Modifiers::COMMAND });
    h.event(egui::Event::Text(text.into()));
    h.run_steps(1);
    enter(h);
}

fn last_label(h: &mut Harness<'static, App>) -> String {
    crate::pages::project_panel::last_ops(h).0
}

/// The Properties palette is shown with the ECAD section on top of it.
fn show_properties(h: &mut Harness<'static, App>) {
    // The section is the shell's right panel, which a 1280 px window shows as its
    // rail, so the window is widened.
    if h.state().props.lock().unwrap().frames == 0 {
        h.set_size(eframe::egui::vec2(1920.0, 940.0));
        h.run_steps(3);
    }
}

/// Checks C–F through the UI, with the reference screenshots.
#[test]
fn sheets_folders_properties_and_revisions_by_the_ui() {
    let deltas: Deltas = Default::default();
    let mut h = build(new_app(), Some(deltas.clone()));
    // Tall enough that Settings ▸ Project's OK row is above the floating bottom bar.
    h.set_size(egui::vec2(1280.0, 880.0));
    h.run_steps(2);
    let (supply, field, spare) = fixture_p(&mut h);
    click(&mut h, "Page 1: Supply");
    h.state_mut().cad.run("zoom", serde_json::json!({"mode": "extents"})).unwrap();
    h.run_steps(3);
    take(&h, &deltas, "019-sheet.png");

    // The Properties section, nothing selected: the page and the project.
    show_properties(&mut h);
    assert!(h.state().props.lock().unwrap().frames > 0, "the inspector is drawn");
    let view = h.state().props.lock().unwrap().view.clone();
    let titles: Vec<&str> = view.sections.iter().map(|s| s.title.as_str()).collect();
    // Project-level things are popouts of the Project panel, not part of Properties.
    assert_eq!(titles, ["ECAD · PAGE 1"]);
    // Number 100 by the panel's field: one transaction; the other end reads 100/F2.
    let before = head(&mut h);
    type_into(&mut h, "ecad.props.page.number", "100");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert_eq!(last_label(&mut h), "Page properties: 100");
    let references = ecad_electrical::references::cables::markers_on_page(&doc(&mut h), field, &ecad_engine::styles::draw::LOOK);
    assert_eq!(references.first().map(|m| m.text.as_str()), Some("100/F2"));
    // A refusal keeps the field and says why; nothing recorded.
    let before = head(&mut h);
    type_into(&mut h, "ecad.props.page.number", "2");
    assert_eq!(head(&mut h), before);
    let err = h.state().props.lock().unwrap().errors.get("number").map(ToString::to_string);
    assert_eq!(err.as_deref(), Some("Page 2 already exists (\"Field\")."));
    take(&h, &deltas, "019-props-page.png");
    // The section is rebuilt only when what it shows changed: a wire elsewhere leaves it.
    let builds = h.state().seen.props_rebuilds;
    ok(&mut h, r#"wire {"points":[[0,100],[30,100]]}"#);
    h.run_steps(2);
    assert_eq!(h.state().seen.props_rebuilds, builds, "a wire touches neither the page's nor the project's rows");
    // Nor the Pages tree: no rebuild on an unrelated commit.
    let tree_builds = h.state().panel.rebuilds;
    ok(&mut h, r#"line {"points":[[0,110],[30,110]]}"#);
    h.run_steps(5);
    assert_eq!(h.state().panel.rebuilds, tree_builds, "a line does not rebuild the tree");

    // Project Properties: one transaction; Cancel writes nothing.
    crate::pages::project_panel::project_info(&mut h);
    assert!(h.state().dialogs.project_props.is_some());
    {
        let d = h.state_mut().dialogs.project_props.as_mut().unwrap();
        d.fields.insert("title".into(), "Panel 7 extension".into());
        d.fields.insert("drawing_number".into(), "FCS-1708-E-001".into());
        d.fields.insert("customer".into(), "ACME".into());
        d.fields.insert("status".into(), "Draft".into());
    }
    h.run_steps(2);
    take(&h, &deltas, "019-projectinfo.png");
    let before = head(&mut h);
    click(&mut h, "ecad.projectprops.ok");
    assert_eq!(head(&mut h), before + 1, "OK is one transaction");
    assert!(h.state().dialogs.project_props.is_none());
    assert_eq!(ecad_electrical::pages::frames::project_text(&doc(&mut h), "customer").as_deref(), Some("ACME"));
    crate::pages::project_panel::project_info(&mut h);
    click(&mut h, "ecad.projectprops.cancel");
    assert_eq!(head(&mut h), before + 1, "Cancel writes nothing");

    // Project settings: the reference style and the tag digits in one transaction; `u` undoes both.
    crate::pages::project_panel::project_settings(&mut h, ecad_app::settings::Section::References);
    {
        let d = h.state_mut().dialogs.project_props.as_mut().unwrap();
        assert_eq!(d.popout, sheets::Popout::Settings);
        d.style = ecad_electrical::pages::commands::sheets::ReferenceStyleWord::Column;
        d.padding = "3".into();
    }
    h.run_steps(2);
    take(&h, &deltas, "019-projectsettings.png");
    let before = head(&mut h);
    click(&mut h, "ecad.projectprops.ok");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let d = doc(&mut h);
    assert_eq!((d.settings().reference_style(), d.settings().tag_padding()), (ecad_model::ReferenceStyle::PageColumn, 3));
    let references = ecad_electrical::references::cables::markers_on_page(&d, field, &ecad_engine::styles::draw::LOOK);
    assert_eq!(references.first().map(|m| m.text.as_str()), Some("/100.2"), "the column");
    ok(&mut h, "u");
    assert_eq!(doc(&mut h).settings().reference_style(), ecad_model::ReferenceStyle::PageZone, "undo: back to the default, 2/B5");

    // Folders: New folder (renamed in place), a page into it, fold; one transaction each.
    let before = head(&mut h);
    click(&mut h, project_panel::NEW_FOLDER);
    assert_eq!(head(&mut h), before + 1);
    type_focused(&mut h, "Schematic layouts");
    assert_eq!(head(&mut h), before + 2, "the rename is its own transaction");
    let folder: FolderId = doc(&mut h).folder_order()[0];
    h.state_mut().panel_action(Action::MoveInto { pages: vec![field], folder: Some(folder), index: None });
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 3);
    assert!(h.query_by_label("Folder Schematic layouts: 1 page").is_some());
    h.state_mut().panel_action(Action::NewFolder(None));
    h.run_steps(2);
    type_focused(&mut h, "Terminal strips");
    h.run_steps(2);
    take(&h, &deltas, "019-tree.png");
    click(&mut h, "Folder Schematic layouts: 1 page");
    assert!(h.state().panel.folded.contains(&folder), "a click folds (nothing recorded)");
    assert!(h.query_by_label("Page 2: Field").is_none(), "folded away");
    click(&mut h, "Folder Schematic layouts: 1 page");
    // The tree's order: pages first, then folders.
    let rows: Vec<String> = h.state().panel.rows().iter().map(|r| r.title.clone()).collect();
    assert_eq!(rows, ["Supply", "Spare", "Field"]);
    let _ = spare;

    // A device selected: its section.
    click(&mut h, "Page 100: Supply");
    ok(&mut h, r#"place {"symbol":"coil","at":[200,100]}"#);
    let sym = {
        let t = h.state_mut();
        t.cad.session.doc().unwrap().model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).last().unwrap().handle
    };
    let _ = sym;
    let coil_items: Vec<_> = {
        let d = doc(&mut h);
        let c = d.components_tagged("-K01")[0];
        d.representations_of(ecad_model::Subject::Device(c)).flat_map(|(_, r)| r.items.clone()).collect()
    };
    let handles: Vec<_> = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let page = p.active_page().unwrap();
            coil_items.iter().filter_map(|i| p.pages[&page].map.item(*i)).collect::<Vec<_>>()
        })
        .unwrap()
    };
    h.state_mut().cad.session.set_selection(handles);
    h.run_steps(3);
    let view = h.state().props.lock().unwrap().view.clone();
    assert_eq!(view.sections.first().map(|s| s.title.as_str()), Some("ECAD · DEVICE -K01"));
    let before = head(&mut h);
    type_into(&mut h, "ecad.props.device.description", "Main contactor");
    assert_eq!(head(&mut h), before + 1);
    take(&h, &deltas, "019-props-device.png");
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(2);

    // Revisions (the panel's Revisions popout): the pending row, Issue Rev 1 (asks first), the
    // title block, Reopen Rev 1.
    let p = h.state().project().unwrap().clone();
    crate::pages::project_panel::revisions(&mut h);
    {
        let r = h.state_mut().dialogs.revisions.as_mut().unwrap();
        assert_eq!(r.pending[0], "1");
        assert!(!r.can_issue(), "Rev and Description first");
    }
    let before = head(&mut h);
    type_into(&mut h, "ecad.revisions.pending.description", "First issue");
    type_into(&mut h, "ecad.revisions.pending.drawn", "CVA");
    assert_eq!(head(&mut h), before + 2, "one transaction per field");
    take(&h, &deltas, "019-revisions.png");
    // The question's own Issue (the ribbon has one too).
    crate::pages::project_panel::brought(&mut h, "ecad.revisions.issue", "Issue");
    assert_eq!(head(&mut h), before + 3);
    let (label, ops) = crate::pages::project_panel::last_ops(&mut h);
    assert_eq!(label, "Issue Rev 1: First issue");
    assert!(
        ops.iter().any(|o| matches!(o, Op::NameVersion { name, .. } if *name == ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 })))
    );
    h.state_mut().dialogs.revisions = None;
    // The title block, zoomed.
    let _ = h.state_mut().cad.run("zoom", serde_json::json!({"mode": "window", "p1": [-5, -60], "p2": [405, 20]}));
    h.run_steps(3);
    take(&h, &deltas, "019-titleblock.png");

    // A wire after the issue; Open Rev 1 shows the page without it, under the revision bar.
    ok(&mut h, r#"wire {"points":[[0,150],[30,150]]}"#);
    h.state_mut().open_revisions();
    h.run_steps(2);
    click(&mut h, "ecad.revisions.open.1");
    h.state_mut().dialogs.revisions = None;
    h.run_steps(3);
    assert!(h.state().panel.revision.as_deref().is_some_and(|b| b.starts_with("Rev 1")), "the bar");
    click(&mut h, "Page 100: Supply");
    let title = h.state().dialogs.preview.as_ref().map(|v| v.title.clone()).unwrap_or_default();
    assert!(title.starts_with("Rev 1 · page 100: Supply"), "{title}");
    take(&h, &deltas, "019-rev-open.png");
    assert_eq!(active(&mut h), Some(supply), "the live page stays");
    click(&mut h, project_panel::BACK_TO_CURRENT);
    assert!(h.state().panel.revision.is_none());
    let _ = p;

    // A plain `u` across the issue stops and asks; Undo the issue removes the release mark.
    ok(&mut h, "u"); // The wire
    let before = head(&mut h);
    let _ = h.state_mut().submit_command("u");
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "stopped");
    assert!(h.query_by_label("Undo the issue").is_some(), "the question");
    click(&mut h, "Undo the issue");
    assert!(!doc(&mut h).versions().contains_key(&ecad_model::PointName::Revision(ecad_model::Rev { stage: 0, n: 1 })));
    let _ = sheets::ISSUE_UNDO_ID;
}

/// The demo project (`cargo xtask demo <file>`) on its A3 sheets, for a person to look at: run with
/// `ECAD_DEMO_FILE` set to the file and `ECAD_TESTER_SHOTS` to a folder (one screenshot per page).
/// Does nothing without `ECAD_DEMO_FILE`.
#[test]
fn the_demo_on_its_sheets() {
    let Some(file) = std::env::var_os("ECAD_DEMO_FILE") else { return };
    ecad_engine::install();
    let mut t = App::with_file(None, &file.to_string_lossy()).unwrap();
    t.dismiss_notice();
    let deltas: Deltas = Default::default();
    let mut h = build(t, Some(deltas.clone()));
    let pages = doc(&mut h).page_order().to_vec();
    for (i, p) in pages.iter().enumerate() {
        h.state_mut().show_page(*p).unwrap();
        h.state_mut().cad.run("zoom", serde_json::json!({"mode": "extents"})).unwrap();
        h.run_steps(4);
        take(&h, &deltas, &format!("019-demo-p{}.png", i + 1));
    }
}

/// The open Revisions dialog follows changes made elsewhere (a typed command, undo and
/// redo), keeping what the user typed and has not sent.
#[test]
fn the_revisions_dialog_follows_undo_and_redo() {
    let mut h = build(new_app(), None);
    let _ = fixture_p(&mut h);
    crate::pages::project_panel::revisions(&mut h);
    ok(&mut h, r#"revision {"description":"First issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    h.run_steps(2);
    assert_eq!(h.state().dialogs.revisions.as_ref().map(|d| d.issued.len()), Some(1), "Rev 1 listed");
    h.state_mut().dialogs.revisions.as_mut().unwrap().pending[2] = "typed, not sent".into();
    ok(&mut h, "undoissue {}");
    h.run_steps(2);
    let d = h.state().dialogs.revisions.clone().unwrap();
    assert!(d.issued.is_empty(), "the undone issue is gone from the dialog");
    assert_eq!(d.pending[2], "typed, not sent", "unsent typing kept");
    ok(&mut h, "redo");
    h.run_steps(2);
    assert_eq!(h.state().dialogs.revisions.as_ref().map(|d| d.issued.len()), Some(1), "redo brings it back");
}

/// The Project info and Project settings popouts size to their content: they reach their size in
/// a few frames and keep it, never growing a row a frame down to the window's bottom (which a tall
/// window would show). They are Settings ▸ Project's tabs: their OK row stays put.
#[test]
fn the_project_popouts_keep_their_size() {
    let mut h = build(new_app(), None);
    let tall = 2000.0;
    h.set_size(egui::vec2(1920.0, tall));
    h.run_steps(3);
    let routes: [(&str, fn(&mut Harness<'static, App>)); 2] = [
        ("Project info", crate::pages::project_panel::project_info),
        ("Project settings", |h| crate::pages::project_panel::project_settings(h, ecad_app::settings::Section::Tags)),
    ];
    for (label, open) in routes {
        open(&mut h);
        assert!(h.state().shell.settings_open, "{label} opens Settings");
        let rect = |h: &Harness<'static, App>| h.query_by_id("ecad.projectprops.ok").map(|n| n.rect());
        h.run_steps(4);
        let settled = rect(&h).unwrap_or_else(|| panic!("{label} is open"));
        let mut rects = Vec::new();
        for _ in 0..30 {
            h.run_steps(1);
            rects.push(rect(&h));
        }
        assert!(rects.iter().all(|x| *x == Some(settled)), "{label}: {settled:?} then {rects:?}");
        // OK and Cancel sit at the foot, inside Settings' panel: a click reaches them.
        let panel = h.get_by_label(ecad_app::settings::TITLE).rect();
        assert!(panel.contains_rect(settled), "{label}: OK at {settled:?} inside Settings {panel:?}");
        click(&mut h, "ecad.projectprops.cancel");
        assert!(h.state().dialogs.project_props.is_none(), "{label} closed");
        assert!(!h.state().shell.settings_open, "Cancel closes Settings");
    }
}
