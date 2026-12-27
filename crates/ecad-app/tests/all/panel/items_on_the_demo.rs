//! What stands on +CP1 of the demo and is set in Properties: a trunking run's type and the enclosure's IP rating and description, as they
//! read on the BOM. `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_model::PanelItemKind;
use ecad_model::objects::panel::TrunkingType;
use ecad_model::{EnclosureId, PageId};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, take};
use crate::pages::project_workspace::{H, harness};

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// The demo on the layout page of its first enclosure.
fn layout(deltas: &Deltas) -> (tempfile::TempDir, H, EnclosureId, PageId) {
    let dir = tempfile::Builder::new().prefix("ecad panel items ").tempdir().unwrap();
    let mut h = harness(deltas.clone());
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let e = *d.enclosures().keys().next().unwrap();
    let page = ecad_electrical::panel::page_of(&d, e).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    // Only the Page card open, so its rows have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Page;
    }
    h.run_steps(8);
    (dir, h, e, page)
}

/// Every row of the BOM in words.
fn bom(h: &mut H) -> Vec<String> {
    let v = run(h, "bom", json!({}));
    let rows = v["rows"].as_array().cloned().unwrap_or_default();
    rows.iter().filter_map(|r| r["description"].as_str().map(str::to_string)).collect()
}

#[test]
fn a_type_and_an_ip_rating_typed_in_properties_are_on_the_bom() {
    let deltas = Deltas::default();
    let (_dir, mut h, e, _) = layout(&deltas);
    let code = ecad_electrical::panel::checks::code(&doc(&mut h), &doc(&mut h).enclosures()[&e]);
    run(&mut h, "enclosure", json!({"location": code, "ip_rating": "IP65", "manufacturer_part_no": "ENC-1"}));
    let _ = take(&h, &deltas, "1-enclosure.png");
    let trunking = |h: &mut H| {
        doc(h).panel_items().iter().find(|(_, it)| it.enclosure == e && matches!(it.kind, PanelItemKind::Trunking { .. })).map(|(id, _)| *id)
    };
    let item = trunking(&mut h).unwrap();
    run(&mut h, "trunking", json!({"item": item.hex(), "type": "custom:Halogen-free", "manufacturer_part_no": "TR-1"}));
    super::right_panel::select_item(&mut h, &item.hex());
    assert!(h.query_by_id("ecad.panel.trunking.type.name").is_some());
    let _ = take(&h, &deltas, "2-trunking.png");
    h.get_by_id("ecad.panel.trunking.type").click();
    h.run_steps(20);
    assert!(h.query_by_label("Slotted").is_some());
    let _ = take(&h, &deltas, "3-types.png");
    let d = doc(&mut h);
    assert!(matches!(&d.panel_items()[&item].kind, PanelItemKind::Trunking { trunking_type: TrunkingType::Custom(_), .. }));
    let said = bom(&mut h);
    assert!(said.iter().any(|w| w.starts_with("Enclosure ") && w.ends_with(" IP65")), "{said:?}");
}
