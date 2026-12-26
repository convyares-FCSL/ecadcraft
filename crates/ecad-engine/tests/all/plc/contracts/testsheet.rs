//! The I/O test sheet as a page and as the release's list.

use ecad_model::{DeviceId, PageId};
use serde_json::json;

use crate::common::{H, id};
use crate::plc::contracts::placed;
use crate::plc::visuals::{sheets_of, texts};

/// A CPU, a digital input slot of 4 with a lamp on channel 0, and an analogue input slot of 4.
fn fixture(seed: u64) -> (H, DeviceId, DeviceId) {
    let mut h = H::numbered(seed);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    let ai = placed(&mut h, "plcai", 140.0, 400.0);
    h.run("setprop", json!({"device": di.hex(), "key": "channels", "value": "4"})).unwrap();
    placed(&mut h, "lamp", 100.0, 260.0);
    h.wire_pp(&[(100.0, 255.0), (100.0, 150.0)]).unwrap();
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [105.0, 200.0]})).unwrap();
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 0, "text": "Door closed", "plc_variable": "Door_Closed"})).unwrap();
    h.run("plcchannel", json!({"slot": ai.hex(), "channel": 1, "text": "Tank pressure"})).unwrap();
    (h, di, ai)
}

fn page(h: &mut H) -> PageId {
    PageId(id(&h.run("newpage", json!({"generated": "iotest"})).unwrap(), "page"))
}

fn list(h: &mut H) -> Option<ecad_electrical::reports::Table> {
    let list = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "io-test").unwrap();
    h.cfg(|p| (list.build)(p.ledger.document(), p.reports()))
}

#[test]
fn every_channel_has_what_to_test_it_by_and_room_to_sign() {
    let (mut h, ..) = fixture(4271);
    let p = page(&mut h);
    let t = texts(&mut h, p);
    for want in ["I0.0", "Door_Closed", "Door closed", "Tank pressure", "Tested", "Initials", "Date", "0 %", "50 %", "100 %"] {
        assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
    }
    assert_eq!(t.iter().filter(|x| *x == "50 %").count(), 1, "for the analogue slot only");
    for who in ["Signatures", "Tested by", "Checked by", "Accepted by"] {
        assert_eq!(t.iter().filter(|x| *x == who).count(), 1, "{who} once, at the end");
    }
    let table = list(&mut h).unwrap();
    assert_eq!(table.rows.len(), 8, "every channel, spare ones too");
    let cell = |row: usize, head: &str| table.rows[row][table.headers.iter().position(|x| *x == head).unwrap()].text.clone();
    assert_eq!((cell(0, "Address"), cell(0, "PLC variable"), cell(0, "Terminal")), ("I0.0".into(), "Door_Closed".into(), "1".into()));
    assert!(!cell(0, "Device").is_empty() && !cell(0, "Wire").is_empty(), "its device and wire number: {:?}", table.rows[0]);
    assert_eq!((cell(0, "Tested"), cell(0, "Initials"), cell(4, "50 %")), Default::default(), "to write in");
}

#[test]
fn spares_are_left_out_by_choice_with_a_slot_that_has_no_other() {
    let (mut h, _, ai) = fixture(4272);
    let p = page(&mut h);
    h.run("setdefault", json!({"key": "plc.test.spares", "value": "no"})).unwrap();
    assert_eq!(list(&mut h).unwrap().rows.len(), 2);
    h.run("plcchannel", json!({"slot": ai.hex(), "channel": 1, "text": null})).unwrap();
    let t = texts(&mut h, p);
    assert!(!t.iter().any(|x| x == "50 %"), "the analogue slot is all spare: {t:?}");
    assert!(t.iter().any(|x| x == "Door closed"));
}

#[test]
fn channels_are_in_the_order_of_their_addresses_and_a_long_slot_goes_on() {
    let (mut h, di, _) = fixture(4273);
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 3, "address": "I0.1"})).unwrap();
    h.run("plcchannel", json!({"slot": di.hex(), "channel": 1, "address": "I0.10"})).unwrap();
    let table = list(&mut h).unwrap();
    let at = table.headers.iter().position(|x| *x == "Address").unwrap();
    let order: Vec<String> = table.rows.iter().take(4).map(|r| r[at].text.clone()).collect();
    assert_eq!(order, ["I0.0", "I0.1", "I0.2", "I0.10"]);
    // More channels than a sheet holds: the signatures are on the last sheet alone.
    h.run("setprop", json!({"device": di.hex(), "key": "channels", "value": "64"})).unwrap();
    let p = page(&mut h);
    assert!(sheets_of(&mut h, p) > 1);
    let t = texts(&mut h, p);
    assert!(t.iter().any(|x| x.ends_with("(continued)")), "{t:?}");
    assert_eq!(t.iter().filter(|x| *x == "Signatures").count(), 1);
}

#[test]
fn a_project_with_no_channels_says_so() {
    let mut h = H::new(4274);
    let p = page(&mut h);
    assert!(texts(&mut h, p).iter().any(|t| t == "No PLC slots with channels."));
    assert!(list(&mut h).is_none());
}
