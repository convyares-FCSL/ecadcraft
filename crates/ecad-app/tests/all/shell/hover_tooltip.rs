//! Which object the hover names: a connection point before the wire or the symbol it is on.

use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_model::Document;
use eframe::egui::{self, Event, Pos2};
use egui_kittest::Harness;
use serde_json::json;

fn harness() -> Harness<'static, App> {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    t.hover.delay = 0.0;
    let mut h = Harness::builder().with_context_setup(crate::common::context).with_size(egui::vec2(1920.0, 1200.0)).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        t,
    );
    h.run_steps(5);
    h
}

fn doc(h: &mut Harness<'static, App>) -> Document {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

fn screen(h: &Harness<'static, App>, x: f64, y: f64) -> Pos2 {
    h.state().cad.canvas.xf.expect("canvas laid out").to_screen(Vec2::new(x, y))
}

fn pointer_to(h: &mut Harness<'static, App>, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
}

fn ok(h: &mut Harness<'static, App>, line: &str) {
    let e = h.state_mut().submit_command(line);
    assert!(e.is_none(), "{line}: {e:?}");
    h.run_steps(2);
}

fn zoom_window(h: &mut Harness<'static, App>, p1: [f64; 2], p2: [f64; 2]) {
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": p1, "p2": p2})).unwrap();
    h.run_steps(3);
}

fn first_hover_line(h: &Harness<'static, App>) -> Option<String> {
    h.state().hover_lines().and_then(|l| l.first().map(|x| x.text.clone()))
}

/// Rectangle with connection points "1" (40,10, wired) and "2" (0,10, free); a coil rotated 90 at 100,0
/// (A1 95,0 wired; A2 105,0 free); a mirrored coil at 100,60; a wire from 1 to A1.
fn scene(h: &mut Harness<'static, App>) -> Vec<(String, f64, f64)> {
    ok(h, "line 0,0 40,0 40,20 0,20 c");
    let model: Vec<_> = h.state().cad.session.doc().unwrap().model.iter().cloned().collect();
    let hs: Vec<String> = model.iter().filter(|e| e.common.layer != ecad_electrical::pages::frames::LAYER).map(|e| e.handle.hex()).collect();
    ok(h, &format!("convertcomponent {}", json!({ "handles": hs })));
    let edge = |x: f64| {
        model
            .iter()
            .find(|e| {
                e.common.layer != ecad_electrical::pages::frames::LAYER
                    && matches!(&e.kind, ecad_canvas::doc::EntityKind::Line(l) if l.a.x == x && l.b.x == x)
            })
            .map(|e| e.handle.hex())
            .unwrap()
    };
    ok(h, &format!("addconnectionpoint {}", json!({"handle": edge(40.0), "at": [40, 10], "label": "1"})));
    ok(h, &format!("addconnectionpoint {}", json!({"handle": edge(0.0), "at": [0, 10], "label": "2"})));
    ok(h, r#"place {"at":[100,0],"rotation":90}"#);
    ok(h, r#"place {"at":[100,60],"mirror":true}"#);
    ok(h, r#"wire {"points":[[40,10],[70,10],[70,0],[95,0]]}"#);
    let d = doc(h);
    let page = d.page_order()[0];
    ecad_model::connectivity::derive::connection_point_positions(&d, page)
        .into_iter()
        .map(|(t, _, p)| (d.connection_points()[&t].label.as_ref().map(ToString::to_string).unwrap_or_default(), p.x, p.y))
        .collect()
}

/// Hover priority: a terminal ring wins over the wire ending on it and the symbol around it, for
/// drawn and symbol terminals, wired and free, on the rotated and the mirrored coil, at three
/// zooms; the wire and the component still show away from the terminals.
#[test]
fn a_connection_point_wins_the_hover_at_every_zoom_on_rotated_and_mirrored_coils() {
    let mut h = harness();
    // Numbered as wires are drawn (new projects leave it off).
    crate::canvas::mouse::ok(&mut h, r#"setdefault {"key":"wiring.number_auto","value":"yes"}"#);
    let terms = scene(&mut h);
    assert_eq!(terms.len(), 6, "{terms:?}");
    h.state_mut().cad.session.set_selection(Vec::new());
    let mut wrong = Vec::new();
    for (zoom, p1, p2) in [("near", [-10.0, -20.0], [130.0, 80.0]), ("far", [-400.0, -300.0], [500.0, 400.0]), ("deep", [90.0, -5.0], [100.0, 5.0])] {
        zoom_window(&mut h, p1, p2);
        for (label, x, y) in &terms {
            let at = screen(&h, *x, *y);
            if !h.state().cad.canvas.rect.unwrap().shrink(20.0).contains(at) {
                continue;
            }
            for off in [egui::vec2(0.0, 0.0), egui::vec2(3.0, -2.0)] {
                pointer_to(&mut h, at + off);
                let got = first_hover_line(&h).unwrap_or_default();
                // Far out, several terminals fall inside one aperture: any terminal is right.
                let good = if zoom == "far" { got.starts_with("Connection point ") } else { got == format!("Connection point {label}") };
                if !good {
                    wrong.push(format!("{zoom}: {label} at {x},{y} +{off:?}: {got:?}"));
                }
            }
        }
    }
    // Away from terminals the wire and the component still answer.
    zoom_window(&mut h, [-10.0, -20.0], [130.0, 80.0]);
    let on_wire = screen(&h, 55.0, 10.0);
    pointer_to(&mut h, on_wire);
    let wire = first_hover_line(&h).unwrap_or_default();
    let on_rect = screen(&h, 20.0, 20.0);
    pointer_to(&mut h, on_rect);
    let rect = first_hover_line(&h).unwrap_or_default();
    assert!(wrong.is_empty(), "terminal hovers wrong:\n{}", wrong.join("\n"));
    assert_eq!(wire, "Wire 01", "a wire is named by its number");
    assert_eq!(rect, "Device (no tag)");
}
