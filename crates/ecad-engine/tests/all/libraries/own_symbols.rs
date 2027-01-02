//! docs/user/library.md, "Standard": a project on another standard draws every symbol out of it, those too that ECAD places itself: terminals,
//! reference arrows, cable marks, connector halves, channels and contacts. The standard is made up.

use std::collections::BTreeSet;

use ecad_electrical::symbols::{StarterKey, catalogue, drawn};
use ecad_engine::dev::test_library::MadeUp;
use ecad_model::{DefinitionId, Document, ItemKind};
use serde_json::{Value, json};

use super::shelf::{Computer, open};
use crate::common::H;

/// A project on the made-up standard with a symbol for every key but `lacks`.
fn on_north(seed: u64, lacks: &'static [&'static str]) -> H {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("north.ecadlib", &MadeUp::whole_standard(lacks)));
    let mut h = H::new(seed);
    h.project.configure(&mut h.s, |p| p.display.libraries = shelf).unwrap();
    h.run("librarystandard", json!({"library": "north"})).unwrap();
    h
}

/// The symbols on the pages of `doc`.
fn placed(doc: &Document) -> BTreeSet<DefinitionId> {
    doc.items().values().filter_map(|i| if let ItemKind::Symbol(s) = &i.kind { Some(s.definition) } else { None }).collect()
}

/// Those on the pages that are ISO's own.
fn of_iso(doc: &Document) -> Vec<String> {
    let all = placed(doc).into_iter().map(|id| &doc.definitions()[&id]);
    all.filter(|d| catalogue::built_in(d).is_some()).map(|d| d.name.to_string()).collect()
}

/// The keys of what is on the pages.
fn keys(doc: &Document) -> BTreeSet<StarterKey> {
    placed(doc).iter().filter_map(|id| catalogue::of_definition(&doc.definitions()[id])).map(|s| s.key).collect()
}

fn run(h: &mut H, name: &str, params: Value) -> Value {
    h.run(name, params).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// One of each thing that ECAD draws with a symbol it picks itself.
fn draw_all(h: &mut H) {
    run(h, "place", json!({"symbol": "coil", "at": [40, 200], "tag": "K01"}));
    run(h, "place", json!({"symbol": "no", "at": [60, 200], "device": "K01"}));
    run(h, "place", json!({"symbol": "nc", "at": [80, 200], "device": "K01"}));
    run(h, "place", json!({"symbol": "motor3", "at": [120, 100]}));
    run(h, "addreference", json!({"direction": "to", "at": [20, 260], "description": "TO PSU"}));
    run(h, "stripnew", json!({"offer": "3+1PE"}));
    for x in [200, 210, 220] {
        run(h, "wire", json!({"points": [[x, 220], [x, 140]]}));
    }
    run(h, "terminalblocks", json!({"from": [195, 200], "to": [225, 200]}));
    run(h, "connector", json!({"halves": "both", "layout": "pins", "line": [[195, 180], [225, 180]]}));
    run(h, "cableslash", json!({"from": [195, 160], "to": [225, 160]}));
    let slot = run(h, "plcadd", json!({"plc_type": "DI"}));
    run(h, "plcpage", json!({"slot": slot["device"]}));
}

#[test]
fn everything_drawn_is_the_standards_own() {
    let mut h = on_north(0x72_01, &[]);
    draw_all(&mut h);
    let doc = h.doc();
    assert_eq!(of_iso(&doc), Vec::<String>::new());
    let keys = keys(&doc);
    for key in [StarterKey::No, StarterKey::Nc, StarterKey::Continuation, StarterKey::TerminalBlock, StarterKey::Chdi] {
        assert!(keys.contains(&key), "{key} in {keys:?}");
    }
    // It is drawn as the standard has it, and stays what it is to the program.
    let terminal = drawn::drawn(&doc, catalogue::starter(StarterKey::TerminalBlock)).unwrap();
    assert!(terminal.name.as_str().starts_with("Northern") && matches!(terminal, drawn::Drawn::Held(..)));
    assert!(terminal.connection_points.iter().any(|p| (p.at.y - 1.5).abs() < 1e-9), "its larger circle");
}

/// A key that the standard lacks is said where it is asked for, and nothing of ISO is drawn for it.
#[test]
fn a_key_that_the_standard_lacks_is_refused_by_name() {
    let mut h = on_north(0x72_02, &["terminal_block", "continuation", "nc"]);
    run(&mut h, "place", json!({"symbol": "coil", "at": [40, 200], "tag": "K01"}));
    for x in [200, 210] {
        run(&mut h, "wire", json!({"points": [[x, 220], [x, 140]]}));
    }
    let before = h.doc();
    let asked = [
        ("nc", "place", json!({"symbol": "nc", "at": [80, 200], "device": "K01"})),
        ("terminal_block", "stripnew", json!({"offer": "3+1PE"})),
        ("terminal_block", "terminalblocks", json!({"from": [195, 200], "to": [215, 200]})),
        ("continuation", "addreference", json!({"direction": "to", "at": [20, 260], "description": "TO PSU"})),
    ];
    for (key, command, params) in asked {
        let e = h.run(command, params).unwrap_err();
        assert!(e.contains(&format!("Northern Standard has no symbol `{key}`")), "{command}: {e}");
        assert_eq!(h.doc(), before, "{command}");
    }
}

/// Nothing changes for a project on ISO, and the same drawing there has ISO's symbols alone.
#[test]
fn a_project_on_iso_draws_isos() {
    let mut h = H::new(0x72_03);
    draw_all(&mut h);
    let doc = h.doc();
    assert_eq!(of_iso(&doc).len(), placed(&doc).len());
    assert!(catalogue::STARTERS.iter().all(|s| drawn::stand_in(&doc, s).is_none()));
}
