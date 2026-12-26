//! Commands that land several symbols across wires in one go, on leads that a wire tees onto (two leads sharing one
//! terminal, as a pack draws a device's supply): terminals and PLC channels land, the tee still reaches both leads,
//! on the project as built and as saved and opened again.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn opened(path: &str) -> H {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    h
}

/// A new page with four leads 20 mm apart, the first two joined by a wire teed onto both at `y`, the last two
/// likewise; the line across them runs at y = 150.
fn leads_with_tees(h: &mut H, y: i32) -> ecad_model::PageId {
    ok(h, r#"newpage {"title":"Teed leads"}"#);
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120, 140, 160] {
        ok(h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    ok(h, &format!(r#"wire {{"points":[[100,{y}],[120,{y}]]}}"#));
    ok(h, &format!(r#"wire {{"points":[[140,{y}],[160,{y}]]}}"#));
    page
}

/// The open, loose or drawn-away ends where the tees meet the leads (the leads' own ends are open).
fn loose_at_tees(h: &mut H, page: ecad_model::PageId, y: i32) -> Vec<Value> {
    let number = ecad_model::document::book::page_number(&doc(h), page);
    let v = h.state_mut().cad.run("checks", json!({"kinds": ["open-end", "loose-wire", "drawn-away"]})).unwrap();
    v["checks"].as_array().unwrap().iter().filter(|c| c["page"] == json!(number) && c["at"][1].as_f64() == Some(f64::from(y))).cloned().collect()
}

/// The commands, each landing on all four leads along y = 150.
fn commands() -> [(&'static str, Value); 2] {
    [
        ("terminalblocks", json!({"from": [90, 150], "to": [170, 150]})),
        ("plcchannels", json!({"plc_type": "DI", "from": [90, 150], "to": [170, 150]})),
    ]
}

#[test]
fn terminals_and_channels_land_on_leads_a_wire_tees_onto_also_after_a_reopen() {
    let tmp = tempfile::Builder::new().prefix("ecad-teed-leads-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    // The tee on either side of the line; the same pages again for after the reopen.
    let mut later = Vec::new();
    for (cmd, params) in commands() {
        for y in [200, 110] {
            let page = leads_with_tees(&mut h, y);
            let r = h.state_mut().cad.run(cmd, params.clone());
            r.unwrap_or_else(|e| panic!("{cmd} across leads teed at y={y}: {e}"));
            h.run_steps(2);
            let loose = loose_at_tees(&mut h, page, y);
            assert!(loose.is_empty(), "{cmd}: the tee at y={y} still reaches both leads: {loose:?}");
            later.push((cmd, params.clone(), y, leads_with_tees(&mut h, y)));
        }
    }
    h.state_mut().save_as(&path).unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    drop(h);
    let mut h = opened(&path);
    for (cmd, params, y, page) in later {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        let r = h.state_mut().cad.run(cmd, params);
        r.unwrap_or_else(|e| panic!("{cmd} across leads teed at y={y}, after a reopen: {e}"));
        h.run_steps(2);
        let loose = loose_at_tees(&mut h, page, y);
        assert!(loose.is_empty(), "{cmd} after a reopen: the tee at y={y} still reaches both leads: {loose:?}");
    }
}
