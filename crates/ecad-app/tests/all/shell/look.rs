//! Look checks: the shell on the demo project in both themes, at 1920 × 1080, 1920 × 1000 (one row), 1536 × 864 and
//! 1366 × 768, and in German, with the workspace switcher and a group's list open. Written to
//! `$ECAD_TESTER_SHOTS` when it names a folder and a wgpu adapter exists; nothing is asserted about the
//! pictures.

use crate::canvas::mouse::{Collect, Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::{doc, rev3_app as new_app};
use ecad_app::shell::app::App;
use ecad_app::shell::state::Theme;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, App>;

fn window(w: f32, h: f32, deltas: Deltas) -> H {
    let app = |ui: &mut egui::Ui, t: &mut App| {
        let r = ui.ctx().content_rect();
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(r);
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        });
    };
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(w, h))
        .renderer(Collect(deltas))
        .build_ui_state(app, new_app());
    h.run_steps(5);
    h
}

#[test]
fn look_check_title_bar_tile_and_ribbon() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-1-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    for (w, hgt) in [(1920.0, 1080.0), (1920.0, 1000.0), (1536.0, 864.0), (1366.0, 768.0)] {
        for (theme, name) in [(Theme::Dark, "dark"), (Theme::Light, "light")] {
            let deltas: Deltas = std::sync::Arc::default();
            let mut h = window(w, hgt, deltas.clone());
            h.state_mut().shell.state.theme = theme;
            h.state_mut().close_project();
            h.run_steps(2);
            h.state_mut().open_project(&path).unwrap();
            h.run_steps(3);
            let order = doc(&mut h).page_order().to_vec();
            if let Some(&p) = order.get(1).or(order.first()) {
                h.state_mut().show_page(p).unwrap();
            }
            h.run_steps(6);
            h.state_mut().fit_sheet();
            h.run_steps(4);
            let size = format!("{w:.0}x{hgt:.0}");
            let _ = shot(&h, &deltas, &out.join(format!("look1-page-{name}-{size}.png")));
            h.get_by_label("Workspace Draw").click();
            h.run_steps(4);
            let _ = shot(&h, &deltas, &out.join(format!("look1-switcher-{name}-{size}.png")));
            h.key_press(egui::Key::Escape);
            h.run_steps(3);
            if theme == Theme::Dark && w > 1600.0 {
                h.state_mut().shell.state.language = ecad_app::languages::Language::German;
                h.run_steps(6);
                let _ = shot(&h, &deltas, &out.join(format!("look1-page-{name}-{size}-de.png")));
            }
        }
    }
}

/// The six floating cards: at home with Browser and Page open; moved (Checks in the left column, History
/// free over the page, Layout open); and mid-drag, Devices over the right column with its gap shown.
#[test]
fn look_check_cards() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-cards-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::cards::{Card, CardDrag, Column, Drop};
    use ecad_app::shell::state::{LeftTab, RightTab};
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(6);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-0-closed.png"));
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-cards-0-history.png"));
    h.state_mut().set_left_tab(LeftTab::Pages);
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(6);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-1-home.png"));
    h.get_by_label("Page card menu").click();
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-1-page-menu.png"));
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    // The bottom bar: docked under the ribbon, then dragged near the foot (its dock shows).
    h.state_mut().shell.state.bar_place = ecad_app::shell::cards::BarPlace::Top;
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-bar-1-top.png"));
    h.state_mut().shell.state.bar_place = ecad_app::shell::cards::BarPlace::Bottom;
    h.state_mut().shell.state.bar_drag = Some(ecad_app::shell::cards::BarDrag { pointer: 1010.0, grab: 18.0 });
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-bar-2-dragging.png"));
    h.state_mut().shell.state.bar_drag = None;
    h.run_steps(2);
    let origin = eframe::egui::pos2(0.0, 0.0);
    {
        let c = &mut h.state_mut().shell.state.cards;
        c.place(Card::Device, Drop::Column(Column::Left, 3), origin);
        c.place(Card::History, Drop::Free(eframe::egui::pos2(760.0, 420.0)), origin);
    }
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-cards-2-moved.png"));
    h.state_mut().shell.state.card_drag =
        Some(CardDrag { card: Card::Devices, pointer: eframe::egui::pos2(1700.0, 230.0), grab: eframe::egui::vec2(14.0, 16.0) });
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-3-dragging.png"));
}

