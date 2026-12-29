//! Glands on the demo's -W01 (docs/user/cables.md, "Glands"): an end's gland is chosen by rule for the cable's diameter,
//! shield and armour, picked by hand, or marked as none; Checks says when one picked does not suit the cable as it is
//! now; one with a part is on the BOM.

use ecad_app::cables::editor;
use ecad_app::shell::ListsView;
use ecad_electrical::cables::glands::{self, AtEnd};
use ecad_electrical::cables::{self, Side, Source};
use ecad_model::{CableId, StyleCatalogue};
use eframe::egui::{Rect, Shape};
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

fn refused(h: &mut H, id: &str, p: Value) -> String {
    h.state_mut().cad.run(id, p.clone()).expect_err(&format!("{id} {p}")).to_string()
}

fn w01(h: &mut H) -> CableId {
    doc(h).cables_tagged("-W01")[0]
}

/// Sets fields of -W01's cable type.
fn cable_type(h: &mut H, fields: Value) {
    let k = w01(h);
    let d = doc(h);
    let id = d.cables()[&k].cable_type.clone().unwrap();
    let name = ecad_model::registry::styles::name(&d, &ecad_electrical::styles::cable::CATALOGUE, &id);
    run(h, "setstyle", json!({"catalogue": "cable", "name": name, "fields": fields}));
}

/// A gland type of the project's own.
fn gland_type(h: &mut H, name: &str, fields: Value) {
    run(h, "setstyle", json!({"catalogue": "gland", "new": true, "name": name, "fields": fields}));
}

/// Sets -W01's end `side` (`from`, `to`).
fn end(h: &mut H, side: &str, set: Value) {
    let k = w01(h).hex();
    run(h, "cableedit", json!({"cable": k, "set": {side: set}}));
}

/// -W01's two glands as the kept cable list shows them, which a fresh build agrees with, BOM and Checks included.
fn listed(h: &mut H) -> [Option<String>; 2] {
    let k = w01(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| {
        let d = p.ledger.document().clone();
        let fresh = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        let kept = p.reports();
        let of = |m: &ecad_electrical::reports::kept::ReportModels| m.cables().into_iter().find(|r| r.cable == k).unwrap().glands.clone();
        assert_eq!(of(kept), of(&fresh), "the list follows the edit");
        let bom = |m: &ecad_electrical::reports::kept::ReportModels| {
            m.bom_with(Default::default(), false).iter().map(|r| format!("{r:?}")).collect::<Vec<_>>()
        };
        assert_eq!(bom(kept), bom(&fresh), "the BOM follows the edit");
        of(kept)
    })
    .unwrap()
}

/// The words of -W01's Checks rows of `kind`.
fn noted(h: &mut H, kind: &str) -> Vec<String> {
    let k = w01(h);
    let v = run(h, "checks", json!({"kinds": [kind], "limit": 500}));
    v["checks"].as_array().unwrap().iter().filter(|r| r["object"]["cable"] == json!(k.hex())).map(|r| r["which"].as_str().unwrap().into()).collect()
}

/// The BOM rows holding glands: part number and quantity.
fn on_bom(h: &mut H) -> Vec<(String, String)> {
    let v = run(h, "bom", json!({"limit": 500}));
    let rows = v["rows"].as_array().unwrap_or_else(|| panic!("{v}"));
    let of_gland = |r: &&Value| r["manufacturer_part_no"].as_str().is_some_and(|p| p.starts_with("GW-"));
    rows.iter().filter(of_gland).map(|r| (r["manufacturer_part_no"].as_str().unwrap_or_default().into(), r["qty"].to_string())).collect()
}

fn both(g: &str) -> [Option<String>; 2] {
    [Some(g.into()), Some(g.into())]
}

/// The project's stock glands, one of each size: the diameters are their maker's.
fn stock(h: &mut H) {
    for (size, from, to) in [("M16", 5, 10), ("M20", 7, 13), ("M25", 10, 17)] {
        gland_type(h, &format!("Stock {size}"), json!({"size": size, "diameter_from": from, "diameter_to": to}));
    }
}

