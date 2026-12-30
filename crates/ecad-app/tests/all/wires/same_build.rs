//! The same commands give the same project: the demo built twice has the same wires, each the same way round, the
//! same cable ends and the same terminal plan, though every object's id is new each build. And a cable keeps its From
//! end when its cores' wires are rewritten.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_model::{ConnectionPointId, Document};
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo, built in a folder of its own and opened.
fn demo(tag: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-same-build-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

/// A connection point by what it is: its device's tag and its own label (`-F11:2`).
fn point(d: &Document, t: ConnectionPointId) -> String {
    let Some(x) = d.connection_points().get(&t) else { return "?".into() };
    let tag = x.device().and_then(|c| ecad_electrical::devices::tags::tag_of(d, c)).unwrap_or("-");
    format!("{tag}:{}", x.label.as_ref().map_or("", |l| l.as_str()))
}

/// Every wire, end A to end B, with its place in its net's order.
fn wires(d: &Document) -> Vec<String> {
    let mut out: Vec<String> = d.wires().values().map(|w| format!("{} -> {} #{}", point(d, w.ends[0]), point(d, w.ends[1]), w.net_order)).collect();
    out.sort();
    out
}

/// Each cable's tag with its From and To ends as the cable list prints them.
fn cable_ends(h: &mut H) -> Vec<String> {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let mut out: Vec<String> = p
        .configure(&mut t.cad.session, |p| {
            p.reports()
                .cables()
                .iter()
                .map(|r| format!("{:?}: {:?} {:?} -> {:?} {:?}", r.tag, r.from_location, r.from_devices, r.to_location, r.to_devices))
                .collect()
        })
        .unwrap();
    out.sort();
    out
}

/// A JSON reply with its ids left out (32 hex digits, new each build).
fn without_ids(v: Value) -> Value {
    match v {
        Value::String(s) if s.len() == 32 && s.chars().all(|c| c.is_ascii_hexdigit()) => Value::Null,
        Value::Array(a) => Value::Array(a.into_iter().map(without_ids).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, x)| (k, without_ids(x))).collect()),
        other => other,
    }
}

#[test]
fn the_demo_built_twice_is_the_same_project() {
    let mut seen: Vec<(Vec<String>, Vec<String>, Value)> = Vec::new();
    for n in 0..3 {
        let (_tmp, mut h) = demo(&n.to_string());
        let d = doc(&mut h);
        let plan = without_ids(h.state_mut().cad.run("stripplan", json!({"limit": 200})).unwrap());
        seen.push((wires(&d), cable_ends(&mut h), plan));
    }
    let (wires0, cables0, plan0) = &seen[0];
    assert!(cables0.iter().any(|c| c.contains("-W01")), "{cables0:?}");
    for (i, (w, c, p)) in seen.iter().enumerate().skip(1) {
        assert_eq!(w, wires0, "build {i}: every wire the same way round");
        assert_eq!(c, cables0, "build {i}: the same cable ends");
        assert_eq!(p, plan0, "build {i}: the same terminal plan");
    }
}

/// -W01 runs from the motor starter in +CP1 (-F11) to the field (-X02, +JB1). A terminal strip placed across its
/// cores in the field splits each core's wire in two, and the cable now ends at that strip: its From end stays -F11's,
/// and the undo gives the cable back as it was.
#[test]
fn a_cables_from_end_stays_when_its_cores_wires_are_rewritten() {
    let (_tmp, mut h) = demo("rewrite");
    let ends = |h: &mut H| -> String { cable_ends(h).into_iter().find(|c| c.contains("-W01")).unwrap() };
    let from = |e: &str| e.split(" -> ").next().unwrap_or_default().to_string();
    let before = ends(&mut h);
    assert!(from(&before).ends_with("[\"-F11\", \"-X01\"]"), "-W01 runs from -F11, its earth from -X01: {before}");
    let field = doc(&mut h).page_order()[3];
    let x = crate::shell::on_the_demo::symbol_at(&doc(&mut h), "Field", "-M01").x;
    h.state_mut().show_page(field).unwrap();
    h.run_steps(2);
    h.state_mut().cad.run("terminalblocks", json!({"from": [x - 15.0, 235], "to": [x + 15.0, 235]})).unwrap();
    h.run_steps(2);
    let split = ends(&mut h);
    assert!(!split.contains("-X02"), "the cable ends at the new strip: {split}");
    assert_eq!(from(&split), from(&before), "-W01's From end after its cores' wires are split");
    h.state_mut().cad.run("u", json!({})).unwrap();
    h.run_steps(2);
    assert_eq!(ends(&mut h), before, "the undo gives -W01 back");
}
