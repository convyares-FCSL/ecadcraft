//! Checks say only what is so, on the demo: a device whose symbols are in no location, and a mounting plate as large as its
//! enclosure.

use serde_json::{Value, json};

use crate::canvas::mouse::Deltas;
use crate::wires::volt_drop::{demo, device, rows, run};

/// A symbol in no location box, on a page with no location, contradicts no location typed. One in a box of another does.
#[test]
fn a_location_is_not_called_unused_by_symbols_that_are_in_none() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    run(h, "projectprops", json!({"location": null}));
    let page: Value = run(h, "newpage", json!({"title": "Loose"}))["page"].clone();
    run(h, "openpage", json!({"page": page}));
    run(h, "place", json!({"symbol": "lamp", "at": [100.0, 100.0], "tag": "H95"}));
    let lamp = device(h, "H95");
    run(h, "setprop", json!({"device": lamp.hex(), "key": "location", "value": "+CP95"}));
    let said = |h: &mut _| rows(h, "location-unused").into_iter().filter(|r| r.contains("-H95")).collect::<Vec<_>>();
    assert!(said(h).is_empty(), "{:?}", said(h));
    run(h, "locationbox", json!({"location": "+CP96", "corners": [[80.0, 60.0], [130.0, 140.0]]}));
    let row = said(h);
    assert!(matches!(row.as_slice(), [r] if r.ends_with("none of its symbols is in +CP95 (all of them are in +CP96)")), "{row:?}");
}

/// A plate of 600 × 730 does not go into an enclosure 600 mm wide.
#[test]
fn a_mounting_plate_as_large_as_its_enclosure_is_a_row() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    run(h, "enclosure", json!({"location": "+CP1", "size": "600x800x250", "plate": "599x799"}));
    let said = |h: &mut _| rows(h, "plate-too-big").into_iter().filter(|r| r.contains("+CP1")).collect::<Vec<_>>();
    assert!(said(h).is_empty(), "{:?}", said(h));
    for (plate, shown) in [("600x730", "600 \u{d7} 730"), ("600x800", "600 \u{d7} 800")] {
        run(h, "enclosure", json!({"location": "+CP1", "plate": plate}));
        let row = said(h);
        assert!(
            matches!(row.as_slice(), [r] if *r == format!("+CP1's mounting plate {shown} is as large as the enclosure 600 \u{d7} 800")),
            "{row:?}"
        );
    }
}
