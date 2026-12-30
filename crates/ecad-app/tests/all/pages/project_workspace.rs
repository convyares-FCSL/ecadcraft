//! The Project workspace. The tabs in the tool strip's
//! order with their counts, each a full-width table under one head and over one foot; the right
//! panel shows the selected row; the terminal strip plan's bands and strips; the PLC slots;
//! Wires grouped by potential; Cables with the core table; Reports' list and its
//! preview. Screenshots when `ECAD_TESTER_SHOTS` names a folder.

use crate::common::ById;
use ecad_app::shell::app::App;
use ecad_app::shell::{ListsView, Slots};
use ecad_app::workspace::frame;
use ecad_widgets::table::TableSource;
use eframe::egui::accesskit::Role;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Collect, Deltas};
use crate::pages::project_panel::{doc, ok, rev3_app as new_app};

pub(crate) type H = Harness<'static, App>;

/// The whole window as the app's root `Ui` (the harness keeps a margin round its own).
pub(crate) fn harness(deltas: Deltas) -> H {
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
    crate::pages::project_panel::open_right(h.state_mut());
    h.run_steps(5);
    h
}

/// The demo project, plus a PLC node on a page of its own: a CPU and five slots, six lamps wired to the DI slot's channels.
pub(crate) fn project(h: &mut H, dir: &std::path::Path) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(h, r#"newpage {"title":"PLC"}"#);
    let pages = doc(h).page_order().to_vec();
    if let Some(p) = pages.last() {
        h.state_mut().show_page(*p).unwrap();
        h.run_steps(2);
    }
    ok(h, r#"place {"symbol":"plccpu","at":[30,250]}"#);
    for (i, key) in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd"].iter().enumerate() {
        ok(h, &format!(r#"place {{"symbol":"{key}","at":[{},250]}}"#, 70 + 40 * i));
    }
    for i in 0..6 {
        let x = 60 + 20 * i;
        ok(h, &format!(r#"place {{"symbol":"lamp","at":[{x},160]}}"#));
        ok(h, &format!(r#"wire {{"points":[[{x},150],[{x},60]]}}"#));
    }
    ok(h, r#"plcchannels {"slot":"-N12S01","from":[55,100],"to":[185,100]}"#);
    for (ch, text) in [(0, "Pump 1 run"), (1, "Pump 2 run"), (2, "Mixer run")] {
        ok(h, &format!(r#"plcchannel {{"slot":"-N12S02","channel":{ch},"text":"{text}"}}"#));
    }
}

pub(crate) fn show(h: &mut H, v: ListsView) {
    h.state_mut().show_project_tab(v);
    h.run_steps(6);
}

fn slots(h: &H) -> Slots {
    h.state().shell.slots.expect("laid out")
}

#[test]
fn each_table_is_its_workspaces_tab_with_one_head_and_foot() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-tabs-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    assert_eq!(
        frame::tab_labels(),
        ["Devices", "Terminals", "Terminal list", "PLC", "I/O list", "Wires", "Cables", "Connectors", "Power", "Parts list", "Purchase list"]
    );
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    show(&mut h, ListsView::Devices);
    // Each table is its workspace's ribbon tab: clicking the tab shows its view.
    for v in frame::TABS {
        let (w, tab) = v.home();
        h.state_mut().set_workspace(w);
        h.run_steps(3);
        let ribbon = slots(&h).ribbon;
        let t = h.get_by_label(tab.label());
        assert!(ribbon.contains(t.rect().center()), "{} on the ribbon", tab.label());
        t.click();
        h.run_steps(4);
        assert_eq!(h.state().shell.lists, v);
    }
    // The ribbon's Export and Import.
    show(&mut h, ListsView::Cables);
    assert!(h.query_all_by_label(frame::EXPORT).count() >= 1);
    assert!(h.query_all_by_label(frame::IMPORT).count() >= 1);
    // The counts come from the models: the demo's wires and cables.
    let r = h.state().dialogs.reports.as_ref().unwrap();
    assert!(r.tab_counts[2] > 0 && r.tab_counts[3] > 0, "{:?}", r.tab_counts);
}

#[test]
fn a_selected_row_opens_the_right_panel_on_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-right-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    show(&mut h, ListsView::Wires);
    h.state_mut().close_card(ecad_app::shell::cards::Card::Device);
    h.run_steps(2);
    assert!(!h.state().card_is_open(ecad_app::shell::cards::Card::Device), "closed until a row is picked");
    let k = h.state().dialogs.reports.as_ref().unwrap().wires.source.keys()[0];
    let number = h.state().dialogs.reports.as_ref().unwrap().wires.source.rows.text(k, "Wire number");
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.run_steps(4);
    assert!(h.state().card_is_open(ecad_app::shell::cards::Card::Device), "the panel opened");
    let panel = h.state().shell.slots.expect("laid out").bodies[ecad_app::shell::cards::Card::Device.index()].expect("the panel is open");
    let typed = h.query_all_by_role(Role::TextInput).filter(|n| panel.contains_rect(n.rect())).map(|n| n.accesskit_node());
    let shown: Vec<_> = typed.filter(|n| n.label().as_deref() == Some("Number")).filter_map(|n| n.value()).collect();
    assert!(!number.is_empty());
    assert_eq!(shown, [number], "the wire's number in the panel, in the box it is typed in");
    let ferrules = format!("Ferrules: {}", ecad_app::reports::report::DASH);
    assert!(h.query_by_label(&ferrules).is_some(), "its type names none");
}

/// A wire's run length is typed in the table, one undo step; what is not a length is refused under its cell.
#[test]
fn a_wires_length_is_typed_in_the_wires_table() {
    use ecad_app::wires::list::LENGTH;
    let tmp = tempfile::Builder::new().prefix("ecad-wire-length-").tempdir().unwrap();
    let mut h = harness(std::sync::Arc::default());
    project(&mut h, tmp.path());
    show(&mut h, ListsView::Wires);
    let wires = |h: &H| h.state().dialogs.reports.as_ref().map(|r| r.wires.source.ids.clone()).unwrap();
    let k = h.state().dialogs.reports.as_ref().unwrap().wires.source.cut.iter().position(|cut| *cut).unwrap();
    let wire = wires(&h)[k];
    let kept = |h: &mut H| crate::canvas::mouse::doc(h).wires()[&wire].length.map(|q| q.0);
    let typed = |h: &mut H, text: &str| {
        let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
        assert!(v.table.start_edit(&v.source, k, LENGTH), "the length is set here");
        v.table.edit.as_mut().unwrap().text = text.into();
        h.run_steps(2);
        h.key_press(egui::Key::Enter);
        h.run_steps(20);
    };
    typed(&mut h, "2,5");
    assert_eq!(kept(&mut h), Some(2500));
    typed(&mut h, "long");
    assert_eq!(kept(&mut h), Some(2500), "nothing written");
    let refusal = h.state().dialogs.reports.as_ref().unwrap().wires.table.refusal.as_ref().map(|r| r.message.clone());
    assert!(refusal.is_some_and(|m| m.contains("is not a length")), "said under its cell");
    typed(&mut h, "");
    assert_eq!(kept(&mut h), None);
}

/// The ferrule a wire's size has in its type shows in the table and in Properties; a core of a cable has none, nor has a wire whose
/// size has none.
#[test]
fn a_wire_shows_the_ferrule_of_its_size() {
    use ecad_app::wires::list::{FERRULES, WIRE};
    use ecad_widgets::table::{Cell, TableSource};
    let tmp = tempfile::Builder::new().prefix("ecad-ferrule-").tempdir().unwrap();
    let mut h = harness(std::sync::Arc::default());
    project(&mut h, tmp.path());
    show(&mut h, ListsView::Wires);
    let d = crate::canvas::mouse::doc(&mut h);
    let of_type = |w: ecad_model::WireId| {
        let draw = ecad_electrical::styles::wire::wire_draw(&d, w);
        Some((draw.wire_type?, draw.cross_section?.0))
    };
    let loose = |w: ecad_model::WireId| d.wires()[&w].busbar.is_none() && d.cables_of(w).is_empty();
    let ids = h.state().dialogs.reports.as_ref().unwrap().wires.source.ids.clone();
    let k = ids.iter().position(|w| loose(*w) && of_type(*w).is_some()).expect("a wire with a type and a size");
    let of = of_type(ids[k]).unwrap();
    let line = serde_json::json!({"wire_type": of.0.text(), "size": of.1.to_string(), "ferrule": {"manufacturer_part_no": "FE-1"}});
    h.state_mut().cad.run("wiresize", line).unwrap();
    h.run_steps(8);
    let source = &h.state().dialogs.reports.as_ref().unwrap().wires.source;
    for (k, w) in ids.iter().enumerate() {
        let shown = source.cell(k, FERRULES);
        let named = loose(*w) && of_type(*w).as_ref() == Some(&of);
        assert_eq!(matches!(&shown, Cell::Text(t) if t == "FE-1"), named, "{:?}: {shown:?}", source.cell(k, WIRE));
    }
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.run_steps(4);
    assert!(h.query_by_label("Ferrules: FE-1").is_some(), "in Properties");
}

#[test]
fn wires_group_by_potential_and_the_terminal_block_plan_by_strip() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-group-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    show(&mut h, ListsView::Wires);
    let w = &h.state().dialogs.reports.as_ref().unwrap().wires;
    assert_eq!(w.table.view.group_by(), Some(ecad_app::wires::list::POTENTIAL));
    assert!(w.table.view.rows().iter().any(|r| matches!(r, ecad_widgets::table::Row::Group { .. })), "potential groups");
    show(&mut h, ListsView::TerminalBlocks);
    let t = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    assert_eq!(t.table.view.group_by(), Some(ecad_app::terminal_strips::plan::STRIP));
    // No Inside / Outside captions over the columns: neither side is always the panel or the field (Carl).
    assert!(t.table.bands.is_empty(), "no side bands: {:?}", t.table.bands.len());
    assert!(!ecad_app::terminal_strips::plan::columns().iter().any(|c| c.id == ecad_app::terminal_strips::plan::STRIP), "the strip is a group");
}

#[test]
fn the_plc_slots_are_drawn_at_their_token_sizes() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-plc-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_widgets::table::strip;
    assert_eq!((strip::TILE_WIDTH, strip::MARK, strip::MARK_GAP), (196.0, 13.0, 4.0));
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    show(&mut h, ListsView::Plc);
    let tile = h.get_by_id("ecad.plc.tile.1").rect();
    assert_eq!(tile.width(), strip::TILE_WIDTH);
    assert!(tile.height() >= strip::TILE_MIN_HEIGHT, "{tile:?}");
    let v = &h.state().dialogs.reports.as_ref().unwrap().io;
    let slot = &v.strip[1];
    assert!(!slot.kind.is_empty(), "what the slot is, under its description: {slot:?}");
    assert!(slot.go.is_some(), "its mark goes to its page, or makes it: {slot:?}");
}

/// Boards 2.01–2.06 at 1920 × 1080 for the side-by-side (written only when `ECAD_TESTER_SHOTS`
/// names a folder and a wgpu adapter exists; nothing is asserted about the pictures).
#[test]
fn screenshots_of_each_project_tab_with_a_row_selected() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-shots-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    project(&mut h, &dir);
    let shot = |h: &H, name: &str| {
        let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
    };
    // 2.01: a device with a part.
    show(&mut h, ListsView::Devices);
    let c = doc(&mut h).components_tagged("-K01").first().copied();
    if let Some(c) = c {
        h.state_mut().panel.devices.selected = Some(c);
        h.state_mut().panel.devices.table.selection.set([c]);
    }
    h.run_steps(8);
    shot(&h, "uiv3-E-2.01-ours.png");
    // 2.02: a terminal.
    show(&mut h, ListsView::TerminalBlocks);
    let k = h.state().dialogs.reports.as_ref().and_then(|r| r.connection_points.table.view.visible_keys().get(1).copied());
    if let Some(k) = k {
        h.state_mut().dialogs.reports.as_mut().unwrap().connection_points.table.selection.set([k]);
    }
    h.run_steps(8);
    shot(&h, "uiv3-E-2.02-ours.png");
    // 2.03: the output slot.
    show(&mut h, ListsView::Plc);
    if let Some(n) = h.query_by_id("ecad.plc.tile.2") {
        n.click();
    }
    h.run_steps(8);
    shot(&h, "uiv3-E-2.03-ours.png");
    // 2.04: a wire.
    show(&mut h, ListsView::Wires);
    let k = h.state().dialogs.reports.as_ref().and_then(|r| r.wires.table.view.visible_keys().get(1).copied());
    if let Some(k) = k {
        h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    }
    h.run_steps(8);
    shot(&h, "uiv3-E-2.04-ours.png");
    // 2.05: the first cable (selected on first show).
    show(&mut h, ListsView::Cables);
    h.run_steps(8);
    shot(&h, "uiv3-E-2.05-ours.png");
    // 2.06: the parts list.
    show(&mut h, ListsView::Reports);
    h.run_steps(10);
    shot(&h, "uiv3-E-2.06-ours.png");
}

/// With an issued revision open (read-only), the right panel's device
/// editor offers no edits; with none open it does.
#[test]
fn the_device_editor_is_read_only_while_a_revision_is_open() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-rev-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    show(&mut h, ListsView::Devices);
    let c = doc(&mut h).components_tagged("-K01")[0];
    h.state_mut().panel.devices.selected = Some(c);
    h.state_mut().panel.devices.table.selection.set([c]);
    h.run_steps(6);
    // A value that is only read is words, not a field.
    let typed = |h: &H| h.get_by_id("ecad.props.device.tag").accesskit_node().role() == egui::accesskit::Role::TextInput;
    assert!(typed(&h), "the live project: editable");
    h.state_mut().panel.revision = Some("Rev A".into());
    h.run_steps(6);
    assert!(!typed(&h), "a revision is open: read only");
}

/// A field the project renames (Settings ▸ Checks) labels the device editor's box and heads the Wires tab's
/// column by that name, and both go back to their own words when the name is removed.
#[test]
fn a_renamed_field_labels_the_device_editor_and_heads_the_wires_column() {
    let tmp = tempfile::Builder::new().prefix("ecad-uiv3e-names-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas);
    project(&mut h, &dir);
    let titles = |h: &mut H| -> Vec<String> {
        show(h, ListsView::Wires);
        h.state().dialogs.reports.as_ref().unwrap().wires.source.columns().iter().map(|c| c.title.to_string()).collect()
    };
    let editor = |h: &mut H| {
        show(h, ListsView::Devices);
        let c = doc(h).components_tagged("-K01")[0];
        h.state_mut().panel.devices.selected = Some(c);
        h.state_mut().panel.devices.table.selection.set([c]);
        h.run_steps(6);
    };
    editor(&mut h);
    let named = |h: &H| h.get_by_id("ecad.props.device.description").accesskit_node().label().unwrap_or_default();
    assert_eq!(named(&h), "Description", "its own word first");
    assert!(titles(&mut h).iter().any(|t| t == "Wire number"));

    ok(&mut h, r#"fieldrule {"field": "device.description", "name": "Benennung"}"#);
    ok(&mut h, r#"fieldrule {"field": "wire.number", "name": "Ader-Nr"}"#);
    editor(&mut h);
    assert_eq!(named(&h), "Benennung", "the project's name");
    let t = titles(&mut h);
    assert!(t.iter().any(|t| t == "Ader-Nr") && !t.iter().any(|t| t == "Wire number"), "{t:?}");

    ok(&mut h, r#"fieldrule {"field": "device.description", "reset": true}"#);
    ok(&mut h, r#"fieldrule {"field": "wire.number", "reset": true}"#);
    editor(&mut h);
    assert_eq!(named(&h), "Description", "reset: its own word again");
    assert!(titles(&mut h).iter().any(|t| t == "Wire number"));
}
