//! `--part one-key`: a line joined to another contact block than the one it is drawn to is named, and one that is right is not.

use ecad_bench::one_key;
use ecad_canvas::Session;
use ecad_engine::project::Project;
use ecad_model::{Author, Op, RouteEnd};
use serde_json::json;

#[test]
fn a_line_joined_to_the_other_block_is_named() {
    ecad_engine::install();
    let mut s = Session::empty();
    let project = Project::create(&mut s, "Blocks", 0x101_4B02).unwrap();
    let made = s.execute("place", &json!({"symbol": "pbnc", "at": [100, 200], "contacts": "21/22 NC, 11/12 NC"})).unwrap();
    s.execute("place", &json!({"symbol": "nc", "device": made["device"], "at": [160, 200]})).unwrap();
    let mut doc = project.read(&mut s, |p, _| p.ledger.document().clone()).unwrap();
    let points: Vec<_> = doc.connection_points().iter().map(|(t, x)| (x.label.clone().unwrap().to_string(), *t)).collect();
    let point = |label: &str| points.iter().find(|(l, _)| l == label).unwrap().1;
    let top = ecad_model::connectivity::derive::connection_point_position(&doc, doc.page_order()[0], point("21")).unwrap();
    s.execute("wire", &json!({"points": [[top.x, top.y + 30.0], [top.x, top.y]]})).unwrap();
    doc = project.read(&mut s, |p, _| p.ledger.document().clone()).unwrap();
    let said = one_key::of(&doc);
    assert!(said.contains("one symbol for 21 and 11, 22 and 12") && !said.contains("WRONG") && said.contains("; 0 lines"), "{said}");

    let (id, before) = doc.routes().iter().next().map(|(id, r)| (*id, r.clone())).unwrap();
    let mut after = before.clone();
    after.ends.iter_mut().filter(|e| e.point().is_some()).for_each(|e| *e = RouteEnd::Point(point("11")));
    let mut ledger = project.read(&mut s, |p, _| p.ledger.clone()).unwrap();
    ledger.commit(Author::User, "Join", vec![Op::ModifyRoute { id, before, after }]).unwrap();
    let said = one_key::of(ledger.document());
    assert!(said.contains("a line drawn to 21 is joined to 11") && said.contains("; 1 lines"), "{said}");
}
