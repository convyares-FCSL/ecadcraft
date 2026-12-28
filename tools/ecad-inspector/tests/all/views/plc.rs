//! The inspector shows a PLC node's and slot's
//! fields, and a `ModifyDevice` changing them, in its Readable and Raw views.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::objects::plc::{AnalogSignal, ChannelGroup, ChannelSafety, DigitalSignal, PlcNode, PlcSlot, PlcType, Signal};
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::{Author, Device, DeviceId, DeviceType, IdAllocator, Op};

use crate::common::*;

#[test]
fn plc_fields_and_their_change_are_shown_raw_and_readable() {
    let dir = TempDir::new("072c-plc");
    let mut l = history();
    let mut ids = IdAllocator::seeded(72);
    let (r, c, cpu): (DeviceId, DeviceId, DeviceId) = (ids.fresh(), ids.fresh(), ids.fresh());
    let node = Device { device_type: DeviceType::PlcNode(PlcNode { cpu: Some(cpu), ..PlcNode::default() }), ..Device::default() };
    let mut m = PlcSlot::new(PlcType::Mixed, vec![ChannelGroup::new(Signal::AnalogIn(AnalogSignal::Pt100), 4)]);
    // A channel with a signal of its own, and one that is not used.
    m.edit_channel(1, |c| c.signal = Some(Signal::DigitalOut(DigitalSignal::Relay)));
    m.edit_channel(2, |c| c.not_used = true);
    // One with a range, stated to be an ordinary channel.
    m.edit_channel(3, |c| {
        c.range = SignalRange::parse("-50..150 °C").ok();
        c.safety = Some(ChannelSafety::Standard);
    });
    m.node = Some(r);
    let im: DeviceId = ids.fresh();
    let mut head = PlcSlot::new(PlcType::Coupler, Vec::new());
    head.node = Some(r);
    let network = ecad_model::objects::network::NetworkConnection {
        network: Some(ecad_model::objects::network::NetworkType::Ethercat),
        address: ecad_model::objects::network::NetAddress::parse("1001"),
        ..Default::default()
    };
    let coupler = Device { device_type: DeviceType::PlcSlot(head), network_connections: vec![network], ..Device::default() };
    let before = Device { device_type: DeviceType::PlcSlot(m.clone()), ..Device::default() };
    m.attributes.intrinsically_safe = true;
    m.slot_number = Some(3);
    let after = Device { device_type: DeviceType::PlcSlot(m), ..before.clone() };
    l.commit(
        Author::User,
        "add",
        vec![
            Op::CreateDevice { id: r, device: node.clone() },
            Op::CreateDevice { id: im, device: coupler },
            Op::CreateDevice { id: c, device: before.clone() },
        ],
    )
    .unwrap();
    l.commit(Author::User, "slot", vec![Op::ModifyDevice { id: c, before, after }]).unwrap();
    let path = written(&dir, &l);

    let log = run(&[path.to_str().unwrap(), "log", "main", "--last", "2"]).unwrap();
    for want in [
        "ModifyDevice",
        "plc_slot",
        "plc_type",
        "mixed",
        "analog_in",
        "pt100",
        "digital_out",
        "relay",
        "not_used",
        "range",
        "celsius",
        "standard",
        "intrinsically_safe",
        "plc_node",
        "coupler",
        "network_connections",
        "ethercat",
        "1001",
        &cpu.hex(),
    ] {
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
    assert!(text.contains("ModifyDevice") && text.contains("\"slot\""), "{text}");
    let changes = [
        r#"{"field":["device_type","plc_slot","attributes"],"to":{"intrinsically_safe":true}}"#,
        r#"{"field":["device_type","plc_slot","slot_number"],"to":3}"#,
    ];
    assert!(changes.iter().all(|c| text.contains(c)), "each changed field, and what it is now: {text}");
    // The row that made the slot has all of it.
    let made = rows.iter().rev().nth(1).and_then(|r| r["key"].as_str()).unwrap().to_string();
    let node = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": made, "form": "readable"}));
    let text = node["ok"]["decoded"].to_string();
    for want in ["plc_type", "mixed", "groups", "pt100", "digital_out", "relay", "not_used", "range", "celsius", "standard"] {
        assert!(text.contains(want), "{want} in the readable row: {text}");
    }
    // And the node whose CPU it names.
    assert!(text.contains("\"cpu\"") && text.contains(&cpu.hex()), "{text}");
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    let rd = f.store().unwrap().reader().unwrap();
    let mut bytes = None;
    rd.raw_rows(|t, k, v| {
        if t == "transactions" && ecad_inspector::text::hex(k) == key {
            bytes = Some(v.to_vec());
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(raw["ok"]["hex"], ecad_inspector::text::hex(&bytes.unwrap()));
}
