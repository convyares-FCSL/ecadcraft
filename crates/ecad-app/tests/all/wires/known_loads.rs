//! A load of which only some currents are known, on the demo (docs/user/circuits.md, "Current from Power"): the Load row,
//! the check against the breaker's rating and Power's sums say `at least`, find what is over already, and say so when
//! the check cannot be made.
//!
//! -Q03 feeds the coil -K01 and the lamp -H01.

use ecad_app::shell::ListsView;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use super::rating::{H, show};
use super::volt_drop::{all_supplies, demo, device, draws, rows, run, wire};
use crate::canvas::mouse::{Deltas, doc};

pub(crate) fn rated(h: &mut H, tag: &str, rating: Option<&str>) {
    let q = device(h, tag);
    run(h, "setprop", json!({"device": q.hex(), "key": "rating", "value": rating}));
}

/// The rows of `kind` that name `who`.
pub(crate) fn of(h: &mut H, kind: &str, who: &str) -> Vec<String> {
    rows(h, kind).into_iter().filter(|r| r.contains(who)).collect()
}

pub(crate) fn source(h: &mut H, tag: &str) -> Value {
    run(h, "power", json!({"source": tag}))["sources"][0].clone()
}

#[test]
fn a_load_that_is_not_all_known_never_passes_as_the_whole_load() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("2"));
    rated(&mut h, "Q03", Some("C4"));
    let w = wire(&mut h, "Q03:2", "S01:11");
    run(&mut h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10}));
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Wires);
    let r = h.state_mut().dialogs.reports.as_mut().unwrap();
    let at = r.wires.source.ids.iter().position(|x| *x == w).unwrap();
    r.wires.table.selection.set([at]);
    r.wires.table.reveal(&[at]);
    h.run_steps(8);
    let shot = |h: &H, name: &str| {
        if let Some(out) = crate::pages::project_panel::shots() {
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(name));
        }
    };
    shot(&h, "wir46-load.png");
    // The coil's 2 A are known, the lamp's current is not: 2 A within 4 A proves nothing.
    let load = run(&mut h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["current_drawn"].clone();
    assert_eq!((load["shown"].as_str(), load["why"].as_str()), (Some("at least 2 A"), Some("known loads only")));
    let (said, wires) = (of(&mut h, "power-load-missing", "-Q03"), of(&mut h, "rating-load-missing", "-Q03"));
    assert!(matches!(said.as_slice(), [r] if r.contains("at least 2 A") && r.contains("not checked against its capacity of 4 A")), "{said:?}");
    assert!(wires.is_empty(), "one row for the breaker, not another for its wires: {wires:?}");
    assert_eq!(rows(&mut h, "rating-load-over"), [""; 0]);
    let q = source(&mut h, "-Q03");
    assert_eq!((q["at_least"].as_bool(), q["check"].as_str()), (Some(true), Some("no load data")));

    // The window says it too.
    assert!(h.query_by_label("Current drawn: at least 2 A known loads only").is_some(), "the Current drawn row");

    // At 5 A the coil alone is over 4 A, whatever the lamp draws.
    draws(&mut h, "K01", Some("5"));
    let over = of(&mut h, "rating-load-over", "-Q03");
    assert!(matches!(over.as_slice(), [r] if r.contains("at least 5 A") && r.contains("4 A")), "{over:?}");
    let over = of(&mut h, "power-over", "-Q03");
    assert!(matches!(over.as_slice(), [r] if r.contains("draw at least 5 A") && r.contains("capacity is 4 A")), "{over:?}");
    assert!(of(&mut h, "power-load-missing", "-Q03").is_empty(), "found over, so checked");

    // Every current known: the plain figure and a check that is made.
    draws(&mut h, "K01", Some("2"));
    draws(&mut h, "H01", Some("0.3"));
    let load = run(&mut h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["current_drawn"].clone();
    assert_eq!((load["shown"].as_str(), load["why"].as_str()), (Some("2.3 A"), Some("from Power")));
    for kind in ["power-load-missing", "rating-load-missing", "rating-load-over", "power-over"] {
        assert!(of(&mut h, kind, "-Q03").is_empty(), "{kind}");
    }
    assert_eq!(source(&mut h, "-Q03")["at_least"], json!(false));
}

/// A device Power has no row of: its wires' current drawn is said not checked in one row for the device, however many wires.
#[test]
fn wires_with_no_known_load_make_one_row_for_their_device() {
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("0.2"));
    draws(&mut h, "H01", Some("0.3"));
    let q = device(&mut h, "Q03");
    rated(&mut h, "Q03", Some("C4"));
    // The motor's wires, whose current is not known, named by hand as protected by -Q03.
    for (a, b) in [("Q11:2", "K01:1"), ("Q11:4", "K01:3")] {
        let w = wire(&mut h, a, b);
        run(&mut h, "rating", json!({"wire": w.hex(), "basis": "manual", "manual": 10, "protected_by": "-Q03"}));
    }
    let said = rows(&mut h, "rating-load-missing");
    assert!(matches!(said.as_slice(), [r] if r.contains("-Q03: the current drawn through 2 wires and cables is not checked")), "{q:?} {said:?}");
    // The way back carries no load of its own: nothing is asked of it.
    let back = wire(&mut h, "K01:A2", "H01:X2");
    run(&mut h, "rating", json!({"wire": back.hex(), "basis": "manual", "manual": 10, "protected_by": "-Q03"}));
    assert_eq!(rows(&mut h, "rating-load-missing"), said);
    draws(&mut h, "M01", Some("3"));
    assert_eq!(rows(&mut h, "rating-load-missing"), [""; 0]);
}

/// The Potentials table reads each potential's load from Power, against the source that gives it, and its line pattern
/// from its wire type.
#[test]
fn a_potentials_load_and_line_pattern_are_read() {
    use ecad_app::settings::potentials::{LINE, LOAD};
    use ecad_widgets::table::{Cell, TableSource as _};
    let (_tmp, mut h) = demo(Deltas::default());
    all_supplies(&mut h);
    draws(&mut h, "K01", Some("0.5"));
    let sources = run(&mut h, "power", json!({}))["sources"].clone();
    let gives = sources.as_array().unwrap().iter().find(|s| s["potential"] == "24V").expect("the demo's 24 V has a source");
    h.state_mut().open_potentials();
    h.run_steps(8);
    let of = |h: &H, name: &str, col| {
        let s = &h.state().settings.potentials.source;
        let k = s.rows.iter().position(|r| r.name.as_str() == name).unwrap();
        match s.cell(k, col) {
            Cell::Read { text, .. } | Cell::Badge(text, _) | Cell::Input(text) => text,
            c => panic!("{c:?}"),
        }
    };
    let cell = |h: &H, col| of(h, "24V", col);
    assert!(!of(&h, "L1", LOAD).contains('A'), "nothing known is no figure, not 0 A");
    let load = cell(&h, LOAD);
    assert!(load.contains(gives["source"].as_str().unwrap()) && load.contains(" A"), "{load} for {gives}");
    let ty = doc(&mut h).settings().wiring.potential("24V").unwrap().wire_type.clone().expect("the demo says it").text();
    let line = cell(&h, LINE);
    assert!(line.starts_with("continuous ("), "blank, with where it comes from: {line}");
    run(&mut h, "setstyle", json!({"catalogue": "wire", "id": ty, "fields": {"line_type": "dashed"}}));
    h.run_steps(20);
    let line = cell(&h, LINE);
    assert!(line.starts_with("dashed (from "), "{line}");
}
