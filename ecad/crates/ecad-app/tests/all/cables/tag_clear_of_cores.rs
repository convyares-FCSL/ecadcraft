//! A slash's texts keep clear of its cores (docs/user/cables.md, "Make a cable with a slash"): the cable's tag, type and
//! length are drawn over no core's line and no core's number, however close to the last core the slash ends.

use ecad_electrical::cables::layout::{Part, Role, Shape, cable_on_page};
use ecad_model::CableId;
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"))
}

/// Left, bottom, right and top of a text part.
fn text_box(p: &Part, height: f64) -> Option<(f64, f64, f64, f64)> {
    match &p.shape {
        Shape::Text { at, value, .. } => Some((at.x, at.y, at.x + ecad_engine::cables::draw::font_width(value) * height, at.y + height)),
        _ => None,
    }
}

#[test]
fn the_tag_and_type_at_a_slash_are_drawn_over_no_core_and_no_number() {
    let (_tmp, mut h, _) = demo("cable-tag-clear");
    let look = &ecad_engine::styles::draw::LOOK;
    // The slash drawn upwards, and leaning to the right as it goes down; each ends close to its last core.
    for (i, (from, to)) in [([140.0, 98.8], [141.0, 111.2]), ([140.0, 111.2], [141.0, 98.8])].into_iter().enumerate() {
        run(&mut h, "newpage", json!({"title": "Cables"}));
        for c in 0..3 {
            let y = 100.0 + 5.0 * f64::from(c);
            run(&mut h, "wire", json!({"points": [[120.0, y], [180.0, y]]}));
        }
        let made = run(&mut h, "cableslash", json!({"from": from, "to": to, "tag": format!("-W{}", 80 + i)}));
        let id = made["cable"].as_str().unwrap();
        let k = CableId(u128::from_str_radix(id.rsplit('-').next().unwrap(), 16).unwrap());
        run(&mut h, "cableedit", json!({"cable": k.hex(), "set": {"cable_type": "H07RN-F 3G1.5", "length": "3"}}));
        let d = doc(&mut h);
        let page = *d.page_order().last().unwrap();
        let height = ecad_electrical::cables::words::label_height(&d, look);
        let parts = cable_on_page(&d, page, k, false, 1e-6, &ecad_engine::cables::draw::font_width, look).parts;
        let boxes = |r: Role| parts.iter().filter(|p| p.role == r).filter_map(|p| text_box(p, height)).collect::<Vec<_>>();
        let (tags, numbers) = (boxes(Role::TagAtSlash), boxes(Role::CoreAtSlash));
        assert_eq!((tags.len(), numbers.len()), (3, 3), "tag, type and length; three core numbers");
        for t in &tags {
            assert!(!numbers.iter().any(|n| t.0 < n.2 && n.0 < t.2 && t.1 < n.3 && n.1 < t.3), "{t:?} over a number: {numbers:?}");
            assert!(![100.0, 105.0, 110.0].iter().any(|y| t.1 < *y && *y < t.3), "{t:?} over a core's line");
        }
    }
}
