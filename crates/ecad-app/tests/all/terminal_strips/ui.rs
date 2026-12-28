//! Headless in the app: fixture T, Place Terminals, a bridge, the
//! strip's offer, the Reports Terminals and Cables tabs, a terminal strip plan page and the Checks rows
//! with their fixes. Screenshots are written when `ECAD_TESTER_SHOTS` names a folder and a wgpu
//! adapter exists; they are never committed.

use std::path::PathBuf;
use std::sync::Arc;

use ecad_electrical::checks::Kind;
use ecad_model::Subject;
use egui_kittest::Harness;
use {ecad_app::pages::project_panel, ecad_app::reports::panel};

use crate::canvas::mouse::{Deltas, doc, harness_with, ok, shot};

type H = Harness<'static, ecad_app::shell::app::App>;

fn save(h: &H, deltas: &Deltas, name: &str) {
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(PathBuf::from)
        && std::fs::create_dir_all(&dir).is_ok()
        && shot(h, deltas, &dir.join(name)).is_none()
    {
        eprintln!("no wgpu adapter: {name} skipped");
    }
}

fn view(h: &mut H, x0: f64, y0: f64, x1: f64, y1: f64) {
    let height = (y1 - y0).max((x1 - x0) * 800.0 / 520.0);
    let per_px = height / 800.0;
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let centre = ecad_canvas::geom::Vec2::new((x0 + x1) / 2.0 - 70.0 * per_px, (y0 + y1) / 2.0);
        let _ = st.set_view(ecad_canvas::View { center: centre, height });
    }
    h.run_steps(3);
}

