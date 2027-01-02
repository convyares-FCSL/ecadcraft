//! The inspector shows a device's type and the
//! `ModifyDevice` op in its Readable and Raw views.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::devices::{DeviceGroup, DeviceType};
use ecad_model::{Author, Device, DeviceId, IdAllocator, Op};

use crate::common::*;

#[test]
fn a_device_s_type_and_modify_device_are_shown_raw_and_readable() {
    let dir = TempDir::new("072b-device");
    let mut l = history();
    let mut ids = IdAllocator::seeded(72);
    let c: DeviceId = ids.fresh();
    let before = Device { device_type: DeviceType::of_group(DeviceGroup::Switching), ..Device::default() };
    let after = Device { device_type: DeviceType::of_group(DeviceGroup::Protection), ..before.clone() };
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    l.commit(Author::User, "retype", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);

    // Readable: the CLI log names the op, the field and both types.
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in ["ModifyDevice", "device_type", "switching", "protection"] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let last = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = last["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str()).unwrap().to_string();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains("ModifyDevice") && text.contains("protection"), "{text}");
    // Raw: exactly the stored bytes of that row.
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let r = f.store().unwrap().reader().unwrap();
    let mut bytes = None;
    r.raw_rows(|t, k, v| {
        if t == "transactions" && ecad_inspector::text::hex(k) == key {
            bytes = Some(v.to_vec());
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(raw["ok"]["hex"], ecad_inspector::text::hex(&bytes.unwrap()));
}

#[test]
fn a_device_s_text_fields_and_main_part_are_shown_raw_and_readable() {
    use ecad_model::TextField;
    let dir = TempDir::new("072b-text");
    let mut l = history();
    let mut ids = IdAllocator::seeded(73);
    let c: DeviceId = ids.fresh();
    let before = Device::default();
    let mut after = before.with_text(TextField::Description, Some("Main pump")).unwrap();
    // Its main part: made by one company, bought from another.
    after.main = Some(Box::new(ecad_model::objects::parts::PartLine {
        supplier: Some("Example Supplies".parse().unwrap()),
        supplier_part_no: Some("A-0400".parse().unwrap()),
        ..ecad_model::objects::parts::PartLine::one(Some("Siemens".parse().unwrap()), Some("3RT2016".parse().unwrap()))
    }));
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    l.commit(Author::User, "describe", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in [
        "ModifyDevice",
        "description",
        "Main pump",
        "manufacturer",
        "manufacturer_part_no",
        "3RT2016",
        "Siemens",
        "supplier",
        "supplier_part_no",
        "A-0400",
    ] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "devices", "detail": true}));
    let text = rows["ok"].to_string();
    assert!(text.contains("\"description\":\"Main pump\"") && text.contains("\"manufacturer\":\"Siemens\""), "{text}");
}

/// A device's location and function, with their `fixed` flags,
/// show in the readable log and in the devices view as their codes.
#[test]
fn a_device_s_location_and_function_are_shown() {
    use {ecad_model::FunctionId, ecad_model::ListEntry, ecad_model::LocationId, ecad_model::Project, ecad_model::naming::text::Text};
    let dir = TempDir::new("072b-place");
    let mut l = history();
    let mut ids = IdAllocator::seeded(74);
    let c: DeviceId = ids.fresh();
    let (loc, fun): (LocationId, FunctionId) = (ids.fresh(), ids.fresh());
    let project = Project {
        locations: vec![ListEntry::new(loc, Text::new("+CP1").unwrap())],
        functions: vec![ListEntry::new(fun, Text::new("=F1").unwrap())],
        ..Project::default()
    };
    let before = Device::default();
    let after = Device {
        location: ecad_model::document::book::Place::Manual(loc),
        function: ecad_model::document::book::Place::Proposed(fun),
        ..before.clone()
    };
    l.commit(Author::User, "list", Op::of_project(&Project::default(), &project)).unwrap();
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    l.commit(Author::User, "place", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in [
        "ModifyDevice",
        r#"{"field":["location","state"],"from":"unset","to":"manual"}"#,
        r#"{"field":["function","state"],"from":"unset","to":"proposed"}"#,
        r#"{"field":["location","id"],"to":""#,
    ] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "devices", "detail": true}));
    let text = rows["ok"].to_string();
    assert!(
        text.contains("\"location\":\"+CP1\"") && text.contains("\"location_state\":\"manual\"") && text.contains("\"function\":\"=F1\""),
        "{text}"
    );
}

