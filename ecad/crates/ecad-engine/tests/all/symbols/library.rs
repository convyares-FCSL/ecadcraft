//! The component library build-up, in-process, through the
//! commands' JSON: every new symbol places with its family's prefix, labels and description, the
//! definition is embedded once; change-over contacts join by the sequence digit; ratings; quiet
//! points; fuse banks break the net; BOM rows.
//!
//! Acceptance checks for the component library, from outside. They drive the JSON commands
//! (`place`, `symbols`, `setprop`, `tagsettings`, `wire`, `bom`, `checks`) and the catalogue API
//! (`symbols::catalogue::STARTERS`, `by_key`, `Starter::definition`, `bounds`).

use crate::common;
use crate::common::{reopen, tmp_dir};
use common::{H, id};
use ecad_electrical::checks::Kind as CheckKind;
use ecad_electrical::checks::Object;
use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_electrical::symbols::{self, Family, STARTER_LIBRARY};
use ecad_engine::Persistence;
use ecad_model::Document;
use ecad_model::Pt;
use ecad_model::{ConnectionPointId, DeviceId, Op, Word};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

const SEED: u64 = 34;

fn new_h() -> H {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    h
}

fn place(h: &mut H, symbol: &str, at: [f64; 2]) -> Value {
    h.run("place", json!({"symbol": symbol, "at": at})).unwrap()
}

fn join(h: &mut H, symbol: &str, device: DeviceId, at: [f64; 2]) -> Result<Value, String> {
    h.run("place", json!({"symbol": symbol, "at": at, "device": device.hex()}))
}

fn labels(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect()
}

fn connection_point(v: &Value, label: &str) -> ConnectionPointId {
    let t = v["connection_points"].as_array().unwrap().iter().find(|t| t["label"] == label).unwrap();
    id(t, "connection_point")
}

fn setprop(h: &mut H, c: DeviceId, key: &str, value: Value) -> Result<Value, String> {
    h.run("setprop", json!({"device": c.hex(), "key": key, "value": value}))
}

fn prop(h: &mut H, c: DeviceId, key: &str) -> Option<String> {
    h.doc().devices()[&c].value(key)
}

fn embeds(ops: &[Op]) -> usize {
    ops.iter().filter(|o| matches!(o, Op::EmbedDefinition { .. })).count()
}

/// Brief 034's symbols, with the tag their first placement in a fresh project gets.
fn new_keys() -> Vec<&'static symbols::Starter> {
    // Brief 045's channel cells join cards (`plc_contracts`).
    STARTERS.iter().filter(|s| s.family != Family::Basic && ecad_electrical::plc::channels::cell_type(s).is_none()).collect()
}

#[test]
fn every_new_symbol_places_with_its_prefix_labels_and_description() {
    // A fresh project per symbol: the harness checks the whole page after each command, so one
    // page of every symbol would leave the fast set.
    for s in new_keys() {
        let mut h = new_h();
        let r = place(&mut h, s.key.word(), [0.0, 0.0]);
        assert_eq!(r["tag"], json!(format!("-{}01", s.prefix())), "{}", s.key);
        assert_eq!(r["joined"], json!(false), "{}", s.key);
        let c: DeviceId = id(&r, "device");
        // Brief 044 (design 044 §4.6): a connector's description is the registry's `Connector`
        // (each half's BOM description is its own); a pin's label is its pin name.
        if let symbols::Kind::ConnectorHalf { .. } = s.kind {
            assert_eq!(prop(&mut h, c, "description").as_deref(), Some("Connector"), "{}", s.key);
            if !matches!(s.key.word(), "pinpair" | "pins" | "pinp") {
                assert_eq!(labels(&r), s.labels(), "{}", s.key);
            }
        } else {
            assert_eq!(labels(&r), s.labels(), "{}", s.key);
            assert_eq!(prop(&mut h, c, "description").as_deref(), Some(s.name), "{}", s.key);
        }
        let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
        assert_eq!(embeds(&ops), 1, "{}: embedded on first use", s.key);
        let d = ops
            .iter()
            .find_map(|o| match o {
                Op::EmbedDefinition { definition, .. } => Some(definition.clone()),
                _ => None,
            })
            .unwrap();
        let o = d.origin.unwrap();
        assert_eq!((o.library, o.definition), (STARTER_LIBRARY, s.id), "{}", s.key);
        // A second placement reuses the embedded definition and takes the next number.
        let again = place(&mut h, s.key.word(), [0.0, -60.0]);
        assert_eq!(again["tag"], json!(format!("-{}02", s.prefix())), "{}", s.key);
        assert_eq!(again["definition"], r["definition"], "{}", s.key);
        let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
        assert_eq!(embeds(&ops), 0, "{}: reused by origin", s.key);
    }
}

#[test]
fn a_change_over_contact_takes_the_next_sequence_digit() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    assert_eq!(labels(&join(&mut h, "co", k1, [20.0, 0.0]).unwrap()), ["11", "12", "14"]);
    assert_eq!(labels(&join(&mut h, "no", k1, [40.0, 0.0]).unwrap()), ["23", "24"]);
    assert_eq!(labels(&join(&mut h, "co", k1, [60.0, 0.0]).unwrap()), ["31", "32", "34"]);
    assert_eq!(labels(&join(&mut h, "swco", k1, [80.0, 0.0]).unwrap()), ["41", "42", "44"]);
    for i in 5..=9 {
        join(&mut h, "nc", k1, [20.0 * i as f64 + 20.0, 0.0]).unwrap();
    }
    let head = h.head();
    assert_eq!(join(&mut h, "co", k1, [300.0, 0.0]).unwrap_err(), "-K01 already has 9 contacts.");
    assert_eq!(h.head(), head, "a refusal changes nothing");
    // A change-over contact on its own is a new device: 11/12/14.
    let r = place(&mut h, "co", [0.0, -60.0]);
    assert_eq!((r["tag"].as_str(), labels(&r)), (Some("-K02"), vec!["11".to_string(), "12".into(), "14".into()]));
}

#[test]
fn ssr_input_and_outputs_are_one_device() {
    let mut h = new_h();
    let k: DeviceId = id(&place(&mut h, "ssrin", [0.0, 0.0]), "device");
    let out = join(&mut h, "ssrout", k, [30.0, 0.0]).unwrap();
    assert_eq!(labels(&out), ["1", "2"]);
    assert_eq!(join(&mut h, "ssrout", k, [60.0, 0.0]).unwrap_err(), "-K01 already has connection point 1.");
    // A second head is refused with its name.
    let q: DeviceId = id(&place(&mut h, "rcbo2", [0.0, -60.0]), "device");
    assert_eq!(join(&mut h, "rcd2", q, [40.0, -60.0]).unwrap_err(), "-Q01 already has a head symbol.");
}

#[test]
fn a_fuse_bank_breaks_the_net_and_its_spare_points_are_quiet() {
    let mut h = new_h();
    let page = h.first_page();
    let bank = place(&mut h, "fusebank8", [0.0, 0.0]);
    let (lp, m, f1, f2, f3) = (
        connection_point(&bank, "L+"),
        connection_point(&bank, "M"),
        connection_point(&bank, "1"),
        connection_point(&bank, "2"),
        connection_point(&bank, "3"),
    );
    for t in [lp, f1, f2] {
        let at = h.connection_point_pos(page, t);
        let dy = if t == lp { 30.0 } else { -30.0 };
        h.wire_pp(&[(at.x, at.y), (at.x, at.y + dy)]).unwrap();
    }
    let doc = h.doc();
    let conn = doc.connectivity();
    let net = |t| conn.net_of_connection_point(t).unwrap();
    assert_ne!(net(lp), net(f1));
    assert_ne!(net(f1), net(f2));
    assert_ne!(net(lp), net(f2));
    // Spare fuse outputs and M raise no `Unconnected`; a wired point none either.
    for t in [m, f3] {
        assert!(
            !ecad_electrical::checks::nets::connection_point_checks(&doc, t).iter().any(|c| c.kind == CheckKind::Unconnected),
            "quiet point flagged"
        );
    }
    // L+ is not quiet: unwired, it is flagged.
    let mut h2 = new_h();
    let bank2 = place(&mut h2, "fusebank4", [0.0, 0.0]);
    let doc2 = h2.doc();
    assert!(
        ecad_electrical::checks::nets::connection_point_checks(&doc2, connection_point(&bank2, "L+"))
            .iter()
            .any(|c| c.kind == CheckKind::Unconnected)
    );
    assert!(ecad_electrical::checks::nets::connection_point_checks(&doc2, connection_point(&bank2, "M")).is_empty());
    // A non-quiet symbol still raises it (a coil).
    let coil = place(&mut h2, "coil", [100.0, 0.0]);
    let doc2 = h2.doc();
    assert!(
        ecad_electrical::checks::nets::connection_point_checks(&doc2, connection_point(&coil, "A1")).iter().any(|c| c.kind == CheckKind::Unconnected)
    );
}

#[test]
fn ratings_follow_the_rule() {
    let mut h = new_h();
    let f: DeviceId = id(&place(&mut h, "fusebank8", [0.0, 0.0]), "device");
    setprop(&mut h, f, "rating.3", json!(" 2A ")).unwrap();
    assert_eq!(prop(&mut h, f, "rating.3").as_deref(), Some("2 A"));
    let head = h.head();
    assert_eq!(setprop(&mut h, f, "rating.13", json!("2A")).unwrap_err(), "-F01 has no fuse 13.");
    assert_eq!(setprop(&mut h, f, "rating.L+", json!("2A")).unwrap_err(), "-F01 has no fuse L+.");
    assert_eq!(setprop(&mut h, f, "rating.M", json!("2A")).unwrap_err(), "-F01 has no fuse M.");
    assert_eq!(h.head(), head);
    setprop(&mut h, f, "rating.3", Value::Null).unwrap();
    assert_eq!(prop(&mut h, f, "rating.3"), None);
    let q: DeviceId = id(&place(&mut h, "rcbo2", [0.0, -80.0]), "device");
    setprop(&mut h, q, "rating", json!("13A C 30mA")).unwrap();
    assert_eq!(prop(&mut h, q, "rating").as_deref(), Some("curve C, 13 A, 30 mA"));
    assert_eq!(setprop(&mut h, q, "rating.1", json!("2A")).unwrap_err(), "rating.1 is for a fuse bank's fuses; -Q01 is not a fuse bank.");
    // Several devices at once follow the same rule.
    let many = h.run("setprop", json!({"devices": [f.hex(), q.hex()], "key": "rating.1", "value": "1A"}));
    assert!(many.is_err());
    // Design 072 §2.2: a fuse bank's ratings are per fuse; text that is no rating is a note.
    assert!(h.run("setprop", json!({"devices": [f.hex(), q.hex()], "key": "rating", "value": "x"})).is_err());
    let fuse: DeviceId = id(&place(&mut h, "fuse", [80.0, -80.0]), "device");
    h.run("setprop", json!({"devices": [fuse.hex(), q.hex()], "key": "rating", "value": "x"})).unwrap();
    assert_eq!(prop(&mut h, q, "rating").as_deref(), Some("x"));
    assert!(h.doc().devices()[&q].has_no_rating());
}

