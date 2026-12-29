//! Wire and cable rating checks: the Rating sections of Project ▸ Wires and Cables,
//! on the demo project. With `ECAD_TESTER_SHOTS` set, writes a screenshot of each.
//!
//! **Every rating value here is synthetic** (made up for the test; none is from a standard).

use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use eframe::egui::{self, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Collect, Deltas};
use crate::pages::project_panel::{doc, ok, rev3_app as new_app};

pub(crate) type H = Harness<'static, App>;

/// The synthetic rating table (not from any standard).
const SYNTHETIC: &str =
    "# synthetic values for tests; not from any standard\\ncapacity,E,pvc,3,1.5,20\\ngrouping,E,3,0.90\\nresistance,5,1.5,10.0\\n";

pub(super) fn harness(deltas: Deltas) -> H {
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

pub(crate) fn show(h: &mut H, v: ListsView) {
    h.state_mut().show_project_tab(v);
    h.run_steps(6);
}

/// The demo, rated: Power L1 rated 27 A at 30 °C (synthetic), panel 40 °C, the motor breaker -Q11 (2.5–4 A, so
/// 4 A), the L1 wire from Q11:2 bundled 0.80; -W01 on the synthetic table, method E, 35 °C, 3 grouped, 12 m,
/// protected by -Q11.
fn rated(h: &mut H, dir: &std::path::Path) -> (ecad_model::WireId, ecad_model::CableId) {
    let path = crate::checks::ui::demo_file(dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(h);
    let q11 = d.devices().iter().find(|(_, c)| c.tag().is_some_and(|t| t.trim_start_matches('-') == "Q11")).map(|(id, _)| *id).unwrap();
    let tag = d.devices()[&q11].tag().unwrap().to_string();
    // The L1 wire leaving Q11:2 downwards.
    let wire = d
        .wires()
        .iter()
        .find(|(_, c)| {
            c.potential.map(|p| d.settings().wiring.potential_name(p)).as_deref() == Some("L1")
                && c.ends.iter().any(|t| d.connection_points().get(t).is_some_and(|x| x.device() == Some(q11) && x.label.as_deref() == Some("2")))
        })
        .map(|(id, _)| *id)
        .unwrap();
    let w01 = d.cables_tagged("-W01")[0];
    ok(h, r#"setstyle {"catalogue":"wire","id":"l1","fields":{"rated_current":"27","rated_at":"30","max_temperature":"70"}}"#);
    ok(h, r#"setdefault {"key":"rating.panel_temperature","level":"project","value":"40"}"#);
    ok(h, &format!(r#"rating {{"wire":"{}","bundling":"0.80"}}"#, wire.hex()));
    ok(h, &format!(r#"ratingtable {{"name":"Test (synthetic)","source":"made up for tests","csv":"{SYNTHETIC}"}}"#));
    let d = doc(h);
    let table = ecad_model::registry::styles::rows(&d, &ecad_electrical::styles::ratingtable::CATALOGUE)[0].id.text();
    ok(h, &format!(r#"setdefault {{"key":"rating.table","level":"project","value":"{table}"}}"#));
    ok(h, &format!(r#"setprop {{"cable":"{}","key":"length","value":"12 m"}}"#, w01.hex()));
    ok(h, &format!(r#"setprop {{"cable":"{}","key":"cores","value":"H07RN-F 4G1.5"}}"#, w01.hex()));
    // The cable's volt drop rests on the motor's 2.6 A, at 400 V on its three lines.
    super::volt_drop::all_supplies(h);
    ok(h, &format!(r#"rating {{"cable":"{}","basis":"table","method":"E","ambient":35,"grouped":3,"protected_by":"{tag}"}}"#, w01.hex()));
    (wire, w01)
}

#[test]
fn the_wire_and_cable_rating_sections_show_their_rows() {
    let tmp = tempfile::Builder::new().prefix("ecad-057-ui-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    let (wire, w01) = rated(&mut h, &dir);
    // 2.05: the wire, its Rating section after Made as.
    show(&mut h, ListsView::Wires);
    let k = h.state().dialogs.reports.as_ref().unwrap().wires.source.ids.iter().position(|c| *c == wire).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.selection.set([k]);
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.reveal(&[k]);
    h.run_steps(8);
    assert!(h.query_by_label_contains("Rated: 27 A at 30 \u{b0}C").is_some(), "Rated row");
    assert!(h.query_by_label_contains("Panel: \u{d7} 0.87 40 \u{b0}C").is_some(), "Panel row");
    assert!(h.query_by_label_contains("Bundled: \u{d7} 0.80").is_some(), "Bundled row");
    assert!(h.query_by_label_contains("Carries: 18.8 A").is_some(), "Carries row");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-2.05.png"));
    }
    // 2.06: the cable, its Rating section after Part.
    show(&mut h, ListsView::Cables);
    let k = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == w01).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([k]);
    h.run_steps(8);
    assert!(h.query_by_label_contains("Table: 20 A 1.5 mm\u{b2} \u{b7} E \u{b7} Test (synthetic)").is_some(), "Table row");
    assert!(h.query_by_label_contains("Carries: 16.9 A").is_some(), "Carries row");
    assert!(h.query_by_label_contains("Volt drop: 0.2 %").is_some(), "Volt drop row");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-2.06.png"));
    }
}

/// A drawn cable: each core in its cable type's colour, the Colour column filled; folding the Detail panel
/// hides the drawing; the ribbon's Swap ends swaps the cable's ends in the project, and Undo puts them back.
#[test]
fn the_cable_is_drawn_end_to_end_in_its_core_colours() {
    let tmp = tempfile::Builder::new().prefix("ecad-057-cable-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let deltas: Deltas = std::sync::Arc::default();
    let mut h = harness(deltas.clone());
    let (_, w01) = rated(&mut h, &dir);
    // Cores numbered, so each core's wire columns have a number to swap.
    ok(&mut h, r#"setdefault {"key":"wiring.number_cores","value":"yes"}"#);
    ok(&mut h, r#"renumberwires {}"#);
    ok(&mut h, r#"setstyle {"catalogue":"cable","new":true,"name":"NYM-J 5G1.5","fields":{"size":"1.5","core_colours":"BN,BK,GY,BU,GNYE"}}"#);
    let d = doc(&mut h);
    let ty = ecad_model::registry::styles::rows(&d, &ecad_electrical::styles::cable::CATALOGUE)
        .into_iter()
        .find(|r| r.name == "NYM-J 5G1.5")
        .unwrap()
        .id
        .text();
    ok(&mut h, &format!(r#"cableedit {{"cable":"{}","set":{{"cable_type":"{ty}","cores":null}}}}"#, w01.hex()));
    show(&mut h, ListsView::Cables);
    let k = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == w01).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([k]);
    h.run_steps(8);
    // The Detail panel draws the selected cable end to end.
    assert!(h.query_by_label_contains("-W01 drawn end to end, 5 cores").is_some(), "the drawing");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-cable-view-v2-list.png"));
    }
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let colours: Vec<Option<String>> = r.cables.cores.rows.keys.iter().map(|i| r.cables.cores.colour(*i)).collect();
    assert_eq!(colours, ["BN", "BK", "GY", "BU", "GNYE"].map(|c| Some(c.to_string())).to_vec());
    let drawing = r.cables.drawing(k);
    assert_eq!(drawing.cores.iter().map(|c| c.colour.clone().unwrap_or_default()).collect::<Vec<_>>(), ["BN", "BK", "GY", "BU", "GNYE"]);
    // The type's fifth core has no wire: an open end, until ticked Not used.
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let fifth = r.cables.cores.rows.keys.iter().copied().find(|i| r.cables.cores.rows.text(*i, "Core") == "4").unwrap();
    assert!(r.cables.cores.is_open(fifth));
    let its_row = r.cables.cores.rows.keys.iter().position(|i| *i == fifth).unwrap();
    let open_rows = |h: &mut H| doc_checks(h).into_iter().filter(|c| c.kind == ecad_electrical::checks::Kind::CoreOpen).count();
    assert_eq!(open_rows(&mut h), 1);
    for end in ["From", "To"] {
        assert!(h.query_all_by_label(end).next().is_some(), "the board's column {end}");
    }
    // v3: the row's fixes and the panel's buttons, the shared splitter.
    let fix = doc_checks(&mut h).into_iter().find(|c| c.kind == ecad_electrical::checks::Kind::CoreOpen).and_then(|c| c.fix);
    assert_eq!(fix, Some(ecad_electrical::checks::Fix::CoreOpen(w01, 0)));
    assert!(h.query_by_label(ecad_app::checks::panel::GO_TO_OPEN_END).is_some(), "the panel's Go to the open end");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-cable-view-v3.png"));
    }
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-cable-view-v2-open.png"));
    }
    // The last switch of its row.
    let switches = h.get_all_by_label(ecad_app::cables::list::NOT_USED_TOGGLE).count() / 5;
    h.get_all_by_label(ecad_app::cables::list::NOT_USED_TOGGLE).nth((its_row + 1) * switches - 1).unwrap().click();
    h.run_steps(6);
    assert!(h.state().dialogs.reports.as_ref().unwrap().cables.cores.is_unused(fifth), "ticked");
    assert_eq!(open_rows(&mut h), 0, "a ticked core is no error");
    let d = doc(&mut h);
    assert!(d.cables()[&w01].cores.iter().any(|m| m.label_str() == Some("4") && m.is_spare()), "the core is stored Spare");
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("057-cable-view-v2-ticked.png"));
    }
    ok(&mut h, "u");
    assert_eq!(open_rows(&mut h), 1, "one undo takes the tick back");
    // Folding the Detail panel hides the drawing; unfolded, the ribbon's Swap ends swaps the ends in the project.
    h.get_by_label("Detail").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("drawn end to end").is_none());
    h.get_by_label("Detail").click();
    h.run_steps(4);
    let ends = |h: &H| {
        let d = h.state().dialogs.reports.as_ref().unwrap().cables.drawing(k);
        (d.cores.iter().map(|c| (c.from.clone(), c.to.clone())).collect::<Vec<_>>(), d.glands.clone())
    };
    let before = ends(&h);
    assert!(before.0.iter().any(|(f, t)| !f.is_empty() && !t.is_empty() && f != t), "a core drawn end to end: {before:?}");
    // Each core's wire at the From end and at the To end (the core table's two wire columns): they swap
    // with the ends, as From and To do, and the undo puts them back.
    let wires = |h: &H| {
        let c = &h.state().dialogs.reports.as_ref().unwrap().cables.cores;
        (0..c.rows.rows.len()).map(|k| c.end_wires(k)).collect::<Vec<_>>()
    };
    let wires_before = wires(&h);
    assert!(wires_before.iter().any(|(c, f)| !c.is_empty() && !f.is_empty()), "both ends have a wire: {wires_before:?}");
    crate::shell::on_the_demo::from_panel(&mut h, "Cable", "Swap ends");
    let crossed: Vec<(String, String)> = wires_before.iter().map(|(c, f)| (f.clone(), c.clone())).collect();
    assert_eq!(wires(&h), crossed, "the two ends' wire columns swap");
    assert!(doc(&mut h).cables()[&w01].from_end.is_some(), "written to the project");
    let swapped = ends(&h);
    let flipped: Vec<(String, String)> = before.0.iter().map(|(f, t)| (t.clone(), f.clone())).collect();
    let used = |v: &[(String, String)]| v.iter().filter(|(f, t)| !f.is_empty() && !t.is_empty()).cloned().collect::<Vec<_>>();
    assert_eq!(used(&swapped.0), used(&flipped), "each core's From and To are swapped");
    assert!(h.query_by_label_contains("drawn end to end").is_some());
    ok(&mut h, "u");
    h.run_steps(4);
    assert!(doc(&mut h).cables()[&w01].from_end.is_none(), "one undo puts it back");
    assert_eq!(used(&ends(&h).0), used(&before.0));
    assert_eq!(wires(&h), wires_before, "the wire columns are back");
}

fn doc_checks(h: &mut H) -> Vec<ecad_electrical::checks::Check> {
    let d = doc(h);
    ecad_engine::checks::all(&d, 0.01)
}
