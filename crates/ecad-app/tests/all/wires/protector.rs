//! An electronic circuit protector on a page added to the demo: what each channel is set to sizes its wire and is its
//! limit in Power, the wire to it is sized for its channels together, and a channel stands where its load is
//! (docs/user/devices.md, "Electronic circuit protectors").

use ecad_model::objects::devices::{DeviceType, ElectronicProtector, Protection};
use ecad_model::{DeviceId, PageId, WireId};
use serde_json::{Value, json};

use super::rating::H;
use super::volt_drop::{demo, device, rows, run};
use super::ways_to_a_load::line;
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

fn set(h: &mut H, tag: &str, key: &str, value: Value) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": key, "value": value}));
}

fn page(h: &mut H, devices: &[(&str, &str, [f64; 2])]) -> PageId {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "24 V"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    for (symbol, tag, at) in devices {
        run(h, "place", json!({"symbol": symbol, "at": at, "tag": tag}));
        set(h, tag, "location", json!("+CP1"));
    }
    page
}

fn protector(h: &mut H, tag: &str) -> ElectronicProtector {
    let c = device(h, tag);
    match &doc(h).devices()[&c].device_type {
        DeviceType::Protection(Protection::ElectronicProtector(p)) => p.clone(),
        other => panic!("{tag} is {other:?}"),
    }
}

fn sized(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0].clone()
}

fn amps(h: &mut H, w: WireId) -> f64 {
    let v = sized(h, w);
    v["sized_for"]["amps"].as_f64().unwrap_or_else(|| panic!("{v}"))
}

fn of(h: &mut H, kind: &str, tag: &str) -> Vec<String> {
    rows(h, kind).into_iter().filter(|r| r.contains(tag)).collect()
}

/// The lamp `tag` of `draws` past channel `n` of -F95, and the wire to it.
fn lamp(h: &mut H, page: PageId, tag: &str, draws: &str, n: &str, from: [f64; 2]) -> WireId {
    run(h, "place", json!({"symbol": "lamp", "at": [from[0], from[1] - 40.0], "tag": tag}));
    set(h, tag, "rating.current", json!(draws));
    let to = pin(h, page, tag, "X1");
    line(h, &[from, to], None).unwrap_or_else(|| panic!("no wire from channel {n}"))
}

/// -G95 gives 40 A. Channels 1 and 2 of -F95 are set to 4 A and 6 A: the wire to its feed is sized for 10 A, and each wire
/// from a channel for that channel. A channel with a wire and no current set is not known, so the 40 A count again.
#[test]
fn each_channel_is_what_the_wires_past_it_are_sized_for() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("psu", "G95", [60.0, 240.0]), ("ecp4", "F95", [120.0, 180.0])]);
    set(h, "G95", "rating.current", json!("40 A"));
    assert_eq!(protector(h, "F95").channels, 4);
    set(h, "F95", "rating.1", json!("4 A"));
    set(h, "F95", "rating.2", json!("6"));
    let (plus, fed) = (pin(h, page, "G95", "+"), pin(h, page, "F95", "L+"));
    let feed = line(h, &[plus, [plus[0], 215.0], [fed[0], 215.0], fed], Some("24V")).unwrap();
    assert_eq!(amps(h, feed), 10.0);
    assert_eq!(
        of(h, "rating-fed-breakers", "-G95"),
        ["Wires from -G95 are sized for the breakers they feed, 10 A together, not for its 40 A output; keep them short."]
    );

    let one = pin(h, page, "F95", "1");
    let w = lamp(h, page, "H95", "5 A", "1", one);
    assert_eq!(amps(h, w), 4.0);
    assert!(sized(h, w).to_string().contains("-F95:1"), "{}", sized(h, w));
    assert_eq!(amps(h, feed), 10.0);
    // 5 A past a channel set to 4 A.
    let over = of(h, "power-over", "-F95:1");
    assert!(over.len() == 1 && over[0].contains("runs 5 A") && over[0].contains("4 A"), "{over:?}");
    set(h, "F95", "rating.1", json!("6 A"));
    assert!(of(h, "power-over", "-F95:1").is_empty());
    assert_eq!([amps(h, w), amps(h, feed)], [6.0, 12.0]);

    let three = pin(h, page, "F95", "3");
    let unset = lamp(h, page, "H96", "1 A", "3", three);
    assert_eq!(amps(h, feed), 40.0);
    assert!(sized(h, unset)["sized_for"]["amps"].is_null(), "its own channel has none");
    set(h, "F95", "rating.3", json!("2 A"));
    assert_eq!([amps(h, unset), amps(h, feed)], [2.0, 14.0]);
    // Channels 1 and 2 are no pole of a breaker, though 3 and 4 are both wired and only 1 of these is.
    let four = pin(h, page, "F95", "4");
    lamp(h, page, "H97", "1 A", "4", four);
    assert!(of(h, "supply-dead-end", "-F95").is_empty());

    // A channel it does not have, and what is no current.
    let id = device(h, "F95");
    for (key, value) in [("rating.5", "4 A"), ("rating.L+", "4 A"), ("rating.1", "C6")] {
        assert!(h.state_mut().cad.run("setprop", json!({"device": id.hex(), "key": key, "value": value})).is_err(), "{key} {value}");
    }
    // What its plate says keeps what its channels are set to.
    set(h, "F95", "rating", json!("1-10 A 24 V DC 1P"));
    let p = protector(h, "F95");
    assert_eq!((p.settings.len(), p.current_range.map(|r| r.to_string())), (3, Some("1–10 A".into())));
}

