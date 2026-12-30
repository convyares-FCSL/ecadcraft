//! The location and function of a symbol: not printed where the box the symbol is in, or else its page, says the same.
//! Where they differ they stand on their own line, or in front of the tag where the project prints the full tag.

use ecad_electrical::devices::texts::TextOf;
use ecad_model::DeviceId;
use serde_json::json;

use crate::common::{H, id};

/// The texts `of` one kind drawn on the first page, from the left.
fn texts(h: &mut H, of: TextOf) -> Vec<String> {
    let d = h.doc();
    let mut t: Vec<_> = ecad_engine::devices::draw::texts_on_page(&d, d.page_order()[0]).into_iter().filter(|t| t.of == of).collect();
    t.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
    t.into_iter().map(|t| t.value).collect()
}

fn tags(h: &mut H) -> Vec<String> {
    texts(h, TextOf::Tag)
}

fn show(h: &mut H, location: &str, function: &str) {
    h.run("setdefault", json!({"key": "text.device_location.show", "value": location})).unwrap();
    h.run("setdefault", json!({"key": "text.function.show", "value": function})).unwrap();
}

#[test]
fn a_symbol_shows_a_place_only_where_its_box_or_page_says_another_and_as_the_project_asks() {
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
    assert_eq!(tags(&mut h), ["-K01", "-K02", "-K03", "-K04"]);
    assert_eq!(texts(&mut h, TextOf::LocationAndFunction), ["+SITE+ROOM+CP2 =PLANT=FAN", "+SITE+ROOM+CP1"], "the whole of each");
    show(&mut h, "no", "yes");
    assert_eq!(texts(&mut h, TextOf::LocationAndFunction), ["=PLANT=PUMP", "=PLANT=FAN", "=PLANT=PUMP", "=PLANT=PUMP"]);
    show(&mut h, "differs", "differs");
    h.run("setdefault", json!({"key": "text.tag.form", "value": "full"})).unwrap();
    assert_eq!(tags(&mut h), ["-K01", "=PLANT=FAN+SITE+ROOM+CP2-K02", "-K03", "+SITE+ROOM+CP1-K04"]);
    assert!(texts(&mut h, TextOf::LocationAndFunction).is_empty(), "in the tag, so not said twice");
    // A printed full tag names its device.
    let v = h.run("setprop", json!({"device": "+SITE+ROOM+CP1-K04", "key": "description", "value": "Pump"}));
    assert!(v.is_ok(), "{v:?}");
    assert_eq!(h.doc().devices()[&last].value("description").as_deref(), Some("Pump"));
    show(&mut h, "no", "differs");
    assert_eq!(tags(&mut h), ["-K01", "=PLANT=FAN-K02", "-K03", "-K04"]);
    show(&mut h, "differs", "no");
    assert_eq!(tags(&mut h), ["-K01", "+SITE+ROOM+CP2-K02", "-K03", "+SITE+ROOM+CP1-K04"]);
    // Renaming a level above redraws the page's tags.
    h.run("designationedit", json!({"aspect": "location", "tag": "+SITE", "to": "+WORKS"})).unwrap();
    assert_eq!(tags(&mut h)[3], "+WORKS+ROOM+CP1-K04");
}
