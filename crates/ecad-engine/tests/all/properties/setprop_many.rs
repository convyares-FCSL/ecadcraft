//! `setprop` on several components walks the same rules as on one.

use ecad_model::DeviceId;
use serde_json::{Value, json};
use {ecad_electrical::checks::Kind, ecad_electrical::checks::Severity};

use crate::common::{H, id};

/// Two connector rows and one terminal strip on the active page.
fn fixture(h: &mut H) -> (Vec<DeviceId>, DeviceId) {
    let mut conns = Vec::new();
    for y in [50.0, 120.0] {
        let v = h.run("connector", json!({"halves": "both", "family": "plain", "pins": 4, "layout": "row", "at": [50, y]})).unwrap();
        conns.push(id(&v, "device"));
    }
    for i in 0..3 {
        let x = 200.0 + 10.0 * f64::from(i);
        h.wire_pp(&[(x, 200.0), (x, 240.0)]).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [190, 220], "to": [240, 220]})).unwrap();
    (conns, id(&v, "strip"))
}

/// Every (key, value) the single-component path refuses is refused on several components too, and
/// a value it stores canonically is stored the same way.
#[test]
fn setprop_on_several_components_walks_the_single_component_rules() {
    let mut h = H::new(6001);
    let (conns, strip) = fixture(&mut h);
    // A pinned start is a PLC slot's field.
    h.run("place", json!({"symbol": "plccpu", "at": [400, 40]})).unwrap();
    let slots: Vec<DeviceId> =
        [440.0, 480.0].iter().map(|x| id::<DeviceId>(&h.run("place", json!({"symbol": "plcdi", "at": [*x, 40.0]})).unwrap(), "device")).collect();
    // (components, key, refused value, accepted value, stored value)
    let cases: Vec<(Vec<DeviceId>, &str, &str, &str, &str)> = vec![
        (conns.clone(), "pins", "abc", " 6 ", "6"),
        (slots, "plc.addr.start.input", "x1", "12", "12"),
        (vec![strip], "terminal_block.level.separator", "too-long", ":", ":"),
    ];
    for (cs, key, bad, good, stored) in cases {
        let single = h.run("setprop", json!({"device": cs[0].hex(), "key": key, "value": bad}));
        assert!(single.is_err(), "{key}={bad:?} on one component should be refused, got {single:?}");
        let many: Vec<Value> = cs.iter().map(|c| json!(c.hex())).collect();
        let before = h.head();
        let multi = h.run("setprop", json!({"devices": many, "key": key, "value": bad}));
        assert!(multi.is_err(), "{key}={bad:?} on several components should be refused, got {multi:?}");
        assert_eq!(h.head(), before, "{key}: a refusal records nothing");
        h.run("setprop", json!({"devices": many, "key": key, "value": good})).unwrap();
        let d = h.doc();
        for c in &cs {
            assert_eq!(crate::common::plc_value(&d, *c, key).as_deref(), Some(stored), "{key} on {}", c.hex());
        }
    }
}

