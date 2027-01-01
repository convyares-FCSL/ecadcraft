//! What follows an edit: the rows of the panels and of the cover that it may change are made again and no others, and the kept
//! Checks list says what one made afresh says. Counted, never timed.

use crate::common::{H, id};
use ecad_electrical::dev::{Counted, counted};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Anchor, Axis, Face, ItemPoint};
use ecad_model::{Op, PageId, PanelItem, PanelItemId, PanelItemKind};
use serde_json::json;

const COUNTED: [Counted; 3] = [Counted::Housed, Counted::PanelRows, Counted::CoverWire];

/// A cover, and `enclosures` enclosures, each with a rail and two devices in it, of which one is on the rail, and a red wire for each.
struct Panels {
    h: H,
    /// The devices on a rail, one for each enclosure.
    placed: Vec<String>,
    layouts: Vec<PageId>,
}

fn location(i: usize) -> String {
    format!("+CP{}", i + 1)
}

/// Run `command`, without the checks of the project after each.
fn made(h: &mut H, command: &str, params: serde_json::Value) -> serde_json::Value {
    h.s.execute(command, &params).unwrap_or_else(|e| panic!("{command}: {e}"))
}

/// Two terminals at `x` with a wire of `colour` between them.
fn wire(h: &mut H, x: f64, colour: &str) {
    let had = h.doc();
    for y in [400.0, 420.0] {
        made(h, "place", json!({"symbol": "terminal_block", "at": [x, y]}));
    }
    made(h, "wire", json!({"points": [[x, 400.0], [x, 420.0]]}));
    let new = h.doc().wires().keys().copied().find(|w| !had.wires().contains_key(w)).expect("a wire");
    made(h, "setprop", json!({"wire": new.hex(), "key": "colours", "value": colour}));
}

fn panels(enclosures: usize) -> Panels {
    let mut h = H::new(0x41_7200 + enclosures as u64);
    let drawn = h.first_page();
    made(&mut h, "newpage", json!({"generated": "cover"}));
    let (mut placed, mut layouts) = (Vec::new(), Vec::new());
    for i in 0..enclosures {
        h.activate(drawn);
        let (at, y) = (location(i), 20.0 + 30.0 * i as f64);
        let devices: Vec<String> =
            [20.0, 60.0].map(|x| made(&mut h, "place", json!({"symbol": "coil", "at": [x, y]}))["device"].as_str().unwrap().to_string()).into();
        for d in &devices {
            for (key, value) in [("location", at.as_str()), ("size", "45x90x75"), ("mounting", "rail")] {
                made(&mut h, "setprop", json!({"device": d, "key": key, "value": value}));
            }
        }
        wire(&mut h, 200.0 + 20.0 * i as f64, "RD");
        let page = made(&mut h, "newpage", json!({"location": at}));
        let rail = made(&mut h, "rail", json!({"location": at, "from": [20, 600], "length": 300}))["item"].clone();
        made(&mut h, "placefootprint", json!({"device": devices[0], "page": page["page"], "at": [100, 600], "rail": rail}));
        placed.push(devices[0].clone());
        layouts.push(id(&page, "page"));
    }
    h.activate(drawn);
    h.cfg(|p| _ = p.checks().rows().count());
    Panels { h, placed, layouts }
}

impl Panels {
    /// Run `command`, and give what was gone through to bring the Checks list up to date with it.
    fn followed(&mut self, command: &str, params: serde_json::Value) -> [u64; 3] {
        let before = COUNTED.map(counted);
        self.h.s.execute(command, &params).unwrap();
        self.h.cfg(|p| _ = p.checks().rows().count());
        let now = COUNTED.map(counted);
        std::array::from_fn(|i| now[i] - before[i])
    }
}

/// What each edit goes through, by name, with that many enclosures.
fn read_by_each(enclosures: usize) -> Vec<(&'static str, [u64; 3])> {
    let mut p = panels(enclosures);
    let device = p.placed[0].clone();
    let steps = [
        ("a value changed", "setprop", json!({"device": device, "key": "heat_loss", "value": "12"})),
        ("a description changed", "setprop", json!({"device": device, "key": "description", "value": "Pump"})),
        ("one undone", "u", json!({})),
        ("a symbol drawn already placed", "place", json!({"symbol": "coil", "at": [300, 20]})),
        ("a PLC card placed", "place", json!({"symbol": "chai", "at": [350, 200]})),
        ("a device gone to another enclosure", "setprop", json!({"device": device, "key": "location", "value": "+CP2"})),
    ];
    steps.into_iter().map(|(name, command, params)| (name, p.followed(command, params))).collect()
}

#[test]
fn an_edit_makes_the_panel_rows_of_the_enclosures_it_reaches_alone() {
    let (few, many) = (read_by_each(2), read_by_each(6));
    println!("{few:?}\n{many:?}");
    for ((name, few), (_, many)) in few.into_iter().zip(many) {
        let ([housed, rows, wires], [housed_of_many, rows_of_many, wires_of_many]) = (few, many);
        assert_eq!((housed, housed_of_many), (0, 0), "{name}: no device is looked up for the enclosure it is in");
        assert_eq!(rows, rows_of_many, "{name}: as many enclosures, however many there are");
        assert!(rows <= 2, "{name}: {rows} enclosures");
        // A symbol of a new kind is one more in the legend of the cover, and a location may be one more or fewer in its list:
        // it is then laid out again, once.
        if ["a PLC card placed", "a device gone to another enclosure"].contains(&name) {
            assert_eq!((wires, wires_of_many), (2, 6), "{name}: each wire once");
        } else {
            assert_eq!((wires, wires_of_many), (0, 0), "{name}: no wire is read for the cover");
        }
    }
}

