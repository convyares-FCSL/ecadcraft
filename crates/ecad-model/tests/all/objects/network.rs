//! Network connections of a device: they round-trip and read strictly, an address is one its network has, and the project
//! finds the connections at one place without walking its devices.

use ecad_model::objects::network::{ConnectedBy, MAX_CONNECTIONS, NetAddress, NetworkConnection, NetworkType};
use ecad_model::{Author, Device, DeviceId, IdAllocator, Ledger, Op};

fn on(network: NetworkType, name: &str, address: &str) -> NetworkConnection {
    NetworkConnection { network: Some(network), name: name.parse().ok(), address: NetAddress::parse(address), ..NetworkConnection::default() }
}

/// Any device has them, one or several, and a device with none writes nothing.
#[test]
fn a_devices_connections_round_trip() {
    let both = vec![
        NetworkConnection { ports: vec!["X1 P1".parse().unwrap(), "X1 P2".parse().unwrap()], ..on(NetworkType::Profinet, "Line 1", "192.168.0.10") },
        on(NetworkType::Profibus, "", "4"),
        NetworkConnection { connected_by: Some(ConnectedBy::Dsub), ..on(NetworkType::Rs485, "", "") },
        NetworkConnection::default(),
    ];
    let d = Device { network_connections: both, ..Device::default() };
    let text = serde_json::to_string(&d).unwrap();
    assert_eq!(serde_json::from_str::<Device>(&text).unwrap(), d, "{text}");
    assert!(!serde_json::to_string(&Device::default()).unwrap().contains("network"));
    for bad in [
        r#"{"network":"fieldbus9"}"#,
        r#"{"network":"serial"}"#,
        r#"{"connected_by":"glue"}"#,
        r#"{"address":"300.1.1.1"}"#,
        r#"{"address":"03"}"#,
        r#"{"address":7}"#,
        r#"{"protocol":"profinet"}"#,
        r#"{"ports":["a\u202eb"]}"#,
    ] {
        assert!(serde_json::from_str::<NetworkConnection>(bad).is_err(), "{bad} is refused");
    }
}

/// An address is an IPv4 address in its one written form, or a number.
#[test]
fn network_addresses_read_strictly() {
    assert_eq!(NetAddress::parse("192.168.0.10").map(|a| a.to_string()).as_deref(), Some("192.168.0.10"));
    assert_eq!(NetAddress::parse("7"), Some(NetAddress::Number(7)));
    for bad in ["300.1.1.1", "1.2.3", "1.2.3.4.5", "01.2.3.4", "65536", "x"] {
        assert_eq!(NetAddress::parse(bad), None, "{bad}");
    }
}

/// Which addresses each type of network has, at both ends of the range.
#[test]
fn an_address_is_one_its_network_has() {
    for (network, fits, not) in [
        (NetworkType::Profinet, &["192.168.0.10", "10.0.0.1"][..], &["7", "0.0.0.0", "127.0.0.1", "224.0.0.1", "255.255.255.255"][..]),
        (NetworkType::EthernetIp, &["172.16.4.2"], &["3"]),
        (NetworkType::ModbusTcp, &["192.168.0.10"], &["3"]),
        (NetworkType::Ethernet, &["192.168.0.10"], &["3"]),
        (NetworkType::Ethercat, &["1", "1001"], &["0", "192.168.0.10"]),
        (NetworkType::Profibus, &["0", "125"], &["126", "192.168.0.10"]),
        (NetworkType::ModbusRtu, &["1", "247"], &["0", "248"]),
        (NetworkType::Canopen, &["1", "127"], &["0", "128"]),
        (NetworkType::Devicenet, &["0", "63"], &["64"]),
        (NetworkType::Rs232, &["1", "10.0.0.1"], &[]),
        (NetworkType::Rs422, &["1", "10.0.0.1"], &[]),
        (NetworkType::Rs485, &["0", "247"], &[]),
        (NetworkType::IoLink, &["1", "10.0.0.1"], &[]),
        (NetworkType::Custom, &["0", "10.0.0.1"], &[]),
    ] {
        let takes = |t: &&str| network.address_form().takes(NetAddress::parse(t).unwrap());
        assert!(fits.iter().all(&takes), "{network:?}");
        assert!(!not.iter().any(&takes), "{network:?}");
    }
}

/// The connections at an address of a network, however its name is written, follow every change; the most a device has is
/// kept.
#[test]
fn the_connections_at_a_place_follow_every_change() {
    let mut l = Ledger::new(0x51_11);
    let mut ids = IdAllocator::seeded(0x51_11);
    let (a, b): (DeviceId, DeviceId) = (ids.fresh(), ids.fresh());
    let first = Device { network_connections: vec![on(NetworkType::Profinet, "Line 1", "10.0.0.7")], ..Device::default() };
    let second = Device {
        network_connections: vec![on(NetworkType::Profibus, "", "7"), on(NetworkType::Profinet, "LINE 1", "10.0.0.7")],
        ..Device::default()
    };
    let make = vec![Op::CreateDevice { id: a, device: first.clone() }, Op::CreateDevice { id: b, device: second.clone() }];
    l.commit(Author::User, "add", make).unwrap();
    let place = first.network_connections[0].place();
    let at = |l: &Ledger| l.document().connections_at(&place).collect::<std::collections::BTreeSet<_>>();
    assert_eq!(at(&l), [(a, 0), (b, 1)].into());
    assert_eq!(l.document().network_connections().count(), 3);
    let after = Device { network_connections: second.network_connections[..1].to_vec(), ..second.clone() };
    l.commit(Author::User, "drop", vec![Op::ModifyDevice { id: b, before: second, after }]).unwrap();
    assert_eq!(at(&l), [(a, 0)].into());
    let many = Device { network_connections: vec![NetworkConnection::default(); MAX_CONNECTIONS + 1], ..first.clone() };
    let node = ecad_model::DeviceType::PlcNode(Default::default());
    let node = Device { device_type: node, network_connections: vec![NetworkConnection::default()], ..Device::default() };
    let made = l.commit(Author::User, "node", vec![Op::CreateDevice { id: ids.fresh(), device: node }]);
    assert!(made.is_err(), "a node's are its slots'");
    assert!(l.commit(Author::User, "too many", vec![Op::ModifyDevice { id: a, before: first, after: many }]).is_err());
}
