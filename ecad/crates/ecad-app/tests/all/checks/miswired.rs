//! Wiring that can't work (docs/user/checks.md, "Wiring that can't work"), drawn wrong on a new page of the demo: each
//! fault has its row, says it in words a technician can act on and loses it when the wiring is put right; wiring that
//! only looks like it stays quiet. The demo as drawn has none of these rows.

use ecad_electrical::checks::{Check, Kind};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// The demo with a new page to draw on.
struct Drawn {
    _tmp: tempfile::TempDir,
    h: H,
}

impl Drawn {
    fn new(tag: &str) -> Drawn {
        let (tmp, mut h, _) = demo(tag);
        let before = doc(&mut h).page_order().to_vec();
        h.state_mut().cad.run("newpage", json!({"type": "schematic"})).unwrap();
        let page = doc(&mut h).page_order().iter().find(|p| !before.contains(p)).copied().unwrap();
        h.state_mut().show_page(page).unwrap();
        h.run_steps(2);
        Drawn { _tmp: tmp, h }
    }

    fn run(&mut self, id: &str, params: Value) -> Value {
        let r = self.h.state_mut().cad.run(id, params.clone()).unwrap_or_else(|e| panic!("{id} {params}: {e}"));
        self.h.run_steps(1);
        r
    }

    /// Symbol `symbol` of the device tagged `tag` (made when there is none).
    fn place(&mut self, symbol: &str, tag: &str, at: [f64; 2]) -> Value {
        self.run("place", json!({"symbol": symbol, "at": at, "tag": tag}))
    }

    fn wire(&mut self, points: &[[f64; 2]]) -> Value {
        self.run("wire", json!({"points": points}))
    }

    /// A wire carrying potential `potential`.
    fn live(&mut self, points: &[[f64; 2]], potential: &str) -> Value {
        self.run("wire", json!({"points": points, "potential": potential}))
    }

    /// What the rows of `kind` say, as kept from commit to commit; the same as worked out from scratch.
    fn rows(&mut self, kind: Kind) -> Vec<String> {
        let t = self.h.state_mut();
        let p = t.project().unwrap().clone();
        let said = |rows: Vec<Check>| {
            let mut v: Vec<String> = rows.into_iter().filter(|c| c.kind == kind).map(|c| c.which()).collect();
            v.sort();
            v
        };
        let kept = said(p.configure(&mut t.cad.session, |p| p.checks().rows().cloned().collect()).unwrap());
        let d = doc(&mut self.h);
        let fresh = said(ecad_engine::checks::all(&d, 0.01));
        assert_eq!(kept, fresh, "the kept rows are the rows of the document");
        kept
    }
}

#[test]
fn a_load_with_both_sides_on_one_net_is_an_error_until_it_is_rewired() {
    let mut d = Drawn::new("load-shorted");
    assert!(d.rows(Kind::LoadShorted).is_empty(), "the demo is wired right");
    d.place("coil", "K91", [150.0, 200.0]);
    d.wire(&[[150.0, 205.0], [160.0, 205.0], [160.0, 195.0], [150.0, 195.0]]);
    let rows = d.rows(Kind::LoadShorted);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-K91") && rows[0].contains("A1") && rows[0].contains("A2"), "{rows:?}");
    // Two windings of a motor on one net.
    d.place("motor3", "M91", [200.0, 200.0]);
    d.wire(&[[195.0, 210.0], [195.0, 220.0], [200.0, 220.0], [200.0, 210.0]]);
    let rows = d.rows(Kind::LoadShorted);
    assert!(rows.iter().any(|r| r.contains("-M91") && r.contains("U1") && r.contains("V1") && !r.contains("W1")), "{rows:?}");
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::LoadShorted).len(), 1, "the wire gone, the row goes");
}

#[test]
fn a_contact_bridged_by_a_wire_is_a_warning_pole_by_pole() {
    let mut d = Drawn::new("contact-bypassed");
    assert!(d.rows(Kind::ContactBypassed).is_empty(), "the demo is wired right");
    d.place("no", "K92", [100.0, 200.0]);
    d.wire(&[[100.0, 205.0], [110.0, 205.0], [110.0, 195.0], [100.0, 195.0]]);
    let rows = d.rows(Kind::ContactBypassed);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-K92:13-14"), "{rows:?}");
    // A breaker with its line and load sides joined.
    d.place("mcb1", "Q92", [150.0, 200.0]);
    d.wire(&[[150.0, 210.0], [160.0, 210.0], [160.0, 195.0], [150.0, 195.0]]);
    assert!(d.rows(Kind::ContactBypassed).iter().any(|r| r.contains("-Q92:1-2")));
}

/// Poles in parallel and in series share nets between them, never across one pole.
#[test]
fn poles_in_parallel_or_in_series_are_not_bypassed() {
    let mut d = Drawn::new("poles-quiet");
    // Side by side, tops and bottoms joined: parallel. The third in series with them.
    for (x, y) in [(100.0, 200.0), (120.0, 200.0), (120.0, 170.0)] {
        d.place("no", "K93", [x, y]);
    }
    d.wire(&[[100.0, 205.0], [120.0, 205.0]]);
    d.wire(&[[100.0, 195.0], [120.0, 195.0]]);
    d.wire(&[[120.0, 195.0], [120.0, 175.0]]);
    let k = doc(&mut d.h).components_tagged("-K93")[0];
    let nets = {
        let m = doc(&mut d.h);
        m.connection_points_of(k).filter_map(|(t, _)| m.connectivity().net_of_connection_point(t)).collect::<Vec<_>>()
    };
    let shared: std::collections::BTreeSet<_> = nets.iter().filter(|n| nets.iter().filter(|m| m == n).count() > 1).collect();
    assert_eq!(shared.len(), 2, "the poles do share two nets");
    assert!(d.rows(Kind::ContactBypassed).is_empty());
    assert!(d.rows(Kind::LoadShorted).is_empty());
}

