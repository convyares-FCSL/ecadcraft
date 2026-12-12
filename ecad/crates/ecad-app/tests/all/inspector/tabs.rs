//! The inspector (Device, Layout and Checks tabs). The demo
//! project's contactor coil -K01 on page 2: the header, the Device tab's
//! folding sections, the Layout tab's placement and texts, the Checks tab's scopes, and the
//! screenshots (written only when `ECAD_TESTER_SHOTS` names a
//! folder and a wgpu adapter exists).

use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::inspector;
use ecad_app::shell::app::App;
use ecad_app::shell::state::RightTab;
use ecad_model::{RepresentationId, Subject};
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

/// One demo project open at a time: the demo's copies are one project to the store's lock.
static ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn harness(deltas: Option<crate::canvas::mouse::Deltas>) -> (H, std::path::PathBuf, std::sync::MutexGuard<'static, ()>) {
    let guard = ONE_AT_A_TIME.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    ecad_app::canvas::register_sheet_faces();
    let dir = std::env::temp_dir().join(format!("ecad-uiv3-b-{}-{}", std::process::id(), rand_suffix()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    let mut b = Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(vec2(1920.0, 1080.0));
    if let Some(d) = deltas {
        b = b.renderer(crate::canvas::mouse::Collect(d));
    }
    // The whole window, as the app's root `Ui` (the harness keeps an 8 px margin round its own).
    let mut h = b.build_ui_state(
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
    h.run_steps(4);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    (h, dir, guard)
}

/// A suffix so tests running at once use their own folders.
fn rand_suffix() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

/// The demo's -K01 coil (page 2).
fn coil(h: &mut H) -> RepresentationId {
    let d = doc(h);
    let k1 = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.ends_with("K01"))).map(|(id, _)| *id).expect("-K01");
    d.representations_of(Subject::Device(k1))
        .find(|(_, r)| ecad_electrical::devices::tags::rep_starter(&d, r).is_some_and(|s| s.key == ecad_electrical::symbols::StarterKey::Coil))
        .map(|(id, _)| id)
        .expect("its coil")
}

fn select_coil(h: &mut H, tab: RightTab) {
    let rep = coil(h);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector(tab);
    h.run_steps(5);
}

#[test]
fn the_device_tab_has_its_header_status_and_folding_sections() {
    let (mut h, dir, _one) = harness(None);
    // Tall enough that Properties shows Where it is drawn without scrolling.
    h.set_size(eframe::egui::vec2(1920.0, 1300.0));
    h.run_steps(2);
    select_coil(&mut h, RightTab::Device);
    let d = h.state().settings.inspector.device.clone().expect("the device's details");
    assert_eq!(d.tag, "-K01");
    assert_eq!(d.description, "Pump contactor");
    assert!(d.symbol_words.starts_with("coil"), "{}", d.symbol_words);
    // Header: the tag, then its words and a Row button (no collapse: the card's head folds it).
    assert!(h.query_by_label(inspector::HEAD_TITLE).is_some() && h.query_by_label(inspector::HEAD_SUB).is_some());
    assert!(h.query_by_label(inspector::ROW).is_some(), "the Row button");
    // The status of its own checks, then the five sections in the boards' order.
    assert!(h.query_by_label(inspector::OWN_CHECKS).is_some());
    let ys: Vec<f32> =
        ["identity", "parts", "drawn", "connections", "notes"].iter().map(|id| h.get_by_label(&inspector::section_name(id)).rect().top()).collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "in order: {ys:?}");
    // Where it is drawn: the coil first (this symbol), then its contacts.
    assert!(d.drawn.first().is_some_and(|r| r.this && r.pins.starts_with("Coil")), "{:?}", d.drawn);
    assert!(d.drawn.len() > 1, "its contacts: {:?}", d.drawn);
    // Connections: A1 and A2 on their wires.
    assert!(d.connections.iter().any(|c| c.pin == "A1") && d.connections.iter().any(|c| c.pin == "A2"), "{:?}", d.connections);
    // Description is set here (an input); Notes and attributes starts folded.
    assert!(h.query_by_label("ecad.props.device.description").is_some());
    // A folded section shows only its summary: Identity folded hides its fields.
    h.get_by_label(&inspector::section_name("identity")).click();
    h.run_steps(3);
    assert!(h.query_by_label("ecad.props.device.description").is_none(), "folded");
    h.get_by_label(&inspector::section_name("identity")).click();
    h.run_steps(3);
    assert!(h.query_by_label("ecad.props.device.description").is_some(), "open again");
    // A row of Where it is drawn goes to that symbol (a contact on another page: the page turns first).
    let contact = d.drawn.iter().position(|r| !r.this && r.rep.is_some() && !r.pins.is_empty()).expect("a drawn contact");
    h.get_by_label(&format!("{}.{contact}", inspector::DRAWN_ROW)).click();
    h.run_steps(8);
    let now = h.state().settings.inspector.device.clone().expect("still a device");
    assert_eq!(now.rep, d.drawn[contact].rep, "the contact is selected");
    // Row opens the device's row in Project ▸ Devices.
    h.get_by_label(inspector::ROW).click();
    h.run_steps(3);
    assert_eq!(h.state().shell_state().workspace, ecad_app::shell::Workspace::Devices);
    assert_eq!(h.state().panel.devices.selected, d.component);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_layout_tab_reads_the_placement_and_sets_the_texts_and_contact_table() {
    let (mut h, dir, _one) = harness(None);
    select_coil(&mut h, RightTab::Layout);
    // "texts-all" is the device-wide shown setting of each text, under the symbol's own.
    for id in ["placement", "texts", "texts-all", "contacts", "line"] {
        assert!(h.query_by_label(&inspector::section_name(id)).is_some(), "{id}");
    }
    // Rotation is read from the drawing (not set here).
    let rot_name = format!("{}.0\u{b0}", inspector::ROTATION);
    let rot = h.get_by_label(&rot_name);
    let n = rot.accesskit_node();
    assert!(
        n.is_disabled() && (n.is_selected() == Some(true) || n.toggled() == Some(egui::accesskit::Toggled::True)),
        "0° read from the drawing: {:?} {:?} {:?}",
        n.is_disabled(),
        n.is_selected(),
        n.toggled()
    );
    // Text on the sheet: the tag's shown box and its size list.
    assert!(h.query_by_label("ecad.inspector.text.tag.show").is_some());
    assert!(h.query_by_label("ecad.inspector.style.text.tag.style").is_some());
    // The tag's shown box hides the tag on this symbol (one `setdefault`), Reset brings it back.
    h.get_by_label("ecad.inspector.text.tag.show").click();
    h.run_steps(4);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_eq!(row.value, "Hidden");
    h.get_by_label("ecad.inspector.reset.text.tag.show").click();
    h.run_steps(4);
    let row = h.state().settings.inspector.rows.iter().find(|r| r.key == "text.tag.show").cloned().unwrap();
    assert_ne!(row.value, "Hidden");
    // The contact table under the coil: Right sets it on the device.
    h.get_by_label(&format!("{}.right", ecad_app::inspector::CONTACT_TABLE)).click();
    h.run_steps(4);
    let k1 = h.state().settings.inspector.device.as_ref().and_then(|d| d.component).unwrap();
    assert_eq!(
        ecad_electrical::references::devices::parse::placement_of(&doc(&mut h), k1),
        (ecad_electrical::references::devices::parse::Placement::Right, true)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_checks_tab_switches_between_this_page_and_the_project() {
    let (mut h, dir, _one) = harness(None);
    select_coil(&mut h, RightTab::Checks);
    assert!(h.query_by_label(&format!("{}.this page", inspector::SCOPE)).is_some());
    let rows = h.state().panel.checks.rows().to_vec();
    assert!(!rows.is_empty(), "the demo has checks");
    let page = h.state().panel.active;
    // This page: the cards of this page's checks, the rest under Elsewhere.
    for r in &rows {
        let label = ecad_app::checks::panel::row_label(r);
        // `query_all`: more than one card can carry the same words.
        assert!(h.query_all_by_label(&label).next().is_some(), "{label} (on this page: {})", r.check.page == page);
    }
    if rows.iter().any(|r| r.check.page != page) {
        assert!(h.query_by_label(inspector::ELSEWHERE).is_some());
    }
    h.get_by_label(&format!("{}.project", inspector::SCOPE)).click();
    h.run_steps(3);
    assert!(h.state().settings.inspector.checks_project);
    assert!(h.query_by_label(inspector::ELSEWHERE).is_none(), "Project lists every check as a card");
    // A card's go-to shows its check.
    h.get_by_label(&ecad_app::checks::panel::row_label(&rows[0])).click();
    h.run_steps(3);
    if rows[0].check.page.is_some() {
        assert_eq!(h.state().panel.active, rows[0].check.page);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Boards 1.05, 1.06 and 1.07 at 1920 × 1080 for the side-by-side; nothing is asserted about the
/// pictures.
#[test]
fn screenshots_of_the_device_layout_and_checks_tabs() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (mut h, dir, _one) = harness(Some(deltas.clone()));
    select_coil(&mut h, RightTab::Device);
    h.state_mut().fit_sheet();
    h.run_steps(6);
    for (tab, name) in
        [(RightTab::Device, "uiv3-B-1.05-ours.png"), (RightTab::Layout, "uiv3-B-1.06-ours.png"), (RightTab::Checks, "uiv3-B-1.07-ours.png")]
    {
        h.state_mut().open_inspector(tab);
        h.run_steps(6);
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join(name));
    }
    // 1.11: placing a contactor coil, the picker folded.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().open_inspector(RightTab::Device);
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil)).unwrap();
    h.run_steps(4);
    h.event(egui::Event::PointerMoved(egui::pos2(1100.0, 420.0)));
    h.run_steps(4);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-B-1.11-ours.png"));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // Nothing selected: the page.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(6);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("uiv3-B-nothing-selected-ours.png"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// While Place Symbol runs, Device describes the device about to be placed: its next
/// tag in the header, its symbol, and what the click changes. Placing it ends that.
#[test]
fn placing_a_coil_shows_the_device_about_to_be_placed() {
    let (mut h, dir, _one) = harness(None);
    h.state_mut().open_inspector(RightTab::Device);
    h.state_mut().start_pick(ecad_app::library::search::Pick::Symbol(ecad_electrical::symbols::StarterKey::Coil)).unwrap();
    h.run_steps(4);
    assert_eq!(h.state().picker_shown(), ecad_app::shell::placing::Shown::Chip);
    let sub = h.query_by_label(inspector::HEAD_SUB).is_some();
    assert!(sub, "the symbol and 'not placed yet'");
    assert!(h.query_by_label(inspector::CHANGES).is_some(), "what this click changes");
    assert!(h.query_by_label("ecad.inspector.placing.tag").is_some());
    assert!(h.query_by_label(inspector::ROW).is_none(), "nothing to open a row of yet");
    // Esc ends the tool: the inspector goes back to the selection.
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_label(inspector::CHANGES).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// While an old revision is shown read-only, a check's fix would write the live
/// project behind it, so the fix buttons are off (the guard the drawer's list had).
#[test]
fn check_fixes_are_off_while_an_old_revision_is_shown() {
    let (mut h, dir, _one) = harness(None);
    h.state_mut().open_inspector(RightTab::Checks);
    h.state_mut().settings.inspector.checks_project = true;
    h.run_steps(3);
    let rows = h.state().panel.checks.rows().to_vec();
    let fixable = rows.iter().find_map(|r| r.check.fix).expect("the demo has a check with a fix");
    let name = ecad_app::checks::list::fix_names(fixable).first().cloned().unwrap();
    assert!(!h.get_all_by_label(&name).next().unwrap().accesskit_node().is_disabled(), "live: the fix runs");
    h.state_mut().panel.revision = Some("Rev A, 2026-11-14: read-only".into());
    h.run_steps(3);
    assert!(h.get_all_by_label(&name).all(|n| n.accesskit_node().is_disabled()), "a revision is shown: no fix runs");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every text the Device tab draws stays inside the inspector: check lines wrap, buttons go to a
/// next line, and the section summaries are cut short with `…`. Nothing runs past its right edge.
#[test]
fn the_device_tab_keeps_every_text_inside_the_inspector() {
    let (mut h, dir, _one) = harness(None);
    // The demo's -K01: its own checks name pages (`2/E1`), and its rows are right-aligned.
    select_coil(&mut h, RightTab::Device);
    let right = h.state().shell.slots.expect("laid out").right;
    assert!(right.width() > 0.0, "the inspector is open");
    let mut past = Vec::new();
    for c in &h.output().shapes {
        if !right.contains(c.clip_rect.center()) {
            continue;
        }
        let mut stack = vec![&c.shape];
        while let Some(s) = stack.pop() {
            match s {
                egui::Shape::Vec(v) => stack.extend(v.iter()),
                // Cut by the panel's own clip (not by a box of its own, as a text entry scrolls).
                egui::Shape::Text(t) if t.visual_bounding_rect().right() > c.clip_rect.right() + 0.5 && c.clip_rect.width() > right.width() * 0.8 => {
                    past.push(format!("{} (clip {:?})", t.galley.job.text, c.clip_rect))
                }
                _ => {}
            }
        }
    }
    assert!(past.is_empty(), "texts running past the inspector's right edge: {past:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Location box's chevron opens the project's locations with a search: typing narrows them and a
/// click sets the device's location.
#[test]
fn the_location_drop_down_searches_and_sets_the_location() {
    use ecad_electrical::locations::designations::{self, Aspect};
    let (mut h, dir, _one) = harness(None);
    let d = doc(&mut h);
    let k1 = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.ends_with("K01"))).map(|(id, _)| *id).expect("-K01");
    let now = ecad_electrical::locations::resolve(&d, k1).value;
    let other = designations::entries(&d, Aspect::Location).into_iter().map(|e| e.code).find(|c| Some(c) != now.as_ref()).expect("another location");
    select_coil(&mut h, RightTab::Device);
    let field = h.get_by_label("ecad.props.device.location").rect();
    let chevron = h
        .query_all_by_label("Choose")
        .min_by(|a, b| (a.rect().center().y - field.center().y).abs().total_cmp(&(b.rect().center().y - field.center().y).abs()))
        .expect("the Location chevron");
    chevron.click();
    h.run_steps(3);
    h.get_by_label("ecad.props.device.location Find a location").type_text(&other);
    h.run_steps(3);
    h.get_by_label(&other).click();
    h.run_steps(5);
    assert_eq!(ecad_electrical::locations::resolve(&doc(&mut h), k1).value, Some(other));
    let _ = std::fs::remove_dir_all(dir);
}
