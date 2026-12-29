//! Several cables' screens, or cores, that join at one shell or pin (docs/user/cables.md, "Drain core"): each runs between
//! its own cable's two ends, whichever is drawn or slashed first.

use ecad_model::{CableId, ConnectionPointId, DeviceId};
use serde_json::json;

use crate::common::{H, id};

/// Connectors in a row, a shell or shared pin on each, joined by one rail; `cables` as the pairs of connectors they run between. A
/// cable has two cores of its own, and its shared core on the drop of one of its connectors.
struct Row {
    h: H,
    /// Each connector's device and its shared point.
    ends: Vec<(DeviceId, ConnectionPointId)>,
    cables: Vec<((usize, usize), CableId)>,
}

const APART: f64 = 100.0;

fn row(seed: u64, n: usize, cables: &[(usize, usize)], order: &[usize], drain: bool) -> Row {
    let mut h = H::new(seed);
    h.run("setdefault", json!({"key": "wiring.number_auto", "value": "yes"})).unwrap();
    let x = |i: usize| APART * i as f64;
    let y = |k: usize, core: usize| 200.0 + 20.0 * k as f64 + 5.0 * core as f64;
    let ends: Vec<(DeviceId, ConnectionPointId)> = (0..n)
        .map(|i| {
            let mut at = vec![(x(i), 0.0)];
            for (k, (a, b)) in cables.iter().enumerate() {
                if [*a, *b].contains(&i) {
                    at.extend([(x(i), y(k, 0)), (x(i), y(k, 1))]);
                }
            }
            let t = h.points_at(&at)[0];
            (h.doc().connection_points()[&t].device().unwrap(), t)
        })
        .collect();
    for (k, (a, b)) in cables.iter().enumerate() {
        for core in 0..2 {
            h.run("wire", json!({"points": [[x(*a), y(k, core)], [x(*b), y(k, core)]]})).unwrap();
        }
    }
    // The rail goes on to a place of its own each way, on no cable.
    h.wire_pp(&[(-50.0, 50.0), (x(n - 1) + 50.0, 50.0)]).unwrap();
    for i in 0..n {
        h.run("wire", json!({"points": [[x(i), 0], [x(i), 50]]})).unwrap();
    }
    let mut made = Vec::new();
    for k in order {
        let (a, b) = cables[*k];
        let cable: CableId = id(&h.run("cablenew", json!({"cores": if drain { "2" } else { "3" }})).unwrap(), "cable");
        if drain {
            h.run("cableedit", json!({"cable": cable.hex(), "set": {"shield": "overall"}})).unwrap();
            h.run("setprop", json!({"cable": cable.hex(), "key": "drain.SLD", "value": "yes"})).unwrap();
        }
        let mid = x(a.min(b)) + 30.0;
        h.run("cableslash", json!({"from": [mid, y(*k, 0) - 2.0], "to": [mid, y(*k, 1) + 2.0], "cable": cable.hex()})).unwrap();
        // On the drop at the end fewer cables share.
        let shared = |i: usize| cables.iter().filter(|(a, b)| [*a, *b].contains(&i)).count();
        let drop = x(if shared(a) < shared(b) { a } else { b });
        h.run("cableslash", json!({"from": [drop - 3.0, 20], "to": [drop + 3.0, 20], "cable": cable.hex()}))
            .unwrap_or_else(|e| panic!("{cables:?} slashed {order:?}: {a} to {b}: {e}"));
        made.push(((a, b), cable));
    }
    Row { h, ends, cables: made }
}

impl Row {
    /// The cables whose shared core runs between other connectors than the cable's own, in words.
    fn wrong(&mut self) -> Vec<String> {
        let doc = self.h.doc();
        let connector = |t: &ConnectionPointId| self.ends.iter().position(|(_, x)| x == t);
        let mut out = Vec::new();
        for ((a, b), cable) in &self.cables {
            let of = |m: &ecad_model::Core| Some(doc.wires()[&m.wire()?].ends.each_ref().map(connector));
            let mut runs: Vec<_> = doc.cables()[cable].cores.iter().filter_map(of).filter(|e| e.iter().any(Option::is_some)).collect();
            runs.iter_mut().for_each(|e| e.sort());
            if runs != [[Some(*a.min(b)), Some(*a.max(b))]] {
                out.push(format!("{a} to {b}: {runs:?}"));
            }
        }
        out
    }
}

/// Cables in a row, and three that share one connector, slashed in different orders.
fn in_any_order(seed: u64, drain: bool) {
    let cases: [(&[(usize, usize)], &[usize]); 3] =
        [(&[(0, 1), (1, 2)], &[0, 1]), (&[(0, 1), (1, 2)], &[1, 0]), (&[(0, 2), (2, 1), (2, 3)], &[2, 0, 1])];
    let mut wrong = Vec::new();
    for (i, (cables, order)) in (0_u64..).zip(cases) {
        let mut r = row(seed + i, cables.len() + 1, cables, order, drain);
        wrong.extend(r.wrong().into_iter().map(|w| format!("{cables:?} slashed {order:?}: {w}")));
        // Another line on the net leaves them as they are.
        r.h.wire_pp(&[(40.0, 90.0), (40.0, 50.0)]).unwrap();
        wrong.extend(r.wrong().into_iter().map(|w| format!("{cables:?} slashed {order:?}, a line more: {w}")));
        // Every core has its line, so Checks has nothing to say of the wire list.
        let short = r.h.run("checks", json!({"kinds": ["wire-list-short"]})).unwrap();
        assert_eq!(short["checks"], json!([]), "{cables:?} slashed {order:?}");
        r.h.check();
    }
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn each_screen_at_a_shared_shell_runs_between_its_own_cables_ends() {
    in_any_order(0x72_5000, true);
}

#[test]
fn each_core_at_a_shared_pin_runs_between_its_own_cables_ends() {
    in_any_order(0x72_6000, false);
}

/// Two cores of a cable that go to two places, each on a line that leaves a choice between the two, stay as their nets
/// are wired: neither goes by the other.
#[test]
fn two_cores_that_could_each_go_either_way_stay_where_they_are() {
    let mut h = H::new(0x72_7000);
    for at in [[(0.0, 0.0), (0.0, 100.0)], [(50.0, 30.0), (50.0, 160.0)], [(50.0, -60.0), (50.0, 70.0)]] {
        h.points_at(&at);
    }
    for (top, bottom, y) in [(30, -60, 0), (160, 70, 100)] {
        h.run("wire", json!({"points": [[50, top], [50, bottom]]})).unwrap();
        h.run("wire", json!({"points": [[0, y], [50, y]]})).unwrap();
    }
    let ends = |h: &mut H| h.doc().wires().values().map(|w| w.ends).collect::<std::collections::BTreeSet<_>>();
    let before = ends(&mut h);
    let cable: CableId = id(&h.run("cableslash", json!({"from": [20, -5], "to": [20, 105]})).unwrap(), "cable");
    let doc = h.doc();
    let devices = |t: ConnectionPointId| doc.connection_points()[&t].device();
    let ways: std::collections::BTreeSet<_> =
        doc.cables()[&cable].cores.iter().filter_map(|m| m.wire()).map(|w| doc.wires()[&w].ends.map(devices)).collect();
    assert_eq!(ways.len(), 2, "one core to each place");
    assert_eq!(ends(&mut h), before);
    h.check();
}
