//! The printed terminal plan of a strip with cables on both sides, on the demo: each core reads as its cable's on the side
//! it lands on, however many cables land on the strip and on whichever clamps.

use super::strip_tags_on_the_demo::{demo_page, terminals, wires};
use crate::pages::project_panel::doc;
use ecad_canvas::doc::EntityKind;
use ecad_electrical::pages::generated::Laid;
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::{DeviceId, GenKind, PageId};
use serde_json::json;
use std::collections::BTreeSet;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// A strip on five wires, each from a coil above to one below: -W91 on clamp 1 of terminals 1 to 4; -W92 on clamp 2 of 1 and
/// 2, -W93 on clamp 2 of 3 and 4; no cable at 5. With its table plan page.
fn cabled(h: &mut H) -> (DeviceId, PageId) {
    let xs = [100, 130, 160, 190, 220];
    for x in xs {
        for y in [250, 80] {
            h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [x, y]})).unwrap();
        }
    }
    wires(h, &xs.map(|x| [x, 245, x, 85]));
    let s = terminals(h, [90, 165], [230, 165], json!({}));
    for (tag, from, to, y) in [("-W91", 90, 200, 210), ("-W92", 90, 140, 115), ("-W93", 150, 200, 115)] {
        let made = h.state_mut().cad.run("cableslash", json!({"from": [from, y], "to": [to, y], "tag": tag})).unwrap();
        h.state_mut().cad.run("setprop", json!({"cable": made["cable"], "key": "cores", "value": "YSLY-JZ 7G1.5"})).unwrap();
    }
    h.state_mut().cad.run("newpage", json!({"generated": "terminal_blocks", "style": "table", "strip": s.hex()})).unwrap();
    h.run_steps(3);
    (s, *doc(h).page_order().last().unwrap())
}

#[test]
fn every_core_has_its_cables_bracket_on_the_side_it_lands() {
    let (_tmp, mut h, _) = demo_page();
    let (_, page) = cabled(&mut h);
    if let Ok(out) = std::env::var("TER35_PDF") {
        h.state_mut().cad.run("printbook", json!({"path": out})).unwrap();
    }
    let d = doc(&mut h);
    let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let laid = Laid::of(&d, page, GenKind::TerminalBlocks, Some(&reports));
    let parts = ecad_engine::pages::generated::parts_of(&d, page, Some(&reports));
    let texts: Vec<(&str, f64, f64)> = parts
        .iter()
        .filter_map(|p| {
            if let EntityKind::Text(t) = &p.kind {
                Some((t.value.as_str(), t.align_pt.unwrap_or(t.insert).x, t.align_pt.unwrap_or(t.insert).y))
            } else {
                None
            }
        })
        .collect();
    // The upright lines of the plan, terminal boxes aside: x, bottom, top.
    let upright: Vec<(f64, f64, f64)> = parts
        .iter()
        .filter_map(|p| if let EntityKind::Line(l) = &p.kind { Some((l.a, l.b)) } else { None })
        .filter(|(a, b)| (a.x - b.x).abs() < 1e-6)
        .map(|(a, b)| (a.x, a.y.min(b.y), a.y.max(b.y)))
        .collect();
    let head = |name: &str| texts.iter().filter(|t| t.0 == name).map(|t| t.1).collect::<Vec<_>>();
    let (cable, core) = (head("Cable"), head("Core"));
    let before = [head("Clamp 1 target")[0], head("Clamp 2 wire")[0]];
    assert!(cable.len() == 2 && core.len() == 2, "a Cable and a Core column each side: {cable:?} {core:?}");
    let mut seen = [BTreeSet::new(), BTreeSet::new()];
    for row in laid.rows.iter().filter(|r| r.marks.terminal_block_box.is_some()) {
        let label = row.cells[4].as_str();
        let y = texts.iter().find(|t| t.0 == label && t.1 > core[0] && t.1 < cable[1]).expect("the terminal is printed").2;
        for (side, cells) in [(0, [1, 2]), (1, [7, 8])] {
            let has_core = !row.cells[cells[1]].is_empty();
            let bracket = upright.iter().any(|(x, lo, hi)| *x <= cable[side] && *x > before[side] && *lo < y && y <= *hi + 1e-6);
            assert_eq!(bracket, has_core, "terminal {label}, clamp {}: {:?}", side + 1, row.cells);
            if has_core {
                seen[side].insert(label.to_string());
            }
        }
    }
    let four: BTreeSet<String> = ["1", "2", "3", "4"].map(String::from).into();
    assert_eq!(seen, [four.clone(), four], "both sides of terminals 1 to 4 are cabled, terminal 5 is not");
}

