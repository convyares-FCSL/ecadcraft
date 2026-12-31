//! Addresses, and a person's yes to one.

use ecad_plc_link::address::{Address, AdsAddress, Approved};

#[test]
fn an_address_is_read_as_it_is_written() {
    let address: Address = " 10.0.0.1.1.1:851 ".parse().unwrap();
    assert_eq!(address, Address::Ads(AdsAddress { net_id: [10, 0, 0, 1, 1, 1], port: 851 }));
    assert_eq!(address.to_string(), "10.0.0.1.1.1:851");
}

#[test]
fn what_is_no_address_is_refused() {
    for text in ["", "10.0.0.1.1.1", "10.0.0.1.1:851", "10.0.0.1.1.1.1:851", "10.0.0.256.1.1:851", "10.0.0.1.1.1:70000", "plc:851"] {
        assert!(text.parse::<Address>().is_err(), "{text}");
    }
}

#[test]
fn a_yes_holds_only_for_the_address_it_was_given_to() {
    let address: Address = "10.0.0.1.1.1:851".parse().unwrap();
    assert_eq!(Approved::by_person(address.clone(), "10.0.0.1.1.1:851").unwrap().address(), address);
    for confirmed in ["", "yes", "10.0.0.1.1.1:852", "10.0.0.2.1.1:851"] {
        assert!(Approved::by_person(address.clone(), confirmed).is_err(), "{confirmed}");
    }
}

#[test]
fn an_opc_ua_server_is_a_url_with_a_computer_and_nothing_secret() {
    for (text, url) in [
        ("opc.tcp://192.168.0.10:4840", "opc.tcp://192.168.0.10:4840"),
        (" OPC.TCP://PLC-1:4840/Server/Path ", "opc.tcp://plc-1:4840/Server/Path"),
        ("opc.tcp://plc", "opc.tcp://plc"),
        ("opc.tcp://[fe80::1]:4840", "opc.tcp://[fe80::1]:4840"),
        ("opc.tcp://[fe80::1]", "opc.tcp://[fe80::1]"),
    ] {
        let address: Address = text.parse().unwrap();
        assert!(matches!(&address, Address::OpcUa(of) if of.url() == url), "{text}: {address}");
        assert_eq!(url.parse::<Address>().unwrap(), address);
    }
    for text in [
        "opc.tcp://",
        "opc.tcp://:4840",
        "opc.tcp://plc:0",
        "opc.tcp://plc:70000",
        "opc.tcp://plc:",
        "opc.tcp://user:secret@plc:4840",
        "opc.tcp://user@plc",
        "opc.tcp://a b:4840",
        "opc.tcp://[fe80::1",
        "opc.tcp://[fe80::1]4840",
        "http://plc:4840",
        "opc.tc",
        "\u{e4}pc.tcp://plc",
    ] {
        assert!(text.parse::<Address>().is_err(), "{text}");
    }
    let address: Address = "opc.tcp://plc:4840".parse().unwrap();
    assert!(Approved::by_person(address.clone(), "opc.tcp://plc:4841").is_err() && Approved::by_person(address, "opc.tcp://PLC:4840").is_ok());
}
