//! Two connectors that each draw one half made one (docs/user/connectors.md).

use ecad_electrical::symbols::Side;
use ecad_model::{DeviceId, Subject};
use serde_json::{Value, json};

use crate::common::{H, id};

/// A connector drawing `halves` alone as `tag`, a row of four pins at `x`.
fn half(h: &mut H, halves: &str, tag: &str, x: f64) -> DeviceId {
    let c: DeviceId = id(&h.run("connector", json!({"halves": halves, "pins": 4, "layout": "row", "at": [x, 50]})).unwrap(), "device");
    h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": tag})).unwrap();
    c
}

fn merge(h: &mut H, from: DeviceId, into: &str) -> Result<Value, String> {
    h.run("setprop", json!({"device": from.hex(), "key": "tag", "value": into, "conflict": "merge"}))
}

#[test]
fn a_socket_and_a_plug_drawn_as_two_connectors_merge_into_one_that_mates() {
    let mut h = H::new(1601);
    let socket = half(&mut h, "socket", "-X10", 50.0);
    let plug = half(&mut h, "plug", "-X11", 150.0);
    h.run("setlocation", json!({"device": "-X10", "value": "+CP1"})).unwrap();
    h.run("setlocation", json!({"device": "-X11", "value": "+FIELD"})).unwrap();
    h.run("setprop", json!({"device": plug.hex(), "key": "half.p.manufacturer_part_no", "value": "PLUG-4"})).unwrap();
    merge(&mut h, plug, "-X10").unwrap();

    let d = h.doc();
    assert!(!d.devices().contains_key(&plug));
    assert_eq!(d.representations_of(Subject::Device(socket)).count(), 2, "one connector, both halves drawn");
    let drawn = ecad_electrical::connectors::drawn(&d, socket);
    for pin in ["1", "2", "3", "4"] {
        let (s, p) = (&drawn.socket[pin], &drawn.plug[pin]);
        assert_eq!((s.len(), p.len()), (1, 1), "pin {pin} once on each half");
        let net = |t| d.connectivity().net_of_connection_point(t);
        assert!(net(s[0]).is_some() && net(s[0]) == net(p[0]), "pin {pin} mates");
    }
    let at = |side| ecad_electrical::locations::half_location(&d, socket, side).value;
    assert_eq!((at(Side::Socket).as_deref(), at(Side::Plug).as_deref()), (Some("+CP1"), Some("+FIELD")));
    assert_eq!(ecad_electrical::connectors::half_prop(&d, socket, Side::Plug, "manufacturer_part_no").as_deref(), Some("PLUG-4"));

    // Another socket has nowhere to go.
    let other = half(&mut h, "socket", "-X12", 250.0);
    let e = merge(&mut h, other, "-X10").unwrap_err();
    assert!(e.contains("-X10 and -X12 both draw pin 1 of the socket half"), "{e}");
}
