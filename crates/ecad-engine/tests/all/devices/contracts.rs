//! Devices, tags and starter symbols, from outside, through the
//! commands' JSON and interactive forms.

use crate::common;

use common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;
use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_electrical::symbols::{self};
use ecad_model::{ConnectionPointId, DeviceId, ItemId, Op, PageId, Subject};
use serde_json::{Value, json};

const SEED: u64 = 18;

fn new_h() -> H {
    let mut h = H::new(SEED);
    h.s.viewport_px = (1280.0, 800.0);
    h
}

fn place(h: &mut H, symbol: &str, at: [f64; 2]) -> Value {
    h.run("place", json!({"symbol": symbol, "at": at})).unwrap()
}

fn join(h: &mut H, symbol: &str, device: DeviceId, at: [f64; 2]) -> Value {
    h.run("place", json!({"symbol": symbol, "at": at, "device": device.hex()})).unwrap()
}

fn labels(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect()
}

fn tag(h: &mut H, c: DeviceId) -> String {
    h.p(|p| ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))
}

/// The derived tag texts drawn on `page` (as the projection draws them).
fn tag_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.p(|p| {
        ecad_engine::devices::draw::texts_on_page(p.ledger.document(), page).into_iter().filter(|t| t.of == TextOf::Tag).map(|t| t.value).collect()
    })
}

fn new_page(h: &mut H, title: &str) -> PageId {
    id(&h.run("newpage", json!({"title": title})).unwrap(), "page")
}

