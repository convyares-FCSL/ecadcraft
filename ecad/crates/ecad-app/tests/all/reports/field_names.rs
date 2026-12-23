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
    use ecad_electrical::pages::generated::{Laid, kind_of};
    use ecad_model::GenKind::BomLocation;
    run(h, "setdefault", json!({"key": "bom.page.form", "value": form}));
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        p.reports();
        let d = p.ledger.document().clone();
        let o = p.kept_reports().unwrap();
        let csv = ecad_electrical::reports::csv(
            &o.bom_table_with(ecad_electrical::reports::Group::Location, ecad_electrical::reports::BomView::of(&d), true),
            true,
        );
        let page = *d.page_order().iter().find(|x| kind_of(&d, **x) == Some(BomLocation)).unwrap();
        let heads = Laid::of(&d, page, BomLocation, Some(o)).cols.iter().map(|(n, _)| n.clone()).collect();
        let mut lines = csv.trim_start_matches('\u{feff}').lines().map(str::to_string);
        (lines.next().unwrap().split(',').map(str::to_string).collect(), lines.collect::<Vec<_>>().join("\n"), heads)
    })
    .unwrap()
}

#[test]
fn a_parts_fields_have_the_same_names_wherever_they_show() {
    let (_tmp, mut h, _) = demo("field-names");
    let part = ["Description", "Manufacturer", "Manufacturer Part No", "Supplier", "Supplier Part No", "Qty", "Pack size"];
    run(&mut h, "setdefault", json!({"key": "bom.column.article", "value": "on"}));

    // Project ▸ Devices: the list's columns, and the picked device's part.
    let k = doc(&mut h).components_tagged("-K01")[0];
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(k);
    has(&words(&mut h, "Devices"), "Devices", &[&["Tag"][..], &part[..]].concat());

    // A cable's own part.
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(4);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([0]);
    has(&words(&mut h, "Cables"), "Cables", &["Cable type", "Description", "Manufacturer", "Manufacturer Part No"]);

    // A strip's parts, each row naming its item first.
    let x = doc(&mut h).components_tagged("-X01")[0];
    let rep = ecad_electrical::symbols::reps::goto(&doc(&mut h), x, None).unwrap();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().settings.inspector.folded.set_folded("notes", true, false);
    let w = words(&mut h, "strip");
    has(&w, "strip", &["Manufacturer Part No", "End plate: Manufacturer", "End plate: Manufacturer Part No"]);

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
    run(&mut h, "fieldrule", json!({"field": "part.order_code", "name": "Article No"}));
    let (csv, _, page) = printed(&mut h, "ruled");
    assert!([&csv, &page].iter().all(|x| x.iter().any(|n| n == "Article No") && !x.iter().any(|n| n == "Supplier Part No")), "{csv:?} {page:?}");
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(4);
    h.state_mut().show_device_row(k);
    let w = words(&mut h, "Devices");
    assert!(w.contains("Article No") && !w.contains("Supplier Part No"), "{w:?}");
}
