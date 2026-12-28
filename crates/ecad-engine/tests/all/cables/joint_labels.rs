//! The labels of cables whose screens join at each device's shell pin (docs/user/cables.md, "Drain core"): on each side of
//! a joint, and beyond an arrow, a line is named after the cable whose core runs there.

use ecad_electrical::wires::labels::WireLabel;
use ecad_model::{CableId, PageId, Pt};
use serde_json::json;

use crate::common::{H, id};

const X: [f64; 4] = [60.0, 160.0, 260.0, 360.0];
const PIN: f64 = 60.0;
const JOINT: f64 = 90.0;

/// How the screens are drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drawn {
    /// Each line goes down to its pin, the next lands on it at the corner above; the last goes through a pair of arrows.
    ToTheNext,
    /// The same from the other end.
    FromTheLast,
    /// One line from the first device to the last, a short one down to each pin between.
    Through,
}

/// Four devices, three cables from each to the next, each with two cores and a screen.
fn chain(seed: u64, drawn: Drawn, form: &str, order: [usize; 3]) -> (H, PageId, Vec<CableId>) {
    let mut h = H::new(seed);
    let page = h.first_page();
    h.activate(page);
    for (key, value) in [("wiring.number_auto", "yes"), ("wiring.number_cores", "yes"), ("wiring.label_rule", "each"), ("wiring.cable_form", form)] {
        h.run("setdefault", json!({"key": key, "value": value})).unwrap();
    }
    h.run("wiresettings", json!({"number_by": "conductor"})).unwrap();
    let y = |k: usize, core: usize| 150.0 + 30.0 * k as f64 + 10.0 * core as f64;
    for (i, x) in X.iter().enumerate() {
        let mut at = vec![(*x, PIN)];
        for k in (0..3).filter(|k| *k == i || k + 1 == i) {
            at.extend([(*x, y(k, 0)), (*x, y(k, 1))]);
        }
        h.points_at(&at);
    }
    for k in 0..3 {
        for core in 0..2 {
            h.run("wire", json!({"points": [[X[k], y(k, core)], [X[k + 1], y(k, core)]]})).unwrap();
        }
    }
    let lines: Vec<Vec<(f64, f64)>> = match drawn {
        Drawn::ToTheNext => vec![
            vec![(X[0], PIN), (X[0], JOINT), (X[1], JOINT), (X[1], PIN)],
            vec![(X[1], JOINT), (X[2], JOINT), (X[2], PIN)],
            vec![(X[2], JOINT), (X[2] + 40.0, JOINT)],
            vec![(X[3] - 40.0, JOINT), (X[3], JOINT), (X[3], PIN)],
        ],
        Drawn::FromTheLast => vec![
            vec![(X[3], PIN), (X[3], JOINT), (X[2], JOINT), (X[2], PIN)],
            vec![(X[2], JOINT), (X[1], JOINT), (X[1], PIN)],
            vec![(X[1], JOINT), (X[1] - 40.0, JOINT)],
            vec![(X[0] + 40.0, JOINT), (X[0], JOINT), (X[0], PIN)],
        ],
        Drawn::Through => {
            vec![vec![(X[0], PIN), (X[0], JOINT), (X[3], JOINT), (X[3], PIN)], vec![(X[1], PIN), (X[1], JOINT)], vec![(X[2], PIN), (X[2], JOINT)]]
        }
    };
    for l in &lines {
        let points: Vec<[f64; 2]> = l.iter().map(|(x, y)| [*x, *y]).collect();
        h.run("wire", json!({ "points": points })).unwrap();
    }
    let arrows = match drawn {
        Drawn::ToTheNext => vec![X[2] + 40.0, X[3] - 40.0],
        Drawn::FromTheLast => vec![X[1] - 40.0, X[0] + 40.0],
        Drawn::Through => Vec::new(),
    };
    for x in arrows {
        h.run("place", json!({"symbol": "continuation", "at": [x, JOINT], "name": "SCR"})).unwrap();
    }
    let mut cables = vec![None; 3];
    for k in order {
        let cable: CableId = id(&h.run("cablenew", json!({"cores": "2"})).unwrap(), "cable");
        h.run("cableedit", json!({"cable": cable.hex(), "set": {"shield": "overall"}})).unwrap();
        h.run("setprop", json!({"cable": cable.hex(), "key": "drain.SLD", "value": "yes"})).unwrap();
        for (x, low, high) in [(X[k] + 50.0, y(k, 0) - 3.0, y(k, 1) + 3.0), (X[k] + 30.0, JOINT - 4.0, JOINT + 4.0)] {
            h.run("cableslash", json!({"from": [x, low], "to": [x, high], "cable": cable.hex()}))
                .unwrap_or_else(|e| panic!("{drawn:?} {order:?}, cable {k} at {x}: {e}"));
        }
        cables[k] = Some(cable);
    }
    (h, page, cables.into_iter().flatten().collect())
}