fn last_ops(h: &mut H) -> Vec<Op> {
    h.p(|p| p.ledger.log().last().unwrap().ops.clone())
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn typed(h: &mut H, text: &str) {
    if text.is_empty() {
        h.s.input(Input::Enter).unwrap();
    } else {
        h.s.cmdline(text).unwrap();
    }
    h.check();
}

/// Fixture B: `-K01`'s coil on page 1, its NO and NC contacts on page 2.
struct K1 {
    h: H,
    p1: PageId,
    p2: PageId,
    k1: DeviceId,
    no: Value,
    nc: Value,
}

fn k1() -> K1 {
    let mut h = new_h();
    let p1 = h.first_page();
    let coil = place(&mut h, "coil", [0.0, 0.0]);
    let k1: DeviceId = id(&coil, "device");
    let p2 = new_page(&mut h, "Control");
    let no = join(&mut h, "no", k1, [0.0, 0.0]);
    let nc = join(&mut h, "nc", k1, [50.0, 0.0]);
    K1 { h, p1, p2, k1, no, nc }
}

// ---------------------------------------------------------------- A

#[test]
fn a_every_starter_symbol_gets_its_prefix_and_the_next_number() {
    let mut h = new_h();
    let want = [
        ("coil", "-K01"),
        ("no", "-K02"),
        ("nc", "-K03"),
        ("power3", "-K04"),
        ("mcb1", "-Q01"),
        ("mcb2", "-Q02"),
        ("fuse", "-F01"),
        ("psu", "-G01"),
        ("pbno", "-S01"),
        ("pbnc", "-S02"),
        ("sel", "-S03"),
        ("lamp", "-P01"),
        ("motor3", "-M01"),
        ("motor1", "-M02"),
        ("motordc", "-M03"),
        ("trafo", "-T01"),
        ("terminal_block", "-X01"),
        ("terminal_block_pe", "-X02"),
        ("di", "-A01"),
        ("do", "-A02"),
    ];
    // Every starter of the catalogue's first block but the tagless continuation; the other blocks are covered by
    // `library_contracts`.
    assert_eq!(
        want.len(),
        STARTERS
            .iter()
            .filter(|s| s.kind != ecad_electrical::symbols::Kind::Tagless
                && (s.id.0 >> 8) & 0xff == 0
                // Level starters join strips as positions (`levels_contracts`).
                && !ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(s.key))
            .count()
    );
    for (i, (key, t)) in want.iter().enumerate() {
        let x = 60.0 * (i % 6) as f64;
        let y = -60.0 * (i / 6) as f64;
        let r = place(&mut h, key, [x, y]);
        assert_eq!(r["tag"], json!(t), "{key}");
        assert_eq!(r["joined"], json!(false));
        let s = symbols::catalogue::by_key(key).unwrap();
        // A channel's labels are pins (1…), not its definition's names.
        if ecad_electrical::plc::channels::cell_type(s).is_some() {
            assert_eq!(labels(&r), ["1"], "{key}: its first pin");
        } else if s.iso_definition().is_ok_and(|d| d.connection_points.iter().all(|p| p.key.edge().is_some())) {
            // A terminal offers a point on each side of its circle (north, east, south, west), each with its one name.
            let names: Vec<String> = s.iso_labels().into_iter().flat_map(|l| std::iter::repeat_n(l, 4)).collect();
            assert_eq!(labels(&r), names, "{key}: the definition's terminal names");
        } else {
            assert_eq!(labels(&r), s.iso_labels(), "{key}: the definition's terminal names");
        }
    }
    // Each definition is embedded once, with its origin; a second coil reuses it.
    let r = place(&mut h, "coil", [400.0, 0.0]);
    assert_eq!(r["tag"], json!("-K05"));
    let doc = h.doc();
    let devices: Vec<_> = STARTERS
        .iter()
        .filter(|s| {
            s.kind != symbols::Kind::Tagless
                && (s.id.0 >> 8) & 0xff == 0
                && !ecad_electrical::terminal_strips::terminal_blocks::is_level_starter(s.key)
        })
        .collect();
    assert_eq!(doc.definitions().len(), devices.len());
    for s in devices.iter().copied() {
        let d = symbols::catalogue::embedded(&doc, s).unwrap();
        let o = doc.definitions()[&d].origin.clone().unwrap();
        let version = s.iso_definition().unwrap().origin.as_ref().unwrap().library_seq;
        assert_eq!((o.library, o.definition, o.library_seq), (symbols::STARTER_LIBRARY, s.id, version));
    }
    assert!(!last_ops(&mut h).iter().any(|o| matches!(o, Op::EmbedDefinition { .. })));
    // Every symbol shows its tag beside it.
    let page = h.first_page();
    assert_eq!(tag_texts(&mut h, page).len(), devices.len() + 1);
}

// ---------------------------------------------------------------- B, C

#[test]
fn a_coil_and_two_contacts_on_two_pages_are_one_device() {
    let mut f = k1();
    assert_eq!((labels(&f.no), labels(&f.nc)), (vec!["13".to_string(), "14".into()], vec!["21".to_string(), "22".into()]));
    assert_eq!((f.no["joined"].clone(), f.nc["joined"].clone()), (json!(true), json!(true)));
    assert_eq!(f.no["tag"], json!("-K01"));
    assert_eq!(f.nc["pages"], json!([1, 2]));
    let label = f.h.p(|p| p.ledger.log().last().unwrap().label.clone());
    assert_eq!(label, "Add symbol to -K01");
    // The drawing shows -K01 beside all three.
    assert_eq!(tag_texts(&mut f.h, f.p1), ["-K01"]);
    assert_eq!(tag_texts(&mut f.h, f.p2), ["-K01", "-K01"]);
    let d = f.h.run("devices", json!({})).unwrap();
    let reps = d["devices"][0]["representations"].as_array().unwrap().clone();
    assert_eq!(reps.len(), 3);
    assert_eq!(reps.iter().map(|r| r["page_number"].clone()).collect::<Vec<_>>(), [json!(1), json!(2), json!(2)]);
    f.h.check();
}

#[test]
fn renaming_the_tag_updates_every_symbol_in_one_undoable_transaction() {
    let mut f = k1();
    let r = f.h.run("setprop", json!({"device": f.k1.hex(), "key": "tag", "value": "k5"})).unwrap();
    assert_eq!(r["value"], json!("-K05"));
    let ops = last_ops(&mut f.h);
    // Typing a tag fixes it, in the same transaction.
    assert!(
        matches!(ops.as_slice(), [Op::ModifyDevice { before, after, .. }] if before.tag() == Some("-K01") && after.tag() == Some("-K05") && after.is_fixed()),
        "{ops:?}"
    );
    assert_eq!(f.h.p(|p| p.ledger.log().last().unwrap().label.clone()), "Set tag: -K05");
    assert_eq!(tag_texts(&mut f.h, f.p2), ["-K05", "-K05"]);
    f.h.activate(f.p1);
    assert_eq!(tag_texts(&mut f.h, f.p1), ["-K05"]);
    f.h.run("u", Value::Null).unwrap();
    assert_eq!(tag(&mut f.h, f.k1), "-K01");
    f.h.check();
}

/// A taken tag comes back from the typed call as its kind, with what is taken, by what, and the
/// next free tag: a caller acts on the variant, never on the words.
#[test]
fn a_taken_tag_is_a_typed_refusal_with_its_ways_forward() {
    use ecad_electrical::CmdError;
    use ecad_electrical::properties::commands::{Setprop, SetpropParams};
    let mut f = k1();
    f.h.activate(f.p1);
    let k2: DeviceId = id(&place(&mut f.h, "coil", [60.0, 0.0]), "device");
    let head = f.h.head();
    let e = ecad_engine::commands::call::<Setprop>(&mut f.h.s, SetpropParams::device(k2, "tag", Some("-K01".into()))).unwrap_err();
    let CmdError::TagTaken(t) = &e else { panic!("not a taken tag: {e:?}") };
    assert_eq!((t.tag.as_str(), t.noun, t.holder_noun, t.next.as_deref()), ("-K01", "device", "device", Some("-K03")));
    assert!(t.same_kind() && t.holder.starts_with("-K01 (Contactor / relay coil, page 1"), "{t:?}");
    assert_eq!(e.to_string(), format!("{t}"), "the words are the variant's");
    assert_eq!(f.h.head(), head, "nothing written");
    assert_eq!(ecad_engine::commands::take_refusal(&mut f.h.s), None, "the call took it");
}

/// A refusal never outlives the next command: a refused command followed by one that succeeds
/// (a generic command, then a session command) leaves nothing for a caller to read.
#[test]
fn a_refusal_is_cleared_by_the_next_command() {
    use ecad_engine::commands::take_refusal;
    let mut f = k1();
    f.h.activate(f.p1);
    let k2: DeviceId = id(&place(&mut f.h, "coil", [60.0, 0.0]), "device");
    let refuse = |f: &mut K1| f.h.run("setprop", json!({"device": k2.hex(), "key": "tag", "value": "-K01"})).unwrap_err();
    refuse(&mut f);
    assert!(matches!(take_refusal(&mut f.h.s), Some(ecad_electrical::CmdError::TagTaken(_))), "kept as its type");
    refuse(&mut f);
    f.h.run("setprop", json!({"device": k2.hex(), "key": "description", "value": "Pump"})).unwrap();
    assert_eq!(take_refusal(&mut f.h.s), None, "a generic command that succeeds clears it");
    refuse(&mut f);
    f.h.run("openpage", json!({"page": f.p1.hex()})).unwrap();
    assert_eq!(take_refusal(&mut f.h.s), None, "a session command that succeeds clears it");
}

// ---------------------------------------------------------------- D (duplicates: never a dead end)

#[test]
fn a_duplicate_tag_names_the_device_and_offers_the_ways_forward() {
    let mut f = k1();
    f.h.activate(f.p1);
    let k2: DeviceId = id(&place(&mut f.h, "coil", [60.0, 0.0]), "device");
    assert_eq!(tag(&mut f.h, k2), "-K02");
    let head = f.h.head();
    for typed in ["-K1", "K01", "k001"] {
        let e = f.h.run("setprop", json!({"device": k2.hex(), "key": "tag", "value": typed})).unwrap_err();
        // All three ways, Swap first.
        assert!(e.contains("-K01 is used by -K01 (Contactor / relay coil, page 1"), "{e}");
        assert!(e.contains("\"swap\"") && e.contains("\"merge\"") && e.contains("\"next\" (use -K03)"), "{e}");
    }
    assert_eq!(f.h.head(), head, "nothing written");
    // Any letters are accepted (IEC is the default, never the law).
    for (typed, stored) in [("sr1", "-SR01"), ("TB01", "-TB01"), ("N01", "-N01"), ("-K1A", "-K1A")] {
        f.h.run("setprop", json!({"device": k2.hex(), "key": "tag", "value": typed})).unwrap();
        assert_eq!(tag(&mut f.h, k2), stored);
    }
    // The search lists devices by tag.
    let s = f.h.run("symbols", json!({"query": "-k"})).unwrap();
    let tags: Vec<&str> = s["devices"].as_array().unwrap().iter().map(|d| d["tag"].as_str().unwrap()).collect();
    assert_eq!(tags, ["-K01", "-K1A"]);
    let q = f.h.run("symbols", json!({"query": "-Q"})).unwrap();
    let keys: Vec<&str> = q["symbols"].as_array().unwrap().iter().map(|d| d["key"].as_str().unwrap()).collect();
    assert_eq!(keys, ["mcb1", "rcbo2", "mpcb3", "mcb1n", "mccb", "isolator", "isolatorfuse", "rcd"]);
}

#[test]
fn placing_with_an_existing_tag_adds_the_symbol_to_that_device() {
    let mut f = k1();
    let r = f.h.run("place", json!({"symbol": "no", "at": [100, 0], "tag": "K1"})).unwrap();
    assert_eq!((r["joined"].clone(), r["device"].clone()), (json!(true), json!(f.k1.hex())));
    assert_eq!(labels(&r), ["33", "34"]);
    f.h.check();
}

#[test]
fn merging_a_renamed_device_moves_its_symbols_connection_points_and_wires() {
    let mut f = k1();
    // A NO contact placed as its own device (-K02) on page 2, wired at its 13.
    let k2v = place(&mut f.h, "no", [100.0, 0.0]);
    let k2: DeviceId = id(&k2v, "device");
    assert_eq!(labels(&k2v), ["13", "14"]);
    let w: ecad_model::RouteId = id(&f.h.run("wire", json!({"points": [[100, 5], [140, 5]]})).unwrap(), "route");
    assert!(f.h.doc().routes()[&w].ends[0].point().is_some());
    let r = f.h.run("setprop", json!({"device": k2.hex(), "key": "tag", "value": "-K01", "merge": true})).unwrap();
    assert_eq!(r["merged"], json!(true));
    let doc = f.h.doc();
    assert!(!doc.devices().contains_key(&k2), "the merged device is gone");
    let reps = doc.representations_of(Subject::Device(f.k1)).count();
    assert_eq!(reps, 4);
    let t = doc.routes()[&w].ends[0].point().unwrap();
    assert_eq!(doc.connection_points()[&t].device().unwrap(), f.k1, "the wire stays attached, now to -K01");
    assert_eq!(doc.connection_points()[&t].label.as_deref(), Some("33"), "renumbered as when joining");
    assert!(f.h.p(|p| p.ledger.log().last().unwrap().label.clone()).starts_with("Merge into -K01"));
    f.h.check();
    // One undo brings -K02 back.
    f.h.run("u", Value::Null).unwrap();
    assert!(f.h.doc().devices().contains_key(&k2));
    f.h.check();
}

#[test]
fn next_number_is_the_highest_plus_one_and_deleted_tags_are_not_reused() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", [50.0, 0.0]), "device");
    h.run("ecaddelete", json!({"device": k2.hex()})).unwrap();
    assert_eq!(place(&mut h, "coil", [100.0, 0.0])["tag"], json!("-K03"));
    h.run("ecaddelete", json!({"device": k1.hex()})).unwrap();
    assert_eq!(place(&mut h, "coil", [150.0, 0.0])["tag"], json!("-K04"));
}

