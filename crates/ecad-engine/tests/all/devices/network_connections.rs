//! Network connections of any device (docs/user/devices.md, "Network connections"): added, changed and removed one at a time,
//! copied without their addresses, and checked for an address the network does not have and one given twice.

use crate::common::{H, id};
use ecad_model::DeviceId;
use ecad_model::objects::network::{ConnectedBy, NetworkConnection};
use serde_json::{Value, json};

fn device(h: &mut H, tag: &str, x: i32) -> DeviceId {
    id(&h.run("place", json!({"symbol": "coil", "at": [x, 100], "tag": tag})).unwrap(), "device")
}

fn connect(h: &mut H, p: Value) -> Result<Value, String> {
    h.run("networkconnection", p).map_err(|e| e.to_string())
}

fn list(h: &mut H, c: DeviceId) -> Vec<NetworkConnection> {
    h.doc().devices()[&c].network_connections.clone()
}

/// What the rows of check `kind` say.
fn rows(h: &mut H, kind: &str) -> Vec<String> {
    let v = h.run("checks", json!({"kinds": [kind], "limit": 100})).unwrap();
    v["checks"].as_array().unwrap().iter().map(Value::to_string).collect()
}

/// A drive on two networks at once, each connection changed and removed by itself; what is left out stays, null clears.
#[test]
fn a_drive_has_two_connections_each_set_by_itself() {
    let mut h = H::new(0x51_01);
    let drive = device(&mut h, "T01", 100);
    let first = json!({"device": "-T01", "network": "PROFINET", "name": "Line 1", "address": "192.168.0.20", "ports": ["X1 P1", "X1 P2"]});
    connect(&mut h, first).unwrap();
    let v = connect(&mut h, json!({"device": "-T01", "network": "ethernet_ip"})).unwrap();
    assert_eq!(v["connections"].as_array().unwrap().len(), 2);
    connect(&mut h, json!({"device": "-T01", "connection": 2, "address": "10.0.0.20"})).unwrap();
    connect(&mut h, json!({"device": "-T01", "connection": 1, "name": null})).unwrap();
    let now = list(&mut h, drive);
    assert_eq!(now[0].network_words(), "PROFINET");
    assert_eq!((now[0].address.unwrap().to_string(), now[0].ports.len()), ("192.168.0.20".into(), 2));
    assert_eq!((now[1].network_words(), now[1].address.unwrap().to_string()), ("EtherNet/IP".into(), "10.0.0.20".into()));
    connect(&mut h, json!({"device": "-T01", "connection": 1, "remove": true})).unwrap();
    assert_eq!(list(&mut h, drive), now[1..]);
    h.run("u", json!({})).unwrap();
    assert_eq!(list(&mut h, drive), now);
    // What cannot be read, or is not there, changes nothing.
    let head = h.head();
    for bad in [
        json!({"device": "-T01", "connection": 3, "address": "1"}),
        json!({"device": "-T01", "connection": 0}),
        json!({"device": "-T01", "connection": 1, "address": "300.1.1.1"}),
        json!({"device": "-T01", "connection": 1, "network": "fieldbus9"}),
        json!({"device": "-T01", "remove": true}),
    ] {
        assert!(connect(&mut h, bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(connect(&mut h, json!({"device": "-T01", "connection": 1, "address": "192.168.0.20"})).unwrap()["changed"], json!(false));
    assert_eq!(h.head(), head);
}

/// How a device is connected is said beside the rest, by its word or as people write it, and cleared with null.
#[test]
fn how_a_device_is_connected_is_set_and_cleared() {
    let mut h = H::new(0x51_06);
    let drive = device(&mut h, "T01", 100);
    let v = connect(&mut h, json!({"device": "-T01", "network": "RS-485", "name": "Pumps", "connected_by": "D-sub"})).unwrap();
    assert_eq!((&v["connections"][0]["network"], &v["connections"][0]["connected_by"]), (&json!("rs485"), &json!("dsub")));
    connect(&mut h, json!({"device": "-T01", "connection": 1, "connected_by": "terminals"})).unwrap();
    let now = list(&mut h, drive);
    assert_eq!((now[0].network_words(), now[0].connected_by), ("RS-485 Pumps".into(), Some(ConnectedBy::Terminals)));
    connect(&mut h, json!({"device": "-T01", "connection": 1, "connected_by": null})).unwrap();
    assert_eq!(list(&mut h, drive)[0], NetworkConnection { connected_by: None, ..now[0].clone() });
    h.run("u", json!({})).unwrap();
    assert_eq!(list(&mut h, drive), now);
    for bad in [json!({"device": "-T01", "connection": 1, "connected_by": "glue"}), json!({"device": "-T01", "network": "serial"})] {
        assert!(connect(&mut h, bad.clone()).is_err(), "{bad}");
    }
}

/// A slot has its own; its node is refused and says where they go.
#[test]
fn a_slot_has_its_own_and_a_node_none() {
    let mut h = H::new(0x51_02);
    let cpu: DeviceId = id(&h.run("place", json!({"symbol": "plccpu", "at": [40, 40]})).unwrap(), "device");
    connect(&mut h, json!({"device": "-N01S00", "connection": 1, "network": "profinet", "address": "192.168.0.10"})).unwrap();
    assert_eq!(list(&mut h, cpu).len(), 1);
    let why = connect(&mut h, json!({"device": "-N01", "network": "profinet"})).unwrap_err();
    assert!(why.contains("its slots'"), "{why}");
}

/// One address twice on one network is a row for each device, and follows a change of either alone. The same address on
/// another network, or on no network, is none.
#[test]
fn an_address_given_twice_on_one_network_is_a_check() {
    let mut h = H::new(0x51_03);
    for (tag, x) in [("T01", 100), ("T02", 150), ("T03", 200)] {
        device(&mut h, tag, x);
    }
    for (tag, network, name) in [("-T01", "profinet", "Line 1"), ("-T02", "profinet", "LINE 1"), ("-T03", "profinet", "Line 2")] {
        connect(&mut h, json!({"device": tag, "network": network, "name": name, "address": "192.168.0.20"})).unwrap();
    }
    let twice = "network-address-twice";
    let found = rows(&mut h, twice);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().any(|r| r.contains("-T01: 192.168.0.20 on PROFINET Line 1 is also the address of -T02")), "{found:?}");
    // -T02 leaves: -T01, which nobody touched, is right too.
    connect(&mut h, json!({"device": "-T02", "connection": 1, "address": "192.168.0.21"})).unwrap();
    assert!(rows(&mut h, twice).is_empty());
    // -T03 comes to the network -T01 is on.
    connect(&mut h, json!({"device": "-T03", "connection": 1, "name": "Line 1"})).unwrap();
    assert_eq!(rows(&mut h, twice).len(), 2);
    h.run("ecaddelete", json!({"device": "-T03"})).or_else(|_| h.run("devicedelete", json!({"device": "-T03"}))).unwrap();
    assert!(rows(&mut h, twice).is_empty());
    // An address on no network clashes with nothing.
    for tag in ["-T01", "-T02"] {
        connect(&mut h, json!({"device": tag, "address": "9"})).unwrap();
    }
    assert!(rows(&mut h, twice).is_empty());
    // One device with one address on both its connections is told once for each.
    connect(&mut h, json!({"device": "-T01", "connection": 2, "network": "canopen"})).unwrap();
    connect(&mut h, json!({"device": "-T01", "network": "canopen", "address": "9"})).unwrap();
    assert_eq!(rows(&mut h, twice).len(), 2);
}

/// An address its network does not have is stored as typed and told.
#[test]
fn an_address_its_network_does_not_have_is_a_check() {
    let mut h = H::new(0x51_04);
    device(&mut h, "T01", 100);
    connect(&mut h, json!({"device": "-T01", "network": "profibus", "address": "126"})).unwrap();
    let wrong = "network-address-wrong";
    let found = rows(&mut h, wrong);
    assert!(found.len() == 1 && found[0].contains("-T01: 126 is not an address on PROFIBUS, which has numbers from 0 to 125"), "{found:?}");
    connect(&mut h, json!({"device": "-T01", "connection": 1, "network": "profinet"})).unwrap();
    let found = rows(&mut h, wrong);
    assert!(found.len() == 1 && found[0].contains("which has IP addresses"), "{found:?}");
    connect(&mut h, json!({"device": "-T01", "connection": 1, "network": "ethernet"})).unwrap();
    let found = rows(&mut h, wrong);
    assert!(found.len() == 1 && found[0].contains("126 is not a device's address on Ethernet, which has IP addresses"), "{found:?}");
    connect(&mut h, json!({"device": "-T01", "connection": 1, "network": "rs485"})).unwrap();
    assert!(rows(&mut h, wrong).is_empty(), "the line says nothing of its addresses");
    connect(&mut h, json!({"device": "-T01", "connection": 1, "network": null})).unwrap();
    assert!(rows(&mut h, wrong).is_empty(), "no network, no result");
}

/// A copy is on the same networks and has no address there yet.
#[test]
fn a_copy_is_on_the_same_networks_without_an_address() {
    let mut h = H::new(0x51_05);
    let drive = device(&mut h, "T01", 100);
    connect(&mut h, json!({"device": "-T01", "network": "profinet", "name": "Line 1", "address": "192.168.0.20", "ports": ["P1"]})).unwrap();
    let before: std::collections::BTreeSet<DeviceId> = h.doc().devices().keys().copied().collect();
    h.run("ecadduplicate", json!({"device": drive.hex()})).unwrap();
    let copy = *h.doc().devices().keys().find(|c| !before.contains(c)).unwrap();
    let mut want = list(&mut h, drive);
    want[0].address = None;
    assert_eq!(list(&mut h, copy), want);
}

/// A CPU, a coupler and a communication slot come with one connection, of the network most of the project is on, however they are
/// added; a slot with channels comes with none, and what is there already is left as it is.
#[test]
fn what_joins_a_node_to_a_network_comes_with_its_connection() {
    let mut h = H::new(0x51_47);
    let networks = |h: &mut H, c: DeviceId| list(h, c).iter().map(NetworkConnection::network_words).collect::<Vec<_>>();
    let blank = vec![String::new()];
    let cpu: DeviceId = id(&h.run("plcadd", json!({"symbol": "plccpu"})).unwrap(), "device");
    assert_eq!(networks(&mut h, cpu), blank, "the project is on no network yet");
    for (i, network) in ["profinet", "io_link", "io_link", "profibus", "profinet", "rs232", "rs232", "rs232"].into_iter().enumerate() {
        let tag = format!("T{i:02}");
        device(&mut h, &tag, 60 + 40 * i as i32);
        connect(&mut h, json!({"device": format!("-{tag}"), "network": network})).unwrap();
    }
    let profinet = vec!["PROFINET".to_string()];
    let placed: DeviceId = id(&h.run("place", json!({"symbol": "plcim", "at": [60, 200]})).unwrap(), "device");
    let by_type: DeviceId = id(&h.run("plcadd", json!({"plc_type": "CM"})).unwrap(), "device");
    let by_symbol: DeviceId = id(&h.run("plcadd", json!({"symbol": "plccm"})).unwrap(), "device");
    for c in [placed, by_type, by_symbol] {
        assert_eq!(networks(&mut h, c), profinet, "IO-Link and RS-232 are no network of a node");
    }
    assert_eq!(networks(&mut h, cpu), blank, "the one there before stays as it was");
    let di: DeviceId = id(&h.run("plcadd", json!({"symbol": "plcdi"})).unwrap(), "device");
    assert_eq!(list(&mut h, di), []);
    // Changed, and taken away, as any other.
    connect(&mut h, json!({"device": placed.hex(), "connection": 1, "network": "ethercat"})).unwrap();
    assert_eq!(networks(&mut h, placed), ["EtherCAT"]);
    connect(&mut h, json!({"device": placed.hex(), "connection": 1, "remove": true})).unwrap();
    assert_eq!(list(&mut h, placed), []);
    h.check();
}
