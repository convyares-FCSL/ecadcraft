//! One rating field at a time: the Device tab's row per field of the device's kind
//! (`rating.<word>`), `setprop rating.<word>` read through the field's type and refused with the
//! field's label, and `deviceprops`' `rating_fields`.

use std::collections::BTreeSet;

use ecad_model::DeviceId;
use serde_json::json;

use crate::common::{H, id};

/// The Device tab's rating rows of `c`: key, value and whether it can be edited.
fn rows(h: &mut H, c: DeviceId) -> Vec<(String, String, bool)> {
    let doc = h.doc();
    let s = ecad_electrical::properties::device_section(&doc, &ecad_drawing_style::REGISTRY, None, &BTreeSet::from([c]), None);
    s.rows.iter().filter(|r| r.key.starts_with("rating.")).map(|r| (r.key.clone(), r.value.clone(), r.editable)).collect()
}

/// A device of `symbol` placed at `at`, a single-line symbol on a page of its own; `busbar`, which has no symbol, is made from a run
/// between two breakers.
fn device(h: &mut H, symbol: &str, at: (f64, f64)) -> DeviceId {
    if symbol.starts_with("sl") {
        let page: ecad_model::PageId = id(&h.run("newpage", json!({"title": symbol, "type": "singleline"})).unwrap(), "page");
        return id(&h.run("singlelinesymbol", json!({"symbol": symbol, "at": [100, 100], "page": page})).unwrap(), "device");
    }
    if symbol != "busbar" {
        return id(&crate::common::place(h, symbol, at), "device");
    }
    let (x, y) = at;
    for dx in [0.0, 15.0] {
        crate::common::place(h, "mcb1", (x + dx, y));
    }
    let w = h.run("wire", json!({"points": [[x, y + 10.0], [x + 15.0, y + 10.0]], "join": false})).unwrap();
    id(&h.run("busbar", json!({"wires": [w["wire"]]})).unwrap(), "device")
}

/// Every field a placed device's kind has is a row; each one typed by itself takes its type's
/// example, shows it, and clears again; one of another type is refused with the field's label.
#[test]
fn every_rating_field_is_a_row_set_through_its_type() {
    use ecad_model::objects::devices::{FieldSource, fields::FieldType};
    let mut seen = BTreeSet::new();
    for (n, symbol) in [
        "motor3",
        "lamp",
        "heater",
        "fuse",
        "mcb1",
        "rcd2",
        "rcbo2",
        "mpcb3",
        "overload3",
        "psu",
        "trafo",
        "coil",
        "prox3",
        "fusebank4",
        "ecp4",
        "socket4",
        "plccpu",
        "plcdi",
        "busbar",
        "slmeter",
        "slct",
    ]
    .into_iter()
    .enumerate()
    {
        // A project each: every command is checked against its project's whole history, and one project for them all would grow.
        let mut h = H::new(0x00d4_0401 + n as u64);
        let c = device(&mut h, symbol, (40.0, 100.0));
        let group = h.doc().devices()[&c].device_type.group();
        let shown = rows(&mut h, c);
        for f in group.rating_fields() {
            let key = format!("rating.{}", f.word);
            let Some((_, _, editable)) = shown.iter().find(|(k, _, _)| *k == key) else {
                // Not on this kind: setprop says so in the field's words.
                let e = h.run("setprop", json!({"device": c.hex(), "key": key, "value": f.ty.example()})).unwrap_err();
                assert!(e.contains(&f.label.to_lowercase()), "{symbol} {key}: {e}");
                continue;
            };
            assert!(*editable, "{symbol} {key}");
            seen.insert((group, f.word));
            h.run("setprop", json!({"device": c.hex(), "key": key, "value": f.ty.example()})).unwrap_or_else(|e| panic!("{symbol} {key}: {e}"));
            let value = rows(&mut h, c).into_iter().find(|(k, _, _)| *k == key).map(|(_, v, _)| v).unwrap_or_default();
            let doc = h.doc();
            assert_eq!(value, (f.get)(&doc.devices()[&c].device_type).unwrap_or_default(), "{symbol} {key}");
            // What the row shows reads back to the same value.
            let before = h.doc().devices()[&c].device_type.clone();
            if !value.is_empty() {
                h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap_or_else(|e| panic!("{symbol} {key} {value}: {e}"));
                assert_eq!(h.doc().devices()[&c].device_type, before, "{symbol} {key} {value}");
            }
            // What is in no list is a person's own, where the field takes one.
            if !matches!(f.ty, FieldType::Sensing | FieldType::Signal) {
                let e = h.run("setprop", json!({"device": c.hex(), "key": key, "value": "zz"})).unwrap_err();
                assert!(e.starts_with(&format!("{} takes ", f.label)), "{symbol} {key}: {e}");
            }
            if f.source == FieldSource::Kind {
                // What the device is is changed, never cleared.
                h.run("setprop", json!({"device": c.hex(), "key": key, "value": ""})).unwrap_err();
                h.run("u", json!({})).unwrap();
                continue;
            }
            h.run("setprop", json!({"device": c.hex(), "key": key, "value": ""})).unwrap();
            assert_eq!((f.get)(&h.doc().devices()[&c].device_type), None, "{symbol} {key} clears");
            if (symbol, f.word) == ("slmeter", "signal") {
                // A meter still, for the fields only a meter has.
                h.run("setprop", json!({"device": c.hex(), "key": key, "value": "meter"})).unwrap();
            }
        }
    }
    // Every field of every group, lists included, was reached by some built-in symbol.
    for g in <ecad_model::objects::devices::DeviceGroup as ecad_model::Word>::ALL {
        for f in g.rating_fields() {
            assert!(seen.contains(&(*g, f.word)), "{} {} set by no symbol here", g.label(), f.word);
        }
    }
}