// ---------------------------------------------------------------- E

#[test]
fn save_and_reopen_keep_tags_devices_and_embedded_definitions() {
    let mut f = k1();
    f.h.run("partset", json!({"device": f.k1.hex(), "manufacturer": "Acme", "manufacturer_part_no": "P-1"})).unwrap();
    f.h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let dir = std::env::temp_dir().join(format!("ecad-018-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("devices.ecadproj").display().to_string();
    f.h.run("saveas", json!({"path": path})).unwrap();
    let live = f.h.doc();
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 77).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let doc = h2.doc();
    assert_eq!(doc, live, "tags, properties, the three symbols of -K01 and their labels");
    assert!(h2.p(|p| p.ledger.replay_matches().unwrap()));
    assert!(doc.definitions().values().all(|d| d.origin.is_some()));
    assert_eq!(doc.devices()[&f.k1].get("manufacturer").unwrap(), "Acme");
    h2.check();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The project reads its history for tag numbers once when it opens and then only what each change
/// adds, so the prompt's preview, which never reads the log, already knows a deleted tag after
/// reopening.
#[test]
fn a_reopened_project_previews_the_next_tag_from_its_history() {
    let mut h = new_h();
    place(&mut h, "coil", [0.0, 0.0]);
    let k2: DeviceId = id(&place(&mut h, "coil", [50.0, 0.0]), "device");
    h.run("ecaddelete", json!({"device": k2.hex()})).unwrap();
    let coil = symbols::catalogue::by_key("coil").unwrap();
    assert_eq!(h.p(|p| ecad_engine::devices::draw::next_tag_preview(p, coil)).as_deref(), Some("-K03"));
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let dir = std::env::temp_dir().join(format!("ecad-018-s2-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("tags.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 77).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.p(|p| ecad_engine::devices::draw::next_tag_preview(p, coil)).as_deref(), Some("-K03"), "-K02 was used once");
    // The preview uses nothing up.
    assert_eq!(h2.p(|p| ecad_engine::devices::draw::next_tag_preview(p, coil)).as_deref(), Some("-K03"));
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A symbol that is linked to none of its device's connection points (a hand-edited file) is
/// refused before merging, with words that say what to do, not with a model invariant.
#[test]
fn merging_a_device_whose_symbol_shows_no_connection_points_is_refused_clearly() {
    let mut f = k1();
    let k2: DeviceId = id(&place(&mut f.h, "no", [100.0, 0.0]), "device");
    let mut doc = f.h.doc();
    let (rid, _) = doc.representations_of(Subject::Device(k2)).next().unwrap();
    doc.edit_parts(|parts| {
        parts.representations.get_mut(&rid).unwrap().connection_points.clear();
    });
    let ts: Vec<ConnectionPointId> = doc.connection_points_of(k2).map(|(t, _)| t).collect();
    doc.edit_parts(|parts| {
        for t in ts {
            parts.connection_points.get_mut(&t).unwrap().key = Some(ecad_model::PointKey::Def(format!("old-{}", t.short())));
        }
    });
    let mut ids = ecad_model::IdAllocator::seeded(5);
    let e = ecad_electrical::devices::merge::plan_merge(&doc, &mut ids, k2, f.k1).unwrap_err().to_string();
    assert!(e.starts_with("Cannot merge -K02: its symbol on page"), "{e}");
    assert!(e.contains("not linked to any of its connection points"), "{e}");
}

// ---------------------------------------------------------------- G (interactive)

#[test]
fn typed_search_then_device_then_click_records_the_json_join() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    h.s.start("place").unwrap();
    assert_eq!(prompt(&h), "Enter symbol or [List/Rotate/Mirror] <coil>:");
    typed(&mut h, "cont");
    assert!(h.s.log.iter().any(|l| l.starts_with("\"cont\" matches")), "several matches are listed");
    typed(&mut h, "no");
    assert_eq!(prompt(&h), "Specify insertion point (new device -K02, rotation 0) or [Rotate/Mirror/Device/Tag/Contacts]:");
    typed(&mut h, "D");
    assert_eq!(prompt(&h), "Enter device to join or [-K01/New] <-K01>:");
    typed(&mut h, "");
    assert_eq!(prompt(&h), "Specify insertion point (joins -K01 as 13/14, rotation 0) or [Rotate/Mirror/Device/Tag/Contacts]:");
    typed(&mut h, "R");
    typed(&mut h, "100,0");
    typed(&mut h, "");
    assert!(h.s.running.is_none());
    let ops = last_ops(&mut h);
    assert!(ops.iter().any(|o| matches!(o, Op::LinkRepresentation { rep, .. } if rep.role == ecad_model::Role::Part(ecad_model::PartRole::Contact) && rep.connection_points.len() == 2)));
    let doc = h.doc();
    let labels: Vec<String> = doc.connection_points_of(k1).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    assert!(labels.contains(&"13".to_string()) && labels.contains(&"14".to_string()));
    // Rotated: the tag sits above the contact, centred.
    let page = h.first_page();
    let above = h.p(|p| {
        ecad_engine::devices::draw::texts_on_page(p.ledger.document(), page)
            .into_iter()
            .any(|t| t.of == TextOf::Tag && t.halign == ecad_model::TextHAlign::Center)
    });
    assert!(above);
}

/// A second coil given a tag that has one is asked about however the tag is given, and Enter does not take it.
#[test]
fn a_second_coil_for_a_tag_that_has_one_is_asked_about() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    let symbols = |h: &mut H| h.doc().representations_of(Subject::Device(k1)).count();
    let asks = |h: &H| {
        let p = prompt(h);
        assert!(p.starts_with("-K01 has a coil already, at "), "{p}");
        assert!(p.ends_with(". Is this a second coil of -K01? [Yes/Choose another] <Choose another>:"), "{p}");
    };
    for ways in [["coil", "T", "k1"], ["coil", "D", "k1"], ["-K01", "coil", ""]] {
        h.s.start("place").unwrap();
        for w in ways.into_iter().filter(|w| !w.is_empty()) {
            typed(&mut h, w);
        }
        asks(&h);
        typed(&mut h, "");
        assert_eq!(prompt(&h), "Enter tag for the new device <-K02>:", "{ways:?}");
        h.s.cancel();
    }
    assert_eq!(symbols(&mut h), 1);
    h.s.start("place").unwrap();
    for w in ["coil", "T", "k1", "Y", "60,0"] {
        typed(&mut h, w);
    }
    assert_eq!(symbols(&mut h), 2);
    assert!(prompt(&h).contains("new device -K02"), "the next click makes a device of its own: {}", prompt(&h));
}

/// The reset coil beside the set coil is no second coil of the same: no such question, and the prompt names its points.
#[test]
fn the_reset_coil_joins_the_relay_with_the_set_coil_as_a_contact_does() {
    let mut h = new_h();
    place(&mut h, "coil_set", [0.0, 0.0]);
    h.s.start("place").unwrap();
    for w in ["coil_reset", "T", "k1"] {
        typed(&mut h, w);
    }
    assert!(prompt(&h).ends_with("Add this Latching relay coil, reset to it? [Yes/Choose another] <Yes>:"), "{}", prompt(&h));
    typed(&mut h, "");
    assert!(prompt(&h).contains("joins -K01 as B1/B2"), "{}", prompt(&h));
}

#[test]
fn a_typed_tag_that_exists_offers_to_add_the_symbol_to_that_device() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    h.s.start("place").unwrap();
    typed(&mut h, "nc");
    typed(&mut h, "T");
    assert_eq!(prompt(&h), "Enter tag for the new device <-K02>:");
    typed(&mut h, "k1");
    assert_eq!(prompt(&h), "-K01 exists: -K01 (Contactor / relay coil, page 1 \"1\"). Add this NC contact to it? [Yes/Choose another] <Yes>:");
    typed(&mut h, "C");
    assert_eq!(prompt(&h), "Enter tag for the new device <-K02>:", "Choose another goes back to the tag");
    typed(&mut h, "K9");
    typed(&mut h, "T");
    h.s.input(Input::Text(String::new())).unwrap();
    assert!(prompt(&h).contains("new device -K02"), "emptied, it is the next free tag again: {}", prompt(&h));
    typed(&mut h, "T");
    typed(&mut h, "k1");
    typed(&mut h, "Y");
    typed(&mut h, "60,0");
    typed(&mut h, "");
    assert_eq!(h.doc().representations_of(Subject::Device(k1)).count(), 2);
    // A tag nobody has makes a new device with it.
    h.s.start("place").unwrap();
    typed(&mut h, "coil");
    typed(&mut h, "D");
    typed(&mut h, "SR7");
    assert_eq!(prompt(&h), "No device -SR07. Make it a new device with that tag? [Yes/Choose another] <Yes>:");
    typed(&mut h, "");
    typed(&mut h, "120,0");
    typed(&mut h, "");
    assert!(h.doc().devices().values().any(|c| c.tag() == Some("-SR07")));
}

