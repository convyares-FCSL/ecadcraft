//! The device and its type.

use ecad_model::objects::devices::{DeviceGroup, DeviceType};
use ecad_model::{Author, Definition, Device, DeviceId, IdAllocator, Ledger, ModelError, Op, Word};

/// Every group's word, and every type with its data, round-trips; the words are the stored
/// ones.
#[test]
fn device_types_round_trip_as_their_words() -> Result<(), serde_json::Error> {
    let words: Vec<&str> = DeviceGroup::ALL.iter().map(|g| g.word()).collect();
    assert_eq!(
        words,
        [
            "power_supply",
            "protection",
            "switching",
            "sensor",
            "motor",
            "load",
            "indicator",
            "terminal_strip",
            "connector",
            "plc_node",
            "plc_slot",
            "busbar",
            "general"
        ]
    );
    for g in DeviceGroup::ALL {
        let t = DeviceType::of_group(*g);
        assert_eq!(t.group(), *g);
        let text = serde_json::to_string(&t)?;
        assert!(text.contains(g.word()), "{g:?} is written as its word: {text}");
        assert_eq!(serde_json::from_str::<DeviceType>(&text)?, t);
    }
    Ok(())
}

/// A4 (model side): an unknown group, an unknown field in a group, or a device without a type
/// does not read.
#[test]
fn an_unknown_group_or_field_does_not_read() {
    for bad in [r#"{"heater":{}}"#, r#""relay""#, r#"{"protection":{"amps":10}}"#, r#"{"general":{}}"#] {
        assert!(serde_json::from_str::<DeviceType>(bad).is_err(), "{bad} must not read");
    }
    assert!(serde_json::from_str::<Device>(r#"{"properties":{},"definition":null}"#).is_err(), "a device states its type");
    assert!(
        serde_json::from_str::<Device>(r#"{"properties":{},"definition":null,"device_type":"general","kind":"x"}"#).is_err(),
        "a device has no unknown fields"
    );
}

/// A symbol's type is left out of its record when it is `general`, and written otherwise.
#[test]
fn a_symbol_writes_its_type_unless_general() -> Result<(), serde_json::Error> {
    let general = Definition { name: "x".parse().unwrap(), ..Definition::new("d".parse().unwrap()) };
    assert!(!serde_json::to_string(&general)?.contains("device_type"));
    let motor = Definition { device_type: DeviceType::of_group(DeviceGroup::Motor), ..general };
    let text = serde_json::to_string(&motor)?;
    assert!(text.contains(r#""device_type":{"motor":{"kind":"three_phase"}}"#), "{text}");
    assert_eq!(serde_json::from_str::<Definition>(&text)?, motor);
    Ok(())
}

/// A device placed from a symbol takes the type the symbol declares.
#[test]
fn a_device_takes_its_symbol_s_type() {
    let def = Definition {
        name: "psu".parse().unwrap(),
        device_type: DeviceType::of_group(DeviceGroup::PowerSupply),
        ..Definition::new("d".parse().unwrap())
    };
    let d = Device::of_definition(ecad_model::DefinitionId(7), &def, Default::default());
    assert_eq!(d.device_type.group(), DeviceGroup::PowerSupply);
    assert_eq!(d.definition, Some(ecad_model::DefinitionId(7)));
}

/// `ModifyDevice` changes the whole device, undoes exactly, and refuses a `before` that is not
/// the device.
#[test]
fn modify_device_changes_the_type_and_undoes() {
    let mut ids = IdAllocator::seeded(9);
    let mut l = Ledger::new(1);
    let c: DeviceId = ids.fresh();
    let before = Device { device_type: DeviceType::General, ..Device::default() };
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    let after = Device { device_type: DeviceType::of_group(DeviceGroup::Protection), ..before.clone() };
    let op = Op::ModifyDevice { id: c, before: before.clone(), after: after.clone() };
    assert_eq!(op.name(), "ModifyDevice");
    assert_eq!(op.inverse(), Op::ModifyDevice { id: c, before: after.clone(), after: before.clone() });
    l.commit(Author::User, "retype", vec![op]).unwrap();
    assert_eq!(l.document().devices()[&c], after);
    l.undo(Author::User).unwrap();
    assert_eq!(l.document().devices()[&c], before);
    let wrong = Op::ModifyDevice { id: c, before: after.clone(), after: before };
    assert!(matches!(l.commit(Author::User, "stale", vec![wrong]), Err(ModelError::Precondition(_))));
}

/// The tag and its fixed flag are fields; a device's bag never holds
/// them, `SetProperty` refuses them on a device, and a file's tag is validated text.
#[test]
fn the_tag_is_a_field_not_a_property() {
    let mut ids = IdAllocator::seeded(11);
    let mut l = Ledger::new(11);
    let c: DeviceId = ids.fresh();
    let mut bagged = Device::default();
    bagged.properties.insert("tag".into(), "-K01".into());
    assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "a bag holding tag is refused");
    l.commit(
        Author::User,
        "add",
        vec![Op::CreateDevice { id: c, device: Device::default().with_tag(Some("-K01"), ecad_model::naming::tag::TagState::Automatic) }],
    )
    .unwrap();
    assert_eq!(l.document().components_tagged("K1"), vec![c], "the field is indexed");
    let set = ecad_model::ObjectRef::Device(c);
    let op = Op::SetProperty { object: set, key: "tag".into(), before: None, after: Some("yes".into()) };
    assert!(matches!(l.commit(Author::User, "set", vec![op]), Err(ModelError::Precondition(_))), "tag");
    let hidden =
        format!(r#"{{"tag":{{"state":"automatic","tag":"-K{}01"}},"properties":{{}},"definition":null,"device_type":"general"}}"#, '\u{202e}');
    assert!(serde_json::from_str::<Device>(&hidden).is_err(), "a bidi character in a tag does not read");
    assert_eq!(Device::default().with_tag(Some("-K02"), ecad_model::naming::tag::TagState::Automatic).value("tag").as_deref(), Some("-K02"));
}

/// Description, part number, maker and article number are
/// fields; a device's bag never holds their keys, `SetProperty` refuses them, the values are
/// validated text, and `setprop`'s keys route to them.
#[test]
fn the_text_fields_are_fields_not_properties() {
    use ecad_model::TextField;
    let mut ids = IdAllocator::seeded(12);
    let mut l = Ledger::new(12);
    let c: DeviceId = ids.fresh();
    for f in TextField::ALL {
        let mut bagged = Device::default();
        bagged.properties.insert(f.key().into(), "x".into());
        assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "{}: a bag holding it is refused", f.key());
    }
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: Device::default() }]).unwrap();
    for f in TextField::ALL {
        let op = Op::SetProperty { object: ecad_model::ObjectRef::Device(c), key: f.key().into(), before: None, after: Some("x".into()) };
        assert!(matches!(l.commit(Author::User, "set", vec![op]), Err(ModelError::Precondition(_))), "{}", f.key());
    }
    let mut d = Device::default();
    for (f, v) in TextField::ALL.into_iter().zip(["Main pump"]) {
        d.set_value(f.key(), Some(v)).unwrap();
        assert_eq!(d.text(f), Some(v));
        assert_eq!(d.get(f.key()), Some(v));
        assert_eq!(d.value(f.key()).as_deref(), Some(v));
    }
    assert!(d.properties.is_empty(), "set_value routes the keys to the fields");
    // Too long, or a hidden character: refused; blank clears.
    assert!(d.with_text(TextField::Description, Some(&"d".repeat(256))).is_ok());
    assert!(d.with_text(TextField::Description, Some(&"d".repeat(257))).is_err());
    assert!(d.with_text(TextField::Description, Some("UK\u{200b}2,5")).is_err());
    assert_eq!(d.with_text(TextField::Description, Some("  ")).unwrap().description, None);
    let hidden = r#"{"tag":null,"tag_state":"automatic","description":"Pu\u202emp","properties":{},"definition":null,"device_type":"general"}"#;
    assert!(serde_json::from_str::<Device>(hidden).is_err(), "a bidi character in a description does not read");
}

/// A device's location and function are list ids with a `fixed` flag;
/// a device's bag never holds `location` or `function`, `SetProperty` refuses them and their flags,
/// and `setprop`'s keys read and set the fields.
#[test]
fn location_and_function_are_fields_with_fixed() {
    use ecad_model::{FunctionId, LocationId};
    let mut ids = IdAllocator::seeded(13);
    let mut l = Ledger::new(13);
    let c: DeviceId = ids.fresh();
    for key in ["location", "function"] {
        let mut bagged = Device::default();
        bagged.properties.insert(key.into(), "0".repeat(32));
        assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "{key}: a bag holding it is refused");
    }
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: Device::default() }]).unwrap();
    for key in ["location", "function"] {
        let op = Op::SetProperty { object: ecad_model::ObjectRef::Device(c), key: key.into(), before: None, after: Some("x".into()) };
        assert!(matches!(l.commit(Author::User, "set", vec![op]), Err(ModelError::Precondition(_))), "{key}");
    }
    // `set_value` reads an entry's id; a value set that way is typed, so manual.
    let loc = LocationId(0xabc);
    let mut d = Device::default();
    d.set_value("location", Some(&loc.hex())).unwrap();
    d.set_value("function", Some(&FunctionId(0xdef).hex())).unwrap();
    use ecad_model::document::book::Place;
    assert_eq!((d.location, d.function), (Place::Manual(loc), Place::Manual(FunctionId(0xdef))));
    assert!(d.properties.is_empty());
    assert_eq!(d.value("location"), Some(loc.hex()));
    // A location a box proposed stays proposed until it is set by hand.
    let proposed = Device { location: Place::Proposed(loc), ..d.clone() };
    assert!(proposed.location.is_proposed() && proposed.location.id() == Some(loc));
    let mut hand = proposed.clone();
    hand.set_value("location", Some(&loc.hex())).unwrap();
    assert_eq!(hand.location, Place::Manual(loc), "set by hand takes a proposed location");
    assert!(d.only_place_differs(&Device::default()) && !d.only_text_differs(&Device::default()));
    let json = serde_json::to_value(&d).unwrap();
    assert_eq!(json["location"], serde_json::json!({"state": "manual", "id": loc.hex()}));
    let read: Device = serde_json::from_value(json).unwrap();
    assert_eq!(read, d, "the fields round-trip");
    let mut stateless = serde_json::to_value(&d).unwrap();
    stateless["location"] = serde_json::json!({"state": "manual"});
    assert!(serde_json::from_value::<Device>(stateless).is_err(), "a state without its entry does not read");
}

