//! A symbol placed or moved so that one of its connection points lies on a line's free end, on a T or on a line's corner is
//! joined there.

use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{ConnectionPointId, PageId, Pt, RouteEnd};
use serde_json::json;

use crate::common::{H, id, place};

/// Where the lines meet.
const AT: (f64, f64) = (50.0, 100.0);

/// The points of the coil placed by `v`, the topmost first.
fn points(h: &mut H, page: PageId, v: &serde_json::Value) -> Vec<(ConnectionPointId, Pt)> {
    let doc = h.doc();
    let (rep, _) = doc.representations_of(ecad_model::Subject::Device(id(v, "device"))).next().unwrap();
    let mut out: Vec<_> = connection_point_positions(&doc, page).into_iter().filter(|(_, r, _)| *r == rep).map(|(t, _, p)| (t, p)).collect();
    out.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    out
}

/// Draws `lines` from points of their own at `starts`, brings a coil's upper point to [`AT`] each way there is, and wants it
/// wired with every one of `starts`, one undo away from how it was.
fn joins(starts: &[(f64, f64)], lines: &[&[(f64, f64)]]) {
    for (seed, how) in ["place", "move", "grab", "copy"].into_iter().enumerate() {
        let mut h = H::new(0x7101 + seed as u64);
        let page = h.first_page();
        let own = h.points_at(starts);
        for line in lines {
            h.run("wire", json!({"points": crate::common::pts(line)})).unwrap();
        }
        // How far the coil's upper point is from where it is placed.
        let v = place(&mut h, "coil", (300.0, 100.0));
        let top = points(&mut h, page, &v)[0].1;
        let by = (AT.0 - top.x, AT.1 - top.y);
        let before = h.doc();
        let t = if how == "place" {
            let v = place(&mut h, "coil", (300.0 + by.0, 100.0 + by.1));
            points(&mut h, page, &v)[0].0
        } else {
            let handles = h.rep_handles(page, id(&v, "device"));
            h.run(how, json!({"handles": handles, "delta": [by.0, by.1]})).unwrap();
            let doc = h.doc();
            connection_point_positions(&doc, page).into_iter().find(|(t, _, p)| p.near(Pt::new(AT.0, AT.1), 1e-6) && !own.contains(t)).unwrap().0
        };
        let doc = h.doc();
        assert!(doc.routes().values().all(|r| !r.ends.contains(&RouteEnd::Free)), "{how}: {:?}", doc.routes());
        assert_eq!(doc.wires().len(), starts.len(), "{how}: {:?}", doc.wires());
        let nets = doc.connectivity();
        for s in &own {
            assert!(nets.net_of_connection_point(t).is_some() && nets.net_of_connection_point(t) == nets.net_of_connection_point(*s), "{how}");
        }
        h.check();
        h.cmdline("u");
        assert!(h.doc() == before, "{how}: one undo");
    }
}

#[test]
fn a_point_on_a_free_end_is_joined() {
    joins(&[(50.0, 140.0)], &[&[(50.0, 140.0), AT]]);
}

#[test]
fn a_point_on_a_t_is_joined() {
    joins(&[(0.0, 100.0), (100.0, 100.0), (50.0, 140.0)], &[&[(0.0, 100.0), (100.0, 100.0)], &[(50.0, 140.0), AT]]);
}

#[test]
fn a_point_on_a_corner_is_joined() {
    joins(&[(0.0, 100.0), (50.0, 140.0)], &[&[(0.0, 100.0), AT, (50.0, 140.0)]]);
}

/// Two free ends that meet are both joined.
#[test]
fn a_point_on_two_free_ends_joins_both() {
    joins(&[(0.0, 100.0), (50.0, 140.0)], &[&[(0.0, 100.0), AT], &[(50.0, 140.0), AT]]);
}
