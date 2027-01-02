//! MCP contract: placing each new symbol
//! of the component library through `execute` records one transaction authored by the agent,
//! embedding its definition once; a change-over join and ratings are recorded the same way; every
//! one is refused with writes off; hostile keys and ratings get an error, never a panic.

use ecad_electrical::symbols::{STARTER_LIBRARY, StarterKey};

use ecad_electrical::symbols::catalogue::STARTERS;
use ecad_engine::agent::policy;
use ecad_model::Op;
use serde_json::{Value, json};

use crate::common::{as_reply, assert_one_by_agent, writer};
use crate::mcp_contracts::reader;

const WRITER_SEED: u64 = 34;

fn labels(v: &Value) -> Vec<String> {
    v["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect()
}

fn embeds(ops: &[Op]) -> Vec<&ecad_model::Definition> {
    ops.iter()
        .filter_map(|o| match o {
            Op::EmbedDefinition { definition, .. } => Some(definition),
            _ => None,
        })
        .collect()
}

#[test]
fn each_new_symbol_places_as_the_agent_and_reuses_its_definition() {
    // Not the catalogue's first block or the level terminal blocks (0x500), which have their own tests.
    // Channel cells join slots, so they are left out here (`plc_contracts` places them).
    let on_a_page = |s: &&ecad_electrical::symbols::Starter| {
        s.goes_on_a_page() && !matches!((s.id.0 >> 8) & 0xff, 0 | 5) && ecad_electrical::plc::channels::cell_type(s).is_none()
    };
    let all: Vec<_> = STARTERS.iter().filter(on_a_page).collect();
    // A project for each so many: after each command the texts of the page are looked through for two on one place, so one page for all would
    // take ever longer.
    for some in all.chunks(40) {
        place_each_twice(some);
    }
}

/// Places each of `symbols` twice in a project of its own.
fn place_each_twice(symbols: &[&ecad_electrical::symbols::Starter]) {
    let mut c = writer(WRITER_SEED);
    let mut next: std::collections::BTreeMap<&str, u32> = Default::default();
    for (i, s) in symbols.iter().enumerate() {
        let at = json!([80.0 * (i % 8) as f64, -80.0 * (i / 8) as f64]);
        let n = c.log().len();
        let r = c.exec("place", json!({"symbol": s.key, "at": at}));
        let tx = assert_one_by_agent(&mut c, n, "write");
        let e = embeds(&tx.ops);
        assert_eq!(e.len(), 1, "{}", s.key);
        let o = e[0].origin.clone().unwrap();
        assert_eq!((o.library, o.definition), (STARTER_LIBRARY, s.id), "{}", s.key);
        let k = next.entry(s.prefix()).or_insert(0);
        *k += 1;
        let mut tag = format!("-{}{:02}", s.prefix(), k);
        let starts_a_node = matches!(s.key, StarterKey::Plccpu | StarterKey::Plcim);
        // A CPU or a bus coupler starts a node, and the slots placed after it go in that node: each prints as its slot.
        if let Some(slot) = r["slot_number"].as_u64() {
            let k = next.entry("N").or_insert(0);
            *k += u32::from(starts_a_node);
            tag = format!("-N{k:02}S{slot:02}");
        }
        assert_eq!(r["tag"], json!(tag), "{}", s.key);
        // No description is stored (each connector half's BOM description is its own); a pin's label is
        // its pin name.
        if !matches!(s.key, StarterKey::Pinpair | StarterKey::Pins | StarterKey::Pinp) {
            assert_eq!(labels(&r), s.iso_labels(), "{}", s.key);
        }
        let cid: ecad_model::DeviceId = u128::from_str_radix(r["device"].as_str().unwrap(), 16).unwrap().into();
        let doc = c.doc();
        assert_eq!(doc.devices()[&cid].get("description"), None, "{}: no description stored", s.key);
        // Again: no embed.
        let n = c.log().len();
        c.exec("place", json!({"symbol": s.key, "at": [at[0].as_f64().unwrap(), at[1].as_f64().unwrap() - 40.0]}));
        *next.get_mut(s.prefix()).unwrap() += 1;
        if s.key == StarterKey::Chterm {
            // It begins a slot, which has a tag of its own.
            *next.entry("A").or_insert(0) += 2;
            // It has no letter, so those counted for it above are the next symbol without one.
            *next.get_mut(s.prefix()).unwrap() -= 2;
        }
        if starts_a_node {
            *next.get_mut("N").unwrap() += 1;
        }
        let tx = assert_one_by_agent(&mut c, n, "write");
        assert!(embeds(&tx.ops).is_empty(), "{}: reused by origin", s.key);
    }
}

#[test]
fn a_change_over_join_and_ratings_record_as_the_agent() {
    let mut c = writer(WRITER_SEED);
    let k1 = c.exec("place", json!({"symbol": "coil", "at": [0, 0]}))["device"].as_str().unwrap().to_string();
    for (key, want) in [("co", vec!["11", "12", "14"]), ("no", vec!["23", "24"]), ("co", vec!["31", "32", "34"])] {
        let n = c.log().len();
        let r = c.exec("place", json!({"symbol": key, "at": [40, 0], "device": k1}));
        assert_one_by_agent(&mut c, n, "write");
        assert_eq!(labels(&r), want, "{key}");
    }
    let f = c.exec("place", json!({"symbol": "fusebank8", "at": [0, -100]}))["device"].as_str().unwrap().to_string();
    let n = c.log().len();
    c.exec("setprop", json!({"device": f, "key": "rating.3", "value": "2A"}));
    let tx = assert_one_by_agent(&mut c, n, "write");
    assert!(tx.ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if after.value("rating.3").as_deref() == Some("2 A"))));
    let before = c.log();
    let m = c.refused("execute", json!({"command": "setprop", "params": {"device": f, "key": "rating.13", "value": "2A"}}));
    assert!(m.contains("-F01 has no fuse 13."), "{m}");
    assert_eq!(c.log(), before, "head unchanged");
    let q = c.exec("place", json!({"symbol": "rcbo2", "at": [0, -200]}))["device"].as_str().unwrap().to_string();
    let n = c.log().len();
    c.exec("setprop", json!({"device": q, "key": "rating", "value": "13A C 30mA"}));
    let tx = assert_one_by_agent(&mut c, n, "write");
    assert!(tx.ops.iter().any(|o| matches!(o, Op::ModifyDevice { after, .. } if after.value("rating").as_deref() == Some("curve C, 13 A, 30 mA"))));
}

