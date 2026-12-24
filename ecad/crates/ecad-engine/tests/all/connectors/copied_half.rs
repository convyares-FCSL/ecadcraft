//! One half of a connector copied: the copy is a connector whose other half is on no page, and each pin is one net with
//! its undrawn mate, as kept and as built fresh, whichever of the two has the lower ID.

use ecad_model::DeviceId;
use ecad_model::connectivity::Connectivity;
use serde_json::json;

use crate::common::{H, id};

#[test]
fn a_copied_half_is_joined_to_its_undrawn_mate() {
    let mut h = H::new(2721);
    let v = h.run("place", json!({"symbol": "pins", "tag": "X90", "pin": "1", "at": [100.0, 200.0]})).unwrap();
    let x: DeviceId = id(&v, "device");
    h.run("place", json!({"symbol": "pinp", "device": x.hex(), "pin": "1", "at": [200.0, 200.0]})).unwrap();
    let page = h.first_page();
    let handles = h.rep_handles(page, x);
    let socket = &handles[..handles.len() / 2];
    // The IDs are random: enough copies for the mate to come first and second.
    let (mut before, mut after) = (0, 0);
    for i in 0..12 {
        h.run("copy", json!({"handles": socket, "delta": [20 * (i % 6), -30 * (1 + i / 6)]})).unwrap();
        let d = h.doc();
        let fresh = Connectivity::build(&d);
        for c in d.devices().keys() {
            let pins: Vec<_> = d.connection_points_of(*c).map(|(t, _)| t).collect();
            let [a, b] = pins[..] else { panic!("a pin and its mate: {pins:?}") };
            let kept = d.connectivity();
            assert_eq!(kept.net_of_connection_point(a), kept.net_of_connection_point(b), "kept");
            assert_eq!(fresh.net_of_connection_point(a), fresh.net_of_connection_point(b), "built fresh");
            match d.representations_showing(a.min(b)).count() {
                0 => before += 1,
                _ => after += 1,
            }
        }
    }
    assert!(before > 0 && after > 0, "both orders were tried: {before} {after}");
}
