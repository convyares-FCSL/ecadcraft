//! PLC nodes and slots round-trip, read
//! strictly, and the keys they replaced are reserved.

use ecad_model::Word;
use ecad_model::naming::keys::{Holder, is_reserved_on};
use ecad_model::naming::text::Text;
use ecad_model::objects::plc::{
    AddressStyle, AnalogSignal, Channel, ChannelGroup, ChannelKind, ChannelSafety, CommLink, CommRole, Coupler, Cpu, DigitalSignal, Drive, DriveKind,
    NetAddress, PlcNode, PlcSlot, PlcType, Protocol, SafeState, Signal, SystemKind,
};
use ecad_model::objects::signal_range::{EngineeringUnit, RangeError, SignalRange};
use ecad_model::{DeviceId, DeviceType};

fn round_trip(t: &DeviceType) {
    let text = serde_json::to_string(t).unwrap();
    let back: DeviceType = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{text}: {e}"));
    assert_eq!(&back, t, "{text}");
}

const DI: Signal = Signal::DigitalIn(DigitalSignal::Dc24v);
const RELAY: Signal = Signal::DigitalOut(DigitalSignal::Relay);
const PT100: Signal = Signal::AnalogIn(AnalogSignal::Pt100);

/// Nodes, slots of every type, channels and attributes round-trip.
#[test]
fn nodes_and_slots_round_trip() {
    round_trip(&DeviceType::PlcNode(PlcNode::default()));
    round_trip(&DeviceType::PlcNode(PlcNode {
        network: Text::new("Line 1").ok(),
        address: NetAddress::parse("10.0.0.7"),
        cpu: Some(DeviceId::from(9u128)),
        address_style: Some(AddressStyle::ByteBit),
        ..PlcNode::default()
    }));
    let mut g = ChannelGroup::new(DI, 16);
    g.channels.insert(
        3,
        Channel {
            text: Text::new("Pump").ok(),
            address: Text::new("I1.3").ok(),
            plc_variable: Text::new("Pump_Run").ok(),
            safe: Some(SafeState::Off),
            ..Channel::default()
        },
    );
    g.channels.insert(4, Channel { signal: Some(PT100), not_used: true, ..Channel::default() });
    let range = SignalRange::parse("-0.5..2.25 custom: pulses").ok();
    g.channels.insert(5, Channel { signal: Some(PT100), range, safety: Some(ChannelSafety::Standard), ..Channel::default() });
    let mut m = PlcSlot::new(PlcType::Mixed, vec![g, ChannelGroup::new(Signal::AnalogOut(AnalogSignal::Voltage0To10), 2)]);
    m.node = Some(DeviceId::from(7u128));
    m.slot_number = Some(4);
    m.attributes.safety_rated = true;
    m.attributes.calibration_certificate = true;
    m.address.start.input = Some(12);
    round_trip(&DeviceType::PlcSlot(m));
    for t in [
        PlcType::Cpu(Cpu { family: Text::new("S7-1500").ok() }),
        PlcType::Coupler(Coupler { protocol: Protocol::Ethercat }),
        PlcType::IoLink,
        PlcType::Position,
        PlcType::Drive(Drive { kind: DriveKind::Servo, axes: 2 }),
        PlcType::Communication(CommLink {
            protocol: Protocol::ModbusTcp,
            role: CommRole::Gateway,
            ports: vec![ecad_model::objects::plc::Port { name: Text::new("X1").ok() }],
        }),
        PlcType::Measurement,
        PlcType::SafetyLogic,
        PlcType::System(SystemKind::EndCap),
        PlcType::Custom(Text::new("Weighing").unwrap()),
    ] {
        round_trip(&DeviceType::PlcSlot(PlcSlot::new(t, Vec::new())));
    }
    for w in Protocol::WORDS.iter().chain(AddressStyle::WORDS) {
        assert!(!w.is_empty());
    }
    assert_eq!(AddressStyle::ByteBit.word(), "byte.bit");
}