/// A standard size is a size: with nobody's diameters there is no fit to judge, and nothing is said of it.
#[test]
fn a_standard_size_says_nothing_of_the_cable() {
    let (_tmp, mut h, _) = demo("gland-size-only");
    cable_type(&mut h, json!({"outer_diameter": "100"}));
    assert_eq!(listed(&mut h), [None, None], "there is nothing to choose from");
    end(&mut h, "from", json!({"gland": "M12"}));
    assert_eq!(listed(&mut h), [Some("M12".into()), None]);
    assert!(noted(&mut h, "no-gland").is_empty() && noted(&mut h, "gland-unsuited").is_empty());
    let k = w01(&mut h);
    let shown = editor::copy(&doc(&mut h), k).glands;
    assert!(shown.iter().all(|g| g.why_none.is_none() && g.unsuited.is_empty()), "{shown:?}");
}

#[test]
fn an_end_takes_the_smallest_gland_for_the_cable_and_follows_its_type() {
    let (_tmp, mut h, _) = demo("gland-fits");
    stock(&mut h);
    cable_type(&mut h, json!({"outer_diameter": "11"}));
    assert_eq!(listed(&mut h), both("M20"), "11 mm fits M20 and M25");
    // A decimal comma reads as a point.
    cable_type(&mut h, json!({"outer_diameter": "7,5"}));
    assert_eq!(listed(&mut h), both("M16"));
    run(&mut h, "undo", json!({}));
    assert_eq!(listed(&mut h), both("M20"));
    let k = w01(&mut h);
    let d = doc(&mut h);
    assert_eq!(cables::gland(&d, k, Side::To), Some(("Stock M20".into(), Source::Rule)));
    assert!(d.cables()[&k].ends.to.gland.is_chosen(), "nothing is stored on the cable");
    assert!(noted(&mut h, "no-gland").is_empty() && noted(&mut h, "gland-unsuited").is_empty());
}

#[test]
fn a_gland_type_with_a_part_is_chosen_before_one_without() {
    let (_tmp, mut h, _) = demo("gland-own");
    stock(&mut h);
    cable_type(&mut h, json!({"outer_diameter": "11"}));
    gland_type(
        &mut h,
        "Works M25",
        json!({"size": "M25", "diameter_from": 9, "diameter_to": 17, "manufacturer": "Gland Works", "manufacturer_part_no": "GW-25"}),
    );
    assert_eq!(listed(&mut h), both("M25"));
    // A standard size the project has given a part and its diameters is one it uses.
    let fields = json!({"diameter_from": 10, "diameter_to": 14, "manufacturer": "Gland Works", "manufacturer_part_no": "GW-PG16"});
    run(&mut h, "setstyle", json!({"catalogue": "gland", "name": "PG16", "fields": fields}));
    assert_eq!(listed(&mut h), both("PG16"));
}

/// The usual mistake: the cable is changed to a shielded one and the standard gland stays.
#[test]
fn a_picked_gland_is_warned_about_as_soon_as_the_cable_no_longer_suits_it() {
    let (_tmp, mut h, _) = demo("gland-suits");
    stock(&mut h);
    cable_type(&mut h, json!({"outer_diameter": "11"}));
    end(&mut h, "from", json!({"gland": "Stock M20"}));
    assert!(noted(&mut h, "gland-unsuited").is_empty());

    cable_type(&mut h, json!({"shield": "overall"}));
    let rows = noted(&mut h, "gland-unsuited");
    assert_eq!(rows.len(), 1, "only the end where one was picked: {rows:?}");
    assert!(rows[0].contains("shielded") && rows[0].contains("M20"), "{rows:?}");
    assert_eq!(listed(&mut h), [Some("M20".into()), None], "picked stays; no gland here is for shielded cable");
    assert!(noted(&mut h, "no-gland").iter().all(|r| r.contains("shielded")), "the other end says what is missing");

    // Connected inside, an ordinary gland is right, picked or chosen.
    end(&mut h, "from", json!({"shield_inside": true}));
    end(&mut h, "to", json!({"shield_inside": true}));
    assert!(noted(&mut h, "gland-unsuited").is_empty());
    assert_eq!(listed(&mut h), both("M20"));

    // Armour, then a diameter outside the gland's: each its own reason.
    cable_type(&mut h, json!({"armoured": true}));
    assert!(noted(&mut h, "gland-unsuited")[0].contains("armoured"));
    cable_type(&mut h, json!({"armoured": null, "outer_diameter": "14.5"}));
    let rows = noted(&mut h, "gland-unsuited");
    assert!(rows.len() == 1 && rows[0].contains("14.5 mm") && rows[0].contains("13 mm"), "{rows:?}");
    // A gland type edited to take it clears the row; the cable is not touched.
    run(&mut h, "setstyle", json!({"catalogue": "gland", "name": "Stock M20", "fields": {"diameter_to": "15"}}));
    assert!(noted(&mut h, "gland-unsuited").is_empty());
}