#[test]
fn device_properties_renames_and_asks_before_merging() {
    let mut f = k1();
    f.h.activate(f.p1);
    let k2: DeviceId = id(&place(&mut f.h, "no", [100.0, 0.0]), "device");
    let item: ItemId = id(&f.h.run("devices", json!({"tag": "-K02"})).unwrap()["devices"][0]["representations"][0], "representation");
    let _ = item;
    f.h.s.set_selection(vec![]);
    f.h.s.start("deviceprops").unwrap();
    assert_eq!(prompt(&f.h), "Select a device:");
    let sym = f.h.symbol_item(k2);
    let at = {
        let doc = f.h.doc();
        match &doc.items()[&sym].kind {
            ecad_model::ItemKind::Symbol(s) => s.placement.origin,
            _ => unreachable!(),
        }
    };
    let h = f.h.handle_of(f.p1, sym);
    f.h.s.input(Input::Pick(vec![h])).unwrap();
    assert!(f.h.s.log.iter().any(|l| l == "Tag: -K02"));
    assert!(
        prompt(&f.h).starts_with("Enter property to change [Tag/Description/Manufacturer/Part/Location/Function/Contacts]"),
        "{}: {:?}",
        prompt(&f.h),
        f.h.s.log
    );
    typed(&mut f.h, "Manufacturer");
    typed(&mut f.h, "Acme");
    assert!(f.h.s.log.iter().any(|l| l == "Manufacturer of -K02 set to \"Acme\"."), "{:?}", f.h.s.log);
    typed(&mut f.h, "Tag");
    assert_eq!(prompt(&f.h), "New tag <-K02>:");
    let head = f.h.head();
    typed(&mut f.h, "K01");
    assert!(prompt(&f.h).contains("Make this the same device? [Yes/Choose another] <Choose another>"), "{}", prompt(&f.h));
    typed(&mut f.h, "");
    assert_eq!(f.h.head(), head, "Choose another writes nothing");
    assert_eq!(prompt(&f.h), "New tag <-K02>:", "and asks for another tag");
    typed(&mut f.h, "K01");
    typed(&mut f.h, "Y");
    assert!(!f.h.doc().devices().contains_key(&k2), "merged into -K01");
    typed(&mut f.h, "");
    assert!(f.h.s.running.is_none());
    let _ = at;
    f.h.check();
}

