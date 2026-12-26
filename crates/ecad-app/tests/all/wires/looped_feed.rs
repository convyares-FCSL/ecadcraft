//! A feed looped from terminal to terminal, on a page added to the demo (docs/user/circuits.md, "Current from Power"):
//! each wire carries the current of the loads past it, not all the net's; where its direction cannot be known it counts
//! all of the net's and says so.
//!
//! The breaker -Q92, on L1, feeds the terminal of the lamp -H91 (4 A), from there that of -H92 (2 A), and that of -H93 (1 A).
//! The first wire of the loop carries 4 + 2 + 1 = 7 A, the second 2 + 1 = 3 A, the last 1 A.

use ecad_app::shell::ListsView;
use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::power_lines::painted;
use super::rating::{H, show};
use super::volt_drop::{all_supplies, demo, draws, run};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::Deltas;

/// A line from point to point; its wire can carry 10 A, by hand, so it is rated.
fn line(h: &mut H, points: &[[f64; 2]], potential: Option<&str>) -> Option<WireId> {
    let v = run(h, "wire", json!({"points": points, "join": false}));
    let w: WireId = serde_json::from_value(v["wire"].clone()).ok()?;
    if let Some(p) = potential {
        run(h, "potential", json!({"wire": w.hex(), "value": p}));
    }
    run(h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10}));
    Some(w)
}

/// The page: the breaker, a terminal and a lamp for each load, the terminals where the loop runs.
struct Board {
    out: [f64; 2],
    terminals: [[f64; 2]; 3],
    /// Each lamp's own wire, from its terminal.
    lamps: Vec<WireId>,
}

fn board(h: &mut H) -> Board {
    all_supplies(h);
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Loop"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    run(h, "place", json!({"symbol": "mcb1", "at": [60.0, 240.0], "tag": "Q92"}));
    let top = pin(h, page, "Q92", "1");
    let up = [top[0], top[1] + 20.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, top], Some("L1"));
    let terminals = [[100.0, 200.0], [140.0, 200.0], [180.0, 200.0]];
    let mut lamps = Vec::new();
    for (i, (at, amps)) in terminals.iter().zip(["4", "2", "1"]).enumerate() {
        let tag = format!("H9{}", i + 1);
        run(h, "place", json!({"symbol": "terminal_block", "at": at}));
        run(h, "place", json!({"symbol": "lamp", "at": [at[0], 160.0], "tag": tag}));
        let (x1, x2) = (pin(h, page, &tag, "X1"), pin(h, page, &tag, "X2"));
        lamps.extend(line(h, &[*at, x1], None));
        let down = [x2[0], x2[1] - 20.0];
        run(h, "place", json!({"symbol": "terminal_block", "at": down}));
        line(h, &[x2, down], Some("N"));
        draws(h, &tag, Some(amps));
    }
    Board { out: pin(h, page, "Q92", "2"), terminals, lamps }
}

/// The wire's load and the net it counts all of, if it does.
fn load(h: &mut H, w: WireId) -> (f64, Option<String>) {
    let r = run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone();
    let l = &r["current_drawn"];
    (l["amps"].as_f64().unwrap_or_else(|| panic!("a load: {r}")), l["all_of"].as_str().map(str::to_string))
}

fn pick(h: &mut H, w: WireId) {
    show(h, ListsView::Wires);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.wires.source.ids.iter().position(|x| *x == w).unwrap();
    r.wires.table.selection.set([at]);
    r.wires.table.reveal(&[at]);
    h.run_steps(8);
}

#[test]
fn a_looped_feed_carries_less_from_terminal_to_terminal() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let b = board(&mut h);
    let [t1, t2, t3] = b.terminals;
    let down = [b.out[0], t1[1]];
    let first = line(&mut h, &[b.out, down, t1], None).unwrap();
    let second = line(&mut h, &[t1, t2], None).unwrap();
    let last = line(&mut h, &[t2, t3], None).unwrap();
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    pick(&mut h, last);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wir42-last.png"));
    }
    for (w, amps) in [(first, 7.0), (second, 3.0), (last, 1.0), (b.lamps[0], 4.0), (b.lamps[1], 2.0), (b.lamps[2], 1.0)] {
        assert_eq!(load(&mut h, w), (amps, None), "{w:?}");
    }

    // A line from the last terminal back to the breaker closes a ring: which way each load is fed is not known, so each
    // wire of the loop counts all 7 A, and the panel says so. Each lamp's own wire is no part of the ring.
    let up = t3[1] + 10.0;
    line(&mut h, &[t3, [t3[0], up], [b.out[0] + 10.0, up], [b.out[0] + 10.0, b.out[1]], b.out], None);
    for w in [first, second, last] {
        let (amps, all_of) = load(&mut h, w);
        assert_eq!((amps, all_of.is_some()), (7.0, true), "{w:?}");
    }
    for (w, amps) in b.lamps.iter().zip([4.0, 2.0, 1.0]) {
        assert_eq!(load(&mut h, *w), (amps, None), "a lamp's own wire {w:?}");
    }
    pick(&mut h, last);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wir42-ring.png"));
    }
    let net = load(&mut h, last).1.unwrap();
    assert!(painted(&h, &format!("all of {net}")), "the panel names the net");
}

/// A load's current not known counts for the wires that lead to it, not for those that do not.
#[test]
fn a_load_not_known_is_at_least_only_on_the_way_to_it() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let b = board(&mut h);
    let [t1, t2, t3] = b.terminals;
    let down = [b.out[0], t1[1]];
    let first = line(&mut h, &[b.out, down, t1], None).unwrap();
    let second = line(&mut h, &[t1, t2], None).unwrap();
    let last = line(&mut h, &[t2, t3], None).unwrap();
    draws(&mut h, "H92", None);
    let shown = |h: &mut H, w: WireId| -> Value { run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["current_drawn"]["shown"].clone() };
    assert_eq!(shown(&mut h, first), json!("at least 5 A"));
    assert_eq!(shown(&mut h, second), json!("at least 1 A"));
    assert_eq!(shown(&mut h, last), json!("1 A"), "all of what is past the last wire is known");

    // Nothing known past the wire of -H92: said in words, never a blank or a 0.
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    pick(&mut h, b.lamps[1]);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("wir42-none.png"));
    }
    for words in ["not known", "no known load"] {
        assert!(painted(&h, words), "the Load row says {words}");
    }
}
