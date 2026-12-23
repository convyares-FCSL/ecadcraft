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
    assert!(rows[0].contains("stops there") && rows[0].contains("-K94:23") && rows[0].contains("-K94:24"), "{rows:?}");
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

/// A supply -G98 with + and - each on a terminal of strip -X98, its wires carrying `named` potentials or none; then a bar
/// joins the two terminals.
fn joined_by_a_bar(d: &mut Drawn, named: Option<[&str; 2]>) {
    d.place("psu", "G98", [100.0, 260.0]);
    let strip = d.place("terminal_block", "X98", [100.0, 230.0])["device"].clone();
    d.place("terminal_block", "X98", [125.0, 230.0]);
    let wires = [vec![[100.0, 255.0], [100.0, 230.0]], vec![[105.0, 255.0], [105.0, 240.0], [125.0, 240.0], [125.0, 230.0]]];
    for (i, w) in wires.iter().enumerate() {
        match named {
            Some(p) => d.live(w, p[i]),
            None => d.wire(w),
        };
    }
    assert!(d.rows(Kind::SupplyShorted).is_empty(), "each output on its own terminal");
    d.run("jumper", json!({"strip": strip, "positions": "1-2"}));
}

#[test]
fn a_bar_across_a_supplys_outputs_is_an_error_named_or_not() {
    let mut d = Drawn::new("supply-shorted");
    let joins = d.rows(Kind::JoinsPotentials);
    joined_by_a_bar(&mut d, None);
    let rows = d.rows(Kind::SupplyShorted);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-G98") && rows[0].contains('+') && rows[0].contains('-'), "{rows:?}");
    assert_eq!(d.rows(Kind::JoinsPotentials), joins, "no potential is named");
    d.run("u", json!({}));
    assert!(d.rows(Kind::SupplyShorted).is_empty());

    let mut d = Drawn::new("supply-shorted-named");
    let (joins, mixed) = (d.rows(Kind::JoinsPotentials).len(), d.rows(Kind::MixedPotentials).len());
    joined_by_a_bar(&mut d, Some(["24V", "0V"]));
    assert_eq!(d.rows(Kind::SupplyShorted).len(), 1);
    let rows = d.rows(Kind::JoinsPotentials);
    assert_eq!(rows.len(), joins + 1, "{rows:?}");
    assert!(rows.iter().any(|r| r.contains("24V") && r.contains("0V")), "{rows:?}");
    assert_eq!(d.rows(Kind::MixedPotentials).len(), mixed, "said once, as the error");
}

/// Two lines in one net, or a return at earth, may be meant: a note, as before.
#[test]
fn two_lines_or_an_earthed_return_in_one_net_stay_a_note() {
    for (tag, pair) in [("two-lines", ["L1", "L2"]), ("earthed-return", ["0V", "PE"])] {
        let mut d = Drawn::new(tag);
        let (joins, mixed) = (d.rows(Kind::JoinsPotentials).len(), d.rows(Kind::MixedPotentials).len());
        let strip = d.place("terminal_block", "X99", [100.0, 230.0])["device"].clone();
        d.place("terminal_block", "X99", [125.0, 230.0]);
        for (x, p) in [(100.0, pair[0]), (125.0, pair[1])] {
            d.place("lamp", &format!("H{x}"), [x, 200.0]);
            d.live(&[[x, 230.0], [x, 205.0]], p);
        }
        d.run("jumper", json!({"strip": strip, "positions": "1-2"}));
        assert_eq!((d.rows(Kind::JoinsPotentials).len(), d.rows(Kind::MixedPotentials).len()), (joins, mixed + 1), "{pair:?}");
    }
}

/// The line into the open pole also goes to a breaker: the pole is still a dead end.
#[test]
fn a_tap_to_a_breaker_does_not_hide_a_dead_end() {
    let mut d = Drawn::new("dead-end-tap");
    two_poles(&mut d);
    d.place("mcb1", "Q94", [160.0, 200.0]);
    d.live(&[[130.0, 230.0], [130.0, 205.0]], "24V");
    d.live(&[[130.0, 230.0], [130.0, 240.0], [160.0, 240.0], [160.0, 210.0]], "24V");
    let rows = d.rows(Kind::SupplyDeadEnd);
    assert_eq!(rows.len(), 1, "{rows:?}");
}

/// A strip whose supply shows only as the breaker it goes on to: the terminal nothing feeds is still found.
#[test]
fn a_terminal_going_on_to_a_breaker_shows_the_strip_is_fed() {
    let mut d = Drawn::new("not-linked-breaker");
    d.place("terminal_block", "X96", [100.0, 230.0]);
    d.place("terminal_block", "X96", [130.0, 230.0]);
    d.place("mcb1", "Q96", [100.0, 200.0]);
    d.place("lamp", "H96", [130.0, 200.0]);
    d.live(&[[130.0, 230.0], [130.0, 205.0]], "24V");
    assert!(d.rows(Kind::StripNotLinked).is_empty());
    d.live(&[[100.0, 230.0], [100.0, 210.0]], "24V");
    let rows = d.rows(Kind::StripNotLinked);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].contains("-X96: 2 (24V)"), "{rows:?}");
}
