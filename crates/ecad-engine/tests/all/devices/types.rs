//! A device's type comes from its symbol and agrees with what the predicates say it is.

use ecad_electrical::symbols::StarterKey;

use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_model::objects::devices::DeviceGroup;
use ecad_model::{DeviceId, Document, Word};
use serde_json::json;

use crate::common::{H, id};

/// The group the predicates imply for device `c`, where one of them speaks.
///
/// The strip, fuse terminal and connector rows read the stored type (as their callers do) and only
/// keep the `spoke` count. The check that is still independent is the PLC slot body; continuations,
/// boxes and items are `Aid` and `LoosePart`, which are not devices.
fn predicates_say(doc: &Document, c: DeviceId) -> Option<DeviceGroup> {
    use {ecad_electrical::connectors, ecad_electrical::terminal_strips};
    if terminal_strips::fuse_terminal_block_of(doc, c).is_some() {
        // A fuse terminal device is Protection; a fuse position in a strip (`terminal_block_fuse`)
        // is the strip's.
        return Some(DeviceGroup::Protection);
    }
    if terminal_strips::strip_of(doc, c).is_some() {
        return Some(DeviceGroup::TerminalStrip);
    }
    if connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        return Some(DeviceGroup::Connector);
    }
    // No PLC predicate: the oracle reads the slot body drawn.
    let body = doc
        .representations_of(ecad_model::Subject::Device(c))
        .find_map(|(_, r)| ecad_electrical::devices::tags::rep_starter(doc, r).and_then(ecad_electrical::plc::node::SlotKind::of_symbol));
    if body.is_some() {
        return Some(DeviceGroup::PlcSlot);
    }
    None
}

/// One device per starter that places on its own; each has the group its starter declares, and
/// wherever a predicate speaks, the predicate's group.
#[test]
fn types_match_the_old_predicates() {
    let mut h = H::new(0x72_b7);
    let mut placed = Vec::new();
    for (n, s) in STARTERS.iter().enumerate() {
        let at = [20.0 + 30.0 * (n % 12) as f64, 30.0 + 40.0 * (n / 12) as f64];
        if let Ok(v) = h.run_in_a_row("place", json!({"symbol": s.key.word(), "at": at}))
            && v.get("device").is_some()
        {
            placed.push((s.key, id::<DeviceId>(&v, "device")));
        }
    }
    h.check();
    assert!(placed.len() >= 80, "most starters place on their own: {}", placed.len());
    let doc = h.doc();
    let mut spoke = 0;
    for (key, c) in placed {
        let group = doc.devices()[&c].device_type.group();
        assert_eq!(group, key.device_group(), "{key}: the device has its starter's type");
        if let Some(want) = predicates_say(&doc, c) {
            spoke += 1;
            assert_eq!(group, want, "{key}: the predicates say {want:?}");
        }
    }
    assert!(spoke >= 40, "the predicates spoke for {spoke} devices");
}

/// Placing a symbol as a new device gives the symbol's type; adding another kind of symbol to
/// that device keeps it.
#[test]
fn the_symbol_declares_the_type_and_joining_keeps_it() {
    let mut h = H::new(0x72_b8);
    let k = id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [40, 40], "tag": "-K01"})).unwrap(), "device");
    let q = id::<DeviceId>(&h.run("place", json!({"symbol": "mcb1", "at": [80, 40]})).unwrap(), "device");
    let doc = h.doc();
    assert_eq!(doc.devices()[&k].device_type.group(), DeviceGroup::Switching);
    assert_eq!(doc.devices()[&q].device_type.group(), DeviceGroup::Protection);
    // A float switch's contact placed with -K01's tag joins -K01, which stays Switching.
    let joined = id::<DeviceId>(&h.run("place", json!({"symbol": "floatno", "at": [120, 40], "tag": "-K01"})).unwrap(), "device");
    assert_eq!(joined, k);
    assert_eq!(h.doc().devices()[&k].device_type.group(), DeviceGroup::Switching);
    // The starter's definition declares it.
    let lamp = STARTERS.iter().find(|s| s.key == StarterKey::Lamp).unwrap();
    assert_eq!(lamp.iso_definition().unwrap().device_type.group(), DeviceGroup::Indicator);
}

/// A project symbol's tag prefix and description override are keyed by the symbol's identity (its
/// lineage), so they stay when an edit renames the symbol; a prefix naming no project symbol is a read
/// error.
#[test]
fn a_project_prefix_and_overrides_stay_with_a_renamed_symbol() {
    let mut h = H::new(0x72_b9);
    let shape = json!({"kind": "polyline", "vertices": [[-2.5, -7.5], [2.5, -7.5], [2.5, 7.5], [-2.5, 7.5]], "closed": true});
    let symbol = |key: &str| {
        json!({
            "name": "Float switch", "key": key, "graphics": [shape.clone()],
            "points": [{"key": "1", "at": [0, 5]}, {"key": "2", "at": [0, -5]}],
            "slots": [{"text": "tag", "at": [-4, 0]}],
            "defaults": {"prefix": "B", "description": "Float switch", "join": "device"}})
    };
    let def: ecad_model::DefinitionId = id(&h.run("symbolnew", symbol("float1")).unwrap(), "definition");
    h.run("setdefault", json!({"key": "symbol.float1.prefix", "value": "S"})).unwrap();
    h.run("setdefault", json!({"key": "symbol.float1.description", "value": "Level switch"})).unwrap();
    let float = h.doc().definitions()[&def].origin.as_ref().map(ecad_model::Origin::symbol).unwrap();
    // The override is stored under the symbol's identity, never its key.
    let stored = format!("symbol.{float}.description");
    assert_eq!(h.doc().display().get(&stored).map(String::as_str), Some("Level switch"), "{:?}", h.doc().display());
    assert_eq!(float.library, ecad_electrical::symbols::project::PROJECT_SYMBOLS);
    assert!(h.doc().settings().tag_prefixes.contains_key(&float));
    let mut edit = symbol("float2");
    edit["definition"] = json!(def.hex());
    h.run("symboledit", edit).unwrap();
    let prefixes = h.doc().settings().tag_prefixes.clone();
    assert_eq!(prefixes.len(), 1, "{prefixes:?}");
    assert_eq!(prefixes.get(&float).map(|p| p.to_string()), Some("S".into()));
    assert_eq!(ecad_electrical::defaults::symbols::project_prefix(&h.doc(), "float2"), "S", "the new name finds it");
    let r = ecad_electrical::defaults::symbols::resolve_for(&h.doc(), "float2", ecad_electrical::defaults::symbols::Field::Description);
    assert_eq!(r.map(|(v, _)| v).as_deref(), Some("Level switch"), "the description override follows the rename");
    // Nothing names a project symbol that is not there: the open check finds nothing.
    assert!(ecad_electrical::checks::words_check::check(&h.doc(), &ecad_drawing_style::REGISTRY).is_empty());
}