// ---------------------------------------------------------------- H (refusals, hostile input)

#[test]
fn refusals_say_why_and_write_nothing() {
    let mut f = k1();
    let head = f.h.head();
    let cases: Vec<(Value, &str)> = vec![
        (json!({"symbol": "xyz", "at": [0, 0]}), "No symbol \"xyz\". Type List to see them."),
        (json!({"symbol": "no", "at": [0, 0], "device": "00000000000000000000000000123456"}), "No such device."),
        (json!({"symbol": "no", "at": [0, 0], "device": f.k1.hex(), "tag": "-K9"}), "`tag` is for a new device"),
        (json!({"symbol": "no", "at": [f64::MAX, 0]}), "Point out of range."),
        (json!({"symbol": "no", "at": [0, 0], "tag": "a\u{7}"}), "A tag is 1 to 40"),
        (json!({"symbol": "no", "at": [0, 0], "tag": "K".repeat(10_000)}), "A tag is 1 to 40"),
        (json!({"symbol": "no", "definition": "00000000000000000000000000000001", "at": [0, 0]}), "mutually exclusive"),
    ];
    for (params, want) in cases {
        let e = f.h.run("place", params.clone()).unwrap_err();
        assert!(e.contains(want), "{params}: {e}");
    }
    let e = f.h.run("partset", json!({"device": f.k1.hex(), "manufacturer": "m".repeat(65), "manufacturer_part_no": "P-1"})).unwrap_err();
    assert!(e.contains("at most 64 characters"), "{e}");
    assert_eq!(f.h.head(), head);
    // Nine contacts at most.
    for i in 0..7 {
        join(&mut f.h, "no", f.k1, [100.0 + 10.0 * f64::from(i), 0.0]);
    }
    let e = f.h.run("place", json!({"symbol": "no", "at": [0, 50], "device": f.k1.hex()})).unwrap_err();
    assert_eq!(e, "-K01 already has 9 contacts.");
    // A long number is a free-form tag, never a panic.
    let r = f.h.run("place", json!({"symbol": "lamp", "at": [0, 90], "tag": format!("-K{}", "9".repeat(20))})).unwrap();
    assert_eq!(r["joined"], json!(false));
    f.h.check();
}

