//! `connectpoints` and the dry run's diff on a document alone, with no engine and no CADCraft: the
//! wire it plans between two device connection points, the ledger trying that transaction without
//! recording it, and the refusals in their own words.

use ecad_electrical::commands::dry_run::{Diff, diff};
use ecad_electrical::devices::placing::{Target, plan_place};
use ecad_electrical::devices::tags::TagHigh;
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::symbols::catalogue::starter;
use ecad_electrical::wires::commands::connect_points::{Ask, Drawn, FIXED_WAY_OUT, SHORT_WAY_OUT, plan};
use ecad_electrical::wires::joining::{WireInput, plan_wire};
use ecad_model::connectivity::wiring::assign;
use ecad_model::{Author, Color, ConnectionPointId, DeviceId, IdAllocator, Layer, LayerId, Ledger, Op, Page, PageId, Placement, Pt, Style};

/// A project with two pages and the coils placed at `at` on the first, each with its connection
/// points.
struct Fx {
    ledger: Ledger,
    ids: IdAllocator,
    high: TagHigh,
    page: PageId,
    page2: PageId,
    drawn: Drawn,
    coils: Vec<(DeviceId, Vec<ConnectionPointId>)>,
}

fn fixture(at: &[(f64, f64)]) -> Fx {
    let mut ledger = Ledger::new(7);
    let (page, page2, layer) = (PageId::from(1u128), PageId::from(3u128), LayerId::from(2u128));
    let setup = vec![
        Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
        Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
        Op::AddPage { id: page2, page: Page::titled("2").unwrap(), index: 1 },
    ];
    ledger.commit(Author::User, "Set up", setup).expect("setup");
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let mut f =
        Fx { ledger, ids: IdAllocator::seeded(11), high: TagHigh::default(), page, page2, drawn: Drawn { style, tol: 0.1 }, coils: Vec::new() };
    for (x, y) in at {
        let placed = f.place(page, (*x, *y), Target::New(None));
        f.coils.push(placed);
    }
    f
}

fn ask(from: ConnectionPointId, to: ConnectionPointId) -> Ask {
    Ask { from, to, page: None, via: Vec::new() }
}

impl Fx {
    /// A coil placed on `page` at `at`, as a new device or as another symbol of one: its device and
    /// connection points.
    fn place(&mut self, page: PageId, (x, y): (f64, f64), target: Target) -> (DeviceId, Vec<ConnectionPointId>) {
        let placement = Placement { origin: Pt::new(x, y), ..Placement::default() };
        let placed =
            plan_place(&self.ledger, &mut self.ids, &mut self.high, page, self.drawn.style.clone(), starter(StarterKey::Coil), placement, target)
                .expect("place");
        self.ledger.commit(Author::User, &placed.label, placed.ops).expect("place");
        (placed.component, placed.connection_points.iter().map(|(_, _, t)| *t).collect())
    }

    /// A wire of potential `potential` drawn straight between two points, committed.
    fn wire_with_potential(&mut self, from: ConnectionPointId, to: ConnectionPointId, potential: &str) {
        let doc = self.ledger.document();
        let at = |t| ecad_model::connectivity::derive::connection_point_position(doc, self.page, t).expect("shown");
        let (a, b) = (at(from), at(to));
        let points = if (a.x - b.x).abs() < 0.1 || (a.y - b.y).abs() < 0.1 { vec![a, b] } else { vec![a, Pt::new(b.x, a.y), b] };
        let input = WireInput {
            page: self.page,
            style: self.drawn.style.clone(),
            points,
            potential: Some(potential),
            join: false,
            tol: 0.1,
            quiet: &[],
            max_points: 100,
        };
        let plan = plan_wire(doc, &mut self.ids, input).expect("wire");
        self.ledger.commit_extended(Author::User, "Wire", plan.ops, None, ecad_model::Passes::last(&assign)).expect("wire");
    }
}