/// A PLC slot's `channels` is its channel count on several slots as on one (pack re-run, bug 7);
/// a connector has none, and says so.
#[test]
fn channels_on_several_plain_devices_is_refused() {
    let mut h = H::new(6002);
    let (conns, _) = fixture(&mut h);
    let many: Vec<Value> = conns.iter().map(|c| json!(c.hex())).collect();
    let head = h.head();
    let e = h.run("setprop", json!({"devices": many, "key": "channels", "value": "8"})).unwrap_err();
    assert!(e.contains("no property \"channels\""), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
}

/// The persisted check kinds: JSON name (persisted in files, filters and agents' calls), Show-list
/// words and severity. New kinds need no line here; these may never change.
const PERSISTED_KINDS: &[(&str, &str, Severity)] = &[
    ("joins-potentials", "Net joins two potentials", Severity::Error),
    ("shared-number", "Two nets share a number", Severity::Error),
    ("two-fixed", "One net, two fixed numbers", Severity::Error),
    ("open-end", "Open end", Severity::Warning),
    ("loose-wire", "Loose wire", Severity::Warning),
    ("looks-connected", "Looks connected", Severity::Warning),
    ("drawn-away", "End drawn away from its connection point", Severity::Warning),
    ("single-point", "Net with a single connection point", Severity::Warning),
    ("unconnected", "Connection point not connected", Severity::Note),
    ("lonely-continuation", "Continuation without partner", Severity::Note),
    ("arrow-landed-twice", "Arrow with wires on both its tail and its tip", Severity::Warning),
    ("mixed-potentials", "Mixed potentials in one net", Severity::Note),
    ("unnumbered", "Unnumbered nets", Severity::Note),
    ("unknown-name", "Continuation name not a potential", Severity::Warning),
    ("duplicate-tag", "Two cables share a tag", Severity::Error),
    ("provisional-tag", "Provisional tag", Severity::Warning),
    ("provisional-wires", "Wire numbers provisional", Severity::Warning),
    ("location-unused", "Location used by none of its symbols", Severity::Warning),
    ("function-unused", "Function used by none of its symbols", Severity::Warning),
    ("designation-missing", "Function or location no longer in the list", Severity::Warning),
    ("two-heads", "A device with two heads", Severity::Warning),
    ("outline-alone", "Outline of a device that is gone", Severity::Warning),
    ("box-crosses", "Location box outline crosses itself", Severity::Warning),
    ("boxes-overlap", "Location boxes overlap without nesting", Severity::Note),
    ("box-other-branch", "Location box inside a box of another branch", Severity::Note),
    ("required-blank", "Required fields left blank", Severity::Note),
    ("too-many-contacts", "More contacts than the part offers", Severity::Warning),
    ("too-many-terminal-blocks", "More terminals than the strip offers", Severity::Warning),
    ("terminal-block-twice", "Terminal drawn twice", Severity::Error),
    ("too-many-cores", "More cores used than the cable offers", Severity::Warning),
    ("core-twice", "Core used by two wires", Severity::Warning),
    ("orphan-reference", "Cable reference with no other end", Severity::Warning),
    ("jumper-bar-across-partition", "Jumper bar crosses a partition", Severity::Warning),
    ("jumper-bar-orphan", "Jumper bar names positions the strip lacks", Severity::Warning),
    ("table-over-title", "Contact table over the title block", Severity::Warning),
    ("continuation-clash", "Report pages run into another page's number", Severity::Warning),
    ("level-twice", "Terminal level drawn twice", Severity::Error),
    ("level-one-clamp", "Terminal level with one clamp", Severity::Error),
    ("position-mixed", "Position mixes terminal types", Severity::Warning),
    ("level-missing", "Jumper bar names a level the position lacks", Severity::Warning),
    ("terminal-type-unknown", "Strip names a terminal type no library has", Severity::Warning),
    ("fuse-device", "Fuse terminals that are devices of their own", Severity::Note),
    ("no-fuse-rating", "Fuse positions without a rating", Severity::Note),
    ("unknown-colour", "Wire colour of more than two colours (drawn in ink)", Severity::Note),
    ("dashes-left-out", "Two-colour wires drawn in one colour (too many dashes on the page)", Severity::Warning),
    ("slot-twice", "Slot number given twice in one node", Severity::Error),
    ("node-missing", "Slot names a node that is not in the project", Severity::Warning),
    ("slot-range", "Slot number its node does not have", Severity::Warning),
    ("no-node", "PLC slots in no node", Severity::Note),
    ("channel-twice", "Channel drawn twice", Severity::Error),
    ("channel-over", "Channel beyond the slot's count", Severity::Warning),
    ("channel-type", "Channel drawn as another PLC type", Severity::Warning),
    ("address-overlap", "Address blocks overlap", Severity::Warning),
    ("address-twice", "Address given twice", Severity::Warning),
    ("address-overflow", "Address block past byte 65535", Severity::Warning),
    ("no-address", "Used channels with no address", Severity::Note),
    ("wire-through-slot", "Wire runs through a PLC slot", Severity::Warning),
    ("plc-text-wide", "PLC texts too large for their cells", Severity::Note),
    ("no-label-room", "No room for a wire's number at a PLC slot", Severity::Note),
    ("connector-pin-twice", "Connector pin drawn twice on one half", Severity::Error),
    ("connector-pin-two-wires", "Connector pin drawn on two pages with different wires", Severity::Error),
    ("connector-family", "Connector halves of two families", Severity::Warning),
    ("connector-size", "Connector halves of two sizes", Severity::Warning),
    ("connector-lone-pin", "Connector pins without a mate", Severity::Note),
    ("connector-over", "Connector pin beyond its pin count", Severity::Note),
    ("fuse-no-insert", "Fuses without an insert", Severity::Note),
    ("article-conflict", "One part, two Supplier Part Nos", Severity::Warning),
    ("part-for-missing", "Part line names a fuse or position the device lacks", Severity::Warning),
    ("style-unknown", "Style not found; drawn without it", Severity::Note),
    ("style-limits", "Style records past the limits are ignored", Severity::Note),
    ("wire-type-unknown", "Wire type not found; drawn without one", Severity::Note),
    ("wire-type-potential-twice", "Two wire types are the default for one potential", Severity::Warning),
    ("wire-allowance", "Wire length not set (set an allowance in Standards)", Severity::Note),
    ("page-type-unknown", "Page type not found; drawn as its usual type", Severity::Warning),
    ("folder-start-unknown", "Folder start number not read", Severity::Note),
    ("folder-runs-overlap", "A folder's page numbers run into another folder's", Severity::Warning),
    ("cover-legend-cut", "The cover's symbol legend does not show every symbol", Severity::Note),
    ("cover-notes-cut", "The cover's notes are past 40 notes of 400 characters; the rest are not shown", Severity::Warning),
    ("rating-under", "Wire or cable rated below its protective device", Severity::Error),
    ("rating-too-hot", "Conductor at or above its maximum temperature", Severity::Error),
    ("rating-load-over", "Current drawn above the protective device's rating", Severity::Warning),
    ("voltdrop-over", "Volt drop over its limit", Severity::Warning),
    ("rating-bundling-unset", "Panel wires with no bundling factor", Severity::Warning),
    ("rating-device-missing", "Protected by names no device", Severity::Warning),
    ("rating-no-device", "Rated wires and cables with no protective device", Severity::Note),
    ("rating-two-devices", "Fed by two protective devices", Severity::Note),
    ("rating-device-unread", "Device rating has no readable current", Severity::Note),
    ("rating-named-device", "Protected by a device that is not a protective kind", Severity::Note),
    ("rating-no-data", "Wires with no rating data", Severity::Note),
    ("rating-no-table", "No rating table value for this subject", Severity::Note),
    ("rating-table-bad-row", "Rating table rows not read", Severity::Note),
    ("rating-table-odd", "Rating table values out of order", Severity::Note),
    ("rating-assumed", "Cables with no cable type (values assumed)", Severity::Note),
    ("rating-no-current", "Cables with no known current and no device (no volt drop)", Severity::Note),
    ("rating-bad-value", "Rating value ECAD does not read", Severity::Note),
    ("core-open", "Cable core not assigned (slash or add a wire, or mark it spare)", Severity::Warning),
    ("title-value-cut", "A value is cut in the title block", Severity::Note),
    ("title-binding-unknown", "Title block fields this build cannot fill", Severity::Note),
    ("frame-sheet-differs", "Page sheet differs from its frame's; the frame wins", Severity::Warning),
    ("cable-not-drawn", "Cable not in the drawing yet", Severity::Note),
    ("cable-end-off-plan", "Cable end drawn away from its plan", Severity::Warning),
    ("no-gland", "Cable end no gland type suits", Severity::Note),
    ("gland-unsuited", "Gland that does not suit its cable", Severity::Warning),
    ("cable-bad-value", "Cable value ECAD does not read", Severity::Warning),
    ("plc-variable-twice", "PLC variable given twice in one PLC", Severity::Error),
    ("plc-variable-chars", "PLC variable an export leaves out", Severity::Warning),
    ("network-address-twice", "Network address given twice", Severity::Error),
    ("network-address-wrong", "Address its network does not have", Severity::Warning),
];

/// `Kind::ALL` holds every kind once, each name parses back to its kind, and the persisted kinds'
/// names, words and severities are unchanged.
#[test]
fn every_check_kind_is_in_the_table_once_and_keeps_its_words() {
    let mut names = std::collections::BTreeSet::new();
    let mut words = std::collections::BTreeSet::new();
    for k in Kind::ALL {
        assert!(names.insert(k.name()), "{k:?}: name {} given twice", k.name());
        assert!(words.insert(k.words()), "{k:?}: words {:?} given twice", k.words());
        assert_eq!(Kind::parse(k.name()), Some(k), "{k:?}");
        assert!(!k.words().is_empty(), "{k:?}");
    }
    assert!(Kind::ALL.windows(2).all(|w| w[0] < w[1]), "Kind::ALL is in declaration order");
    for (name, words, severity) in PERSISTED_KINDS {
        let k = Kind::parse(name).unwrap_or_else(|| panic!("kind {name} is gone: persisted names never change"));
        assert_eq!((k.words(), k.severity()), (*words, *severity), "{name}");
    }
    // The table's length, so a row removed by mistake fails here.
    assert_eq!(PERSISTED_KINDS.len(), 108);
}

/// Each whole-project check source keeps its rows under a key of its own.
#[test]
fn every_project_check_source_has_a_key_of_its_own() {
    let keys: std::collections::BTreeSet<_> = ecad_electrical::checks::PROJECT_SOURCES.iter().map(|s| s.key()).collect();
    assert_eq!(keys.len(), ecad_electrical::checks::PROJECT_SOURCES.len());
}