/// An unknown word or field, an invalid address or a hidden character is a read error.
#[test]
fn reading_is_strict() {
    for bad in [
        r#"{"plc_node":{"colour":"red"}}"#,
        r#"{"plc_node":{"head":{"cpu":{}}}}"#,
        r#"{"plc_slot":{"plc_type":{"coupler":{"protocol":"fieldbus9"}}}}"#,
        r#"{"plc_node":{"address":"300.1.1.1"}}"#,
        r#"{"plc_node":{"address":"03"}}"#,
        // A type names itself; its channels say what they carry, each a signal of one kind.
        r#"{"plc_slot":{"groups":[]}}"#,
        r#"{"plc_slot":{"plc_type":"teleport"}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","groups":[{"signal":{"digital_in":"volts"},"count":4}]}}"#,
        r#"{"plc_slot":{"plc_type":"digital_out","groups":[{"signal":{"digital_out":"encoder"},"count":4}]}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","groups":[{"signal":"dc24v","count":4}]}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","groups":[{"signal":{"digital_in":"dc24v"},"count":257}]}}"#,
        r#"{"plc_slot":{"slot_number":1000,"plc_type":"digital_in"}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","address":{"size":0}}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","groups":[{"signal":{"digital_in":"dc24v"},"count":4,"channels":{"1":{"text":"a\u202eb"}}}]}}"#,
        r#"{"plc_slot":{"plc_type":"digital_in","attributes":{"rugged":true}}}"#,
    ] {
        assert!(serde_json::from_str::<DeviceType>(bad).is_err(), "{bad} is refused");
    }
}

/// Channels are numbered across a mixed slot's groups; one past the last count is the last
/// group's; a cleared channel is dropped.
#[test]
fn channels_number_across_groups() {
    let mut m = PlcSlot::new(PlcType::Mixed, vec![ChannelGroup::new(DI, 4), ChannelGroup::new(RELAY, 2)]);
    assert_eq!(m.channel_count(), 6);
    assert_eq!(m.signal_of(3), Some(&DI));
    assert_eq!(m.signal_of(4), Some(&RELAY));
    assert_eq!(m.signal_of(9), Some(&RELAY));
    assert!(m.edit_channel(5, |c| c.text = Text::new("Horn").ok()));
    assert_eq!(m.channels().into_iter().map(|(i, _)| i).collect::<Vec<_>>(), [5]);
    assert!(m.edit_channel(5, |c| c.text = None));
    assert!(m.channels().is_empty());
    let mut none = PlcSlot::new(PlcType::Drive(Drive { kind: DriveKind::Servo, axes: 2 }), Vec::new());
    assert!(!none.edit_channel(0, |c| c.text = Text::new("x").ok()));
}

/// A channel that states its own signal carries it and the others their group's, whatever the slot's type; stating
/// the group's again says nothing.
#[test]
fn a_channel_carries_its_own_signal_or_its_groups() {
    let mut m = PlcSlot::new(PlcType::DigitalIn, vec![ChannelGroup::new(DI, 4)]);
    assert!(m.edit_channel(2, |c| c.signal = Some(PT100)));
    let kinds: Vec<ChannelKind> = (0..4).filter_map(|i| m.signal_of(i)).map(Signal::kind).collect();
    assert_eq!(kinds, [ChannelKind::DigitalIn, ChannelKind::DigitalIn, ChannelKind::AnalogIn, ChannelKind::DigitalIn]);
    assert_eq!(m.plc_type, PlcType::DigitalIn, "the type is stated, not worked out");
    assert!(m.edit_channel(2, |c| c.signal = Some(DI)));
    assert!(m.channels().is_empty());
}

