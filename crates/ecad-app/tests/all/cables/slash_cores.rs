//! Two slashes of one cable on a page, each with its own cores, and a wire of the first moved under the second
//! (docs/user/cables.md, "Which cores a slash shows"): the drawing, Checks and the panel's data keep saying what each
//! slash was drawn over.

use serde_json::{Value, json};

use crate::common::{Opts, harness, points_at};
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::H;

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(3);
    r
}

#[test]
fn a_wire_moved_under_the_other_slash_stays_with_its_own() {
    let tmp = tempfile::Builder::new().prefix("ecad-slash-cores-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness(Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    let page: ecad_model::PageId = serde_json::from_value(run(&mut h, "newpage", json!({"title": "Two slashes"}))["page"].clone()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let xs = [100.0, 110.0, 130.0, 140.0];
    for (y, tag, location) in [(230.0, "X91", "+L1"), (150.0, "X92", "+L2")] {
        let points = points_at(h.state_mut(), &xs.map(|x| (x, y)));
        let device = doc(&mut h).connection_points()[&points[0]].device().unwrap();
        for (key, value) in [("tag", tag), ("location", location)] {
            run(&mut h, "setprop", json!({"device": device.hex(), "key": key, "value": value}));
        }
    }
    for x in [100, 130, 140] {
        run(&mut h, "wire", json!({"points": [[x, 230], [x, 150]]}));
    }
    run(&mut h, "wire", json!({"points": [[110, 230], [110, 222], [112, 222], [112, 158], [110, 158], [110, 150]]}));
    let k = run(&mut h, "cablenew", json!({"tag": "-W91", "cores": "4"}))["cable"].clone();
    run(&mut h, "cableslash", json!({"from": [96, 198], "to": [116, 202], "cable": k}));
    run(&mut h, "cableslash", json!({"from": [126, 178], "to": [146, 182], "cable": k}));
    let k: ecad_model::CableId = serde_json::from_value(k).unwrap();
    let shown = |h: &mut H| -> Vec<Vec<String>> {
        let mut v: Vec<Vec<String>> = ecad_electrical::cables::slash::slashes(&doc(h), k).into_iter().map(|s| s.cores).collect();
        v.sort();
        v
    };
    assert_eq!(shown(&mut h), [["1", "2"], ["3", "4"]]);
    run(&mut h, "zoom", json!({"mode": "window", "p1": [85, 140], "p2": [165, 240]}));
    take(&h, &deltas, "slash-cores-before.png");
    // The second wire's middle, moved to between the third and the fourth.
    let d = doc(&mut h);
    let route = *d.routes().iter().find(|(_, r)| r.page == page && r.points.len() == 6).unwrap().0;
    let item = d.representations_of(ecad_model::Subject::Route(route)).next().unwrap().1.items[0];
    let handle = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap().hex()
    };
    // Its grips are each corner and, between them, each segment: the third segment's.
    run(&mut h, "grip.stretch", json!({"handle": handle, "index": 5, "to": [135, 190]}));
    assert_eq!(shown(&mut h), [["1", "2"], ["3", "4"]]);
    let rows = run(&mut h, "checks", json!({"kinds": ["slash-misses-core"]}));
    assert_eq!(rows["checks"], json!([]), "the first slash is drawn on to it");
    take(&h, &deltas, "slash-cores-after.png");
}