#[test]
fn hostile_ratings_and_keys_never_panic() {
    let mut h = new_h();
    let f: DeviceId = id(&place(&mut h, "fusebank4", [0.0, 0.0]), "device");
    let head = h.head();
    assert!(h.run("place", json!({"symbol": "fusebank999", "at": [0, 0]})).is_err());
    assert!(h.run("place", json!({"symbol": "nonsense\u{7}", "at": [0, 0]})).is_err());
    assert!(setprop(&mut h, f, "rating", json!("x".repeat(10_000))).is_err());
    assert!(setprop(&mut h, f, "rating", json!("6A\u{1}")).is_err());
    let long = format!("rating.{}", "9".repeat(10_000));
    let e = setprop(&mut h, f, &long, json!("1A")).unwrap_err();
    assert!(e.chars().count() < 80, "{e}");
    assert!(setprop(&mut h, f, "rating.", json!("1A")).is_err());
    assert!(setprop(&mut h, f, "rating.-1", json!("1A")).is_err());
    assert_eq!(h.head(), head);
}

#[test]
fn bom_has_one_row_per_device_and_contacts_add_none() {
    let mut h = new_h();
    let k: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    join(&mut h, "co", k, [20.0, 0.0]).unwrap();
    join(&mut h, "power4", k, [60.0, 0.0]).unwrap();
    let s: DeviceId = id(&place(&mut h, "ssrin", [0.0, -60.0]), "device");
    join(&mut h, "ssrout", s, [20.0, -60.0]).unwrap();
    place(&mut h, "rcbo2", [0.0, -120.0]);
    place(&mut h, "fusebank6", [60.0, -120.0]);
    place(&mut h, "fuse_terminal_block", [200.0, -120.0]);
    let v = h.run("bom", json!({})).unwrap();
    let rows: Vec<&Value> = v["rows"].as_array().unwrap().iter().filter(|r| r.get("accessory").is_none()).collect();
    let tags: Vec<String> = rows.iter().map(|r| r["tags"].as_str().unwrap_or_default().to_string()).collect();
    assert_eq!(rows.len(), 5, "{tags:?}");
    for t in ["-K01", "-K02", "-Q01", "-F01", "-F02"] {
        assert_eq!(tags.iter().filter(|r| r.split([',', ' ']).any(|x| x == t)).count(), 1, "{t} in {tags:?}");
    }
}

#[test]
fn a_limit_switch_is_two_symbols_of_one_device_and_sensors_take_their_prefixes() {
    let mut h = new_h();
    let b = place(&mut h, "rollerno", [0.0, 0.0]);
    assert_eq!((b["tag"].as_str(), labels(&b)), (Some("-B01"), vec!["13".to_string(), "14".into()]));
    let b1: DeviceId = id(&b, "device");
    assert_eq!(labels(&join(&mut h, "rollernc", b1, [30.0, 0.0]).unwrap()), ["21", "22"]);
    assert_eq!(place(&mut h, "valve", [0.0, -60.0])["tag"], "-MB01");
    assert_eq!(place(&mut h, "valve2", [60.0, -60.0])["tag"], "-MB02");
    assert_eq!(place(&mut h, "heater", [120.0, -60.0])["tag"], "-E01");
    let tc: DeviceId = id(&place(&mut h, "tc", [180.0, -60.0]), "device");
    setprop(&mut h, tc, "rating", json!("K")).unwrap();
    assert_eq!(prop(&mut h, tc, "rating").as_deref(), Some("K"));
    // A second head on a sensor is refused with its name.
    let p: DeviceId = id(&place(&mut h, "prox3", [0.0, -120.0]), "device");
    assert_eq!(join(&mut h, "tc", p, [40.0, -120.0]).unwrap_err(), "-B03 already has a head symbol.");
}

#[test]
fn a_bulkhead_pin_is_one_net_from_both_sides_and_spare_pins_are_quiet() {
    let mut h = new_h();
    let page = h.first_page();
    let rj = place(&mut h, "rj45", [0.0, 0.0]);
    assert_eq!(rj["tag"], "-X01");
    let (p1, p2, sh) = (connection_point(&rj, "1"), connection_point(&rj, "2"), connection_point(&rj, "SH"));
    let at = h.connection_point_pos(page, p1);
    let up: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y + 30.0)]).unwrap(), "wire");
    let down: ecad_model::WireId = id(&h.wire_pp(&[(at.x, at.y), (at.x, at.y - 30.0)]).unwrap(), "wire");
    let doc = h.doc();
    let conn = doc.connectivity();
    assert_eq!(conn.net_of_conductor(up), conn.net_of_conductor(down), "a feed-through is one net");
    for t in [p2, sh] {
        assert!(ecad_electrical::checks::nets::connection_point_checks(&doc, t).is_empty(), "spare pin flagged");
    }
    // Plugs and sockets are separate devices with their own tags in v0.15.
    assert_eq!(place(&mut h, "socket4", [0.0, -60.0])["tag"], "-X02");
    assert_eq!(place(&mut h, "plug4", [0.0, -80.0])["tag"], "-X03");
}

#[test]
fn a_card_body_takes_its_channels_as_one_device() {
    let mut h = new_h();
    let card = place(&mut h, "plcdi", [0.0, 0.0]);
    assert_eq!((card["tag"].as_str(), labels(&card)), (Some("-A01"), vec!["L+".to_string(), "M".into()]));
    let a: DeviceId = id(&card, "device");
    // Brief 045 (FP7): channels are labelled with pins.
    assert_eq!(labels(&join(&mut h, "di", a, [40.0, 0.0]).unwrap()), ["1"]);
    assert_eq!(labels(&join(&mut h, "di", a, [50.0, 0.0]).unwrap()), ["2"]);
    let doc = h.doc();
    let all: std::collections::BTreeSet<String> = ecad_electrical::devices::placing::labels_of(&doc, a);
    assert_eq!(all.into_iter().collect::<Vec<_>>(), ["1", "2", "L+", "M"]);
    // A card's supply points are quiet; a CPU's are not.
    assert!(ecad_electrical::checks::nets::connection_point_checks(&doc, connection_point(&card, "L+")).is_empty());
    let cpu = place(&mut h, "plccpu", [100.0, 0.0]);
    let doc = h.doc();
    assert!(
        ecad_electrical::checks::nets::connection_point_checks(&doc, connection_point(&cpu, "L+")).iter().any(|c| c.kind == CheckKind::Unconnected)
    );
}

/// Brief 034 criterion 11: a symbol's prefix is a registered default (`symbol.<key>.prefix`),
/// overridden at the project level through Tag Settings (`settings.tag_prefixes`), and a newly
/// placed device follows it.
#[test]
fn a_changed_registered_prefix_is_followed_by_the_next_device() {
    let mut h = new_h();
    let entry = |h: &mut H| h.run("defaults", json!({"key": "symbol.fusebank8.prefix"})).unwrap()["defaults"][0].clone();
    let e = entry(&mut h);
    assert_eq!((e["value"].as_str(), e["from"].as_str()), (Some("F"), Some("builtin")), "{e}");
    assert_eq!(place(&mut h, "fusebank8", [0.0, 0.0])["tag"], "-F01");
    h.run("tagsettings", json!({"prefixes": {"fusebank8": "FB"}})).unwrap();
    let e = entry(&mut h);
    assert_eq!((e["value"].as_str(), e["from"].as_str()), (Some("FB"), Some("project")), "{e}");
    assert_eq!(place(&mut h, "fusebank8", [0.0, -60.0])["tag"], "-FB01");
    // Other symbols keep their built-in.
    assert_eq!(place(&mut h, "fuse_terminal_block", [100.0, 0.0])["tag"], "-F02");
    // Back to the built-in.
    h.run("tagsettings", json!({"prefixes": {"fusebank8": null}})).unwrap();
    assert_eq!(entry(&mut h)["from"], "builtin");
    assert_eq!(place(&mut h, "fusebank8", [100.0, -60.0])["tag"], "-F03");
}

/// Clearing `rating.<n>` always works. Once the bank symbol is erased (its fault contact kept) the
/// device is still a fuse bank by its stored data, with the ways it stored when placed.
#[test]
fn a_fuse_rating_can_be_cleared_after_the_bank_is_erased() {
    let mut h = new_h();
    let page = h.first_page();
    let bank = place(&mut h, "fusebank8", [0.0, 0.0]);
    let f: DeviceId = id(&bank, "device");
    join(&mut h, "no", f, [150.0, 0.0]).unwrap();
    setprop(&mut h, f, "rating.3", json!("2A")).unwrap();
    let item: ecad_model::ItemId = id(&bank, "item");
    let handle = h.handle_of(page, item);
    h.run("erase", json!({"handles": [handle.hex()]})).unwrap();
    assert!(h.doc().devices().contains_key(&f), "the fault contact keeps the device");
    // Its stored ways still say which outputs it has: never re-read from the drawing.
    setprop(&mut h, f, "rating.3", json!("4A")).unwrap();
    assert!(setprop(&mut h, f, "rating.9", json!("4A")).is_err());
    // Clearing works, by null and by an empty value.
    setprop(&mut h, f, "rating.3", Value::Null).unwrap();
    assert_eq!(prop(&mut h, f, "rating.3"), None);
    setprop(&mut h, f, "rating.3", json!("x")).unwrap_err();
    setprop(&mut h, f, "rating.7", json!("  ")).unwrap();
    // A bank never had fuse 13; clearing it is a no-op, not an error.
    let g: DeviceId = id(&place(&mut h, "fusebank4", [0.0, -100.0]), "device");
    setprop(&mut h, g, "rating.13", Value::Null).unwrap();
}