#[test]
fn a_gland_for_shielded_cable_is_chosen_for_a_shielded_cable_only() {
    let (_tmp, mut h, _) = demo("gland-shield");
    stock(&mut h);
    cable_type(&mut h, json!({"outer_diameter": "11", "shield": "overall"}));
    gland_type(&mut h, "EMC M20", json!({"size": "M20 EMC", "diameter_from": 7, "diameter_to": 12, "for_shielded": true}));
    assert_eq!(listed(&mut h), both("M20 EMC"));
    assert!(noted(&mut h, "no-gland").is_empty());
    // Pairs' own shields end at terminals, not in the gland.
    cable_type(&mut h, json!({"shield": "pairs"}));
    assert_eq!(listed(&mut h), both("M20"));
}

#[test]
fn an_end_without_a_gland_and_a_cable_without_a_diameter_are_not_faults() {
    let (_tmp, mut h, _) = demo("gland-none");
    stock(&mut h);
    cable_type(&mut h, json!({"outer_diameter": "100"}));
    let rows = noted(&mut h, "no-gland");
    assert!(rows.len() == 2 && rows.iter().all(|r| r.contains("100 mm")), "says the diameter no gland type takes: {rows:?}");
    end(&mut h, "from", json!({"gland": "none"}));
    end(&mut h, "to", json!({"gland": "none"}));
    assert_eq!(listed(&mut h), [None, None]);
    assert!(noted(&mut h, "no-gland").is_empty());

    // With no diameter none is chosen, the end says why, and one picked is not judged on size.
    cable_type(&mut h, json!({"outer_diameter": null}));
    end(&mut h, "from", json!({"gland": null}));
    end(&mut h, "to", json!({"gland": "M63"}));
    let k = w01(&mut h);
    assert!(matches!(glands::at(&doc(&mut h), k, Side::From), Some(AtEnd::NotChosen(_))));
    let shown = editor::copy(&doc(&mut h), k).glands;
    assert!(shown[0].why_none.as_ref().is_some_and(|w| w.contains("outer diameter")), "{shown:?}");
    assert!(noted(&mut h, "no-gland").is_empty() && noted(&mut h, "gland-unsuited").is_empty());
}

#[test]
fn a_gland_with_a_part_is_on_the_bom_for_each_end_that_has_one() {
    let (_tmp, mut h, _) = demo("gland-bom");
    end(&mut h, "from", json!({"gland": "M20"}));
    end(&mut h, "to", json!({"gland": "M20"}));
    assert!(on_bom(&mut h).is_empty(), "a standard size has no part");
    assert_eq!(noted(&mut h, "no-part").iter().filter(|r| r.contains("M20")).count(), 2, "each end's gland is listed as having no part");

    run(&mut h, "setstyle", json!({"catalogue": "gland", "name": "M20", "fields": {"manufacturer": "Gland Works", "manufacturer_part_no": "GW-20"}}));
    listed(&mut h);
    // One in each location its cable ends in.
    assert_eq!(on_bom(&mut h), [("GW-20".to_string(), "1".to_string()), ("GW-20".to_string(), "1".to_string())]);
    assert!(noted(&mut h, "no-part").iter().all(|r| !r.contains("M20")));
    end(&mut h, "to", json!({"gland": "none"}));
    listed(&mut h);
    assert_eq!(on_bom(&mut h).len(), 1);
}

#[test]
fn a_gland_type_whose_diameters_do_not_read_is_refused() {
    let (_tmp, mut h, _) = demo("gland-bad");
    stock(&mut h);
    for bad in [
        json!({"diameter_from": "13", "diameter_to": "9"}),
        json!({"diameter_to": "-3"}),
        json!({"diameter_from": "a"}),
        json!({"for_shielded": "maybe"}),
    ] {
        refused(&mut h, "setstyle", json!({"catalogue": "gland", "new": true, "name": "Bad", "fields": bad}));
    }
    // One of the two changed past the other it inherits.
    refused(&mut h, "setstyle", json!({"catalogue": "gland", "name": "Stock M20", "fields": {"diameter_from": "14"}}));
    let k = w01(&mut h).hex();
    let e = refused(&mut h, "cableedit", json!({"cable": k, "set": {"to": {"gland": "M21"}}}));
    assert!(e.contains("M21"), "{e}");
}

