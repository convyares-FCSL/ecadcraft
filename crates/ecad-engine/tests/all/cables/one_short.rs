//! Each core that runs along a line has a line of its own in the wire list, also where cables run side by side or in a ring
//! (docs/user/cables.md, "Cables side by side"); Checks names what has none (docs/user/checks/cables.md, "Line missing from the wire
//! list").

use ecad_model::{CableId, ConnectionPointId, RouteId};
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

/// The wires, one line each: `-X01:1 -X02:1 -W01 1`, sorted; a wire that is no core has its ends only.
fn list(h: &mut H) -> Vec<String> {
    let doc = h.doc();
    let mut out: Vec<String> = Vec::new();
    for (id, w) in doc.wires() {
        let mut ends = w.ends.map(|t| {
            let p = &doc.connection_points()[&t];
            format!("{}:{}", doc.devices()[&p.device().unwrap()].tag_shown().unwrap(), p.label.as_ref().unwrap().as_str())
        });
        ends.sort();
        let mut line = ends.join(" ");
        for k in doc.cables_of(*id) {
            for m in doc.cables()[&k].cores.iter().filter(|m| m.wire() == Some(*id)) {
                line += &format!(" {} {}", ecad_electrical::cables::cable_title(&doc, k), m.label_str().unwrap_or("?"));
            }
        }
        out.push(line);
    }
    out.sort();
    out
}