/// Two poles of -K94, fed from the terminals above them. The first goes on to a lamp; the second has no wire yet.
fn two_poles(d: &mut Drawn) {
    for x in [100.0, 130.0] {
        d.place("terminal_block", "X94", [x, 230.0]);
        d.place("no", "K94", [x, 200.0]);
    }
    d.place("lamp", "H94", [100.0, 170.0]);
    d.live(&[[100.0, 230.0], [100.0, 205.0]], "24V");
    d.live(&[[100.0, 195.0], [100.0, 175.0]], "24V");
}

#[test]
fn a_supply_into_a_pole_with_nothing_after_it_is_a_warning() {
    let mut d = Drawn::new("dead-end");
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty(), "the demo is wired right");
    two_poles(&mut d);
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty(), "a spare pole with no wire at all is a spare");
    d.live(&[[130.0, 230.0], [130.0, 205.0]], "24V");
    let rows = d.rows(Kind::SupplyDeadEnd);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("feeds nothing") && rows[0].contains("-K94:23") && rows[0].contains("-K94:24"), "{rows:?}");
    // A load after it: the supply goes somewhere.
    d.place("lamp", "H95", [130.0, 170.0]);
    d.wire(&[[130.0, 195.0], [130.0, 175.0]]);
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::SupplyDeadEnd).len(), 1);
}

/// A change on the far side of the terminal the line comes from is seen at the pole.
#[test]
fn a_dead_end_follows_changes_far_from_the_pole() {
    let mut d = Drawn::new("dead-end-far");
    two_poles(&mut d);
    d.live(&[[130.0, 230.0], [130.0, 205.0]], "24V");
    d.place("terminal_block", "X95", [160.0, 230.0]);
    d.live(&[[130.0, 230.0], [130.0, 240.0], [160.0, 240.0], [160.0, 230.0]], "24V");
    assert_eq!(d.rows(Kind::SupplyDeadEnd).len(), 1);
    d.place("lamp", "H97", [160.0, 200.0]);
    d.live(&[[160.0, 230.0], [160.0, 205.0]], "24V");
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty());
}

/// A line drawn on with a free end is on its way somewhere, and a line that already feeds something is not wasted.
#[test]
fn a_pole_still_being_drawn_or_whose_line_feeds_a_load_is_quiet() {
    let mut d = Drawn::new("dead-end-quiet");
    two_poles(&mut d);
    d.live(&[[130.0, 230.0], [130.0, 205.0]], "24V");
    assert_eq!(d.rows(Kind::SupplyDeadEnd).len(), 1);
    d.wire(&[[130.0, 195.0], [130.0, 180.0]]);
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty(), "a free line end");
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::SupplyDeadEnd).len(), 1);
    d.place("lamp", "H96", [160.0, 215.0]);
    d.live(&[[130.0, 205.0], [130.0, 220.0], [160.0, 220.0]], "24V");
    assert!(d.rows(Kind::SupplyDeadEnd).is_empty(), "the line feeds a lamp before the pole");
}

/// Strip -X97 with a supply's 0V on terminal 1, and terminal 2 carrying 0V to a lamp. Its id.
fn two_zero_volts(d: &mut Drawn) -> Value {
    d.place("psu", "G97", [100.0, 260.0]);
    let strip = d.place("terminal_block", "X97", [105.0, 230.0])["device"].clone();
    d.place("terminal_block", "X97", [135.0, 230.0]);
    d.place("lamp", "H98", [135.0, 200.0]);
    d.live(&[[105.0, 255.0], [105.0, 230.0]], "0V");
    d.live(&[[135.0, 230.0], [135.0, 205.0]], "0V");
    strip
}

#[test]
fn terminals_of_one_potential_with_no_link_are_a_warning_until_a_bar_joins_them() {
    let mut d = Drawn::new("not-linked");
    assert!(d.rows(Kind::StripNotLinked).is_empty(), "the demo is wired right");
    let strip = two_zero_volts(&mut d);
    let rows = d.rows(Kind::StripNotLinked);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-X97: 2 (0V)"), "the terminal nothing feeds, not the fed one: {rows:?}");
    d.run("jumper", json!({"strip": strip, "positions": "1-2"}));
    assert!(d.rows(Kind::StripNotLinked).is_empty());
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::StripNotLinked).len(), 1);
}

/// One potential fed twice, each part through a fuse of its own, is two circuits on purpose.
#[test]
fn terminals_with_a_fuse_of_their_own_are_quiet() {
    let mut d = Drawn::new("not-linked-quiet");
    two_zero_volts(&mut d);
    assert_eq!(d.rows(Kind::StripNotLinked).len(), 1);
    d.place("mcb1", "Q97", [135.0, 260.0]);
    d.live(&[[135.0, 255.0], [135.0, 230.0]], "0V");
    assert!(d.rows(Kind::StripNotLinked).is_empty(), "its own fuse feeds it");
    d.run("u", json!({}));
    assert_eq!(d.rows(Kind::StripNotLinked).len(), 1);
}
