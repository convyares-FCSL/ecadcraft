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
    assert_eq!(Approved::by_person(address, "10.0.0.1.1.1:851").unwrap().address(), address);
    for confirmed in ["", "yes", "10.0.0.1.1.1:852", "10.0.0.2.1.1:851"] {
        assert!(Approved::by_person(address, confirmed).is_err(), "{confirmed}");
    }
}
