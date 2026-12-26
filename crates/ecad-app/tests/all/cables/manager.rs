//! The cable manager: Project ▸ Cables' + Cable, the not-drawn state, the editable
//! Details pane and Remove, headless on the demo project. With `ECAD_TESTER_SHOTS`
//! set, writes screenshots of the list, an undrawn cable's details and a refused remove.
//!
//! The cable manager in the app: Project ▸ Cables' + Cable, an edit from the
//! Details pane and Remove are each one transaction with an exact undo and redo; Remove of a drawn
//! cable writes nothing and offers a Go to that shows its page; the slash picker lists New cable,
//! then not-drawn cables, then drawn ones. Headless on the demo project.

use crate::canvas::mouse::{Collect, Deltas};
use crate::common::ById;
use crate::pages::project_panel::{doc, head, ok, rev3_app as new_app};
use ecad_app::cables::editor::Ask;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_electrical::cables::CableField;
use ecad_electrical::cables::Side;
use ecad_electrical::cables::commands::cables::CablenewParams;
use ecad_model::{CableId, Document};
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn harness(deltas: Deltas) -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .renderer(Collect(deltas))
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
    h
}

fn demo(h: &mut H, dir: &std::path::Path) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
}

fn selected_cable(h: &H) -> Option<ecad_model::CableId> {
    let v = &h.state().dialogs.reports.as_ref()?.cables;
    v.selected().and_then(|k| v.ids.get(k).copied())
}

fn shot(h: &H, deltas: &Deltas, name: &str) {
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(h, deltas, &out.join(name));
    }
}

/// The Cables table takes typing as Potentials and Structure do: a cable's length typed on its picked cell is
/// one `cableedit`, and Ctrl+Z in the workspace takes it back.
#[test]
fn a_cable_cell_takes_typing_and_ctrl_z_undoes_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-cable-cell-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    demo(&mut h, &dir);
    let w01 = doc(&mut h).cables().iter().find(|(_, c)| c.tag() == Some("-W01")).map(|(id, _)| *id).expect("-W01");
    let row = h
        .query_all_by_role(egui::accesskit::Role::Row)
        .find(|n| {
            use egui_kittest::kittest::NodeT;
            n.accesskit_node().label().is_some_and(|l| l.contains("-W01"))
        })
        .expect("-W01's row")
        .rect();
    crate::common::click(&mut h, egui::pos2(row.left() + 24.0, row.center().y));
    h.run_steps(2);
    assert_eq!(selected_cable(&h), Some(w01));
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.cursor_col = Some(ecad_app::cables::list::LENGTH);
    h.run_steps(1);
    let n = head(&mut h);
    let was = doc(&mut h).cables()[&w01].properties.get("length").cloned();
    assert_ne!(was.as_deref(), Some("25"));
    h.event(egui::Event::Text("25".into()));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(doc(&mut h).cables()[&w01].length.map(|l| l.to_string()).as_deref(), Some("25"), "the typed length");
    assert_eq!(head(&mut h), n + 1, "one cableedit");
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::Z);
    h.run_steps(6);
    assert_eq!(doc(&mut h).cables()[&w01].properties.get("length"), was.as_ref(), "Ctrl+Z in the Cables workspace undoes it");
}