#[test]
fn terminal_strips_in_the_app() {
    let deltas: Deltas = Arc::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    // Fixture T.
    ok(&mut h, r#"locationbox {"location":"+CP1","corners":[[20,150],[400,280]]}"#);
    ok(&mut h, r#"locationbox {"location":"+FIELD","corners":[[20,20],[400,140]]}"#);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,220]}"#);
    ok(&mut h, r#"place {"symbol":"coil","at":[150,220]}"#);
    let d = doc(&mut h);
    let (k1, k2) = (d.components_tagged("-K01")[0], d.components_tagged("-K02")[0]);
    ok(&mut h, &format!(r#"place {{"symbol":"no","at":[200,220],"device":"{}"}}"#, k1.hex()));
    ok(&mut h, &format!(r#"place {{"symbol":"no","at":[250,220],"device":"{}"}}"#, k2.hex()));
    ok(&mut h, r#"place {"symbol":"motor3","at":[105,50]}"#);
    ok(&mut h, r#"place {"symbol":"pbno","at":[250,60]}"#);
    ok(&mut h, r#"wire {"points":[[100,215],[100,60]]}"#);
    ok(&mut h, r#"wire {"points":[[150,215],[150,100],[105,100],[105,60]]}"#);
    ok(&mut h, r#"wire {"points":[[200,215],[200,95],[110,95],[110,60]]}"#);
    ok(&mut h, r#"wire {"points":[[250,215],[250,65]]}"#);
    ok(&mut h, r#"cableslash {"from":[90,120],"to":[260,120],"tag":"-W01"}"#);
    let cable = *doc(&mut h).cables().keys().next().unwrap();
    // Its type is one of the project's cable types (the Cables table's Cable type column names it).
    ok(&mut h, r#"setstyle {"catalogue":"cable","new":true,"name":"YSLY-JZ 7G1.5","fields":{"size":"1.5"}}"#);
    ok(&mut h, &format!(r#"cableedit {{"cable":"{}","set":{{"cable_type":"YSLY-JZ 7G1.5"}}}}"#, cable.hex()));
    // Place Terminals and a bridge.
    ok(&mut h, r#"terminalblocks {"from":[90,170],"to":[260,170]}"#);
    let d = doc(&mut h);
    let x1 = d.components_tagged("-X01")[0];
    // Each terminal by its first point (the north side of its circle).
    assert_eq!(d.connection_points_of(x1).count(), 16, "four terminals, a point on each side of each circle");
    let mut terms: Vec<(String, ecad_model::ConnectionPointId)> = d
        .connection_points_of(x1)
        .filter(|(_, x)| x.key == Some(ecad_model::PointKey::Edge(ecad_model::Compass::N)))
        .map(|(t, x)| (x.label.as_ref().map(ToString::to_string).unwrap(), t))
        .collect();
    terms.sort();
    assert_eq!(terms.len(), 4);
    ok(&mut h, &format!(r#"bridge {{"from":"{}","to":"{}"}}"#, terms[2].1.hex(), terms[3].1.hex()));
    ok(&mut h, &format!(r#"strip {{"strip":"{}","offer":"8+1PE"}}"#, x1.hex()));
    view(&mut h, 60.0, 30.0, 300.0, 250.0);
    save(&h, &deltas, "028-strip.png");
    // Properties of a terminal: the offer, the counts, Show plan.
    let rep = d.representations_of(Subject::Device(x1)).next().unwrap().0;
    h.state_mut().goto_symbol(rep).unwrap();
    h.run_steps(4);
    let sections = h.state().props.lock().unwrap().view.sections.clone();
    let rows: Vec<_> = sections.iter().flat_map(|s| s.rows.iter()).collect();
    assert!(rows.iter().any(|r| r.key == ecad_electrical::terminal_strips::parts::OFFER_ROW && r.value == "8+1PE"), "{rows:?}");
    assert!(rows.iter().any(|r| r.key == "terminal_block_counts" && r.value == "4 drawn, 5 spare"), "{rows:?}");
    // Reports ▸ Terminals and ▸ Cables.
    h.state_mut().show_plan(Some(x1));
    h.run_steps(4);
    let r = h.state().dialogs.reports.as_ref().unwrap();
    assert_eq!(r.tab, panel::Tab::TerminalBlocks);
    let t = r.table().clone();
    assert_eq!(t.rows.len(), 9, "four drawn, five spare (8+1PE is 9 positions)");
    assert_eq!(t.rows[0][1].text, "-K01:A2");
    assert_eq!(t.rows[0][10].text, "-M01:U1");
    save(&h, &deltas, "028-reports-terminals.png");
    // The Terminals tab follows an edit while it is shown, once for each, and an edit no strip shows changes no row of it:
    // for one strip and for All.
    for strip in [Some(x1), None] {
        h.state_mut().show_plan(strip);
        h.run_steps(3);
        let shown = h.state().dialogs.reports.as_ref().unwrap();
        let (copies, before) = (shown.copies, shown.table().clone());
        ok(&mut h, &format!(r#"partset {{"device":"{}","manufacturer":"Maker","manufacturer_part_no":"K-{}"}}"#, k2.hex(), copies));
        h.run_steps(3);
        let shown = h.state().dialogs.reports.as_ref().unwrap();
        assert!(shown.copies <= copies + 1, "followed once");
        assert!(*shown.table() == before, "an unrelated edit changes no row");
        let copies = shown.copies;
        let offer = if strip.is_some() { "9" } else { "8+1PE" };
        ok(&mut h, &format!(r#"strip {{"strip":"{}","offer":"{offer}"}}"#, x1.hex()));
        h.run_steps(3);
        assert_eq!(h.state().dialogs.reports.as_ref().unwrap().copies, copies + 1, "the strip's own edit copies once");
    }
    // Locations are stored, never inherited: accept each device's proposal (its go-to
    // symbol's context), as a person does from the inspector's Use link.
    let d = doc(&mut h);
    let proposals: Vec<(ecad_model::DeviceId, String)> = d
        .devices()
        .keys()
        .filter(|c| ecad_electrical::locations::is_device(&d, **c))
        .filter_map(|c| {
            let r = &d.representations()[&ecad_electrical::symbols::reps::goto(&d, *c, None)?];
            ecad_electrical::locations::rep_context(&d, r, &mut ecad_electrical::locations::BoxCache::default()).value.map(|v| (*c, v))
        })
        .collect();
    for (c, v) in proposals {
        ok(&mut h, &format!(r#"setlocation {{"device":"{}","value":"{v}"}}"#, c.hex()));
    }
    use ecad_widgets::table::TableSource;
    // The cable report: Wiring ▸ Cables reads -W01 with its type, cores, ends, used and spare.
    h.state_mut().show_list(ecad_app::shell::ListsView::Cables);
    h.run_steps(4);
    {
        let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
        let k = v.ids.iter().position(|c| *c == cable).expect("-W01 is listed");
        let words = ecad_widgets::table::Words::default();
        let row: Vec<String> = v.source.columns().iter().map(|c| v.source.cell(k, c.id).text(&words).to_string()).collect();
        for want in ["-W01", "YSLY-JZ 7G1.5", "7", "4 of 7"] {
            assert!(row.iter().any(|t| t == want), "{want} in {row:?}");
        }
        for end in ["+CP1", "+FIELD"] {
            assert!(row.iter().any(|t| t.starts_with(end)), "the {end} end in {row:?}");
        }
    }
    save(&h, &deltas, "028-reports-cables.png");
    // Show cores: the cable selected, one core row per offered core.
    h.state_mut().show_cores(cable);
    h.run_steps(6);
    let v = &h.state().dialogs.reports.as_ref().unwrap().cables;
    assert_eq!(v.selected().and_then(|k| v.ids.get(k).copied()), Some(cable), "-W01 is selected");
    assert_eq!(v.cores.keys().len(), 7, "one row per offered core");
    h.state_mut().dialogs.reports = None;
    // A terminal plan page.
    ok(&mut h, &format!(r#"newpage {{"generated":"terminal_blocks","strip":"{}"}}"#, x1.hex()));
    h.run_steps(3);
    ok(&mut h, "zoom e");
    h.run_steps(3);
    save(&h, &deltas, "028-plan-page.png");
    // Checks: too many terminals, fixed by Offer drawn.
    let page1 = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page1).unwrap();
    h.run_steps(2);
    ok(&mut h, &format!(r#"strip {{"strip":"{}","offer":"2"}}"#, x1.hex()));
    h.state_mut().panel.tab = project_panel::Tab::Checks;
    h.run_steps(4);
    let rows = h.state().panel.checks.rows().to_vec();
    assert!(rows.iter().any(|r| r.check.kind == Kind::TooManyTerminalBlocks), "{rows:?}");
    save(&h, &deltas, "028-checks.png");
    h.state_mut().panel_action(project_panel::Action::OfferDrawn(x1));
    h.run_steps(3);
    assert_eq!(ecad_electrical::terminal_strips::offer_of(&doc(&mut h), x1).map(|o| o.text()).as_deref(), Some("4"));
}