#[test]
fn a_dry_run_records_nothing_and_the_commit_records_the_same_ops() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 30.0)]);
    let (a, b) = (f.coils[0].1[0], f.coils[1].1[0]);
    let (page, ops, route) = plan(f.ledger.document(), &mut f.ids, &f.drawn, ask(a, b)).expect("plan");
    assert_eq!(page, f.page);
    let before = f.ledger.document().clone();
    let (log, head) = (f.ledger.log().len(), f.ledger.head());

    let (tried, d): (Vec<Op>, Diff) =
        f.ledger.trial("Connect", &ops, ecad_model::Passes::last(&assign), |after, all| diff(&before, after, all)).expect("trial");

    assert_eq!(f.ledger.document(), &before, "a dry run leaves the document as it was");
    assert_eq!((f.ledger.log().len(), f.ledger.head()), (log, head), "and records nothing");
    assert!(tried.len() > ops.len(), "the commit's passes add the wire and its number: {tried:?}");
    assert!(d.added.iter().any(|o| o.kind == "route" && o.id == route.hex()), "{d:?}");
    assert!(d.added.iter().any(|o| o.kind == "wire"), "{d:?}");
    assert_eq!(d.nets.joined.len(), 1, "the two points' nets become one: {d:?}");
    assert_eq!(d.nets.joined[0].before.len(), 2, "{d:?}");
    assert_eq!(d.nets.joined[0].after.points.len(), 2, "{d:?}");

    f.ledger.commit_extended(Author::User, "Connect", ops, None, ecad_model::Passes::last(&assign)).expect("commit");
    let recorded = &f.ledger.log().last().expect("recorded").ops;
    assert_eq!(recorded, &tried, "the commit records exactly the ops the dry run showed");
}

#[test]
fn the_route_leaves_each_point_straight_out_and_has_as_few_bends_as_it_can() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 0.0), (90.0, 40.0)]);
    let doc = f.ledger.document().clone();
    let route_points = |f: &mut Fx, from, to| {
        let (_, ops, route) = plan(&doc, &mut f.ids, &f.drawn, ask(from, to)).expect("plan");
        ops.iter()
            .find_map(|op| match op {
                Op::AddRoute { id, route: r } if *id == route => Some(r.points.len()),
                _ => None,
            })
            .expect("a new route")
    };
    // The coils' first points sit at the same height when the coils do, each on top of its coil: the run leaves each
    // straight up, goes across and comes down into the other (two bends), never sideways out of a point.
    let (k1, k2, k3) = (f.coils[0].1[0], f.coils[1].1[0], f.coils[2].1[0]);
    assert_eq!(route_points(&mut f, k1, k2), 4, "up, across, down");
    // A first point higher up and to the right: up out of k1, across, and down into k3.
    assert_eq!(route_points(&mut f, k1, k3), 4, "up, across, down into the higher one");
}

#[test]
fn connectpoints_refuses_a_join_that_would_short_two_potentials() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 0.0), (0.0, 60.0), (60.0, 60.0)]);
    let (k1, k2, k3, k4) = (f.coils[0].1[0], f.coils[1].1[0], f.coils[2].1[0], f.coils[3].1[0]);
    f.wire_with_potential(k1, k2, "L1");
    f.wire_with_potential(k3, k4, "N");
    let before = f.ledger.document().clone();
    let e = plan(f.ledger.document(), &mut f.ids, &f.drawn, ask(k1, k3)).expect_err("refused").to_string();
    assert!(e.contains(" carries L1 and ") && e.contains(" carries N; joining them would short them. "), "{e}");
    assert!(e.ends_with(SHORT_WAY_OUT), "{e}");
    assert_eq!(f.ledger.document(), &before);
    // One potential: allowed.
    let k4b = f.coils[3].1[1];
    plan(f.ledger.document(), &mut f.ids, &f.drawn, ask(k1, k4b)).expect("a point of no potential joins");
    assert!(FIXED_WAY_OUT.starts_with("Nothing was changed."));
}

#[test]
fn connectpoints_refuses_one_point_and_points_already_joined() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 0.0)]);
    let (a, b) = (f.coils[0].1[0], f.coils[1].1[0]);
    let e = plan(f.ledger.document(), &mut f.ids, &f.drawn, ask(a, a)).expect_err("one point").to_string();
    assert!(e.ends_with("is one connection point; a wire needs two. Nothing was changed."), "{e}");
    f.wire_with_potential(a, b, "24V");
    let e = plan(f.ledger.document(), &mut f.ids, &f.drawn, ask(b, a)).expect_err("joined").to_string();
    assert!(e.ends_with("are already joined by a wire. Nothing was changed."), "{e}");
}

