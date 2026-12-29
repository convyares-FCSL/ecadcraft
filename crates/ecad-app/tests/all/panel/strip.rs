//! On a panel layout page the strip shows Select, Draw and Text, then Device, Rail, Trunking, Cut-out and
//! Dimension; a flyout item starts its tool with its choice typed. A footprint's and a panel item's wheels
//! hold Move, Rotate and Remove or Delete.

use crate::pages::project_panel::{doc, new_app};
use ecad_app::commands::actions::{self, Slot};
use ecad_app::shell::app::App;
use ecad_electrical::devices::kinds::ObjectKind;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

type H = Harness<'static, App>;

fn shell() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h
}

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase())
}

#[test]
fn a_panel_layout_page_is_shown_in_panels_with_its_tools_and_a_listed_item_starts_its_tool() {
    let mut h = shell();
    assert_eq!((h.query_by_label("Wire (W)").is_some(), h.query_by_label("Rail (I)").is_some()), (true, false), "a schematic page's set");
    let k = run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100]}));
    run(&mut h, "setprop", json!({"device": k["device"], "key": "location", "value": "+CP1"}));
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    let d = doc(&mut h);
    assert!(d.pages().values().any(|p| matches!(p.kind, ecad_model::PageKind::PanelLayout { .. })));
    h.run_steps(3);
    // The page is open in Draw, and Panels shows it in Layout.
    assert_eq!(h.state().shell_state().workspace, ecad_app::shell::Workspace::Draw, "adding it changes no workspace");
    assert!(!h.state().shell.no_page, "the page added is shown");
    crate::common::to_panels(&mut h);
    let s = h.state().shell_state();
    assert_eq!((s.workspace, s.tab()), (ecad_app::shell::Workspace::Panels, ecad_app::shell::Tab::Layout));
    for g in ["Rail (I)", "Trunking (U)", "Cut-out (O)", "Dimension (J)", "From list", "By tag", "Text (T)"] {
        assert!(h.query_by_label(g).is_some(), "{g} on a panel layout page");
    }
    for g in ["Wire (W)", "Cable (C)", "Terminal (N)", "PLC slot", "Location (L)"] {
        assert!(h.query_by_label(g).is_none(), "{g} is not");
    }
    let mount = ecad_app::commands::ribbon::groups(ecad_app::shell::Workspace::Panels, ecad_app::shell::Tab::Layout, Default::default())
        .iter()
        .find(|g| g.caption == "Mount")
        .unwrap();
    h.get_by_label(&ecad_app::shell::ribbon::group_name(mount)).click();
    h.run_steps(3);
    h.get_by_label("TS35 \u{d7} 15").click();
    h.run_steps(3);
    assert_eq!(running(&h).as_deref(), Some("rail"), "Rail \u{25b8} TS35 \u{d7} 15 starts the rail form");
    let log = &h.state().cad.session.log;
    assert!(!log.iter().rev().take(3).any(|l| l.contains("not") && l.contains("profile")), "the profile is taken: {log:?}");
}

#[test]
fn a_footprint_and_a_panel_item_have_their_wheels() {
    let ids = |k: ObjectKind| actions::wheel(k).map(|a| a.map(|a| a.id));
    let f = ids(ObjectKind::Footprint);
    assert_eq!(f[Slot::Left.index()], Some("panel.move"));
    assert_eq!(f[Slot::TopRight.index()], Some("panel.rotate"));
    assert_eq!(f[Slot::TopLeft.index()], Some("footprint.closeup"));
    assert_eq!(f[Slot::Bottom.index()], Some("object.properties"));
    assert_eq!(f[Slot::Right.index()], Some("footprint.goto"));
    assert_eq!(f[Slot::BottomLeft.index()], Some("footprint.remove"));
    assert_eq!(f[Slot::BottomRight.index()], Some("device.row"));
    let i = ids(ObjectKind::PanelItem);
    assert_eq!(i[Slot::Left.index()], Some("panel.move"));
    assert_eq!(i[Slot::BottomLeft.index()], Some("panelitem.delete"));
}