/// A device's description and its main part, are written as one `ModifyDevice` (`setprop`, `partset`,
/// `partfield`), never into its bag; the old part keys are refused, naming `partset`.
#[test]
fn text_fields_are_written_as_modify_device() {
    use ecad_model::{Op, TextField};
    let mut h = H::new(7202);
    let c: DeviceId = id(&crate::common::place(&mut h, "coil", (100.0, 100.0)), "device");
    let placed = h.doc().devices()[&c].clone();
    assert_eq!(placed.text(TextField::Description), None, "placing stores no description: the symbol's name is shown, not stored");
    for f in TextField::ALL {
        h.run("setprop", json!({"device": c.hex(), "key": f.key(), "value": format!("v-{}", f.key())})).unwrap();
        let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
        assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{}: {ops:?}", f.key());
    }
    // One field alone makes a part with the rest blank: completeness is a Check, not a refusal.
    h.run("setprop", json!({"device": c.hex(), "key": "manufacturer", "value": "Other"})).unwrap();
    assert_eq!((h.doc().devices()[&c].manufacturer(), h.doc().devices()[&c].manufacturer_part_no()), (Some("Other"), None));
    h.run("partset", json!({"device": c.hex(), "manufacturer": "Maker", "manufacturer_part_no": "v-manufacturer_part_no", "supplier": "Shop", "supplier_part_no": "A-1"})).unwrap();
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let d = h.doc().devices()[&c].clone();
    assert!(TextField::ALL.iter().all(|f| d.text(*f).is_some()) && d.properties.is_empty(), "{d:?}");
    // With a part, one half is edited in place: the same rules as partset.
    h.run("setprop", json!({"device": c.hex(), "key": "manufacturer", "value": "Other"})).unwrap();
    assert_eq!(h.doc().devices()[&c].manufacturer(), Some("Other"));
    // `partfield` writes the supplier order code on every part with that part number.
    h.run("partfield", json!({"manufacturer_part_no": "v-manufacturer_part_no", "field": "supplier_part_no", "value": "A-77"})).unwrap();
    assert_eq!(h.doc().devices()[&c].supplier_part_no(), Some("A-77"));
    // An item keeps its texts as fields; its description clears like any other field.
    let item: ecad_model::LoosePartId = id(&h.run("bomitem", json!({"description": "Trunking", "qty": "2"})).unwrap(), "item");
    assert_eq!(h.doc().loose_parts()[&item].description(), Some("Trunking"));
    h.run("bomitem", json!({"item": item.hex(), "set": {"manufacturer": "Lapp"}})).unwrap();
    assert_eq!(h.doc().loose_parts()[&item].part.manufacturer(), Some("Lapp"));
    h.run("bomitem", json!({"item": item.hex(), "set": {"description": null}})).unwrap();
    assert!(h.doc().loose_parts()[&item].description().is_none());
    // Too long for the field: refused with its bound.
    let e = h.run("partset", json!({"device": c.hex(), "manufacturer": "Maker", "manufacturer_part_no": "9".repeat(65)})).unwrap_err();
    assert!(e.contains("at most 64"), "{e}");
}

/// A typed location or function is written as one `ModifyDevice` with `fixed` set; a box's proposal
/// for an unset device writes it unfixed; the bag holds neither.
#[test]
fn location_and_function_are_written_as_modify_device() {
    use ecad_model::Op;
    let mut h = H::new(7203);
    let c: DeviceId = id(&crate::common::place(&mut h, "coil", (100.0, 160.0)), "device");
    for key in ["location", "function"] {
        let value = if key == "location" { "+CP1" } else { "=F1" };
        h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap();
        let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
        assert!(matches!(ops.as_slice(), [Op::AddDesignation(_), Op::ModifyDevice { .. }]), "{key}: {ops:?}");
    }
    let d = h.doc().devices()[&c].clone();
    assert!(
        matches!(d.location, ecad_model::document::book::Place::Manual(_)) && matches!(d.function, ecad_model::document::book::Place::Manual(_)),
        "{d:?}"
    );
    assert!(!d.properties.contains_key("location") && !d.properties.contains_key("function"), "{d:?}");
    // Clearing clears the flag too.
    h.run("setprop", json!({"device": c.hex(), "key": "function", "value": null})).unwrap();
    let d = h.doc().devices()[&c].clone();
    assert_eq!(d.function, ecad_model::document::book::Place::Unset);
    // A box drawn around an unset device proposes its value: set, not fixed.
    let other: DeviceId = id(&crate::common::place(&mut h, "lamp", (100.0, 100.0)), "device");
    h.run("locationbox", json!({"location": "+CP2", "corners": [[20, 60], [200, 220]]})).unwrap();
    let o = h.doc().devices()[&other].clone();
    assert!(matches!(o.location, ecad_model::document::book::Place::Proposed(_)), "{o:?}");
    // The device typed +CP1 keeps it (fixed) and is asked about, not moved.
    assert!(matches!(h.doc().devices()[&c].location, ecad_model::document::book::Place::Manual(_)));
    assert_ne!(h.doc().devices()[&c].location, o.location);
}