/// History open on a project with two issued revisions, a branch merged back into main and a branch
/// still open, so the card shows its graph.
#[test]
fn look_check_history_card() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-history-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use crate::canvas::mouse::ok;
    use ecad_app::shell::state::LeftTab;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(3);
    ok(&mut h, r#"revision {"description":"First issue","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    ok(&mut h, r#"wire {"points":[[0,150],[30,150]]}"#);
    ok(&mut h, r#"branch {"name":"Option B"}"#);
    ok(&mut h, r#"wire {"points":[[0,160],[30,160]]}"#);
    ok(&mut h, r#"wire {"points":[[0,170],[30,170]]}"#);
    ok(&mut h, r#"switchbranch {"branch":"main"}"#);
    ok(&mut h, r#"merge {"from":"Option B"}"#);
    ok(&mut h, r#"revision {"description":"Sent for approval","drawn":"CVA"}"#);
    ok(&mut h, "issuerevision {}");
    ok(&mut h, r#"branch {"name":"Option C"}"#);
    ok(&mut h, r#"wire {"points":[[0,180],[30,180]]}"#);
    ok(&mut h, r#"switchbranch {"branch":"main"}"#);
    ok(&mut h, r#"wire {"points":[[0,190],[30,190]]}"#);
    h.state_mut().set_left_tab(LeftTab::History);
    h.run_steps(8);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-4-history-graph.png"));
    h.get_by_label("History card menu").click();
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-cards-5-history-menu.png"));
}

/// The Devices workspace's table, with a device's row selected and its Page card open.
#[test]
fn look_check_table_workspace() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-table-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::state::{RightTab, Workspace};
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Devices);
    h.run_steps(4);
    let k01 = doc(&mut h).devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-K01")).map(|(k, _)| *k);
    if let Some(k) = k01 {
        h.state_mut().show_device_row(k);
    }
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-table-devices.png"));
    // Its grip dragged past the middle (the other side outlined), then the table at the right.
    h.state_mut().shell.state.table_drag = Some(1500.0);
    h.run_steps(3);
    let _ = shot(&h, &deltas, &out.join("look-table-devices-dragging.png"));
    h.state_mut().shell.state.table_drag = None;
    h.state_mut().shell.state.table_swapped = true;
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-table-devices-swapped.png"));
    // Structure, with the first location picked.
    h.state_mut().shell.state.table_swapped = false;
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Structure);
    h.run_steps(6);
    h.state_mut().shell.structure.pick(0, 0);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-devices-structure.png"));
}

/// Each other table of the data workspaces, with the template the Devices table set.
#[test]
fn look_check_other_tables() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-tables-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::ListsView;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for (v, name) in [
        (ListsView::TerminalBlocks, "terminals"),
        (ListsView::Plc, "plc"),
        (ListsView::Wires, "wires"),
        (ListsView::Cables, "cables"),
        (ListsView::Power, "power"),
        (ListsView::Reports, "reports"),
    ] {
        h.state_mut().show_list(v);
        h.run_steps(8);
        // Terminals: -X01 gets an end stop, an end plate, markers and a jumper, so the strip shows them.
        if v == ListsView::TerminalBlocks {
            let x01 = doc(&mut h).devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-X01")).map(|(k, _)| k.hex());
            if let Some(x) = x01 {
                crate::canvas::mouse::ok(&mut h, &format!(r#"accessory {{"strip":"{x}","at":"start","items":"end_stop"}}"#));
                crate::canvas::mouse::ok(&mut h, &format!(r#"accessory {{"strip":"{x}","at":"end","items":"end_plate,end_stop"}}"#));
                crate::canvas::mouse::ok(&mut h, &format!(r#"accessory {{"strip":"{x}","at":["1","2"],"on":true,"items":"marker"}}"#));
                crate::canvas::mouse::ok(&mut h, &format!(r#"jumperbar {{"strip":"{x}","positions":"1-2"}}"#));
                h.run_steps(6);
            }
        }
        // Terminals: the strip -X01 picked in the list (Properties shows the strip), shot.
        if v == ListsView::TerminalBlocks {
            let x01 = doc(&mut h).devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t == "-X01")).map(|(k, _)| *k);
            if let (Some(k), Some(r)) = (x01, h.state_mut().dialogs.reports.as_mut()) {
                r.strip_list.table.selection.set([k]);
                r.strips_focus = true;
            }
            h.run_steps(8);
            let _ = shot(&h, &deltas, &out.join("look-table-terminals-strip.png"));
        }
        // Terminals: its second row selected, so Properties shows a terminal.
        if v == ListsView::TerminalBlocks
            && let Some(r) = h.state_mut().dialogs.reports.as_mut()
        {
            use ecad_widgets::table::TableSource;
            let keys = r.connection_points.source.keys().to_vec();
            if let Some(k) = keys.get(1).or(keys.first()) {
                r.connection_points.table.selection.set([*k]);
            }
            h.run_steps(6);
        }
        let _ = shot(&h, &deltas, &out.join(format!("look-table-{name}.png")));
        // Terminals: the column chooser from the ribbon, with the From side's cable and core hidden.
        if v == ListsView::TerminalBlocks {
            // The plan's own Columns button at its header's right end (the ribbon opens the same).
            h.get_all_by_label("Columns").last().expect("the plan's Columns button").click();
            h.run_steps(4);
            h.get_by_label("From cable").click();
            h.run_steps(3);
            h.get_by_label("From core").click();
            h.run_steps(6);
            let _ = shot(&h, &deltas, &out.join("look-table-terminals-columns.png"));
            h.key_press(egui::Key::Escape);
            h.run_steps(3);
        }
    }
}

/// The PLC workspace on a node of six cards: the output card picked (its channels below, the card in
/// Properties), then one of its channels picked.
#[test]
fn look_check_plc() {
    use ecad_app::shell::ListsView;
    use ecad_widgets::table::TableSource;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    crate::plc::signals::p56(&mut h);
    crate::plc::signals::import(&mut h);
    // A 32-channel input slot, so the strip shows its last square as a count of the rest.
    let a02 = ecad_electrical::devices::tags::device_named(&doc(&mut h), "-N01S01").ok().map(|c| c.hex());
    if let Some(c) = a02 {
        crate::canvas::mouse::ok(&mut h, &format!(r#"setprop {{"device":"{c}","key":"plc.channels","value":"32"}}"#));
    }
    h.state_mut().show_list(ListsView::Plc);
    h.run_steps(8);
    h.get_by_id("ecad.plc.tile.2").click();
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-plc-slot.png"));
    if let Some(r) = h.state_mut().dialogs.reports.as_mut() {
        r.io.focus = ecad_app::plc::list::Focus::Node;
    }
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-plc-node.png"));
    if let Some(r) = h.state_mut().dialogs.reports.as_mut() {
        let keys = r.io.source.keys().to_vec();
        if let Some(k) = keys.get(2).or(keys.first()) {
            r.io.table.selection.set([*k]);
        }
        r.io.focus = ecad_app::plc::list::Focus::Channel;
    }
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-plc-channel.png"));
    // Network: the node on a network with an address, drawn by its network over the table of nodes.
    let a01 = ecad_electrical::devices::tags::device_named(&doc(&mut h), "-N01S00").ok().map(|c| c.hex());
    if let Some(c) = a01 {
        let line = format!(r#"networkconnection {{"device":"{c}","network":"profinet","address":"192.168.1.10"}}"#);
        crate::canvas::mouse::ok(&mut h, &line);
    }
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Network);
    if let Some(r) = h.state_mut().dialogs.reports.as_mut() {
        r.io.focus = ecad_app::plc::list::Focus::Node;
    }
    h.run_steps(10);
    let _ = shot(&h, &deltas, &out.join("look-plc-network.png"));
}

/// The screens outside Draw and the data tables: no project open, Calculations, Publish and Library, each
/// tab of each.
#[test]
fn look_check_other_screens() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-screens-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::{Tab, Workspace};
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-screen-home.png"));
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for w in [Workspace::Devices, Workspace::Wiring, Workspace::Calculations, Workspace::Release, Workspace::Library] {
        h.state_mut().choose_workspace(w);
        h.run_steps(6);
        for tab in w.tabs().iter().copied().filter(|t| *t != Tab::View) {
            h.state_mut().shell.state.set_tab(tab);
            h.run_steps(8);
            let name = format!("look-screen-{}-{}.png", w.label(), tab.label()).to_lowercase().replace(' ', "-");
            let _ = shot(&h, &deltas, &out.join(name));
        }
    }
}

/// Look check: Home with no project open, over an open project, and its New project dialog.
#[test]
fn look_check_home() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-home-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::state::Recent;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    for (name, pages, checks) in [("Test rig TR-7", 9, Some((0, 0))), ("Hoist panel HP-2", 12, None), ("Kiln feeder refit", 41, Some((0, 2)))] {
        h.state_mut().shell.views.note_recent(Recent {
            name: name.into(),
            path: format!(r"D:\Projects\{}\{name}.ecad", &name[..4]),
            changed_ms: 1_796_000_000_000,
            pages,
            checks,
        });
    }
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-home-none.png"));
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    h.state_mut().set_home(true);
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-home-project.png"));
    for (view, name) in [
        (ecad_app::shell::home::View::Learn, "learn"),
        (ecad_app::shell::home::View::About, "about"),
        (ecad_app::shell::home::View::WhatsNew, "whats-new"),
    ] {
        h.state_mut().shell.home.view = view;
        h.run_steps(4);
        let _ = shot(&h, &deltas, &out.join(format!("look-home-{name}.png")));
    }
    // F1 in Wiring > Cables: Help opens on the Cables guide.
    h.state_mut().set_home(false);
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Wiring);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Cables);
    h.run_steps(4);
    h.state_mut().open_help();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-help-cables.png"));
    // The ? of a row on the Checks screen: Help opens on that check's topic.
    h.state_mut().set_home(false);
    h.state_mut().show_checks();
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-checks-help-button.png"));
    h.state_mut().open_help_on(ecad_electrical::checks::Kind::VoltdropOver);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-help-check.png"));
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Recent;
    h.state_mut().ask_new_project();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-home-new.png"));
    if let Some(d) = h.state_mut().shell.home.new.as_mut() {
        d.standard = ecad_app::shell::home::StartStandard::FromProject;
        d.standard_from = r"D:\Projects\Kiln\Kiln feeder refit.ecad".into();
    }
    h.run_steps(4);
    let _ = shot(&h, &deltas, &out.join("look-home-new-standard.png"));
}

/// Look check: Calculations with a source picked (Power) and in its Heat mode.
#[test]
fn look_check_calculations() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-calc-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::{Tab, Workspace};
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Calculations);
    h.state_mut().shell.state.set_tab(Tab::Power);
    h.run_steps(8);
    h.get_by_label_contains("-G01").click();
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-calc-power.png"));
    // An enclosure for Heat: every device of the demo goes in +CP1, three with a dissipation typed.
    let ids: Vec<String> = ecad_widgets::table::TableSource::keys(&h.state().panel.devices.source).iter().map(|k| k.hex()).collect();
    for (i, id) in ids.iter().enumerate() {
        let _ = h.state_mut().cad.run("setprop", serde_json::json!({"device": id, "key": "location", "value": "+CP1"}));
        if i < 3 {
            let _ = h.state_mut().cad.run("setprop", serde_json::json!({"device": id, "key": "dissipation", "value": format!("{} W", 4 + 4 * i)}));
        }
    }
    let _ = h.state_mut().cad.run("enclosure", serde_json::json!({"location": "+CP1", "size": "600x800x250"}));
    let _ = h
        .state_mut()
        .cad
        .run("enclosure", serde_json::json!({"location": "+CP1", "installation": "wall", "ambient": 30, "inside_limit": 40, "transfer": "4.5 W/K"}));
    h.run_steps(4);
    h.state_mut().shell.state.set_tab(Tab::Heat);
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-calc-heat.png"));
    h.get_by_id(&format!("{}.+CP1", ecad_app::power::list::CARD)).click();
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-calc-heat-card.png"));
}

/// Look check: Publish after the ribbon's PDF wrote the book (the result line at the right).
#[test]
fn look_check_publish_export() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-publish-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::{Tab, Workspace};
    use egui_kittest::kittest::Queryable;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Release);
    h.state_mut().shell.state.set_tab(Tab::Publish);
    h.run_steps(10);
    h.get_by_role_and_label(egui::accesskit::Role::Button, "PDF").click();
    h.run_steps(10);
    let _ = shot(&h, &deltas, &out.join("look-publish-exported.png"));
    let pdfs: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "pdf")).collect();
    println!("PDF files written by the ribbon button: {}", pdfs.len());
}

/// Look check: Wiring's Wires and Cables with a row picked (Properties shown).
#[test]
fn look_check_wiring() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-wiring-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::{Tab, Workspace};
    use egui_kittest::kittest::Queryable;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    // Seventeen more cables, so Cables has eighteen: two pages of ten.
    for i in 0..17 {
        let cores = ["3G", "5G", "7G", "12G", "4G"][i % 5];
        let _ = h.state_mut().cad.run("cablenew", serde_json::json!({"cores": cores, "to": {"location": "+FIELD"}}));
    }
    h.run_steps(4);
    h.state_mut().choose_workspace(Workspace::Wiring);
    for (tab, pick, name) in [(Tab::Wires, "24V-02", "wires"), (Tab::Cables, "-W01", "cables")] {
        h.state_mut().shell.state.set_tab(tab);
        h.run_steps(8);
        if let Some(row) = h.query_all_by_label_contains(pick).next() {
            row.click();
        }
        h.run_steps(8);
        let _ = shot(&h, &deltas, &out.join(format!("look-wiring-{name}.png")));
    }
    // Potentials, with 24V picked so Properties shows it.
    h.state_mut().shell.state.set_tab(Tab::Potentials);
    h.run_steps(8);
    h.state_mut().settings.potentials.table.selection.set([6]);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-wiring-potentials.png"));
}

/// Look check: the workspace switcher open under the tile.
#[test]
fn look_check_switcher() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-switcher-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use egui_kittest::kittest::Queryable;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    if let Some(tile) = h.query_all_by_label_contains("Workspace").next() {
        tile.click();
    }
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-switcher.png"));
}

/// Look check: the function keys (F12 Home, F10 Agent panel, F1 Help), said on the output.
#[test]
fn look_check_function_keys() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-keys-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    if crate::pages::project_panel::shots().is_none() {
        return;
    }
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas);
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    println!("keys: at first, Home shown {}", h.state().home_shown());
    h.key_press(egui::Key::F12);
    h.run_steps(3);
    println!("keys: after F12, Home shown {}", h.state().home_shown());
    h.key_press(egui::Key::F12);
    h.run_steps(3);
    println!("keys: after F12 again, Home shown {}", h.state().home_shown());
    h.key_press(egui::Key::F10);
    h.run_steps(3);
    println!("keys: after F10, Agent panel open {}", h.state().agent_panel_open());
    h.key_press(egui::Key::F1);
    h.run_steps(3);
    println!("keys: after F1, Home shown {} on {:?}", h.state().home_shown(), h.state().shell.home.view);
}