#[test]
fn a_cable_carried_onto_a_further_sheet_is_named_there_too() {
    let (_tmp, mut h, _) = demo_page();
    let xs: Vec<i32> = (0..45).map(|i| 20 + 8 * i).collect();
    for x in &xs {
        h.state_mut().cad.run("place", json!({"symbol": "coil", "at": [x, 250]})).unwrap();
    }
    wires(&mut h, &xs.iter().map(|x| [*x, 245, *x, 150]).collect::<Vec<_>>());
    let s = terminals(&mut h, [15, 165], [380, 165], json!({}));
    h.state_mut().cad.run("cableslash", json!({"from": [15, 210], "to": [380, 210], "tag": "-W91"})).unwrap();
    h.state_mut().cad.run("newpage", json!({"generated": "terminal_blocks", "style": "table", "strip": s.hex()})).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let page = *d.page_order().last().unwrap();
    let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let laid = Laid::of(&d, page, GenKind::TerminalBlocks, Some(&reports));
    assert!(laid.sheets.len() > 1, "the strip runs onto a further sheet");
    for (start, end, _) in &laid.sheets {
        let named = laid.rows[*start..*end].iter().filter(|r| r.cells.get(1).is_some_and(|c| c.starts_with("-W91"))).count();
        assert_eq!(named, 1, "the cable is named once on each sheet");
    }
}

/// How many missing marks a page prints.
fn missing(d: &ecad_model::Document, page: PageId, reports: &ReportModels) -> usize {
    let parts = ecad_engine::pages::generated::parts_of(d, page, Some(reports));
    parts.iter().filter(|p| matches!(&p.kind, EntityKind::Text(t) if t.value == "?")).count()
}

#[test]
fn a_missing_wire_number_is_marked_only_where_one_is_due() {
    let (_tmp, mut h, _) = demo_page();
    h.state_mut().cad.run("setdefault", json!({"key": "wiring.number_auto", "value": "no"})).unwrap();
    let (s, table) = cabled(&mut h);
    h.state_mut().cad.run("newpage", json!({"generated": "terminal_blocks", "style": "graphic", "strip": s.hex()})).unwrap();
    h.run_steps(3);
    let graphic = *doc(&mut h).page_order().last().unwrap();
    // Terminals 1 to 4 are on cable cores, 5 on a wire; none has a number yet.
    let mut marks = Vec::new();
    for (cores, due) in [("no", 1), ("yes", 5)] {
        h.state_mut().cad.run("setdefault", json!({"key": "wiring.number_cores", "value": cores})).unwrap();
        let d = doc(&mut h);
        let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        let laid = Laid::of(&d, table, GenKind::TerminalBlocks, Some(&reports));
        let wires: Vec<[&str; 2]> =
            laid.rows.iter().filter(|r| r.marks.terminal_block_box.is_some()).map(|r| [r.cells[3].as_str(), r.cells[6].as_str()]).collect();
        assert_eq!(wires.len(), 5);
        assert_eq!(wires.iter().filter(|w| **w == ["?", "?"]).count(), due, "cores numbered {cores}: {wires:?}");
        assert_eq!(wires.iter().filter(|w| **w == ["", ""]).count(), 5 - due, "cores numbered {cores}: {wires:?}");
        marks.push((missing(&d, table, &reports), missing(&d, graphic, &reports)));
    }
    // What else the graphic plan misses (each cable's part number) is marked either way.
    let more = [marks[1].0 - marks[0].0, marks[1].1 - marks[0].1];
    assert!(more[0] == more[1] && more[0] > 0, "both plans mark the same numbers: {marks:?}");
}

