//! "Panels ▸ Manage" in `docs/user/panel-layout.md`: every location is listed, and no words of the picture run over others.

use crate::shell::on_the_demo::{H, demo};
use ecad_app::shell::{Tab, Workspace};
use eframe::egui::{Rect, Shape};
use serde_json::json;

fn run(h: &mut H, cmd: &str, params: serde_json::Value) {
    h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
}

/// Where each of the words drawn that hold `part` stands.
fn drawn(h: &H, part: &str) -> Vec<Rect> {
    let all = h.output().shapes.iter().filter_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text().contains(part) => Some(t.visual_bounding_rect()),
        _ => None,
    });
    all.collect()
}

fn overview(h: &mut H) {
    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
}

#[test]
fn every_location_is_listed_on_one_page() {
    let (_tmp, mut h, _) = demo("overview-rows");
    overview(&mut h);
    let codes: Vec<String> = ecad_electrical::locations::designations::entries(
        &crate::canvas::mouse::doc(&mut h),
        ecad_electrical::locations::designations::Aspect::Location,
    )
    .into_iter()
    .map(|l| l.designation)
    .collect();
    assert!(codes.len() > 1);
    for c in &codes {
        assert!(!drawn(&h, c).is_empty(), "{c} is on the list's first page: {codes:?}");
    }
}

#[test]
fn a_narrow_sides_title_stands_clear_of_the_words_beside_it() {
    let (_tmp, mut h, _) = demo("overview-side");
    run(&mut h, "cutout", json!({"location": "+CP1", "face": "right-outside", "at": [60, 100], "size": "22.5"}));
    overview(&mut h);
    let sides = drawn(&h, "Right side (outside) \u{b7} ");
    assert_eq!(sides.len(), 1, "the side with a hole in it is drawn");
    let mut beside = drawn(&h, "Every device of this location");
    beside.extend(drawn(&h, "To place \u{b7} "));
    assert!(!beside.is_empty());
    for b in beside {
        assert!(!b.intersects(sides[0]) && b.left() > sides[0].right(), "{b:?} over {:?}", sides[0]);
    }
}