/// A connector's family, pins and half parts show in the readable log.
#[test]
fn a_connector_s_data_is_shown() {
    use ecad_model::objects::devices::{Connector, ConnectorFamily, PinCount};
    use ecad_model::objects::parts::PartLine;
    let dir = TempDir::new("072b-conn");
    let mut l = history();
    let mut ids = IdAllocator::seeded(75);
    let c: DeviceId = ids.fresh();
    let before = Device { device_type: DeviceType::Connector(Box::new(Connector::of_family(ConnectorFamily::listed("m12")))), ..Device::default() };
    let mut x = Connector::of_family(ConnectorFamily::listed("m12"));
    x.pins = PinCount::new(5);
    x.socket =
        PartLine { supplier: "Shop".parse().ok(), supplier_part_no: "S-9-X".parse().ok(), ..PartLine::one("Acme".parse().ok(), "S-9".parse().ok()) };
    let after = Device { device_type: DeviceType::Connector(Box::new(x)), ..before.clone() };
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    l.commit(Author::User, "pins", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in ["ModifyDevice", "connector", "pins", "Acme", "Shop", "S-9-X"] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
}

/// A connector's `mating` shows in the readable log and the Readable row
/// view, and the Raw view is the stored bytes.
#[test]
fn a_connector_s_mating_and_pin_descriptions_are_shown_raw_and_readable() {
    use ecad_model::objects::devices::{Connector, ConnectorFamily};
    let before = Device { device_type: DeviceType::Connector(Box::new(Connector::of_family(ConnectorFamily::listed("m12")))), ..Device::default() };
    let mut x = Connector { mating: true, ..Connector::of_family(ConnectorFamily::listed("m12")) };
    x.pin_descriptions.insert("3".parse().unwrap(), "CAN H".parse().unwrap());
    let after = Device { device_type: DeviceType::Connector(Box::new(x)), ..before.clone() };
    shown_raw_and_readable("072b-mating", 83, before, after, &["connector", "mating", "CAN H"], "CAN H");
}

/// A switching device's typed contacts and table placement show in the
/// readable log and the Readable row view, and the Raw view is the stored bytes.
#[test]
fn contacts_and_the_contact_table_are_shown_raw_and_readable() {
    use ecad_model::objects::devices::{ContactEntry, ContactPoles, ContactSet, ContactTable, OperatorKind, PoleKind, TableRows};
    let before = Device { device_type: DeviceType::Switching(OperatorKind::Coil.empty()), ..Device::default() };
    let mut k = OperatorKind::Coil.empty();
    k.contacts = ContactSet::new(vec![ContactEntry {
        poles: ContactPoles::Count(std::num::NonZeroU8::new(3).unwrap()),
        kind: PoleKind::No,
        power: true,
        delayed: false,
    }]);
    assert!(!serde_json::to_string(&k.contacts).unwrap().contains("delayed"), "a contact that is not delayed says nothing of it");
    k.contact_table = Some(ContactTable::Below);
    k.contact_table_rows = Some(TableRows::Used);
    let after = Device { device_type: DeviceType::Switching(k), ..before.clone() };
    shown_raw_and_readable(
        "072b-contacts",
        84,
        before,
        after,
        &["switching", "contacts", "count", "power", "contact_table", "below", "contact_table_rows", "used"],
        "contact_table",
    );
}

/// A breaker's choices for its contact table are as readable as a relay's.
#[test]
fn a_breaker_s_contact_table_is_shown_raw_and_readable() {
    use ecad_model::objects::devices::{ContactTable, MotorBreaker, OwnTable, Protection, TableDescriptions, TableRows};
    let of = |table| {
        let mut breaker = MotorBreaker::default();
        breaker.set_table(table);
        DeviceType::Protection(Protection::MotorBreaker(breaker))
    };
    let before = Device { device_type: of(OwnTable::default()), ..Device::default() };
    let own = OwnTable { place: Some(ContactTable::Right), descriptions: Some(TableDescriptions::Shown), rows: Some(TableRows::All) };
    let after = Device { device_type: of(own), ..before.clone() };
    let words = ["motor_breaker", "contact_table", "right", "contact_table_descriptions", "shown", "contact_table_rows", "all"];
    shown_raw_and_readable("breaker-table", 86, before, after, &words, "contact_table");
}

/// A contact that its list says is delayed.
#[test]
fn a_delayed_contact_is_shown_raw_and_readable() {
    use ecad_model::objects::devices::{ContactEntry, ContactPoles, ContactSet, OperatorKind, PoleKind};
    let before = Device { device_type: DeviceType::Switching(OperatorKind::Coil.empty()), ..Device::default() };
    let mut k = OperatorKind::Coil.empty();
    let poles = ContactPoles::Changeover(["15", "16", "18"].map(|l| ecad_model::objects::devices::contacts::ContactLabel::new(l).unwrap()));
    k.contacts = ContactSet::new(vec![ContactEntry { poles, kind: PoleKind::Co, power: false, delayed: true }]);
    let after = Device { device_type: DeviceType::Switching(k), ..before.clone() };
    shown_raw_and_readable("delayed-contacts", 85, before, after, &["switching", "contacts", "changeover", "15", "delayed", "true"], "delayed");
}

/// A protective device's typed rating and its note show in the readable
/// log.
#[test]
fn a_protective_rating_is_shown() {
    use ecad_model::geometry::units::Amps;
    use ecad_model::objects::devices::{Breaker, Protection, RatingNote, TripCurve};
    let dir = TempDir::new("072b-rating");
    let mut l = history();
    let mut ids = IdAllocator::seeded(76);
    let c: DeviceId = ids.fresh();
    let before = Device {
        device_type: DeviceType::Protection(Protection::Mcb(Breaker::default())),
        rating_note: Some(RatingNote::new("see datasheet").unwrap()),
        ..Device::default()
    };
    let b = Breaker { rated_current: Some(Amps(16.0)), curve: Some(TripCurve::C), ..Breaker::default() };
    let after = Device { device_type: DeviceType::Protection(Protection::Mcb(b)), rating_note: None, ..before.clone() };
    l.commit(Author::User, "add", vec![Op::CreateDevice { id: c, device: before.clone() }]).unwrap();
    l.commit(Author::User, "rating", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in ["ModifyDevice", "protection", "mcb", "rated_current", "see datasheet"] {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
}

/// A switching device's operator and typed rating show in the readable
/// log and the Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_switching_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::{Amps, Current, RatedVoltage, Volts};
    use ecad_model::objects::devices::{Control, Operator, OperatorKind, Switching};
    let before = Device { device_type: DeviceType::Switching(OperatorKind::Coil.empty()), ..Device::default() };
    let k = Switching {
        operator: Operator::Coil(Control { voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }), power: None }),
        ac3_current: Some(Amps(9.0)),
        ac3_power: None,
        ..Switching::default()
    };
    let after = Device { device_type: DeviceType::Switching(k), ..before.clone() };
    shown_raw_and_readable("072b-switching", 77, before, after, &["switching", "operator", "coil", "voltage", "dc", "ac3_current"], "ac3_current");
}