/// Review of PR #63, 4 (design 034 §3): a fuse bank's outputs `11`/`12` are not contacts, so a
/// fault contact joined to a 12-way bank is `13`/`14`; a contact never reuses an output's label.
#[test]
fn a_fault_contact_on_a_fuse_bank_ignores_its_outputs() {
    let mut h = new_h();
    let f: DeviceId = id(&place(&mut h, "fusebank12", [0.0, 0.0]), "device");
    assert_eq!(labels(&join(&mut h, "no", f, [200.0, 0.0]).unwrap()), ["13", "14"]);
    assert_eq!(labels(&join(&mut h, "nc", f, [220.0, 0.0]).unwrap()), ["21", "22"]);
    assert_eq!(labels(&join(&mut h, "co", f, [240.0, 0.0]).unwrap()), ["31", "32", "34"]);
    // A change-over first on a 12-way bank skips the digit whose labels outputs 11 and 12 hold.
    let g: DeviceId = id(&place(&mut h, "fusebank12", [0.0, -100.0]), "device");
    assert_eq!(labels(&join(&mut h, "co", g, [200.0, -100.0]).unwrap()), ["21", "22", "24"]);
    // On a 4-way bank nothing collides.
    let k: DeviceId = id(&place(&mut h, "fusebank4", [0.0, -200.0]), "device");
    assert_eq!(labels(&join(&mut h, "nc", k, [100.0, -200.0]).unwrap()), ["11", "12"]);
}