/// Placing a connector stores its symbol's family; `setprop` of its pins, pin names and a half's
/// part writes one `ModifyDevice` each; a bad value is refused with words.
#[test]
fn connector_fields_are_written_as_modify_device() {
    use ecad_model::Op;
    use ecad_model::objects::devices::{ConnectorFamily, DeviceType};
    let mut h = H::new(7204);
    let c: DeviceId = id(&crate::common::place(&mut h, "dsub9s", (100.0, 100.0)), "device");
    let family = |h: &mut H| match &h.doc().devices()[&c].device_type {
        DeviceType::Connector(x) => Some(x.family.clone()),
        _ => None,
    };
    assert_eq!(family(&mut h), Some(ConnectorFamily::listed("dsub")), "the symbol's family is stored");
    for (key, value) in [("pins", "8"), ("pin_names", "A,B,C"), ("half.s.manufacturer", "Acme"), ("half.p.manufacturer_part_no", "PLG-9")] {
        h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap();
        let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
        assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{key}: {ops:?}");
        assert_eq!(h.doc().devices()[&c].value(key).as_deref(), Some(value), "{key}");
    }
    let d = h.doc().devices()[&c].clone();
    assert!(d.properties.is_empty(), "{d:?}");
    for (key, value, want) in [
        ("pins", "65", "1 to 64"),
        ("pin_names", "A,a", "twice"),
        ("half.x.manufacturer", "Acme", "no half"),
        ("half.s.colour", "red", "field is one of"),
    ] {
        let e = h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap_err();
        assert!(e.contains(want), "{key}: {e}");
    }
    // Not a connector: refused.
    let k: DeviceId = id(&crate::common::place(&mut h, "coil", (200.0, 100.0)), "device");
    assert!(h.run("setprop", json!({"device": k.hex(), "key": "pins", "value": "4"})).is_err());
}

/// `setprop rating` reads the text into the group's typed fields and says what it read; ambiguous
/// text is asked, never guessed; text that is no rating is the note, and the device then has the
/// Checks row `no-rating`.
#[test]
fn a_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::objects::devices::{DeviceType, Protection, TripCurve};
    let mut h = H::new(7205);
    let q: DeviceId = id(&crate::common::place(&mut h, "mcb1", (100.0, 100.0)), "device");
    let r = h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "B16"})).unwrap();
    assert_eq!(r["message"], json!("Read: curve B, 16 A."), "{r}");
    assert_eq!(r["value"], json!("curve B, 16 A"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let doc = h.doc();
    let DeviceType::Protection(Protection::Mcb(b)) = &doc.devices()[&q].device_type else { panic!() };
    assert_eq!((b.curve, b.rated_current.map(|a| a.0)), (Some(TripCurve::B), Some(16.0)));
    assert!(h.doc().devices()[&q].properties.is_empty());
    // A bare number on a breaker asks for its unit, a missing curve is asked for, and a residual
    // current is refused.
    let e = h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "16"})).unwrap_err();
    assert!(e.contains("a unit for 16: A (rated current) or kA"), "{e}");
    let e = h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "16 A"})).unwrap_err();
    assert!(e.contains("curve"), "{e}");
    let e = h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "C16 30mA"})).unwrap_err();
    assert!(e.contains("residual current is not a rating of a MCB"), "{e}");
    // No rating: a note, and a warning.
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    assert!(!no_rating(&mut h));
    let r = h.run("setprop", json!({"device": q.hex(), "key": "rating", "value": "see datasheet"})).unwrap();
    assert!(r["message"].as_str().unwrap().contains("note"), "{r}");
    assert_eq!(h.doc().devices()[&q].rating_note.as_ref().map(|n| n.to_string()).as_deref(), Some("see datasheet"));
    assert!(no_rating(&mut h));
    // A fuse bank's fuse.
    let f: DeviceId = id(&crate::common::place(&mut h, "fusebank4", (200.0, 100.0)), "device");
    let r = h.run("setprop", json!({"device": f.hex(), "key": "rating.2", "value": "6.3A T"})).unwrap();
    assert_eq!(r["value"], json!("6.3 A, T"), "{r}");
    assert!(h.run("setprop", json!({"device": f.hex(), "key": "rating.9", "value": "4 A"})).is_err());
    assert!(h.run("setprop", json!({"device": f.hex(), "key": "rating", "value": "4 A"})).is_err());
}

