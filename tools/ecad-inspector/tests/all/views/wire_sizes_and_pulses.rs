//! A wire type's sizes, a potential's wire and look, what a ferrule takes, and the test pulses of a potential, a connection
//! point and a PLC channel show in the Readable view of the transaction that writes them, and the Raw view's stored bytes
//! decode to the same.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::geometry::units::{Amps, KgPerKm, Mm, OhmsPerKm};
use ecad_model::objects::parts::PartLine;
use ecad_model::objects::plc::{ChannelGroup, DigitalSignal, PlcSlot, PlcType, Signal};
use ecad_model::objects::styles::cable::CableVoltage;
use ecad_model::objects::styles::wire::{AmpsAre, LineLook, LineType};
use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine, WireSizes};
use ecad_model::objects::styles::{CableType, StyleBody, WireType};
use ecad_model::objects::test_pulse::{PointPulse, PulseUse, TestPulse};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::objects::wire_range::WireRange;
use ecad_model::{
    Author, ConnectionPoint, ConnectionPointId, Device, DeviceId, DeviceType, IdAllocator, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef,
};

use crate::common::*;

/// What both views show, by what holds it.
const SHOWN: [&str; 22] = [
    // The wire type.
    r#""amps_are":"continuous""#,
    r#""rated_voltage":"#,
    r#""line_type":"dashed""#,
    r#""resistance":39"#,
    r#""outside_diameter":2.1"#,
    r#""weight":9"#,
    r#""copper":4.8"#,
    r#""W-05-BU""#,
    r#""supplier_part_no":"88-05""#,
    r#""supplier":"Reel Supplies""#,
    r#""datasheet":"https://example.com/w-05.pdf""#,
    r#""14 AWG""#,
    r#""wire_sizes":"0.5-1, 20-18 AWG""#,
    // The cable type.
    r#""by_size":[{"earth":"with","n":4,"size":"2.5"},{"n":2,"size":"1.5"}]"#,
    // The potential.
    r#""kind":"safety""#,
    r#""wire_type":"#,
    r#""colours":"OG""#,
    r#""smallest_size":"#,
    r#""name":"T2""#,
    // The connection point and the channel.
    r#""test_pulse":{"#,
    r#""use":"expects""#,
    r#""use":"gives""#,
];

#[test]
fn wire_sizes_a_potentials_wire_and_test_pulses_are_shown_raw_and_readable() {
    let dir = TempDir::new("wire-sizes");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x3a7);
    let (relay, slot, point): (DeviceId, DeviceId, ConnectionPointId) = (ids.fresh(), ids.fresh(), ids.fresh());

    let mut sizes = WireSizes::default();
    sizes
        .put(SizeLine {
            colours: vec![SizeColour {
                manufacturer_part_no: Some("W-05-BU".parse().unwrap()),
                supplier_part_no: Some("88-05".parse().unwrap()),
                ..SizeColour::new(Colours::parse("BU").unwrap())
            }],
            amps: Some(Amps(5.0)),
            resistance: Some(OhmsPerKm(39.0)),
            outside_diameter: Some(Mm(2.1)),
            weight: Some(KgPerKm(9.0)),
            copper: Some(KgPerKm(4.8)),
            datasheet: Some(ecad_model::naming::web::WebAddress::new("https://example.com/w-05.pdf").unwrap()),
            ferrule: Some(PartLine { wire_sizes: WireRange::parse("0.5-1, 20-18 AWG"), ..PartLine::default() }),
            ..SizeLine::new(WireSize::parse("0.5").unwrap())
        })
        .unwrap();
    sizes.put(SizeLine::new(WireSize::parse("14 AWG").unwrap())).unwrap();
    let wire = WireType {
        rated_voltage: CableVoltage::parse("300/500 V"),
        amps_are: Some(AmpsAre::Continuous),
        look: LineLook { line_type: Some(LineType::Dashed), ..LineLook::default() },
        supplier: Some("Reel Supplies".parse().unwrap()),
        sizes,
        ..WireType::default()
    };
    let wire_type = StyleRef::Own(0x3a7);
    let style = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Wire,
        id: wire_type.clone(),
        before: None,
        after: Some(StyleRecord::new("Panel", StyleBody::Wire(wire))),
    };

    let cores = serde_json::from_value(serde_json::json!({"by_size": [{"n": 4, "earth": "with", "size": "2.5"}, {"n": 2, "size": "1.5"}]})).unwrap();
    let cable = Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::Cable,
        id: StyleRef::Own(0x3a8),
        before: None,
        after: Some(StyleRecord::new("Motor", StyleBody::Cable(CableType { cores: Some(cores), ..CableType::default() }))),
    };

    let before = l.document().settings().clone();
    let mut after = before.clone();
    let p = after.wiring.potentials.first_mut().unwrap();
    p.kind = Some(PotentialKind::Safety);
    p.wire_type = Some(wire_type);
    p.colours = Colours::parse("OG");
    p.smallest_size = WireSize::parse("0.5");
    p.test_pulse = Some(TestPulse { name: "T2".parse().unwrap(), from: Some(relay) });

    let mut card = PlcSlot::new(PlcType::DigitalOut, vec![ChannelGroup::new(Signal::DigitalOut(DigitalSignal::Dc24v), 2)]);
    card.edit_channel(1, |c| c.test_pulse = Some(PointPulse { pulse_use: PulseUse::Gives, name: "T1".parse().unwrap(), from: None }));
    let input = ConnectionPoint {
        owner: relay.into(),
        label: Some("S12".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: Some(PointPulse { pulse_use: PulseUse::Expects, name: "T1".parse().unwrap(), from: Some(slot) }),
        role: None,
    };
    let ops = vec![
        style,
        cable,
        Op::CreateDevice { id: relay, device: Device::default() },
        Op::CreateDevice { id: slot, device: Device { device_type: DeviceType::PlcSlot(card), ..Device::default() } },
        Op::AddConnectionPoint { id: point, connection_point: input },
        Op::SetProjectSettings { before, after },
    ];
    l.commit(Author::User, "wires", ops).unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in SHOWN {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert_eq!(raw["ok"]["truncated"], false);
    let hex = raw["ok"]["hex"].as_str().expect("the raw row");
    let decoded = unpack_step(&path, &unhex(&key), &unhex(hex)).expect("the raw row decodes").to_string();
    for want in SHOWN {
        assert!(decoded.contains(want), "{want} in the raw row: {decoded}");
    }
}