#[test]
fn the_plans_csv_names_the_cable_and_core_on_each_clamp_and_each_accessorys_part() {
    let (_tmp, mut h, _) = demo_page();
    let (s, _) = cabled(&mut h);
    let mut run = |id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    run("accessory", json!({"strip": s.hex(), "at": "end", "items": ["end_stop"]}));
    run("strippart", json!({"strip": s.hex(), "item": "end_stop", "manufacturer": "Generic", "manufacturer_part_no": "ES-1"}));
    let mut run = |id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    run("strippart", json!({"strip": s.hex(), "item": "feedthrough", "manufacturer": "Generic", "manufacturer_part_no": "TB-2"}));
    let d = doc(&mut h);
    let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let tag = reports.strips.get(s).unwrap().tag.clone();
    let t = reports.terminal_block_plan_csv(None);
    let at = |n: &str| t.headers.iter().position(|x| *x == n).unwrap_or_else(|| panic!("{n}: {:?}", t.headers));
    let rows: Vec<_> = t.rows.iter().filter(|r| r[0].text == tag).collect();
    let cables: Vec<[&str; 2]> = rows
        .iter()
        .filter(|r| r[at("Row")].text == "terminal")
        .map(|r| [r[at("Clamp 1 cable")].text.as_str(), r[at("Clamp 2 cable")].text.as_str()])
        .collect();
    assert_eq!(cables, [["-W91", "-W92"], ["-W91", "-W92"], ["-W91", "-W93"], ["-W91", "-W93"], ["", ""]]);
    for r in &rows {
        for clamp in [1, 2] {
            let cell = |what: &str| r[at(&format!("Clamp {clamp} {what}"))].text.is_empty();
            assert_eq!(cell("cable"), cell("core"), "a core is named with its cable: {r:?}");
        }
    }
    let block = rows.iter().find(|r| r[at("Row")].text == "terminal").unwrap();
    assert_eq!(["Manufacturer", "Manufacturer Part No"].map(|n| block[at(n)].text.as_str()), ["Generic", "TB-2"]);
    assert!(!block[at("Terminal type")].text.is_empty());
    let stop = rows.iter().find(|r| r[at("Row")].text == "accessory").expect("the end stop's line");
    let part = ["Manufacturer", "Manufacturer Part No", "Place"].map(|n| stop[at(n)].text.as_str());
    assert_eq!(part, ["Generic", "ES-1", ""], "its part under the part's own headings");
}

#[test]
fn the_wire_list_marks_a_missing_number_only_where_one_is_due() {
    let (_tmp, mut h, _) = demo_page();
    h.state_mut().cad.run("setdefault", json!({"key": "wiring.number_auto", "value": "no"})).unwrap();
    cabled(&mut h);
    for cores in ["no", "yes"] {
        h.state_mut().cad.run("setdefault", json!({"key": "wiring.number_cores", "value": cores})).unwrap();
        let d = doc(&mut h);
        let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        let t = reports.wire_table();
        let number = t.headers.iter().position(|x| *x == "Wire number").unwrap();
        let mut unnumbered = [0, 0];
        for (r, cells) in reports.wires().iter().zip(&t.rows).filter(|(r, _)| r.wire_number.is_none() && r.busbar.is_none()) {
            let core = !r.cable.is_empty();
            unnumbered[usize::from(core)] += 1;
            let shown = if core && cores == "no" { ecad_model::objects::report::NOT_APPLICABLE } else { "?" };
            assert_eq!(cells[number].text, shown, "cores numbered {cores}: {r:?}");
            assert_eq!(cells[number].flag.is_some(), shown == "?", "it is counted as a gap only where it is one");
        }
        assert!(unnumbered.iter().all(|n| *n > 0), "both a wire and a core have no number: {unnumbered:?}");
    }
}