fn erase(h: &mut H, line: RouteId) {
    let doc = h.doc();
    let (page, item) = (doc.routes()[&line].page, ecad_electrical::wires::routes::route_item(&doc, line).unwrap().1);
    let handle = h.handle_of(page, item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
}

/// The line drawn through `(x, y)`.
fn line_at(h: &mut H, x: f64, y: f64) -> RouteId {
    let doc = h.doc();
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    let on = |r: &ecad_model::Route| r.points.windows(2).any(|s| near(s[0].x, x) && near(s[1].x, x) && (s[0].y - y) * (s[1].y - y) < 0.0);
    let hit = |(_, r): &(&RouteId, &ecad_model::Route)| on(r);
    *doc.routes().iter().find(hit).unwrap().0
}

/// Two shells with a line for each of two cables' screens; -W1 is on the straight one.
fn side_by_side(seed: u64) -> (H, [CableId; 2]) {
    let mut h = two_shells(seed);
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    let cables = ["-W1", "-W2"].map(|t| screened(&mut h, t));
    slash(&mut h, cables[0], [-2, 50], [7, 50]).unwrap();
    slash(&mut h, cables[1], [13, 50], [22, 50]).unwrap();
    (h, cables)
}

const BOTH: [&str; 4] = ["-X01:1 -X02:1 -W01 1", "-X01:2 -X02:2 -W01 SLD", "-X01:2 -X02:2 -W02 1", "-X01:3 -X02:3 -W02 SLD"];

#[test]
fn two_cables_side_by_side_have_a_line_each() {
    let (mut h, cables) = side_by_side(0x0112_0001);
    assert_eq!(list(&mut h), BOTH);
    assert_eq!(rows(&mut h, "side by side"), [""; 0]);
    let doc = h.doc();
    let wires = doc.wires().values().filter(|w| doc.ends_at(w.ends[0]).len() == 2).collect::<Vec<_>>();
    assert_eq!((wires.len(), wires[0].net, wires[0].number.clone()), (2, wires[1].net, wires[1].number.clone()));
    assert_ne!(wires[0].conductor, wires[1].conductor);
    // Moved, both keep their wires; undone and redone too.
    let before = h.doc().wires().clone();
    h.cmdline("u");
    assert_eq!(list(&mut h).len(), 3);
    h.cmdline("redo");
    assert_eq!(h.doc().wires(), &before);
    // The second cable deleted: its extra wire goes, the first cable's core stays.
    h.run("ecaddelete", json!({"cable": cables[1].hex()})).unwrap();
    assert_eq!(list(&mut h), ["-X01:1 -X02:1 -W01 1", "-X01:2 -X02:2 -W01 SLD", "-X01:3 -X02:3"]);
}

#[test]
fn a_line_erased_takes_its_own_core_off() {
    for (x, y, gone, stays) in [(5.0, 50.0, 0, 1), (15.0, 50.0, 1, 0)] {
        let (mut h, cables) = side_by_side(0x0112_0005);
        let line = line_at(&mut h, x, y);
        erase(&mut h, line);
        let tag = |i: usize| format!("-W0{}", i + 1);
        assert_eq!(list(&mut h).iter().filter(|l| l.contains(&tag(gone))).count(), 1, "{x}: {:?}", list(&mut h));
        assert_eq!(list(&mut h).iter().filter(|l| l.contains(&tag(stays))).count(), 2, "{x}: {:?}", list(&mut h));
        let doc = h.doc();
        let cores = &doc.cables()[&cables[gone]].cores;
        assert_eq!(cores.iter().filter(|m| m.position == ecad_model::CorePosition::Unplaced).count(), 1, "stays in its cable");
        assert_eq!(rows(&mut h, "erased"), [""; 0]);
        h.cmdline("u");
        assert_eq!(list(&mut h), BOTH);
    }
}

#[test]
fn the_only_line_with_a_core_erased_takes_the_core_off_the_wire_the_other_line_draws() {
    let mut h = two_shells(0x0112_0006);
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    let k = screened(&mut h, "-W1");
    slash(&mut h, k, [-2, 50], [7, 50]).unwrap();
    let line = line_at(&mut h, 5.0, 50.0);
    erase(&mut h, line);
    assert_eq!(list(&mut h), ["-X01:1 -X02:1 -W01 1", "-X01:2 -X02:2", "-X01:3 -X02:3"]);
    h.cmdline("u");
    assert_eq!(list(&mut h), ["-X01:1 -X02:1 -W01 1", "-X01:2 -X02:2 -W01 SLD", "-X01:3 -X02:3"]);
}

#[test]
fn one_slash_across_lines_side_by_side_takes_a_core_for_each() {
    let mut h = two_shells(0x0112_0007);
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    let k: CableId = id(&h.run("cablenew", json!({"tag": "-W1", "cores": "4"})).unwrap(), "cable");
    slash(&mut h, k, [-2, 50], [22, 50]).unwrap();
    assert_eq!(list(&mut h), ["-X01:1 -X02:1 -W01 1", "-X01:2 -X02:2 -W01 2", "-X01:2 -X02:2 -W01 3", "-X01:3 -X02:3 -W01 4"]);
    assert_eq!(rows(&mut h, "one cable"), [""; 0]);
}

#[test]
fn a_second_line_with_no_cable_is_named_and_one_line_takes_one_cable() {
    let mut h = two_shells(0x0112_0008);
    let first = screened(&mut h, "-W1");
    slash(&mut h, first, [-2, 50], [7, 50]).unwrap();
    // One drawn line, two cables: refused, and it says what to do.
    let k = screened(&mut h, "-W2");
    let e = slash(&mut h, k, [2, 30], [7, 30]).unwrap_err();
    assert!(e.contains("-W01") && e.contains("draw a second line"), "{e}");
    assert_eq!(rows(&mut h, "one screen"), [""; 0]);
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    let said = "The second line from -X01:2 to -X02:2 is not in the wire list: the one listed is -W01 SLD.";
    assert_eq!(rows(&mut h, "two lines"), [said]);
    h.run("setprop", json!({"cable": first.hex(), "key": "tag", "value": "-W7"})).unwrap();
    assert_eq!(rows(&mut h, "another tag"), [said.replace("-W01", "-W07")]);
    slash(&mut h, k, [13, 50], [22, 50]).unwrap();
    assert_eq!(rows(&mut h, "both have a cable"), [""; 0]);
    for _ in 0..5 {
        h.cmdline("u");
        h.checks_as_built("undone");
    }
}

#[test]
fn a_line_that_leaves_and_joins_another_has_its_core() {
    let mut h = two_shells(0x0112_0002);
    wire(&mut h, &[(15, 90), (15, 10), (5, 10)]);
    wire(&mut h, &[(15, 90), (5, 90)]);
    assert_eq!(rows(&mut h, "lines with no cable"), [""; 0]);
    let (a, b) = (screened(&mut h, "-W1"), screened(&mut h, "-W2"));
    slash(&mut h, a, [-2, 50], [7, 50]).unwrap();
    slash(&mut h, b, [13, 50], [22, 50]).unwrap();
    assert_eq!(list(&mut h), BOTH);
    assert_eq!(rows(&mut h, "both"), [""; 0]);
    h.cmdline("u");
    assert_eq!(rows(&mut h, "undone"), [""; 0]);
}

#[test]
fn cables_in_a_ring_have_all_their_cores() {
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
    assert_eq!(rows(&mut h, "the ring"), [""; 0]);
    let screens: Vec<String> = list(&mut h).into_iter().filter(|l| l.contains("-X01:2") || l.contains("-X02:2")).collect();
    assert_eq!(screens.len(), 3, "{screens:?}");
    for (ends, tag) in [("-X01:2 -X02:2", "-W01"), ("-X02:2 -X03:2", "-W02"), ("-X01:2 -X03:2", "-W03")] {
        assert_eq!(screens.iter().filter(|l| l.starts_with(ends) && l.contains(tag)).count(), 1, "{ends} {screens:?}");
    }
    h.run("ecaddelete", json!({"cable": cables[0].hex()})).unwrap();
    assert_eq!(list(&mut h).iter().filter(|l| l.contains("-X01:2") || l.contains("-X02:2")).count(), 2, "{:?}", list(&mut h));
}

/// The shells hang from one rail that goes on to a point of its own: the second screen is slashed on the rail, and is listed to that
/// point by the lines, but runs between its cable's own two.
#[test]
fn a_core_on_a_shared_rail_runs_between_its_cable_s_own_two() {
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
    assert_eq!(rows(&mut h, "both on the rail"), [""; 0]);
    let all = list(&mut h);
    for tag in ["-W01", "-W02"] {
        assert!(all.contains(&format!("-X01:1 -X02:1 {tag} SLD")), "{all:?}");
    }
    assert_eq!(all.iter().filter(|l| l.contains("-X03:1")).count(), 1, "{all:?}");
    // Its other core's line, which it goes by, gets another line on it; that is no change to the screen.
    h.points_at(&[(50.0, 240.0)]);
    wire(&mut h, &[(50, 220), (50, 240)]);
    assert_eq!(rows(&mut h, "a line on the other core"), [""; 0]);
    for _ in 0..3 {
        h.cmdline("u");
        h.checks_as_built("undone");
    }
}

/// The items drawn by line `r`, as handles.
fn handle(h: &mut H, r: RouteId) -> Value {
    let doc = h.doc();
    let (page, item) = (doc.routes()[&r].page, ecad_electrical::wires::routes::route_item(&doc, r).unwrap().1);
    json!(h.handle_of(page, item).hex())
}

#[test]
fn a_line_moved_or_split_keeps_its_core() {
    let (mut h, _) = side_by_side(0x0112_0009);
    let before = h.doc().wires().clone();
    let line = line_at(&mut h, 15.0, 50.0);
    let picked = handle(&mut h, line);
    h.run("move", json!({"handles": [picked], "delta": [3, 0]})).unwrap();
    assert_eq!(list(&mut h).iter().filter(|l| l.contains("-W01 SLD")).count(), 1, "{:?}", list(&mut h));
    h.checks_as_built("moved");
    h.cmdline("u");
    assert_eq!(h.doc().wires(), &before);
    // A device put on the second line splits it: the core stays on a piece, the other piece is a wire of its own.
    crate::common::place(&mut h, "terminal_block", (15.0, 30.0));
    let all = list(&mut h);
    assert!(all.contains(&BOTH[1].to_string()), "the first cable's screen is untouched: {all:?}");
    assert_eq!(all.iter().filter(|l| l.contains("-W02 1")).count(), 1, "{all:?}");
    h.checks_as_built("split");
    h.cmdline("u");
    assert_eq!(list(&mut h), BOTH);
    assert_eq!(h.doc().wires(), &before);
}

#[test]
fn every_list_has_both_cables_line_by_line() {
    let (mut h, cables) = side_by_side(0x0112_0010);
    let doc = h.doc();
    let (kept, built) = h.cfg(|p| {
        let built = ecad_electrical::reports::kept::ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK);
        (p.reports().clone(), built)
    });
    let wires = |m: &ecad_electrical::reports::kept::ReportModels| {
        let mut v: Vec<String> = m
            .wires()
            .into_iter()
            .map(|w| {
                let mut ends = [w.from.name.clone().unwrap_or_default(), w.to.name.clone().unwrap_or_default()];
                ends.sort();
                format!("{} {} {}", ends.join(" "), w.cable, w.as_core.core)
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(wires(&kept), BOTH);
    assert_eq!(wires(&kept), wires(&built));
    assert_eq!(format!("{:?}", kept.cable_schedule_csv()), format!("{:?}", built.cable_schedule_csv()));
    for k in cables {
        let (table, _) = kept.core_rows(k);
        let text = format!("{table:?}");
        for shell in ["-X01:2", "-X02:2"] {
            assert!(text.contains(shell), "{shell} in {text}");
        }
    }
    // Two wires on each shell, one for each cable.
    let shell = doc.wires().values().find(|w| doc.ends_at(w.ends[0]).len() == 2).unwrap();
    assert!(shell.ends.iter().all(|t| doc.ends_at(*t).len() == 2));
}

/// Each branch slashes its own line between the same two shells: merged, both screens are there, each with its own wire.
#[test]
fn two_branches_that_each_slash_a_line_give_both_their_wire() {
    use crate::history::branches_and_versions::{TempDir, raw, saved};
    let d = TempDir::new("side-by-side");
    let (mut h, _path) = saved(&d, 0x0112_0011);
    let run = |h: &mut H, cmd: &str, v: Value| raw(h, cmd, v).unwrap();
    let mut tags = Vec::new();
    for (n, y) in [(1, 900.0), (2, 800.0)] {
        let t = h.points_at(&[(1000.0, y), (1005.0, y), (1020.0, y)])[0];
        let dev = h.doc().connection_points()[&t].device().unwrap();
        run(&mut h, "setprop", json!({"device": dev.hex(), "key": "tag", "value": format!("-X7{n}")}));
        tags.push(dev);
    }
    run(&mut h, "wire", json!({"points": [[1005, 900], [1005, 800]]}));
    run(&mut h, "wire", json!({"points": [[1005, 900], [1005, 890], [1015, 890], [1015, 810], [1005, 810], [1005, 800]]}));
    let pair = |h: &mut H| {
        let doc = h.doc();
        let near = |t: ConnectionPointId| doc.connection_points()[&t].device().is_some_and(|x| tags.contains(&x));
        doc.wires().iter().filter(|(_, w)| w.ends.iter().all(|t| near(*t))).map(|(w, _)| doc.cables_of(*w).len()).collect::<Vec<_>>()
    };
    assert_eq!(pair(&mut h), [0]);
    run(&mut h, "branch", json!({"name": "S"}));
    run(&mut h, "cableslash", json!({"from": [1013, 850], "to": [1017, 850], "tag": "-W91"}));
    run(&mut h, "switchbranch", json!({"branch": "main"}));
    run(&mut h, "cableslash", json!({"from": [1003, 850], "to": [1007, 850], "tag": "-W92"}));
    let r = run(&mut h, "merge", json!({"from": "S"}));
    assert_eq!(r["merged"], json!(true), "{r}");
    assert_eq!(pair(&mut h), [1, 1], "a wire for each cable");
    h.check();
    h.checks_as_built("merged");
}

/// With a number for each wire, the extra wire has a number of its own.
#[test]
fn numbered_by_wire_each_core_has_its_number() {
    let mut h = two_shells(0x0112_0012);
    for key in ["wiring.number_auto", "wiring.number_cores"] {
        h.run("setdefault", json!({"key": key, "value": "yes"})).unwrap();
    }
    h.run("wiresettings", json!({"number_by": "conductor"})).unwrap();
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10), (5, 10), (5, 0)]);
    for (tag, from, to) in [("-W1", [-2, 50], [7, 50]), ("-W2", [13, 50], [22, 50])] {
        let k = screened(&mut h, tag);
        slash(&mut h, k, from, to).unwrap();
    }
    assert_eq!(list(&mut h), BOTH);
    let numbers: std::collections::BTreeSet<String> = h.doc().wires().values().map(|w| w.number.as_ref().unwrap().text.to_string()).collect();
    assert_eq!(numbers.len(), 4, "{numbers:?}");
}

/// One of two lines side by side has a core whose far end is not connected: it waits, and joins once its end lands.
#[test]
fn a_core_whose_line_ends_nowhere_has_no_wire_until_it_lands() {
    let mut h = two_shells(0x0112_0013);
    wire(&mut h, &[(5, 100), (5, 90), (15, 90), (15, 10)]);
    let (a, b) = (screened(&mut h, "-W1"), screened(&mut h, "-W2"));
    slash(&mut h, a, [-2, 50], [7, 50]).unwrap();
    slash(&mut h, b, [13, 50], [22, 50]).unwrap();
    assert_eq!(list(&mut h).iter().filter(|l| l.contains("-W02")).count(), 1, "{:?}", list(&mut h));
    assert_eq!(rows(&mut h, "open end"), [""; 0]);
    wire(&mut h, &[(15, 10), (5, 10), (5, 0)]);
    assert_eq!(list(&mut h), BOTH);
    assert_eq!(rows(&mut h, "landed"), [""; 0]);
}