/// The symbol says what operates the device; `setprop rating` reads a coil's voltage and power and
/// the AC-3 rating into typed fields; a voltage without AC or DC, or a current without AC-3, is
/// asked; a manual switch has no coil.
#[test]
fn a_switching_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::Current;
    use ecad_model::objects::devices::{DeviceType, OperatorKind};
    let mut h = H::new(7206);
    let k: DeviceId = id(&crate::common::place(&mut h, "coil", (100.0, 100.0)), "device");
    let kind = |h: &mut H, c: DeviceId| match &h.doc().devices()[&c].device_type {
        DeviceType::Switching(s) => Some(s.operator_kind()),
        _ => None,
    };
    assert_eq!(kind(&mut h, k), Some(OperatorKind::Coil));
    // An unrated coil has the Checks row `no-rating`; a rated one does not.
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": k.hex(), "key": "rating", "value": "24VDC AC-3 9A"})).unwrap();
    assert_eq!(r["message"], json!("Read: coil 24 V DC, AC-3 9 A."), "{r}");
    assert_eq!(r["value"], json!("coil 24 V DC, AC-3 9 A"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let doc = h.doc();
    let DeviceType::Switching(s) = &doc.devices()[&k].device_type else { panic!() };
    assert_eq!(s.control().and_then(|c| c.voltage).map(|v| (v.volts.0, v.current)), Some((24.0, Current::Dc)));
    assert_eq!(s.ac3_current.map(|a| a.0), Some(9.0));
    assert!(h.doc().devices()[&k].properties.is_empty());
    assert!(!no_rating(&mut h));
    // Ambiguous text is asked, never guessed.
    let e = h.run("setprop", json!({"device": k.hex(), "key": "rating", "value": "24 V"})).unwrap_err();
    assert!(e.contains("AC or DC"), "{e}");
    let e = h.run("setprop", json!({"device": k.hex(), "key": "rating", "value": "9 A"})).unwrap_err();
    assert!(e.contains("AC-3 9 A (AC-3 current) or Ith 9 A"), "{e}");
    // A push button is manual: no coil, and unrated is no warning.
    let s: DeviceId = id(&crate::common::place(&mut h, "pbno", (200.0, 100.0)), "device");
    assert_eq!(kind(&mut h, s), Some(OperatorKind::Manual));
    assert!(!no_rating(&mut h));
    let e = h.run("setprop", json!({"device": s.hex(), "key": "rating", "value": "24 V DC"})).unwrap_err();
    assert!(e.contains("control is not a rating of a manual switch"), "{e}");
    let r = h.run("setprop", json!({"device": s.hex(), "key": "rating", "value": "AC-3 25 A"})).unwrap();
    assert_eq!(r["value"], json!("AC-3 25 A"), "{r}");
    // An SSR's input.
    let u: DeviceId = id(&crate::common::place(&mut h, "ssrin", (300.0, 100.0)), "device");
    assert_eq!(kind(&mut h, u), Some(OperatorKind::SolidState));
    let r = h.run("setprop", json!({"device": u.hex(), "key": "rating", "value": "24 V DC"})).unwrap();
    assert_eq!(r["value"], json!("input 24 V DC"), "{r}");
}

/// A transmitter's signal is a PLC channel's own, with a measuring range and safety; a signal or a thing sensed that is in
/// no list is the person's. None of it is asked for, and retyping the supply keeps it.
#[test]
fn a_sensor_has_a_signal_a_range_and_safety_as_typed_values() {
    use ecad_model::objects::devices::{DeviceType, Output, Sensing, Sensor};
    use ecad_model::objects::plc::{AnalogSignal, ChannelSafety, Signal};
    let mut h = H::new(7209);
    let c: DeviceId = id(&crate::common::place(&mut h, "pressuretx", (100.0, 100.0)), "device");
    let sensor = |h: &mut H| match &h.doc().devices()[&c].device_type {
        DeviceType::Sensor(s) => Sensor::clone(s),
        other => panic!("{other:?}"),
    };
    let s = sensor(&mut h);
    assert_eq!((s.sensing, s.output, s.signal, s.range), (Sensing::Pressure, Output::Signal, None, None));
    assert!(!h.run("checks", json!({})).unwrap().to_string().contains("no-rating"), "nothing is asked for");
    let set = |h: &mut H, key: &str, value: &str| h.run("setprop", json!({"device": c.hex(), "key": format!("rating.{key}"), "value": value}));
    for (key, value) in [("signal", "4..20 mA"), ("range", "0..10 bar"), ("safety", "Safety"), ("supply", "24 V DC")] {
        set(&mut h, key, value).unwrap();
    }
    let s = sensor(&mut h);
    assert_eq!(s.signal, Some(Signal::AnalogIn(AnalogSignal::Current4To20)));
    assert_eq!((s.range.map(|r| r.to_string()).as_deref(), s.safety), (Some("0..10 bar"), Some(ChannelSafety::Safety)));
    set(&mut h, "signal", "io-link").unwrap();
    assert_eq!(sensor(&mut h).signal, Some(Signal::IoLink));
    // The person's own, kept as typed, also when the supply is retyped.
    for (key, value) in [("signal", "0..50 mV"), ("range", "0..100 Pulses"), ("sensing", "Humidity")] {
        set(&mut h, key, value).unwrap();
    }
    h.run("setprop", json!({"device": c.hex(), "key": "rating", "value": "12 V DC"})).unwrap();
    let s = sensor(&mut h);
    assert_eq!((s.sensing.label(), s.signal.as_ref().map(|x| x.label())), ("Humidity", Some("0..50 mV")));
    assert_eq!(s.range.map(|r| r.to_string()).as_deref(), Some("0..100 Pulses"));
    assert!(set(&mut h, "range", "ten bar").is_err());
}

/// The symbol says what a sensor senses and outputs; `setprop rating` reads a PNP sensor's supply
/// into a typed field; a voltage without AC or DC is asked; a contact or a thermocouple keeps its
/// text as the note and is not warned about.
#[test]
fn a_sensor_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::Current;
    use ecad_model::objects::devices::{DeviceType, Output, Sensing};
    let mut h = H::new(7207);
    let kind = |h: &mut H, c: DeviceId| match &h.doc().devices()[&c].device_type {
        DeviceType::Sensor(s) => Some((s.sensing.clone(), s.output)),
        _ => None,
    };
    for (symbol, want) in [
        ("prox3", (Sensing::Proximity, Output::Pnp)),
        ("floatno", (Sensing::Float, Output::Contact)),
        ("rollernc", (Sensing::Limit, Output::Contact)),
        ("interlockno", (Sensing::Interlock, Output::Contact)),
        ("tc", (Sensing::Temperature, Output::Thermocouple)),
    ] {
        let mut g = H::new(7208);
        let c: DeviceId = id(&crate::common::place(&mut g, symbol, (100.0, 100.0)), "device");
        assert_eq!(kind(&mut g, c), Some(want), "{symbol}");
    }
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    // A contact and a thermocouple are not warned about; their text is the note.
    let f: DeviceId = id(&crate::common::place(&mut h, "floatno", (200.0, 100.0)), "device");
    let t: DeviceId = id(&crate::common::place(&mut h, "tc", (300.0, 100.0)), "device");
    assert!(!no_rating(&mut h));
    let r = h.run("setprop", json!({"device": f.hex(), "key": "rating", "value": "250 V AC 5 A"})).unwrap();
    assert_eq!(r["value"], json!("250 V AC 5 A"), "{r}");
    let r = h.run("setprop", json!({"device": t.hex(), "key": "rating", "value": "K"})).unwrap();
    assert_eq!(r["value"], json!("K"), "{r}");
    assert!(h.doc().devices()[&t].rating_note.is_some());
    // An unrated PNP sensor has the Checks row `no-rating`; a rated one does not.
    let b: DeviceId = id(&crate::common::place(&mut h, "prox3", (100.0, 100.0)), "device");
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": b.hex(), "key": "rating", "value": "24VDC"})).unwrap();
    assert_eq!(r["message"], json!("Read: 24 V DC."), "{r}");
    assert_eq!(r["value"], json!("24 V DC"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let doc = h.doc();
    let DeviceType::Sensor(s) = &doc.devices()[&b].device_type else { panic!() };
    assert_eq!(s.supply.map(|v| (v.volts.0, v.current)), Some((24.0, Current::Dc)));
    assert!(h.doc().devices()[&b].properties.is_empty());
    assert!(!no_rating(&mut h));
    // Ambiguous text is asked, never guessed.
    let e = h.run("setprop", json!({"device": b.hex(), "key": "rating", "value": "24 V"})).unwrap_err();
    assert!(e.contains("AC or DC"), "{e}");
    let e = h.run("setprop", json!({"device": b.hex(), "key": "rating", "value": "24"})).unwrap_err();
    assert!(e.contains("a unit for 24"), "{e}");
}

/// `setprop rating.<p>` reads a fuse position's rating into the strip's typed field (one
/// `ModifyDevice`, nothing in its properties); text that is no fuse rating, or a position that is
/// no fuse position, is refused; the Checks row reads the field; clearing works.
#[test]
fn a_strip_fuse_position_rating_is_typed() {
    use ecad_model::Op;
    use ecad_model::objects::devices::{DeviceType, FuseClass};
    let mut h = H::new(7209);
    for i in 1..=3 {
        let x = 10.0 * f64::from(i);
        h.run("wire", json!({"points": [[x, 0.0], [x, 40.0]]})).unwrap();
    }
    let f = h.run("terminalblocks", json!({"type": "FUSE", "level": "1", "from": [0, 20], "to": [40, 20]})).unwrap();
    let x1: DeviceId = id(&f, "strip");
    let no_fuse_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-fuse-rating");
    assert!(no_fuse_rating(&mut h));
    let r = h.run("setprop", json!({"device": x1.hex(), "key": "rating.2", "value": "6,3A T"})).unwrap();
    assert_eq!(r["message"], json!("Read: 6.3 A, T."), "{r}");
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let strip = h.doc().devices()[&x1].clone();
    let DeviceType::TerminalStrip(s) = &strip.device_type else { panic!("{:?}", strip.device_type) };
    let fuse = s.fuse("2").unwrap();
    assert_eq!((fuse.rated_current.map(|a| a.0), fuse.class), (Some(6.3), Some(FuseClass::T)));
    assert!(strip.properties.keys().all(|k| !k.starts_with("rating.")), "{:?}", strip.properties);
    assert_eq!(strip.value("rating.2").as_deref(), Some("6.3 A, T"));
    // Text that is no fuse rating, and a position that is no fuse position, are refused.
    let e = h.run("setprop", json!({"device": x1.hex(), "key": "rating.1", "value": "see datasheet"})).unwrap_err();
    assert!(e.contains("is not a fuse rating"), "{e}");
    let e = h.run("setprop", json!({"device": x1.hex(), "key": "rating.1", "value": "B16"})).unwrap_err();
    assert!(e.contains("rating 'B16'"), "{e}");
    let e = h.run("setprop", json!({"device": x1.hex(), "key": "rating.9", "value": "4A"})).unwrap_err();
    assert!(e.contains("is not a fuse position"), "{e}");
    // Every fuse position rated: no Checks row.
    for p in ["1", "3"] {
        h.run("setprop", json!({"device": x1.hex(), "key": format!("rating.{p}"), "value": "4 A"})).unwrap();
    }
    assert!(!no_fuse_rating(&mut h));
    // Clearing works, also on a label that is no fuse position.
    h.run("setprop", json!({"device": x1.hex(), "key": "rating.3", "value": ""})).unwrap();
    h.run("setprop", json!({"device": x1.hex(), "key": "rating.9", "value": ""})).unwrap();
    assert_eq!(h.doc().devices()[&x1].value("rating.3"), None);
    assert!(no_fuse_rating(&mut h));
}

/// The symbol says what a motor runs on; `setprop rating` reads its nameplate into typed fields; a bare
/// number is asked, a DC voltage refused, and other text kept as the note; an unrated motor is
/// warned about.
#[test]
fn a_motor_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::{Amps, Watts};
    use ecad_model::objects::devices::{DeviceType, MotorKind, Starting};
    let mut h = H::new(7209);
    let kind = |h: &mut H, c: DeviceId| match &h.doc().devices()[&c].device_type {
        DeviceType::Motor(m) => Some(m.kind),
        _ => None,
    };
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    let m1: DeviceId = id(&crate::common::place(&mut h, "motor1", (200.0, 100.0)), "device");
    assert_eq!(kind(&mut h, m1), Some(MotorKind::SinglePhase));
    let m: DeviceId = id(&crate::common::place(&mut h, "motor3", (100.0, 100.0)), "device");
    assert_eq!(kind(&mut h, m), Some(MotorKind::ThreePhase));
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "7,5kW 15.2A Y-D"})).unwrap();
    assert_eq!(r["message"], json!("Read: 7.5 kW, 15.2 A, star-delta."), "{r}");
    assert_eq!(r["value"], json!("7.5 kW, 15.2 A, star-delta"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let doc = h.doc();
    let DeviceType::Motor(got) = &doc.devices()[&m].device_type else { panic!() };
    assert_eq!((got.rated_power, got.rated_current, got.starting), (Some(Watts(7500.0)), Some(Amps(15.2)), Some(Starting::StarDelta)));
    assert!(h.doc().devices()[&m].properties.is_empty());
    let r = h.run("setprop", json!({"device": m1.hex(), "key": "rating", "value": "0.37 kW"})).unwrap();
    assert_eq!(r["value"], json!("0.37 kW"), "{r}");
    assert!(!no_rating(&mut h));
    // Ambiguous text is asked, never guessed; a DC voltage is refused; other text is the note.
    let e = h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "7.5"})).unwrap_err();
    assert!(e.contains("a unit for 7.5: W (rated power), V (rated voltage), A (rated current)"), "{e}");
    let e = h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "7.5 kW 400 VDC"})).unwrap_err();
    assert!(e.contains("the rated voltage as a voltage"), "{e}");
    let r = h.run("setprop", json!({"device": m.hex(), "key": "rating", "value": "see datasheet"})).unwrap();
    assert_eq!(r["value"], json!("see datasheet"), "{r}");
    assert!(h.doc().devices()[&m].rating_note.is_some());
    assert!(no_rating(&mut h));
}

