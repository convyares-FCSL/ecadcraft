//! What a part line has, set in the device's panel (docs/user/reports.md, "Part lines").

use serde_json::json;

use super::part_lines::{in_devices, in_list, in_parts_list, more, part, run, type_into};
use crate::common::{ById as _, has_key};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_model::DeviceId;

/// Devices with `c` picked, and part line `n` in the panel.
fn picked(h: &mut H, c: DeviceId, n: u8) {
    in_devices(h, c);
    part(h, n);
}

/// Devices with strip `x` picked, and the part its list calls `name`.
fn strip_part(h: &mut H, x: DeviceId, n: u8, name: &str) {
    use egui_kittest::kittest::Queryable as _;
    in_devices(h, x);
    h.get_by_id(&format!("{}.pick", ecad_app::inspector::PARTS)).click();
    h.run_steps(4);
    h.query_all_by_label(name).last().unwrap().click();
    h.run_steps(4);
    more(h, n);
}

#[test]
fn the_panel_makes_an_accessory_the_main_part() {
    let (_tmp, mut h, _) = demo("make-main-part");
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": k.hex(), "manufacturer_part_no": "CT-9A"}));
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"manufacturer_part_no": "AB-1NO"}}));
    picked(&mut h, k, 1);
    h.get_by_id("ecad.inspector.part.make_main").click();
    h.run_steps(6);
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!((d.manufacturer_part_no(), d.accessories[0].line.manufacturer_part_no()), (Some("AB-1NO"), Some("CT-9A")));
    assert!(!has_key(&h, "ecad.inspector.part.make_main"), "the main part is shown, which is one already");
    // Its words are the part's own, over the device's.
    type_into(&mut h, "ecad.inspector.part.0.description", "Aux block");
    let after = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!(after.description, d.description);
    assert_eq!(after.main.unwrap().description.unwrap().as_str(), "Aux block");
}

#[test]
fn a_parts_contacts_are_typed_in_the_panel_and_shown_as_the_parts() {
    use ecad_electrical::references::devices::parse::offer_of;
    let (_tmp, mut h, _) = demo("part-contacts");
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    let made = run(&mut h, "place", json!({"symbol": "coil", "at": [300, 100]}));
    let (tag, k) = (made["tag"].as_str().unwrap().to_string(), DeviceId::parse(made["device"].as_str().unwrap()).unwrap());
    run(&mut h, "partset", json!({"device": tag, "contacts": "3P"}));
    run(&mut h, "partline", json!({"device": tag, "add": {"manufacturer_part_no": "AB-1NO"}}));
    picked(&mut h, k, 1);
    type_into(&mut h, "ecad.inspector.part.1.contacts", "1NO");
    assert_eq!(offer_of(&doc(&mut h), k).map(|(text, _)| text).as_deref(), Some("3P+1NO"));
    let rep = ecad_electrical::symbols::reps::goto(&doc(&mut h), k, None).unwrap();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.run_steps(6);
    let view = h.state().props.lock().unwrap().view.clone();
    let row = view.sections.iter().flat_map(|s| &s.rows).find(|r| r.key == "contacts").unwrap();
    assert_eq!((row.value.as_str(), row.inherited), ("3P+1NO", true), "the parts' list, not one typed here");
}

#[test]
fn a_lines_kit_what_it_is_for_and_its_unit_are_set_in_the_panel() {
    let (_tmp, mut h, _) = demo("kit-for-unit");
    run(&mut h, "newpage", json!({"title": "Fuse bank"}));
    run(&mut h, "place", json!({"symbol": "fusebank4", "at": [100, 200], "tag": "F20"}));
    let bank = doc(&mut h).components_tagged("-F20")[0];
    run(&mut h, "partline", json!({"device": bank.hex(), "add": {"manufacturer_part_no": "INS-5", "qty": "2", "unit": "m"}}));
    picked(&mut h, bank, 1);
    type_into(&mut h, "ecad.inspector.part.1.kit", "Starter set");
    type_into(&mut h, "ecad.inspector.part.1.for", "1-3");
    let line = doc(&mut h).devices()[&bank].accessories[0].clone();
    assert_eq!(line.kit.map(|k| k.to_string()).as_deref(), Some("Starter set"));
    assert_eq!(line.applies_to.len(), 3);
    // What it is counted in is beside the Parts list, with how many.
    in_parts_list(&mut h, "INS-5");
    super::part_types::pick(&mut h, &in_list(1, "unit"), "each");
    assert_eq!(doc(&mut h).devices()[&bank].accessories[0].line.counted_in(), ecad_model::objects::loose_part::ItemUnit::Each);
    // The main part serves the whole device and is in no kit.
    picked(&mut h, bank, 1);
    h.get_by_id("ecad.inspector.part.make_main").scroll_to_me();
    h.run_steps(4);
    h.get_by_id("ecad.inspector.part.make_main").click();
    h.run_steps(6);
    assert!(!has_key(&h, "ecad.inspector.part.0.for") && !has_key(&h, "ecad.inspector.part.0.kit"));
    assert_eq!(doc(&mut h).devices()[&bank].main.as_deref().unwrap().count().to_string(), "6", "two for each of three fuses");
}

