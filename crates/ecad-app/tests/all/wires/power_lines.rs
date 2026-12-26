//! Power counts a breaker's loads by its poles, on a page added to the demo (docs/user/power.md, "Current"): what it runs
//! is its most loaded line, not all three together.
//!
//! The breaker -Q90, on L1, L2, L3, feeds the breaker -Q91, which feeds a lamp from each line to N.

use ecad_app::shell::ListsView;
use serde_json::{Value, json};

use super::known_loads::{of, rated, source};
use super::rating::{H, show};
use super::volt_drop::{demo, device, draws, run};
use crate::cables::worst_line::{board, lamps, pin, wire};
use crate::canvas::mouse::Deltas;

/// What `power` answers of the breaker: current drawn, inrush, the line and the check.
fn runs(h: &mut H, tag: &str) -> (f64, f64, Option<String>, String) {
    let r = source(h, tag);
    let n = |k: &str| r[k].as_f64().unwrap_or_else(|| panic!("{k}: {r}"));
    (n("current_drawn"), n("inrush"), r["line"].as_str().map(str::to_string), r["check"].as_str().unwrap_or_default().to_string())
}

/// Whether the window shows `words`.
pub(crate) fn painted(h: &H, words: &str) -> bool {
    h.output().shapes.iter().any(|c| matches!(&c.shape, eframe::egui::Shape::Text(t) if t.galley.text().contains(words)))
}

fn close(got: f64, want: f64) {
    assert!((got - want).abs() < 1e-9, "{got}, by hand {want}");
}

#[test]
fn a_breaker_is_checked_on_its_most_loaded_line() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let (page, _) = board(&mut h, false);
    rated(&mut h, "Q90", Some("C13"));
    rated(&mut h, "Q91", Some("C13"));

    // L1 4 A, L2 10 A, L3 1 A: 15 A together, but no pole carries more than 10 A, within 13 A.
    lamps(&mut h, ["4", "10", "1"]);
    for tag in ["-Q90", "-Q91"] {
        let (current_drawn, inrush, line, check) = runs(&mut h, tag);
        close(current_drawn, 10.0);
        close(inrush, 10.0);
        assert_eq!((line.as_deref(), check.as_str()), (Some("L2"), "ok"), "{tag}");
        assert!(of(&mut h, "power-over", tag).is_empty(), "{tag}");
    }
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    show(&mut h, ListsView::Power);
    let q = device(&mut h, "Q90");
    h.state_mut().dialogs.reports.as_mut().unwrap().power.select_device(q);
    h.run_steps(8);
    if let Some(out) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("pan25.png"));
    }
    assert!(painted(&h, "L2, the most loaded line"), "the panel names the line");

    // 14 A on L1 is over 13 A on its own.
    lamps(&mut h, ["14", "10", "1"]);
    let over = of(&mut h, "power-over", "-Q90");
    assert!(matches!(over.as_slice(), [r] if r.contains("draw 14 A") && r.contains("capacity is 13 A")), "{over:?}");

    // The same in every line is each line's, and no line is named.
    lamps(&mut h, ["6", "6", "6"]);
    let (running, _, line, _) = runs(&mut h, "-Q90");
    close(running, 6.0);
    assert_eq!(line, None);

    // A motor on all three lines adds its current to each: 6 + 5 = 11 A, as one motor of 5 A counts 5 A alone.
    run(&mut h, "place", json!({"symbol": "motor3", "at": [200.0, 120.0], "tag": "M91"}));
    for (from, to) in [("2", "U1"), ("4", "V1"), ("6", "W1")] {
        let (a, b) = (pin(&mut h, page, "Q90", from), pin(&mut h, page, "M91", to));
        wire(&mut h, &[a, b], None);
    }
    draws(&mut h, "M91", Some("5"));
    close(runs(&mut h, "-Q90").0, 11.0);
    lamps(&mut h, ["0.001", "0.001", "0.001"]);
    close(runs(&mut h, "-Q90").0, 5.001);
}

/// A breaker of one pole has one line: all its loads together, with no line named.
#[test]
fn a_breaker_of_one_pole_runs_all_its_loads() {
    let (_tmp, mut h) = demo(Deltas::default());
    crate::wires::volt_drop::all_supplies(&mut h);
    draws(&mut h, "K01", Some("2"));
    draws(&mut h, "H01", Some("0.3"));
    let (running, _, line, _) = runs(&mut h, "-Q03");
    close(running, 2.3);
    assert_eq!(line, None);
    let r: Value = source(&mut h, "-Q03");
    assert_eq!(r["at_least"], json!(false));
}