#[test]
fn with_writes_off_placing_joining_and_ratings_are_refused() {
    let mut c = reader();
    let before = c.log();
    for (cmd, params) in [
        ("place", json!({"symbol": "co", "at": [0, 0]})),
        ("place", json!({"symbol": "fusebank8", "at": [0, 0]})),
        ("place", json!({"symbol": "co", "at": [0, 0], "device": "1"})),
        ("setprop", json!({"device": "1", "key": "rating", "value": "6A"})),
        ("setprop", json!({"device": "1", "key": "rating.3", "value": "2A"})),
    ] {
        let m = c.refused("execute", json!({"command": cmd, "params": params}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd} {params}");
    }
    assert_eq!(c.log(), before, "head unchanged");
}

#[test]
fn hostile_keys_and_ratings_get_an_error_never_a_panic() {
    let mut c = writer(WRITER_SEED);
    let f = c.exec("place", json!({"symbol": "fusebank4", "at": [0, 0]}))["device"].as_str().unwrap().to_string();
    let before = c.log();
    for (cmd, params) in [
        ("place", json!({"symbol": "nonsense", "at": [0, 0]})),
        ("place", json!({"symbol": "fusebank99999999999999999999", "at": [0, 0]})),
        ("setprop", json!({"device": f, "key": "rating", "value": "x".repeat(10_000)})),
        ("setprop", json!({"device": f, "key": "rating", "value": "6A\u{1}"})),
        ("setprop", json!({"device": f, "key": format!("rating.{}", "9".repeat(10_000)), "value": "1A"})),
    ] {
        c.refused("execute", json!({"command": cmd, "params": params}));
    }
    assert_eq!(c.log(), before, "head unchanged");
}

/// `libraries`, as "Library" in `docs/user/scripts.md` says: what the project has of each library, which an agent may read with writes off.
#[test]
fn an_agent_reads_what_the_project_has_of_each_library() {
    use ecad_electrical::libraries::commands::LibrariesReply;
    let mut r = reader();
    let n = r.log().len();
    let empty: LibrariesReply = as_reply(r.exec("libraries", json!({})));
    let named: Vec<_> = empty.libraries.iter().map(|l| (l.name.as_str(), l.layer)).collect();
    assert_eq!(named, [("ISO", Some(1)), ("Base", Some(2))]);
    assert_eq!((r.log().len(), empty.libraries[0].stands_on.as_ref()), (n, Some(&empty.libraries[1].id)));

    let mut c = writer(WRITER_SEED);
    c.exec("place", json!({"symbol": "coil", "at": [0, 0]}));
    for i in 0..2 {
        c.exec("wire", json!({"points": [[200 + 40 * i, 100], [200 + 40 * i, 0]]}));
    }
    c.exec("terminalblocks", json!({"from": [180, 50], "to": [260, 50]}));
    c.exec("report", json!({"report": "Wire list", "name": "Our wires"}));
    let n = c.log().len();
    let has: LibrariesReply = as_reply(c.exec("libraries", json!({})));
    assert_eq!(c.log().len(), n, "it only reads");
    let [iso, base] = [0, 1].map(|i| has.libraries[i].id.as_str());
    let things: Vec<_> = has.things.iter().map(|t| (json!(t.kind), t.key.as_str(), t.library.as_str(), t.edited)).collect();
    for want in [
        (json!("symbol"), "coil", iso, false),
        (json!("symbol"), "terminal_block", iso, false),
        (json!("terminal_type"), "terminal_block", iso, false),
        (json!("report"), "wire_list", base, true),
    ] {
        assert!(things.contains(&want), "{want:?} in {things:?}");
    }
    assert_eq!(things.len(), 4, "{things:?}");
}

/// `librarystandard` and `librarygroup`, as "The libraries of this computer" in `docs/agents/libraries.md` says: an agent sees what one would
/// change with writes off, and changes the project in one step of its own. `libraries {group}` says what counts and where it is from.
#[test]
fn an_agent_changes_the_standard_in_one_step_and_sees_first_what_it_reaches() {
    use ecad_electrical::libraries::commands::LibrariesReply;
    use ecad_engine::libraries::standard::StandardReply;
    let mut r = reader();
    let n = r.log().len();
    r.exec("libraryfiles", json!({"wait": 60}));
    let off = json!({"library": "iso", "group": "pages", "on": false});
    let asked = json!({"library": "iso", "group": "pages", "on": false, "preview": true});
    let seen: StandardReply = as_reply(r.exec("librarygroup", asked));
    assert!(!seen.changed && seen.layers.len() == 2, "{seen:?}");
    for (command, params) in [("librarygroup", off.clone()), ("librarystandard", json!({"library": "iso"}))] {
        assert_eq!(r.refused("execute", json!({"command": command, "params": params})), policy::WRITES_OFF);
    }
    assert_eq!(r.log().len(), n, "nothing is recorded");

    let mut c = writer(WRITER_SEED + 1);
    let before = c.log().len();
    let done: StandardReply = as_reply(c.exec("librarygroup", off));
    assert!(done.changed);
    assert_one_by_agent(&mut c, before, "librarygroup");
    let has: LibrariesReply = as_reply(c.exec("libraries", json!({"group": "pages"})));
    assert_eq!(has.libraries[0].off, ["pages"]);
    let base = has.libraries[1].id.as_str();
    assert!(!has.values.is_empty() && has.values.iter().all(|v| v.from.as_deref().is_none_or(|from| from == base)), "{:?}", has.values);
    c.exec("libraryfiles", json!({"wait": 60}));
    let same: StandardReply = as_reply(c.exec("librarystandard", json!({"library": "iso"})));
    assert!(!same.changed, "ISO is the standard already");
    for (command, params) in [
        ("librarystandard", json!({"library": "none such"})),
        ("librarygroup", json!({"library": "iso", "group": "none such", "on": true})),
        ("librarygroup", json!({"library": "base", "group": "pages", "on": false})),
        ("libraries", json!({"group": "\u{0}"})),
    ] {
        c.refused("execute", json!({"command": command, "params": params}));
    }
}

/// The library of the made-up manufacturer in `samples/libraries/ecm` on the shelf of `c`'s computer alone.
fn with_ecm(c: &mut crate::mcp_contracts::Client) -> tempfile::TempDir {
    use ecad_engine::cables::views::Settings;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("ecm.ecadlib");
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/libraries/ecm");
    let files = ecad_library::disk::Disk::open(&folder).unwrap();
    ecad_library::file::build(&files, &ecad_library::source::read(&files), &file, "a test").unwrap();
    let shelf = ecad_engine::libraries::Shelf::new(Settings::at(dir.path().join("settings")));
    shelf.open(&file).unwrap();
    assert!(shelf.wait(std::time::Duration::from_secs(120)));
    c.s.with_session(|s, p| p.configure(s, |p| p.display.libraries = shelf).unwrap()).unwrap();
    dir
}

/// `partfind`, `partshow` and `partpick`, as "Parts out of a library" in `docs/agents/libraries.md` says: an agent looks with writes off, and gives
/// a device its part and a cable its type in one step each.
#[test]
fn an_agent_gives_a_part_and_a_type_of_cable_in_one_step() {
    let mut r = reader();
    let _ecm = with_ecm(&mut r);
    let n = r.log().len();
    assert_eq!(r.exec("partfind", json!({"kind": "cable", "query": "ecm-fl"}))["found"], 2);
    assert_eq!(r.exec("partshow", json!({"part": "ECM-FL-4G1.5"}))["library"], "ECM");
    for params in [json!({"devices": ["K01"], "part": "ECM-C09-DC24"}), json!({"cables": ["W01"], "part": "ECM-FL-4G1.5"})] {
        assert_eq!(r.refused("execute", json!({"command": "partpick", "params": params})), policy::WRITES_OFF);
    }
    assert_eq!(r.log().len(), n, "nothing is recorded");

    let mut c = writer(WRITER_SEED + 2);
    let _ecm = with_ecm(&mut c);
    c.exec("place", json!({"symbol": "coil", "at": [0, 0], "tag": "K01"}));
    c.exec("cablenew", json!({}));
    for params in [json!({"devices": ["K01"], "part": "ECM-C09-DC24"}), json!({"cables": ["-W01"], "part": "ECM-FL-4G1.5"})] {
        let n = c.log().len();
        assert_eq!(c.exec("partpick", params)["changed"], true);
        assert_one_by_agent(&mut c, n, "partpick");
    }
    let things = c.exec("libraries", json!({}))["things"].clone();
    for kind in ["part", "cable_type"] {
        assert!(things.as_array().unwrap().iter().any(|t| t["kind"] == kind), "{kind}: {things}");
    }
    let before = c.log();
    for params in [
        json!({"part": "ECM-FL-4G1.5"}),
        json!({"devices": ["K01"], "cables": ["-W01"], "part": "ECM-FL-4G1.5"}),
        json!({"cables": ["-W01"], "part": "\u{0}"}),
        json!({"cables": ["x".repeat(10_000)], "part": "ECM-FL-4G1.5"}),
        json!({"wires": ["00"], "part": "H07V-K"}),
    ] {
        c.refused("execute", json!({"command": "partpick", "params": params}));
    }
    assert_eq!(c.log(), before, "head unchanged");
}
