//! A net has one wire fewer than its points, so a core that joins two points other cables' cores join already has no line in the wire
//! list, and Checks says which (docs/user/checks/cables.md, "Line missing from the wire list").

use ecad_model::{CableId, ConnectionPointId};
use serde_json::{Value, json};

use crate::common::{H, id};

/// Connectors -X1, -X2, … with their points at `at`, the first of each numbered 1.
fn connectors(seed: u64, at: &[&[(f64, f64)]]) -> H {
    let mut h = H::new(seed);
    for (n, points) in at.iter().enumerate() {
        let t: ConnectionPointId = h.points_at(points)[0];
        let d = h.doc().connection_points()[&t].device().unwrap();
        h.run("setprop", json!({"device": d.hex(), "key": "tag", "value": format!("-X{}", n + 1)})).unwrap();
    }
    h
}

fn wire(h: &mut H, points: &[(i32, i32)]) -> Value {
    let points: Vec<[i32; 2]> = points.iter().map(|(x, y)| [*x, *y]).collect();
    h.run("wire", json!({ "points": points })).unwrap()
}

/// Cable `tag` with one core and its screen, not drawn yet.
fn screened(h: &mut H, tag: &str) -> CableId {
    let k: CableId = id(&h.run("cablenew", json!({"tag": tag, "cores": "1"})).unwrap(), "cable");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"shield": "overall"}})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "drain.SLD", "value": "yes"})).unwrap();
    k
}

fn slash(h: &mut H, k: CableId, from: [i32; 2], to: [i32; 2]) -> Result<Value, String> {
    h.run("cableslash", json!({"from": from, "to": to, "cable": k.hex()})).map_err(|e| e.to_string())
}

/// The rows' words; the kept rows are those of a list built again.
fn rows(h: &mut H, when: &str) -> Vec<String> {
    h.checks_as_built(when);
    let v = h.run("checks", json!({"kinds": ["wire-list-short"], "limit": 50})).unwrap();
    let mut out: Vec<String> = v["checks"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap_or_default().to_string()).collect();
    out.sort();
    out
}

/// -X1 and -X2 with a core for each of two cables, and the shells (point 2) joined.
fn two_shells(seed: u64) -> H {
    let mut h = connectors(seed, &[&[(0.0, 100.0), (5.0, 100.0), (20.0, 100.0)], &[(0.0, 0.0), (5.0, 0.0), (20.0, 0.0)]]);
    wire(&mut h, &[(0, 100), (0, 0)]);
    wire(&mut h, &[(20, 100), (20, 0)]);
    wire(&mut h, &[(5, 100), (5, 0)]);
    h
}

#[test]
fn a_second_line_between_two_shells_is_named_until_it_goes() {
    let mut h = two_shells(0x0112_0001);
    let first = screened(&mut h, "-W1");
    slash(&mut h, first, [-2, 50], [7, 50]).unwrap();
    assert_eq!(rows(&mut h, "one screen"), [""; 0]);
    let second = wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    let said = "The second line from -X01:2 to -X02:2 is not in the wire list: the one listed is -W01 SLD.";
    assert_eq!(rows(&mut h, "two lines"), [said]);
    // The second cable's slash is refused there.
    let k = screened(&mut h, "-W2");
    assert!(slash(&mut h, k, [13, 50], [22, 50]).unwrap_err().contains("-W01"));
    h.run("setprop", json!({"cable": first.hex(), "key": "tag", "value": "-W7"})).unwrap();
    assert_eq!(rows(&mut h, "another tag"), [said.replace("-W01", "-W07")]);
    assert!(second["wire"].is_string() || second["route"].is_string(), "{second}");
    for _ in 0..4 {
        h.cmdline("u");
        h.checks_as_built("undone");
    }
}

