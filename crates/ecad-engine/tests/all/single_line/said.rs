//! What stands beside the symbols of a single-line page (`docs/user/single-line.md`): a device's ratings, the supply, a way, a busbar.

use ecad_electrical::references::devices::table::Shape;
use ecad_model::{AidId, PageId, Pt, SingleLine};
use serde_json::{Value, json};

use super::{busbar, feed, page, texts};
use crate::common::{H, id};

/// A device placed by ECAD's own symbol `key`, rated `rating`.
fn rated(h: &mut H, key: &str, at: (f64, f64), rating: &str) -> Value {
    let v = super::symbol(h, key, at, None);
    h.run("setprop", json!({"device": v["device"], "key": "rating", "value": rating})).unwrap_or_else(|e| panic!("{key}: {e}"));
    v
}

fn has(all: &[String], want: &[&str]) {
    let found = all.windows(want.len()).any(|w| w.iter().zip(want).all(|(a, b)| a == b));
    assert!(found, "{want:?} under each other, in {all:?}");
}

#[test]
fn a_symbol_says_its_devices_ratings_a_field_to_a_line() {
    let mut h = H::new(0x2421);
    let page = page(&mut h);
    let motor = rated(&mut h, "slmotor", (100., 100.), "7.5 kW 400 V 15.2 A 50 Hz DOL");
    h.run("setprop", json!({"device": motor["device"], "key": "description", "value": "Feed pump"})).unwrap();
    let incomer = rated(&mut h, "slmccb", (100., 180.), "250 A 36 kA");
    assert!(incomer["tag"].as_str().unwrap().starts_with("-Q"), "the letter of its kind: {incomer}");
    rated(&mut h, "slfuse", (150., 180.), "63 A gG 80 kA");
    rated(&mut h, "slmpcb", (200., 180.), "9-14 A 50 kA");
    rated(&mut h, "sltrafo", (250., 180.), "690/400 V 250 kVA uk 4%");
    let m = motor["tag"].as_str().unwrap().to_string();
    let all = texts(&mut h, page);
    has(&all, &[&m, "Feed pump", "400 V", "7.5 kW", "15.2 A"]);
    for want in [vec!["250 A", "36 kA"], vec!["63 A", "80 kA"], vec!["690 V AC / 400 V AC", "250 kVA", "uk 4 %"]] {
        has(&all, &want);
    }
    assert!(all.iter().any(|t| t.contains("14 A")) && !all.iter().any(|t| t.contains("50 Hz")), "{all:?}");
    // A blank one leaves no gap, and nothing is made up for it.
    h.run("setprop", json!({"device": motor["device"], "key": "rating", "value": "7.5 kW"})).unwrap();
    has(&texts(&mut h, page), &[&m, "Feed pump", "7.5 kW"]);
    // Which lines there are is the project's to say.
    h.run("setdefault", json!({"key": "rating.single_line.motor", "level": "project", "value": "starting, power"})).unwrap();
    h.run("setprop", json!({"device": motor["device"], "key": "rating", "value": "7.5 kW 400 V DOL"})).unwrap();
    has(&texts(&mut h, page), &[&m, "Feed pump", "DOL", "7.5 kW"]);
    assert!(h.run("setdefault", json!({"key": "rating.single_line.motor", "level": "project", "value": "colour"})).is_err());
    h.check();
}

#[test]
fn a_rating_kept_as_a_note_is_shown_as_it_was_typed() {
    let mut h = H::new(0x2422);
    let page = page(&mut h);
    let ct = rated(&mut h, "slct", (100., 100.), "200/5 A cl. 1");
    has(&texts(&mut h, page), &[ct["tag"].as_str().unwrap(), "200/5 A cl. 1"]);
}

#[test]
fn a_transformer_of_a_site_a_meter_and_a_current_transformer_say_what_they_are() {
    let mut h = H::new(0x2426);
    let page = page(&mut h);
    let t = rated(&mut h, "sltrafo", (100., 180.), "11 kV / 400 V 1000 kVA uk 6 %");
    h.run("setprop", json!({"device": t["device"], "key": "rating.vector_group", "value": "dyn11"})).unwrap();
    has(&texts(&mut h, page), &["11 kV AC / 400 V AC", "1000 kVA", "uk 6 %", "Dyn11"]);
    for (key, at) in [("slct", (150., 180.)), ("slmeter", (200., 180.))] {
        let v = super::symbol(&mut h, key, at, None);
        let mut set = |value: &str| h.run("setprop", json!({"device": v["device"], "key": "rating.ratio", "value": value}));
        assert!(set("much").unwrap_err().contains("400/5 A"), "{key}");
        set("400/5").unwrap();
        assert!(texts(&mut h, page).iter().any(|t| t.contains("400/5 A")), "{key}");
        h.run("setprop", json!({"device": v["device"], "key": "rating.ratio", "value": ""})).unwrap();
        assert!(!texts(&mut h, page).iter().any(|t| t.contains("400/5 A")), "{key}: blank prints nothing");
    }
    // A supply of a control circuit is no site's, and a lamp reads through no current transformer.
    let psu = super::symbol(&mut h, "slpsu", (250., 180.), None);
    let said = h.run("setprop", json!({"device": psu["device"], "key": "rating.voltages", "value": "11 kV AC / 24 V DC"})).unwrap_err();
    assert!(said.contains("out of range"), "{said}");
    h.check();
}