/// Every symbol of the library offers only rating fields its device takes: `deviceprops` lists the ones Properties has a
/// row for, and none of them is refused. Symbols whose devices are of the same type offer the same, so each type is
/// filled in once, in a project of its own.
#[test]
fn every_library_symbol_offers_only_the_rating_fields_it_takes() {
    let mut types = Vec::new();
    let mut wrong = Vec::new();
    // A continuation carries a wire and has no device; a slot's terminal is drawn on a slot there is.
    let alone = |s: &&ecad_electrical::symbols::Starter| {
        s.goes_on_a_page() && !s.key.is_continuation() && s.kind != ecad_electrical::symbols::Kind::SlotTerminal
    };
    for s in ecad_electrical::symbols::catalogue::STARTERS.iter().filter(alone) {
        let symbol = ecad_model::Word::word(s.key);
        let mut h = H::new(0x00d4_0405);
        let c = device(&mut h, symbol, (100.0, 100.0));
        let device_type = h.doc().devices()[&c].device_type.clone();
        if types.contains(&device_type) {
            continue;
        }
        types.push(device_type);
        let v = h.run("deviceprops", json!({"device": c.hex()})).unwrap();
        let offered = v["rating_fields"].as_array().unwrap();
        let shown: BTreeSet<_> = rows(&mut h, c).into_iter().map(|(k, _, _)| k).collect();
        assert_eq!(offered.iter().map(|f| f["key"].as_str().unwrap().to_string()).collect::<BTreeSet<_>>(), shown, "{symbol}");
        for f in offered {
            let before = h.doc().devices()[&c].clone();
            if let Err(e) = h.run("setprop", json!({"device": c.hex(), "key": f["key"], "value": f["example"]})) {
                wrong.push(format!("{symbol} {}: {e}", f["key"]));
            }
            // Each on the device as placed: one example may not go with another's.
            if h.doc().devices()[&c] != before {
                h.run("u", json!({})).unwrap();
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A value out of the group's range is refused with the field's label; a field set by itself
/// shows on the rating line in the template's place.
#[test]
fn a_field_out_of_range_is_refused_and_a_set_field_draws_on_the_line() {
    let mut h = H::new(0x00d4_0402);
    let m: DeviceId = id(&crate::common::place(&mut h, "motor3", (100.0, 100.0)), "device");
    let e = h.run("setprop", json!({"device": m.hex(), "key": "rating.frequency", "value": "5000 Hz"})).unwrap_err();
    assert!(e.starts_with("Rated frequency: ") && e.contains("out of range"), "{e}");
    h.run("setprop", json!({"device": m.hex(), "key": "rating.power", "value": "7500"})).unwrap();
    h.run("setprop", json!({"device": m.hex(), "key": "rating.starting", "value": "star-delta"})).unwrap();
    let doc = h.doc();
    assert_eq!(ecad_electrical::devices::ratings::line(&doc, &doc.devices()[&m]).as_deref(), Some("7.5 kW, star-delta"));
    let v = h.run("deviceprops", json!({"device": m.hex()})).unwrap();
    let fields = v["rating_fields"].as_array().cloned().unwrap_or_default();
    let words: Vec<&str> = fields.iter().filter_map(|f| f["key"].as_str()).collect();
    assert_eq!(
        words,
        [
            "rating.power",
            "rating.voltage",
            "rating.current",
            "rating.frequency",
            "rating.speed",
            "rating.power_factor",
            "rating.efficiency",
            "rating.efficiency_class",
            "rating.connection",
            "rating.duty",
            "rating.insulation_class",
            "rating.ip_rating",
            "rating.starting"
        ]
    );
    assert_eq!(fields[0]["value"], json!("7.5 kW"));
    assert_eq!(fields[0]["source"], json!("nameplate"));
    assert_eq!(fields[12]["source"], json!("design"));
    assert_eq!(fields[12]["choices"], json!(["direct", "star_delta", "soft", "vfd"]));
    assert_eq!(fields[1]["value"], json!(null));
}

/// Every nameplate field of a group's list is read by the rating reader: a device with each of them
/// set, its rating typed back as the drawing shows it, has the same fields. The reader takes a value
/// to a field by the field's type, so a new field is read with no reader code; one whose shown
/// value its type does not read back fails here.
#[test]
fn the_rating_reader_fills_every_nameplate_field() {
    use ecad_model::objects::devices::FieldSource;
    let mut h = H::new(0x00d4_0403);
    let mut read = BTreeSet::new();
    for (n, symbol) in [
        "motor3",
        "lamp",
        "heater",
        "fuse",
        "mcb1",
        "rcd2",
        "rcbo2",
        "mpcb3",
        "overload3",
        "psu",
        "trafo",
        "coil",
        "prox3",
        "busbar",
        "slmeter",
        "slct",
    ]
    .into_iter()
    .enumerate()
    {
        let c = device(&mut h, symbol, (40.0 + 40.0 * n as f64, 160.0));
        let group = h.doc().devices()[&c].device_type.group();
        let plate: Vec<_> = group.rating_fields().iter().filter(|f| f.source == FieldSource::Plate).collect();
        for f in &plate {
            // A field this kind does not have is refused; the others take their example.
            let _ = h.run("setprop", json!({"device": c.hex(), "key": format!("rating.{}", f.word), "value": f.ty.example()}));
        }
        let before = h.doc().devices()[&c].device_type.clone();
        let text = before.rating().unwrap_or_else(|| panic!("{symbol}: rated"));
        h.run("setprop", json!({"device": c.hex(), "key": "rating", "value": ""})).unwrap();
        h.run("setprop", json!({"device": c.hex(), "key": "rating", "value": text})).unwrap_or_else(|e| panic!("{symbol} {text}: {e}"));
        let after = h.doc().devices()[&c].device_type.clone();
        for f in &plate {
            let want = (f.get)(&before);
            assert_eq!((f.get)(&after), want, "{symbol}: {} read from {text:?}", f.word);
            if want.is_some() {
                read.insert((group, f.word));
            }
        }
    }
    // A fuse bank's whole rating is per fuse (`rating.<n>`): its outputs are set on their own only.
    for g in <ecad_model::objects::devices::DeviceGroup as ecad_model::Word>::ALL {
        for f in g.rating_fields().iter().filter(|f| f.source == FieldSource::Plate && f.word != "outputs") {
            assert!(read.contains(&(*g, f.word)), "{} {}: no symbol here has it", g.label(), f.word);
        }
    }
}

/// A datasheet field is set by itself and kept when the whole rating is typed or cleared; it shows
/// on the rating line only when the group's template adds it.
#[test]
fn a_datasheet_field_is_kept_through_the_rating_and_drawn_when_the_template_adds_it() {
    let mut h = H::new(0x00d4_0404);
    let lamp: DeviceId = id(&crate::common::place(&mut h, "lamp", (100.0, 100.0)), "device");
    h.run("setprop", json!({"device": lamp.hex(), "key": "rating.current", "value": "0.02 A"})).unwrap();
    h.run("setprop", json!({"device": lamp.hex(), "key": "rating.ip_rating", "value": "ip 65"})).unwrap();
    h.run("setprop", json!({"device": lamp.hex(), "key": "rating", "value": "RD 24VDC 2W"})).unwrap();
    let line = |h: &mut H| {
        let doc = h.doc();
        ecad_electrical::devices::ratings::line(&doc, &doc.devices()[&lamp])
    };
    assert_eq!(line(&mut h).as_deref(), Some("red, 24 V DC, 2 W"), "built in, the datasheet fields do not show");
    let rows = rows(&mut h, lamp);
    let value = |key: &str| rows.iter().find(|(k, _, _)| k == key).map(|(_, v, _)| v.clone());
    assert_eq!((value("rating.current"), value("rating.ip_rating")), (Some("20 mA".into()), Some("IP65".into())));
    // The datasheet rows come after the nameplate and design rows.
    assert_eq!(rows.iter().map(|(k, _, _)| k.as_str()).collect::<Vec<_>>()[4..], ["rating.current", "rating.ip_rating"]);
    h.run("setdefault", json!({"key": "rating.template.indicator", "level": "project", "value": "colour, voltage, current, ip_rating"})).unwrap();
    assert_eq!(line(&mut h).as_deref(), Some("red, 24 V DC, 20 mA, IP65"));
    h.run("setprop", json!({"device": lamp.hex(), "key": "rating", "value": ""})).unwrap();
    assert_eq!(line(&mut h).as_deref(), Some("20 mA, IP65"), "clearing the rating keeps the datasheet fields");
    let e = h.run("setprop", json!({"device": lamp.hex(), "key": "rating.current", "value": "20 A"})).unwrap_err();
    assert!(e.starts_with("Rated current: ") && e.contains("out of range"), "{e}");
    let e = h.run("setprop", json!({"device": lamp.hex(), "key": "rating.ip_rating", "value": "IP75"})).unwrap_err();
    assert_eq!(e, "IP rating takes an IP code, such as IP65 or IPX4.");
}

/// A motor circuit breaker's plate gives its rated current, class, poles and voltage beside its setting range; a power
/// supply's its input frequency. A list says the range the breaker is set in, and its rated current when it has no range.
#[test]
fn a_motor_circuit_breaker_and_a_power_supply_take_their_whole_plate() {
    let mut h = H::new(0x00d4_0406);
    let q = device(&mut h, "mpcb3", (100.0, 100.0));
    let set = |h: &mut H, c: DeviceId, key: &str, v: &str| h.run("setprop", json!({"device": c.hex(), "key": key, "value": v})).unwrap();
    let rating = |h: &mut H, c: DeviceId| h.doc().devices()[&c].device_type.rating().unwrap();
    let listed = |h: &mut H| ecad_electrical::devices::ratings::rated_at(&h.doc(), q)[0].clone();
    set(&mut h, q, "rating.current", "4 A");
    assert_eq!((listed(&mut h).parts, listed(&mut h).amps), (vec![("current", "4 A".to_string())], Some(4.0)));
    set(&mut h, q, "rating", "2.5-4A class 10 50kA 3P 690 V AC");
    set(&mut h, q, "rating.current", "4 A");
    assert_eq!(rating(&mut h, q), "4 A, 2.5–4 A, class 10, 50 kA, 3P, 690 V AC");
    assert_eq!(listed(&mut h).parts, [("current_range", "2.5–4 A".to_string()), ("trip_class", "class 10".to_string())]);
    let g = device(&mut h, "psu", (200.0, 100.0));
    set(&mut h, g, "rating", "230 V AC / 24 V DC 5 A 50 Hz");
    assert_eq!(rating(&mut h, g), "230 V AC / 24 V DC, 5 A, 50 Hz");
}
