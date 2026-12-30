//! One source for the words a person sees for a part's fields (docs/reference/fields.md, "Shown names"):
//! `FieldId::label`. On the demo, the Devices list, a cable, a strip, the printed BOM and the CSV all show the same
//! names, and a display name the project gives a field replaces it.

use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::settings::languages::all_words;
use crate::shell::on_the_demo::{H, demo};
use ecad_app::shell::ListsView;

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The words on screen, which hold none of a field's other words.
fn words(h: &mut H, at: &str) -> std::collections::BTreeSet<String> {
    h.run_steps(6);
    let w = all_words(h);
    for other in ["Maker", "Part number", "Article number", "Order code", "Quantity", "PE maker", "PE part number"] {
        assert!(!w.contains(other), "{at} shows {other:?}");
    }
    w
}

fn has(w: &std::collections::BTreeSet<String>, at: &str, names: &[&str]) {
    for n in names {
        assert!(w.contains(*n), "{at} shows {n:?}: {w:?}");
    }
}

/// The BOM's CSV headings, a unit of its rows, and the printed BOM page's headings in its `form`.
fn printed(h: &mut H, form: &str) -> (Vec<String>, String, Vec<String>) {
    use ecad_electrical::pages::generated::Laid;
    let columns: Vec<serde_json::Value> =
        ["description", "manufacturer", "manufacturer_part_no", "supplier_part_no", "qty"].iter().map(|c| json!({"field": c})).collect();
    run(h, "report", json!({"report": "Parts list", "form": form, "columns": columns}));
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        p.reports();
        let d = p.ledger.document().clone();
        let o = p.reports();
        let csv = ecad_electrical::reports::csv(
            &o.bom_table_with(ecad_electrical::reports::Group::Location, ecad_electrical::reports::BomView::of(&d), true),
            true,
        );
        let page = *d.page_order().iter().find(|x| d.pages()[*x].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)).unwrap();
        let heads = Laid::of(&d, page, ecad_model::GenKind::Report, Some(o)).cols.iter().map(|(n, _)| n.clone()).collect();
        let mut lines = csv.trim_start_matches('\u{feff}').lines().map(str::to_string);
        (lines.next().unwrap().split(',').map(str::to_string).collect(), lines.collect::<Vec<_>>().join("\n"), heads)
    })
    .unwrap()
}

#[test]
fn a_parts_fields_have_the_same_names_wherever_they_show() {
    let (_tmp, mut h, _) = demo("field-names");
    let part = ["Description", "Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No"];
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));

    // Project ▸ Devices: the list's columns, and the picked device's part.
    let k = doc(&mut h).components_tagged("-K01")[0];
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(k);
    h.set_size(eframe::egui::vec2(1920.0, 1600.0));
    h.run_steps(6);
    super::part_lines::more(&mut h, 0);
    has(&words(&mut h, "Devices"), "Devices", &[&["Tag"][..], &part[..]].concat());

    // The Parts list, with how many the device takes beside it.
    super::part_lines::in_parts_list(&mut h, "CT-9A-24VDC");
    has(&words(&mut h, "Parts list"), "Parts list", &["Qty", "Unit", "Pack size"]);

    // A cable's own part.
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(4);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([0]);
    has(&words(&mut h, "Cables"), "Cables", &["Cable type", "Description", "Manufacturer", "Manufacturer Part No"]);

    // A strip's parts: the fields of the one picked in its list.
    let x = doc(&mut h).components_tagged("-X01")[0];
    let rep = ecad_electrical::symbols::reps::goto(&doc(&mut h), x, None).unwrap();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().settings.inspector.folded.set_folded("notes", true, false);
    let w = words(&mut h, "strip");
    has(&w, "strip", &part);

    // The printed BOM, both forms, and the CSV.
    for form in ["list", "ruled"] {
        let (csv, rows, page) = printed(&mut h, form);
        for n in ["Description", "Manufacturer", "Manufacturer Part No", "Supplier Part No", "Qty"] {
            assert!(csv.iter().any(|x| x == n), "CSV: {n} in {csv:?}");
            assert!(page.iter().any(|x| x == n), "{form} page: {n} in {page:?}");
        }
        assert!(rows.contains(",each,") && !rows.contains(",pcs,"), "{rows}");
    }

    // A display name replaces the shown name on the screen, the page and the CSV.
    run(&mut h, "fieldrule", json!({"field": "part.supplier_part_no", "name": "Article No"}));
    let (csv, _, page) = printed(&mut h, "ruled");
    assert!([&csv, &page].iter().all(|x| x.iter().any(|n| n == "Article No") && !x.iter().any(|n| n == "Supplier Part No")), "{csv:?} {page:?}");
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(k);
    let w = words(&mut h, "Devices");
    assert!(w.contains("Article No") && !w.contains("Supplier Part No"), "{w:?}");
}

