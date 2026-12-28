//! The order a net is wired in, chosen by a person: `wireorder` puts a device after another or turns a T, the choice
//! stays through edits, a save and a merge until Automatic, and Wire order numbers the devices on the page.

use ecad_canvas::doc::EntityKind;
use ecad_engine::project::Mapped;
use ecad_model::{ConnectionPointId, RouteId};
use serde_json::{Value, json};

use crate::common::{H, close_all, id, pts, reopen, tmp_dir};
use crate::history::branches_and_versions::raw;

/// Four points on one line, 50 mm apart: the line runs from the first to the last above them, the two between drop on
/// to it. Their names here are 0 to 3; the two T lines come with them.
fn four(seed: u64) -> (H, Vec<ConnectionPointId>, [RouteId; 2]) {
    let mut h = H::new(seed);
    let p = h.points_at(&[(0.0, 0.0), (50.0, 0.0), (100.0, 0.0), (150.0, 0.0)]);
    line(&mut h, &[(0.0, 0.0), (0.0, 50.0), (150.0, 50.0), (150.0, 0.0)]);
    let tees = [50.0, 100.0].map(|x| line(&mut h, &[(x, 0.0), (x, 50.0)]));
    (h, p, tees)
}

fn line(h: &mut H, points: &[(f64, f64)]) -> RouteId {
    id(&h.run("wire", json!({"points": pts(points)})).unwrap(), "route")
}