/// Design 034 §13 check 11 (review of PR #63, 3): save, close and reopen keep every new device,
/// its labels, its ratings and the embedded definitions, which still resolve to their catalogue
/// entries by origin.
#[test]
fn save_close_and_reopen_keep_the_library_devices() {
    let mut h = new_h();
    let k: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    join(&mut h, "co", k, [20.0, 0.0]).unwrap();
    join(&mut h, "no", k, [40.0, 0.0]).unwrap();
    let f: DeviceId = id(&place(&mut h, "fusebank8", [0.0, -60.0]), "device");
    setprop(&mut h, f, "rating.3", json!("2A")).unwrap();
    let q: DeviceId = id(&place(&mut h, "rcbo2", [150.0, -60.0]), "device");
    setprop(&mut h, q, "rating", json!("13A C 30mA")).unwrap();
    for (i, key) in ["prox3", "valve2", "dsub9s", "rj45", "plcdi"].into_iter().enumerate() {
        place(&mut h, key, [60.0 * i as f64, -160.0]);
    }
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let dir = std::env::temp_dir().join(format!("ecad-034-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("library.ecad").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let live = h.doc();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = cadcraft_engine::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 77).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let doc = h2.doc();
    assert_eq!(doc, live, "devices, labels, ratings and embedded definitions");
    assert!(h2.p(|p| p.ledger.replay_matches().unwrap()));
    let all: std::collections::BTreeSet<String> = ecad_electrical::devices::placing::labels_of(&doc, k);
    assert_eq!(all.into_iter().collect::<Vec<_>>(), ["11", "12", "14", "23", "24", "A1", "A2"]);
    assert_eq!(doc.devices()[&f].value("rating.3").as_deref(), Some("2 A"));
    assert_eq!(doc.devices()[&q].value("rating").as_deref(), Some("curve C, 13 A, 30 mA"));
    // Every embedded definition is still the catalogue's, by origin and content hash.
    assert_eq!(doc.definitions().len(), 10);
    for d in doc.definitions().values() {
        let s = symbols::catalogue::of_definition(d).expect("a catalogue symbol");
        assert_eq!(d.origin, s.definition().unwrap().origin, "{}", s.key);
    }
    h2.check();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `def_id(0)` of the starter library (design 018 §4): definition IDs are this plus n.
const DEF_BASE: u128 = 0x0000_ecad_0018_5ea1_0000_0000_0001_0000;

/// One new catalogue entry as design 034 §3–§6 gives it.
#[derive(Debug, Clone)]
pub(crate) struct Sym {
    pub key: String,
    pub prefix: &'static str,
    /// A word the name contains (lower case).
    pub word: &'static str,
    /// Connection points in definition order: (key/label, x, y) in the local frame.
    pub points: Vec<(String, f64, f64)>,
    /// The box (width, height) when the design gives one.
    pub bx: Option<(f64, f64)>,
    /// Points whose `Unconnected` check is not raised (§11, question 8).
    pub quiet: Vec<String>,
    /// The ID block: 0x100 contacts and protection, 0x200 sensors and actuators, 0x300 connectors,
    /// 0x400 PLC card bodies (§2.2).
    pub block: u128,
}

fn sym(key: &str, prefix: &'static str, word: &'static str, points: &[(&str, f64, f64)], bx: Option<(f64, f64)>, quiet: &[&str], block: u128) -> Sym {
    Sym {
        key: key.into(),
        prefix,
        word,
        points: points.iter().map(|(k, x, y)| ((*k).to_string(), *x, *y)).collect(),
        bx,
        quiet: quiet.iter().map(|q| (*q).to_string()).collect(),
        block,
    }
}

fn row(n: usize, y: f64) -> Vec<(String, f64, f64)> {
    (1..=n).map(|i| (i.to_string(), 5.0 * (i as f64 - 1.0), y)).collect()
}

fn connector(key: String, word: &'static str, points: Vec<(String, f64, f64)>) -> Sym {
    let quiet = points.iter().map(|p| p.0.clone()).collect();
    Sym { key, prefix: "X", word, points, bx: None, quiet, block: 0x300 }
}

/// Every new symbol of design 034 §3–§6 (60 keys).
pub(crate) fn catalogue() -> Vec<Sym> {
    const S1: u128 = 0x100;
    const S2: u128 = 0x200;
    const NO: [(&str, f64, f64); 2] = [("13", 0.0, 10.0), ("14", 0.0, -10.0)];
    const NC: [(&str, f64, f64); 2] = [("11", 0.0, 10.0), ("12", 0.0, -10.0)];
    let co = [("11", 0.0, 10.0), ("12", 5.0, -10.0), ("14", 0.0, -10.0)];
    let rcd = [("1", 0.0, 10.0), ("2", 0.0, -10.0), ("N1", 10.0, 10.0), ("N2", 10.0, -10.0)];
    let mut v = vec![
        // Stage 1 (§3).
        sym("co", "K", "change-over", &co, Some((5.0, 20.0)), &[], S1),
        sym("swco", "S", "change-over", &co, Some((13.0, 20.0)), &[], S1),
        sym(
            "power4",
            "K",
            "4-pole",
            &[
                ("1", -15.0, 10.0),
                ("2", -15.0, -10.0),
                ("3", -5.0, 10.0),
                ("4", -5.0, -10.0),
                ("5", 5.0, 10.0),
                ("6", 5.0, -10.0),
                ("7", 15.0, 10.0),
                ("8", 15.0, -10.0),
            ],
            Some((34.0, 20.0)),
            &[],
            S1,
        ),
        sym("rcbo2", "Q", "rcbo", &rcd, Some((23.0, 20.0)), &[], S1),
        sym("rcd2", "Q", "rcd", &rcd, Some((23.0, 20.0)), &[], S1),
        sym(
            "rcd4",
            "Q",
            "rcd",
            &[
                ("1", 0.0, 10.0),
                ("2", 0.0, -10.0),
                ("3", 10.0, 10.0),
                ("4", 10.0, -10.0),
                ("5", 20.0, 10.0),
                ("6", 20.0, -10.0),
                ("N1", 30.0, 10.0),
                ("N2", 30.0, -10.0),
            ],
            Some((43.0, 20.0)),
            &[],
            S1,
        ),
        sym("ssrin", "K", "ssr", &[("A1", 0.0, 10.0), ("A2", 0.0, -10.0)], Some((12.0, 20.0)), &[], S1),
        sym("ssrout", "K", "ssr", &[("1", 0.0, 10.0), ("2", 0.0, -10.0)], Some((9.0, 20.0)), &[], S1),
        sym("fuse_terminal_block", "F", "fuse terminal", &[("1", 0.0, 10.0), ("2", 0.0, -10.0)], Some((7.0, 20.0)), &[], S1),
    ];
    for n in [4usize, 6, 8, 10, 12] {
        let xn = 10.0 * (n as f64 - 1.0);
        let mut points = vec![("L+".to_string(), -10.0, 20.0), ("M".to_string(), -10.0, -15.0)];
        points.extend((1..=n).map(|i| (i.to_string(), 10.0 * (i as f64 - 1.0), -15.0)));
        let mut quiet = vec!["M".to_string()];
        quiet.extend((1..=n).map(|i| i.to_string()));
        v.push(Sym { key: format!("fusebank{n}"), prefix: "F", word: "fuse bank", points, bx: Some((xn + 20.0, 35.0)), quiet, block: S1 });
    }
    // Stage 2 (§4).
    v.extend([
        sym("prox3", "B", "proximity", &[("1", -5.0, 10.0), ("3", -5.0, -10.0), ("4", 5.0, -10.0)], Some((20.0, 20.0)), &[], S2),
        sym("floatno", "B", "float", &NO, Some((9.5, 20.0)), &[], S2),
        sym("floatnc", "B", "float", &NC, Some((11.5, 20.0)), &[], S2),
        sym("rollerno", "B", "roller", &NO, Some((9.2, 20.0)), &[], S2),
        sym("rollernc", "B", "roller", &NC, Some((11.2, 20.0)), &[], S2),
        sym("interlocknc", "B", "interlock", &NC, Some((17.0, 20.0)), &[], S2),
        sym("interlockno", "B", "interlock", &NO, Some((13.0, 20.0)), &[], S2),
        sym("valve", "MB", "valve", &[("A1", 0.0, 10.0), ("A2", 0.0, -10.0)], Some((20.0, 20.0)), &[], S2),
        sym(
            "valve2",
            "MB",
            "valve",
            &[("A1", -10.0, 10.0), ("A2", -10.0, -10.0), ("B1", 10.0, 10.0), ("B2", 10.0, -10.0)],
            Some((32.0, 20.0)),
            &[],
            S2,
        ),
        sym("tc", "B", "thermocouple", &[("+", -5.0, 10.0), ("-", 5.0, 10.0)], Some((10.5, 15.5)), &[], S2),
        sym("heater", "E", "heater", &[("1", 0.0, 10.0), ("2", 0.0, -10.0)], Some((5.0, 20.0)), &[], S2),
    ]);
    // Stage 3a (§5): pin i at x = 5(i−1); sockets at y 5, plugs at y −5, bulkheads at y 0.
    for n in [2usize, 3, 4, 6, 8, 12] {
        v.push(connector(format!("socket{n}"), "socket", row(n, 5.0)));
        v.push(connector(format!("plug{n}"), "plug", row(n, -5.0)));
    }
    for n in [9usize, 15, 25] {
        v.push(connector(format!("dsub{n}s"), "d-sub", row(n, 5.0)));
        v.push(connector(format!("dsub{n}p"), "d-sub", row(n, -5.0)));
    }
    for n in [4usize, 5, 8] {
        v.push(connector(format!("m12s{n}"), "m12", row(n, 5.0)));
        v.push(connector(format!("m12p{n}"), "m12", row(n, -5.0)));
    }
    let mut rj = row(8, 0.0);
    rj.push(("SH".into(), 40.0, 0.0));
    v.push(connector("rj45".into(), "rj45", rj));
    for k in ["usba", "usbb"] {
        let mut u = row(4, 0.0);
        u.push(("SH".into(), 20.0, 0.0));
        v.push(connector(k.into(), "usb", u));
    }
    // Stage 3b (§6).
    let supply = [("L+", -5.0, 25.0), ("M", 5.0, 25.0)];
    v.push(sym("plccpu", "A", "plc", &supply, None, &[], 0x400));
    v.push(sym(
        "plcps",
        "A",
        "plc",
        &[("L", -10.0, 25.0), ("N", -5.0, 25.0), ("PE", 0.0, 25.0), ("L+", -5.0, -25.0), ("M", 5.0, -25.0)],
        None,
        &[],
        0x400,
    ));
    for k in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd", "plciol"] {
        v.push(sym(k, "A", "plc", &supply, None, &["L+", "M"], 0x400));
    }
    v
}

/// The 21 starters of 018/022/028 with their definition IDs and prefixes, as on `dev` `6729c8f1`.
/// Brief 045's starters (design 045 §3.1, §4.1), not design 034's.
pub(crate) const PLC_CARD_STARTERS: &[&str] = &["plcim", "plcpm", "plccm", "chdi", "chdq", "chai", "chao", "chrtd", "chiol"];

const OLD: [(&str, u128, &str); 20] = [
    ("coil", 1, "K"),
    ("no", 2, "K"),
    ("nc", 3, "K"),
    ("power3", 4, "K"),
    ("mcb1", 5, "Q"),
    ("mcb2", 6, "Q"),
    ("fuse", 7, "F"),
    ("psu", 8, "G"),
    ("pbno", 9, "S"),
    ("pbnc", 10, "S"),
    ("sel", 11, "S"),
    ("lamp", 12, "H"),
    ("motor3", 13, "M"),
    ("motor1", 14, "M"),
    ("trafo", 15, "T"),
    ("terminal_block", 16, "X"),
    ("di", 17, "A"),
    ("do", 18, "A"),
    ("continuation", 20, ""),
    ("terminal_block_pe", 21, "X"),
];

// ---------------------------------------------------------------------------------------------
// helpers

fn place_json(h: &mut H, key: &str, at: (f64, f64)) -> Value {
    h.run("place", json!({"symbol": key, "at": [at.0, at.1]})).unwrap_or_else(|e| panic!("place {key}: {e}"))
}

fn join_json(h: &mut H, key: &str, at: (f64, f64), device: DeviceId) -> Result<Value, String> {
    h.run("place", json!({"symbol": key, "at": [at.0, at.1], "device": device.hex()}))
}

/// The labels of a `place` result, in order.
fn labels_json(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().map(|a| a.iter().map(|t| t["label"].as_str().unwrap_or("?").to_string()).collect()).unwrap_or_default()
}

/// A terminal of a `place` result by label.
fn term(v: &Value, label: &str) -> ConnectionPointId {
    let t =
        v["connection_points"].as_array().and_then(|a| a.iter().find(|t| t["label"] == label)).unwrap_or_else(|| panic!("no point {label} in {v}"));
    id(t, "connection_point")
}

/// Every label of a device's points, sorted.
fn device_labels(d: &Document, c: DeviceId) -> BTreeSet<String> {
    d.connection_points().values().filter(|t| t.device() == Some(c)).filter_map(|t| t.label.as_ref().map(ToString::to_string)).collect()
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|s| (*s).to_string()).collect()
}

fn prop_json(h: &mut H, c: DeviceId, key: &str) -> Option<String> {
    h.doc().devices().get(&c).and_then(|x| x.value(key))
}

fn tag(n: usize, prefix: &str) -> String {
    format!("-{prefix}{n:02}")
}

fn near(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

/// The `symbols` row with exactly this key.
fn symbol_row(h: &mut H, key: &str) -> Option<Value> {
    let v = h.run("symbols", json!({"query": key})).unwrap();
    v["symbols"].as_array().and_then(|a| a.iter().find(|s| s["key"] == key).cloned())
}

fn search_keys(h: &mut H, q: &str) -> BTreeSet<String> {
    let v = h.run("symbols", json!({"query": q})).unwrap();
    v["symbols"].as_array().map(|a| a.iter().filter_map(|s| s["key"].as_str().map(String::from)).collect()).unwrap_or_default()
}

fn net_of(d: &Document, t: ConnectionPointId) -> Option<ecad_model::connectivity::NetKey> {
    d.connectivity().net_of_connection_point(t)
}

/// The definitions in `d` whose origin is the starter library's `key`.
fn embeds_of(d: &Document, key: &str) -> usize {
    let Some(s) = symbols::catalogue::by_key(key) else { return 0 };
    d.definitions().values().filter(|x| x.origin.as_ref().is_some_and(|o| o.library == STARTER_LIBRARY && o.definition == s.id)).count()
}

/// The terminals raised as `Unconnected` in `d`.
fn unconnected(d: &Document) -> BTreeSet<ConnectionPointId> {
    ecad_engine::checks::all(d, 1e-6)
        .into_iter()
        .filter(|c| c.kind.name() == "unconnected")
        .filter_map(|c| match c.object {
            Object::ConnectionPoint(t) => Some(t),
            _ => None,
        })
        .collect()
}

/// A refused write: an error containing `want` and no transaction.
fn refused(h: &mut H, cmd: &str, params: Value, want: &str) -> String {
    let head = h.head();
    let e = h.run(cmd, params.clone()).err().unwrap_or_else(|| panic!("{cmd} {params} should be refused"));
    assert!(e.contains(want), "{cmd} {params}: {e:?} should contain {want:?}");
    assert_eq!(h.head(), head, "{cmd} {params}: refused, head unchanged");
    e
}

fn model_parts(d: &Document) -> impl PartialEq + std::fmt::Debug + '_ {
    (d.devices(), d.connection_points(), d.wires(), d.pages(), d.page_order(), d.representations(), d.items(), d.display(), d.definitions())
}

/// Grid position of the i-th placement, far enough apart that no two symbols touch.
fn slot(i: usize) -> (f64, f64) {
    (200.0 * (i % 8) as f64, 100.0 * (i / 8) as f64 + 50.0)
}

// ---------------------------------------------------------------------------------------------
// AC 1: the catalogue

/// AC 1 (runs now): the 21 starters keep their definition IDs and prefixes; IDs are never reused.
#[test]
fn the_21_old_starters_keep_their_ids_and_prefixes() {
    for (key, n, prefix) in OLD {
        let s = symbols::catalogue::by_key(key).unwrap_or_else(|| panic!("{key} missing"));
        assert_eq!(s.id.0, DEF_BASE + n, "{key}: definition ID unchanged");
        assert_eq!(s.prefix(), prefix, "{key}: built-in prefix unchanged");
    }
}

/// AC 1: every new key is in the catalogue with the design's prefix, points in order, positions on
/// the 5 mm grid, box, ID block, unique ID and content hash = its origin's.
#[test]
fn every_new_symbol_is_in_the_catalogue_with_its_prefix_grid_and_hash() {
    let cat = catalogue();
    assert_eq!(cat.len(), 60, "the test table");
    let mut h = H::new(0x7034_0001);
    for e in &cat {
        let s = symbols::catalogue::by_key(&e.key).unwrap_or_else(|| panic!("{} is not in the catalogue", e.key));
        assert_eq!(s.prefix(), e.prefix, "{}: prefix", e.key);
        assert!(s.name.to_lowercase().contains(e.word), "{}: name {:?} should contain {:?}", e.key, s.name, e.word);
        let d = s.definition().unwrap_or_else(|err| panic!("{}: {err}", e.key));
        // Points: keys in definition order at the design's positions, on the grid.
        let got: Vec<(String, f64, f64)> = d.connection_points.iter().map(|t| (t.key.to_string(), t.at.x, t.at.y)).collect();
        assert_eq!(got.len(), e.points.len(), "{}: points {got:?}", e.key);
        for ((gk, gx, gy), (wk, wx, wy)) in got.iter().zip(&e.points) {
            assert_eq!(gk, wk, "{}: point order {got:?}", e.key);
            assert!((gx - wx).abs() < 1e-9 && (gy - wy).abs() < 1e-9, "{}: point {gk} at ({gx},{gy}), design ({wx},{wy})", e.key);
            for c in [gx, gy] {
                let r = c / symbols::SYMBOL_GRID_MM;
                assert!((r - r.round()).abs() < 1e-9, "{}: point {gk} off the 5 mm grid", e.key);
            }
        }
        // Origin and content hash.
        let o = d.origin.as_ref().unwrap_or_else(|| panic!("{}: no origin", e.key));
        assert_eq!(o.library, STARTER_LIBRARY, "{}", e.key);
        assert_eq!(o.definition, s.id, "{}", e.key);
        assert_eq!(Some(o.content_hash), ecad_file::definition_hash(d).ok(), "{}: content hash is its origin's", e.key);
        // ID block (§2.2).
        let n = s.id.0.checked_sub(DEF_BASE).unwrap_or_else(|| panic!("{}: ID below the library base", e.key));
        assert!((e.block..e.block + 0x100).contains(&n), "{}: def_id({n:#x}) outside block {:#x}", e.key, e.block);
        // Box.
        if let Some((w, hh)) = e.bx {
            let (lo, hi) = symbols::graphics::bounds(d);
            let (gw, gh) = (hi.x - lo.x, hi.y - lo.y);
            assert!((gw - w).abs() < 0.05 && (gh - hh).abs() < 0.05, "{}: box {gw}×{gh}, design {w}×{hh}", e.key);
        }
        // Find Symbol's row: prefix and labels.
        let r = symbol_row(&mut h, &e.key).unwrap_or_else(|| panic!("symbols does not list {}", e.key));
        assert_eq!(r["prefix"], json!(format!("-{}", e.prefix)), "{}: {r}", e.key);
        let want: Vec<&str> = e.points.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(r["connection_points"], json!(want), "{}: labels", e.key);
    }
    // IDs unique across the whole catalogue; the count is the old 21 plus the new ones.
    let ids: BTreeSet<u128> = STARTERS.iter().map(|s| s.id.0).collect();
    assert_eq!(ids.len(), STARTERS.len(), "definition IDs unique");
    let keys: BTreeSet<&str> = STARTERS.iter().map(|s| s.key.word()).collect();
    assert_eq!(keys.len(), STARTERS.len(), "keys unique");
    // Brief 036's multi-level terminal starters (20) are design 036's.
    let extra: Vec<&str> = STARTERS
        .iter()
        .map(|s| s.key)
        .filter(|k| {
            !OLD.iter().any(|o| o.0 == k.word())
                && !cat.iter().any(|e| e.key == k.word())
                && !ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(*k)
                && !PLC_CARD_STARTERS.contains(&k.word())
        })
        // Brief 044's connector pins (design 044 §3.2).
        .filter(|k| !matches!(k.word(), "pinpair" | "pins" | "pinp"))
        .map(|k| k.word())
        .collect();
    assert!(extra.is_empty(), "keys not in design 034: {extra:?}");
    assert_eq!(STARTERS.len(), 20 + cat.len() + 20 + 3 + STARTERS.iter().filter(|s| PLC_CARD_STARTERS.contains(&s.key.word())).count());
}

/// §13 check 1 and §7.1: Find Symbol finds by family word, prefix and alias.
#[test]
fn find_symbol_by_family_prefix_and_alias() {
    let mut h = H::new(0x7034_0002);
    let head = h.head();
    let prot = search_keys(&mut h, "protection");
    for k in ["rcbo2", "rcd2", "rcd4", "fuse_terminal_block", "fusebank4", "fusebank6", "fusebank8", "fusebank10", "fusebank12"] {
        assert!(prot.contains(k), "protection finds {k}: {prot:?}");
    }
    let q = search_keys(&mut h, "-Q");
    for k in ["mcb1", "mcb2", "rcbo2", "rcd2", "rcd4"] {
        assert!(q.contains(k), "-Q finds {k}: {q:?}");
    }
    let conn = search_keys(&mut h, "connectors");
    for e in catalogue().iter().filter(|e| e.block == 0x300) {
        assert!(conn.contains(&e.key), "connectors finds {}: {conn:?}", e.key);
    }
    let plc = search_keys(&mut h, "plc");
    for e in catalogue().iter().filter(|e| e.block == 0x400) {
        assert!(plc.contains(&e.key), "plc finds {}", e.key);
    }
    let sensors = search_keys(&mut h, "sensors");
    for k in ["prox3", "floatno", "floatnc", "rollerno", "rollernc", "interlocknc", "interlockno", "tc"] {
        assert!(sensors.contains(k), "sensors finds {k}: {sensors:?}");
    }
    let act = search_keys(&mut h, "actuators");
    for k in ["valve", "valve2"] {
        assert!(act.contains(k), "actuators finds {k}: {act:?}");
    }
    let contacts = search_keys(&mut h, "contacts");
    for k in ["co", "swco", "power4", "ssrout"] {
        assert!(contacts.contains(k), "contacts finds {k}: {contacts:?}");
    }
    for (alias, k) in [("change-over", "co"), ("spdt", "co"), ("rccb", "rcd2"), ("profinet", "rj45"), ("io-link", "plciol"), ("sub-d", "dsub9s")] {
        assert!(search_keys(&mut h, alias).contains(k), "{alias} finds {k}");
    }
    // Searching never writes.
    assert_eq!(h.head(), head, "symbols records nothing");
}

// ---------------------------------------------------------------------------------------------
// AC 2: placing makes a device

/// AC 2, §12 item 1 in-process: every new key placed with `place` makes a new device with the
/// family's prefix and the next number, the design's labels at the design's positions, the
/// symbol's name as description, one transaction, and one embedded definition found by origin;
/// a second placement reuses it.
#[test]
#[ignore = "slow: places all 60 new symbols in one project (about 20 s at opt-level 0); library_contracts covers placement fast"]
fn each_new_symbol_places_as_a_numbered_device_and_embeds_once() {
    let mut h = H::new(0x7034_0003);
    let page = h.first_page();
    let mut next: BTreeMap<&str, usize> = BTreeMap::new();
    let cat = catalogue();
    for (i, e) in cat.iter().enumerate() {
        let name = symbols::catalogue::by_key(&e.key).map(|s| s.name.to_string()).unwrap_or_default();
        for round in 0..2 {
            let at = slot(2 * i + round);
            let head = h.head();
            let defs = h.doc().definitions().len();
            let v = place_json(&mut h, &e.key, at);
            assert_eq!(h.head(), head + 1, "{}: one transaction", e.key);
            let n = next.entry(e.prefix).or_insert(0);
            *n += 1;
            assert_eq!(v["tag"], json!(tag(*n, e.prefix)), "{} round {round}: {v}", e.key);
            assert_eq!(v["joined"], json!(false), "{}", e.key);
            let want: Vec<&str> = e.points.iter().map(|p| p.0.as_str()).collect();
            assert_eq!(labels_json(&v), want, "{}: labels in definition order", e.key);
            let c: DeviceId = id(&v, "device");
            // A connector half or pin makes a connector device, whose own description is the
            // registry's `Connector` (design 044 §4.6); the half's BOM description is the half's
            // own (§2.4), not the component's.
            let want = if symbols::catalogue::by_key(&e.key).and_then(|s| s.side()).is_some() { "Connector" } else { name.as_str() };
            assert_eq!(prop_json(&mut h, c, "description").as_deref(), Some(want), "{}: default description", e.key);
            let d = h.doc();
            let shown = ecad_model::connectivity::derive::connection_point_positions(&d, page);
            for (label, x, y) in &e.points {
                let t = term(&v, label);
                let got = shown.iter().find(|(x, _, _)| *x == t).map(|(_, _, p)| *p).unwrap_or_else(|| panic!("{} {label} not shown", e.key));
                assert!(near(got, Pt::new(at.0 + x, at.1 + y)), "{} {label}: at {got:?}", e.key);
            }
            assert_eq!(embeds_of(&d, &e.key), 1, "{} round {round}: embedded once, found by origin", e.key);
            assert_eq!(d.definitions().len(), defs + usize::from(round == 0), "{} round {round}: a second placement adds no definition", e.key);
        }
    }
}

/// AC 2: the embed is undone with the first placement and made again (once) on the next.
#[test]
fn undo_takes_the_embed_back_and_redo_restores_it() {
    let mut h = H::new(0x7034_0004);
    let before = h.doc();
    place_json(&mut h, "fusebank8", (100.0, 150.0));
    assert_eq!(embeds_of(&h.doc(), "fusebank8"), 1);
    h.cmdline("u");
    assert_eq!(model_parts(&h.doc()), model_parts(&before), "u restores the document before the placement");
    assert_eq!(embeds_of(&h.doc(), "fusebank8"), 0);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(embeds_of(&h.doc(), "fusebank8"), 1);
    place_json(&mut h, "fusebank8", (300.0, 150.0));
    assert_eq!(embeds_of(&h.doc(), "fusebank8"), 1, "reused by origin after redo");
}

// ---------------------------------------------------------------------------------------------
// AC 3: change-over contacts

/// AC 3, §13 check 3: `-K01` coil + `co` → 11/12/14; + `no` → 23/24; + `co` → 31/32/34, each one
/// transaction; `u` takes back one at a time.
#[test]
fn change_over_takes_the_next_sequence_digit() {
    let mut h = H::new(0x7034_0005);
    let k1: DeviceId = id(&place_json(&mut h, "coil", (50.0, 150.0)), "device");
    let mut docs = vec![h.doc()];
    for (key, x, want) in [("co", 80.0, vec!["11", "12", "14"]), ("no", 110.0, vec!["23", "24"]), ("co", 140.0, vec!["31", "32", "34"])] {
        let head = h.head();
        let v = join_json(&mut h, key, (x, 150.0), k1).unwrap();
        assert_eq!(h.head(), head + 1, "{key}: one transaction");
        assert_eq!(v["joined"], json!(true));
        assert_eq!(v["tag"], json!("-K01"));
        assert_eq!(labels_json(&v), want, "{key}");
        docs.push(h.doc());
    }
    assert_eq!(device_labels(&h.doc(), k1), set(&["A1", "A2", "11", "12", "14", "23", "24", "31", "32", "34"]));
    // Change-over positions: common on top, NC to the right below, NO below (§3).
    let page = h.first_page();
    let v = join_json(&mut h, "co", (170.0, 150.0), k1).unwrap();
    assert_eq!(labels_json(&v), ["41", "42", "44"]);
    assert!(near(h.connection_point_pos(page, term(&v, "41")), Pt::new(170.0, 160.0)));
    assert!(near(h.connection_point_pos(page, term(&v, "42")), Pt::new(175.0, 140.0)));
    assert!(near(h.connection_point_pos(page, term(&v, "44")), Pt::new(170.0, 140.0)));
    docs.push(h.doc());
    for want in docs.iter().rev().skip(1) {
        h.cmdline("u");
        assert_eq!(model_parts(&h.doc()), model_parts(want), "u takes back one contact");
    }
}

/// §3 note: `-K01` after a `no` (13/14) gives a `co` 21/22/24; a manual change-over on `-S01`
/// follows the same rule; a `co` placed alone makes a new `-K` device with 11/12/14.
#[test]
fn change_over_after_a_make_contact_and_on_a_switch() {
    let mut h = H::new(0x7034_0006);
    let k1: DeviceId = id(&place_json(&mut h, "coil", (50.0, 150.0)), "device");
    join_json(&mut h, "no", (80.0, 150.0), k1).unwrap();
    assert_eq!(labels_json(&join_json(&mut h, "co", (110.0, 150.0), k1).unwrap()), ["21", "22", "24"]);
    let s1v = place_json(&mut h, "pbno", (200.0, 150.0));
    assert_eq!(s1v["tag"], json!("-S01"));
    let s1: DeviceId = id(&s1v, "device");
    assert_eq!(labels_json(&join_json(&mut h, "swco", (230.0, 150.0), s1).unwrap()), ["21", "22", "24"]);
    let lone = place_json(&mut h, "co", (300.0, 150.0));
    assert_eq!(lone["tag"], json!("-K02"));
    assert_eq!(labels_json(&lone), ["11", "12", "14"]);
    let sw = place_json(&mut h, "swco", (350.0, 150.0));
    assert_eq!(sw["tag"], json!("-S02"));
    assert_eq!(labels_json(&sw), ["11", "12", "14"]);
}

/// AC 3, §13 check 4: a ninth contact as a `co` is 91/92/94; a tenth is refused with
/// `-K01 already has 9 contacts.` and nothing is written.
#[test]
fn after_the_ninth_contact_a_change_over_is_refused() {
    let mut h = H::new(0x7034_0007);
    let k1: DeviceId = id(&place_json(&mut h, "coil", (20.0, 150.0)), "device");
    for i in 0..8 {
        join_json(&mut h, "no", (50.0 + 30.0 * i as f64, 150.0), k1).unwrap();
    }
    assert_eq!(labels_json(&join_json(&mut h, "co", (300.0, 150.0), k1).unwrap()), ["91", "92", "94"]);
    refused(&mut h, "place", json!({"symbol": "co", "at": [330, 150], "device": k1.hex()}), "-K01 already has 9 contacts.");
    refused(&mut h, "place", json!({"symbol": "swco", "at": [330, 150], "device": k1.hex()}), "-K01 already has 9 contacts.");
    // Nine `no` first, then a `co`: the same refusal.
    let k2: DeviceId = id(&place_json(&mut h, "coil", (20.0, 50.0)), "device");
    for i in 0..9 {
        join_json(&mut h, "no", (50.0 + 30.0 * i as f64, 50.0), k2).unwrap();
    }
    refused(&mut h, "place", json!({"symbol": "co", "at": [330, 50], "device": k2.hex()}), "-K02 already has 9 contacts.");
}

// ---------------------------------------------------------------------------------------------
// Joining fixed and contact symbols

/// §2.3, §13 checks 5 and 8: SSR input + output is one `-K` device (A1, A2, 1, 2), a second
/// output is refused; `power4` joins a coil (1…8) once; heads are exclusive; field contacts take
/// the next sequence digit; a PLC card takes `di` channels.
#[test]
fn fixed_and_contact_symbols_join_into_one_device() {
    let mut h = H::new(0x7034_0008);
    let ssr = place_json(&mut h, "ssrin", (50.0, 150.0));
    assert_eq!(ssr["tag"], json!("-K01"));
    assert_eq!(labels_json(&ssr), ["A1", "A2"]);
    let k1: DeviceId = id(&ssr, "device");
    let out = join_json(&mut h, "ssrout", (80.0, 150.0), k1).unwrap();
    assert_eq!(labels_json(&out), ["1", "2"]);
    assert_eq!(device_labels(&h.doc(), k1), set(&["A1", "A2", "1", "2"]));
    refused(&mut h, "place", json!({"symbol": "ssrout", "at": [110, 150], "device": k1.hex()}), "already has connection point 1");

    let k2: DeviceId = id(&place_json(&mut h, "coil", (150.0, 150.0)), "device");
    assert_eq!(labels_json(&join_json(&mut h, "power4", (200.0, 150.0), k2).unwrap()), ["1", "2", "3", "4", "5", "6", "7", "8"]);
    refused(&mut h, "place", json!({"symbol": "power4", "at": [260, 150], "device": k2.hex()}), "already has connection point");
    refused(&mut h, "place", json!({"symbol": "power3", "at": [260, 150], "device": k2.hex()}), "already has connection point");

    // Exclusive heads: a second head on the same device is refused with 018's words.
    let q1: DeviceId = id(&place_json(&mut h, "rcbo2", (50.0, 50.0)), "device");
    refused(&mut h, "place", json!({"symbol": "rcbo2", "at": [100, 50], "device": q1.hex()}), "-Q01 already has a");
    refused(&mut h, "place", json!({"symbol": "rcd2", "at": [100, 50], "device": q1.hex()}), "-Q01 already has");
    let f1: DeviceId = id(&place_json(&mut h, "fusebank4", (200.0, 50.0)), "device");
    refused(&mut h, "place", json!({"symbol": "fuse_terminal_block", "at": [300, 50], "device": f1.hex()}), "-F01 already has");
    // A fault-signal contact on the bank is 13/14 (§3 notes).
    assert_eq!(labels_json(&join_json(&mut h, "no", (300.0, 50.0), f1).unwrap()), ["13", "14"]);

    // Limit switch with NO and NC: one device, sequence digits (§4 notes).
    let b = place_json(&mut h, "rollerno", (50.0, 250.0));
    assert_eq!(b["tag"], json!("-B01"));
    assert_eq!(labels_json(&b), ["13", "14"]);
    let b1: DeviceId = id(&b, "device");
    assert_eq!(labels_json(&join_json(&mut h, "rollernc", (80.0, 250.0), b1).unwrap()), ["21", "22"]);
    assert_eq!(labels_json(&join_json(&mut h, "interlocknc", (110.0, 250.0), b1).unwrap()), ["31", "32"]);

    // §13 check 8: a DI card takes two channels.
    let a = place_json(&mut h, "plcdi", (250.0, 250.0));
    assert_eq!(a["tag"], json!("-A01"));
    let a1: DeviceId = id(&a, "device");
    // Brief 045 (FP7): channels are labelled with pins.
    assert_eq!(labels_json(&join_json(&mut h, "di", (240.0, 200.0), a1).unwrap()), ["1"]);
    assert_eq!(labels_json(&join_json(&mut h, "di", (260.0, 200.0), a1).unwrap()), ["2"]);
    assert_eq!(device_labels(&h.doc(), a1), set(&["L+", "M", "1", "2"]));
}

// ---------------------------------------------------------------------------------------------
// Nets

/// §13 check 6: a fuse bank fed at `L+` with loads on outputs 1 and 2 gives three nets; the
/// fuses break them.
#[test]
fn fuse_bank_breaks_the_net_per_fuse() {
    let mut h = H::new(0x7034_0009);
    let v = place_json(&mut h, "fusebank8", (100.0, 150.0));
    // L+ (90,170), outputs 1 (100,135) and 2 (110,135).
    h.wire_pp(&[(90.0, 200.0), (90.0, 170.0)]).unwrap();
    h.wire_pp(&[(100.0, 135.0), (100.0, 100.0)]).unwrap();
    h.wire_pp(&[(110.0, 135.0), (110.0, 90.0)]).unwrap();
    let d = h.doc();
    let (lp, o1, o2) = (term(&v, "L+"), term(&v, "1"), term(&v, "2"));
    for t in [lp, o1, o2] {
        assert!(d.has_ends(t), "a wire lands on {t:?}");
    }
    let (a, b, c) = (net_of(&d, lp), net_of(&d, o1), net_of(&d, o2));
    assert!(a.is_some() && b.is_some() && c.is_some());
    assert!(a != b && b != c && a != c, "supply, output 1 and output 2 are three nets: {a:?} {b:?} {c:?}");
}

/// §3 notes, question 1: a fuse terminal is two points, so the nets on either side differ.
#[test]
fn fuse_terminal_block_breaks_the_net() {
    let mut h = H::new(0x7034_000a);
    let v = place_json(&mut h, "fuse_terminal_block", (100.0, 150.0));
    assert_eq!(v["tag"], json!("-F01"));
    h.wire_pp(&[(100.0, 200.0), (100.0, 160.0)]).unwrap();
    h.wire_pp(&[(100.0, 140.0), (100.0, 100.0)]).unwrap();
    let d = h.doc();
    let (a, b) = (term(&v, "1"), term(&v, "2"));
    assert!(d.has_ends(a) && d.has_ends(b));
    assert_ne!(net_of(&d, a), net_of(&d, b), "the fuse terminal breaks the net");
    // And it is not a strip position (question 1): no strip appears for it.
    let plan = h.run("stripplan", json!({})).unwrap();
    assert!(plan["strips"].as_array().is_none_or(|s| s.is_empty()), "{plan}");
}

/// §5, §13 check 7: a bulkhead pin is one point; wires from above and below are one net.
#[test]
fn bulkhead_pin_joins_both_sides() {
    let mut h = H::new(0x7034_000b);
    let v = place_json(&mut h, "rj45", (100.0, 150.0));
    assert_eq!(v["tag"], json!("-X01"));
    h.wire_pp(&[(100.0, 200.0), (100.0, 150.0)]).unwrap();
    h.wire_pp(&[(100.0, 150.0), (100.0, 100.0)]).unwrap();
    let d = h.doc();
    let pin = term(&v, "1");
    let net = net_of(&d, pin).expect("pin 1 has a net");
    let conn = d.connectivity();
    assert_eq!(conn.net(net).map(|n| n.wires.len()), Some(2), "both wires are on pin 1's net");
    let sh = term(&v, "SH");
    assert_ne!(net_of(&d, sh), Some(net), "the shield is its own point");
}

// ---------------------------------------------------------------------------------------------
// AC 4: ratings

/// AC 4, §7.3, §13 check 9: `rating` on any device; `rating.<n>` only on a fuse bank's fuse
/// outputs. Design 072 §2.2: a protective device's or a load's rating is read into its typed fields
/// and shown from them; other groups keep the text as the note (at most 64 characters, one line).
#[test]
fn ratings_are_set_on_any_device_and_per_fuse_on_a_bank() {
    let mut h = H::new(0x7034_000c);
    let q1: DeviceId = id(&place_json(&mut h, "rcbo2", (50.0, 150.0)), "device");
    let f1: DeviceId = id(&place_json(&mut h, "fusebank8", (150.0, 150.0)), "device");
    let f2: DeviceId = id(&place_json(&mut h, "fuse_terminal_block", (300.0, 150.0)), "device");
    let e1: DeviceId = id(&place_json(&mut h, "heater", (50.0, 50.0)), "device");
    let b1: DeviceId = id(&place_json(&mut h, "tc", (100.0, 50.0)), "device");
    let k1: DeviceId = id(&place_json(&mut h, "coil", (150.0, 50.0)), "device");

    // `rating` on any device, one transaction each; trimmed; `null` and empty clear.
    for (c, value, shown) in [
        (q1, "13A C 30mA", "curve C, 13 A, 30 mA"),
        (e1, "235W", "235 W"),
        (b1, "K", "K"),
        (f2, "6.3A T", "6.3 A, T"),
        (k1, "24V DC", "coil 24 V DC"),
    ] {
        let head = h.head();
        setprop(&mut h, c, "rating", json!(value)).unwrap();
        assert_eq!(h.head(), head + 1);
        assert_eq!(prop_json(&mut h, c, "rating").as_deref(), Some(shown));
    }
    // A fuse bank's ratings are per fuse.
    refused(&mut h, "setprop", json!({"device": f1.hex(), "key": "rating", "value": "16A"}), "per fuse");
    setprop(&mut h, e1, "rating", json!("  300W  ")).unwrap();
    assert_eq!(prop_json(&mut h, e1, "rating").as_deref(), Some("300 W"), "trimmed");
    setprop(&mut h, e1, "rating", Value::Null).unwrap();
    assert_eq!(prop_json(&mut h, e1, "rating"), None, "null clears");
    setprop(&mut h, b1, "rating", json!("")).unwrap();
    assert_eq!(prop_json(&mut h, b1, "rating"), None, "empty clears");
    let max = "A".repeat(64);
    setprop(&mut h, k1, "rating", json!(max.as_str())).unwrap();
    assert_eq!(prop_json(&mut h, k1, "rating"), Some(max));

    // `rating.<n>` on the bank's fuse outputs 1…8.
    for n in 1..=8 {
        setprop(&mut h, f1, &format!("rating.{n}"), json!(format!("{n}A"))).unwrap();
    }
    assert_eq!(prop_json(&mut h, f1, "rating.3").as_deref(), Some("3 A"));
    setprop(&mut h, f1, "rating.3", json!("2A")).unwrap();
    assert_eq!(prop_json(&mut h, f1, "rating.3").as_deref(), Some("2 A"));
    setprop(&mut h, f1, "rating.3", Value::Null).unwrap();
    assert_eq!(prop_json(&mut h, f1, "rating.3"), None);

    // Refusals, each with the head unchanged.
    let f = f1.hex();
    refused(&mut h, "setprop", json!({"device": f, "key": "rating.13", "value": "2A"}), "-F01 has no fuse 13.");
    refused(&mut h, "setprop", json!({"device": f, "key": "rating.9", "value": "2A"}), "-F01 has no fuse 9.");
    for n in ["0", "L+", "M", "01", "abc", "-1", "1.5"] {
        let e = refused(&mut h, "setprop", json!({"device": f, "key": format!("rating.{n}"), "value": "2A"}), "-F01");
        assert!(!e.is_empty());
    }
    refused(&mut h, "setprop", json!({"device": q1.hex(), "key": "rating.3", "value": "2A"}), "is not a fuse bank");
    refused(&mut h, "setprop", json!({"device": q1.hex(), "key": "rating.1", "value": "2A"}), "-Q01 is not a fuse bank");
    refused(&mut h, "setprop", json!({"device": f2.hex(), "key": "rating.1", "value": "2A"}), "is not a fuse bank");
    refused(&mut h, "setprop", json!({"device": k1.hex(), "key": "rating", "value": "A".repeat(65)}), "");
    refused(&mut h, "setprop", json!({"device": k1.hex(), "key": "rating", "value": "13A\u{7}"}), "");
    refused(&mut h, "setprop", json!({"device": k1.hex(), "key": "rating", "value": "13A\nC"}), "");
    refused(&mut h, "setprop", json!({"device": f, "key": "rating.2", "value": "2A\u{0}"}), "");
    // A fuse bank joined to another symbol is still a fuse bank (its head).
    join_json(&mut h, "no", (250.0, 150.0), f1).unwrap();
    setprop(&mut h, f1, "rating.8", json!("1A")).unwrap();
}

// ---------------------------------------------------------------------------------------------
// Question 8: quiet spare points

/// §11, question 8: an unwired connector pin, a fuse bank's `M` and outputs and a card's supply
/// points are not flagged `Unconnected`; a fuse bank's `L+`, a CPU's and a power card's points and
/// every non-quiet point still are.
#[test]
#[ignore = "slow: places every quiet family in one project (about 4 s at opt-level 0); library_contracts covers quiet points fast"]
fn quiet_spare_points_are_not_flagged() {
    let mut h = H::new(0x7034_000d);
    let cat = catalogue();
    let mut placed: Vec<(Sym, Value)> = Vec::new();
    for (i, e) in cat.iter().enumerate() {
        let v = place_json(&mut h, &e.key, slot(i));
        placed.push((e.clone(), v));
    }
    let d = h.doc();
    let flagged = unconnected(&d);
    for (e, v) in &placed {
        for (label, _, _) in &e.points {
            let t = term(v, label);
            let quiet = e.quiet.contains(label);
            assert_eq!(!flagged.contains(&t), quiet, "{} {label}: quiet {quiet}", e.key);
        }
    }
    // A starter that was never quiet still is flagged.
    let k = place_json(&mut h, "coil", (100.0, 1000.0));
    assert!(unconnected(&h.doc()).contains(&term(&k, "A1")));
    // Wiring a quiet pin changes nothing else: its neighbour stays quiet.
    let (e, v) = placed.iter().find(|(e, _)| e.key == "socket4").unwrap();
    let at = slot(cat.iter().position(|x| x.key == e.key).unwrap());
    h.wire_pp(&[(at.0, at.1 + 5.0), (at.0, at.1 + 30.0)]).unwrap();
    let f = unconnected(&h.doc());
    assert!(!f.contains(&term(v, "1")) && !f.contains(&term(v, "2")));
}

// ---------------------------------------------------------------------------------------------
// AC 5: BOM rows

/// AC 5, §9, §13 check 10: one BOM row entry per device; contacts, `power4` and `ssrout` add none;
/// no new column; the rating is not in the BOM.
#[test]
fn bom_one_row_per_device() {
    let mut h = fixture_all(0x7034_000e);
    let d = h.doc();
    let devices: BTreeSet<DeviceId> = d.devices().iter().filter(|(_, c)| c.tag().is_some_and(|t| !t.is_empty())).map(|(id, _)| *id).collect();
    let bom = h.run("bom", json!({"limit": 5000})).unwrap();
    let rows = bom["rows"].as_array().unwrap().clone();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    // Brief 047 added `unit` and `entries`.
    let allowed = ["flags", "location", "qty", "unit", "tags", "description", "maker", "part_number", "devices", "accessory", "strip", "entries"];
    for r in &rows {
        for k in r.as_object().unwrap().keys() {
            assert!(allowed.contains(&k.as_str()), "new BOM column {k}: {r}");
        }
        for c in r["devices"].as_array().unwrap() {
            *seen.entry(c.as_str().unwrap().to_string()).or_default() += 1;
        }
    }
    for c in &devices {
        assert_eq!(seen.get(&c.hex()).copied(), Some(1), "{} on one BOM row: {rows:?}", d.devices()[c].tag_shown().unwrap_or_default());
    }
    assert_eq!(seen.len(), devices.len(), "nothing but devices on the BOM: {seen:?}");
    let qty: u64 = rows.iter().map(|r| r["qty"].as_u64().unwrap_or(0)).sum();
    assert_eq!(qty as usize, devices.len());
    assert!(!bom.to_string().contains("30mA"), "the rating is not in the BOM");
}

/// Every family on one page: `-K01` coil + co + no + co + power4; `-K02` ssrin + ssrout; RCBO,
/// RCDs, fuse terminal, fuse bank with ratings, sensors (a limit switch with NO and NC), valves,
/// thermocouple, heater, connector halves, bulkheads, a DI card with two channels, a CPU.
fn fixture_all(seed: u64) -> H {
    let mut h = H::new(seed);
    let k1: DeviceId = id(&place_json(&mut h, "coil", (20.0, 250.0)), "device");
    join_json(&mut h, "co", (50.0, 250.0), k1).unwrap();
    join_json(&mut h, "no", (80.0, 250.0), k1).unwrap();
    join_json(&mut h, "co", (110.0, 250.0), k1).unwrap();
    join_json(&mut h, "power4", (160.0, 250.0), k1).unwrap();
    let k2: DeviceId = id(&place_json(&mut h, "ssrin", (220.0, 250.0)), "device");
    join_json(&mut h, "ssrout", (250.0, 250.0), k2).unwrap();
    let q: DeviceId = id(&place_json(&mut h, "rcbo2", (300.0, 250.0)), "device");
    setprop(&mut h, q, "rating", json!("13A C 30mA")).unwrap();
    place_json(&mut h, "rcd2", (350.0, 250.0));
    place_json(&mut h, "rcd4", (400.0, 250.0));
    place_json(&mut h, "fuse_terminal_block", (20.0, 180.0));
    let f: DeviceId = id(&place_json(&mut h, "fusebank6", (70.0, 180.0)), "device");
    setprop(&mut h, f, "rating.2", json!("2A")).unwrap();
    place_json(&mut h, "prox3", (200.0, 180.0));
    let b: DeviceId = id(&place_json(&mut h, "rollerno", (250.0, 180.0)), "device");
    join_json(&mut h, "rollernc", (280.0, 180.0), b).unwrap();
    place_json(&mut h, "floatno", (320.0, 180.0));
    place_json(&mut h, "interlocknc", (360.0, 180.0));
    place_json(&mut h, "valve", (20.0, 110.0));
    place_json(&mut h, "valve2", (80.0, 110.0));
    let tc: DeviceId = id(&place_json(&mut h, "tc", (140.0, 110.0)), "device");
    setprop(&mut h, tc, "rating", json!("K")).unwrap();
    place_json(&mut h, "heater", (180.0, 110.0));
    place_json(&mut h, "socket4", (220.0, 110.0));
    place_json(&mut h, "plug4", (260.0, 110.0));
    place_json(&mut h, "dsub9s", (300.0, 110.0));
    place_json(&mut h, "m12p5", (370.0, 110.0));
    place_json(&mut h, "rj45", (20.0, 40.0));
    place_json(&mut h, "usba", (100.0, 40.0));
    let a: DeviceId = id(&place_json(&mut h, "plcdi", (180.0, 40.0)), "device");
    join_json(&mut h, "di", (170.0, 0.0), a).unwrap();
    join_json(&mut h, "di", (190.0, 0.0), a).unwrap();
    place_json(&mut h, "plccpu", (250.0, 40.0));
    place_json(&mut h, "plcps", (300.0, 40.0));
    h
}

// ---------------------------------------------------------------------------------------------
// §13 check 11: save and reopen

/// §13 check 11: every device, label, rating and embedded definition is unchanged after save,
/// close and reopen at a path with spaces and `ä`; opening adds no transaction.
#[test]
fn save_and_reopen_keeps_everything() {
    let dir = tmp_dir("l");
    let mut h = fixture_all(0x7034_000f);
    let before = h.doc();
    let head = h.head();
    let bom = h.run("bom", json!({"limit": 5000})).unwrap();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("Bibliothek -K01 (Rev A).ecad").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    h.close_all();
    drop(h);
    let mut h2 = reopen(&path, 0x7034_0010);
    assert_eq!(h2.head(), head, "open adds no transaction");
    assert_eq!(model_parts(&h2.doc()), model_parts(&before));
    assert_eq!(h2.run("bom", json!({"limit": 5000})).unwrap(), bom);
    // Placing again after reopen reuses the embedded definitions (found by origin).
    let defs = h2.doc().definitions().len();
    h2.check();
    place_json(&mut h2, "fusebank6", (100.0, 300.0));
    place_json(&mut h2, "co", (150.0, 300.0));
    assert_eq!(h2.doc().definitions().len(), defs, "reused by origin after reopen");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---------------------------------------------------------------------------------------------
// AC 11 (project side) and question 5: prefixes

/// Question 5, AC 11: the new keys list their built-in prefixes in Tag Settings, and a project's
/// own prefix still wins over the built-in one for a newly placed device.
#[test]
fn default_prefixes_and_a_project_override() {
    let mut h = H::new(0x7034_0011);
    let v = h.run("tagsettings", json!({})).unwrap();
    for e in catalogue() {
        assert_eq!(v["prefixes"][&e.key], json!(format!("-{}", e.prefix)), "{}: {v}", e.key);
    }
    h.run("tagsettings", json!({"prefixes": {"valve": "Y", "fusebank8": "FU"}})).unwrap();
    assert_eq!(place_json(&mut h, "valve", (50.0, 150.0))["tag"], json!("-Y01"));
    assert_eq!(place_json(&mut h, "valve2", (100.0, 150.0))["tag"], json!("-MB01"), "only the key changed follows");
    assert_eq!(place_json(&mut h, "fusebank8", (200.0, 150.0))["tag"], json!("-FU01"));
    h.run("tagsettings", json!({"prefixes": {"valve": null}})).unwrap();
    assert_eq!(place_json(&mut h, "valve", (50.0, 50.0))["tag"], json!("-MB02"), "back to the built-in prefix");
}

// ---------------------------------------------------------------------------------------------
// AC 9: hostile input

/// AC 9, §12 item 5: unknown keys, oversized or control-character ratings, `rating.<n>` with a huge
/// or non-numeric `<n>`: each an error, never a panic, nothing written.
#[test]
fn hostile_input_never_panics() {
    let mut h = H::new(0x7034_0012);
    let f1: DeviceId = id(&place_json(&mut h, "fusebank4", (100.0, 150.0)), "device");
    let k1: DeviceId = id(&place_json(&mut h, "coil", (200.0, 150.0)), "device");
    let f = f1.hex();
    let huge = format!("rating.{}", "9".repeat(10_000));
    for (cmd, params) in [
        ("place", json!({"symbol": "nosuchsymbol", "at": [10, 10]})),
        ("place", json!({"symbol": "fusebank7", "at": [10, 10]})),
        ("place", json!({"symbol": "fusebank", "at": [10, 10]})),
        ("place", json!({"symbol": "socket99", "at": [10, 10]})),
        ("place", json!({"symbol": "dsub9", "at": [10, 10]})),
        ("place", json!({"symbol": "x".repeat(10_000), "at": [10, 10]})),
        ("place", json!({"symbol": "co\u{0}", "at": [10, 10]})),
        ("place", json!({"symbol": "co", "at": [10, 10], "device": "ffffffffffffffffffffffffffffffff"})),
        ("place", json!({"symbol": "co", "at": [1e300, 10]})),
        ("place", json!({"symbol": "fusebank12", "at": [10, 10], "rotation": "x"})),
        ("setprop", json!({"device": f, "key": huge, "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.abc", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.1e3", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.18446744073709551616", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.\u{1F642}", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.\u{0}", "value": "2A"})),
        ("setprop", json!({"device": f, "key": "rating.1", "value": "A".repeat(10_000)})),
        ("setprop", json!({"device": f, "key": "rating.1", "value": "2A\u{1b}[31m"})),
        ("setprop", json!({"device": f, "key": "rating.1", "value": 5})),
        ("setprop", json!({"device": k1.hex(), "key": "rating", "value": "A".repeat(10_000)})),
        ("setprop", json!({"device": k1.hex(), "key": "rating", "value": "\u{7f}"})),
        ("setprop", json!({"device": k1.hex(), "key": huge, "value": "2A"})),
    ] {
        let head = h.head();
        let r = h.run(cmd, params.clone());
        assert!(r.is_err(), "{cmd} {}: should be an error, got {r:?}", params.to_string().chars().take(120).collect::<String>());
        assert_eq!(h.head(), head, "{cmd}: nothing written");
    }
    // Long or odd queries are read safely.
    for q in ["x".repeat(10_000), "\u{0}".into(), "-".into(), "--".into(), "\u{1F642}".into()] {
        h.run("symbols", json!({"query": q})).unwrap();
    }
    // The catalogue is complete and every definition builds.
    for s in STARTERS {
        assert!(s.definition().is_ok(), "{} builds", s.key);
    }
}

// ---------------------------------------------------------------------------------------------
// §13 check 12: the 21 starters are unchanged

/// §13 check 12: no content hash of an existing starter changes unless its definition does. The
/// hashes were the ones the starters had on `daeb0652`; design 072 (F15) added each starter's
/// declared `device_type` to its definition, and they are re-pinned to that; lane C (F41) gave `di` and
/// `do` their module function.
#[test]
fn old_starters_keep_their_content_hash() {
    const PINNED: &[(&str, &str)] = &[
        ("coil", "05b6bddc45534d29fc93c421e06a13084cae82ef44285f4482d39cda4c99ea78"),
        ("no", "e6e1e24b6c7bd33d35e3d024514ce5dd6f62a105422ce42c0750183040271dab"),
        ("nc", "de13074bc1f72b98a93f83f896e4b07a25bb7f4ef541d0b3cf91c899d0501631"),
        ("power3", "82faf1478e1d9b589cc8462365a97147b4d14228e66ae81de26188d080b50032"),
        ("mcb1", "f71a787bc5231e494dd4d3b212338bc5aa9ebb2f386d080077329c081b335e9e"),
        ("mcb2", "83da96479e58451044ca0ec7df3b7eeb06ff201b964f0be2e4834ea973f8b400"),
        ("fuse", "5ad58d42b7db9a3be54f4a7e7ed9656579d2eb0d3163be839fdd37b01a6f24c6"),
        ("psu", "8533d527e794630088786d9150259f7507252d805af325b88f380e095558af0a"),
        ("pbno", "b07c02ed07473d84b2f622453bd9bfa446731eded74dc1bd622c6e410fc716eb"),
        ("pbnc", "9faea62fe300da57a72e512639a89c9c4a41b272d84b06b8aaa1fef204f4d0ab"),
        ("sel", "c60160c8e3add0fb75d9f17df4a57401226a54ae530da9a5982a560bcfaaa5bd"),
        ("lamp", "57775972955d04b3b45cfdd7875d86b6fb899c8e0194fcfaf79c7565e1b428bc"),
        ("motor3", "9455fc346ec441fff99e4c88506343755b6009e95e7ddea374ef219852a25d9c"),
        ("motor1", "6d9866b2882a1748cd5a0dc1e19c65954f5e2dbce192ff8b3006987b3b7857e9"),
        ("trafo", "b700be20cb69c8cee00ee1bea53d3c281305df697d7ef6975b0ce95f9dba7ae2"),
        ("terminal_block", "c904e326ee49fd84e63370c40f64130178894087d5e791e0b8030dbc0ce0d550"),
        ("terminal_block_pe", "7884a98a0463a90da4d3b49bb72b2929dd65a829ffd0b02027f904e4f9805da8"),
        ("di", "ff9461723031db3de576373b4a19614c8b238fdb7c2a7fc3a35ddd8d3eaacc53"),
        ("do", "ae6fece507c338ee0e3ed27f84d1b3cf5a510c5e263208b20ed579572d76e485"),
        ("continuation", "934a7f03dce20dd5bbc8697f0440c92b2b7e0e2da486b70df0327408407b25f4"),
    ];
    assert_eq!(PINNED.len(), 20, "pin every old starter");
    for (key, want) in PINNED {
        let s = symbols::catalogue::by_key(key).unwrap();
        let o = s.definition().unwrap().origin.clone().unwrap();
        assert_eq!(o.content_hash.hex(), *want, "{key}");
    }
}
