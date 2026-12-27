//! A device's outline: a frame round what belongs to one device, which is no symbol of it.

use ecad_model::{AidId, DeviceId, Subject};
use serde_json::json;

use crate::common::{H, hex, id};

/// A coil `-K77` at (75, 95), its device.
fn coil(h: &mut H) -> DeviceId {
    id(&h.run("place", json!({"symbol": "coil", "at": [75, 95], "tag": "-K77"})).unwrap(), "device")
}

fn outline(h: &mut H, tag: &str) -> AidId {
    id(&h.run("deviceoutline", json!({"tag": tag, "corners": [[50, 60], [110, 130]]})).unwrap(), "aid")
}

fn labels(h: &mut H) -> Vec<String> {
    let page = h.first_page();
    ecad_electrical::locations::labels_on_page(&h.doc(), page).into_iter().map(|l| l.text).collect()
}

/// The texts drawn on the first page.
fn drawn(h: &mut H, text: &str) -> usize {
    let d = h.s.doc().unwrap();
    d.model.iter().filter(|e| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == text)).count()
}

/// The outline carries the device's tag and adds no symbol of it: the device keeps its one, and what stands inside keeps
/// its location.
#[test]
fn an_outline_is_the_devices_and_no_symbol_of_it() {
    let mut h = H::new(0x72f_d100);
    let c = coil(&mut h);
    let texts = drawn(&mut h, "-K77");
    let devices = h.doc().devices().len();
    let a = outline(&mut h, "-K77");
    assert_eq!(labels(&mut h), ["-K77"]);
    assert_eq!(drawn(&mut h, "-K77"), texts + 1, "its label is drawn");
    let doc = h.doc();
    assert_eq!(doc.devices().len(), devices);
    assert_eq!(doc.representations_of(Subject::Device(c)).count(), 1);
    assert_eq!(doc.outlines_of(c), [a]);
    let page = h.first_page();
    assert!(ecad_electrical::locations::boxes_on(&h.doc(), page).is_empty(), "nothing takes a location from it");
    let e = h.run("deviceoutline", json!({"tag": "-K99", "corners": [[50, 60], [110, 130]]})).unwrap_err().to_string();
    assert!(e.contains("There is no device -K99."), "{e}");
    h.check();
}

/// Its label follows the device's tag, on the page as drawn, and Properties gives it to another device.
#[test]
fn an_outline_follows_its_device() {
    let mut h = H::new(0x72f_d101);
    let c = coil(&mut h);
    let a = outline(&mut h, "-K77");
    h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": "-K80"})).unwrap();
    assert_eq!(labels(&mut h), ["-K80"]);
    assert_eq!((drawn(&mut h, "-K77"), drawn(&mut h, "-K80")), (0, 2), "the symbol's tag and the outline's label");
    let other: DeviceId = id(&h.run("place", json!({"symbol": "no", "at": [200, 95], "tag": "-K78"})).unwrap(), "device");
    h.run("setprop", json!({"aids": [a.hex()], "key": "device", "value": "-K78"})).unwrap();
    assert_eq!(labels(&mut h), ["-K78"]);
    assert_eq!((h.doc().outlines_of(c), h.doc().outlines_of(other)), (vec![], vec![a]));
    let e = h.run("setprop", json!({"aids": [a.hex()], "key": "location", "value": "+CP1"})).unwrap_err().to_string();
    assert!(e.contains("outline"), "{e}");
    // Made part of another device, it goes round that one.
    h.run("setprop", json!({"device": other.hex(), "key": "tag", "value": "-K80", "conflict": "merge"})).unwrap();
    assert_eq!(h.doc().outlines_of(c), [a]);
    assert_eq!(labels(&mut h), ["-K80"]);
    h.check();
}

/// A device deleted leaves its outline, labelled `?`, with a row in Checks; undo gives both back.
#[test]
fn an_outline_without_its_device_is_a_row_in_checks() {
    let mut h = H::new(0x72f_d102);
    let c = coil(&mut h);
    outline(&mut h, "-K77");
    let rows = |h: &mut H| ecad_engine::checks::all(&h.doc(), 1e-6).into_iter().filter(|x| x.kind.name() == "outline-alone").count();
    assert_eq!(rows(&mut h), 0);
    let rep = h.doc().representations_of(Subject::Device(c)).next().map(|(_, r)| r.items[0]).unwrap();
    let page = h.first_page();
    let handle = h.handle_of(page, rep);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert!(!h.doc().devices().contains_key(&c));
    assert_eq!((labels(&mut h), rows(&mut h)), (vec!["?".to_string()], 1));
    h.check();
    h.s.undo().unwrap();
    assert_eq!((labels(&mut h), rows(&mut h)), (vec!["-K77".to_string()], 0));
    h.check();
}

/// Deleting the frame deletes the outline and leaves the device.
#[test]
fn deleting_the_frame_leaves_the_device() {
    let mut h = H::new(0x72f_d103);
    let c = coil(&mut h);
    let v = h.run("deviceoutline", json!({"device": c.hex(), "corners": [[50, 60], [110, 130]]})).unwrap();
    let item: ecad_model::ItemId = id(&v, "item");
    let page = h.first_page();
    let handle = h.handle_of(page, item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert!(h.doc().outlines_of(c).is_empty());
    assert!(h.doc().devices().contains_key(&c));
    h.check();
}

/// The tool takes the device selected; with none it asks for one, by a click or by its tag.
#[test]
fn the_tool_takes_the_selected_device_or_asks() {
    let mut h = H::new(0x72f_d104);
    let k = hex(&h.run("place", json!({"symbol": "coil", "at": [75, 95], "tag": "-K77"})).unwrap(), "device");
    let c = DeviceId::parse(&k).unwrap();
    let rep = h.doc().representations_of(Subject::Device(c)).next().map(|(_, r)| r.items[0]).unwrap();
    let page = h.first_page();
    let handle = h.handle_of(page, rep);
    h.s.set_selection(vec![handle]);
    h.s.start("deviceoutline").unwrap();
    for typed in ["50,60", "110,130"] {
        h.s.cmdline(typed).unwrap();
    }
    assert!(!h.s.prompting());
    assert_eq!(h.doc().outlines_of(c).len(), 1);

    h.s.set_selection(vec![]);
    h.s.start("deviceoutline").unwrap();
    assert!(h.s.cmdline("-K99").is_err() || h.s.prompting());
    for typed in ["-K77", "40,50", "120,140"] {
        h.s.cmdline(typed).unwrap();
    }
    assert!(!h.s.prompting());
    assert_eq!(h.doc().outlines_of(c).len(), 2);
    assert_eq!(h.s.selection().len(), 1, "the outline is selected for Properties");
    h.check();
}