/// Heaters and valves are loads; `setprop rating` reads the rated power into its typed field; a
/// bare number is asked, a voltage refused, and other text kept as the note; an unrated load is
/// warned about.
#[test]
fn a_load_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::Watts;
    use ecad_model::objects::devices::{DeviceType, Load};
    let mut h = H::new(7210);
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    let v: DeviceId = id(&crate::common::place(&mut h, "valve", (200.0, 100.0)), "device");
    assert_eq!(h.doc().devices()[&v].device_type, DeviceType::Load(Load::default()));
    let e: DeviceId = id(&crate::common::place(&mut h, "heater", (100.0, 100.0)), "device");
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": e.hex(), "key": "rating", "value": "3000 W"})).unwrap();
    assert_eq!(r["message"], json!("Read: 3 kW."), "{r}");
    assert_eq!(r["value"], json!("3 kW"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    assert_eq!(h.doc().devices()[&e].device_type, DeviceType::Load(Load { rated_power: Some(Watts(3000.0)), ..Load::default() }));
    assert!(h.doc().devices()[&e].properties.is_empty());
    let r = h.run("setprop", json!({"device": v.hex(), "key": "rating", "value": "5W"})).unwrap();
    assert_eq!(r["value"], json!("5 W"), "{r}");
    assert!(!no_rating(&mut h));
    // Ambiguous text is asked, never guessed; a voltage needs AC or DC; other text is the note.
    let err = h.run("setprop", json!({"device": v.hex(), "key": "rating", "value": "5"})).unwrap_err();
    assert!(err.contains("a unit for 5: W (rated power) or A (rated current)"), "{err}");
    let err = h.run("setprop", json!({"device": v.hex(), "key": "rating", "value": "24 V"})).unwrap_err();
    assert!(err.contains("AC or DC"), "{err}");
    let r = h.run("setprop", json!({"device": v.hex(), "key": "rating", "value": "see datasheet"})).unwrap();
    assert_eq!(r["value"], json!("see datasheet"), "{r}");
    assert!(h.doc().devices()[&v].rating_note.is_some());
    assert!(no_rating(&mut h));
}

/// A lamp is created steady with no colour; `setprop rating` reads its colour, signal, rated
/// voltage and power into typed fields; a voltage without AC or DC is asked, a current refused, and
/// other text kept as the note; an unrated lamp is warned about.
#[test]
fn an_indicator_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts, Watts};
    use ecad_model::objects::devices::{DeviceType, Indicator, IndicatorColour, SignalType};
    let mut h = H::new(7211);
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    let p: DeviceId = id(&crate::common::place(&mut h, "lamp", (100.0, 100.0)), "device");
    assert_eq!(h.doc().devices()[&p].device_type, DeviceType::Indicator(Indicator::empty(SignalType::Steady)));
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "RD flashing 24VDC 2W"})).unwrap();
    assert_eq!(r["message"], json!("Read: red, flashing, 24 V DC, 2 W."), "{r}");
    assert_eq!(r["value"], json!("red, flashing, 24 V DC, 2 W"));
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let want = Indicator {
        colour: Some(IndicatorColour::Red),
        rated_voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }),
        power: Some(Watts(2.0)),
        ..Indicator::empty(SignalType::Flashing)
    };
    assert_eq!(h.doc().devices()[&p].device_type, DeviceType::Indicator(want));
    assert!(h.doc().devices()[&p].properties.is_empty());
    assert!(!no_rating(&mut h));
    // Ambiguous text is asked, never guessed; a current is refused (it is set by itself, from the
    // datasheet); other text, another conductor colour too, is the note.
    let err = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "24 V"})).unwrap_err();
    assert!(err.contains("AC or DC"), "{err}");
    let err = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "0.1 A"})).unwrap_err();
    assert!(err.contains("the rated current comes from the datasheet"), "{err}");
    let r = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "black"})).unwrap();
    assert_eq!(r["value"], json!("black"), "{r}");
    let r = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "LED"})).unwrap();
    assert_eq!(r["value"], json!("LED"), "{r}");
    assert!(h.doc().devices()[&p].rating_note.is_some());
    assert!(no_rating(&mut h));
}