/// Every signal reads back from its word and from its exact name, and one of the person's own keeps its name.
#[test]
fn signals_read_back_from_their_names() {
    for kind in <ChannelKind as Word>::ALL {
        for s in kind.signals() {
            assert_eq!(s.kind(), *kind);
            assert_eq!(Signal::parse(*kind, &s.text()).as_ref(), Some(&s));
            assert_eq!(Signal::parse(*kind, s.label()).as_ref(), Some(&s));
        }
    }
    let own = Signal::parse(ChannelKind::AnalogIn, "custom: 0..50 mV").unwrap();
    assert_eq!(own.label(), "0..50 mV");
    assert_eq!(Signal::parse(ChannelKind::AnalogIn, &own.text()), Some(own));
    assert_eq!(Signal::parse(ChannelKind::DigitalOut, "Encoder"), None);
}

/// More channels join the last group; fewer drop the groups left with none, but the first says what they carry.
#[test]
fn a_channel_count_grows_and_shrinks_the_groups() {
    let mut m = PlcSlot::new(PlcType::Mixed, vec![ChannelGroup::new(DI, 4), ChannelGroup::new(RELAY, 2)]);
    assert!(m.set_channel_count(8));
    assert_eq!(m.groups.iter().map(|g| g.count).collect::<Vec<_>>(), [4, 4]);
    assert!(m.set_channel_count(3));
    assert_eq!((m.groups.len(), m.channel_count()), (1, 3));
    assert!(m.set_channel_count(0));
    assert_eq!(m.groups.len(), 1);
    assert!(!PlcSlot::new(PlcType::SafetyLogic, Vec::new()).set_channel_count(4));
}

/// A slot can be stated to draw nothing from the backplane; a negative current is out of range.
#[test]
fn a_slot_can_draw_no_backplane_current() {
    use ecad_model::geometry::units::MilliAmps;
    let mut m = PlcSlot { backplane_current: Some(MilliAmps(0.0)), ..PlcSlot::default() };
    assert_eq!(m.problem(), None);
    m.backplane_current = Some(MilliAmps(-1.0));
    assert!(m.problem().is_some());
}

/// The property keys the fields replaced are reserved.
#[test]
fn the_replaced_keys_are_reserved() {
    for k in
        ["plc.node", "plc.slot_number", "plc.channels", "plc.addr.start.input", "plc.addr.size", "plc.kind", "plc.ch.3.text", "plc.ch.0.plc_variable"]
    {
        assert!(is_reserved_on(Holder::Device, k), "{k}");
    }
    // A node's own slots became its field too; a display choice stays a value.
    assert!(is_reserved_on(Holder::Device, "plc.slots"), "plc.slots");
    assert!(!is_reserved_on(Holder::Device, "plc.text.address.show"), "a registry entry stays a value");
}

/// A node's network address: an IPv4 address in its one written form, or a node number.
#[test]
fn network_addresses_read_strictly() {
    assert_eq!(NetAddress::parse("192.168.0.10").map(|a| a.to_string()).as_deref(), Some("192.168.0.10"));
    assert_eq!(NetAddress::parse("7"), Some(NetAddress::Node(7)));
    for bad in ["300.1.1.1", "1.2.3", "1.2.3.4.5", "01.2.3.4", "65536", "x"] {
        assert_eq!(NetAddress::parse(bad), None, "{bad}");
    }
}