#[test]
fn plus_cable_builds_a_cable_not_drawn_and_its_details_edit_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-059-ui-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    // These steps look rows up by their text, whichever page they would be on: the list scrolls.
    h.state_mut().long_lists_command("ui.longlists scroll");
    demo(&mut h, &dir);
    let before = doc(&mut h).cables().len();
    // The ribbon's Add cable: a cable at once, selected, its details open, no dialog.
    h.get_by_label("Add cable").click();
    h.run_steps(8);
    let d = doc(&mut h);
    assert_eq!(d.cables().len(), before + 1);
    let k = selected_cable(&h).expect("the new cable is selected");
    assert!(d.cables()[&k].cores.is_empty());
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.details, "its details are open");
    assert!(h.query_all_by_label_contains("not drawn").next().is_some(), "the not drawn badge");
    // (The old footer's "n not drawn" count is gone: each row says it, nothing is said twice.)
    assert!(h.query_by_id("ecad.project.detail.cable.tag").is_some(), "the Tag box");
    // The rail says Cable (Properties has one shape: no tabs of its own); the Rating section is shown with
    // its note when there is nothing to rate.
    assert_eq!(ecad_app::inspector::shows_word(h.state_mut()), "Cable");
    assert!(h.query_all_by_label_contains("Set a cable type to rate").next().is_some(), "the Rating note");
    assert!(h.query_by_id("ecad.project.detail.cable.drawn").is_some(), "Not drawn yet");
    // Typing a length commits one cableedit on Enter.
    let n = h.get_by_id("ecad.project.detail.cable.length");
    n.focus();
    h.run_steps(1);
    h.get_by_id("ecad.project.detail.cable.length").type_text("12");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(doc(&mut h).cables()[&k].length.map(|l| l.to_string()).as_deref(), Some("12"));
    // The Cores box is in Identity (typed here, else the type's). A bad value is refused: nothing written, the words shown.
    assert!(h.query_by_id("ecad.project.detail.cable.cores").is_some());
    let n = h.get_by_id("ecad.project.detail.cable.length");
    n.focus();
    h.run_steps(1);
    h.event(eframe::egui::Event::Key { key: Key::A, physical_key: None, pressed: true, repeat: false, modifiers: eframe::egui::Modifiers::COMMAND });
    h.get_by_id("ecad.project.detail.cable.length").type_text("x");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(doc(&mut h).cables()[&k].length.map(|l| l.to_string()).as_deref(), Some("12"), "the length is kept");
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.edit.error.is_some(), "the refusal is shown");
    // A planned end and a shield, through the commands the boxes run.
    ok(
        &mut h,
        &format!(
            r#"cableedit {{"cable":"{}","set":{{"cores":"4G","shield":"overall","from":{{"location":"+CAB1"}},"to":{{"location":"+FIELD","gland":"M20"}}}}}}"#,
            k.hex()
        ),
    );
    h.run_steps(8);
    assert!(h.query_all_by_label_contains("+FIELD (planned)").next().is_some(), "the list shows the planned end");
    shot(&h, &deltas, "059-undrawn-details.png");
    shot(&h, &deltas, "059-list.png");
    // The ribbon's Assign, for the cable not drawn: the slash starts in the drawing with it picked; Esc
    // writes nothing.
    let at = head(&mut h);
    h.get_by_label("Assign").click();
    h.run_steps(8);
    assert!(h.state().slash_running(), "Cable slash runs");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert_eq!(head(&mut h), at, "Esc writes nothing");
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    // Remove: a cable not drawn goes at once; undo brings it back.
    h.state_mut().cable_ask(k, ecad_app::cables::editor::Ask::Remove);
    h.run_steps(4);
    assert!(!doc(&mut h).cables().contains_key(&k));
    ok(&mut h, "u");
    h.run_steps(4);
    assert!(doc(&mut h).cables().contains_key(&k));
}

#[test]
fn removing_a_drawn_cable_is_refused_with_a_go_to_per_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-059-rm-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    demo(&mut h, &dir);
    let d = doc(&mut h);
    let w01 = d.cables_tagged("-W01")[0];
    let k = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == w01).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([k]);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.details = true;
    h.run_steps(8);
    let head = doc(&mut h).cables().len();
    crate::shell::on_the_demo::button(&h, ecad_app::cables::editor::REMOVE).click();
    h.run_steps(6);
    assert_eq!(doc(&mut h).cables().len(), head, "nothing removed");
    let refused = h.state().dialogs.reports.as_ref().unwrap().cables.edit.refused.clone().expect("refused");
    assert!(refused.0.contains("-W01 is drawn on") && refused.0.contains("Delete it on its page."), "{refused:?}");
    assert!(!refused.1.is_empty(), "a Go to per page");
    assert!(h.query_by_id("ecad.lists.cables.remove.refused").is_some());
    // The Checks tab lists -W01's own rows (its open core) with a Go to.
    let rows = h.state().dialogs.reports.as_ref().unwrap().cables.cable_checks.clone();
    assert!(rows.iter().any(|(c, _)| c.kind == ecad_electrical::checks::Kind::CoreOpen), "{rows:?}");
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.detail_tab = 1;
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("-W01 GNYE").next().is_some(), "the Checks tab lists it");
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.detail_tab = 0;
    h.run_steps(2);
    shot(&h, &deltas, "059-remove-refused.png");
}