#[test]
fn connectpoints_refuses_what_cannot_be_one_wire_on_one_page() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 0.0), (0.0, 60.0), (60.0, 60.0)]);
    let (k1, k2, k3, k4) = (f.coils[0].1[0], f.coils[1].1[0], f.coils[2].1[0], f.coils[3].1[0]);
    // A coil on the second page.
    let (_, other) = f.place(f.page2, (0.0, 0.0), Target::New(None));
    // The first coil drawn on the second page too: its two points are shown on both pages.
    let (coil, points) = f.coils[0].clone();
    let (_, shown) = f.ledger.document().representations_of(ecad_model::Subject::Device(coil)).next().expect("shown");
    let mut drawn = shown.clone();
    drawn.page = f.page2;
    drawn.form = ecad_model::Form::Drawn;
    drawn.items = Vec::new();
    drawn.connection_points = points.iter().zip([30.0, 40.0]).map(|(t, y)| (*t, Pt::new(60.0, y))).collect();
    let link = Op::LinkRepresentation { id: ecad_model::RepresentationId::from(900u128), rep: drawn };
    f.ledger.commit(Author::User, "Show the coil on page 2", vec![link]).expect("shown twice");
    // Two nets with fixed numbers of their own.
    f.wire_with_potential(k1, k2, "24V");
    f.wire_with_potential(k3, k4, "24V");
    for (point, number) in [(k1, "101"), (k3, "102")] {
        let doc = f.ledger.document();
        let conn = doc.connectivity();
        let net = conn.net(conn.net_of_connection_point(point).expect("a net")).expect("a net");
        let ops = ecad_model::connectivity::wiring::write_ops(doc, net, number, true);
        f.ledger.commit(Author::User, "Fix", ops).expect("fix");
    }
    let (a1, a2) = (f.coils[0].1[0], f.coils[0].1[1]);
    let free = f.coils[1].1[1];
    let page2 = f.page2;
    let cases: Vec<(&str, Ask, String)> = vec![
        (
            "different pages",
            ask(free, other[0]),
            "are not shown on one page; a wire is drawn on one page. Join pages with a continuation. Nothing was changed.".into(),
        ),
        (
            "`page` not showing both",
            Ask { page: Some(page2), ..ask(free, f.coils[2].1[1]) },
            "are not both shown on that page. Nothing was changed.".into(),
        ),
        ("shown on several pages", ask(a1, a2), "are both shown on 2 pages; say which with `page`. Nothing was changed.".into()),
        ("fixed numbers", ask(k1, k3), format!("have fixed wire numbers of their own (101 and 102). {FIXED_WAY_OUT}")),
    ];
    let before = f.ledger.document().clone();
    for (what, asked, words) in cases {
        let e = plan(f.ledger.document(), &mut f.ids, &f.drawn, asked).expect_err(what).to_string();
        assert!(e.ends_with(&words), "{what}: {e}");
    }
    assert_eq!(f.ledger.document(), &before, "the refusals change nothing");
    // Naming the page settles it.
    let (page, _, _) = plan(f.ledger.document(), &mut f.ids, &f.drawn, Ask { page: Some(page2), ..ask(a1, a2) }).expect("on the named page");
    assert_eq!(page, page2);
}

#[test]
fn the_route_runs_through_the_via_points() {
    let mut f = fixture(&[(0.0, 0.0), (60.0, 0.0)]);
    let (a, b) = (f.coils[0].1[0], f.coils[1].1[0]);
    let doc = f.ledger.document();
    let at = |t| ecad_model::connectivity::derive::connection_point_position(doc, f.page, t).expect("shown");
    let (pa, pb) = (at(a), at(b));
    let via = vec![Pt::new(pa.x, pa.y - 20.0), Pt::new(pb.x, pa.y - 20.0)];
    let (_, ops, route) = plan(doc, &mut f.ids, &f.drawn, Ask { via: via.clone(), ..ask(a, b) }).expect("plan");
    let drawn = ops
        .iter()
        .find_map(|op| match op {
            Op::AddRoute { id, route: r } if *id == route => Some(r.points.clone()),
            _ => None,
        })
        .expect("a new route");
    assert_eq!(drawn, vec![pa, via[0], via[1], pb], "from, the via points in order, to");
}
