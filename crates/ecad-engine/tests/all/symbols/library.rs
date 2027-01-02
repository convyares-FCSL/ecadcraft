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
use ecad_electrical::symbols::{self, STARTER_LIBRARY};
use ecad_engine::Persistence;
use ecad_model::Document;
use ecad_model::Pt;
use ecad_model::SymbolFamily;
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

/// The symbols beyond the catalogue's first block and the level terminal blocks (0x500), with the tag their first placement in a fresh project gets.
fn new_keys() -> Vec<&'static symbols::Starter> {
    // PLC channel cells and a slot's terminals join slots (`plc_contracts`).
    let alone = |s: &&symbols::Starter| ecad_electrical::plc::channels::cell_type(s).is_none() && s.kind != symbols::Kind::SlotTerminal;
    STARTERS.iter().filter(|s| !matches!((s.id.0 >> 8) & 0xff, 0 | 5)).filter(|s| s.goes_on_a_page()).filter(alone).collect()
}

#[test]
fn every_new_symbol_places_with_its_prefix_and_labels_and_no_stored_description() {
    // A fresh project per symbol: the harness checks the whole page after each command, so one
    // page of every symbol would leave the fast set.
    for s in new_keys() {
        let mut h = new_h();
        let r = place(&mut h, s.key.word(), [0.0, 0.0]);
        // A CPU and a bus coupler start a node, and their name is its first slot's.
        let starts_a_node = r["node"].is_string();
        assert_eq!(starts_a_node, ["plccpu", "plcim"].contains(&s.key.word()), "{}", s.key);
        let tag = if starts_a_node { "-N01S00".to_string() } else { format!("-{}01", s.prefix()) };
        assert_eq!(r["tag"], json!(tag), "{}", s.key);
        assert_eq!(r["joined"], json!(false), "{}", s.key);
        let c: DeviceId = id(&r, "device");
        // No description is stored: a symbol's name is no typed data (each connector half's BOM description is
        // its own); a pin's label is its pin name.
        assert_eq!(prop(&mut h, c, "description"), None, "{}", s.key);
        if let symbols::Kind::ConnectorHalf { .. } = s.kind {
            if !matches!(s.key.word(), "pinpair" | "pins" | "pinp") {
                assert_eq!(labels(&r), s.iso_labels(), "{}", s.key);
            }
        } else {
            assert_eq!(labels(&r), s.iso_labels(), "{}", s.key);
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
        assert_eq!(again["tag"], json!(tag.replace("01", "02")), "{}", s.key);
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
    // A second head is an additional main symbol.
    let q: DeviceId = id(&place(&mut h, "rcbo2", [0.0, -60.0]), "device");
    assert_eq!(join(&mut h, "rcd2", q, [40.0, -60.0]).unwrap()["additional"], true);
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
    // A fuse bank's ratings are per fuse; text that is no rating is a note.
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
    buy_all(&mut h);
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
    // A second head on a sensor is an additional main symbol.
    let p: DeviceId = id(&place(&mut h, "prox3", [0.0, -120.0]), "device");
    assert_eq!(join(&mut h, "tc", p, [40.0, -120.0]).unwrap()["additional"], true);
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
    // Plugs and sockets are separate devices with their own tags.
    assert_eq!(place(&mut h, "socket4", [0.0, -60.0])["tag"], "-X02");
    assert_eq!(place(&mut h, "plug4", [0.0, -80.0])["tag"], "-X03");
}

#[test]
fn a_slot_body_takes_its_channels_as_one_device() {
    let mut h = new_h();
    let slot = place(&mut h, "plcdi", [0.0, 0.0]);
    assert_eq!((slot["tag"].as_str(), labels(&slot)), (Some("-A01"), vec!["L+".to_string(), "M".into()]));
    let a: DeviceId = id(&slot, "device");
    // Channels are labelled with pins.
    assert_eq!(labels(&join(&mut h, "di", a, [40.0, 0.0]).unwrap()), ["1"]);
    assert_eq!(labels(&join(&mut h, "di", a, [50.0, 0.0]).unwrap()), ["2"]);
    let doc = h.doc();
    let all: std::collections::BTreeSet<String> = ecad_electrical::devices::placing::labels_of(&doc, a);
    assert_eq!(all.into_iter().collect::<Vec<_>>(), ["1", "2", "L+", "M"]);
    // A slot's supply points are quiet; a CPU's are not.
    assert!(ecad_electrical::checks::nets::connection_point_checks(&doc, connection_point(&slot, "L+")).is_empty());
    let cpu = place(&mut h, "plccpu", [100.0, 0.0]);
    let doc = h.doc();
    assert!(
        ecad_electrical::checks::nets::connection_point_checks(&doc, connection_point(&cpu, "L+")).iter().any(|c| c.kind == CheckKind::Unconnected)
    );
}

/// A symbol's prefix is a registered default (`symbol.<key>.prefix`), overridden at the project level
/// through Tag Settings (`settings.tag_prefixes`), and a newly placed device follows it.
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

/// A fuse bank's outputs `11`/`12` are not contacts, so a fault contact joined to a 12-way bank is
/// `13`/`14`; a contact never reuses an output's label.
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

/// Save, close and reopen keep every placed device, its labels, its ratings and the embedded
/// definitions, which still resolve to their catalogue entries by origin.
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
    let path = dir.join("library.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let live = h.doc();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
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
        assert_eq!(d.origin, s.iso_definition().unwrap().origin, "{}", s.key);
    }
    h2.check();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `def_id(0)` of the starter library: definition IDs are this plus n.
const DEF_BASE: u128 = 0x0000_ecad_0018_5ea1_0000_0000_0001_0000;

/// One catalogue entry beyond the basic starters: its prefix, points, box and ID block.
#[derive(Debug, Clone)]
pub(crate) struct Sym {
    pub key: String,
    pub prefix: &'static str,
    /// A word the name contains (lower case).
    pub word: &'static str,
    /// Connection points in definition order: (key/label, x, y) in the local frame.
    pub points: Vec<(String, f64, f64)>,
    /// The box (width, height) when the symbol has one.
    pub bx: Option<(f64, f64)>,
    /// Points whose `Unconnected` check is not raised.
    pub quiet: Vec<String>,
    /// The ID block: 0x100 contacts and protection, 0x200 sensors and actuators, 0x300 connectors,
    /// 0x400 PLC slot bodies.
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

/// Every symbol beyond the basic starters, the PLC slots, the connector pins and the multi-level
/// terminal blocks, by stage (73 keys).
pub(crate) fn catalogue() -> Vec<Sym> {
    const S1: u128 = 0x100;
    const S2: u128 = 0x200;
    const S6: u128 = 0x600;
    const NO: [(&str, f64, f64); 2] = [("13", 0.0, 5.0), ("14", 0.0, -5.0)];
    const NC: [(&str, f64, f64); 2] = [("11", 0.0, 5.0), ("12", 0.0, -5.0)];
    const COIL: [(&str, f64, f64); 2] = [("A1", 0.0, 5.0), ("A2", 0.0, -5.0)];
    const RESET: [(&str, f64, f64); 2] = [("B1", 0.0, 5.0), ("B2", 0.0, -5.0)];
    const LATE_NO: [(&str, f64, f64); 2] = [("17", 0.0, 5.0), ("18", 0.0, -5.0)];
    const LATE_NC: [(&str, f64, f64); 2] = [("15", 0.0, 5.0), ("16", 0.0, -5.0)];
    const LATE_CO: [(&str, f64, f64); 3] = [("15", 0.0, 5.0), ("16", 5.0, -5.0), ("18", 0.0, -5.0)];
    let co = [("11", 0.0, 5.0), ("12", 5.0, -5.0), ("14", 0.0, -5.0)];
    let rcd = [("1", 0.0, 10.0), ("2", 0.0, -10.0), ("N1", 5.0, 10.0), ("N2", 5.0, -10.0)];
    let mut v = vec![
        // Stage 1.
        sym("co", "K", "change-over", &co, Some((5.0, 10.0)), &[], S1),
        sym("swco", "S", "change-over", &co, Some((13.0, 10.0)), &[], S1),
        sym("power1", "K", "1-pole", &[("1", 0.0, 5.0), ("2", 0.0, -5.0)], Some((2.0, 10.0)), &[], S1),
        sym("power2", "K", "2-pole", &[("1", 0.0, 5.0), ("2", 0.0, -5.0), ("3", 5.0, 5.0), ("4", 5.0, -5.0)], Some((7.0, 10.0)), &[], S1),
        sym(
            "power4",
            "K",
            "4-pole",
            &[
                ("1", -5.0, 5.0),
                ("2", -5.0, -5.0),
                ("3", 0.0, 5.0),
                ("4", 0.0, -5.0),
                ("5", 5.0, 5.0),
                ("6", 5.0, -5.0),
                ("7", 10.0, 5.0),
                ("8", 10.0, -5.0),
            ],
            Some((17.0, 10.0)),
            &[],
            S1,
        ),
        sym("rcbo2", "Q", "rcbo", &rcd, Some((11.5, 20.0)), &[], S1),
        sym("rcd2", "Q", "rcd", &rcd, Some((11.5, 20.0)), &[], S1),
        sym(
            "rcd4",
            "Q",
            "rcd",
            &[
                ("1", -5.0, 10.0),
                ("2", -5.0, -10.0),
                ("3", 0.0, 10.0),
                ("4", 0.0, -10.0),
                ("5", 5.0, 10.0),
                ("6", 5.0, -10.0),
                ("N1", 10.0, 10.0),
                ("N2", 10.0, -10.0),
            ],
            Some((21.5, 20.0)),
            &[],
            S1,
        ),
        sym("ssrin", "K", "ssr", &[("A1", 0.0, 5.0), ("A2", 0.0, -5.0)], Some((5.0, 10.0)), &[], S1),
        sym("ssrout", "K", "ssr", &[("1", 0.0, 5.0), ("2", 0.0, -5.0)], Some((4.5, 10.0)), &[], S1),
        sym("fuse_terminal_block", "F", "fuse terminal", &[("1", 0.0, 5.0), ("2", 0.0, -5.0)], Some((3.5, 10.0)), &[], S1),
    ];
    for n in [4usize, 6, 8, 10, 12] {
        let xn = 5.0 * (n as f64 - 1.0);
        let mut points = vec![("L+".to_string(), -5.0, 20.0), ("M".to_string(), -5.0, -15.0)];
        points.extend((1..=n).map(|i| (i.to_string(), 5.0 * (i as f64 - 1.0), -15.0)));
        let mut quiet = vec!["M".to_string()];
        quiet.extend((1..=n).map(|i| i.to_string()));
        v.push(Sym { key: format!("fusebank{n}"), prefix: "F", word: "fuse bank", points, bx: Some((xn + 10.0, 35.0)), quiet, block: S1 });
    }
    // Power circuit switchgear.
    const SIX: &[(&str, f64, f64)] = &[("1", -5.0, 5.0), ("2", -5.0, -5.0), ("3", 0.0, 5.0), ("4", 0.0, -5.0), ("5", 5.0, 5.0), ("6", 5.0, -5.0)];
    // A breaker: the line side on the grid line above the origin's, 15 mm to the load side.
    const BREAKER: &[(&str, f64, f64)] =
        &[("1", -5.0, 10.0), ("2", -5.0, -5.0), ("3", 0.0, 10.0), ("4", 0.0, -5.0), ("5", 5.0, 10.0), ("6", 5.0, -5.0)];
    v.extend([
        sym("isolator3", "Q", "switch-disconnector", SIX, Some((13.25, 10.0)), &[], S1),
        sym("mcb3", "Q", "mcb", BREAKER, Some((12.75, 15.0)), &[], S1),
        sym("mpcb3", "Q", "motor circuit breaker", BREAKER, Some((13.5, 15.0)), &[], S1),
        sym("overload3", "F", "overload", SIX, Some((14.0, 10.0)), &[], S1),
    ]);
    // Electronic circuit protectors: the feed at the origin, channel i at x = 10i, the outputs 30 mm below the feed.
    for (key, n, width) in [("ecp2", 2, 32.5), ("ecp4", 4, 52.5), ("ecp8", 8, 92.5), ("ecpfeed", 0, 14.0)] {
        let mut points = vec![("L+".to_string(), 0.0, 15.0), ("M".to_string(), 0.0, -15.0)];
        points.extend((1..=n).map(|i| (i.to_string(), 10.0 * f64::from(i), -15.0)));
        let quiet = points.iter().skip(1).map(|p| p.0.clone()).collect();
        v.push(Sym { key: key.into(), prefix: "F", word: "electronic circuit protector", points, bx: Some((width, 30.0)), quiet, block: S1 });
    }
    v.extend([
        sym("ecpchannel", "F", "channel", &[("1", 0.0, -15.0)], Some((15.0, 26.0)), &["1"], S1),
        sym("ecpreset", "F", "reset", &[("RST", 0.0, 5.0)], Some((5.0, 7.5)), &["RST"], S1),
    ]);
    // What controls a machine: emergency stops to earth, supplies with a healthy contact and the black box.
    v.extend([
        sym("estop1", "S", "emergency", &[("11", 0.0, 5.0), ("12", 0.0, -5.0)], Some((12.1, 10.0)), &[], S6),
        sym("estop2", "S", "emergency", &[("11", 0.0, 5.0), ("12", 0.0, -5.0), ("21", 10.0, 5.0), ("22", 10.0, -5.0)], Some((22.1, 10.0)), &[], S6),
        sym(
            "estop3",
            "S",
            "emergency",
            &[("11", 0.0, 5.0), ("12", 0.0, -5.0), ("21", 10.0, 5.0), ("22", 10.0, -5.0), ("33", 20.0, 5.0), ("34", 20.0, -5.0)],
            Some((30.1, 10.0)),
            &[],
            S6,
        ),
        sym("sel3", "S", "3-position", &[("13", 0.0, 5.0), ("14", 0.0, -5.0), ("23", 10.0, 5.0), ("24", 10.0, -5.0)], Some((20.44, 10.6)), &[], S6),
        sym(
            "safetyrelay",
            "K",
            "safety relay",
            &[
                ("A1", 0.0, 10.0),
                ("A2", 0.0, -10.0),
                ("S11", 15.0, 10.0),
                ("S21", 25.0, 10.0),
                ("S12", 35.0, 10.0),
                ("S22", 45.0, 10.0),
                ("S34", 55.0, 10.0),
                ("Y32", 55.0, -10.0),
                ("13", 70.0, 10.0),
                ("14", 70.0, -10.0),
                ("23", 85.0, 10.0),
                ("24", 85.0, -10.0),
                ("33", 100.0, 10.0),
                ("34", 100.0, -10.0),
                ("41", 115.0, 10.0),
                ("42", 115.0, -10.0),
            ],
            Some((125.0, 20.0)),
            &["Y32", "13", "14", "23", "24", "33", "34", "41", "42"],
            S6,
        ),
        sym(
            "safetyhead",
            "K",
            "safety relay",
            &[
                ("A1", 0.0, 10.0),
                ("A2", 0.0, -10.0),
                ("S11", 15.0, 10.0),
                ("S21", 25.0, 10.0),
                ("S12", 35.0, 10.0),
                ("S22", 45.0, 10.0),
                ("S34", 55.0, 10.0),
                ("Y32", 55.0, -10.0),
            ],
            Some((65.0, 20.0)),
            &["Y32"],
            S6,
        ),
        sym(
            "drive3",
            "T",
            "drive",
            &[
                ("L1", -5.0, 15.0),
                ("L2", 0.0, 15.0),
                ("L3", 5.0, 15.0),
                ("PE", 10.0, 15.0),
                ("U", -5.0, -15.0),
                ("V", 0.0, -15.0),
                ("W", 5.0, -15.0),
                ("PE2", 10.0, -15.0),
            ],
            Some((25.0, 30.0)),
            &["PE2"],
            S6,
        ),
        sym(
            "drive1",
            "T",
            "drive",
            &[
                ("L", -5.0, 15.0),
                ("N", 0.0, 15.0),
                ("PE", 10.0, 15.0),
                ("U", -5.0, -15.0),
                ("V", 0.0, -15.0),
                ("W", 5.0, -15.0),
                ("PE2", 10.0, -15.0),
            ],
            Some((25.0, 30.0)),
            &["PE2"],
            S6,
        ),
        sym(
            "drivectl",
            "T",
            "drive",
            &[
                ("24V", 0.0, 10.0),
                ("EN", 5.0, 10.0),
                ("DIR", 10.0, 10.0),
                ("STO1", 15.0, 10.0),
                ("STO2", 20.0, 10.0),
                ("AI+", 25.0, 10.0),
                ("AI-", 30.0, 10.0),
                ("0V", 35.0, 10.0),
                ("13", 50.0, 10.0),
                ("14", 50.0, -10.0),
            ],
            Some((62.5, 20.0)),
            &["24V", "EN", "DIR", "STO1", "STO2", "AI+", "AI-", "0V", "13", "14"],
            S6,
        ),
        sym("earth", "XE", "earth", &[("PE", 0.0, 0.0)], Some((5.0, 4.3)), &[], S6),
        sym("earthpe", "XE", "earth", &[("PE", 0.0, 0.0)], Some((5.2, 7.3)), &[], S6),
        sym(
            "earthbar5",
            "XE",
            "earth bar",
            &[("1", 0.0, 0.0), ("2", 5.0, 0.0), ("3", 10.0, 0.0), ("4", 15.0, 0.0), ("5", 20.0, 0.0)],
            Some((29.8, 3.6)),
            &["1", "2", "3", "4", "5"],
            S6,
        ),
        sym(
            "earthbar10",
            "XE",
            "earth bar",
            &[
                ("1", 0.0, 0.0),
                ("2", 5.0, 0.0),
                ("3", 10.0, 0.0),
                ("4", 15.0, 0.0),
                ("5", 20.0, 0.0),
                ("6", 25.0, 0.0),
                ("7", 30.0, 0.0),
                ("8", 35.0, 0.0),
                ("9", 40.0, 0.0),
                ("10", 45.0, 0.0),
            ],
            Some((54.8, 3.6)),
            &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"],
            S6,
        ),
        sym(
            "earthbar20",
            "XE",
            "earth bar",
            &[
                ("1", 0.0, 0.0),
                ("2", 5.0, 0.0),
                ("3", 10.0, 0.0),
                ("4", 15.0, 0.0),
                ("5", 20.0, 0.0),
                ("6", 25.0, 0.0),
                ("7", 30.0, 0.0),
                ("8", 35.0, 0.0),
                ("9", 40.0, 0.0),
                ("10", 45.0, 0.0),
                ("11", 50.0, 0.0),
                ("12", 55.0, 0.0),
                ("13", 60.0, 0.0),
                ("14", 65.0, 0.0),
                ("15", 70.0, 0.0),
                ("16", 75.0, 0.0),
                ("17", 80.0, 0.0),
                ("18", 85.0, 0.0),
                ("19", 90.0, 0.0),
                ("20", 95.0, 0.0),
            ],
            Some((104.8, 3.6)),
            &["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20"],
            S6,
        ),
        sym(
            "blackbox",
            "A",
            "black box",
            &[
                ("1", 0.0, 10.0),
                ("2", 5.0, 10.0),
                ("3", 10.0, 10.0),
                ("4", 15.0, 10.0),
                ("5", 0.0, -10.0),
                ("6", 5.0, -10.0),
                ("7", 10.0, -10.0),
                ("8", 15.0, -10.0),
            ],
            Some((25.0, 20.0)),
            &["1", "2", "3", "4", "5", "6", "7", "8"],
            S6,
        ),
        sym(
            "psuok1",
            "G",
            "power supply",
            &[
                ("L", -5.0, 15.0),
                ("N", 0.0, 15.0),
                ("PE", 5.0, 15.0),
                ("+1", -5.0, -15.0),
                ("+2", 0.0, -15.0),
                ("-1", 10.0, -15.0),
                ("-2", 15.0, -15.0),
                ("13", 25.0, 5.0),
                ("14", 25.0, -5.0),
            ],
            Some((35.0, 30.0)),
            &["+2", "-2", "13", "14"],
            S6,
        ),
        sym(
            "psuok3",
            "G",
            "power supply",
            &[
                ("L1", -5.0, 15.0),
                ("L2", 0.0, 15.0),
                ("L3", 5.0, 15.0),
                ("PE", 10.0, 15.0),
                ("+1", -5.0, -15.0),
                ("+2", 0.0, -15.0),
                ("-1", 10.0, -15.0),
                ("-2", 15.0, -15.0),
                ("13", 25.0, 5.0),
                ("14", 25.0, -5.0),
            ],
            Some((35.0, 30.0)),
            &["+2", "-2", "13", "14"],
            S6,
        ),
        sym(
            "psu3",
            "G",
            "power supply",
            &[("L1", -5.0, 10.0), ("L2", 0.0, 10.0), ("L3", 5.0, 10.0), ("PE", 10.0, 10.0), ("+", 0.0, -5.0), ("-", 5.0, -5.0)],
            Some((20.0, 15.0)),
            &[],
            S6,
        ),
        sym("coil_on_delay", "K", "timer", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("coil_off_delay", "K", "timer", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("no_on_delay", "K", "on-delay", &LATE_NO, Some((3.0, 10.0)), &[], S6),
        sym("nc_on_delay", "K", "on-delay", &LATE_NC, Some((5.0, 10.0)), &[], S6),
        sym("no_off_delay", "K", "off-delay", &LATE_NO, Some((3.0, 10.0)), &[], S6),
        sym("nc_off_delay", "K", "off-delay", &LATE_NC, Some((5.0, 10.0)), &[], S6),
        sym("co_on_delay", "K", "on-delay", &LATE_CO, Some((5.0, 10.0)), &[], S6),
        sym("co_off_delay", "K", "off-delay", &LATE_CO, Some((5.0, 10.0)), &[], S6),
        sym("coil_pulse", "K", "timer", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("coil_latching", "K", "latching", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("coil_ac", "K", "ac", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("coil_set", "K", "latching", &COIL, Some((5.0, 10.0)), &[], S6),
        sym("coil_reset", "K", "latching", &RESET, Some((5.0, 10.0)), &[], S6),
    ]);
    // Stage 2.
    v.extend([
        sym("prox3", "B", "proximity", &[("1", -5.0, 5.0), ("3", -5.0, -5.0), ("4", 5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("floatno", "B", "float", &NO, Some((4.75, 10.0)), &[], S2),
        sym("floatnc", "B", "float", &NC, Some((5.75, 10.0)), &[], S2),
        sym("rollerno", "B", "roller", &NO, Some((4.6, 10.0)), &[], S2),
        sym("rollernc", "B", "roller", &NC, Some((5.6, 10.0)), &[], S2),
        sym("interlocknc", "B", "interlock", &NC, Some((8.5, 10.0)), &[], S2),
        sym("interlockno", "B", "interlock", &NO, Some((6.5, 10.0)), &[], S2),
        sym("valve", "MB", "valve", &[("A1", 0.0, 5.0), ("A2", 0.0, -5.0)], Some((8.5, 10.0)), &[], S2),
        sym("valve2", "MB", "valve", &[("A1", -5.0, 5.0), ("A2", -5.0, -5.0), ("B1", 5.0, 5.0), ("B2", 5.0, -5.0)], Some((16.0, 10.0)), &[], S2),
        sym("tc", "B", "thermocouple", &[("+", -5.0, 5.0), ("-", 5.0, 5.0)], Some((10.5, 7.75)), &[], S2),
        sym("pressureno", "B", "pressure", &NO, Some((6.5, 10.0)), &[], S2),
        sym("pressurenc", "B", "pressure", &NC, Some((8.5, 10.0)), &[], S2),
        sym("flowno", "B", "flow", &NO, Some((6.5, 10.0)), &[], S2),
        sym("flownc", "B", "flow", &NC, Some((8.5, 10.0)), &[], S2),
        sym("photo3", "B", "photoelectric", &[("1", -5.0, 5.0), ("3", -5.0, -5.0), ("4", 5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("pressuretx", "B", "pressure", &[("+", -5.0, 5.0), ("-", -5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("flowtx", "B", "flow", &[("+", -5.0, 5.0), ("-", -5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("leveltx", "B", "level", &[("+", -5.0, 5.0), ("-", -5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("gastx", "B", "gas", &[("+", -5.0, 5.0), ("-", -5.0, -5.0), ("S", 5.0, -5.0)], Some((20.0, 10.0)), &[], S2),
        sym("rtd3", "B", "resistance", &[("1", -5.0, 5.0), ("2", 0.0, 5.0), ("3", 5.0, 5.0)], Some((10.332, 9.2)), &[], S2),
        sym("heater", "E", "heater", &[("1", 0.0, 5.0), ("2", 0.0, -5.0)], Some((2.5, 10.0)), &[], S2),
    ]);
    // Stage 3a: pin i at x = 5(i−1); sockets at y 5, plugs at y −5, bulkheads at y 0.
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
    // Stage 3b.
    let supply = [("L+", -10.0, 25.0), ("M", 10.0, 25.0)];
    v.push(sym("plccpu", "A", "plc", &supply, None, &[], 0x400));
    v.push(sym(
        "plcps",
        "A",
        "plc",
        &[("L", -20.0, 25.0), ("N", 0.0, 25.0), ("PE", 20.0, 25.0), ("L+", -10.0, -25.0), ("M", 10.0, -25.0)],
        None,
        &[],
        0x400,
    ));
    for k in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd", "plciol"] {
        v.push(sym(k, "A", "plc", &supply, None, &["L+", "M"], 0x400));
    }
    v
}

/// The PLC slot and channel starters, which [`catalogue`] does not list.
pub(crate) const PLC_SLOT_STARTERS: &[&str] = &["plcim", "plcpm", "plccm", "chdi", "chdq", "chai", "chao", "chrtd", "chtc", "chiol", "chterm"];

/// The basic starters with their definition IDs and prefixes.
const OLD: [(&str, u128, &str); 23] = [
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
    ("lamp", 12, "P"),
    ("motor3", 13, "M"),
    ("motor1", 14, "M"),
    ("motordc", 23, "M"),
    ("trafo", 15, "T"),
    ("terminal_block", 16, "X"),
    ("di", 17, "A"),
    ("do", 18, "A"),
    ("continuation", 20, ""),
    ("continuation_filled", 22, ""),
    ("continuation_hexagon", 24, ""),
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
// The catalogue

/// The basic starters keep their definition IDs and prefixes; IDs are never reused.
#[test]
fn the_21_old_starters_keep_their_ids_and_prefixes() {
    for (key, n, prefix) in OLD {
        let s = symbols::catalogue::by_key(key).unwrap_or_else(|| panic!("{key} missing"));
        assert_eq!(s.id.0, DEF_BASE + n, "{key}: definition ID unchanged");
        assert_eq!(s.prefix(), prefix, "{key}: built-in prefix unchanged");
    }
}

/// Whether `key` is one of the symbols numbered from 0x680 on.
fn is_of_the_iso_set(key: &str) -> bool {
    symbols::catalogue::by_key(key).is_some_and(|s| s.id.0 - DEF_BASE >= 0x680)
}

/// Every key of [`catalogue`] is in the catalogue with its prefix, points in order, positions on
/// the 5 mm grid, box, ID block, unique ID and content hash = its origin's.
#[test]
fn every_new_symbol_is_in_the_catalogue_with_its_prefix_grid_and_hash() {
    let cat = catalogue();
    assert_eq!(cat.len(), 113, "the test table");
    let mut h = H::new(0x7034_0001);
    for e in &cat {
        let s = symbols::catalogue::by_key(&e.key).unwrap_or_else(|| panic!("{} is not in the catalogue", e.key));
        assert_eq!(s.prefix(), e.prefix, "{}: prefix", e.key);
        assert!(s.name.to_lowercase().contains(e.word), "{}: name {:?} should contain {:?}", e.key, s.name, e.word);
        let d = s.iso_definition().unwrap_or_else(|err| panic!("{}: {err}", e.key));
        // Points: keys in definition order at their listed positions, on the grid.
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
        // ID block.
        let n = s.id.0.checked_sub(DEF_BASE).unwrap_or_else(|| panic!("{}: ID below the library base", e.key));
        assert!((e.block..e.block + 0x100).contains(&n), "{}: def_id({n:#x}) outside block {:#x}", e.key, e.block);
        // Box.
        if let Some((w, hh)) = e.bx {
            let (lo, hi) = symbols::graphics::bounds(d);
            let (gw, gh) = (hi.x - lo.x, hi.y - lo.y);
            assert!((gw - w).abs() < 0.05 && (gh - hh).abs() < 0.05, "{}: box {gw}×{gh}, design {w}×{hh}", e.key);
        }
        // Find Symbol's row: prefix and labels.
        let r = symbol_row(&mut h, &e.key);
        if s.is_size() {
            assert!(r.is_none(), "{}: a ready size is in no list", e.key);
            continue;
        }
        let r = r.unwrap_or_else(|| panic!("symbols does not list {}", e.key));
        assert_eq!(r["prefix"], json!(format!("-{}", e.prefix)), "{}: {r}", e.key);
        let want: Vec<&str> = e.points.iter().map(|p| p.0.as_str()).collect();
        assert_eq!(r["connection_points"], json!(want), "{}: labels", e.key);
    }
    // IDs unique across the whole catalogue; the count is the basic starters plus the others.
    let ids: BTreeSet<u128> = STARTERS.iter().map(|s| s.id.0).collect();
    assert_eq!(ids.len(), STARTERS.len(), "definition IDs unique");
    let keys: BTreeSet<&str> = STARTERS.iter().map(|s| s.key.word()).collect();
    assert_eq!(keys.len(), STARTERS.len(), "keys unique");
    // The 31 multi-level terminal block starters are checked with the terminal strips.
    let extra: Vec<&str> = STARTERS
        .iter()
        .map(|s| s.key)
        .filter(|k| {
            !OLD.iter().any(|o| o.0 == k.word())
                && !cat.iter().any(|e| e.key == k.word())
                && !ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(*k)
                && !PLC_SLOT_STARTERS.contains(&k.word())
        })
        // Connector pins and cable marks.
        .filter(|k| !matches!(k.word(), "pinpair" | "pins" | "pinp" | "twist" | "screen"))
        .map(|k| k.word())
        // The rest of the ISO set and the single-line symbols: `iso_set`, and a row each in `ecad-electrical`'s tests.
        .filter(|k| !is_of_the_iso_set(k))
        .collect();
    assert!(extra.is_empty(), "starter keys in no family or listed group: {extra:?}");
    assert_eq!(
        STARTERS.len(),
        OLD.len() + cat.len() + 31 + 3 + 2 + 55 + 29 + STARTERS.iter().filter(|s| PLC_SLOT_STARTERS.contains(&s.key.word())).count()
    );
}

/// Find Symbol finds by family word, prefix and alias.
#[test]
fn find_symbol_by_family_prefix_and_alias() {
    let mut h = H::new(0x7034_0002);
    let head = h.head();
    let prot = search_keys(&mut h, "protection");
    for k in ["rcbo2", "rcd", "fuse_terminal_block", "fusebank4", "fusebank6", "fusebank8", "fusebank10", "fusebank12"] {
        assert!(prot.contains(k), "protection finds {k}: {prot:?}");
    }
    let q = search_keys(&mut h, "-Q");
    for k in ["mcb1", "rcbo2", "rcd", "isolator", "mpcb3"] {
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
    for k in
        ["prox3", "floatno", "floatnc", "rollerno", "rollernc", "interlocknc", "interlockno", "tc", "pressureno", "flowtx", "photo3", "gastx", "rtd3"]
    {
        assert!(sensors.contains(k), "sensors finds {k}: {sensors:?}");
    }
    let act = search_keys(&mut h, "actuators");
    for k in ["valve", "valve2"] {
        assert!(act.contains(k), "actuators finds {k}: {act:?}");
    }
    let contacts = search_keys(&mut h, "contacts");
    for k in ["co", "swco", "power", "ssrout"] {
        assert!(contacts.contains(k), "contacts finds {k}: {contacts:?}");
    }
    for (alias, k) in [("change-over", "co"), ("spdt", "co"), ("rccb", "rcd"), ("profinet", "rj45"), ("io-link", "plciol"), ("sub-d", "dsub9s")] {
        assert!(search_keys(&mut h, alias).contains(k), "{alias} finds {k}");
    }
    // Searching never writes.
    assert_eq!(h.head(), head, "symbols records nothing");
}

// ---------------------------------------------------------------------------------------------
// Placing makes a device

/// Every key of [`catalogue`] placed with `place` makes a new device with the family's prefix and
/// the next number, the listed labels at the listed positions, no stored description, one
/// transaction, and one embedded definition found by origin; a second placement reuses it.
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
            // A CPU starts a node and is its first slot; the other PLC modules take the next slot of the node placed last.
            // None of them takes a number of its prefix.
            let in_a_node = e.key.starts_with("plc");
            assert_eq!(v["node"].is_string(), in_a_node, "{}", e.key);
            let starts_a_node = e.key == "plccpu";
            let n = next
                .entry(if starts_a_node {
                    "N"
                } else if in_a_node {
                    "slot"
                } else {
                    e.prefix
                })
                .or_insert(0);
            *n += 1;
            let n = *n;
            let want = match (starts_a_node, in_a_node) {
                (true, _) => format!("{}S00", tag(n, "N")),
                (_, true) => format!("{}S{n:02}", tag(next["N"], "N")),
                _ => tag(n, e.prefix),
            };
            assert_eq!(v["tag"], json!(want), "{} round {round}: {v}", e.key);
            assert_eq!(v["joined"], json!(false), "{}", e.key);
            let want: Vec<&str> = e.points.iter().map(|p| p.0.as_str()).collect();
            assert_eq!(labels_json(&v), want, "{}: labels in definition order", e.key);
            let c: DeviceId = id(&v, "device");
            // Nothing is stored, connector halves and pins included; the symbol's name is what is shown.
            assert_eq!(prop_json(&mut h, c, "description"), None, "{}: no description stored", e.key);
            let d = h.doc();
            assert_eq!(ecad_electrical::devices::tags::description(&d, c), name, "{}: shown by its symbol's name", e.key);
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

/// The embed is undone with the first placement and made again (once) on the next.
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
// Change-over contacts

/// `-K01` coil + `co` → 11/12/14; + `no` → 23/24; + `co` → 31/32/34, each one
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
    // Change-over positions: common on top, NC to the right below, NO below.
    let page = h.first_page();
    let v = join_json(&mut h, "co", (170.0, 150.0), k1).unwrap();
    assert_eq!(labels_json(&v), ["41", "42", "44"]);
    assert!(near(h.connection_point_pos(page, term(&v, "41")), Pt::new(170.0, 155.0)));
    assert!(near(h.connection_point_pos(page, term(&v, "42")), Pt::new(175.0, 145.0)));
    assert!(near(h.connection_point_pos(page, term(&v, "44")), Pt::new(170.0, 145.0)));
    docs.push(h.doc());
    for want in docs.iter().rev().skip(1) {
        h.cmdline("u");
        assert_eq!(model_parts(&h.doc()), model_parts(want), "u takes back one contact");
    }
}

/// `-K01` after a `no` (13/14) gives a `co` 21/22/24; a manual change-over on `-S01` follows the same
/// rule; a `co` placed alone makes a new `-K` device with 11/12/14.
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

/// A ninth contact as a `co` is 91/92/94; a tenth is refused with `-K01 already has 9 contacts.` and
/// nothing is written.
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

/// SSR input + output is one `-K` device (A1, A2, 1, 2), a second output is refused; `power4` joins a
/// coil (1…8) once; heads are exclusive; field contacts take the next sequence digit; a PLC slot
/// takes `di` channels.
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

    // Exclusive heads: a second head on the same device is an additional main symbol.
    let q1: DeviceId = id(&place_json(&mut h, "rcbo2", (50.0, 50.0)), "device");
    for s in ["rcbo2", "rcd2"] {
        assert_eq!(h.run("place", json!({"symbol": s, "at": [100, 50], "device": q1.hex()})).unwrap()["additional"], true, "{s}");
    }
    let f1: DeviceId = id(&place_json(&mut h, "fusebank4", (200.0, 50.0)), "device");
    // A fault-signal contact on the bank is 13/14.
    assert_eq!(labels_json(&join_json(&mut h, "no", (300.0, 50.0), f1).unwrap()), ["13", "14"]);

    // Limit switch with NO and NC: one device, sequence digits.
    let b = place_json(&mut h, "rollerno", (50.0, 250.0));
    assert_eq!(b["tag"], json!("-B01"));
    assert_eq!(labels_json(&b), ["13", "14"]);
    let b1: DeviceId = id(&b, "device");
    assert_eq!(labels_json(&join_json(&mut h, "rollernc", (80.0, 250.0), b1).unwrap()), ["21", "22"]);
    assert_eq!(labels_json(&join_json(&mut h, "interlocknc", (110.0, 250.0), b1).unwrap()), ["31", "32"]);

    // A DI slot takes two channels.
    let a = place_json(&mut h, "plcdi", (250.0, 250.0));
    assert_eq!(a["tag"], json!("-A01"));
    let a1: DeviceId = id(&a, "device");
    // Channels are labelled with pins.
    assert_eq!(labels_json(&join_json(&mut h, "di", (240.0, 200.0), a1).unwrap()), ["1"]);
    assert_eq!(labels_json(&join_json(&mut h, "di", (260.0, 200.0), a1).unwrap()), ["2"]);
    assert_eq!(device_labels(&h.doc(), a1), set(&["L+", "M", "1", "2"]));
}

// ---------------------------------------------------------------------------------------------
// Nets

/// A fuse bank fed at `L+` with loads on outputs 1 and 2 gives three nets; the fuses break them.
#[test]
fn fuse_bank_breaks_the_net_per_fuse() {
    let mut h = H::new(0x7034_0009);
    let v = place_json(&mut h, "fusebank8", (100.0, 150.0));
    // L+ (95,170), outputs 1 (100,135) and 2 (105,135).
    h.wire_pp(&[(95.0, 200.0), (95.0, 170.0)]).unwrap();
    h.wire_pp(&[(100.0, 135.0), (100.0, 100.0)]).unwrap();
    h.wire_pp(&[(105.0, 135.0), (105.0, 90.0)]).unwrap();
    let d = h.doc();
    let (lp, o1, o2) = (term(&v, "L+"), term(&v, "1"), term(&v, "2"));
    for t in [lp, o1, o2] {
        assert!(d.has_ends(t), "a wire lands on {t:?}");
    }
    let (a, b, c) = (net_of(&d, lp), net_of(&d, o1), net_of(&d, o2));
    assert!(a.is_some() && b.is_some() && c.is_some());
    assert!(a != b && b != c && a != c, "supply, output 1 and output 2 are three nets: {a:?} {b:?} {c:?}");
}

/// A fuse terminal is two points, so the nets on either side differ.
#[test]
fn fuse_terminal_block_breaks_the_net() {
    let mut h = H::new(0x7034_000a);
    let v = place_json(&mut h, "fuse_terminal_block", (100.0, 150.0));
    assert_eq!(v["tag"], json!("-F01"));
    h.wire_pp(&[(100.0, 200.0), (100.0, 155.0)]).unwrap();
    h.wire_pp(&[(100.0, 145.0), (100.0, 100.0)]).unwrap();
    let d = h.doc();
    let (a, b) = (term(&v, "1"), term(&v, "2"));
    assert!(d.has_ends(a) && d.has_ends(b));
    assert_ne!(net_of(&d, a), net_of(&d, b), "the fuse terminal breaks the net");
    // And it is not a strip position: no strip appears for it.
    let plan = h.run("stripplan", json!({})).unwrap();
    assert!(plan["strips"].as_array().is_none_or(|s| s.is_empty()), "{plan}");
}

/// A bulkhead pin is one point; wires from above and below are one net.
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
// Ratings

/// `rating` on any device; `rating.<n>` only on a fuse bank's fuse outputs. A protective device's or a load's rating is read into its typed fields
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
// Quiet spare points

/// An unwired connector pin, a fuse bank's `M` and outputs and a slot's supply points are not flagged
/// `Unconnected`; a fuse bank's `L+`, a CPU's and a power slot's points and every non-quiet point
/// still are.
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
// BOM rows

/// One BOM row entry per device; contacts, `power4` and `ssrout` add none;
/// no new column; the rating is not in the BOM.
#[test]
fn bom_one_row_per_device() {
    let mut h = fixture_all(0x7034_000e);
    buy_all(&mut h);
    let d = h.doc();
    // A PLC node is not bought: its slots are.
    let bought =
        |id: DeviceId, c: &ecad_model::Device| c.tag().is_some_and(|t| !t.is_empty()) && ecad_electrical::plc::edit::node_of(&d, id).is_none();
    let devices: BTreeSet<DeviceId> = d.devices().iter().filter(|(id, c)| bought(**id, c)).map(|(id, _)| *id).collect();
    let bom = h.run("bom", json!({"limit": 5000})).unwrap();
    let rows = bom["rows"].as_array().unwrap().clone();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    // The BOM's columns, its CSV's `function`, `unit`, `pack_size`, `consumable` and lengths and the rows' `row` and `entries` among them.
    let allowed = [
        "item",
        "flags",
        "row",
        "location",
        "function",
        "qty",
        "order",
        "unit",
        "pack_size",
        "tags",
        "description",
        "manufacturer",
        "manufacturer_part_no",
        "devices",
        "accessory",
        "strip",
        "entries",
        "consumable",
        "stock_length",
        "cut_lengths",
    ];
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
/// thermocouple, heater, connector halves, bulkheads, a DI slot with two channels, a CPU.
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
// Save and reopen

/// Every device, label, rating and embedded definition is unchanged after save, close and reopen at
/// a path with spaces and `ä`; opening adds no transaction.
#[test]
fn save_and_reopen_keeps_everything() {
    let dir = tmp_dir("l");
    let mut h = fixture_all(0x7034_000f);
    let before = h.doc();
    let head = h.head();
    let bom = h.run("bom", json!({"limit": 5000})).unwrap();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("Bibliothek -K01 (Rev A).ecadproj").display().to_string();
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
// Prefixes

/// The keys of [`catalogue`] list their built-in prefixes in Tag Settings, and a project's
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
// Hostile input

/// Unknown keys, oversized or control-character ratings, `rating.<n>` with a huge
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
    for s in STARTERS.iter() {
        assert!(s.iso_definition().is_ok(), "{} builds", s.key);
    }
}

// ---------------------------------------------------------------------------------------------
// The basic starters are unchanged

/// No content hash of an existing starter changes unless its definition does. The pinned hashes
/// cover each starter's declared `device_type` in its definition, and `di` and `do` carry their
/// PLC type and channels.
#[test]
fn old_starters_keep_their_content_hash() {
    const PINNED: &[(&str, &str)] = &[
        ("coil", "681a2b9380f45a3408dc673889647a02574ea3e0fa9e1325bcabbfcffa074abe"),
        ("no", "c9f116f1840b6a226401284b3b1cc5861751eb6ef7b695388c5d20eb7a5cab14"),
        ("nc", "c489f5378abab93c3d380009936e7e226ee9d8dbe0fda88af5e2a94773bb84b6"),
        ("power3", "470942847bc5177090e8f0bb743b3d9d2e5c0470efc9b1916fd5e13a80d34b33"),
        ("mcb1", "6b334244026f0cbe2b42ee454830ae703d745c746331c8ee7dce6ee17f11c0a4"),
        ("mcb2", "5ecb7e96d64bf2a15caa50affe2e1a4dbb8ae1ef785f8826eda63cb4af372429"),
        ("fuse", "707278eac282814d1890f6eaaeb39066f1a632398168343c25ab19960b8802eb"),
        ("psu", "a4892822abe7dc48af87d8dbeb1d6ba36f2de753a6165532d85d25d35ffcc817"),
        ("pbno", "a19fb480afcf21e95437f39d5db1b4483802ef46188d56c92e4009868ceeb28b"),
        ("pbnc", "3f2612439e6bcb99dce1d6e3eb1eb2143f8bada897ed8b8411ef38f1f682a4da"),
        ("sel", "3a7f9c6348e0d01c569a8eb2c3e7250de17ecaf0a48569e8fbb0bc0e03895145"),
        ("lamp", "6ab791bbb9f284108c4a51f34e3ddeebe679afd29509e121d57fa2208a14da31"),
        ("motor3", "9a25ffbd2709895e1eba9b1537b0232225c5d99cfc929ada96897cd1643dd16b"),
        ("motor1", "cfeefe7bc01ceb5b5ae55be14a27140453b335f697af1e580bdeca0913ca5dd2"),
        ("motordc", "f15fbbf6ff109370bd0359d6adca370e05f0ce028814e93c53fe52f01a2cdb89"),
        ("trafo", "bc6f0ef26c18ee2e22946a38f98a9993905fc063665dd2dd5523c34a92cb5617"),
        ("terminal_block", "6221936a737f2eb2e90eef4970c939b7a389fe1d81f969fc0353c57178067d8e"),
        ("terminal_block_pe", "e7f61dddc0138b367ab1f4b614403994c9cb5e770a8cf21e2d364d181c27ac05"),
        ("di", "182d8b933e07e2e673e1e537cd76e15b601cfc6154f2d2a2d1510363b4590539"),
        ("do", "91a035785d36de6713a2f83ed3ea3b8b74451df61c5bd56d53d3a31d92cd08fb"),
        ("continuation", "12effdd99dc4889b8f1d65a14743fd75e6ca80a5269e586297df9c647c723be5"),
        ("continuation_filled", "9ed210d4b6b489989b28b09a9276b0109f1645c4e6c3d273c719be288a15ffa4"),
        ("continuation_hexagon", "483ee3d97420ea170be75d8ca50c5c1414b4342158f7fce34a2e604f347303e4"),
    ];
    assert_eq!(PINNED.len(), OLD.len(), "pin every old starter");
    for (key, want) in PINNED {
        let s = symbols::catalogue::by_key(key).unwrap();
        let o = s.iso_definition().unwrap().origin.clone().unwrap();
        assert_eq!(o.content_hash.hex(), *want, "{key}");
    }
}

/// A symbol's type is one of the known words: another word is refused and the reply lists them;
/// a copy of a built-in takes its starter's type when it is made, and a given type stays.
#[test]
fn a_symbols_type_is_a_known_word_and_a_copy_takes_its_starters() {
    let mut h = new_h();
    let content = |name: &str, key: &str, family: Option<&str>| {
        let mut d = json!({"prefix": "K"});
        if let Some(f) = family {
            d["family"] = json!(f);
        }
        json!({
            "name": name, "key": key,
            "graphics": [{"kind": "line", "a": [-5, 0], "b": [5, 0]}],
            "points": [{"key": "1", "label": null, "at": [-5, 0]}, {"key": "2", "label": null, "at": [5, 0]}],
            "slots": [{"text": "tag", "at": [0, 4]}],
            "defaults": d,
        })
    };
    let refused = h.run("symbolnew", content("Odd", "odd1", Some("gadgets"))).unwrap_err();
    for f in SymbolFamily::ALL {
        assert!(refused.contains(f.word()), "the refusal lists {}: {refused}", f.word());
    }
    let no = STARTERS.iter().find(|s| s.group == SymbolFamily::Contacts).expect("a contact starter");
    let mut copy = content("My contact", "mycontact", None);
    copy["from"] = json!(no.id.hex());
    h.run("symbolnew", copy).unwrap();
    let mut own = content("My sensor", "mysensor", Some("sensors"));
    own["from"] = json!(no.id.hex());
    h.run("symbolnew", own).unwrap();
    h.run("symbolnew", content("Plain", "plain1", None)).unwrap();
    let families = h.cfg(|p| {
        p.ledger
            .document()
            .definitions()
            .values()
            .filter_map(|d| d.origin.as_ref().map(|_| (d.name.to_string(), d.defaults.family)))
            .collect::<BTreeMap<_, _>>()
    });
    assert_eq!(families.get("My contact"), Some(&Some(SymbolFamily::Contacts)));
    assert_eq!(families.get("My sensor"), Some(&Some(SymbolFamily::Sensors)));
    assert_eq!(families.get("Plain"), Some(&None));
}

/// Every device given a part number of its own (a connector by the halves drawn), so each has its BOM row (a device with no
/// part has none). A PLC node takes no part: its slots have theirs.
fn buy_all(h: &mut H) {
    for c in h.doc().devices().keys().copied().collect::<Vec<_>>() {
        if ecad_electrical::plc::edit::node_of(&h.doc(), c).is_some() {
            continue;
        }
        if !ecad_electrical::connectors::connector_of(&h.doc(), c).is_some_and(|x| x.mating) {
            h.run("partset", json!({"device": c.hex(), "manufacturer_part_no": format!("PN-{}", c.hex())})).unwrap();
        } else {
            use ecad_electrical::{connectors::half_goto, symbols::Side};
            let drawn = [("s", Side::Socket), ("p", Side::Plug)].into_iter().filter(|(_, side)| half_goto(&h.doc(), c, *side).is_some());
            for half in drawn.map(|(k, _)| k).collect::<Vec<_>>() {
                h.run(
                    "setprop",
                    json!({"device": c.hex(), "key": format!("half.{half}.manufacturer_part_no"), "value": format!("PN-{half}-{}", c.hex())}),
                )
                .unwrap();
            }
        }
    }
}

/// A symbol's own type is where it is listed, whatever built-in it was copied from; every type of the list can be said, and
/// one that says none is with its built-in.
#[test]
fn a_symbol_is_listed_under_the_type_it_says() {
    use crate::symbols::builder::float;
    let mut h = new_h();
    let kind = |h: &mut H, key: &str| {
        let d = h.doc();
        ecad_electrical::symbols::groups::family_of(ecad_electrical::symbols::project::project_by_key(&d, key).unwrap().def)
    };
    let coil = symbols::catalogue::by_key("coil").unwrap().id.hex();
    h.run("symbolnew", float(json!({"from": coil, "key": "plain"}))).unwrap();
    assert_eq!(kind(&mut h, "plain"), SymbolFamily::Actuators, "the built-in's");
    // A reference arrow has its two points, its tail at the origin.
    let points = |word: &str| {
        let up = if word == "references" { 0 } else { 5 };
        json!([{"key": "1", "label": "BN", "at": [0, up]}, {"key": "2", "label": "BU", "at": [0, -5]}])
    };
    for word in <SymbolFamily as Word>::WORDS {
        let key = format!("as_{word}");
        h.run("symbolnew", float(json!({"from": coil, "key": key, "defaults": {"prefix": "K", "family": word}, "points": points(word)}))).unwrap();
        assert_eq!(kind(&mut h, &key).word(), *word);
    }
    let e = h.run("symbolnew", float(json!({"from": coil, "key": "old", "defaults": {"prefix": "K", "family": "basic"}}))).unwrap_err();
    assert!(e.contains("supplies") && e.contains("references"), "it names them: {e}");
}