/// The net's run as `0 1 2 3`, a branch as `1>3`; and whether it was chosen.
fn run(h: &mut H, p: &[ConnectionPointId]) -> (String, bool) {
    let net = h.run("net", json!({"connection_point": p[1].hex()})).unwrap();
    let runs = net["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1, "{net}");
    let name = |v: &Value| p.iter().position(|t| v.as_str() == Some(&t.hex())).unwrap();
    let mut last = None;
    let mut out = Vec::new();
    for x in runs[0]["points"].as_array().unwrap() {
        let at = name(&x["connection_point"]);
        let from = (!x["from"].is_null()).then(|| name(&x["from"]));
        out.push(if from == last { at.to_string() } else { format!("{}>{at}", from.unwrap()) });
        last = Some(at);
    }
    (out.join(" "), runs[0]["chosen"] == json!(true))
}

fn put(h: &mut H, p: &[ConnectionPointId], point: usize, after: Option<usize>) {
    let r = h.run("wireorder", json!({"connection_point": p[point].hex(), "after": after.map(|a| p[a].hex())})).unwrap();
    assert_eq!(r["changed"], json!(true), "{r}");
}

/// A device put after another is wired from it in one step that one undo takes back; the wires that stay keep what is
/// typed on them; Automatic puts the lines' own order back.
#[test]
fn a_device_is_put_after_another_and_automatic_puts_the_order_back() {
    let (mut h, p, _) = four(0x75_01);
    assert_eq!(run(&mut h, &p), ("1 0 3 2".into(), false));
    let kept = h.doc().wires().iter().find(|(_, w)| w.ends.contains(&p[0]) && w.ends.contains(&p[3])).map(|(w, _)| *w).unwrap();
    let head = h.p(|x| x.ledger.head());
    put(&mut h, &p, 3, Some(1));
    assert_eq!(run(&mut h, &p), ("1 3 0 2".into(), true));
    assert_eq!(h.p(|x| x.ledger.head()), head + 1, "one step");
    assert!(h.doc().wires().contains_key(&kept), "the wire that stays is the same wire");
    h.check();
    // Where it already is: nothing is recorded.
    let r = h.run("wireorder", json!({"connection_point": p[3].hex(), "after": p[1].hex()})).unwrap();
    assert_eq!((&r["changed"], h.p(|x| x.ledger.head())), (&json!(false), head + 1));
    h.cmdline("u");
    assert_eq!(run(&mut h, &p), ("1 0 3 2".into(), false));
    put(&mut h, &p, 2, None);
    assert_eq!(run(&mut h, &p), ("2 1 0 3".into(), true));
    h.run("wireorder", json!({"connection_point": p[0].hex(), "automatic": true})).unwrap();
    assert_eq!(run(&mut h, &p), ("1 0 3 2".into(), false));
    h.check();
}

/// A chosen order stays when a line moves; a device that leaves is cut out and its neighbours joined; one that comes is
/// wired as the lines have it. It is there after the file is opened again.
#[test]
fn a_chosen_order_stays_when_things_move_come_and_go_and_when_saved() {
    let d = tmp_dir("wire-order");
    let (mut h, p, tees) = four(0x75_02);
    put(&mut h, &p, 3, Some(1));
    let page = h.first_page();
    let short = h.line_handle(page, tees[1]);
    h.run("erase", json!({"handles": [short.hex()]})).unwrap();
    assert_eq!(run(&mut h, &p), ("1 3 0".into(), true));
    line(&mut h, &[(100.0, 0.0), (100.0, 50.0)]);
    let (now, chosen) = run(&mut h, &p);
    assert!(chosen && now.starts_with("1 3 0") && now.contains('2'), "{now}");
    h.check();
    h.cmdline("u");
    h.cmdline("u");
    assert_eq!(run(&mut h, &p), ("1 3 0 2".into(), true));
    let path = d.join("order.ecadproj").to_str().unwrap().to_string();
    h.cfg(|p| p.storage.persistence = ecad_engine::project::Persistence::File);
    raw(&mut h, "saveas", json!({"path": path})).unwrap();
    close_all(&mut h.s);
    drop(h);
    let mut h = reopen(&path, 0x75_03);
    assert_eq!(run(&mut h, &p), ("1 3 0 2".into(), true));
    h.check();
}

/// An order chosen on a branch is there after the merge, beside what main changed meanwhile.
#[test]
fn a_chosen_order_merges() {
    let d = tmp_dir("wire-order-merge");
    let (mut h, p, _) = four(0x75_04);
    h.cfg(|p| p.storage.persistence = ecad_engine::project::Persistence::File);
    raw(&mut h, "saveas", json!({"path": d.join("m.ecadproj").to_str().unwrap()})).unwrap();
    raw(&mut h, "branch", json!({"name": "S"})).unwrap();
    put(&mut h, &p, 3, Some(1));
    raw(&mut h, "switchbranch", json!({"branch": "main"})).unwrap();
    assert_eq!(run(&mut h, &p), ("1 0 3 2".into(), false));
    crate::common::place(&mut h, "coil", (300.0, 0.0));
    let r = raw(&mut h, "merge", json!({"from": "S", "choices": {}})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    assert_eq!(run(&mut h, &p), ("1 3 0 2".into(), true));
    h.check();
}

/// Turn takes a T round its three ways and back; the rest of the net stays as it is. A T with nothing on its line has no
/// other way and says so.
#[test]
fn turning_a_tee_goes_round_its_three_ways() {
    let (mut h, p, [tee, _]) = four(0x75_05);
    let turn = |h: &mut H| {
        h.run("wireorder", json!({"line": tee.hex(), "end": "B"})).unwrap();
        h.check();
        run(h, &p).0
    };
    let seen: Vec<String> = (0..4).map(|_| turn(&mut h)).collect();
    assert_eq!(seen[3], seen[0], "{seen:?}");
    let ways: std::collections::BTreeSet<&String> = seen.iter().collect();
    assert_eq!(ways.len(), 3, "{seen:?}");
    assert!(ways.contains(&"1 0 3 2".to_string()), "{seen:?}");
    let free = line(&mut h, &[(75.0, 90.0), (75.0, 50.0)]);
    let e = h.run("wireorder", json!({"line": free.hex(), "end": "B"})).unwrap_err();
    assert_eq!(e, ecad_electrical::wires::tee_marks::NO_OTHER_WAY);
}

/// A terminal that then has too many wires is a row in Checks, never a refusal.
#[test]
fn too_many_wires_on_a_point_is_a_check_not_a_refusal() {
    let (mut h, p, [tee, _]) = four(0x75_06);
    let over = |h: &mut H| h.run("checks", json!({})).unwrap()["checks"].to_string().contains("takes 2 conductors; 3 are connected");
    assert!(!over(&mut h));
    h.run("wireorder", json!({"line": tee.hex(), "end": "B"})).unwrap();
    assert_eq!(run(&mut h, &p), ("1 3 2 3>0".into(), true));
    assert!(over(&mut h), "the last point has three wires");
}

/// Wire order numbers each device of a net of three or more on the page, records nothing, and prints only while it is on.
#[test]
fn wire_order_numbers_the_devices_and_prints_only_while_it_is_on() {
    let (mut h, p, _) = four(0x75_07);
    put(&mut h, &p, 3, Some(1));
    let page = h.first_page();
    let shown = |h: &mut H| {
        let ents = h.pv(|x, pg| pg.entities_of(x, page));
        let map = h.p(|x| x.pages[&page].map.clone());
        let numbers = ents.iter().filter(|e| matches!(map.get(e.handle), Some(Mapped::WireOrder(_))));
        let mut at: Vec<(i64, String, String)> = numbers
            .filter_map(|e| match &e.kind {
                EntityKind::Text(t) => Some((((t.insert.x + 25.0) / 50.0) as i64, t.value.clone(), e.handle.hex())),
                _ => None,
            })
            .collect();
        at.sort();
        at
    };
    let printed = |h: &mut H| h.run("printbook", json!({"scope": "all"})).unwrap()["files"][0]["bytes"].clone();
    assert!(shown(&mut h).is_empty());
    let (head, off) = (h.p(|x| x.ledger.head()), printed(&mut h));
    assert_eq!(h.run("showwireorder", json!({})).unwrap(), json!({"on": true, "changed": true}));
    let now = shown(&mut h);
    assert_eq!(now.iter().map(|(x, t, _)| (*x, t.as_str())).collect::<Vec<_>>(), [(0, "3"), (1, "1"), (2, "4"), (3, "2")]);
    assert_eq!(h.p(|x| x.ledger.head()), head, "a view, not an edit");
    h.check();
    assert_ne!(printed(&mut h), off, "it prints while it is on");
    let e = h.run("erase", json!({"handles": [now[0].2]})).unwrap_err();
    assert_eq!(e, ecad_electrical::wires::ORDER_DERIVED);
    h.run("showwireorder", json!({"on": false})).unwrap();
    assert!(shown(&mut h).is_empty());
    assert_eq!(printed(&mut h), off);
}