/// The labels on the screens' lines, each with the cables it may name: two on the piece from a joint down to its pin.
fn on_screens(h: &mut H, page: PageId) -> Vec<(WireLabel, Vec<usize>)> {
    let at = |p: Pt| {
        let pin = X.iter().position(|x| (p.x - x).abs() < 8.0 && p.y < JOINT - 1.0);
        match pin {
            Some(i) => (0..3).filter(|k| *k == i || k + 1 == i).collect(),
            None => vec![(((p.x - X[0]) / 100.0).floor() as usize).min(2)],
        }
    };
    let doc = h.doc();
    ecad_engine::wires::draw::labels_on_page(&doc, page).into_iter().filter(|l| l.at.y < 140.0).map(|l| (at(l.at), l)).map(|(k, l)| (l, k)).collect()
}

fn wrong(h: &mut H, page: PageId, cables: &[CableId]) -> Vec<String> {
    let doc = h.doc();
    let labels = on_screens(h, page);
    let mut out = Vec::new();
    for (l, may) in &labels {
        let names = doc.cables_of(l.conductor).into_iter().next().and_then(|c| cables.iter().position(|k| *k == c));
        if !names.is_some_and(|k| may.contains(&k)) {
            out.push(format!("{:?} at {:?} names {names:?}, not {may:?}", l.text, l.at));
        }
    }
    for k in 0..3 {
        if !labels.iter().any(|(_, may)| *may == [k]) {
            out.push(format!("no label on the line of cable {k}"));
        }
    }
    out
}

fn each_label_names_its_cable(seed: u64, drawn: Drawn, form: &str, order: [usize; 3]) {
    let (mut h, page, cables) = chain(seed, drawn, form, order);
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        let path = std::path::PathBuf::from(dir).join(format!("{drawn:?}-{form}.pdf"));
        h.run("printbook", json!({"path": path})).unwrap();
    }
    assert_eq!(wrong(&mut h, page, &cables), Vec::<String>::new());
    h.check();
}

#[test]
fn each_side_of_a_joint_names_the_cable_that_runs_there() {
    each_label_names_its_cable(0x72_8000, Drawn::ToTheNext, "text", [0, 1, 2]);
}

#[test]
fn so_it_does_with_the_lines_drawn_from_the_other_end() {
    each_label_names_its_cable(0x72_8001, Drawn::FromTheLast, "text", [1, 0, 2]);
}

/// The slash takes the wire that runs where it crosses the line, not one of a cable slashed before.
#[test]
fn a_slash_beside_a_joint_takes_the_wire_that_runs_there() {
    each_label_names_its_cable(0x72_8003, Drawn::FromTheLast, "slash", [2, 0, 1]);
}

#[test]
fn a_line_drawn_past_the_joints_has_a_label_for_each_cable() {
    each_label_names_its_cable(0x72_8002, Drawn::Through, "slash", [2, 0, 1]);
}

/// Of two cables' labels on one line, the one moved goes where it is put and the other stays; put back, it is placed by
/// the program again.
#[test]
fn a_label_on_a_line_two_cables_share_moves_along_its_own_part() {
    let (mut h, page, cables) = chain(0x72_8100, Drawn::Through, "text", [0, 1, 2]);
    let before = on_screens(&mut h, page);
    let middle = before.iter().find(|(_, may)| *may == [1]).unwrap().0.clone();
    let rep = middle.rep.hex();
    h.run("textplace", json!({"representation": rep, "kind": "wire_label", "at": [X[1] + 30.0, JOINT]})).unwrap();
    assert_eq!(wrong(&mut h, page, &cables), Vec::<String>::new());
    let now = on_screens(&mut h, page);
    let moved = now.iter().find(|(l, _)| l.conductor == middle.conductor).unwrap();
    assert!((moved.0.at.x - (X[1] + 30.0)).abs() < 1e-6 && moved.0.at.x != middle.at.x, "{:?}", moved.0.at);
    let others = |v: &[(WireLabel, Vec<usize>)]| v.iter().filter(|(l, _)| l.conductor != middle.conductor).map(|(l, _)| l.at).collect::<Vec<_>>();
    assert_eq!(others(&now), others(&before));
    let place = moved.0.which.number().unwrap();
    h.run("textplace", json!({"representation": rep, "kind": "wire_label", "place": place, "reset": true})).unwrap();
    assert_eq!(on_screens(&mut h, page), before);
}