#[test]
fn a_connector_halfs_part_is_set_in_the_panel() {
    let (_tmp, mut h, _) = demo("half-part");
    let made = run(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [300, 100]}));
    let (tag, x) = (made["tag"].as_str().unwrap().to_string(), DeviceId::parse(made["device"].as_str().unwrap()).unwrap());
    run(&mut h, "partset", json!({"device": format!("{tag}.P"), "manufacturer_part_no": "PLG-4"}));
    picked(&mut h, x, 101);
    let field = |key: &str| format!("ecad.inspector.part.101.{key}");
    type_into(&mut h, &field("supplier"), "Shop");
    in_parts_list(&mut h, "PLG-4");
    type_into(&mut h, &in_list(101, "qty"), "3");
    type_into(&mut h, &in_list(101, "pack_size"), "1, 5");
    let d = doc(&mut h).devices()[&x].clone();
    let plug = &d.device_type.as_connector().unwrap().plug;
    assert_eq!((plug.supplier(), plug.count().to_string().as_str(), plug.pack_size.to_string().as_str()), (Some("Shop"), "3", "1, 5"));
    assert!(d.main.is_none() && d.accessories.is_empty(), "nothing else changed");
}

#[test]
fn an_accessorys_connector_half_is_picked_in_the_panel() {
    let (_tmp, mut h, _) = demo("accessory-half");
    let made = run(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [300, 100]}));
    let (tag, x) = (made["tag"].as_str().unwrap().to_string(), DeviceId::parse(made["device"].as_str().unwrap()).unwrap());
    run(&mut h, "partline", json!({"device": tag, "add": {"manufacturer_part_no": "HOOD-4"}}));
    let row = |h: &mut H| {
        let b = run(h, "bom", json!({}));
        b["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "HOOD-4").unwrap().to_string()
    };
    assert!(row(&mut h).contains(&format!("{tag}.S")), "the first half's until one is picked: {}", row(&mut h));
    picked(&mut h, x, 1);
    super::part_types::pick(&mut h, "ecad.inspector.part.1.half", &format!("{tag}.P"));
    let half = ecad_electrical::reports::bom::part_rows(&doc(&mut h), x).into_iter().find(|r| r.n == 1).unwrap().half.unwrap();
    assert_eq!(half.now, ecad_model::objects::parts::Half::Plug);
    assert!(row(&mut h).contains(&format!("{tag}.P")), "{}", row(&mut h));
}

/// Reports with the row of loose item `id` picked, its part in the panel.
fn pick_item(h: &mut H, id: ecad_model::LoosePartId) {
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::Reports);
    h.run_steps(8);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.items.iter().position(|i| *i == Some(id)).expect("the item's row");
    r.list.parts.table.selection.set([at]);
    h.run_steps(6);
}

#[test]
fn an_items_tag_location_and_function_are_set_in_the_panel() {
    let (_tmp, mut h, _) = demo("item-function");
    let made = run(&mut h, "bomitem", json!({"description": "Cable tray", "qty": "3", "unit": "m"}));
    let id: ecad_model::LoosePartId = serde_json::from_value(made["item"].clone()).unwrap();
    pick_item(&mut h, id);
    let field = |key: &str| format!("ecad.project.detail.part.0.{key}");
    type_into(&mut h, &field("tag"), "wd1");
    type_into(&mut h, &field("function"), "=TRAY");
    type_into(&mut h, &field("location"), "+YARD");
    type_into(&mut h, &field("description"), "Cable tray 200");
    let d = doc(&mut h);
    let item = &d.loose_parts()[&id];
    let code = |a, k: String| ecad_electrical::locations::designations::designation_of(&d, a, &k);
    use ecad_electrical::locations::designations::Aspect;
    assert_eq!(code(Aspect::Function, item.function.unwrap().hex()).as_deref(), Some("=TRAY"));
    assert_eq!(code(Aspect::Location, item.location.unwrap().hex()).as_deref(), Some("+YARD"));
    assert_eq!((item.tag.as_ref().unwrap().as_str(), item.description()), ("-WD01", Some("Cable tray 200")));
}