/// `psu` creates a power supply and `trafo` a transformer; `setprop rating` reads input / output,
/// current and VA into typed fields; a voltage whose side is unclear is asked, W on a transformer
/// refused, other text kept as the note; an unrated supply is warned about.
#[test]
fn a_power_supply_rating_is_read_into_typed_fields() {
    use ecad_model::Op;
    use ecad_model::geometry::units::{Amps, Current, RatedVoltage, VoltAmps, Volts};
    use ecad_model::objects::devices::{DeviceType, PowerSupply, Psu, Transformer};
    let mut h = H::new(7212);
    let no_rating = |h: &mut H| h.run("checks", json!({})).unwrap().to_string().contains("no-rating");
    let p: DeviceId = id(&crate::common::place(&mut h, "psu", (100.0, 100.0)), "device");
    assert_eq!(h.doc().devices()[&p].device_type, DeviceType::PowerSupply(PowerSupply::Psu(Psu::default())));
    assert!(no_rating(&mut h));
    let r = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "230VAC/24VDC 5A"})).unwrap();
    assert_eq!(r["message"], json!("Read: 230 V AC / 24 V DC, 5 A."), "{r}");
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDevice { .. }]), "{ops:?}");
    let v = |volts, current| Some(RatedVoltage { volts: Volts(volts), current });
    let want = Psu { input: v(230.0, Current::Ac), output: v(24.0, Current::Dc), output_current: Some(Amps(5.0)), ..Psu::default() };
    assert_eq!(h.doc().devices()[&p].device_type, DeviceType::PowerSupply(PowerSupply::Psu(want)));
    assert!(!no_rating(&mut h));
    let err = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "230 V AC"})).unwrap_err();
    assert!(err.contains("input or the output"), "{err}");
    let r = h.run("setprop", json!({"device": p.hex(), "key": "rating", "value": "see datasheet"})).unwrap();
    assert_eq!(r["value"], json!("see datasheet"), "{r}");
    assert!(no_rating(&mut h));
    // A transformer: AC on both sides, VA, never W.
    let t: DeviceId = id(&crate::common::place(&mut h, "trafo", (200.0, 100.0)), "device");
    assert_eq!(h.doc().devices()[&t].device_type, DeviceType::PowerSupply(PowerSupply::Transformer(Transformer::default())));
    let r = h.run("setprop", json!({"device": t.hex(), "key": "rating", "value": "400/24 V 250 VA"})).unwrap();
    assert_eq!(r["message"], json!("Read: 400 V AC / 24 V AC, 250 VA."), "{r}");
    let want =
        Transformer { input: v(400.0, Current::Ac), output: v(24.0, Current::Ac), rated_power: Some(VoltAmps(250.0)), ..Transformer::default() };
    assert_eq!(h.doc().devices()[&t].device_type, DeviceType::PowerSupply(PowerSupply::Transformer(want)));
    let err = h.run("setprop", json!({"device": t.hex(), "key": "rating", "value": "250 W"})).unwrap_err();
    assert!(err.contains("rated power is not a rating of a transformer"), "{err}");
    let err = h.run("setprop", json!({"device": t.hex(), "key": "rating", "value": "400/24 V DC"})).unwrap_err();
    assert!(err.contains("AC on both sides"), "{err}");
}