/// A connector's family, pins, pin names, half parts are
/// its type's data, strict on read and checked by the invariant; the keys are
/// never in a device's bag and `setprop`'s keys read them.
#[test]
fn a_connector_s_data_is_its_type_s() {
    use ecad_model::objects::devices::{Connector, ConnectorFamily, PinCount, PinName};
    let mut x = Connector::of_family(ConnectorFamily::listed("dsub"));
    x.pins = PinCount::new(9);
    x.pin_names = ["L", "N", "PE"].map(|n| PinName::new(n).unwrap()).to_vec();
    x.pin_descriptions.insert(PinName::new("L").unwrap(), "24 V supply".parse().unwrap());
    x.plug.manufacturer = None;
    x.plug.manufacturer_part_no = "PLG-9".parse().ok();
    let d = Device { device_type: DeviceType::Connector(Box::new(x.clone())), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"connector": {"family": "dsub", "pins": 9, "pin_names": ["L", "N", "PE"], "pin_descriptions": {"L": "24 V supply"}, "plug": {"manufacturer_part_no": "PLG-9"}}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    for bad in [
        serde_json::json!({"connector": {"family": "D sub"}}),
        serde_json::json!({"connector": {"family": "plain", "colour": "red"}}),
        serde_json::json!({"connector": {"family": "plain", "pins": 0}}),
        serde_json::json!({"connector": {"family": "plain", "plug": {"colour": "red"}}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(d.value("pins").as_deref(), Some("9"));
    assert_eq!(d.value("pin_names").as_deref(), Some("L,N,PE"));
    assert_eq!(d.value("pin.L.description").as_deref(), Some("24 V supply"));
    assert_eq!(d.value("half.p.manufacturer_part_no").as_deref(), Some("PLG-9"));
    assert_eq!(d.value("half.s.manufacturer_part_no"), None);
    // The invariant: a half in metres and a name twice are refused; the keys never sit in a bag.
    let mut ids = IdAllocator::seeded(14);
    let mut l = Ledger::new(14);
    let c: DeviceId = ids.fresh();
    let mut twice = x.clone();
    twice.pin_names.push(PinName::new("pe").unwrap());
    let bad = Device { device_type: DeviceType::Connector(Box::new(twice)), ..Device::default() };
    assert!(l.commit(Author::User, "twice", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    let mut metres = x.clone();
    metres.plug.unit = Some(ecad_model::objects::loose_part::ItemUnit::Metres);
    let bad = Device { device_type: DeviceType::Connector(Box::new(metres)), ..Device::default() };
    assert!(l.commit(Author::User, "metres", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    for key in ["pins", "pin_names", "half.s.manufacturer"] {
        let mut bagged = Device::default();
        bagged.properties.insert(key.into(), "1".into());
        assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "{key}");
    }
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// Whether a connector has mating halves is its stored `mating`,
/// written only when set; a one-piece connector leaves it out.
#[test]
fn a_connector_s_mating_is_stored() {
    use ecad_model::objects::devices::{Connector, ConnectorFamily};
    let one_piece = DeviceType::Connector(Box::new(Connector::of_family(ConnectorFamily::listed("rj45"))));
    assert_eq!(serde_json::to_value(&one_piece).unwrap(), serde_json::json!({"connector": {"family": "rj45"}}));
    let mating = DeviceType::Connector(Box::new(Connector { mating: true, ..Connector::of_family(ConnectorFamily::listed("m12")) }));
    let json = serde_json::to_value(&mating).unwrap();
    assert_eq!(json, serde_json::json!({"connector": {"family": "m12", "mating": true}}));
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), mating, "round-trips");
    assert!(serde_json::from_value::<DeviceType>(serde_json::json!({"connector": {"family": "m12", "mating": "yes"}})).is_err());
}

/// A protective device's rating is typed fields
/// per kind, shown from them; the note is separate; a bad value or a rating in a bag is refused.
#[test]
fn a_protective_device_s_rating_is_typed() {
    use ecad_model::geometry::units::{Amps, KiloAmps};
    use ecad_model::objects::devices::{Breaker, Fuse, FuseBank, Protection, RatingNote, TripCurve};
    let mcb = Protection::Mcb(Breaker {
        rated_current: Some(Amps(16.0)),
        curve: Some(TripCurve::B),
        breaking: Some(KiloAmps(6.0)),
        poles: None,
        ..Breaker::default()
    });
    let d = Device { device_type: DeviceType::Protection(mcb.clone()), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(json, serde_json::json!({"protection": {"mcb": {"rated_current": 16.0, "curve": "b", "breaking": 6.0}}}));
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(d.value("rating").as_deref(), Some("curve B, 16 A, 6 kA"));
    assert!(!d.has_no_rating());
    for bad in [
        serde_json::json!({"protection": {"mcb": {"curve": "x"}}}),
        serde_json::json!({"protection": {"fuse": {"curve": "b"}}}),
        serde_json::json!({"protection": {"breaker": {}}}),
        serde_json::json!({"protection": {"rcd": {"residual": "30"}}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // A note is shown when nothing is typed, and is not a rating.
    let noted = Device {
        device_type: DeviceType::Protection(Protection::Mcb(Breaker::default())),
        rating_note: Some(RatingNote::new("see datasheet").unwrap()),
        ..Device::default()
    };
    assert_eq!(noted.value("rating").as_deref(), Some("see datasheet"));
    assert!(noted.has_no_rating());
    // A general device has no rating fields: its note is all it has, and no warning.
    let general = Device { rating_note: Some(RatingNote::new("24 V").unwrap()), ..Device::default() };
    assert!(!general.has_no_rating());
    // A fuse bank's output: `rating.<n>`.
    let mut bank = FuseBank::default();
    bank.outputs.insert(3, Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() });
    let b = Device { device_type: DeviceType::Protection(Protection::FuseBank(bank)), ..Device::default() };
    assert_eq!(b.value("rating.3").as_deref(), Some("4 A"));
    assert_eq!(b.value("rating.2"), None);
    // The invariant: out of range, or a rating in a bag, is refused.
    let mut ids = IdAllocator::seeded(15);
    let mut l = Ledger::new(15);
    let c: DeviceId = ids.fresh();
    let wild = Protection::Fuse(ecad_model::objects::devices::SingleFuse {
        rating: Fuse { rated_current: Some(Amps(-1.0)), ..Fuse::default() },
        serves: None,
    });
    let bad = Device { device_type: DeviceType::Protection(wild), ..Device::default() };
    assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    for key in ["rating", "rating.3"] {
        let mut bagged = Device { device_type: DeviceType::Protection(Protection::default()), ..Device::default() };
        bagged.properties.insert(key.into(), "4 A".into());
        assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "{key}");
    }
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A switching device's operator, control rating
/// and AC-3 rating are typed fields, shown from them; only a coil or an SSR without them has no
/// rating; a bad value is refused.
#[test]
fn a_switching_device_s_rating_is_typed() {
    use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts, Watts};
    use ecad_model::objects::devices::{Control, Operator, OperatorKind, RatingNote, Switching};
    let k = Switching {
        operator: Operator::Coil(Control { voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }), power: Some(Watts(3.0)) }),
        ac3_current: Some(Amps(9.0)),
        ac3_power: Some(Watts(4000.0)),
        ..Switching::default()
    };
    let d = Device { device_type: DeviceType::Switching(k), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"switching": {"operator": {"coil": {"voltage": {"volts": 24.0, "current": "dc"}, "power": 3.0}}, "ac3_current": 9.0, "ac3_power": 4000.0}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(d.value("rating").as_deref(), Some("coil 24 V DC, 3 W, AC-3 9 A, 4 kW"));
    assert!(!d.has_no_rating());
    for bad in [
        serde_json::json!({"switching": {}}),
        serde_json::json!({"switching": {"operator": "foot"}}),
        serde_json::json!({"switching": {"operator": "manual", "coil_voltage": 24}}),
        serde_json::json!({"switching": {"operator": {"coil": {"voltage": {"volts": 24.0, "current": "ac/dc"}}}}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated coil has no rating, also with a note; an unrated push button is not warned about.
    let coil = Device {
        device_type: DeviceType::Switching(OperatorKind::Coil.empty()),
        rating_note: Some(RatingNote::new("see datasheet").unwrap()),
        ..Device::default()
    };
    assert!(coil.has_no_rating());
    assert_eq!(coil.value("rating").as_deref(), Some("see datasheet"));
    assert!(Device { device_type: DeviceType::Switching(OperatorKind::SolidState.empty()), ..Device::default() }.has_no_rating());
    let button = Device { device_type: DeviceType::Switching(OperatorKind::Manual.empty()), ..Device::default() };
    assert!(!button.has_no_rating());
    assert_eq!(serde_json::to_value(&button.device_type).unwrap(), serde_json::json!({"switching": {"operator": "manual"}}));
    // The invariant: out of range is refused.
    let mut ids = IdAllocator::seeded(16);
    let mut l = Ledger::new(16);
    let c: DeviceId = ids.fresh();
    let wild = Switching { ac3_current: Some(Amps(f64::NAN)), ..Switching::default() };
    let bad = Device { device_type: DeviceType::Switching(wild), ..Device::default() };
    assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A sensor's sensing, output and supply are
/// typed fields, shown from them; only a powered (PNP or NPN) sensor without a supply has no
/// rating; a supply on a contact, or out of range, is refused.
#[test]
fn a_sensor_s_rating_is_typed() {
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
    use ecad_model::objects::devices::{Output, RatingNote, Sensing, Sensor};
    let v24 = RatedVoltage { volts: Volts(24.0), current: Current::Dc };
    let b = Sensor { sensing: Sensing::Proximity, output: Output::Pnp, supply: Some(v24), ..Sensor::default() };
    let d = Device { device_type: DeviceType::Sensor(Box::new(b)), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(json, serde_json::json!({"sensor": {"sensing": "proximity", "output": "pnp", "supply": {"volts": 24.0, "current": "dc"}}}));
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(d.value("rating").as_deref(), Some("24 V DC"));
    assert!(!d.has_no_rating());
    for bad in [
        serde_json::json!({"sensor": {}}),
        serde_json::json!({"sensor": {"sensing": "smell", "output": "pnp"}}),
        serde_json::json!({"sensor": {"sensing": "float", "output": "relay"}}),
        serde_json::json!({"sensor": {"sensing": "float", "output": "contact", "range": "4-20"}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated PNP sensor has no rating, also with a note; an unrated contact is not warned about.
    let prox = Device {
        device_type: DeviceType::Sensor(Box::new(Sensor::empty(Sensing::Proximity, Output::Npn))),
        rating_note: Some(RatingNote::new("see datasheet").unwrap()),
        ..Device::default()
    };
    assert!(prox.has_no_rating());
    assert_eq!(prox.value("rating").as_deref(), Some("see datasheet"));
    let float = Device { device_type: DeviceType::Sensor(Box::new(Sensor::empty(Sensing::Float, Output::Contact))), ..Device::default() };
    assert!(!float.has_no_rating());
    assert!(
        !Device { device_type: DeviceType::Sensor(Box::new(Sensor::empty(Sensing::Temperature, Output::Thermocouple))), ..Device::default() }
            .has_no_rating()
    );
    // The invariant: a supply on a contact, or out of range, is refused.
    let mut ids = IdAllocator::seeded(17);
    let mut l = Ledger::new(17);
    for wild in [
        Sensor { supply: Some(v24), ..Sensor::empty(Sensing::Float, Output::Contact) },
        Sensor { supply: Some(RatedVoltage { volts: Volts(f64::NAN), current: Current::Dc }), ..Sensor::empty(Sensing::Proximity, Output::Pnp) },
    ] {
        let c: DeviceId = ids.fresh();
        let bad = Device { device_type: DeviceType::Sensor(Box::new(wild)), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A strip's fuse position ratings are typed fields of its fuse blocks, shown from them (`rating.<p>`); an unknown
/// field, a value out of range, two blocks with one label, or a `rating.<p>` left in the strip's properties is refused.
#[test]
fn a_strip_s_fuse_position_ratings_are_typed() {
    use ecad_model::geometry::units::Amps;
    use ecad_model::objects::devices::{BlockFunction, Fuse, FuseClass, PositionLabel, StripItem, TerminalBlock, TerminalStrip, TerminalTypeRef};
    use ecad_model::{LibraryId, StripItemId};
    let fuse_type = TerminalTypeRef::of(LibraryId(1), "terminal_block_fuse");
    let block = |label: &str, f: Fuse| TerminalBlock {
        function: BlockFunction::Fuse(f),
        ..TerminalBlock::new(PositionLabel::new(label).unwrap(), fuse_type)
    };
    let strip = |blocks: Vec<TerminalBlock>| Device {
        device_type: DeviceType::TerminalStrip(TerminalStrip {
            items: blocks.into_iter().zip(5u128..).map(|(b, n)| StripItem::block(StripItemId(n), b)).collect(),
            ..TerminalStrip::default()
        }),
        ..Device::default()
    };
    let rated = Fuse { rated_current: Some(Amps(6.3)), class: Some(FuseClass::T), ..Fuse::default() };
    let d = strip(vec![block("3", rated.clone()), block("4", Fuse::default())]);
    let json = serde_json::to_value(&d.device_type).unwrap();
    let kind = &json["terminal_strip"]["items"][0]["kind"]["terminal_block"];
    assert_eq!((&kind["label"], &kind["function"]), (&serde_json::json!("3"), &serde_json::json!({"fuse": {"rated_current": 6.3, "class": "t"}})));
    assert_eq!(serde_json::from_value::<DeviceType>(json.clone()).unwrap(), d.device_type, "round-trips");
    assert_eq!(serde_json::to_value(DeviceType::TerminalStrip(TerminalStrip::default())).unwrap(), serde_json::json!({"terminal_strip": {}}));
    assert_eq!(d.value("rating.3").as_deref(), Some("6.3 A, T"));
    assert_eq!((d.value("rating.4"), d.value("rating")), (None, None), "a fuse with no value set is not rated");
    assert!(!d.has_no_rating(), "a strip itself is not warned about");
    let with = |path: &str, v: serde_json::Value| {
        let mut j = json.clone();
        *j.pointer_mut(&format!("/terminal_strip/items/0/kind/terminal_block/{path}")).unwrap() = v;
        j
    };
    for bad in [
        serde_json::json!({"terminal_strip": {"accepts": []}}),
        with("function", serde_json::json!({"fuse": {"curve": "b"}})),
        with("label", serde_json::json!(" 3")),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // The invariant: a value out of range, one label twice, or the old property is refused.
    let mut ids = IdAllocator::seeded(19);
    let mut l = Ledger::new(19);
    let mut old = d.clone();
    old.properties.insert("rating.3".into(), "4 A".into());
    let wild = strip(vec![block("1", Fuse { rated_current: Some(Amps(-1.0)), ..Fuse::default() })]);
    for bad in [wild, strip(vec![block("1", rated.clone()), block("1", rated)]), old] {
        let c: DeviceId = ids.fresh();
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A DC motor is written as one and offers the fields its plate has, none of an AC motor's.
#[test]
fn a_dc_motor_has_its_own_fields() -> Result<(), serde_json::Error> {
    use ecad_model::geometry::units::{Amps, Volts, Watts};
    use ecad_model::objects::devices::{Motor, MotorKind};
    let m =
        Motor { rated_power: Some(Watts(250.0)), rated_voltage: Some(Volts(24.0)), rated_current: Some(Amps(13.0)), ..Motor::empty(MotorKind::Dc) };
    let t = DeviceType::Motor(m);
    let json = serde_json::to_value(&t)?;
    assert_eq!(json, serde_json::json!({"motor": {"kind": "dc", "rated_power": 250.0, "rated_voltage": 24.0, "rated_current": 13.0}}));
    assert_eq!(serde_json::from_value::<DeviceType>(json)?, t);
    let words: Vec<&str> = t.rating_fields().map(|f| f.word).collect();
    assert_eq!(words, ["power", "voltage", "current", "speed", "efficiency", "duty", "insulation_class", "ip_rating"]);
    assert_eq!(DeviceType::Motor(Motor::empty(MotorKind::ThreePhase)).rating_fields().count(), 13, "an AC motor has them all");
    Ok(())
}

/// A motor's kind and nameplate are typed
/// fields, shown from them; a motor with none of them set has no rating; a value out of range is
/// refused.
#[test]
fn a_motor_s_rating_is_typed() {
    use ecad_model::geometry::units::{Amps, Hertz, Percent, Volts, Watts};
    use ecad_model::objects::devices::{Motor, MotorKind, RatingNote, Starting};
    let m = Motor {
        rated_power: Some(Watts(7500.0)),
        rated_voltage: Some(Volts(400.0)),
        rated_current: Some(Amps(15.2)),
        rated_frequency: Some(ecad_model::objects::devices::RatedFrequency::One(Hertz(50.0))),
        power_factor: Some(0.85),
        efficiency: Some(Percent(91.0)),
        starting: Some(Starting::StarDelta),
        ..Motor::empty(MotorKind::ThreePhase)
    };
    let d = Device { device_type: DeviceType::Motor(m), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"motor": {"kind": "three_phase", "rated_power": 7500.0, "rated_voltage": 400.0, "rated_current": 15.2, "rated_frequency": 50.0, "power_factor": 0.85, "efficiency": 91.0, "starting": "star_delta"}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(d.value("rating").as_deref(), Some("7.5 kW, 400 V, 15.2 A, 50 Hz, cos φ 0.85, eff 91 %, star-delta"));
    assert!(!d.has_no_rating());
    for bad in [
        serde_json::json!({"motor": {}}),
        serde_json::json!({"motor": {"kind": "two_phase"}}),
        serde_json::json!({"motor": {"kind": "three_phase", "starting": "wye"}}),
        serde_json::json!({"motor": {"kind": "three_phase", "voltage": 400.0}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated motor has no rating, also with a note.
    let unrated = Device {
        device_type: DeviceType::Motor(Motor::empty(MotorKind::SinglePhase)),
        rating_note: Some(RatingNote::new("IE3").unwrap()),
        ..Device::default()
    };
    assert!(unrated.has_no_rating());
    assert_eq!(unrated.value("rating").as_deref(), Some("IE3"));
    // The invariant: a value out of range or not a number is refused.
    let mut ids = IdAllocator::seeded(18);
    let mut l = Ledger::new(18);
    for wild in [
        Motor { power_factor: Some(1.5), ..Motor::empty(MotorKind::ThreePhase) },
        Motor { rated_power: Some(Watts(f64::NAN)), ..Motor::empty(MotorKind::ThreePhase) },
        Motor { rated_frequency: Some(ecad_model::objects::devices::RatedFrequency::One(Hertz(50.0))), ..Motor::empty(MotorKind::Dc) },
        Motor { starting: Some(Starting::StarDelta), ..Motor::empty(MotorKind::Dc) },
        Motor { efficiency: Some(Percent(0.0)), ..Motor::empty(MotorKind::SinglePhase) },
    ] {
        let c: DeviceId = ids.fresh();
        let bad = Device { device_type: DeviceType::Motor(wild), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A load's rated power is a typed field, shown
/// from it; a load without it has no rating; a power out of range is refused.
#[test]
fn a_load_s_rating_is_typed() {
    use ecad_model::geometry::units::Watts;
    use ecad_model::objects::devices::{Load, RatingNote};
    let d = Device { device_type: DeviceType::Load(Load { rated_power: Some(Watts(3000.0)), ..Load::default() }), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(json, serde_json::json!({"load": {"rated_power": 3000.0}}));
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(serde_json::to_value(DeviceType::Load(Load::default())).unwrap(), serde_json::json!({"load": {}}));
    assert_eq!(d.value("rating").as_deref(), Some("3 kW"));
    assert!(!d.has_no_rating());
    for bad in [serde_json::json!({"load": {"voltage": 24.0}}), serde_json::json!({"load": {"rated_power": "3 kW"}})] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated load has no rating, also with a note.
    let unrated =
        Device { device_type: DeviceType::Load(Load::default()), rating_note: Some(RatingNote::new("see datasheet").unwrap()), ..Device::default() };
    assert!(unrated.has_no_rating());
    assert_eq!(unrated.value("rating").as_deref(), Some("see datasheet"));
    // The invariant: a power out of range or not a number is refused.
    let mut ids = IdAllocator::seeded(17);
    let mut l = Ledger::new(17);
    for wild in [Load { rated_power: Some(Watts(0.0)), ..Load::default() }, Load { rated_power: Some(Watts(f64::NAN)), ..Load::default() }] {
        let c: DeviceId = ids.fresh();
        let bad = Device { device_type: DeviceType::Load(wild), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// An indicator's signal is stored, and its
/// colour, rated voltage and power are typed fields, shown from them; an indicator with none of
/// them has no rating; a value out of range is refused.
#[test]
fn an_indicator_s_rating_is_typed() {
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts, Watts};
    use ecad_model::objects::devices::{Indicator, IndicatorColour, RatingNote, SignalType};
    let i = Indicator {
        colour: Some(IndicatorColour::Red),
        rated_voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }),
        power: Some(Watts(2.0)),
        ..Indicator::empty(SignalType::Flashing)
    };
    let d = Device { device_type: DeviceType::Indicator(i), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"indicator": {"signal": "flashing", "colour": "red", "rated_voltage": {"volts": 24.0, "current": "dc"}, "power": 2.0}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(serde_json::to_value(DeviceType::of_group(DeviceGroup::Indicator)).unwrap(), serde_json::json!({"indicator": {"signal": "steady"}}));
    assert_eq!(d.value("rating").as_deref(), Some("red, flashing, 24 V DC, 2 W"));
    assert!(!d.has_no_rating());
    for bad in [
        serde_json::json!({"indicator": {}}),
        serde_json::json!({"indicator": {"signal": "blinking"}}),
        serde_json::json!({"indicator": {"signal": "steady", "colour": "black"}}),
        serde_json::json!({"indicator": {"signal": "steady", "rated_voltage": 24.0}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated indicator has no rating, also with a note.
    let unrated = Device {
        device_type: DeviceType::Indicator(Indicator::empty(SignalType::Steady)),
        rating_note: Some(RatingNote::new("LED").unwrap()),
        ..Device::default()
    };
    assert!(unrated.has_no_rating());
    assert_eq!(unrated.value("rating").as_deref(), Some("LED"));
    // The invariant: a value out of range or not a number is refused.
    let mut ids = IdAllocator::seeded(16);
    let mut l = Ledger::new(16);
    for wild in [
        Indicator { power: Some(Watts(0.0)), ..Indicator::empty(SignalType::Steady) },
        Indicator { rated_voltage: Some(RatedVoltage { volts: Volts(f64::NAN), current: Current::Ac }), ..Indicator::empty(SignalType::Steady) },
    ] {
        let c: DeviceId = ids.fresh();
        let bad = Device { device_type: DeviceType::Indicator(wild), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A power supply and a transformer each
/// carry their own typed fields, shown from them; a transformer cannot hold watts or a DC voltage;
/// one with none of them has no rating; a value out of range is refused.
#[test]
fn a_power_supply_s_rating_is_typed() {
    use ecad_model::geometry::units::{Amps, Current, RatedVoltage, VoltAmps, Volts, Watts};
    use ecad_model::objects::devices::{PowerSupply, Psu, RatingNote, Transformer};
    let v = |volts, current| Some(RatedVoltage { volts: Volts(volts), current });
    let psu = Psu {
        input: v(230.0, Current::Ac),
        output: v(24.0, Current::Dc),
        output_current: Some(Amps(5.0)),
        output_power: Some(Watts(120.0)),
        ..Psu::default()
    };
    let d = Device { device_type: DeviceType::PowerSupply(PowerSupply::Psu(psu)), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"power_supply": {"psu": {"input": {"volts": 230.0, "current": "ac"}, "output": {"volts": 24.0, "current": "dc"}, "output_current": 5.0, "output_power": 120.0}}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    assert_eq!(serde_json::to_value(DeviceType::of_group(DeviceGroup::PowerSupply)).unwrap(), serde_json::json!({"power_supply": {"psu": {}}}));
    assert_eq!(d.value("rating").as_deref(), Some("230 V AC / 24 V DC, 5 A, 120 W"));
    assert!(!d.has_no_rating());
    let t = Transformer { input: v(400.0, Current::Ac), output: v(24.0, Current::Ac), rated_power: Some(VoltAmps(250.0)), ..Transformer::default() };
    assert_eq!(t.ratio(), Some(400.0 / 24.0));
    let td = Device { device_type: DeviceType::PowerSupply(PowerSupply::Transformer(t)), ..Device::default() };
    assert_eq!(td.value("rating").as_deref(), Some("400 V AC / 24 V AC, 250 VA"));
    for bad in [
        serde_json::json!({"power_supply": {}}),
        serde_json::json!({"power_supply": {"battery": {}}}),
        serde_json::json!({"power_supply": {"transformer": {"output_power": 100.0}}}),
        serde_json::json!({"power_supply": {"psu": {"rated_power": 100.0}}}),
        serde_json::json!({"power_supply": {"psu": {"output": 24.0}}}),
    ] {
        assert!(serde_json::from_value::<DeviceType>(bad.clone()).is_err(), "{bad}");
    }
    // An unrated supply has no rating, also with a note.
    let unrated = Device {
        device_type: DeviceType::PowerSupply(PowerSupply::Transformer(Transformer::default())),
        rating_note: Some(RatingNote::new("see datasheet").unwrap()),
        ..Device::default()
    };
    assert!(unrated.has_no_rating());
    assert_eq!(unrated.value("rating").as_deref(), Some("see datasheet"));
    // The invariant: a value out of range or not a number, or a DC transformer, is refused.
    let mut ids = IdAllocator::seeded(17);
    let mut l = Ledger::new(17);
    for wild in [
        PowerSupply::Psu(Psu { output_current: Some(Amps(0.0)), ..Psu::default() }),
        PowerSupply::Psu(Psu { output: v(f64::NAN, Current::Dc), ..Psu::default() }),
        PowerSupply::Transformer(Transformer { output: v(24.0, Current::Dc), ..Transformer::default() }),
    ] {
        let c: DeviceId = ids.fresh();
        let bad = Device { device_type: DeviceType::PowerSupply(wild), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    let c: DeviceId = ids.fresh();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: td }]).unwrap();
}

/// Every protection that has contacts keeps what it says of its contact table under the names a switching device does, and refuses what
/// it does not know; a fuse has neither.
#[test]
fn a_protection_keeps_its_contact_table_as_a_switching_device_does() {
    use ecad_model::objects::devices::ProtectionKind as K;
    let table =
        serde_json::json!({"contact_table": {"at": {"dx": 12.0, "dy": -30.0}}, "contact_table_descriptions": "shown", "contact_table_rows": "all"});
    let coil = serde_json::json!({"operator": {"coil": {}}, "contact_table": "right"});
    assert!(serde_json::from_value::<ecad_model::objects::devices::Switching>(coil).is_ok());
    for kind in [K::Mcb, K::Rcd, K::Rcbo, K::MotorBreaker, K::Overload, K::ElectronicProtector] {
        let mut json = serde_json::to_value(kind.empty()).unwrap();
        let (_, fields) = json.as_object_mut().unwrap().iter_mut().next().unwrap();
        fields.as_object_mut().unwrap().extend(table.as_object().unwrap().clone());
        let p: ecad_model::objects::devices::Protection = serde_json::from_value(json.clone()).unwrap();
        assert!(p.table().unwrap().place.is_some() && p.table().unwrap().rows.is_some(), "{kind:?}");
        assert_eq!(serde_json::to_value(&p).unwrap(), json, "{kind:?}: as it was");
        // No rating, so clearing that keeps it; one far off is refused.
        assert!(p.is_unrated() && p.unrated() == p && p.problem().is_none(), "{kind:?}");
        let (_, fields) = json.as_object_mut().unwrap().iter_mut().next().unwrap();
        fields["contact_table"] = serde_json::json!({"at": {"dx": 5000.0, "dy": 0.0}});
        assert!(serde_json::from_value::<ecad_model::objects::devices::Protection>(json.clone()).unwrap().problem().is_some(), "{kind:?}");
        let (_, fields) = json.as_object_mut().unwrap().iter_mut().next().unwrap();
        fields["contact_table"] = "right".into();
        fields["contact_tabel_rows"] = "all".into();
        assert!(serde_json::from_value::<ecad_model::objects::devices::Protection>(json).is_err(), "{kind:?}: an unknown field");
    }
    assert!(K::Fuse.empty().table().is_none());
}

/// The contacts a switching device, a breaker or a
/// sensor offers are a typed set, and a switching device's table placement a typed field; neither
/// is a rating; a bad set or offset is refused; `contacts` and `mirror` never sit in a bag.
#[test]
fn contacts_and_the_contact_table_are_typed() {
    use ecad_model::objects::devices::{
        Breaker, ContactEntry, ContactLabel, ContactPoles, ContactSet, ContactTable, OperatorKind, PoleKind, Protection, Switching,
    };
    let n = |n| ContactPoles::Count(std::num::NonZeroU8::new(n).unwrap());
    let pair = |a, b| ContactPoles::Labels([ContactLabel::new(a).unwrap(), ContactLabel::new(b).unwrap()]);
    let set = ContactSet::new(vec![
        ContactEntry { poles: n(3), kind: PoleKind::No, power: true, delayed: false },
        ContactEntry { poles: pair("13", "14"), kind: PoleKind::No, power: false, delayed: false },
    ]);
    assert_eq!(set.to_string(), "3P+13/14 NO");
    let mut k = OperatorKind::Coil.empty();
    k.contacts = set.clone();
    k.contact_table = Some(ContactTable::At { dx: 12.0, dy: -30.0 });
    let d = Device { device_type: DeviceType::Switching(k.clone()), ..Device::default() };
    let json = serde_json::to_value(&d.device_type).unwrap();
    assert_eq!(
        json,
        serde_json::json!({"switching": {"operator": {"coil": {}}, "contacts": [
            {"poles": {"count": 3}, "kind": "no", "power": true},
            {"poles": {"labels": ["13", "14"]}, "kind": "no"}
        ], "contact_table": {"at": {"dx": 12.0, "dy": -30.0}}}})
    );
    assert_eq!(serde_json::from_value::<DeviceType>(json).unwrap(), d.device_type, "round-trips");
    // Not a rating: the device is unrated, and clearing its rating keeps them.
    assert!(d.has_no_rating());
    assert_eq!(d.device_type.unrated(), d.device_type);
    let b = Protection::Mcb(Breaker { contacts: set.clone(), ..Breaker::default() });
    assert!(b.is_unrated());
    assert_eq!(b.contacts(), Some(&set));
    assert_eq!(Protection::Fuse(Default::default()).contacts(), None);
    // The invariant: too many poles, a bad label or a far table is refused; bags never hold them.
    let mut ids = IdAllocator::seeded(17);
    let mut l = Ledger::new(17);
    let c: DeviceId = ids.fresh();
    for wild in [
        Switching {
            contacts: ContactSet::new(vec![ContactEntry { poles: n(33), kind: PoleKind::No, power: false, delayed: false }]),
            ..OperatorKind::Coil.empty()
        },
        Switching {
            contacts: ContactSet::new(vec![ContactEntry { poles: pair("1 3", "14"), kind: PoleKind::No, power: false, delayed: false }]),
            ..OperatorKind::Coil.empty()
        },
        Switching { contact_table: Some(ContactTable::At { dx: 5000.0, dy: 0.0 }), ..OperatorKind::Coil.empty() },
    ] {
        let bad = Device { device_type: DeviceType::Switching(wild), ..Device::default() };
        assert!(l.commit(Author::User, "wild", vec![Op::CreateDevice { id: c, device: bad }]).is_err());
    }
    for key in ["contacts", "mirror"] {
        let mut bagged = Device::default();
        bagged.properties.insert(key.into(), "1NO".into());
        assert!(l.commit(Author::User, "bag", vec![Op::CreateDevice { id: c, device: bagged }]).is_err(), "{key}");
    }
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: d }]).unwrap();
}

/// A role is stored as one word; a starter key or `main` is not a role and
/// is a read error; a definition's part is left out of the file only for `other`.
#[test]
fn roles_are_stored_as_words_and_an_unknown_word_is_refused() {
    use ecad_model::{PartRole, Role};
    let table = [
        (Role::Part(PartRole::Head), "\"head\""),
        (Role::Part(PartRole::Contact), "\"contact\""),
        (Role::Part(PartRole::Pin), "\"pin\""),
        (Role::Route, "\"route\""),
        (Role::Slash, "\"slash\""),
        (Role::Reference, "\"reference\""),
        (Role::LocationBox, "\"box\""),
        (Role::NodeOverview, "\"overview\""),
        (Role::SingleLine, "\"single-line\""),
        (Role::FanAnchor, "\"fan-anchor\""),
        (Role::TerminalBlockFuse, "\"terminal_block_fuse\""),
        (Role::Drawn, "\"drawn\""),
    ];
    for (role, json) in table {
        assert_eq!(serde_json::to_string(&role).unwrap(), json);
        assert_eq!(serde_json::from_str::<Role>(json).unwrap(), role);
    }
    for bad in ["\"coil\"", "\"main\"", "\"no\"", "\"\""] {
        assert!(serde_json::from_str::<Role>(bad).is_err(), "{bad} is not a role");
    }
    let other = serde_json::to_value(Definition::new("d".parse().unwrap())).unwrap();
    assert!(other.get("part_role").is_none(), "left out for other: {other}");
    let head = Definition { part_role: PartRole::Head, ..Definition::new("d".parse().unwrap()) };
    let v = serde_json::to_value(&head).unwrap();
    assert_eq!(v["part_role"], "head");
    assert_eq!(serde_json::from_value::<Definition>(v).unwrap(), head);
}

/// A user field's rule gives it a name and nothing else, on the op and in a document read back.
#[test]
fn a_user_field_has_a_name_and_is_never_required() {
    use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, Object, RuleLevel};
    let rule = |required| FieldRule { required, name: Some(FieldName::new("Panel row").unwrap()), ..FieldRule::default() };
    let set = |r| Op::SetFieldRule {
        at: RuleLevel::Project,
        field: FieldId::User(Object::Device, ecad_model::UserFieldNo::One),
        before: None,
        after: Some(r),
    };
    let mut l = Ledger::new(31);
    assert!(l.commit(Author::User, "required", vec![set(rule(Some(true)))]).is_err());
    l.commit(Author::User, "named", vec![set(rule(None))]).unwrap();
    let mut v = serde_json::to_value(l.document()).unwrap();
    assert!(serde_json::from_value::<ecad_model::Document>(v.clone()).unwrap().check().is_ok());
    v["settings"]["fields"]["device.user_1"]["required"] = true.into();
    assert!(serde_json::from_value::<ecad_model::Document>(v).unwrap().check().is_err());
}

/// `AddDeviceLink`/`RemoveDeviceLink` join two different devices once,
/// undo exactly, and a linked device cannot be deleted until its links are removed.
#[test]
fn device_links_join_two_devices_once() {
    use ecad_model::{DeviceLink, LinkId, LinkKind};
    let mut l = Ledger::new(32);
    let mut ids = IdAllocator::seeded(32);
    let (a, b, l1, l2): (DeviceId, DeviceId, LinkId, LinkId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let make = vec![Op::CreateDevice { id: a, device: Device::default() }, Op::CreateDevice { id: b, device: Device::default() }];
    l.commit(Author::User, "devices", make).unwrap();
    let link = DeviceLink { kind: LinkKind::MechanicalInterlock, a, b };
    l.commit(Author::User, "link", vec![Op::AddDeviceLink { id: l1, link }]).unwrap();
    assert_eq!(l.document().device_links().get(&l1), Some(&link));
    // The same pair, either way round, with the same kind: refused; a link to itself: refused.
    let back = DeviceLink { kind: LinkKind::MechanicalInterlock, a: b, b: a };
    assert!(l.commit(Author::User, "again", vec![Op::AddDeviceLink { id: l2, link: back }]).is_err());
    assert!(l.commit(Author::User, "self", vec![Op::AddDeviceLink { id: l2, link: DeviceLink { a, ..link } }]).is_err());
    // A different kind is another link.
    l.commit(Author::User, "aux", vec![Op::AddDeviceLink { id: l2, link: DeviceLink { kind: LinkKind::AuxiliaryBlock, ..back } }]).unwrap();
    // Deleting a linked device is refused; after its links go, it is not.
    assert!(matches!(
        l.commit(Author::User, "delete", vec![Op::DeleteDevice { id: a, device: Device::default() }]),
        Err(ModelError::Precondition(_))
    ));
    let doc = l.document().clone();
    let unlink: Vec<Op> = doc.device_links().iter().map(|(id, k)| Op::RemoveDeviceLink { id: *id, link: *k }).collect();
    let mut ops = unlink;
    ops.push(Op::DeleteDevice { id: a, device: Device::default() });
    l.commit(Author::User, "delete", ops).unwrap();
    assert!(l.document().device_links().is_empty());
    l.undo(Author::User).unwrap();
    assert_eq!(l.document(), &doc, "undo brings the links back");
    let json = serde_json::to_string(&doc).unwrap();
    assert!(json.contains("\"device_links\"") && json.contains("mechanical_interlock"), "{json}");
    let read: ecad_model::Document = serde_json::from_str(&json).unwrap();
    assert_eq!(read, doc);
}

/// A strip buys its terminals and accessories in pieces: a part of it in metres does not read.
#[test]
fn a_strips_parts_are_counted_in_pieces() {
    use ecad_model::objects::loose_part::ItemUnit;
    use ecad_model::objects::parts::PartLine;
    let metres = PartLine { unit: Some(ItemUnit::Metres), ..PartLine::default() };
    let strip = |part: Option<PartLine>, main: Option<PartLine>| {
        let mut s = ecad_model::objects::devices::TerminalStrip::default();
        s.parts.extend(part.map(|p| (ecad_model::objects::devices::StripPart::EndStop, p)));
        Device { device_type: DeviceType::TerminalStrip(s), main: main.map(Box::new), ..Device::default() }
    };
    let mut ids = IdAllocator::seeded(15);
    let mut l = Ledger::new(15);
    let mut made = |device: Device| l.commit(Author::User, "strip", vec![Op::CreateDevice { id: ids.fresh(), device }]).is_ok();
    assert!(made(strip(Some(PartLine::default()), None)));
    assert!(!made(strip(Some(metres.clone()), None)) && !made(strip(None, Some(metres))));
}
