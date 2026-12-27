//! A device's shape: how it is chosen and typed, what is refused, and the front a page draws of it.

use ecad_canvas::doc::EntityKind;
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::{DeviceId, DeviceShape, PageId};
use serde_json::{Value, json};

use super::forms::{Panel, panel};

fn set(t: &mut Panel, d: DeviceId, key: &str, value: Value) -> Result<Value, String> {
    let v = t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value}));
    t.h.check();
    v
}

fn shape(t: &mut Panel, d: DeviceId) -> Option<DeviceShape> {
    t.h.doc().devices()[&d].datasheet.shape.clone()
}

fn rows(t: &mut Panel, devices: &[DeviceId]) -> Vec<(String, String)> {
    let doc = t.h.doc();
    let of = devices.iter().copied().collect();
    let s = ecad_electrical::properties::device_section(&doc, &ecad_drawing_style::REGISTRY, None, &of, None);
    let keys = ["shape", "nose", "shoulder", "blocks"];
    s.rows.into_iter().filter(|r| keys.contains(&r.key.as_str())).map(|r| (r.key, r.value)).collect()
}

/// Its own lines and curves on `page`: closed outlines by their corners, straight lines, and circles.
fn drawn(t: &mut Panel, page: PageId, d: DeviceId) -> (Vec<usize>, usize, usize) {
    let doc = t.h.doc();
    let rep = ecad_electrical::panel::footprint_of(&doc, d).unwrap().rep;
    let parts = parts_on_page(&doc, page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Default::default(), None);
    let mine: Vec<PanelPart> = parts.into_iter().filter(|p| p.of == PanelObject::Footprint(rep)).collect();
    let outlines = mine.iter().filter_map(|p| match &p.kind {
        EntityKind::LwPolyline(o) if o.closed => Some(o.vertices.len()),
        _ => None,
    });
    let count = |is: fn(&EntityKind) -> bool| mine.iter().filter(|p| is(&p.kind)).count();
    (outlines.collect(), count(|k| matches!(k, EntityKind::Line(_))), count(|k| matches!(k, EntityKind::Circle(_))))
}

fn typed(key: &str, value: &str) -> (String, String) {
    (key.to_string(), value.to_string())
}

/// Each kind shows its own lengths; one a kind has not is refused, and so is what lies past the size.
#[test]
fn a_shape_is_chosen_and_its_lengths_typed() {
    let mut t = panel();
    let d = t.k[0];
    assert_eq!(rows(&mut t, &[d]), [typed("shape", "Plain box")]);
    assert!(set(&mut t, d, "nose", json!("45")).unwrap_err().contains("stepped"));
    set(&mut t, d, "shape", json!("Stepped")).unwrap();
    assert_eq!(rows(&mut t, &[d]), [typed("shape", "Stepped"), typed("nose", ""), typed("shoulder", "")]);
    set(&mut t, d, "nose", json!("45")).unwrap();
    set(&mut t, d, "shoulder", json!("44 mm")).unwrap();
    assert_eq!(rows(&mut t, &[d])[1..], [typed("nose", "45"), typed("shoulder", "44")]);
    let before = shape(&mut t, d);
    for (key, bad) in [("nose", "91"), ("shoulder", "76"), ("shoulder", "deep"), ("shape", "oval"), ("blocks", "45x45")] {
        assert!(set(&mut t, d, key, json!(bad)).is_err(), "{key} {bad}");
    }
    assert_eq!(set(&mut t, d, "shape", json!("stepped")).unwrap()["changed"], json!(false), "chosen again it keeps its lengths");
    assert_eq!(shape(&mut t, d), before);

    // A custom one starts as the parts it had.
    set(&mut t, d, "shape", json!("custom")).unwrap();
    assert_eq!(rows(&mut t, &[d])[1..], [typed("blocks", "45x90 at 0,0 depth 44; 45x45 at 0,22.5 depth 75")]);
    set(&mut t, d, "blocks", json!("45x60 at 0,0 depth 75;20x30 at 0,60")).unwrap();
    assert_eq!(rows(&mut t, &[d])[1..], [typed("blocks", "45x60 at 0,0 depth 75; 20x30 at 0,60")]);
    let nine = ["5x5"; 9].join("; ");
    for bad in ["45x60 at 1,0", "45x60 at 0,31", "45x60 depth 76", "45", nine.as_str()] {
        assert!(set(&mut t, d, "blocks", json!(bad)).is_err(), "{bad}");
    }
    set(&mut t, d, "shape", json!("box")).unwrap();
    assert_eq!(shape(&mut t, d), None);
    // With no size there is no shape to give.
    set(&mut t, d, "size", Value::Null).unwrap();
    assert!(rows(&mut t, &[d]).is_empty());
    assert!(set(&mut t, d, "shape", json!("round")).unwrap_err().contains("size"));
}

#[test]
fn several_devices_take_one_shape() {
    let mut t = panel();
    let both = [t.k[0], t.k[1]];
    let hex = both.map(|d| d.hex());
    for (key, value) in [("shape", "stepped"), ("nose", "45")] {
        t.h.run("setprop", json!({"devices": hex, "key": key, "value": value})).unwrap();
    }
    t.h.check();
    assert_eq!(rows(&mut t, &both), [typed("shape", "Stepped"), typed("nose", "45"), typed("shoulder", "")]);
    set(&mut t, both[0], "nose", json!("50")).unwrap();
    assert_eq!(rows(&mut t, &both)[1].1, "*varies*");
    set(&mut t, both[0], "shape", json!("round")).unwrap();
    assert_eq!(rows(&mut t, &both).len(), 1, "of two kinds only the kind is shown");
}

/// The front has the outline of its shape and a line at each step; the room it takes is the size's, whatever its shape.
#[test]
fn the_front_is_drawn_in_its_shape() {
    let mut t = panel();
    let d = t.k[0];
    let page = t.page;
    t.h.run("placefootprint", json!({"device": d.hex(), "page": page.hex(), "at": [200, 300]})).unwrap();
    t.h.run("pageprops", json!({"page": page.hex(), "device_detail": "on"})).unwrap();
    let area = |t: &mut Panel| {
        let doc = t.h.doc();
        ecad_electrical::panel::footprint_area(&doc, &ecad_electrical::panel::footprint_of(&doc, d).unwrap())
    };
    let room = area(&mut t);
    assert_eq!(drawn(&mut t, page, d), (vec![4], 0, 0), "a plain box");
    for (key, value) in [("shape", "stepped"), ("nose", "45")] {
        set(&mut t, d, key, json!(value)).unwrap();
    }
    assert_eq!(drawn(&mut t, page, d), (vec![4], 2, 0), "a line at each side of its raised middle");
    set(&mut t, d, "shape", json!("custom")).unwrap();
    set(&mut t, d, "blocks", json!("45x60; 20x30 at 0,60")).unwrap();
    assert_eq!(drawn(&mut t, page, d).0, [6], "an L");
    set(&mut t, d, "shape", json!("round")).unwrap();
    assert_eq!(drawn(&mut t, page, d), (vec![], 0, 1));
    assert_eq!(area(&mut t), room);
    // Its page may leave the lines out.
    set(&mut t, d, "shape", json!("stepped")).unwrap();
    set(&mut t, d, "nose", json!("45")).unwrap();
    t.h.run("pageprops", json!({"page": page.hex(), "device_detail": "off"})).unwrap();
    assert_eq!(drawn(&mut t, page, d).1, 0);
}