/// A half's or pin's starter stores `mating`; a bulkhead (`rj45`) is Connector-typed and one piece;
/// a pin's side follows the stored field, not the symbol.
#[test]
fn a_connector_s_mating_is_stored_by_its_starter() {
    use ecad_electrical::connectors;
    use ecad_model::DeviceType;
    let mut h = H::new(0x72_b9);
    let mut placed = Vec::new();
    for (n, sym) in ["socket2", "pinpair", "rj45"].into_iter().enumerate() {
        let v = h.run("place", json!({"symbol": sym, "at": [40.0 + 60.0 * n as f64, 40]})).unwrap();
        placed.push((sym, id::<DeviceId>(&v, "device")));
    }
    let doc = h.doc();
    for (sym, c) in &placed {
        let DeviceType::Connector(x) = &doc.devices()[c].device_type else { panic!("{sym} is Connector-typed") };
        assert_eq!(x.mating, *sym != "rj45", "{sym}");
    }
    // The field, not the symbol: with `mating` cleared, a mating half's pins have no side.
    let (_, c) = placed[0];
    let pin = doc.connection_points().iter().find(|(_, t)| t.device() == Some(c)).map(|(t, _)| *t).unwrap();
    assert!(connectors::side_of(&doc, pin).is_some(), "a socket pin has its side");
    let mut d = doc.devices()[&c].clone();
    if let DeviceType::Connector(x) = &mut d.device_type {
        x.mating = false;
    }
    let mut cleared = doc.clone();
    cleared.edit_parts(|parts| {
        parts.devices.insert(c, d);
    });
    assert!(connectors::side_of(&cleared, pin).is_none());
}

/// `setprop`'s `contacts` and `mirror` write the typed fields as one `ModifyDevice`; a breaker's
/// auxiliaries and its table are its own; contacts and a table on a device without contacts are
/// refused; a rating edit keeps both.
#[test]
fn contacts_and_the_table_are_written_as_modify_device() {
    use ecad_model::Op;
    let mut h = H::new(0x72_ba);
    let k = id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [40, 40], "tag": "-K01"})).unwrap(), "device");
    let q = id::<DeviceId>(&h.run("place", json!({"symbol": "mcb1", "at": [80, 40]})).unwrap(), "device");
    let f = id::<DeviceId>(&h.run("place", json!({"symbol": "fuse", "at": [120, 40]})).unwrap(), "device");
    let last = |h: &mut H| h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    h.run("setprop", json!({"device": k.hex(), "key": "contacts", "value": "3p + 1no, 21/22 nc"})).unwrap();
    assert!(matches!(last(&mut h).as_slice(), [Op::ModifyDevice { id, .. }] if *id == k));
    let doc = h.doc();
    assert_eq!(ecad_electrical::references::devices::parse::offer_of(&doc, k).map(|(t, _)| t).as_deref(), Some("3P+1NO+21/22 NC"));
    assert!(!doc.devices()[&k].properties.contains_key("contacts"), "nothing in the bag");
    h.run("setprop", json!({"device": k.hex(), "key": "mirror", "value": "below"})).unwrap();
    assert_eq!(
        ecad_electrical::references::devices::parse::placement_of(&h.doc(), k),
        (ecad_electrical::references::devices::parse::Placement::Below, true)
    );
    // A rating edit keeps the contacts and the table.
    h.run("setprop", json!({"device": k.hex(), "key": "rating", "value": "coil 24 V DC"})).unwrap();
    assert!(ecad_electrical::references::devices::parse::offer_of(&h.doc(), k).is_some());
    assert!(ecad_electrical::references::devices::parse::placement_of(&h.doc(), k).1);
    // An MCB's auxiliaries, and its table.
    h.run("setprop", json!({"device": q.hex(), "key": "contacts", "value": "1NO+1NC"})).unwrap();
    assert_eq!(ecad_electrical::references::devices::parse::offer_of(&h.doc(), q).map(|(_, p)| p.len()), Some(2));
    h.run("setprop", json!({"device": q.hex(), "key": "mirror", "value": "below"})).unwrap();
    assert!(matches!(last(&mut h).as_slice(), [Op::ModifyDevice { id, .. }] if *id == q));
    assert_eq!(
        ecad_electrical::references::devices::parse::placement_of(&h.doc(), q),
        (ecad_electrical::references::devices::parse::Placement::Below, true)
    );
    // A fuse has no contacts, and so no table.
    assert!(h.run("setprop", json!({"device": f.hex(), "key": "contacts", "value": "1NO"})).is_err());
    assert!(h.run("setprop", json!({"device": f.hex(), "key": "mirror", "value": "below"})).is_err());
    // Cleared: nothing offered, the project default.
    h.run("setprop", json!({"device": k.hex(), "key": "contacts", "value": ""})).unwrap();
    h.run("setprop", json!({"device": k.hex(), "key": "mirror", "value": "default"})).unwrap();
    assert!(ecad_electrical::references::devices::parse::offer_of(&h.doc(), k).is_none());
    assert!(!ecad_electrical::references::devices::parse::placement_of(&h.doc(), k).1);
}

