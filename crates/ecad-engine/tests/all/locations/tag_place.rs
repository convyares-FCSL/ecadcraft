//! The location and function in front of a symbol's tag: none where the box the symbol is in, or else its page, is
//! the same; where it differs, as the project shows each on its tags.

use ecad_electrical::devices::texts::TextOf;
use ecad_model::DeviceId;
use serde_json::json;

use crate::common::{H, id};

/// The tags drawn on the first page, from the left.
fn tags(h: &mut H) -> Vec<String> {
    let d = h.doc();
    let mut t: Vec<_> = ecad_engine::devices::draw::texts_on_page(&d, d.page_order()[0]).into_iter().filter(|t| t.of == TextOf::Tag).collect();
    t.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    t.into_iter().map(|t| t.value).collect()
}

fn show(h: &mut H, location: &str, function: &str) {
    h.run("setdefault", json!({"key": "tags.location", "value": location})).unwrap();
    h.run("setdefault", json!({"key": "tags.function", "value": function})).unwrap();
}

#[test]
fn a_tag_shows_a_place_only_where_its_box_or_page_says_another_and_as_the_project_asks() {
    let mut h = H::new(0x4e9_2801);
    let page = h.doc().page_order()[0];
    h.run("pageprops", json!({"page": page.hex(), "location": "+SITE+ROOM+CP1", "function": "=PLANT=PUMP"})).unwrap();
    // A box of another location, that says no function: the page still says the function there.
    h.run("locationbox", json!({"location": "+SITE+YARD", "corners": [[150, 0], [220, 100]], "proposal": "keep"})).unwrap();
    let mut coil = |x: i32, location: &str, function: &str| {
        let c: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": [x, 50]})).unwrap(), "device");
        h.run("setlocation", json!({"device": c.hex(), "value": location})).unwrap();
        h.run("setfunction", json!({"device": c.hex(), "value": function})).unwrap();
        c
    };
    coil(40, "+SITE+ROOM+CP1", "=PLANT=PUMP");
    coil(90, "+SITE+ROOM+CP2", "=PLANT=FAN");
    coil(170, "+SITE+YARD", "=PLANT=PUMP");
    let last = coil(205, "+SITE+ROOM+CP1", "=PLANT=PUMP");
    assert_eq!(tags(&mut h), ["-K01", "=PLANT=FAN+SITE+ROOM+CP2-K02", "-K03", "+SITE+ROOM+CP1-K04"], "the whole of each, unless the project says so");
    // A printed tag, with the last level alone, still names its device.
    show(&mut h, "local", "local");
    assert_eq!(tags(&mut h), ["-K01", "=FAN+CP2-K02", "-K03", "+CP1-K04"]);
    let v = h.run("setprop", json!({"device": "+CP1-K04", "key": "description", "value": "Pump"}));
    assert!(v.is_ok(), "{v:?}");
    assert_eq!(h.doc().devices()[&last].value("description").as_deref(), Some("Pump"));
    show(&mut h, "none", "full");
    assert_eq!(tags(&mut h), ["-K01", "=PLANT=FAN-K02", "-K03", "-K04"]);
    show(&mut h, "full", "none");
    assert_eq!(tags(&mut h), ["-K01", "+SITE+ROOM+CP2-K02", "-K03", "+SITE+ROOM+CP1-K04"]);
    // Renaming a level above redraws the page's tags.
    h.run("designationedit", json!({"aspect": "location", "code": "+SITE", "to": "+WORKS"})).unwrap();
    assert_eq!(tags(&mut h)[3], "+WORKS+ROOM+CP1-K04");
}