/// A PLC slot's channel point is keyed by its channel (`.0.in`). An old `I1.3` channel key is
/// unknown: a commit with it is refused, and a history holding it stops there when read (the
/// project opens read-only at the last good transaction). Nothing reads a channel out of its text.
/// A point of another symbol drawn for the slot (`L+`, `A1`) keeps its symbol's name.
#[test]
fn an_old_channel_key_on_a_slot_is_a_read_error() {
    use ecad_model::{Author, ConnectionPoint, ConnectionPointId, Device, Ledger, Op, Transaction, TxKind};
    let mut l = Ledger::new(0x0007_2cf2);
    let c: DeviceId = DeviceId::from(0x072c_0001u128);
    let good: ConnectionPointId = ConnectionPointId::from(0x072c_0002u128);
    let module = Device { device_type: DeviceType::PlcSlot(PlcSlot::new(PlcType::DigitalIn, vec![ChannelGroup::new(DI, 16)])), ..Device::default() };
    let point = |k: &str| ConnectionPoint {
        owner: c.into(),
        label: Some("1".parse().unwrap()),
        key: Some(k.parse().unwrap()),
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        role: None,
    };
    l.commit(
        Author::User,
        "slot",
        vec![Op::CreateDevice { id: c, device: module }, Op::AddConnectionPoint { id: good, connection_point: point(".0.in") }],
    )
    .unwrap();
    for (i, kept) in ["L+", "A1", "I1", "Q.0", "IN1.3"].into_iter().enumerate() {
        let t: ConnectionPointId = ConnectionPointId::from(0x072c_0300u128 + i as u128);
        l.commit(Author::User, "other symbol's point", vec![Op::AddConnectionPoint { id: t, connection_point: point(kept) }])
            .unwrap_or_else(|e| panic!("{kept}: {e}"));
    }
    let head = l.head();
    for old in ["I1.3", "Q0.0"] {
        let t: ConnectionPointId = ConnectionPointId::from(0x072c_0100u128);
        let e = l.commit(Author::User, "old key", vec![Op::AddConnectionPoint { id: t, connection_point: point(old) }]).unwrap_err().to_string();
        assert!(e.contains(&format!("keyed {old}")), "{old}: {e}");
    }
    assert_eq!(l.head(), head, "nothing was committed");
    // A history written elsewhere with the old key: read up to the transaction before it.
    let mut log = l.log().to_vec();
    let bad = Transaction {
        id: ecad_model::TxId(log.last().map_or(0, |t| t.id.0) + 1),
        seq: head + 1,
        author: Author::User,
        label: "old key".parse().unwrap(),
        kind: TxKind::Edit,
        time_ms: None,
        ops: vec![Op::AddConnectionPoint { id: ConnectionPointId::from(0x072c_0200u128), connection_point: point("I1.3") }],
    };
    log.push(bad);
    let (read, failure) = Ledger::replay_prefix(log, 0x0007_2cf2);
    assert_eq!(read.head(), head, "the last good transaction");
    let (at, e) = failure.expect("the old key is a read error");
    assert_eq!(at as u64, head);
    assert!(e.to_string().contains("keyed I1.3"), "{e}");
}

/// A range reads back what it writes, whichever parts of it are said, and tells a wrong unit from a wrong number.
#[test]
fn a_range_is_read_as_people_write_it_and_back() {
    for (typed, shown) in [
        ("0..10 bar", "0..10 bar"),
        ("0 to 10bar", "0..10 bar"),
        ("-50\u{2026}150 degc", "-50..150 °C"),
        ("0...0,5 M3/H", "0..0.5 m³/h"),
        ("0..3000 1/min", "0..3000 rpm"),
        ("0..", "0.."),
        ("..10 %", "..10 %"),
        ("mV", "mV"),
        ("0..10 custom: pulses", "0..10 pulses"),
        ("", ""),
    ] {
        let r = SignalRange::parse(typed).unwrap_or_else(|e| panic!("{typed}: {e:?}"));
        assert_eq!(r.to_string(), shown, "{typed}");
        assert_eq!(SignalRange::parse(&r.text()), Ok(r), "{typed}");
    }
    assert_eq!(SignalRange::parse("0..10 barr"), Err(RangeError::Unit("barr".into())));
    assert_eq!(SignalRange::parse("a..10 bar"), Err(RangeError::Value("a".into())));
    for text in [r#"{"min":1e300}"#, r#"{"unit":"furlong"}"#, r#"{"low":0}"#] {
        assert!(serde_json::from_str::<SignalRange>(text).is_err(), "{text}");
    }
    // Every unit is read by what it shows as, so none hides another.
    for u in EngineeringUnit::LISTED {
        assert_eq!(EngineeringUnit::parse(u.label()).as_ref(), Some(u));
    }
}