/// A sensor's kind and typed supply show in the readable log and the
/// Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_sensor_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
    use ecad_model::objects::devices::{Output, Sensing, Sensor};
    let before = Device { device_type: DeviceType::Sensor(Box::new(Sensor::empty(Sensing::Proximity, Output::Pnp))), ..Device::default() };
    let b = Sensor {
        supply: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }),
        signal: Some(ecad_model::objects::plc::Signal::IoLink),
        range: ecad_model::objects::signal_range::SignalRange::parse("0..10 bar").ok(),
        ..Sensor::empty(Sensing::Proximity, Output::Pnp)
    };
    let after = Device { device_type: DeviceType::Sensor(Box::new(b)), ..before.clone() };
    shown_raw_and_readable("072b-sensor", 78, before, after, &["sensor", "supply", "dc", "signal", "io_link", "range", "bar"], "supply");
}

/// A strip whose rail has a terminal block at each of `labels`.
fn strip_of(labels: &[&str]) -> ecad_model::objects::devices::TerminalStrip {
    use ecad_model::objects::devices::{PositionLabel, StripItem, TerminalBlock, TerminalStrip, TerminalTypeRef};
    let ty = TerminalTypeRef::of(ecad_model::LibraryId(0x11), "terminal_block");
    let block = |l: &&str| TerminalBlock::new(PositionLabel::new(l).unwrap(), ty);
    let items = labels.iter().map(block).zip(1u128..).map(|(b, n)| StripItem::block(ecad_model::StripItemId(n), b)).collect();
    TerminalStrip { items, ..TerminalStrip::default() }
}

