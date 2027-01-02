//! A terminal keeps its type when its symbol is edited in the project: on its strip, in the lists, on the strip drawing, in the BOM and in
//! what a 3D program is given.

use std::collections::{BTreeMap, BTreeSet};

use ecad_canvas::Session;
use ecad_electrical::panel::exchange;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomView, Group};
use ecad_electrical::symbols::catalogue::of_definition;
use ecad_electrical::terminal_strips::terminal_blocks::{BlockType, TYPES, by_type_ref, by_word, of_starter, positions};
use ecad_engine::ProjectHandle;
use ecad_model::{DefinitionId, Document};
use serde_json::{Value, json};

use crate::common::{H, close_all, tmp_dir};

/// A copy of the sample project in folder `dir`, for an agent to change.
pub(crate) fn demo(dir: &str, seed: u64) -> H {
    ecad_engine::install();
    let path = tmp_dir(dir).join("demo.ecadproj");
    std::fs::copy(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples/demo.ecadproj"), &path).unwrap();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path.display().to_string(), seed).unwrap();
    project.configure(&mut s, |p| p.caller.author = ecad_model::Author::Agent("test".into())).unwrap();
    H { s, project, trail: Vec::new() }
}

/// Run a command on `h` and nothing more: [`H::run`] checks the whole project after each, which is slow on this one.
pub(crate) fn run(h: &mut H, command: &str, params: Value) -> Value {
    h.s.execute(command, &params).unwrap_or_else(|e| panic!("{command}: {e}"))
}

/// What `h`'s project says of its terminals, each place by its name.
fn said(h: &mut H) -> BTreeMap<String, String> {
    let project = h.p(|p| p.id);
    let doc = h.doc();
    let mut out = BTreeMap::new();
    for (c, d) in doc.devices() {
        let Some(strip) = d.device_type.as_strip() else { continue };
        let items: Vec<_> =
            strip.blocks().map(|(_, b)| (b.label.to_string(), by_type_ref(&doc, b.terminal_type).map(|t| t.key), &b.function)).collect();
        out.insert(format!("strip {}", c.hex()), format!("{items:?}"));
        let drawn: Vec<_> = positions(&doc, *c).iter().map(|p| (p.label.clone(), p.ty.key, p.mixed.len())).collect();
        out.insert(format!("drawn {}", c.hex()), format!("{drawn:?}"));
    }
    let lists = ReportModels::build(&doc);
    for s in lists.sorted_strips() {
        // The strip drawing is drawn from these.
        out.insert(format!("strip drawing {}", s.component.hex()), format!("{s:?}"));
    }
    out.insert("terminal list".into(), ecad_electrical::reports::csv(&lists.terminal_block_table(None).0, false));
    for g in [Group::Location, Group::Part] {
        out.insert(format!("BOM {g:?}"), ecad_electrical::reports::csv(&lists.bom_table_with(g, BomView::of(&doc), true), false));
    }
    for e in doc.enclosures().keys() {
        let file = exchange::canonical(&exchange::export(&doc, project, *e).unwrap()).unwrap();
        out.insert(format!("3D {}", e.hex()), String::from_utf8(file).unwrap());
    }
    out
}

/// Edit the built-in symbol `def` in the project, one line more in its drawing, and draw every placed copy so.
fn redraw(h: &mut H, def: DefinitionId, key: &str) {
    let d = h.doc().definitions()[&def].clone();
    let points: Vec<Value> = d.connection_points.iter().map(|t| json!({"key": t.key, "label": t.label, "at": [t.at.x, t.at.y]})).collect();
    let mut graphics: Vec<Value> = d.graphics.iter().map(|g| serde_json::to_value(ecad_file::records::Primitive::from(&g.shape)).unwrap()).collect();
    graphics.push(json!({"kind": "line", "a": [0.25, 0.25], "b": [0.5, 0.5]}));
    let v = run(
        h,
        "symboledit",
        json!({"definition": def.hex(), "name": format!("{}, ours", &*d.name), "key": key, "points": points, "graphics": graphics, "defaults": {"prefix": "X"},
                "slots": [{"text": "tag", "at": [-5, 0]}],
                "update": "all", "builtins": true}),
    );
    assert!(v["updated"].as_u64().unwrap() > 0, "{key}: {v}");
}

/// The terminal symbols `doc` draws, each with its key.
fn terminal_symbols(doc: &Document) -> Vec<(DefinitionId, ecad_electrical::symbols::StarterKey)> {
    let placed: BTreeSet<DefinitionId> =
        doc.items().values().filter_map(|i| if let ecad_model::ItemKind::Symbol(s) = &i.kind { Some(s.definition) } else { None }).collect();
    let of = |id: &DefinitionId| Some((*id, of_definition(doc.definitions().get(id)?)?.key));
    placed.iter().filter_map(of).filter(|(_, k)| of_starter(*k).is_some()).collect()
}

/// Puts one terminal of each of `types` on a strip of its own, edits every terminal symbol of the project that the symbol builder takes, and
/// holds what the project says of its terminals against what it said.
fn edited(mut h: H, types: &[&BlockType]) {
    let page = run(&mut h, "newpage", json!({"type": "schematic", "title": "Types"}));
    h.activate(ecad_model::PageId::parse(page["page"].as_str().unwrap()).unwrap());
    let mut strip = None;
    for (i, t) in types.iter().enumerate() {
        let mut p = json!({"symbol": t.key_word(), "at": [40.0 + 30.0 * i as f64, 150.0]});
        match &strip {
            None => p["tag"] = json!("-X91"),
            Some(c) => p["device"] = json!(c),
        }
        strip = Some(run(&mut h, "place", p)["device"].as_str().unwrap().to_string());
    }
    let was = said(&mut h);
    // A terminal that a wire passes straight through is a circle with its points off the grid, which the symbol builder does not take.
    let passes = |k| of_starter(k).is_some_and(|(t, _)| t.passes_through());
    let edited: Vec<_> = terminal_symbols(&h.doc()).into_iter().filter(|(_, k)| !passes(*k)).collect();
    for t in types.iter().filter(|t| !t.passes_through()) {
        assert!(edited.iter().any(|(_, k)| *k == t.key), "{} is edited", t.name);
    }
    for (i, (def, _)) in edited.into_iter().enumerate() {
        redraw(&mut h, def, &format!("ours{i}"));
    }
    let now = said(&mut h);
    for (place, text) in &was {
        assert_eq!(now.get(place), Some(text), "{place}");
    }
    // An edit of the strip itself goes by its types too.
    let strip = strip.unwrap();
    run(&mut h, "stripposition", json!({"strip": strip, "edit": "insert", "at": types.len().to_string()}));
    let doc = h.doc();
    let typed: Vec<_> = positions(&doc, ecad_model::DeviceId::parse(&strip).unwrap()).iter().map(|p| p.ty.key).collect();
    assert_eq!(typed, types.iter().map(|t| t.key).collect::<Vec<_>>());
    h.check();
    close_all(&mut h.s);
}

#[test]
fn a_terminal_whose_symbol_is_edited_keeps_its_type() {
    let types: Vec<&BlockType> = ["FUSE", "DIS", "x2"].into_iter().map(|t| by_word(&ecad_model::Document::default(), t).unwrap()).collect();
    edited(H::new(7410), &types);
}

#[test]
#[ignore = "slow: every terminal symbol of the demo project is edited, and all its lists are made twice"]
fn on_the_demo_too_everywhere() {
    edited(demo("edited symbols", 7411), &TYPES.iter().collect::<Vec<_>>());
}
