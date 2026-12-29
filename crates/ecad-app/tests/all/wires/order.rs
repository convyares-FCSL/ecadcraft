//! Wire order in the window: the ribbon's Wire order and Turn, and the list in a wire's Properties. A circuit breaker
//! feeds three coils over one line, on a page of its own beside the demo project's.

use eframe::egui::{self, Key};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::canvas::mouse::{Deltas, head, screen};
use crate::common::{click, drag};
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::on_tab;
use crate::wires::rating::H;
use crate::wires::volt_drop::{demo, run};

/// The circuit breaker's line and the three coils' T's on it, the page shown close by.
pub(crate) fn run_of_four(deltas: &Deltas) -> (tempfile::TempDir, H, Vec<ecad_model::RouteId>) {
    let (tmp, mut h) = demo(deltas.clone());
    run(&mut h, "newpage", json!({}));
    run(&mut h, "place", json!({"symbol": "mcb1", "at": [80, 240], "tag": "-Q91"}));
    for (n, x) in [(1, 120), (2, 160), (3, 200)] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, 170], "tag": format!("-K9{n}")}));
    }
    let line = |h: &mut H, points: serde_json::Value| -> ecad_model::RouteId {
        serde_json::from_value(run(h, "wire", json!({"points": points}))["route"].clone()).unwrap()
    };
    line(&mut h, json!([[80, 235], [80, 210], [200, 210], [200, 175]]));
    let tees = [120, 160].map(|x| line(&mut h, json!([[x, 175], [x, 210]])));
    run(&mut h, "zoom", json!({"mode": "window", "p1": [60, 160], "p2": [230, 250]}));
    h.run_steps(3);
    (tmp, h, tees.to_vec())
}

/// The run as the breaker's net has it, by tag; a branch as `-Q91>-K93`.
fn order(h: &mut H) -> String {
    let d = doc(h);
    let q = d.components_tagged("-Q91")[0];
    let net = d.connection_points_of(q).flat_map(|(t, _)| d.ends_at(t)).map(|(w, _)| d.wires()[&w].net).next().unwrap();
    let run = ecad_electrical::wires::commands::order::WireRun::of(&d, net);
    let tag = |t| run.points.iter().find(|p| p.connection_point == t).unwrap().label.split(':').next().unwrap();
    let before = std::iter::once(None).chain(run.points.iter().map(|p| Some(p.connection_point)));
    let words = run.points.iter().zip(before).map(|(p, before)| match p.from.filter(|f| Some(*f) != before) {
        Some(from) => format!("{}>{}", tag(from), tag(p.connection_point)),
        None => tag(p.connection_point).to_string(),
    });
    words.collect::<Vec<_>>().join(" ")
}

/// A click on the line shows the list; a device dragged up by its grip, or moved with the arrow keys, is wired there in
/// one step; Automatic puts the lines' order back.
#[test]
fn the_list_in_properties_is_dragged_and_moved_with_the_arrows() {
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = run_of_four(&deltas);
    assert_eq!(order(&mut h), "-Q91 -K91 -Q91>-K93 -K92");
    let at = screen(&h, 100.0, 210.0);
    click(&mut h, at);
    h.run_steps(4);
    h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
    h.run_steps(6);
    let grip = |h: &H, tag: &str| h.get_by_label_contains(&format!("Move {tag}")).rect();
    let before = head(&mut h);
    let (from, over) = (grip(&h, "-K93"), grip(&h, "-K91"));
    drag(&mut h, from.center(), over.center() - egui::vec2(0.0, 6.0));
    h.run_steps(4);
    assert_eq!(order(&mut h), "-Q91 -K93 -K91 -Q91>-K92");
    assert_eq!(head(&mut h), before + 1, "one step");
    let _ = take(&h, &deltas, "wire-order-properties.png");
    h.get_by_label_contains("Move -K93").focus();
    h.run_steps(3);
    h.key_press(Key::ArrowDown);
    h.run_steps(4);
    assert_eq!(order(&mut h), "-Q91 -K91 -K93 -Q91>-K92");
    h.key_press(Key::ArrowDown);
    h.run_steps(4);
    assert_eq!(order(&mut h), "-Q91 -K91 -Q91>-K92 -K93", "the grip keeps the focus");
    assert_eq!(head(&mut h), before + 3);
    h.get_by_label("Automatic").click();
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 4, "a chosen order that is the lines' own is still chosen until then");
}

/// The ribbon: Wire order puts the numbers on the page and takes them off, and records nothing; Turn asks for a T and
/// each click on it wires it another way.
#[test]
fn the_ribbon_shows_the_order_and_turns_a_tee() {
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = run_of_four(&deltas);
    let shown = |h: &mut H| run(h, "showwireorder", json!({"on": true}))["changed"] == json!(false);
    let before = head(&mut h);
    on_tab(&mut h, ecad_app::shell::Tab::Wire, "Wire order");
    h.run_steps(4);
    assert!(shown(&mut h), "the button turned it on");
    let _ = take(&h, &deltas, "wire-order-on.png");
    on_tab(&mut h, ecad_app::shell::Tab::Wire, "Wire order");
    h.run_steps(4);
    assert!(!shown(&mut h), "and off");
    assert_eq!(head(&mut h), before, "a view");
    on_tab(&mut h, ecad_app::shell::Tab::Wire, "Turn");
    h.run_steps(3);
    let mut seen = vec![order(&mut h)];
    for _ in 0..3 {
        let at = screen(&h, 120.0, 210.0);
        click(&mut h, at);
        h.run_steps(4);
        seen.push(order(&mut h));
    }
    assert_eq!(head(&mut h), before + 3, "a step each");
    let ways: std::collections::BTreeSet<&String> = seen.iter().collect();
    assert_eq!((ways.len(), &seen[0]), (3, &seen[3]), "{seen:?}");
    h.key_press(Key::Escape);
}

/// The ribbon's Dot / Angle changes how the project draws its T's, one step each way, and stands pressed while they are
/// angles.
#[test]
fn dot_angle_on_the_ribbon_changes_the_project() {
    use ecad_electrical::defaults::wires::{TeeForm, tee_form};
    let deltas = Deltas::default();
    let (_tmp, mut h, _) = run_of_four(&deltas);
    run(&mut h, "zoom", json!({"mode": "window", "p1": [105, 200], "p2": [175, 220]}));
    h.run_steps(3);
    let before = head(&mut h);
    let _ = take(&h, &deltas, "tee-dot.png");
    for (n, form, on) in [(1, TeeForm::Angle, true), (2, TeeForm::Dot, false)] {
        on_tab(&mut h, ecad_app::shell::Tab::Wire, "Dot / Angle");
        h.run_steps(4);
        assert_eq!((tee_form(&doc(&mut h)), head(&mut h)), (form, before + n));
        assert_eq!(h.state().toggle_view().tee_angle, on);
        if on {
            let _ = take(&h, &deltas, "tee-angle.png");
        }
    }
}