#[test]
fn a_gland_type_in_use_is_deleted_only_with_another_in_its_place() {
    let (_tmp, mut h, _) = demo("gland-delete");
    gland_type(&mut h, "Brass M20", json!({"size": "M20", "diameter_from": 6, "diameter_to": 14}));
    end(&mut h, "to", json!({"gland": "Brass M20"}));
    refused(&mut h, "deletestyle", json!({"catalogue": "gland", "name": "Brass M20"}));
    run(&mut h, "deletestyle", json!({"catalogue": "gland", "name": "Brass M20", "replace_with": "M25"}));
    let k = w01(&mut h);
    assert_eq!(cables::gland(&doc(&mut h), k, Side::To), Some(("M25".into(), Source::Here)));
}

/// By hand: the gland types in Settings ▸ Standards, then a cable's ends in Properties.
#[test]
fn an_ends_gland_is_picked_and_its_shield_ticked_in_properties() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let shot = |h: &H, deltas: &Deltas, name: &str| {
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = crate::canvas::mouse::shot(h, deltas, &out.join(name));
        }
    };
    cable_type(&mut h, json!({"outer_diameter": "11"}));
    gland_type(
        &mut h,
        "Brass M20",
        json!({"size": "M20", "diameter_from": "7", "diameter_to": "12.5", "manufacturer": "Gland Works", "manufacturer_part_no": "GW-20", "supplier": "Cable Shop", "supplier_part_no": "CS-20", "description": "Cable gland M20, brass"}),
    );
    h.state_mut().open_standards_at(StyleCatalogue::Gland);
    h.run_steps(6);
    h.state_mut().settings.standards.style_focus = Some(18);
    h.run_steps(6);
    shot(&h, &deltas, "gland-types.png");
    h.state_mut().open_standards_at(StyleCatalogue::Cable);
    h.run_steps(4);
    h.state_mut().settings.standards.style_focus = Some(1);
    h.run_steps(6);
    shot(&h, &deltas, "gland-cable-type.png");
    h.state_mut().close_settings();
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = w01(&mut h);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let i = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([i]);
    r.cables.details = true;
    h.run_steps(8);
    h.get_by_id("ecad.project.detail.cable.gland.to").scroll_to_me();
    h.run_steps(4);
    shot(&h, &deltas, "gland-ends.png");
    let pick = |h: &mut H, end: &str, item: &str| {
        let id = format!("ecad.project.detail.cable.gland.{end}");
        h.get_by_id(&id).scroll_to_me();
        h.run_steps(4);
        h.get_by_id(&id).click();
        h.run_steps(6);
        h.get_all_by_label(item).last().unwrap().click();
        h.run_steps(6);
    };
    pick(&mut h, "from", "M20");
    pick(&mut h, "to", "No gland at this end");
    let at = |h: &mut H, s| glands::at(&doc(h), k, s).unwrap();
    assert_eq!(at(&mut h, Side::From), AtEnd::Picked(ecad_model::StyleRef::Builtin("m20".into())));
    assert_eq!(at(&mut h, Side::To), AtEnd::None);
    cable_type(&mut h, json!({"shield": "overall"}));
    h.run_steps(6);
    shot(&h, &deltas, "gland-warned.png");
    let id = "ecad.project.detail.cable.shield_inside.from";
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(6);
    assert!(doc(&mut h).cables()[&k].ends.from.shield_inside);
    run(&mut h, "undo", json!({}));
    if crate::pages::project_panel::shots().is_some() {
        end(&mut h, "to", json!({"gland": null, "shield_inside": true}));
        end(&mut h, "from", json!({"gland": "Brass M20", "shield_inside": true}));
        h.state_mut().show_project_tab(ListsView::Reports);
        h.run_steps(8);
        shot(&h, &deltas, "gland-bom.png");
        h.state_mut().show_project_tab(ListsView::Checks);
        h.run_steps(8);
        shot(&h, &deltas, "gland-checks.png");
    }
}