/// Its feed alone, and channels drawn by their loads: each takes the next free number, and the device has as many as are
/// drawn. A reset input adds none, and leads to no channel.
#[test]
fn a_channel_stands_where_its_load_is() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("ecpfeed", "F95", [60.0, 240.0])]);
    let c = device(h, "F95");
    assert_eq!(protector(h, "F95").channels, 0);
    for x in [120.0, 150.0, 180.0] {
        run(h, "place", json!({"symbol": "ecpchannel", "at": [x, 200.0], "device": c.hex()}));
    }
    assert_eq!(protector(h, "F95").channels, 3);
    run(h, "undo", json!({}));
    assert_eq!(protector(h, "F95").channels, 2, "one step takes both back");
    run(h, "place", json!({"symbol": "ecpreset", "at": [220.0, 200.0], "device": c.hex()}));
    assert_eq!(protector(h, "F95").channels, 2);

    set(h, "F95", "rating.2", json!("4 A"));
    let two = pin(h, page, "F95", "2");
    let w = lamp(h, page, "H95", "1 A", "2", two);
    assert_eq!(amps(h, w), 4.0);
    // The current stands beside the channel it is set on.
    let texts = ecad_engine::devices::draw::all_texts_on_page(&doc(h), page);
    let beside: Vec<_> = texts.iter().filter(|t| t.text.value == "4 A").map(|t| t.text.at).collect();
    assert_eq!(beside.len(), 1, "{beside:?}");
    assert!((beside[0].x - two[0]).abs() < 5.0, "{beside:?} beside {two:?}");

    // The feed lists the channels, and each shows where the feed is; a signal contact the part offers makes none of them too
    // many.
    set(h, "F95", "contacts", json!("1NO"));
    let refs: Vec<_> = {
        let d = doc(h);
        let mut places = ecad_electrical::references::devices::places::Places::new(&d);
        let dev = ecad_electrical::references::devices::classify::device(&d, c);
        ecad_electrical::references::devices::table::listed_rows(&d, &mut places, &dev).into_iter().map(|r| r.labels.join("/")).collect()
    };
    assert_eq!(refs, ["L+/1", "L+/2", "13/14"]);
    assert!(of(h, "too-many-contacts", "-F95").is_empty());

    // Fewer channels than are drawn is a row, not a refusal.
    assert!(of(h, "symbol-mismatch", "-F95").is_empty());
    let row = |h: &mut H| of(h, "symbol-mismatch", "-F95");
    set(h, "F95", "rating.channels", json!("6"));
    assert!(row(h).is_empty(), "spare channels are fine");
    set(h, "F95", "rating.2", Value::Null);
    set(h, "F95", "rating.channels", json!("1"));
    assert!(row(h).len() == 1 && row(h)[0].ends_with("-F95 draws channel 2; its Channels is 1"), "{:?}", row(h));

    // A channel is part of a protector only.
    let other: DeviceId = device(h, "H95");
    let e = h.state_mut().cad.run("place", json!({"symbol": "ecpchannel", "at": [250, 200], "device": other.hex()}));
    assert!(e.is_err());
}