/// A strip's typed fuse position rating shows in the readable log
/// and the Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_strip_fuse_position_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::Amps;
    use ecad_model::objects::devices::{BlockFunction, Fuse, TerminalStrip};
    let before = Device { device_type: DeviceType::TerminalStrip(TerminalStrip::default()), ..Device::default() };
    let fuse = Fuse { rated_current: Some(Amps(4.0)), ..Fuse::default() };
    let mut s = strip_of(&["3"]);
    s.block_mut("3").unwrap().function = BlockFunction::Fuse(fuse);
    let after = Device { device_type: DeviceType::TerminalStrip(s), ..before.clone() };
    shown_raw_and_readable("072b-strip", 79, before, after, &["terminal_strip", "items", "fuse", "rated_current"], "fuse");
}

/// A strip's hidden jumper bar (`shown: false`) shows in the readable log and the Readable row view, and the Raw view is
/// the stored bytes.
#[test]
fn a_hidden_jumper_bar_is_shown_raw_and_readable() {
    use ecad_model::connectivity::jumper_bars::{BarEnd, JumperBar};
    use ecad_model::objects::devices::TerminalStrip;
    let before = Device { device_type: DeviceType::TerminalStrip(TerminalStrip::default()), ..Device::default() };
    let mut s = strip_of(&["1", "2"]);
    let ends = s.blocks().map(|(item, _)| BarEnd { item, level: 1, clamp: 1 }).collect();
    s.jumper_bars.insert(1, JumperBar { shown: false, ..JumperBar::of(ends) });
    let after = Device { device_type: DeviceType::TerminalStrip(s), ..before.clone() };
    shown_raw_and_readable("hidden-jumper-bar", 83, before, after, &["terminal_strip", "jumper_bars", "shown"], "shown");
}

/// A strip's terminal numbering (its own and a position's) shows in the readable log and the
/// Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_strip_terminal_numbering_is_shown_raw_and_readable() {
    use ecad_model::objects::devices::{TerminalNumbering, TerminalStrip};
    let before = Device { device_type: DeviceType::TerminalStrip(TerminalStrip::default()), ..Device::default() };
    let mut s = TerminalStrip { numbering: TerminalNumbering::NewNumber, ..strip_of(&["2"]) };
    s.block_mut("2").unwrap().numbering = Some(TerminalNumbering::PassThrough);
    let after = Device { device_type: DeviceType::TerminalStrip(s), ..before.clone() };
    shown_raw_and_readable("strip-numbering", 81, before, after, &["numbering", "new_number", "terminal_block", "pass_through"], "numbering");
}
/// A motor's kind and typed nameplate show in the readable log and the
/// Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_motor_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::Watts;
    use ecad_model::objects::devices::{Motor, MotorKind, Starting};
    let before = Device { device_type: DeviceType::Motor(Motor::empty(MotorKind::ThreePhase)), ..Device::default() };
    let m = Motor { rated_power: Some(Watts(7500.0)), starting: Some(Starting::StarDelta), ..Motor::empty(MotorKind::ThreePhase) };
    let after = Device { device_type: DeviceType::Motor(m), ..before.clone() };
    shown_raw_and_readable("072b-motor", 79, before, after, &["motor", "rated_power", "star_delta"], "rated_power");
}

/// A load's typed power shows in the readable log and the Readable row view,
/// and the Raw view is the stored bytes.
#[test]
fn a_load_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::Watts;
    use ecad_model::objects::devices::Load;
    let before = Device { device_type: DeviceType::Load(Load::default()), ..Device::default() };
    let after = Device { device_type: DeviceType::Load(Load { rated_power: Some(Watts(3000.0)), ..Load::default() }), ..before.clone() };
    shown_raw_and_readable("072b-load", 80, before, after, &["load", "rated_power"], "rated_power");
}

/// An indicator's signal and typed colour and voltage show in the readable
/// log and the Readable row view, and the Raw view is the stored bytes.
#[test]
fn an_indicator_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::{Current, RatedVoltage, Volts};
    use ecad_model::objects::devices::{Indicator, IndicatorColour, SignalType};
    let before = Device { device_type: DeviceType::Indicator(Indicator::empty(SignalType::Steady)), ..Device::default() };
    let i = Indicator {
        colour: Some(IndicatorColour::Red),
        rated_voltage: Some(RatedVoltage { volts: Volts(24.0), current: Current::Dc }),
        ..Indicator::empty(SignalType::Steady)
    };
    let after = Device { device_type: DeviceType::Indicator(i), ..before.clone() };
    shown_raw_and_readable("072b-lamp", 81, before, after, &["indicator", "colour", "rated_voltage"], "rated_voltage");
}