/// Look check: Panels' three tabs over an enclosure with rails, trunking, a cut-out, some devices placed and a
/// drawing from 3D on a page of its own.
#[test]
fn look_check_panels() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-panels-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::{Tab, Workspace};
    use serde_json::json;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let say = |what: &str, r: Result<serde_json::Value, String>| -> serde_json::Value {
        match r {
            Ok(v) => v,
            Err(e) => {
                println!("look panels: {what}: {e}");
                serde_json::Value::Null
            }
        }
    };
    macro_rules! run {
        ($cmd:expr, $p:expr) => {{
            let r = h.state_mut().cad.run($cmd, $p).map_err(|e| e.to_string());
            say($cmd, r)
        }};
    }
    run!("enclosure", json!({"location": "+CP1", "size": "600x800x250"}));
    let first = run!("panelexport", json!({"location": "+CP1"}));
    let ids: Vec<String> = first["exchange"]["devices"]
        .as_array()
        .map(|d| d.iter().filter_map(|d| d["id"].as_str()).map(|i| i.trim_start_matches("cmp-").to_string()).collect())
        .unwrap_or_default();
    for (i, id) in ids.iter().enumerate() {
        run!("setprop", json!({"device": id, "key": "location", "value": "+CP1"}));
        if i < 8 {
            let size = ["45x90x75", "18x90x70", "54x90x75", "36x90x70"][i % 4];
            run!("setprop", json!({"device": id, "key": "size", "value": size}));
        }
    }
    let page = run!("newpage", json!({"location": "+CP1"}))["page"].as_str().unwrap_or_default().to_string();
    h.run_steps(4);
    let mut rails = Vec::new();
    for y in [560.0, 330.0] {
        let v = run!("rail", json!({"location": "+CP1", "face": "plate", "from": [50, y], "length": 430, "axis": "horizontal"}));
        println!("look panels: rail {v}");
        rails.push(v["item"].as_str().unwrap_or_default().to_string());
    }
    for y in [660.0, 440.0, 200.0] {
        run!("trunking", json!({"location": "+CP1", "face": "plate", "from": [40, y], "length": 450, "axis": "horizontal", "size": "40x60"}));
    }
    run!("cutout", json!({"location": "+CP1", "face": "door", "at": [300, 500], "size": "186x138"}));
    let mut x = 80.0;
    for (i, id) in ids.iter().take(6).enumerate() {
        let (rail, y) = if i < 4 { (&rails[0], 577.5) } else { (&rails[1], 347.5) };
        if i == 4 {
            x = 80.0;
        }
        let v = run!("placefootprint", json!({"device": id, "page": page, "face": "plate", "at": [x, y], "rail": rail}));
        println!("look panels: placed {v}");
        x += 60.0;
    }
    h.run_steps(4);
    h.state_mut().choose_workspace(Workspace::Panels);
    for (tab, name) in [(Tab::PanelsManager, "panels"), (Tab::Layout, "layout"), (Tab::ThreeD, "3d")] {
        h.state_mut().shell.state.set_tab(tab);
        if tab == Tab::Layout {
            h.state_mut().set_left_tab(ecad_app::shell::LeftTab::Devices);
            h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
        }
        h.run_steps(10);
        let _ = shot(&h, &deltas, &out.join(format!("look-panels-{name}.png")));
    }
    // A drawing from 3D: the export, then a DXF and its map as a 3D program would write them back.
    let x = run!("panelexport", json!({"location": "+CP1"}));
    println!("look panels: export {}", x.to_string().chars().take(600).collect::<String>());
    let line = |a: (f64, f64), b: (f64, f64)| format!("0\nLINE\n8\nVISIBLE\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1);
    let rect = |x0: f64, y0: f64, x1: f64, y1: f64| {
        [line((x0, y0), (x1, y0)), line((x1, y0), (x1, y1)), line((x1, y1), (x0, y1)), line((x0, y1), (x0, y0))].concat()
    };
    let mut dxf = String::from("0\nSECTION\n2\nENTITIES\n");
    dxf += &rect(20.0, 20.0, 140.0, 180.0);
    dxf += &rect(30.0, 30.0, 130.0, 170.0);
    dxf += &rect(170.0, 20.0, 220.0, 180.0);
    let mut devices = Vec::new();
    for (i, id) in ids.iter().take(4).enumerate() {
        let x0 = 40.0 + 14.0 * i as f64;
        dxf += &rect(x0, 130.0, x0 + 12.0, 150.0);
        devices.push(
            json!({"id": format!("cmp-{id}"), "tag": format!("-K0{}", i + 1), "outline": [[x0, 130], [x0 + 12.0, 130], [x0 + 12.0, 150], [x0, 150]]}),
        );
    }
    dxf += "0\nENDSEC\n0\nEOF\n";
    let map = json!({
        "format": "ecad.panel-drawing", "version": 1,
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297], "drawing_area": [[5, 5], [240, 200]]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": devices}]
    });
    let v = run!("underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string()}));
    println!("look panels: underlay {v}");
    h.run_steps(6);
    h.state_mut().shell.state.set_tab(Tab::ThreeD);
    h.run_steps(10);
    let _ = shot(&h, &deltas, &out.join("look-panels-from3d.png"));
}

