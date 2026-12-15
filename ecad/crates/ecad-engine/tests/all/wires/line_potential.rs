//! The potential chosen for a line with a free end: the line keeps it while it carries no wire; the wire it
//! becomes (drawn on to a connection point, or a symbol placed on its free end) takes it in the same transaction,
//! and the line keeps it no longer; two lines carrying different potentials are not joined. Driven through the
//! commands' JSON forms.

use ecad_model::RouteId;
use serde_json::json;

use crate::common::{H, id, pts};

const SEED: u64 = 0x26_b2;

/// A line through `points`, with the Wire tool's `potential` when given.
fn line(h: &mut H, points: &[(f64, f64)], potential: Option<&str>) -> RouteId {
    let mut params = json!({"points": pts(points)});
    if let Some(p) = potential {
        params["potential"] = json!(p);
    }
    id(&h.run("wire", params).unwrap(), "route")
}

/// The potential stored on line `r`, by its row's name.
fn kept(h: &mut H, r: RouteId) -> Option<String> {
    let d = h.doc();
    d.routes().get(&r).and_then(|x| x.potential).map(|p| d.settings().wiring.potential_name(p))
}

/// The potentials the project's wires carry.
fn wire_potentials(h: &mut H) -> Vec<Option<String>> {
    let d = h.doc();
    d.wires().values().map(|w| w.potential.map(|p| d.settings().wiring.potential_name(p))).collect()
}

#[test]
fn a_free_line_keeps_its_potential_until_drawn_on_to_a_connection_point() {
    let mut h = H::new(SEED);
    h.points_at(&[(0.0, 0.0), (60.0, 0.0)]);
    let r = line(&mut h, &[(0.0, 0.0), (30.0, 20.0)], Some("L1"));
    assert_eq!(kept(&mut h, r), Some("L1".into()), "the line keeps the potential chosen for it");
    assert!(h.doc().wires().is_empty(), "a line with a free end carries no wire");
    // Drawn on from its free end with no potential chosen: the wire forms and takes L1, in one step.
    let head = h.head();
    line(&mut h, &[(30.0, 20.0), (60.0, 0.0)], None);
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(wire_potentials(&mut h), vec![Some("L1".to_string())]);
    assert!(h.doc().routes().values().all(|x| x.potential.is_none()), "no line keeps it once the wire has it");
    // Undo gives the line its potential back, with no wire.
    h.cmdline("u");
    assert!(h.doc().wires().is_empty());
    assert_eq!(kept(&mut h, r), Some("L1".into()));
}

#[test]
fn a_symbol_placed_on_a_free_end_makes_the_wire_take_the_lines_potential() {
    let mut h = H::new(SEED);
    h.points_at(&[(0.0, 0.0)]);
    let r = line(&mut h, &[(0.0, 0.0), (30.0, 20.0)], Some("24V"));
    h.run("place", json!({"symbol": "terminal_block", "at": [30, 20], "tag": "X09"})).unwrap();
    assert_eq!(wire_potentials(&mut h), vec![Some("24V".to_string())]);
    assert_eq!(kept(&mut h, r), None);
}

#[test]
fn two_free_lines_with_different_potentials_are_not_joined() {
    let mut h = H::new(SEED);
    line(&mut h, &[(0.0, 0.0), (20.0, 0.0)], Some("L1"));
    line(&mut h, &[(40.0, 0.0), (60.0, 0.0)], Some("N"));
    let head = h.head();
    let e = h.run("wire", json!({"points": pts(&[(20.0, 0.0), (40.0, 0.0)])})).unwrap_err();
    assert!(e.contains("L1") && e.contains("N") && e.contains("short"), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
    // A line of another potential drawn on from a free end is refused the same way.
    let e = h.run("wire", json!({"points": pts(&[(20.0, 0.0), (20.0, 30.0)]), "potential": "N"})).unwrap_err();
    assert!(e.contains("L1") && e.contains("N"), "{e}");
}