// ---------------------------------------------------------------- I (erase, delete, move, copy)

#[test]
fn erasing_one_symbol_keeps_the_device_and_the_last_one_deletes_it() {
    let mut f = k1();
    let nc_item: ItemId = id(&f.nc, "item");
    let h = f.h.handle_of(f.p2, nc_item);
    f.h.run("erase", json!({"handles": [h.hex()]})).unwrap();
    let doc = f.h.doc();
    assert!(doc.devices().contains_key(&f.k1));
    let labels: Vec<String> = doc.connection_points_of(f.k1).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    assert_eq!(labels.len(), 4, "A1, A2, 13, 14 stay; 21, 22 went: {labels:?}");
    assert!(!labels.contains(&"21".to_string()));
    assert!(f.h.s.log.iter().any(|l| l.starts_with("Removed -K01's NC contact 21/22 (page 2)")), "{:?}", f.h.s.log);
    // Erasing the NO contact's tag text erases that symbol.
    let no_rep = id::<ecad_model::RepresentationId>(&f.no, "representation");
    let text = f.h.p(|p| p.pages[&f.p2].map.tag_text(no_rep, TextOf::Tag)).unwrap();
    f.h.run("erase", json!({"handles": [text.hex()]})).unwrap();
    assert_eq!(f.h.doc().representations_of(Subject::Device(f.k1)).count(), 1);
    // The last symbol: the device goes, and U brings it back.
    f.h.activate(f.p1);
    let coil = f.h.symbol_item(f.k1);
    let ch = f.h.handle_of(f.p1, coil);
    f.h.run("erase", json!({"handles": [ch.hex()]})).unwrap();
    assert!(!f.h.doc().devices().contains_key(&f.k1));
    assert!(f.h.s.log.iter().any(|l| l == "Deleted -K01 with its last symbol; U brings it back."));
    f.h.run("u", Value::Null).unwrap();
    assert!(f.h.doc().devices().contains_key(&f.k1));
    f.h.check();
}

#[test]
fn delete_device_asks_first() {
    let mut f = k1();
    let item: ItemId = id(&f.no, "item");
    let h = f.h.handle_of(f.p2, item);
    let head = f.h.head();
    f.h.s.set_selection(vec![h]);
    f.h.s.start("devicedelete").unwrap();
    assert_eq!(prompt(&f.h), "Delete -K01 and its 3 symbols on pages 1, 2? [Yes/No] <No>:");
    typed(&mut f.h, "N");
    assert!(f.h.s.log.iter().any(|l| l == "Nothing deleted."));
    assert_eq!(f.h.head(), head);
    f.h.s.set_selection(vec![h]);
    f.h.s.start("devicedelete").unwrap();
    typed(&mut f.h, "Y");
    assert!(!f.h.doc().devices().contains_key(&f.k1));
    assert_eq!(f.h.head(), head + 1, "one transaction");
    f.h.check();
}

#[test]
fn moving_a_contact_moves_its_connection_points_and_copying_a_device_gives_the_next_tag() {
    let mut f = k1();
    let w: ecad_model::RouteId = id(&f.h.run("wire", json!({"points": [[0, 5], [0, 40]]})).unwrap(), "route");
    let t13: ConnectionPointId = id(&f.no["connection_points"][0], "connection_point");
    assert_eq!(f.h.doc().routes()[&w].ends[0], ecad_model::RouteEnd::Point(t13));
    let item: ItemId = id(&f.no, "item");
    let h = f.h.handle_of(f.p2, item);
    f.h.run("move", json!({"handles": [h.hex()], "delta": [5, 0]})).unwrap();
    let a = f.h.doc().routes()[&w].points[0];
    assert!(a.near(ecad_model::Pt::new(5.0, 5.0), 1e-9), "the wire end followed its connection_point: {a:?}");
    f.h.activate(f.p1);
    let coil = f.h.symbol_item(f.k1);
    let ch = f.h.handle_of(f.p1, coil);
    f.h.run("copy", json!({"handles": [ch.hex()], "delta": [0, 60]})).unwrap();
    let doc = f.h.doc();
    let tags: Vec<&str> = doc.devices().values().filter_map(|c| c.tag()).collect();
    assert!(tags.contains(&"-K02"), "the copy is a new device with the next tag: {tags:?}");
    f.h.check();
}