#[test]
fn the_supply_is_the_projects_and_no_device() {
    let mut h = H::new(0x2423);
    let page = page(&mut h);
    let devices = h.doc().devices().len();
    let v = h.run("singlelinesupply", json!({"at": [100, 250], "name": "Site supply"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("no voltage yet"), "{v}");
    assert_eq!(texts(&mut h, page), ["Site supply"]);
    for typed in ["11 kV 3~ 50 Hz", "11000 V 3~ 50 Hz"] {
        h.run("setdefault", json!({"key": "wiring.incoming_supply", "level": "project", "value": typed})).unwrap();
        has(&texts(&mut h, page), &["Site supply", "11 kV 3~ 50 Hz"]);
    }
    h.run("setdefault", json!({"key": "wiring.incoming_supply", "level": "project", "value": "400/230 V 3~ 50 Hz"})).unwrap();
    has(&texts(&mut h, page), &["Site supply", "400/230 V 3~ 50 Hz"]);
    let said = h.run("setprop", json!({"aids": [v["aid"]], "key": "supply", "value": "24 V DC"})).unwrap_err();
    assert!(said.contains("the project's Incoming supply"), "{said}");
    h.run("setprop", json!({"aids": [v["aid"]], "key": "name", "value": "Grid"})).unwrap();
    has(&texts(&mut h, page), &["Grid", "400/230 V 3~ 50 Hz"]);
    for (typed, shown) in [("25kA", "25 kA"), ("500 mva", "500 MVA")] {
        h.run("setprop", json!({"aids": [v["aid"]], "key": "fault_level", "value": typed})).unwrap();
        has(&texts(&mut h, page), &["Grid", "400/230 V 3~ 50 Hz", shown]);
    }
    assert!(h.run("setprop", json!({"aids": [v["aid"]], "key": "fault_level", "value": "25"})).is_err(), "a current or a power: it says which");
    h.run("setprop", json!({"aids": [v["aid"]], "key": "fault_level", "value": ""})).unwrap();
    assert!(!texts(&mut h, page).iter().any(|t| t.contains("MVA")));
    h.run("singlelinesupply", json!({"at": [200, 250], "name": "Generator", "fault_level": "6 kA"})).unwrap();
    has(&texts(&mut h, page), &["Generator", "400/230 V 3~ 50 Hz", "6 kA"]);
    assert_eq!(h.doc().devices().len(), devices);
    h.check();
}

#[test]
fn a_way_says_what_it_goes_to_or_that_it_is_spare() {
    let mut h = H::new(0x2424);
    let page = page(&mut h);
    let bar = busbar(&mut h);
    h.run("setprop", json!({"aids": [bar.hex()], "key": "rated_current", "value": "400 A"})).unwrap();
    let way = h.run("singlelineway", json!({"at": [100, 150], "name": "Workshop", "power": "15 kW", "current": 32})).unwrap();
    let line = feed(&mut h, (100., 220.), (100., 160.), json!({}));
    let all = texts(&mut h, page);
    has(&all, &["Main busbar", "400/230 V 3~ 50 Hz, 400 A"]);
    has(&all, &["Workshop", "15 kW", "32 A"]);
    for (key, value) in [("name", ""), ("power", ""), ("rated_current", ""), ("spare", "yes")] {
        h.run("setprop", json!({"aids": [way["aid"]], "key": key, "value": value})).unwrap();
    }
    let all = texts(&mut h, page);
    assert!(all.iter().any(|t| t == "Spare") && !all.iter().any(|t| t == "Workshop" || t == "15 kW"), "{all:?}");
    for bad in [("power", "much"), ("rated_current", "-4 A"), ("spare", "perhaps"), ("supply", "24 V DC")] {
        assert!(h.run("setprop", json!({"aids": [way["aid"]], "key": bad.0, "value": bad.1})).is_err(), "{bad:?}");
    }
    // A dot where the feed joins the busbar, and none at the way.
    let (doc, feed): (_, AidId) = (h.doc(), id(&line, "aid"));
    let around = |at: Pt| {
        let parts = ecad_electrical::single_line::draw::parts_on_page(&doc, page, &ecad_engine::styles::draw::LOOK);
        let near = |p: &Pt| (p.x - at.x).hypot(p.y - at.y) < 1.5;
        let of = |rep| ecad_electrical::single_line::of_rep(&doc, rep).is_some_and(|(a, _)| a == feed);
        parts.iter().filter(|p| of(p.rep) && matches!(&p.shape, Shape::Line(a, b) if near(a) && near(b))).count()
    };
    assert!(around(Pt::new(100., 220.)) > 8 && around(Pt::new(100., 160.)) == 0);
    h.check();
}

#[test]
fn a_copied_page_has_its_supply_and_its_ways() {
    let mut h = H::new(0x2425);
    let page = page(&mut h);
    h.run("singlelinesupply", json!({"at": [100, 250], "name": "Site supply"})).unwrap();
    h.run("singlelineway", json!({"at": [100, 150], "spare": true})).unwrap();
    feed(&mut h, (100., 240.), (100., 160.), json!({}));
    let copy: PageId = id(&h.run("duplicatepage", json!({"page": page.hex()})).unwrap(), "page");
    assert_eq!(texts(&mut h, copy), texts(&mut h, page));
    let doc = h.doc();
    let of = |page| {
        let feeds: Vec<_> = ecad_electrical::single_line::lines_on(&doc, page).map(|l| l.path).collect();
        let symbols: Vec<&SingleLine> =
            ecad_electrical::single_line::symbols_on(&doc, page).filter_map(|s| ecad_electrical::single_line::of_aid(&doc, s.aid)).collect();
        (feeds, symbols)
    };
    assert_eq!(of(copy), of(page));
    h.check();
}