/// Look check: Library's three tabs, with a symbol picked on the first.
#[test]
fn look_check_library() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-library-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::library::browser::Tile;
    use ecad_app::shell::{Tab, Workspace};
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().choose_workspace(Workspace::Library);
    h.run_steps(8);
    let first = h.state().library.listing.entries.iter().map(|e| e.tile).find(|t| matches!(t, Tile::Builtin(_)));
    h.state_mut().library.browser.selected = first;
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-library-symbols.png"));
    for (tab, name) in [(Tab::Parts, "parts"), (Tab::TitleBlocks, "title-blocks")] {
        h.state_mut().shell.state.set_tab(tab);
        h.run_steps(10);
        let _ = shot(&h, &deltas, &out.join(format!("look-library-{name}.png")));
    }
}

/// Look check: every Settings section over an open project.
#[test]
fn look_check_settings() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-settings-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::settings::Section;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for (i, section) in Section::ALL.into_iter().enumerate() {
        h.state_mut().open_settings(section);
        h.run_steps(10);
        let _ = shot(&h, &deltas, &out.join(format!("look-settings-{i:02}-{section:?}.png").to_lowercase()));
    }
}

/// Look check: Release > Revisions with the pending revision typed.
#[test]
fn look_check_revisions() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-revisions-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(3);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    for (k, v) in [("description", "First issue for approval"), ("drawn", "CVA"), ("date", "2026-12-07")] {
        let r = h.state_mut().cad.run("revision", serde_json::json!({k: v}));
        if let Err(e) = r {
            println!("look revisions: {k}: {e}");
        }
    }
    h.state_mut().open_revisions_tab();
    h.run_steps(10);
    h.state_mut().shell.revisions.pick(0);
    h.run_steps(6);
    let _ = shot(&h, &deltas, &out.join("look-publish-revisions.png"));
}