/// A user field is set by its number or by the name shown, and a value belongs to the number: a rename shows it under
/// the new name, and a name cleared keeps it, counted in `fieldrules`, until the field is named again.
#[test]
fn a_user_field_is_named_in_the_settings_and_a_rename_keeps_the_values() {
    let mut h = H::new(0x72_c5);
    let k = id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [40, 40]})).unwrap(), "device");
    let set = |h: &mut H, key: &str, value: serde_json::Value| h.run("setprop", json!({"device": k.hex(), "key": key, "value": value}));
    let fields = |h: &mut H| h.run("deviceprops", json!({"device": k.hex()})).unwrap()["user_fields"].clone();
    let name = |h: &mut H, field: &str, name: &str| h.run("fieldrule", json!({"field": field, "name": name})).unwrap();

    let e = set(&mut h, "user.Panel row", json!("3")).unwrap_err().to_string();
    assert!(e.contains("Panel row"), "no field has that name yet: {e}");
    name(&mut h, "device.user_1", "Panel row");
    set(&mut h, "user.panel ROW", json!("3")).unwrap();
    set(&mut h, "user.2", json!("spare")).unwrap();
    assert_eq!(fields(&mut h), json!([{"number": 1, "name": "Panel row", "value": "3"}, {"number": 2, "value": "spare"}]));

    name(&mut h, "device.user_1", "Row");
    set(&mut h, "Row", json!("4")).unwrap();
    assert!(set(&mut h, "user.Panel row", json!("5")).is_err(), "the old name is gone");
    assert!(h.doc().devices()[&k].properties.keys().all(|p| p != "Row"), "the name alone is the field, not free text");
    assert_eq!(name(&mut h, "device.user_1", "")["values"], 1, "a value nobody sees is counted");
    name(&mut h, "device.user_1", "Row");
    assert_eq!(fields(&mut h)[0], json!({"number": 1, "name": "Row", "value": "4"}));

    set(&mut h, "user.1", json!(null)).unwrap();
    assert_eq!(fields(&mut h)[0], json!({"number": 1, "name": "Row"}));
    // Two fields of one name: the number tells them apart. None is ever required.
    name(&mut h, "device.user_2", "row");
    assert!(set(&mut h, "user.Row", json!("1")).unwrap_err().to_string().contains("give the number"));
    assert!(h.run("fieldrule", json!({"field": "device.user_1", "required": "yes"})).is_err());
}

/// Cables, enclosures, loose items and pages have user fields too, each type with names of its own; one name does for
/// a type only.
#[test]
fn cables_enclosures_items_and_pages_have_user_fields_of_their_own() {
    let mut h = H::new(0x72_c7);
    for object in ["cable", "enclosure", "item", "page"] {
        h.run("fieldrule", json!({"field": format!("{object}.user_3"), "name": format!("{object} note")})).unwrap();
    }
    let read = |v: &serde_json::Value| v["user_fields"].clone();
    let is = |name: &str| json!([{"number": 3, "name": name, "value": "x"}]);
    assert_eq!(read(&h.run("pageprops", json!({"user": {"page note": "x"}})).unwrap()), is("page note"));
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    let made = h.run("enclosure", json!({"location": "+CP1", "user": {"3": "x"}})).unwrap();
    assert_eq!(read(&made), is("enclosure note"));
    let item = h.run("bomitem", json!({"description": "Sealant", "user": {"Item note": "x"}})).unwrap();
    assert_eq!(read(&item), is("item note"));
    let cleared = h.run("bomitem", json!({"item": item["item"], "set": {"user": {"3": null}}})).unwrap();
    assert_eq!(read(&cleared), json!([{"number": 3, "name": "item note"}]));
    let cable = h.run("cablenew", json!({"tag": "-W1"})).unwrap();
    h.run("setprop", json!({"cable": cable["cable"], "key": "user.cable note", "value": "x"})).unwrap();
    assert!(h.run("setprop", json!({"cable": cable["cable"], "key": "user.page note", "value": "x"})).is_err(), "a page's name is no cable's");
    assert_eq!(read(&h.run("cablelist", json!({})).unwrap()["rows"][0]), is("cable note"));
}

/// `linkdevices` links two devices once; deleting one removes its links in the same transaction and
/// undo restores them; `unlinkdevices` removes a link.
#[test]
fn devices_are_linked_and_deleting_one_removes_its_links() {
    use ecad_model::{LinkId, LinkKind};
    let mut h = H::new(0x72_c6);
    let a = id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [40, 40]})).unwrap(), "device");
    let b = id::<DeviceId>(&h.run("place", json!({"symbol": "coil", "at": [80, 40]})).unwrap(), "device");
    let v = h.run("linkdevices", json!({"kind": "mechanical_interlock", "devices": [a.hex(), b.hex()]})).unwrap();
    let link = id::<LinkId>(&v, "link");
    assert_eq!(h.doc().device_links()[&link].kind, LinkKind::MechanicalInterlock);
    assert!(h.run("linkdevices", json!({"kind": "mechanical_interlock", "devices": [b.hex(), a.hex()]})).is_err(), "once");
    assert!(h.run("linkdevices", json!({"kind": "auxiliary_block", "devices": [a.hex(), a.hex()]})).is_err(), "not to itself");
    assert!(h.run("linkdevices", json!({"kind": "glued", "devices": [a.hex(), b.hex()]})).is_err(), "an unknown kind");
    // By tag, with no kind: they belong together.
    let v = h.run("linkdevices", json!({"devices": ["-K01", "-K02"]})).unwrap();
    let by_tag = id::<LinkId>(&v, "link");
    assert_eq!(h.doc().device_links()[&by_tag].kind, LinkKind::BelongTogether);
    h.run("unlinkdevices", json!({"link": by_tag.hex()})).unwrap();
    h.run("ecaddelete", json!({"device": a.hex()})).unwrap();
    assert!(h.doc().device_links().is_empty());
    h.run("undo", json!({})).unwrap();
    assert!(h.doc().device_links().contains_key(&link), "undo restores the link with the device");
    h.run("unlinkdevices", json!({"link": link.hex()})).unwrap();
    assert!(h.doc().device_links().is_empty());
    assert!(h.run("unlinkdevices", json!({"link": link.hex()})).is_err());
}