/// A dimension in the enclosure of layout `i` from the plate to something that is not there.
fn lost_dimension(p: &mut Panels, i: usize) {
    let enclosure = p.h.doc().pages()[&p.layouts[i]].kind.enclosure().unwrap();
    let kind = PanelItemKind::Dimension {
        a: Anchor::Face { face: Face::Plate, point: ItemPoint::Left },
        b: Anchor::Item { item: PanelItemId(0x99), point: ItemPoint::Start },
        axis: Axis::Horizontal,
        offset: Mm(-10.0),
    };
    let item = PanelItem { enclosure, face: Face::Plate, kind, note: None, plate: None, in_3d: None };
    p.h.project.apply_ops(&mut p.h.s, "Update", vec![Op::CreatePanelItem { id: PanelItemId(0x60), item }]).unwrap();
}

/// After each edit, and each undo of it, the kept list is what one made afresh is.
#[test]
fn the_kept_rows_of_the_panels_and_the_cover_are_those_made_afresh() {
    let mut p = panels(3);
    lost_dimension(&mut p, 1);
    p.h.checks_as_built("a dimension that lost its end");
    let (device, other) = (p.placed[0].clone(), p.placed[1].clone());
    let steps = [
        ("another size", "setprop", json!({"device": device, "key": "size", "value": "400x90x75"})),
        ("no size", "setprop", json!({"device": device, "key": "size", "value": ""})),
        ("mounted elsewhere", "setprop", json!({"device": device, "key": "mounting", "value": "elsewhere"})),
        ("in another enclosure", "setprop", json!({"device": device, "key": "location", "value": "+CP2"})),
        ("in no enclosure", "setprop", json!({"device": other, "key": "location", "value": "+CP9"})),
        ("a tag", "setprop", json!({"device": device, "key": "tag", "value": "-K77"})),
        ("taken off the panel", "removefootprint", json!({"device": other})),
        ("a location box", "locationbox", json!({"location": "+CP3", "corners": [[290, 10], [330, 60]]})),
        ("a symbol in it", "place", json!({"symbol": "coil", "at": [300, 30]})),
        ("a first symbol of its kind", "place", json!({"symbol": "lamp", "at": [360, 30]})),
        ("a smaller enclosure", "enclosure", json!({"location": "+CP1", "size": "300x400x200"})),
        ("an enclosure above", "enclosure", json!({"location": "+CP9", "size": "300x400x200"})),
        ("a page before the others", "movepage", json!({"page": p.layouts[1].hex(), "index": 1})),
        ("a page more", "newpage", json!({"title": "More"})),
        ("other colours", "projectprops", json!({"props": {"cover.notes": "One\nTwo"}})),
        ("the legend alone", "setdefault", json!({"key": "front.cover.wire_colours", "level": "project", "value": "off"})),
    ];
    let edits = steps.len();
    for (name, command, params) in steps {
        p.h.run(command, params).unwrap_or_else(|e| panic!("{name}: {e}"));
        p.h.checks_as_built(name);
    }
    for i in 0..edits {
        p.h.run("u", json!({})).unwrap();
        p.h.checks_as_built(&format!("undo {}", i + 1));
    }
}

/// The wire colours on the cover take from it the room of the symbol legend: how many symbols show follows the wires.
#[test]
fn the_cover_says_how_many_symbols_show_as_the_wires_change() {
    let mut p = panels(1);
    for (key, value) in [("line_height", "10"), ("symbol_height", "40"), ("block_gap", "20")] {
        p.h.run("setdefault", json!({"key": format!("front.cover.{key}"), "level": "project", "value": value})).unwrap();
    }
    for (i, symbol) in ["lamp", "motor3", "terminal_block", "chai", "fuse", "relay", "no", "nc"].into_iter().enumerate() {
        // One that is not in the library is one fewer.
        let _ = p.h.run("place", json!({"symbol": symbol, "at": [300.0 + 40.0 * i as f64, 100.0]}));
    }
    let cut = |h: &mut H| -> Vec<String> {
        let of = |c: &&ecad_electrical::checks::Check| c.kind == ecad_electrical::checks::Kind::CoverLegendCut;
        h.cfg(|p| p.checks().rows().filter(of).map(|c| c.said.english()).collect())
    };
    let was = cut(&mut p.h);
    for (i, colour) in ["RD", "BU", "BK", "WH", "GN", "BN", "GY", "OG", "VT", "PK", "YE", "TQ"].into_iter().enumerate() {
        wire(&mut p.h, 500.0 + 20.0 * i as f64, colour);
        p.h.checks_as_built(colour);
    }
    let now = cut(&mut p.h);
    assert!(!now.is_empty() && now != was, "with a line for each colour there is room for fewer symbols: {was:?}, {now:?}");
}