/// A supply's kind and typed voltages show in the readable log and the
/// Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_power_supply_rating_is_shown_raw_and_readable() {
    use ecad_model::geometry::units::{Current, RatedVoltage, VoltAmps, Volts};
    use ecad_model::objects::devices::{PowerSupply, Transformer};
    let before = Device { device_type: DeviceType::PowerSupply(PowerSupply::Transformer(Transformer::default())), ..Device::default() };
    let ac = |v| Some(RatedVoltage { volts: Volts(v), current: Current::Ac });
    let t = Transformer { input: ac(400.0), output: ac(24.0), rated_power: Some(VoltAmps(250.0)), ..Transformer::default() };
    let after = Device { device_type: DeviceType::PowerSupply(PowerSupply::Transformer(t)), ..before.clone() };
    shown_raw_and_readable("072b-trafo", 82, before, after, &["power_supply", "transformer", "input", "output", "rated_power"], "rated_power");
}

/// One device created as `before` and changed to `after`: the readable log names `log_words`,
/// the Readable row view names `readable_word`, and the Raw view is the stored bytes.
fn shown_raw_and_readable(name: &str, seed: u64, before: Device, after: Device, log_words: &[&str], readable_word: &str) {
    let mut ids = IdAllocator::seeded(seed);
    let c: DeviceId = ids.fresh();
    let add = vec![Op::CreateDevice { id: c, device: before.clone() }];
    shown(name, add, vec![Op::ModifyDevice { id: c, before, after }], "ModifyDevice", log_words, readable_word);
}