#[test]
fn a_strips_accessory_is_ticked_in_the_panel_and_its_blanks_show_the_projects() {
    let (_tmp, mut h, _) = demo("strip-parts");
    let x = doc(&mut h).components_tagged("-X01")[0];
    run(&mut h, "strippart", json!({"project": true, "item": "end_stop", "manufacturer_part_no": "ES-1"}));
    let slot = |h: &mut H| {
        ecad_electrical::reports::bom::part_rows(&doc(h), x).into_iter().find(|r| r.unset.manufacturer_part_no() == Some("ES-1")).unwrap()
    };
    let id = |n: u8, key: &str| format!("ecad.inspector.part.{n}.{key}");
    let n = slot(&mut h).n;
    strip_part(&mut h, x, n, "End stop \u{b7} ES-1");
    h.get_by_id(&id(n, "consumable")).click();
    h.run_steps(6);
    type_into(&mut h, &id(n, "supplier"), "Shop");
    let r = slot(&mut h);
    assert_eq!((r.on_bom, r.supplier.as_deref(), r.manufacturer_part_no), (ecad_model::objects::parts::OnBom::Consumables, Some("Shop"), None));
    assert!(!has_key(&h, &id(n, "unit")) && !has_key(&h, &id(n, "type")), "a piece of the strip, of no other kind");
}

#[test]
fn a_qty_and_pack_a_strips_part_takes_from_the_project_are_not_shown_as_typed() {
    use egui_kittest::kittest::NodeT as _;
    let (_tmp, mut h, _) = demo("strip-part-defaults");
    let x = doc(&mut h).components_tagged("-X01")[0];
    run(&mut h, "strippart", json!({"project": true, "item": "end_stop", "manufacturer_part_no": "ES-1", "qty": "2", "pack_size": "10"}));
    run(&mut h, "accessory", json!({"strip": x.hex(), "at": "start", "items": ["end_stop"]}));
    in_parts_list(&mut h, "ES-1");
    let row = |h: &mut H| {
        ecad_electrical::reports::bom::part_rows(&doc(h), x).into_iter().find(|r| r.unset.manufacturer_part_no() == Some("ES-1")).unwrap()
    };
    let r = row(&mut h);
    assert_eq!((r.qty.as_str(), r.qty_typed), ("2", false), "two each are bought");
    let field = |key: &str| in_list(r.n, key);
    let shown = |h: &H, key: &str| {
        let n = h.get_by_id(&field(key));
        let n = n.accesskit_node();
        (n.value().unwrap_or_default(), n.placeholder().unwrap_or_default().to_string())
    };
    assert_eq!(shown(&h, "qty"), (String::new(), "2".to_string()));
    assert_eq!(shown(&h, "pack_size"), (String::new(), "10".to_string()));
    type_into(&mut h, &field("qty"), "3");
    assert_eq!((shown(&h, "qty").0.as_str(), row(&mut h).qty.as_str()), ("3", "3"));
    type_into(&mut h, &field("qty"), "");
    assert_eq!((shown(&h, "qty").0.as_str(), row(&mut h).qty.as_str()), ("", "2"), "cleared, it is the project's again");
    // Its main part, the feed-through terminals', does the same.
    run(&mut h, "strippart", json!({"project": true, "item": "feedthrough", "qty": "2"}));
    let main = |h: &mut H| ecad_electrical::reports::bom::part_rows(&doc(h), x)[0].clone();
    assert_eq!((main(&mut h).qty.as_str(), main(&mut h).qty_typed), ("2", false));
    run(&mut h, "strippart", json!({"project": true, "item": "feedthrough", "manufacturer_part_no": "TB-1"}));
    in_parts_list(&mut h, "TB-1");
    type_into(&mut h, &in_list(0, "qty"), "3");
    assert_eq!((main(&mut h).qty.as_str(), main(&mut h).qty_typed), ("3", true));
    type_into(&mut h, &in_list(0, "qty"), "");
    assert_eq!((main(&mut h).qty.as_str(), main(&mut h).qty_typed), ("2", false));
}