/// Look check: the demo's terminal plan grown onto 9 pages (400–408): the Book with its pages as page rows, and Publish
/// with a tile per page, "All 9 pages" and the page range.
#[test]
fn look_check_report_pages() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-reports-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    use ecad_app::shell::Workspace;
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    let strip = doc(&mut h).components_tagged("-X02")[0];
    let run = |h: &mut H, line: &str| {
        let e = h.state_mut().submit_command(line);
        assert!(e.is_none(), "{line}: {e:?}");
        h.run_steps(2);
    };
    run(&mut h, &format!(r#"strip {{"strip": "{}", "offer": "300"}}"#, strip.hex()));
    run(&mut h, r#"newpage {"generated": "terminal_blocks", "number": "400", "title": "Terminal plan"}"#);
    h.run_steps(6);
    let page = *doc(&mut h).page_order().iter().find(|p| ecad_model::document::book::stored_number(&doc(&mut h), **p) == Some("400")).unwrap();
    h.state_mut().show_sheet(page, 2);
    h.run_steps(4);
    h.state_mut().set_left_tab(ecad_app::shell::state::LeftTab::Pages);
    h.state_mut().fit_sheet();
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-reports-book.png"));
    h.state_mut().set_workspace(Workspace::Release);
    for _ in 0..8 {
        h.run_steps(4);
    }
    let _ = shot(&h, &deltas, &out.join("look-reports-publish.png"));
}

/// Look check: the Symbol library card (left column), one family open, then a search.
#[test]
fn look_check_symbol_library() {
    use ecad_app::shell::state::LeftTab;
    let tmp = tempfile::Builder::new().prefix("ecad-look-symbols-").tempdir().unwrap();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1920.0, 1080.0, deltas.clone());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let order = doc(&mut h).page_order().to_vec();
    if let Some(&p) = order.get(1).or(order.first()) {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(6);
    h.state_mut().fit_sheet();
    h.run_steps(4);
    h.state_mut().set_left_tab(LeftTab::SymbolLibrary);
    h.state_mut().shell.tools.symbol_library.open = Some(ecad_model::SymbolFamily::Contacts);
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-symbol-library-contacts.png"));
    h.state_mut().shell.tools.symbol_library.query = "motor".into();
    h.run_steps(8);
    let _ = shot(&h, &deltas, &out.join("look-symbol-library-search.png"));
}

/// Look check: on the demo's field page, the -X02 row joined by a jumper bar (one line through the row, a stub toward
/// a fourth position drawn away from it), the +JB1 box's label
/// with its location's description along the box's right edge, and a tag block turned to read upwards. Light theme,
/// zoomed onto the box. A call the build does not take yet is skipped, so the same check gives the picture before and
/// after.
#[test]
fn look_check_turned_texts_and_strip_line() {
    let tmp = tempfile::Builder::new().prefix("ecad-look-turned-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let path = crate::checks::ui::demo_file(&dir);
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = window(1536.0, 864.0, deltas.clone());
    h.state_mut().shell.state.theme = Theme::Light;
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let x02 = d.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&d, *c) == Some("-X02")).expect("-X02");
    let (_, r) = d.representations_of(ecad_model::Subject::Device(x02)).next().expect("-X02 drawn");
    let page = r.page;
    let t = h.state_mut();
    // A fourth -X02 position drawn away from the row, joined by the same bar: the row joins, the far one shows a stub.
    t.show_page(page).unwrap();
    t.cad.run("place", serde_json::json!({"symbol": "terminal_block", "at": [95, 200], "device": x02})).unwrap();
    t.cad.run("jumperbar", serde_json::json!({"strip": x02, "positions": "1-4"})).unwrap();
    let _ = t.cad.run("designationedit", serde_json::json!({"aspect": "location", "code": "JB1", "description": "Junction box"}));
    let d = doc(&mut h);
    if let Some(b) = ecad_electrical::locations::boxes_on(&d, page).into_iter().next() {
        let _ = h.state_mut().cad.run("textplace", serde_json::json!({"representation": b.rep, "kind": "box_label", "anchor": "e", "rotation": 90}));
    }
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let take = |h: &mut H, name: &str, p1: [i32; 2], p2: [i32; 2]| {
        h.state_mut().cad.run("zoom", serde_json::json!({"mode": "window", "p1": p1, "p2": p2})).unwrap();
        h.run_steps(6);
        let _ = shot(h, &deltas, &out.join(format!("look-turned-{name}.png")));
    };
    take(&mut h, "strip", [38, 207], [62, 223]);
    take(&mut h, "stubs", [30, 160], [115, 240]);
    // Descriptions shown, and -M01's tag block (tag and description) turned.
    let _ = h.state_mut().cad.run("setdefault", serde_json::json!({"key": "text.description.show", "level": "project", "value": "on"}));
    let d = doc(&mut h);
    let m01 = d.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&d, *c) == Some("-M01")).expect("-M01");
    let turned = d.representations_of(ecad_model::Subject::Device(m01)).find(|(_, r)| r.form == ecad_model::Form::Symbol);
    if let Some((rep, _)) = turned {
        let _ = h.state_mut().cad.run("textplace", serde_json::json!({"representation": rep, "rotation": 90}));
    }
    take(&mut h, "box", [18, 178], [78, 232]);
    take(&mut h, "tag", [28, 158], [72, 196]);
}