#[test]
fn hover_lens_names_the_device_its_symbols_and_wires() {
    let mut f = k1();
    let rep = id::<ecad_model::RepresentationId>(&f.no, "representation");
    f.h.run("partset", json!({"device": f.k1.hex(), "manufacturer": "Acme", "manufacturer_part_no": "P-1"})).unwrap();
    let lines = f.h.p(|p| ecad_engine::devices::draw::hover_lines(p.ledger.document(), f.k1, rep));
    assert_eq!(lines[0], "Device -K01   Contactor / relay coil");
    assert_eq!(lines[1], "Manufacturer: Acme   Manufacturer Part No: P-1");
    assert_eq!(lines[2], "This symbol: NO contact 13/14, page 2 \"Control\"");
    assert_eq!(lines[3], "Also: coil A1/A2 page 1 \"1\"; NC contact 21/22 page 2 \"Control\"");
    assert_eq!(lines[4], "  13 (not connected)        14 (not connected)");
    let _ = Vec2::ZERO;
}

// ---------------------------------------------------------------- project settings

#[test]
fn tag_settings_change_padding_and_prefixes_and_survive_reopening() {
    let mut h = new_h();
    let r = h.run("tagsettings", json!({})).unwrap();
    assert_eq!((r["changed"].clone(), r["padding"].clone(), r["prefixes"]["coil"].clone()), (json!(false), json!(2), json!("-K")));
    let head = h.head();
    let r = h.run("tagsettings", json!({"padding": 3, "prefixes": {"coil": "-ka", "mcb1": "F"}})).unwrap();
    assert_eq!(r["changed"], json!(true));
    assert_eq!(h.head(), head + 1, "one transaction");
    assert!(matches!(last_ops(&mut h).as_slice(), [Op::SetProjectSettings { .. }]));
    assert_eq!(place(&mut h, "coil", [0.0, 0.0])["tag"], json!("-KA001"));
    assert_eq!(place(&mut h, "mcb1", [40.0, 0.0])["tag"], json!("-F001"));
    assert_eq!(place(&mut h, "no", [80.0, 0.0])["tag"], json!("-K001"), "other symbols keep the built-in prefix");
    // Typed tags are padded the same way.
    let c: DeviceId = id(&place(&mut h, "lamp", [120.0, 0.0]), "device");
    h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": "h7"})).unwrap();
    assert_eq!(tag(&mut h, c), "-H007");
    // null goes back to the built-in prefix; refusals.
    h.run("tagsettings", json!({"prefixes": {"coil": null}})).unwrap();
    assert_eq!(place(&mut h, "coil", [0.0, 40.0])["tag"], json!("-K002"));
    for (params, want) in [
        (json!({"padding": 0}), "`padding` must be a whole number from 1 to 6"),
        (json!({"padding": 7}), "`padding` must be a whole number from 1 to 6"),
        (json!({"prefixes": {"coil": "K1"}}), "A prefix is 1 to 10 letters"),
        (json!({"prefixes": {"xyz": "K"}}), "No symbol \"xyz\""),
    ] {
        let e = h.run("tagsettings", params.clone()).unwrap_err();
        assert!(e.contains(want), "{params}: {e}");
    }
    // Undo takes the settings back with everything else.
    h.run("u", Value::Null).unwrap();
    h.run("u", Value::Null).unwrap();
    assert_eq!(h.doc().settings().prefix_of(ecad_electrical::symbols::catalogue::by_key("coil").unwrap().symbol()).map(|p| p.as_str()), Some("KA"));
    h.check();
}

/// What a type letter stands for is set by letter, given back with every letter of the project, and taken away by null.
#[test]
fn tag_settings_say_what_a_type_letter_stands_for() {
    let mut h = new_h();
    place(&mut h, "coil", [0.0, 0.0]);
    let head = h.head();
    let r = h.run("tagsettings", json!({"letter_words": {"-k": " Contactors and relays ", "SR": "Safety relays"}})).unwrap();
    assert_eq!((h.head(), &r["letter_words"]["K"], &r["letter_words"]["SR"]), (head + 1, &json!("Contactors and relays"), &json!("Safety relays")));
    assert_eq!(r["letter_words"]["Q"], json!(null), "a letter of the symbols with nothing typed is listed: {r}");
    let r = h.run("tagsettings", json!({"letter_words": {"K": null, "SR": ""}})).unwrap();
    assert_eq!((&r["letter_words"]["K"], r["letter_words"].get("SR")), (&json!(null), None), "{r}");
    assert!(h.doc().settings().letter_words.is_empty());
    for (params, want) in [
        (json!({"letter_words": {"K1": "Relays"}}), "A type letter is 1 to 10 letters"),
        (json!({"letter_words": {"K": "x".repeat(61)}}), "What K stands for"),
    ] {
        let e = h.run("tagsettings", params.clone()).unwrap_err();
        assert!(e.contains(want), "{params}: {e}");
    }
    h.check();
}