/// Commits `setup`, then `last`, and checks that the readable log of the last transaction names
/// `op` and `log_words`, that its Readable row view names `op` and `readable_word`, and that its
/// Raw view is exactly the stored bytes.
fn shown(name: &str, setup: Vec<Op>, last_ops: Vec<Op>, op: &str, log_words: &[&str], readable_word: &str) {
    let dir = TempDir::new(name);
    let mut l = history();
    l.commit(Author::User, "add", setup).unwrap();
    l.commit(Author::User, "last", last_ops).unwrap();
    let path = written(&dir, &l);
    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "1"]).unwrap();
    for want in std::iter::once(&op).chain(log_words) {
        assert!(log.contains(want), "{want} in the readable log: {log}");
    }
    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let last = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let rows = last["ok"]["rows"].as_array().cloned().unwrap_or_default();
    let key = rows.last().and_then(|r| r["key"].as_str()).unwrap().to_string();
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    assert!(text.contains(op) && text.contains(readable_word), "{text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let r = f.store().unwrap().reader().unwrap();
    let mut bytes = None;
    r.raw_rows(|t, k, v| {
        if t == "transactions" && ecad_inspector::text::hex(k) == key {
            bytes = Some(v.to_vec());
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(raw["ok"]["hex"], ecad_inspector::text::hex(&bytes.unwrap()));
}

/// A definition's declared part and a representation's
/// stored role show as their words in the readable log and the Readable row view, and the Raw view
/// is the stored bytes.
#[test]
fn a_symbol_s_part_and_a_representation_s_role_are_shown_raw_and_readable() {
    use ecad_model::{Definition, DefinitionId, Form, PartRole, Representation, RepresentationId, Role, Subject};
    let mut ids = IdAllocator::seeded(85);
    let (c, d, r): (DeviceId, DefinitionId, RepresentationId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let page = history().document().page_order()[0];
    let definition = Definition { name: "coil".parse().unwrap(), part_role: PartRole::Head, ..Definition::new("d".parse().unwrap()) };
    let rep = Representation {
        texts: Default::default(),
        description: None,
        subject: Subject::Device(c),
        page,
        form: Form::Drawn,
        role: Role::Part(PartRole::Contact),
        items: Vec::new(),
        connection_points: Default::default(),
        locked: false,
        draws: Default::default(),
    };
    shown(
        "072b-roles",
        vec![Op::CreateDevice { id: c, device: Device::default() }],
        vec![Op::EmbedDefinition { id: d, definition }, Op::LinkRepresentation { id: r, rep }],
        "LinkRepresentation",
        &["part_role", "head", "contact"],
        "contact",
    );
}

/// A user field's name (`SetFieldRule`) and a device's value of it (`ModifyDevice`) show in the readable log and the
/// Readable row view, and the Raw view is the stored bytes.
#[test]
fn a_user_field_s_name_and_a_device_s_value_are_shown_raw_and_readable() {
    use ecad_model::objects::fields::{FieldId, FieldName, FieldRule, Object, RuleLevel};
    let mut ids = IdAllocator::seeded(86);
    let c: DeviceId = ids.fresh();
    let after = FieldRule { required: None, name: Some(FieldName::new("Panel row").unwrap()), ..FieldRule::default() };
    let named = Op::SetFieldRule {
        at: RuleLevel::Project,
        field: FieldId::User(Object::Device, ecad_model::UserFieldNo::One),
        before: None,
        after: Some(after),
    };
    let device = vec![Op::CreateDevice { id: c, device: Device::default() }];
    shown("user-field-name", device.clone(), vec![named], "SetFieldRule", &["device.user_1", "Panel row"], "Panel row");
    let before = Device::default();
    let mut after = before.clone();
    after.user.insert(ecad_model::UserFieldNo::One, "row 12".parse().unwrap());
    shown("user-field-value", device, vec![Op::ModifyDevice { id: c, before, after }], "ModifyDevice", &["user", "row 12"], "row 12");
}

/// A user field's kind and printing, a location's value and a report whose alike rows are joined show the same way.
#[test]
fn a_user_field_s_kind_a_location_s_value_and_a_joined_report_are_shown_raw_and_readable() {
    use ecad_model::objects::fields::{FieldId, FieldRule, Object, RuleLevel};
    let kind = ecad_model::UserFieldKind::List(vec!["Shop".parse().unwrap(), "Site".parse().unwrap()]);
    let rule = FieldRule { kind: Some(kind), prints: Some(true), ..FieldRule::default() };
    let set = Op::SetFieldRule {
        at: RuleLevel::Project,
        field: FieldId::User(Object::Wire, ecad_model::UserFieldNo::One),
        before: None,
        after: Some(rule),
    };
    let device = Op::CreateDevice { id: DeviceId(6), device: Device::default() };
    shown("user-field-kind", vec![device], vec![set], "SetFieldRule", &["wire.user_1", "Shop", "prints"], "Site");

    let place = |user: serde_json::Value| {
        let entry = serde_json::json!({"id": ecad_model::LocationId(7), "tag": "+CP1", "user": user});
        ecad_model::DesignationEntry::Location(serde_json::from_value(entry).unwrap())
    };
    let (before, after) = (place(serde_json::json!({})), place(serde_json::json!({"1": "Room 3"})));
    let moved = Op::ModifyDesignation { before: before.clone(), after };
    shown("location-value", vec![Op::AddDesignation(before)], vec![moved], "ModifyDesignation", &["user", "Room 3"], "Room 3");

    let before = ecad_model::objects::report::ready_made(ecad_model::objects::report::WIRE_LIST).unwrap();
    let after = ecad_model::objects::report::Report { join: true, ..before.clone() };
    let id = ecad_model::ReportId(9);
    let (made, joined) = (Op::CreateReport { id, report: before.clone() }, Op::ModifyReport { id, before, after });
    shown("report-join", vec![made], vec![joined], "ModifyReport", &["join"], "join");
}

/// `AddDeviceLink` and `RemoveDeviceLink` show
/// with their kind and devices in the readable log and the Readable row view, and the Raw view
/// is the stored bytes.
#[test]
fn device_links_are_shown_raw_and_readable() {
    use ecad_model::{DeviceLink, LinkId, LinkKind};
    let mut ids = IdAllocator::seeded(87);
    let (a, b, l): (DeviceId, DeviceId, LinkId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let devices = vec![Op::CreateDevice { id: a, device: Device::default() }, Op::CreateDevice { id: b, device: Device::default() }];
    let link = DeviceLink { kind: LinkKind::MechanicalInterlock, a, b };
    let add = Op::AddDeviceLink { id: l, link };
    shown(
        "072b-link-add",
        devices.clone(),
        vec![add.clone()],
        "AddDeviceLink",
        &["mechanical_interlock", &a.hex(), &b.hex()],
        "mechanical_interlock",
    );
    let mut setup = devices;
    setup.push(add);
    shown(
        "072b-link-remove",
        setup,
        vec![Op::RemoveDeviceLink { id: l, link }],
        "RemoveDeviceLink",
        &["mechanical_interlock"],
        "mechanical_interlock",
    );
}
