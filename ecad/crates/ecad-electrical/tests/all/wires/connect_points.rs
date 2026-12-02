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

/// A project with one page and the coils placed at `at`, each with its connection points.
struct Fx {
    ledger: Ledger,
    ids: IdAllocator,
    page: PageId,
    drawn: Drawn,
    coils: Vec<(DeviceId, Vec<ConnectionPointId>)>,
}

fn fixture(at: &[(f64, f64)]) -> Fx {
    let mut ledger = Ledger::new(7);
    let (page, layer) = (PageId::from(1u128), LayerId::from(2u128));
    let setup = vec![
        Op::AddLayer { id: layer, layer: Layer { name: "0".parse().unwrap() } },
        Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
    ];
    ledger.commit(Author::User, "Set up", setup).expect("setup");
    let style = Style { layer, color: Color::ByLayer, linetype: "ByLayer".parse().unwrap(), lineweight: -1 };
    let mut ids = IdAllocator::seeded(11);
    let mut high = TagHigh::default();
    let mut coils = Vec::new();
    for (x, y) in at {
        let placement = Placement { origin: Pt::new(*x, *y), ..Placement::default() };
        let placed =
            plan_place(&ledger, &mut ids, &mut high, page, style.clone(), starter(StarterKey::Coil), placement, Target::New(None)).expect("place");
        ledger.commit(Author::User, &placed.label, placed.ops).expect("place");
        let points = placed.connection_points.iter().map(|(_, _, t)| *t).collect();
        coils.push((placed.component, points));
    }
    Fx { ledger, ids, page, drawn: Drawn { style, tol: 0.1 }, coils }
}

fn ask(from: ConnectionPointId, to: ConnectionPointId) -> Ask {
    Ask { from, to, page: None, via: Vec::new() }
}

impl Fx {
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
        self.ledger.commit_extended(Author::User, "Wire", plan.ops, None, assign).expect("wire");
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

    let (tried, d): (Vec<Op>, Diff) = f.ledger.trial("Connect", &ops, assign, |after, all| diff(&before, after, all)).expect("trial");

    assert_eq!(f.ledger.document(), &before, "a dry run leaves the document as it was");
    assert_eq!((f.ledger.log().len(), f.ledger.head()), (log, head), "and records nothing");
    assert!(tried.len() > ops.len(), "the commit's passes add the wire and its number: {tried:?}");
    assert!(d.added.iter().any(|o| o.kind == "route" && o.id == route.hex()), "{d:?}");
    assert!(d.added.iter().any(|o| o.kind == "wire"), "{d:?}");
    assert_eq!(d.nets.joined.len(), 1, "the two points' nets become one: {d:?}");
    assert_eq!(d.nets.joined[0].before.len(), 2, "{d:?}");
    assert_eq!(d.nets.joined[0].after.points.len(), 2, "{d:?}");

    f.ledger.commit_extended(Author::User, "Connect", ops, None, assign).expect("commit");
    let recorded = &f.ledger.log().last().expect("recorded").ops;
    assert_eq!(recorded, &tried, "the commit records exactly the ops the dry run showed");
}

#[test]
fn the_route_is_straight_when_the_points_line_up_and_has_one_bend_otherwise() {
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
    // The coils' first points sit at the same height when the coils do.
    let (k1, k2, k3) = (f.coils[0].1[0], f.coils[1].1[0], f.coils[2].1[0]);
    assert_eq!(route_points(&mut f, k1, k2), 2, "straight");
    assert_eq!(route_points(&mut f, k1, k3), 3, "one bend");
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