/// Every CSV and every printed list is headed in words a person reads: no code word (`bridge_group`), no other word for a
/// field than its shown name. The PLC's lists follow their own words (docs/design/plc.md).
#[test]
fn every_csv_and_printed_list_is_headed_by_shown_names() {
    use ecad_electrical::pages::generated::Laid;
    use ecad_electrical::reports::kept::ReportModels;
    use ecad_electrical::reports::{BomView, Group, ReportColumn, Table};
    use ecad_model::objects::report::{CableColumn, CableTypeColumn, FuseColumn, PartColumn, WireColumn, WireTypeColumn};
    use ecad_model::{GenKind, Word};
    let (_tmp, mut h, _) = demo("list-headings");
    run(&mut h, "report", crate::common::parts_list_with(&["supplier", "supplier_part_no"]));
    run(&mut h, "bomitem", json!({"description": "Cable ties", "qty": 2, "pack_size": 100}));
    let mut heads: Vec<(String, Vec<String>)> = Vec::new();
    for form in ["list", "ruled"] {
        run(&mut h, "report", json!({"report": "Parts list", "form": form}));
        let d = doc(&mut h);
        let o = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        let of = |t: &Table| (0..t.headers.len()).map(|i| t.heading(i).to_string()).collect::<Vec<_>>();
        for slot in ecad_electrical::releases::release::LISTS.iter().filter(|s| !["plc-nodes", "io-list", "io-test"].contains(&s.id)) {
            heads.push((slot.id.into(), of(&slot.table(&d, &o).unwrap_or_else(|| panic!("the demo has a {}", slot.id)))));
        }
        for group in [Group::Location, Group::Part] {
            for csv in [false, true] {
                heads.push((format!("BOM {group:?}"), of(&o.bom_table_with(group, BomView { nested: true, ..BomView::of(&d) }, csv))));
            }
        }
        heads.push(("terminal plan".into(), of(&o.terminal_block_table(None).0)));
        heads.push(("cores".into(), of(&o.core_table(*d.cables().keys().next().unwrap()))));
        heads.push(("checks".into(), of(&ecad_electrical::releases::release::checks_table(&d, &Default::default(), &Default::default(), false))));
        fn headed<C: ReportColumn + Word>() -> Vec<String> {
            C::ALL.iter().map(|c| c.header().to_string()).collect()
        }
        heads.push(("a wire list".into(), headed::<WireColumn>()));
        heads.push(("a cable list".into(), headed::<CableColumn>().into_iter().filter(|h| !h.starts_with("cable.user_")).collect()));
        heads.push(("a parts list".into(), headed::<PartColumn>().into_iter().filter(|h| !h.contains(".user_")).collect()));
        heads.push(("a cable type list".into(), headed::<CableTypeColumn>()));
        heads.push(("a wire type list".into(), headed::<WireTypeColumn>()));
        heads.push(("a fuse list".into(), headed::<FuseColumn>()));
        heads.push((
            "a device list".into(),
            headed::<ecad_model::objects::report::DeviceColumn>().into_iter().filter(|h| !h.contains(".user_")).collect(),
        ));
        heads.push(("a terminal list".into(), headed::<ecad_model::objects::report::TerminalColumn>()));
        let page = d.page_order()[0];
        for kind in GenKind::ALL.iter().filter(|k| !matches!(k, GenKind::PlcNodes | GenKind::IoTest | GenKind::Report)) {
            heads.push((format!("the {form} {} page", kind.title()), Laid::of(&d, page, *kind, Some(&o)).cols.into_iter().map(|(n, _)| n).collect()));
        }
    }
    let never =
        ["Maker", "Reference", "Part number", "Article number", "Order code", "Quantity", "Style", "Pack", "Type", "Category", "Cross-section"];
    for (list, names) in &heads {
        for n in names {
            let plain = n.starts_with(|c: char| c.is_uppercase()) && !n.contains('_');
            assert!(plain && !never.contains(&n.as_str()), "{list} is headed {n:?}: {names:?}");
        }
        // A part is always who makes it with their number for it, in that order.
        let at = |w: &str| names.iter().position(|n| n == w);
        assert_eq!(at("Manufacturer Part No").map(|i| i.checked_sub(1)), at("Manufacturer").map(Some), "{list}: {names:?}");
    }
}

#[test]
fn the_boms_csv_says_what_each_part_is_for_and_its_pack_size() {
    use ecad_electrical::reports::kept::ReportModels;
    let (_tmp, mut h, _) = demo("bom-function");
    let k = doc(&mut h).components_tagged("-K01")[0];
    let release = |h: &mut H, what: &str| {
        let d = doc(h);
        let slot = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "bom").unwrap();
        let t = slot.table(&d, &ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK)).unwrap();
        let at = |n: &str| t.headers.iter().position(|x| *x == n).unwrap_or_else(|| panic!("{n}: {:?}", t.headers));
        let r = t.rows.iter().find(|r| r[at("Description")].text == what).unwrap_or_else(|| panic!("{what}"));
        ["Function", "Qty", "Unit", "Pack size"].map(|n| r[at(n)].text.clone())
    };
    run(&mut h, "report", crate::common::parts_list_with(&["function", "unit", "pack_size"]));
    run(&mut h, "setfunction", json!({"device": k.hex(), "value": "=PUMP"}));
    run(&mut h, "bomitem", json!({"description": "Cable ties", "qty": 2, "pack_size": 100}));
    assert_eq!(release(&mut h, "Pump contactor"), ["=PUMP", "1", "each", ""]);
    assert_eq!(release(&mut h, "Cable ties"), ["", "2", "each", "100"]);
}
