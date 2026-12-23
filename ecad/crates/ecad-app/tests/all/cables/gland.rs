//! A gland chosen for the cable's diameter, on the demo's -W01 (docs/user/cables.md, "Glands"): the project lists the
//! glands it uses with the diameters each takes, and a cable whose type gives its diameter and no gland takes the
//! smallest that fits, in the cable list, Properties, the plate's Cable entry and Checks.

use ecad_app::cables::editor;
use ecad_app::shell::ListsView;
use ecad_electrical::cables::{CableField, Side};
use ecad_model::CableId;
use eframe::egui::{Rect, Shape};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

const GLANDS: &str = "wiring.cable_glands";

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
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

/// -W01's two glands as the kept cable list shows them, which a fresh build agrees with.
fn listed(h: &mut H) -> [Option<String>; 2] {
    let k = w01(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let (kept, fresh) = p
        .configure(&mut t.cad.session, |p| {
            p.reports();
            let d = p.ledger.document().clone();
            let of = |m: &ecad_electrical::reports::kept::ReportModels| m.cables().into_iter().find(|r| r.cable == k).unwrap().glands.clone();
            let fresh = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
            (of(p.kept_reports().unwrap()), of(&fresh))
        })
        .unwrap();
    assert_eq!(kept, fresh, "the list follows the edit");
    kept
}

/// The words of -W01's Checks rows about its glands.
fn noted(h: &mut H) -> Vec<String> {
    let k = w01(h);
    let v = run(h, "checks", json!({"kinds": ["no-gland"], "limit": 500}));
    v["checks"].as_array().unwrap().iter().filter(|r| r["object"]["cable"] == json!(k.hex())).map(|r| r["which"].as_str().unwrap().into()).collect()
}

fn both(g: &str) -> [Option<String>; 2] {
    [Some(g.into()), Some(g.into())]
}

/// -W01's type with a diameter and no gland of its own, in a project with three glands, listed largest first.
fn with_glands(h: &mut H, diameter: &str) {
    run(h, "setdefault", json!({"key": GLANDS, "value": "M25=10-16, M20=7-12, M16=4-8"}));
    cable_type(h, json!({"gland": null, "outer_diameter": diameter}));
}

#[test]
fn a_cable_takes_the_smallest_gland_that_fits_its_diameter() {
    let (_tmp, mut h, _) = demo("gland-fits");
    with_glands(&mut h, "11");
    assert_eq!(listed(&mut h), both("M20"), "11 mm fits M20 and M25");
    assert_eq!(noted(&mut h), Vec::<String>::new());

    // A thinner cable, then a changed list: the rows follow each.
    cable_type(&mut h, json!({"outer_diameter": "7.5"}));
    assert_eq!(listed(&mut h), both("M16"));
    run(&mut h, "setdefault", json!({"key": GLANDS, "value": "M25=5-16"}));
    assert_eq!(listed(&mut h), both("M25"));
    run(&mut h, "undo", json!({}));
    assert_eq!(listed(&mut h), both("M16"));

    // Properties shows it as worked out, not typed; the plate's list of cables names it.
    let k = w01(&mut h);
    let shown = editor::copy(&doc(&mut h), k).values[&CableField::Gland(Side::To)].clone();
    assert_eq!(shown, ("M16".to_string(), "from diameter"));
    assert!(doc(&mut h).cables()[&k].ends.to.gland.is_none(), "nothing is stored on the cable");
}

#[test]
fn a_gland_typed_on_the_cable_or_its_type_wins_over_the_diameter() {
    let (_tmp, mut h, _) = demo("gland-typed");
    with_glands(&mut h, "11");
    let k = w01(&mut h);
    run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"to": {"gland": "M32"}}}));
    assert_eq!(listed(&mut h), [Some("M20".into()), Some("M32".into())]);
    cable_type(&mut h, json!({"gland": "M40"}));
    assert_eq!(listed(&mut h), [Some("M40".into()), Some("M32".into())]);
}

#[test]
fn a_cable_no_listed_gland_takes_is_noted_with_its_diameter() {
    let (_tmp, mut h, _) = demo("gland-none");
    with_glands(&mut h, "30");
    assert_eq!(listed(&mut h), [None, None]);
    let rows = noted(&mut h);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|r| r.contains("30 mm")), "says the diameter no gland takes: {rows:?}");
    // A gland for it added to the list clears both rows.
    run(&mut h, "setdefault", json!({"key": GLANDS, "value": "M20=7-12, M40=20-32"}));
    assert_eq!(listed(&mut h), both("M40"));
    assert_eq!(noted(&mut h), Vec::<String>::new());
}

#[test]
fn a_gland_list_that_does_not_read_is_refused() {
    let (_tmp, mut h, _) = demo("gland-bad");
    for good in ["M20 = 7 - 12, PG 13.5=6-12.5", "none"] {
        run(&mut h, "setdefault", json!({"key": GLANDS, "value": good}));
    }
    for bad in ["M20", "M20=12-7", "M20=7", "M20=7-12, m20=8-13", "=7-12", "M20=a-b", "M20=-7-12"] {
        let r = h.state_mut().cad.run("setdefault", json!({"key": GLANDS, "value": bad}));
        assert!(r.is_err(), "{bad}: {r:?}");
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

/// Under Cables' Detail drawing, -W01's gland sizes and its open ends' words stay apart, however long either is.
#[test]
fn a_gland_size_never_touches_the_open_end_beside_it() {
    let (_tmp, mut h, _) = demo("gland-words");
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let k = w01(&mut h);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let i = r.cables.ids.iter().position(|c| *c == k).unwrap();
    r.cables.table.selection.set([i]);
    for (language, open) in [("en", "open end"), ("fr", "extrémité libre"), ("de", "offenes Ende")] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        for g in ["M20", "M63x1.5", "PG 13.5 long nut"] {
            run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"from": {"gland": g}, "to": {"gland": g}}}));
            h.run_steps(4);
            let ends = painted(&h, &[open]);
            assert!(ends.len() >= 2, "{language}: the open ends of the PE core: {ends:?}");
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