/// Every text painted in the last frame that contains one of `words`, with where it is.
fn painted(h: &H, words: &[&str]) -> Vec<(String, Rect)> {
    fn walk(shape: &Shape, words: &[&str], out: &mut Vec<(String, Rect)>) {
        match shape {
            Shape::Text(t) if words.iter().any(|w| t.galley.text().contains(w)) => {
                out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2())));
            }
            Shape::Vec(v) => v.iter().for_each(|s| walk(s, words, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|s| walk(&s.shape, words, &mut out));
    out
}

/// A gland with a part is one row, however many cable ends take it; one without is named with what has no part, once for
/// each end, as Checks lists it.
#[test]
fn glands_are_one_row_per_part_and_those_without_one_are_named_at_the_end() {
    let (_tmp, mut h, _) = demo("gland-rows");
    let ends = 2 * doc(&mut h).cables().len();
    assert!(ends > 0, "the demo has a cable");
    for (k, _) in doc(&mut h).cables().clone() {
        run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"gland": "M20"}, "to": {"gland": "M20"}}}));
    }
    let read = |h: &mut H| {
        let d = doc(h);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| {
            let o = p.reports();
            assert_eq!(o.unbought(&d).len(), o.unbought_count(), "the count is what is named");
            let named = o.unbought(&d).into_iter().filter(|(_, what)| what.english().contains("gland")).count();
            let rows: Vec<_> =
                o.bom(ecad_electrical::reports::Group::Part).into_iter().filter(|r| r.manufacturer_part_no.as_deref() == Some("GW-20")).collect();
            (named, rows.iter().map(|r| r.qty_text()).collect::<Vec<_>>())
        })
        .unwrap()
    };
    assert_eq!(read(&mut h), (ends, vec![]));
    run(&mut h, "setstyle", json!({"catalogue": "gland", "name": "M20", "fields": {"manufacturer": "Gland Works", "manufacturer_part_no": "GW-20"}}));
    assert_eq!(read(&mut h), (0, vec![ends.to_string()]));
    // With a maker and no number yet, they still add up.
    run(&mut h, "setstyle", json!({"catalogue": "gland", "name": "M20", "fields": {"manufacturer_part_no": null}}));
    let v = run(&mut h, "bom", json!({"group": "part", "limit": 500}));
    let rows: Vec<&Value> = v["rows"].as_array().unwrap().iter().filter(|r| r["manufacturer"] == "Gland Works").collect();
    assert_eq!(rows.iter().map(|r| r["qty"].to_string()).collect::<Vec<_>>(), [ends.to_string()]);
}

/// Under Cables' Detail drawing, -W01's gland sizes and its open core's words stay apart, however long either is, and the
/// core is said to be open once at each end, by its row.
#[test]
fn a_gland_size_never_touches_the_open_end_beside_it() {
    let (_tmp, mut h, _) = demo("gland-words");
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    // A fifth core on no wire, the last drawn, beside the gland's words.
    let k = w01(&mut h);
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"cores": "1,2,3,GNYE,5"}}));
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let i = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([i]);
    for (language, open, again) in [("en", "open", "open end"), ("fr", "ouverte", "extrémité libre"), ("de", "offen", "offenes Ende")] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        for g in ["M20", "M63x1.5", "PG 13.5 long nut"] {
            if g != "M20" && language == "en" {
                gland_type(&mut h, g, json!({"size": g}));
            }
            run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"gland": g}, "to": {"gland": g}}}));
            h.run_steps(4);
            let ends: Vec<_> = painted(&h, &[open]).into_iter().filter(|(t, _)| t == open).collect();
            assert!(ends.len() >= 2, "{language}: the open ends of core 5: {ends:?}");
            assert!(painted(&h, &[again]).is_empty(), "{language}: said again");
            // The drawing's gland words, not the table's cell: on the open ends' level.
            let glands: Vec<_> = painted(&h, &[g]).into_iter().filter(|(_, r)| (r.top() - ends[0].1.top()).abs() < 40.0).collect();
            assert_eq!(glands.len(), 2, "{language} {g}: {glands:?} beside {ends:?}");
            for (a, ra) in &glands {
                for (b, rb) in &ends {
                    assert!(!ra.expand(2.0).intersects(*rb), "{language}: {a:?} at {ra:?} touches {b:?} at {rb:?}");
                }
            }
        }
    }
}
