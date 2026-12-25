//! The projection: a front view maps the plate's x and y to the sheet in order and to scale, and an outline
//! stays on the sheet.

use ecad_solidcraft_plugin::layout::Block;
use ecad_solidcraft_plugin::projection::{ViewFrame, fitting_scale, scale_of};
use serde_json::json;

const SHEET: [f64; 2] = [420.0, 297.0];

/// A front view at 1:5 whose drawn extents start at the model origin and land at (50, 70) on the sheet.
fn front() -> ViewFrame {
    ViewFrame::from_inspect(&json!({
        "direction": {"direction": [0.0, 1.0, 0.0], "x": [1.0, 0.0, 0.0], "y": [0.0, 0.0, 1.0]},
        "extents": {"min": [0.0, 0.0], "max": [500.0, 700.0]},
        "boundary_mm": {"min": [50.0, 70.0], "max": [150.0, 210.0]},
        "settings": {"scale": {"value": "1:5"}}
    }))
    .unwrap()
}

fn block(x0: f64, z0: f64, w: f64, h: f64) -> Block {
    Block { name: "d".into(), min: [x0, -75.0, z0], max: [x0 + w, 0.0, z0 + h] }
}

#[test]
fn outlines_keep_order_and_spacing_and_lie_inside_the_plate() {
    let f = front();
    let plate = f.outline(&Block { name: "p".into(), min: [0.0, 0.0, 0.0], max: [500.0, 2.0, 700.0] }, SHEET).unwrap();
    let a = f.outline(&block(100.0, 300.0, 40.0, 80.0), SHEET).unwrap();
    let b = f.outline(&block(200.0, 300.0, 40.0, 80.0), SHEET).unwrap();
    for p in a.iter().chain(&b) {
        assert!(p[0] > plate[0][0] && p[0] < plate[2][0] && p[1] > plate[0][1] && p[1] < plate[2][1], "inside the plate");
    }
    assert!(b[0][0] > a[0][0], "left to right as on the plate");
    assert!((b[0][0] - a[0][0] - 100.0 * 0.2).abs() < 1e-9, "the spacing shrinks by the scale");
    assert!(a[2][1] > a[0][1], "up on the plate is up on the sheet");
}

#[test]
fn an_outline_is_clipped_to_the_sheet_and_a_box_off_it_has_none() {
    let f = front();
    let partly = f.outline(&block(-400.0, 0.0, 600.0, 100.0), SHEET).unwrap();
    assert!(partly.iter().all(|p| p[0] >= 0.0 && p[1] >= 0.0));
    assert!(f.outline(&block(5000.0, 0.0, 10.0, 10.0), SHEET).is_none());
}

#[test]
fn the_view_scale_comes_from_the_boundary_when_the_reply_has_no_text() {
    let f = ViewFrame::from_inspect(&json!({
        "direction": {"x": [1.0, 0.0, 0.0], "y": [0.0, 0.0, 1.0]},
        "extents": {"min": [0.0, 0.0], "max": [500.0, 700.0]},
        "boundary_mm": {"min": [50.0, 70.0], "max": [150.0, 210.0]}
    }))
    .unwrap();
    assert_eq!(f, front());
}

#[test]
fn the_fitting_scale_is_the_largest_that_fits() {
    let (text, s) = fitting_scale([530.0, 730.0], [180.0, 267.0]);
    assert!(530.0 * s <= 180.0 && 730.0 * s <= 267.0, "it fits");
    assert_eq!(scale_of(&text), Some(s), "its text and its factor agree");
    let (_, bigger) = fitting_scale([530.0, 730.0], [600.0, 800.0]);
    assert!(bigger > s, "more room gives a larger scale");
    assert_eq!(scale_of("five"), None);
}

/// SolidCraft gives a turned view's extents turned and its axes not: at 90 degrees the plate's x runs up the sheet and its
/// height runs to the left.
#[test]
fn a_view_turned_on_the_sheet_turns_its_outlines() {
    let f = ViewFrame::from_inspect(&json!({
        "direction": {"x": [1.0, 0.0, 0.0], "y": [0.0, 0.0, 1.0]},
        "rotation": 90.0,
        "extents": {"min": [-700.0, 0.0], "max": [0.0, 500.0]},
        "boundary_mm": {"min": [50.0, 70.0], "max": [190.0, 170.0]},
        "settings": {"scale": {"value": "1:5"}}
    }))
    .unwrap();
    let low = f.outline(&block(100.0, 100.0, 40.0, 80.0), SHEET).unwrap();
    let right = f.outline(&block(200.0, 100.0, 40.0, 80.0), SHEET).unwrap();
    let up = f.outline(&block(100.0, 300.0, 40.0, 80.0), SHEET).unwrap();
    assert!((right[0][1] - low[0][1] - 100.0 * 0.2).abs() < 1e-6 && (right[0][0] - low[0][0]).abs() < 1e-6, "{low:?} {right:?}");
    assert!((low[0][0] - up[0][0] - 200.0 * 0.2).abs() < 1e-6, "{low:?} {up:?}");
    assert!(low[2][1] - low[0][1] < low[2][0] - low[0][0], "a tall device lies on its side: {low:?}");
}