/// Assign in the drawing starts Cable slash with the cable picked; the
/// right panel's Cable picker lists New cable, then the cables not drawn; Esc writes nothing.
#[test]
fn assign_in_the_drawing_starts_the_slash_with_the_cable_picked() {
    let tmp = tempfile::Builder::new().prefix("ecad-059-slash-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    demo(&mut h, &dir);
    ok(&mut h, r#"cablenew {"tag":"-W05","cores":"4G1.5","from":{"location":"+CAB1"},"to":{"location":"+FIELD"}}"#);
    let d = doc(&mut h);
    let k = d.cables_tagged("-W05")[0];
    let head = d.cables().len();
    h.state_mut().assign_in_drawing(k);
    h.run_steps(8);
    assert!(h.state().slash_running(), "Cable slash runs");
    let p = h.state().shell.slash_picker.clone();
    assert_eq!(p.labels.first().map(String::as_str), Some(ecad_app::inspector::slash_picker::NEW_CABLE));
    assert!(p.labels.iter().any(|l| l.contains("Not drawn: -W05")), "{:?}", p.labels);
    assert_eq!(p.items.get(p.picked.wrapping_sub(1)).map(|i| i.cable), Some(k), "-W05 is picked");
    assert!(h.query_by_id(ecad_app::inspector::slash_picker::NAME).is_some(), "the picker is shown");
    shot(&h, &deltas, "059-slash-picker.png");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(!h.state().slash_running());
    assert_eq!(doc(&mut h).cables().len(), head, "Esc writes nothing");
}

/// A command left running in Draw ends when the workspace shown has no page: after Assign starts the slash,
/// Library ▸ Title blocks ▸ Duplicate works at once, with no "finish or cancel the current command first".
#[test]
fn leaving_the_page_ends_the_running_command() {
    let tmp = tempfile::Builder::new().prefix("ecad-059t-leave-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    demo_in_temp(&mut h, tmp.path());
    ok(&mut h, r#"cablenew {"tag":"-W05","cores":"4G","from":{"location":"+CAB1"},"to":{"location":"+FIELD"}}"#);
    let k = doc(&mut h).cables_tagged("-W05")[0];
    h.state_mut().assign_in_drawing(k);
    h.run_steps(8);
    assert!(h.state().slash_running(), "Cable slash runs");
    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    assert!(!h.state().slash_running() && h.state().cad.session.running.is_none(), "no command waits unseen");
    h.get_by_id(&format!("{}.a3", ecad_app::title_blocks::inspector::DUPLICATE)).click();
    h.run_steps(4);
    assert!(h.state().library.tb.draft.is_some(), "Duplicate works at once");
}

/// A cable with a type keeps its type and its cores: the ribbon's Mark spare (Remove is greyed, saying so) sets the
/// picked core aside as spare in one step, and Undo puts it back in use; the earth core is refused in words.
#[test]
fn mark_spare_keeps_a_typed_cable_and_its_type() {
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let tmp = tempfile::Builder::new().prefix("ecad-059t-spare-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    demo_in_temp(&mut h, tmp.path());
    ok(&mut h, r#"setstyle {"catalogue":"cable","new":true,"name":"T 4G1.5","fields":{"size":"1.5","core_colours":"BN,BK,GY,GNYE"}}"#);
    let ty = ecad_model::registry::styles::rows(&doc(&mut h), &ecad_electrical::styles::cable::CATALOGUE)[0].id.text();
    ok(&mut h, &format!(r#"cablenew {{"tag":"-W09","cable_type":"{ty}"}}"#));
    let w09 = doc(&mut h).cables_tagged("-W09")[0];
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == w09).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    let core_row = |h: &mut H, core: &str| {
        let row = h
            .query_all_by_role(Role::Row)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(core)))
            .unwrap_or_else(|| panic!("the core row {core}"));
        row.click();
        h.run_steps(4);
    };
    let spare = |h: &mut H, label: &str| doc(h).cables()[&w09].cores.iter().any(|m| m.label_str() == Some(label) && m.is_spare());
    let kept = |h: &mut H| {
        let d = doc(h);
        (d.cables()[&w09].cable_type.clone(), ecad_electrical::styles::cable::offer(&d, w09).map(|o| o.0))
    };
    let before = kept(&mut h);
    core_row(&mut h, "2");
    let remove_disabled = crate::shell::on_the_demo::ribbon_greyed(&h, "Remove");
    assert!(remove_disabled, "Remove is greyed for a typed cable's core");
    let n = head(&mut h);
    h.query_all_by_label("Mark spare").find(|n| n.accesskit_node().role() == Role::Button).expect("Mark spare").click();
    h.run_steps(6);
    assert_eq!(head(&mut h), n + 1, "one step");
    assert!(spare(&mut h, "2"), "core 2 is spare");
    assert_eq!(kept(&mut h), before, "the type and the cores stay");
    ok(&mut h, "u");
    h.run_steps(4);
    assert!(!spare(&mut h, "2"), "Undo puts it back in use");
    // The earth core is refused, in words.
    core_row(&mut h, "GNYE");
    let n = head(&mut h);
    h.query_all_by_label("Mark spare").find(|n| n.accesskit_node().role() == Role::Button).expect("Mark spare").click();
    h.run_steps(6);
    assert_eq!(head(&mut h), n, "nothing written");
    let said = h.state().dialogs.reports.as_ref().unwrap().cables.core_refusal.clone().unwrap_or_default();
    assert!(said.contains("earth (PE)"), "{said}");
}

fn demo_in_temp(h: &mut H, dir: &std::path::Path) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
}

fn last_label(h: &mut H) -> String {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.log().last().map(|x| x.label.to_string()).unwrap_or_default()).unwrap()
}

/// `act` is one transaction labelled `label`; `u` restores `before` exactly and `redo` the after.
fn one_exact(h: &mut H, label: &str, act: impl FnOnce(&mut H)) -> Document {
    let before = doc(h);
    let n = head(h);
    act(h);
    h.run_steps(6);
    assert_eq!(head(h), n + 1, "{label}: one transaction");
    assert_eq!(last_label(h), label);
    let after = doc(h);
    ok(h, "u");
    h.run_steps(4);
    assert!(doc(h) == before, "{label}: undo is exact");
    ok(h, "redo");
    h.run_steps(4);
    assert!(doc(h) == after, "{label}: redo is exact");
    after
}

#[test]
fn plus_cable_edit_and_remove_are_one_transaction_each_with_exact_undo() {
    let tmp = tempfile::Builder::new().prefix("ecad-059t-tx-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    demo_in_temp(&mut h, tmp.path());
    let before: Vec<CableId> = doc(&mut h).cables().keys().copied().collect();
    let after = one_exact(&mut h, "Create cable", |h| {
        h.get_by_label("Add cable").click();
        h.run_steps(8);
        let made = h.state().dialogs.reports.as_ref().and_then(|r| r.cables.selected().and_then(|i| r.cables.ids.get(i).copied()));
        assert!(made.is_some_and(|k| !before.contains(&k)), "the new cable is selected at once");
    });
    let k = *after.cables().keys().find(|k| !before.contains(k)).expect("a new cable");
    assert!(after.cables()[&k].cores.is_empty(), "not drawn");
    one_exact(&mut h, "Edit cable", |h| h.state_mut().cable_ask(k, Ask::edit(CableField::Length, CablenewParams::one(CableField::Length, "12"))));
    one_exact(&mut h, "Edit cable", |h| {
        h.state_mut().cable_ask(k, Ask::edit(CableField::Gland(Side::To), CablenewParams::one(CableField::Gland(Side::To), "M20")))
    });
    // A bad value: nothing written, the words kept for the row.
    let n = head(&mut h);
    h.state_mut().cable_ask(k, Ask::edit(CableField::Length, CablenewParams::one(CableField::Length, "x")));
    h.run_steps(4);
    assert_eq!(head(&mut h), n);
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.edit.error.is_some());
    let gone = one_exact(&mut h, "Remove cable", |h| h.state_mut().cable_ask(k, Ask::Remove));
    assert!(!gone.cables().contains_key(&k));
}

#[test]
fn removing_a_drawn_cable_writes_nothing_and_its_go_to_shows_the_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-059t-rm-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    demo_in_temp(&mut h, tmp.path());
    let d = doc(&mut h);
    let w01 = d.cables_tagged("-W01")[0];
    let n = head(&mut h);
    h.state_mut().cable_ask(w01, Ask::Remove);
    h.run_steps(6);
    assert_eq!(head(&mut h), n, "nothing written");
    assert!(doc(&mut h) == d);
    let (words, pages) = h.state().dialogs.reports.as_ref().unwrap().cables.edit.refused.clone().expect("refused");
    assert!(words.contains("-W01 is drawn on"), "{words}");
    assert!(!pages.is_empty());
    let page = pages[0].0;
    h.state_mut().cable_ask(w01, Ask::Go(page));
    h.run_steps(8);
    assert_eq!(h.state().panel.active, Some(page), "Go to shows the page it is drawn on");
    assert_eq!(head(&mut h), n, "Go to writes nothing");
}

#[test]
fn the_slash_picker_lists_new_cable_then_not_drawn_then_drawn() {
    let tmp = tempfile::Builder::new().prefix("ecad-059t-pick-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    demo_in_temp(&mut h, tmp.path());
    ok(&mut h, r#"cablenew {"tag":"-W08","cores":"4G"}"#);
    ok(&mut h, r#"cablenew {"tag":"-W07"}"#);
    let d = doc(&mut h);
    let k = d.cables_tagged("-W08")[0];
    let n = head(&mut h);
    h.state_mut().assign_in_drawing(k);
    h.run_steps(8);
    assert!(h.state().slash_running());
    let p = h.state().shell.slash_picker.clone();
    assert_eq!(p.labels.first().map(String::as_str), Some(ecad_app::inspector::slash_picker::NEW_CABLE));
    let first_drawn = p.items.iter().position(|i| i.drawn).unwrap_or(p.items.len());
    assert!(p.items[..first_drawn].iter().all(|i| !i.drawn) && p.items[first_drawn..].iter().all(|i| i.drawn), "not drawn first: {:?}", p.labels);
    let tags: Vec<&str> = p.items[..first_drawn].iter().map(|i| i.tag.as_str()).collect();
    assert!(tags.contains(&"-W07") && tags.contains(&"-W08"), "{tags:?}");
    assert_eq!(p.items.get(p.picked.wrapping_sub(1)).map(|i| i.cable), Some(k), "-W08 picked");
    // Picking New cable instead, then Esc: nothing written.
    h.state_mut().slash_pick(0);
    h.run_steps(3);
    assert_eq!(h.state().shell.slash_picker.picked, 0);
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(!h.state().slash_running());
    assert_eq!(head(&mut h), n, "Esc writes nothing");
}

/// The ribbon's Remove takes what the person last clicked: a core picked in Cores leaves the cable's offer
/// (the cable stays), a G cable's earth core is refused in words, and a cable picked in Cables goes.
#[test]
fn remove_takes_the_picked_core_and_keeps_the_cable() {
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::NodeT;
    let tmp = tempfile::Builder::new().prefix("ecad-059t-core-").tempdir().unwrap();
    let mut h = harness(Deltas::default());
    // Rows are looked up by their text, whichever page they would be on: the list scrolls.
    h.state_mut().long_lists_command("ui.longlists scroll");
    demo_in_temp(&mut h, tmp.path());
    ok(&mut h, r#"cablenew {"tag":"-W07","cores":"BN,BK,GY"}"#);
    ok(&mut h, r#"cablenew {"tag":"-W08","cores":"4G"}"#);
    let (w07, w08) = {
        let d = doc(&mut h);
        (d.cables_tagged("-W07")[0], d.cables_tagged("-W08")[0])
    };
    let pick = |h: &mut H, k: CableId| {
        let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
        h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
        h.run_steps(6);
    };
    // A row by its first cell (a core's label, or a cable's tag).
    let core_row = |h: &mut H, core: &str| {
        let row = h
            .query_all_by_role(Role::Row)
            .find(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(core)))
            .unwrap_or_else(|| panic!("the core row {core}"));
        row.click();
        h.run_steps(4);
    };
    let remove = |h: &mut H| {
        crate::shell::on_the_demo::button(h, "Remove").click();
        h.run_steps(6);
    };
    let cores = |h: &mut H, k: CableId| doc(h).cables()[&k].offer.as_ref().map(ToString::to_string);
    // A listed core: the cable stays, the core leaves its offer, in one transaction.
    pick(&mut h, w07);
    core_row(&mut h, "BK");
    let before = head(&mut h);
    remove(&mut h);
    assert!(doc(&mut h).cables().contains_key(&w07), "the cable stays");
    assert_eq!(cores(&mut h, w07).as_deref(), Some("BN, GY"));
    assert_eq!(head(&mut h), before + 1, "one transaction");
    // The earth core of a G cable stays: refused in words that say why, nothing written.
    pick(&mut h, w08);
    core_row(&mut h, "GNYE");
    let before = head(&mut h);
    remove(&mut h);
    assert_eq!(head(&mut h), before, "nothing written");
    let said = h.state().dialogs.reports.as_ref().unwrap().cables.core_refusal.clone().unwrap_or_default();
    assert!(said.contains("earth (PE)") && said.contains("stays in use"), "the earth's reason: {said}");
    // A numbered middle core goes as its message says: the rest become a list without it.
    core_row(&mut h, "2");
    remove(&mut h);
    assert_eq!(cores(&mut h, w08).as_deref(), Some("1, 3, GNYE"), "core 2 left, the others kept");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    // The cable clicked last, in Cables: Remove takes the cable.
    core_row(&mut h, "-W08");
    remove(&mut h);
    assert!(!doc(&mut h).cables().contains_key(&w08), "the cable goes");
}

/// Assign for a cable planned from +CP1, whose only page with that location is its panel layout page: the slash
/// starts in Draw on a schematic page, never on the layout page.
#[test]
fn assign_never_slashes_on_a_panel_layout_page() {
    let mut h = harness(Deltas::default());
    let page1 = doc(&mut h).page_order()[0];
    let k = h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    h.state_mut().cad.run("setprop", serde_json::json!({"device": k["device"], "key": "location", "value": "+CP1"})).unwrap();
    h.state_mut().cad.run("newpage", serde_json::json!({"location": "+CP1"})).unwrap();
    ok(&mut h, r#"cablenew {"tag":"-W09","cores":"3G","from":{"location":"+CP1"},"to":{"location":"+FIELD"}}"#);
    let w09 = doc(&mut h).cables_tagged("-W09")[0];
    h.state_mut().assign_in_drawing(w09);
    h.run_steps(6);
    assert_eq!(h.state().shell.state.workspace, ecad_app::shell::Workspace::Draw);
    assert_eq!(h.state().panel.active, Some(page1), "the schematic page, not +CP1's layout page");
    assert!(h.state().slash_running(), "Cable slash runs");
}

/// With no cable type in the project, a cable's Properties says where one is made, and the link opens
/// Settings ▸ Standards on the cable types.
#[test]
fn no_cable_type_yet_links_to_where_one_is_made() {
    let mut h = harness(Deltas::default());
    ok(&mut h, r#"cablenew {"tag":"-W11","cores":"3G"}"#);
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = doc(&mut h).cables_tagged("-W11")[0];
    let i = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == k).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([i]);
    h.run_steps(6);
    let link = "No cable types yet: make one in Settings ▸ Standards ▸ Cable types";
    h.get_by_label(link).click();
    h.run_steps(4);
    assert!(h.state().shell.settings_open, "Settings opens");
    assert_eq!(h.state().settings.section, ecad_app::settings::Section::Standards);
    assert!(h.query_by_id("ecad.standards.catalogue.cable").is_some(), "on the cable types");
}

/// The cable picked stays picked when its new tag, or another cable's deletion, moves the rows.
#[test]
fn the_same_cable_stays_picked_when_the_rows_move() {
    let mut h = harness(Deltas::default());
    let tmp = tempfile::tempdir().unwrap();
    demo(&mut h, tmp.path());
    for tag in ["-W01A", "-W01B", "-W01C"] {
        ok(&mut h, &format!(r#"cablenew {{"tag":"{tag}","cores":"3G"}}"#));
    }
    h.run_steps(4);
    let [a, b] = ["-W01A", "-W01B"].map(|t| doc(&mut h).cables_tagged(t)[0]);
    let row = |h: &H| h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == b).unwrap();
    let at = row(&h);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([at]);
    h.run_steps(4);
    h.state_mut().cad.run("cableremove", serde_json::json!({"cable": a.hex()})).unwrap();
    h.run_steps(4);
    assert_ne!(row(&h), at, "the row moved up");
    assert_eq!(selected_cable(&h), Some(b), "after a deletion above it");
    h.state_mut().cad.run("cableedit", serde_json::json!({"cable": b.hex(), "set": {"tag": "-W99"}})).unwrap();
    h.run_steps(4);
    assert_eq!(selected_cable(&h), Some(b), "after a new tag moved it");
}

/// A cable type typed in the Cables table: the name of a type in another case and spacing finds it, and any other name is
/// offered as a new type in Properties, made and set on the cable by Enter alone.
#[test]
fn a_type_name_no_type_has_is_offered_as_a_new_type() {
    use ecad_electrical::styles::cable::{CATALOGUE, type_offer};
    const BOX: &str = "ecad.project.detail.cable.new_type";
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let k = super::custom::at_w01(&mut h);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    r.cables.details = false;
    h.run_steps(4);
    let type_name = |h: &mut H, name: &str| {
        use egui_kittest::kittest::NodeT;
        let mut rows = h.query_all_by_role(egui::accesskit::Role::Row);
        let at = rows.find(|n| n.accesskit_node().label().is_some_and(|l| l.contains("-W01"))).expect("-W01's row").rect();
        drop(rows);
        crate::common::click(h, egui::pos2(at.left() + 24.0, at.center().y));
        h.run_steps(2);
        h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.cursor_col = Some(ecad_app::cables::list::TYPE);
        h.run_steps(1);
        h.event(egui::Event::Text(name.into()));
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(8);
    };
    let before = doc(&mut h);

    type_name(&mut h, "Site 7G1.5");
    assert_eq!(h.get_by_id(BOX).value().as_deref(), Some("Site 7G1.5"), "the name is filled in");
    assert_eq!(doc(&mut h), before, "nothing is made yet");
    shot(&h, &deltas, "new-cable-type.png");
    h.key_press(Key::Escape);
    h.run_steps(6);
    assert!(h.query_by_id(BOX).is_none());

    type_name(&mut h, "Site 7G1.5");
    h.get_by_id(ecad_app::cables::list::FILTER).click();
    h.run_steps(6);
    assert!(h.query_by_id(BOX).is_none());
    assert_eq!(doc(&mut h), before, "neither Esc nor a click elsewhere changes anything");

    type_name(&mut h, "Site 7G1.5");
    h.key_press(Key::Enter);
    h.run_steps(8);
    let d = doc(&mut h);
    let made = d.cables()[&k].cable_type.clone().unwrap();
    assert_eq!(ecad_model::registry::styles::name(&d, &CATALOGUE, &made), "Site 7G1.5");
    assert_eq!(type_offer(&d, &made).map(|o| o.to_string()).as_deref(), Some("7G1.5"));
    assert!(h.query_by_id(BOX).is_none());

    let types = |d: &ecad_model::Document| ecad_model::registry::styles::rows(d, &CATALOGUE).len();
    type_name(&mut h, "h07rn-f  4G1.5");
    let after = doc(&mut h);
    assert_eq!(after.cables()[&k].cable_type, before.cables()[&k].cable_type, "the type it had, found by its name");
    assert_eq!(types(&after), types(&d), "no second type");
}