#[test]
fn a_core_on_a_line_that_leaves_and_joins_another_is_named() {
    let mut h = two_shells(0x0112_0002);
    wire(&mut h, &[(15, 90), (15, 10), (5, 10)]);
    wire(&mut h, &[(15, 90), (5, 90)]);
    assert_eq!(rows(&mut h, "lines with no cable"), [""; 0]);
    let (a, b) = (screened(&mut h, "-W1"), screened(&mut h, "-W2"));
    slash(&mut h, a, [-2, 50], [7, 50]).unwrap();
    slash(&mut h, b, [13, 50], [22, 50]).unwrap();
    let doc = h.doc();
    let core = doc.cables()[&b].cores.iter().find(|m| m.position.wire().is_none()).unwrap().label_str().unwrap().to_string();
    assert_eq!(
        rows(&mut h, "both"),
        [format!("-W02 core {core}, from -X01:2 to -X02:2, is not in the wire list: other wires join these two points already.")]
    );
    h.cmdline("u");
    assert_eq!(rows(&mut h, "undone"), [""; 0]);
}

#[test]
fn cables_in_a_ring_name_the_core_that_closes_it() {
    let mut h = connectors(
        0x0112_0003,
        &[&[(0.0, 200.0), (5.0, 200.0), (40.0, 200.0)], &[(0.0, 100.0), (5.0, 100.0), (20.0, 100.0)], &[(20.0, 0.0), (25.0, 0.0), (40.0, 0.0)]],
    );
    wire(&mut h, &[(0, 200), (0, 100)]);
    wire(&mut h, &[(20, 100), (20, 0)]);
    wire(&mut h, &[(40, 200), (40, 0)]);
    wire(&mut h, &[(5, 200), (5, 100)]);
    wire(&mut h, &[(5, 100), (5, 90), (25, 90), (25, 0)]);
    wire(&mut h, &[(5, 200), (5, 190), (35, 190), (35, 10), (25, 10), (25, 0)]);
    let cables = ["-W1", "-W2", "-W3"].map(|t| screened(&mut h, t));
    for (k, from, to) in [(cables[0], [-2, 150], [7, 150]), (cables[1], [18, 50], [27, 50])] {
        slash(&mut h, k, from, to).unwrap();
    }
    assert_eq!(rows(&mut h, "two of three"), [""; 0]);
    slash(&mut h, cables[2], [33, 50], [42, 50]).unwrap();
    let said = rows(&mut h, "the ring");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("-W03 core ") && said[0].contains("from -X01:2 to -X03:2, is not in the wire list"), "{said:?}");
}

/// The shells hang from one rail that goes on to a point of its own: the second screen is slashed on the rail, and is listed to that
/// point.
#[test]
fn a_core_listed_to_another_point_is_named_with_its_own_two() {
    let mut h =
        connectors(0x0112_0004, &[&[(0.0, 0.0), (0.0, 200.0), (0.0, 220.0)], &[(100.0, 0.0), (100.0, 200.0), (100.0, 220.0)], &[(200.0, 0.0)]]);
    wire(&mut h, &[(0, 200), (100, 200)]);
    wire(&mut h, &[(0, 220), (100, 220)]);
    wire(&mut h, &[(0, 0), (0, 50), (200, 50), (200, 0)]);
    wire(&mut h, &[(100, 0), (100, 50)]);
    let (a, b) = (screened(&mut h, "-W1"), screened(&mut h, "-W2"));
    slash(&mut h, a, [30, 195], [30, 205]).unwrap();
    slash(&mut h, a, [-3, 20], [3, 20]).unwrap();
    slash(&mut h, b, [30, 215], [30, 225]).unwrap();
    assert_eq!(rows(&mut h, "one screen on the rail"), [""; 0]);
    slash(&mut h, b, [197, 20], [203, 20]).unwrap();
    let said = rows(&mut h, "both on the rail");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("-W02 core SLD, from -X01:1 to -X02:1, is not in the wire list, which has it as -X"), "{said:?}");
    assert!(said[0].contains("-X03:1"), "{said:?}");
    // Its other core's line, which it goes by, gets another line on it; that is no change to the screen.
    h.points_at(&[(50.0, 240.0)]);
    wire(&mut h, &[(50, 220), (50, 240)]);
    assert_eq!(rows(&mut h, "a line on the other core"), said);
    for _ in 0..3 {
        h.cmdline("u");
        h.checks_as_built("undone");
    }
}