/// The tag high-water mark travels with the snapshot. Delete -K05, save (the save writes a snapshot
/// at the head), reopen from that snapshot: the next tag is -K06, never -K05, although the history
/// before the snapshot is not read.
#[test]
fn a_tag_deleted_before_the_snapshot_is_not_given_again_after_reopening() {
    let mut h = new_h();
    let mut k5 = None;
    for i in 0..5 {
        k5 = Some(id(&place(&mut h, "coil", [50.0 * f64::from(i), 0.0]), "device"));
    }
    let k5: DeviceId = k5.unwrap();
    h.run("ecaddelete", json!({"device": k5.hex()})).unwrap();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    let dir = std::env::temp_dir().join(format!("ecad-021-c-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("k05.ecadproj").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    let head = h.head();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = ecad_canvas::Session::empty();
    let (project, _) = ecad_engine::ProjectHandle::open_file(&mut s, &path, 78).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.p(|p| (p.ledger.base(), p.ledger.log().len())), (head, 0), "opened from the snapshot");
    let coil = symbols::catalogue::by_key("coil").unwrap();
    assert_eq!(h2.p(|p| ecad_engine::devices::draw::next_tag_preview(p, coil)).as_deref(), Some("-K06"));
    let placed = place(&mut h2, "coil", [400.0, 0.0]);
    let c: DeviceId = id(&placed, "device");
    let tag = h2.p(|p| p.ledger.document().devices()[&c].tag_shown());
    assert_eq!(tag.as_deref(), Some("-K06"));
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `place` with no symbol embeds the built-in Two-point coil once and reuses it; nothing saved or
/// shown calls it an experiment.
#[test]
fn place_without_a_symbol_embeds_and_reuses_the_two_point_coil() {
    let mut h = new_h();
    let a = h.run("place", json!({"at": [100, 0]})).unwrap();
    let b = h.run("place", json!({"at": [150, 0]})).unwrap();
    let doc = h.doc();
    let coils: Vec<_> = doc.definitions().iter().filter(|(_, d)| d.name == "Two-point coil").map(|(id, _)| *id).collect();
    assert_eq!(coils.len(), 1, "embedded once, then reused");
    for v in [&a, &b] {
        let c = id::<DeviceId>(v, "device");
        assert_eq!(doc.devices().get(&c).and_then(|d| d.definition), coils.first().copied(), "{v}");
        assert!(!v.to_string().to_lowercase().contains("experiment"), "{v}");
    }
    assert!(doc.definitions().values().all(|d| !d.name.to_lowercase().contains("experiment")));
}

/// `place` with no symbol finds the built-in coil by its fixed origin, never by its name: a symbol of the
/// person's own that is also called "Two-point coil" is not placed as the coil.
#[test]
fn place_without_a_symbol_never_takes_a_users_definition_named_two_point_coil() {
    use ecad_model::{Author, Definition, DefinitionId};
    let mut h = new_h();
    let mine: DefinitionId = h.cfg(|p| {
        let id: DefinitionId = p.ids.fresh();
        let own = Definition { name: "Two-point coil".parse().unwrap(), ..Definition::new("d".parse().unwrap()) };
        p.ledger.commit(Author::User, "own symbol", vec![Op::EmbedDefinition { id, definition: own }]).unwrap();
        id
    });
    let placed = h.run("place", json!({"at": [100, 0]})).unwrap();
    let doc = h.doc();
    let used = doc.devices().get(&id::<DeviceId>(&placed, "device")).and_then(|d| d.definition).unwrap();
    assert_ne!(used, mine, "the person's own definition is not the coil");
    let coil = &doc.definitions()[&used];
    assert_eq!(coil.connection_points.len(), 2, "the built-in coil, A1 and A2");
    assert!(coil.origin.is_some(), "the built-in coil has its fixed origin");
    assert_eq!(doc.definitions()[&mine].name, "Two-point coil", "left as it is");
}

/// Place Symbol's Contacts keyword gives the new device its offer, so its first contact takes the offer's numbers
/// (as `place {contacts}`); unreadable text is refused at the prompt and asked again.
#[test]
fn place_symbols_contacts_keyword_gives_the_new_device_its_offer() {
    let mut h = new_h();
    h.s.start("place").unwrap();
    typed(&mut h, "nc");
    assert!(prompt(&h).contains("/Contacts]"), "{}", prompt(&h));
    typed(&mut h, "C");
    assert_eq!(prompt(&h), "Enter contacts the new device offers (3P+1NO, 13/14 NO, 1/2 NC):");
    let head = h.head();
    typed(&mut h, "3X");
    assert!(h.s.log.iter().any(|l| l.contains("is not a contact list")), "unreadable text is refused: {:?}", h.s.log);
    assert_eq!(h.head(), head);
    assert!(prompt(&h).starts_with("Enter contacts the new device offers"), "and asked again: {}", prompt(&h));
    typed(&mut h, "1/2 NC, 1/2 NC");
    assert!(prompt(&h).starts_with("Specify insertion point"), "{}", prompt(&h));
    typed(&mut h, "0,0");
    typed(&mut h, "");
    let doc = h.doc();
    let (c, _) = doc.devices().iter().find(|(_, d)| d.tag() == Some("-K01")).expect("the new device");
    let mut labels: Vec<String> = doc.connection_points_of(*c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    labels.sort();
    assert_eq!(labels, ["1", "2"], "the first contact follows the offer");
    let offer = ecad_electrical::references::devices::parse::offer_of(&doc, *c).map(|(t, _)| t);
    assert!(offer.as_deref().is_some_and(|t| t.contains("1/2 NC")), "{offer:?}");
}

/// Device Properties edits the offer too (Contacts), with the text `setprop contacts` takes.
#[test]
fn device_properties_sets_the_contacts_offered() {
    let mut h = new_h();
    let k1: DeviceId = id(&place(&mut h, "coil", [0.0, 0.0]), "device");
    h.s.start("deviceprops").unwrap();
    let sym = h.symbol_item(k1);
    let page = h.first_page();
    let handle = h.handle_of(page, sym);
    h.s.input(Input::Pick(vec![handle])).unwrap();
    assert!(prompt(&h).contains("/Contacts]"), "{}", prompt(&h));
    typed(&mut h, "Contacts");
    typed(&mut h, "1/2 NC, 1/2 NC");
    let doc = h.doc();
    let offer = ecad_electrical::references::devices::parse::offer_of(&doc, k1).map(|(t, _)| t);
    assert!(offer.as_deref().is_some_and(|t| t.contains("1/2 NC")), "{offer:?} {:?}", h.s.log);
}
