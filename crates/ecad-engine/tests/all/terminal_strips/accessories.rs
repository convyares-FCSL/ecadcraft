//! Strip accessories: accessories placed with `accessory`, part data from the
//! strip and the project, the plan, BOM and Checks rows, renumbering, jumper bars made and edited with
//! `jumperbar`, and the update maps. Driven through the commands' JSON forms.
//!
//! Acceptance checks for strip accessories and jumper bars, from outside. They drive only JSON
//! commands, the Jumper tool's inputs and the strip APIs. Defects found are kept as
//! `#[ignore]` probes with the defect named.
//!
//! Jumper bar lines are derived drawing. They are found as page entities mapped to a
//! `Mapped` variant (by its Debug name), so the test does not depend on what
//! the variant is called.

use crate::common::{H, id, pts, sides_of};
use crate::common::{place, reopen, tmp_dir};
use ecad_canvas::Input;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_engine::Persistence;
use ecad_model::Document;
use ecad_model::PageId;
use ecad_model::{ConnectionPointId, DeviceId};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use {ecad_electrical::reports::Group, ecad_electrical::reports::kept::ReportModels};
const STUB: f64 = ecad_electrical::terminal_strips::jumper_bars::STUB_MM;

/// A strip `-X01` of six drawn terminals (1…6, left to right) on six wires, offering `12+2PE`,
/// with fixture A's project parts.
struct F {
    h: H,
    strip: DeviceId,
    terms: Vec<ConnectionPointId>,
}

fn fixture(seed: u64) -> F {
    let mut h = H::numbered(seed);
    h.first_page();
    for i in 0..6 {
        let x = 50.0 + 40.0 * f64::from(i);
        h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [30, 160], "to": [280, 160]})).unwrap();
    let strip: DeviceId = id(&v, "strip");
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    assert_eq!(terms.len(), 6, "{v}");
    h.run("strip", json!({"strip": strip.hex(), "offer": "12+2PE"})).unwrap();
    for (item, number) in [("end_stop", "ES-1"), ("end_plate", "EP-1"), ("partition", "TP-1"), ("marker", "MK-1")] {
        h.run("strippart", json!({"project": true, "item": item, "manufacturer_part_no": number})).unwrap();
    }
    h.run("strip", json!({"project": true, "marker_card": 10})).unwrap();
    F { h, strip, terms }
}

impl F {
    fn acc(&mut self, params: Value) -> Value {
        let mut p = params;
        p["strip"] = json!(self.strip.hex());
        self.h.run("accessory", p).unwrap()
    }

    fn jumper(&mut self, params: Value) -> Value {
        self.h.run("jumperbar", params).unwrap()
    }

    fn plan(&mut self) -> Value {
        self.h.run("stripplan", json!({"strip": self.strip.hex()})).unwrap()["strips"][0].clone()
    }

    fn bom(&mut self) -> Vec<Value> {
        let v = self.h.run("bom", json!({})).unwrap();
        v["rows"].as_array().unwrap().iter().filter(|r| r.get("accessory").is_some()).cloned().collect()
    }

    fn bom_row(&mut self, accessory: &str) -> Option<Value> {
        self.bom().into_iter().find(|r| r["accessory"] == accessory)
    }

    fn prop(&mut self, key: &str) -> Option<String> {
        crate::common::strip_value(&self.h.doc(), self.strip, key)
    }

    fn same_as_built(&mut self) {
        let (kept, built) = self.h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
        assert!(kept.strips == built.strips, "strips differ:\nkept {:#?}\nbuilt {:#?}", kept.strips.strips, built.strips.strips);
        self.h.checks_as_built("strips");
        assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
        assert_eq!(kept.terminal_block_table(None), built.terminal_block_table(None));
    }

    fn same_net(&mut self, a: usize, b: usize) -> bool {
        let doc = self.h.doc();
        let c = doc.connectivity();
        let (x, y) = (doc.ends_at(self.terms[a]), doc.ends_at(self.terms[b]));
        let (Some((wa, _)), Some((wb, _))) = (x.first(), y.first()) else { return false };
        c.net_of_conductor(*wa).is_some() && c.net_of_conductor(*wa) == c.net_of_conductor(*wb)
    }

    fn number(&mut self, i: usize) -> Option<String> {
        let doc = self.h.doc();
        let (w, _) = *doc.ends_at(self.terms[i]).first()?;
        doc.wires()[&w].number_text().map(str::to_string)
    }
}

fn kinds(plan: &Value) -> Vec<String> {
    plan["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| match r["kind"].as_str().unwrap() {
            "accessory" => format!("{}@{}", r["accessory"].as_str().unwrap(), r["gap"].as_str().unwrap()),
            _ => r["label"].as_str().unwrap().to_string(),
        })
        .collect()
}

/// Nothing placed shows nothing; ends, a partition and markers each one transaction, in
/// position order, on the BOM per part; `u` removes them.
#[test]
fn placed_accessories_in_the_plan_and_on_the_bom() {
    let mut f = fixture(0x30_01);
    let plan = f.plan();
    assert!(kinds(&plan).iter().all(|k| !k.contains('@')), "A: no gap rows: {plan}");
    assert!(f.bom().is_empty(), "A: no accessory rows");
    let off = f.h.run("stripplan", json!({"strip": f.strip.hex(), "accessories": false})).unwrap();
    let row = &off["strips"][0]["rows"][0];
    assert_eq!(row["kind"], json!("terminal_block"), "without accessories, only terminal block rows: {row}");
    assert!(row.get("marker").is_none() && row.get("jumper_bars").is_none(), "no accessory fields: {row}");
    // End stops and end plates.
    let head = f.h.head();
    f.acc(json!({"at": "start", "items": ["end_stop"]}));
    f.acc(json!({"at": "end", "items": ["end_plate", "end_stop"]}));
    assert_eq!(f.h.head(), head + 2, "two transactions");
    let k = kinds(&f.plan());
    assert_eq!(k.first().map(String::as_str), Some("end_stop@start"));
    assert_eq!(k.get(k.len() - 2..).unwrap(), ["end_plate@end", "end_stop@end"]);
    assert_eq!(f.bom_row("end_stop").unwrap()["qty"], 2);
    assert_eq!(f.bom_row("end_stop").unwrap()["manufacturer_part_no"], "ES-1");
    assert_eq!(f.bom_row("end_plate").unwrap()["qty"], 1);
    f.same_as_built();
    f.h.cmdline("u");
    assert_eq!(f.prop("end"), None, "u removes the last");
    assert_eq!(f.bom_row("end_stop").unwrap()["qty"], 1);
    // A partition.
    let v = f.acc(json!({"at": "4", "add": ["partition"]}));
    assert_eq!(v["message"], "Partition after -X01:4.", "{v}");
    let k = kinds(&f.plan());
    let at4 = k.iter().position(|x| x == "4").unwrap();
    assert_eq!(k[at4 + 1], "partition@4");
    assert_eq!(f.bom_row("partition").unwrap()["manufacturer_part_no"], "TP-1");
    f.acc(json!({"at": "4", "items": null}));
    assert_eq!(f.prop("after.4"), None);
    // Markers on 1…12 in one transaction; cards of 10.
    let head = f.h.head();
    let at: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
    let v = f.acc(json!({"at": at, "on": true, "items": ["marker"]}));
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(v["message"], "Markers on -X01:1\u{2026}12.", "{v}");
    let plan = f.plan();
    let marked = plan["rows"].as_array().unwrap().iter().filter(|r| r["marker"] == true).count();
    assert_eq!(marked, 12);
    assert_eq!(plan["accessories"]["marker"], 12);
    let m = f.bom_row("marker").unwrap();
    assert_eq!((m["qty"].clone(), m["description"].clone()), (json!(2), json!("Marker card \u{d7}10")), "{m}");
    f.h.run("strippart", json!({"project": true, "item": "marker", "manufacturer_part_no": null})).unwrap();
    assert!(f.bom_row("marker").is_none(), "markers only with a part number");
    let checks = f.h.run("checks", json!({"kinds": ["required-blank"]})).unwrap();
    assert!(checks.to_string().contains("12 strip accessories have no Manufacturer Part No"), "{checks}");
    f.same_as_built();
}

/// A test plug, a shield clamp and a part of one's own stand where they are put, each with its name on the plan and the
/// sheet, and are bought once each under their own part; the reader refuses a name that is none.
#[test]
fn other_rail_parts_are_placed_shown_and_bought() {
    let mut f = fixture(0x30_41);
    f.acc(json!({"at": "2", "add": ["test_plug"]}));
    f.acc(json!({"at": "4", "add": ["Shield clamp", "custom:Cable foot"]}));
    f.acc(json!({"at": "end", "add": ["custom:Cable foot"]}));
    let placed: Vec<String> = f.plan()["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "accessory")
        .map(|r| format!("{} {}", r["gap"].as_str().unwrap(), r["accessory"].as_str().unwrap()))
        .collect();
    assert_eq!(placed, ["2 test_plug", "4 shield_clamp", "4 custom:Cable foot", "end custom:Cable foot"]);
    let strip = f.strip.hex();
    for (item, number) in [("test_plug", "PS-1"), ("shield_clamp", "SK-1"), ("custom:Cable foot", "CF-1")] {
        f.h.run("strippart", json!({"strip": strip, "item": item, "manufacturer_part_no": number})).unwrap();
    }
    for (accessory, number, qty) in [("test_plug", "PS-1", 1), ("shield_clamp", "SK-1", 1), ("custom:Cable foot", "CF-1", 2)] {
        let row = f.bom_row(accessory).unwrap_or_else(|| panic!("{accessory} is bought"));
        assert_eq!((&row["manufacturer_part_no"], &row["qty"]), (&json!(number), &json!(qty)), "{row}");
    }
    f.same_as_built();
    for style in ["graphic", "table"] {
        let page: PageId = id(&f.h.run("newpage", json!({"generated": "terminal_blocks", "style": style, "strip": strip})).unwrap(), "page");
        let kept = f.h.cfg(|p| p.reports().clone());
        let parts = ecad_engine::pages::generated::parts_of(&f.h.doc(), page, Some(&kept));
        let has = |s: &str| parts.iter().any(|p| matches!(&p.kind, EntityKind::Text(t) if t.value == s));
        for name in ["test plug", "shield clamp", "Cable foot"] {
            assert!(has(name), "{name} is drawn on the {style} page");
        }
        assert!(!has("[ ]"), "a {style} row says what the part is");
    }
    f.acc(json!({"at": "4", "remove": ["custom:Cable foot"]}));
    assert_eq!(f.bom_row("custom:Cable foot").unwrap()["qty"], 1);
    f.same_as_built();
    for bad in ["custom:", "custom:two\nlines", "clip"] {
        let e = f.h.run("accessory", json!({"strip": strip, "at": "1", "add": [bad]})).unwrap_err();
        assert!(e.contains("is not an accessory"), "{e}");
        assert!(serde_json::from_value::<ecad_model::objects::devices::GapItem>(json!(bad)).is_err());
    }
}

/// Renumbering moves `acc.after.*`, `acc.on.*` and rewrites jumper bars, in the same transaction;
/// the preview lists them; `u` restores all.
#[test]
fn renumbering_moves_accessory_keys_and_jumper_bars() {
    let mut f = fixture(0x30_02);
    f.acc(json!({"at": "4", "add": ["partition"]}));
    f.acc(json!({"at": "2", "on": true, "items": ["marker"]}));
    f.jumper(json!({"strip": f.strip.hex(), "positions": "1-4"}));
    let pv = f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 3, "preview": true})).unwrap();
    let lines = pv["accessories"].to_string();
    assert!(lines.contains("partition after 4 \u{2192} after 6"), "{pv}");
    assert!(lines.contains("jumper bar 1-4 \u{2192} 3-6"), "{pv}");
    let head = f.h.head();
    f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "start": 3})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(f.prop("after.6").as_deref(), Some("partition"));
    assert_eq!(f.prop("after.4"), None);
    assert_eq!(f.prop("on.4").as_deref(), Some("marker"));
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("3-6"));
    assert!(f.same_net(0, 3) && !f.same_net(0, 4), "the jumper bar joins the same terminals");
    f.same_as_built();
    f.h.cmdline("u");
    assert_eq!(f.prop("after.4").as_deref(), Some("partition"));
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("1-4"));
}

/// Lowering the offer leaves an accessory on the rail where it is; the jumper bar checks have working fixes.
#[test]
fn checks_rows_have_working_fixes() {
    let mut f = fixture(0x30_03);
    f.acc(json!({"at": "11", "add": ["partition"]}));
    f.h.run("strip", json!({"strip": f.strip.hex(), "offer": "8"})).unwrap();
    assert_eq!((f.prop("after.11"), f.prop("after.8").as_deref()), (None, Some("partition")), "it is after the last position now");
    // A jumper bar across a partition; split it there.
    f.acc(json!({"at": "4", "add": ["partition"]}));
    f.jumper(json!({"strip": f.strip.hex(), "positions": "3-5"}));
    let v = f.h.run("checks", json!({"kinds": ["jumper-bar-across-partition"]})).unwrap();
    assert!(v.to_string().contains("-X01: jumper bar 3-5 crosses the partition after 4"), "{v}");
    let fixes = f.h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let fix = p
            .checks()
            .sorted(&doc)
            .into_iter()
            .find(|c| c.kind == ecad_electrical::checks::Kind::JumperBarAcrossPartition)
            .and_then(|c| c.fix)
            .unwrap();
        ecad_electrical::reports::accessory_fix_commands(&doc, p.derived().plc(&doc), fix)
    });
    assert_eq!(fixes[0].0, "Split jumper bar at 4");
    f.jumper(json!({"jumper_bar": {"strip": f.strip.hex(), "n": 1}, "positions": "3-6"}));
    let head = f.h.head();
    f.h.run(fixes[0].1, fixes[0].2.clone()).unwrap();
    assert_eq!(f.h.head(), head + 1, "Split is one transaction");
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("3-4"));
    assert_eq!(f.prop("jumper_bar.2").as_deref(), Some("5-6"));
    // A jumper bar naming missing positions: drop them.
    f.h.run("jumperbar", json!({"strip": f.strip.hex(), "positions": "7-15"})).unwrap();
    let v = f.h.run("checks", json!({"kinds": ["jumper-bar-orphan"]})).unwrap();
    assert!(v.to_string().contains("names 15, which -X01 does not have"), "{v}");
    f.jumper(json!({"jumper_bar": {"strip": f.strip.hex(), "n": 3}, "drop_missing": true}));
    assert_eq!(f.prop("jumper_bar.3").as_deref(), Some("7-8"));
    f.same_as_built();
}

/// Jumper bars join nets with one wire number in one transaction; extend, shorten, split and
/// delete are one transaction each; bars per jumper bar.
#[test]
fn jumper_bars_make_one_net_and_count_bars() {
    let mut f = fixture(0x30_04);
    let head = f.h.head();
    let v = f.jumper(json!({"connection_points": [f.terms[0].hex(), f.terms[3].hex()]}));
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(v["positions"], "1-4", "{v}");
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("1-4"));
    assert!(f.same_net(0, 3) && f.same_net(1, 2) && !f.same_net(0, 4));
    assert_eq!(f.number(0), f.number(3), "one wire number");
    let tx = f.h.p(|p| p.ledger.log().last().map(|t| t.ops.len()).unwrap_or(0));
    assert!(tx > 1, "the numbering pass's ops are in the jumper bar's transaction");
    let skip = f.jumper(json!({"strip": f.strip.hex(), "positions": "7, 9, 11", "skip": true}));
    assert_eq!(skip["jumper_bar"], 2);
    let plan = f.plan();
    let jumper_bars = plan["jumper_bars"].as_array().unwrap();
    assert_eq!(jumper_bars.len(), 2);
    // Extend, shorten (an inner position makes a skip), split, delete.
    let n1 = json!({"strip": f.strip.hex(), "n": 1});
    for (params, want) in [
        (json!({"jumper_bar": n1, "add": "5-8"}), Some("1-8")),
        (json!({"jumper_bar": n1, "remove": "5"}), Some("1-4, 6-8")),
        (json!({"jumper_bar": n1, "split_at": "2"}), Some("1-2")),
    ] {
        let head = f.h.head();
        f.jumper(params);
        assert_eq!(f.h.head(), head + 1);
        assert_eq!(f.prop("jumper_bar.1").as_deref(), want);
    }
    assert_eq!(f.prop("jumper_bar.3").as_deref(), Some("3-4, 6-8"), "the split's second part");
    f.h.cmdline("u");
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("1-4, 6-8"));
    assert_eq!(f.prop("jumper_bar.3"), None);
    // Bars. Jumper bar 1-12 is 12 positions: 2 bars of 10; jumper.bar 4 → 3.
    f.h.run("jumperbar", json!({"jumper_bar": {"strip": f.strip.hex(), "n": 1}, "positions": "1-12"})).unwrap();
    let bars = |f: &mut F| f.plan()["jumper_bars"].as_array().unwrap().iter().find(|l| l["jumper_bar"] == 1).unwrap()["bars"].clone();
    assert_eq!(bars(&mut f), 2);
    f.h.run("strip", json!({"strip": f.strip.hex(), "bar_length": 4})).unwrap();
    assert_eq!(bars(&mut f), 3);
    // The strip's jumper part (with none, jumper bar 1 names nothing to buy and has no row).
    f.h.run("strippart", json!({"strip": f.strip.hex(), "item": "jumper_bar", "manufacturer_part_no": "JB-10"})).unwrap();
    f.h.run("strippart", json!({"strip": f.strip.hex(), "jumper_bar": 2, "manufacturer_part_no": "JB-10-BU"})).unwrap();
    let rows: Vec<Value> = f.bom().into_iter().filter(|r| r["accessory"] == "jumper_bar").collect();
    assert_eq!(rows.len(), 2, "a jumper bar's own part gives its own row: {rows:?}");
    let delete = f.jumper(json!({"jumper_bar": n1, "delete": true}));
    assert_eq!(delete["message"], "Deleted jumper bar -X01 1-12.");
    assert!(!f.same_net(0, 3));
    f.same_as_built();
}

/// A strip property reaches that strip's checks; a project default those of the strips inheriting it.
#[test]
fn accessory_edits_reach_the_checks_of_the_strips_they_are_about() {
    let mut f = fixture(0x30_05);
    // A second strip with its own end stop part, and nothing placed.
    let mut xs = Vec::new();
    for i in 0..2 {
        let x = 350.0 + 40.0 * f64::from(i);
        f.h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap();
        xs.push(x);
    }
    let v = f.h.run("terminalblocks", json!({"from": [330, 160], "to": [420, 160]})).unwrap();
    let x2: DeviceId = id(&v, "strip");
    f.h.run("strippart", json!({"strip": x2.hex(), "item": "end_stop", "manufacturer_part_no": "OWN"})).unwrap();
    f.h.run("accessory", json!({"strip": x2.hex(), "at": "start", "items": ["end_stop"]})).unwrap();
    f.acc(json!({"at": "start", "items": ["end_stop"]}));
    f.h.cfg(|p| {
        p.checks();
    });
    f.h.run("accessory", json!({"strip": f.strip.hex(), "at": "2", "items": ["partition"]})).unwrap();
    f.same_as_built();
    f.h.run("strippart", json!({"project": true, "item": "end_stop", "manufacturer_part_no": "ES-2"})).unwrap();
    assert_eq!(f.bom_row("end_stop").unwrap()["manufacturer_part_no"], "ES-2");
    f.h.run("strippart", json!({"project": true, "item": "partition", "manufacturer": "M"})).unwrap();
    f.h.wire_pp(&[(500.0, 50.0), (550.0, 50.0)]).unwrap();
    f.same_as_built();
}

/// Hostile values are refused in words or listed by Checks, never a panic.
#[test]
fn hostile_accessory_and_jumper_bar_values_are_refused_in_words() {
    let mut f = fixture(0x30_06);
    let s = f.strip.hex();
    let refused = |f: &mut F, cmd: &str, p: Value| {
        let e = f.h.run(cmd, p.clone()).expect_err(&format!("{cmd} {p} should be refused"));
        assert!(!e.is_empty() && e.chars().next().is_some_and(|c| c.is_uppercase() || c == '"' || c == '`' || c == '-'), "{e}");
    };
    refused(&mut f, "accessory", json!({"strip": s, "at": "9".repeat(10_000), "items": ["partition"]}));
    refused(&mut f, "accessory", json!({"strip": s, "at": "start", "items": "end_stop,".repeat(1000)}));
    refused(&mut f, "accessory", json!({"strip": s, "at": "start", "items": ["marker"]}));
    refused(&mut f, "accessory", json!({"strip": s, "at": "4", "on": true, "items": "partition"}));
    refused(&mut f, "strip", json!({"strip": s, "marker_card": 0}));
    refused(&mut f, "strip", json!({"strip": s, "bar_length": 0}));
    let at: Vec<String> = (0..5000).map(|n| n.to_string()).collect();
    refused(&mut f, "accessory", json!({"strip": s, "at": at, "on": true, "items": ["marker"]}));
    refused(&mut f, "accessory", json!({"strip": s, "at": "15", "add": ["partition"]}));
    refused(&mut f, "jumperbar", json!({"jumper_bar": {"strip": s, "n": 0}, "positions": "1-4"}));
    refused(&mut f, "jumperbar", json!({"jumper_bar": {"strip": s, "n": 1000}, "positions": "1-4"}));
    refused(&mut f, "jumperbar", json!({"strip": s, "positions": "4"}));
    refused(&mut f, "jumperbar", json!({"strip": s, "positions": "4"}));
    // A jumper bar past the strip is kept and listed by Checks.
    f.h.run("jumperbar", json!({"strip": s, "positions": "1-99999"})).unwrap();
    let v = f.h.run("checks", json!({"kinds": ["jumper-bar-orphan"]})).unwrap();
    assert!(v.to_string().contains("99999"), "{v}");
    // Keys on a device that is not a strip.
    // Terminal 1 splits its line's wire in two; the device at the far end of either.
    let doc = f.h.doc();
    let far = doc.ends_at(f.terms[0]).into_iter().find_map(|(w, _)| {
        doc.wires()[&w].ends.iter().find_map(|t| {
            let c = doc.connection_points()[t].device().unwrap();
            (c != f.strip).then_some(c)
        })
    });
    assert!(far.is_some(), "a wire from terminal 1 to another device");
    if let Some(c) = far {
        // The fixture's far end is a point of a plain device: name it, as a drawn one is.
        f.h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": "-A9"})).unwrap();
        refused(&mut f, "accessory", json!({"strip": c.hex(), "at": "start", "items": ["end_stop"]}));
    }
    let coil = f.h.run("place", json!({"symbol": "coil", "at": [500, 200]})).unwrap();
    let k1: DeviceId = id(&coil, "device");
    refused(&mut f, "jumperbar", json!({"strip": k1.hex(), "positions": "1-2"}));
    refused(&mut f, "accessory", json!({"strip": k1.hex(), "at": "start", "items": ["end_stop"]}));
    f.same_as_built();
}

/// The jumper bar line is drawn from the jumper bar on the page: through the terminals shown, with a
/// stub where the jumper bar goes on to positions not shown here; a jumper bar edit redraws it.
#[test]
fn jumper_bar_lines_are_drawn_from_the_jumper_bar() {
    let mut f = fixture(0x30_07);
    let page = f.h.first_page();
    f.jumper(json!({"strip": f.strip.hex(), "positions": "1-4"}));
    let parts = |f: &mut F| f.h.p(|p| ecad_electrical::terminal_strips::jumper_bars::parts_on_page(p.ledger.document(), page));
    let v = parts(&mut f);
    // Side by side on one row (40 mm apart, nothing between): their pieces join into one line, 1 to 4.
    assert_eq!(v.len(), 1, "one line through 1-4, no stub: {v:?}");
    assert!(v.iter().all(|s| (s.a.y - s.b.y).abs() < 1e-9), "a horizontal row");
    // 5-8: 5 and 6 are drawn here, 7 and 8 are spare: a stub past 6, on another line than 1-4, which ends beside 5.
    f.jumper(json!({"strip": f.strip.hex(), "positions": "5-8"}));
    let v = parts(&mut f);
    let two: Vec<_> = v.iter().filter(|s| s.n == 2 && s.dot.is_none()).collect();
    assert_eq!(two.len(), 1, "5-6 and the stub past 6, one line: {two:?}");
    let x6 = centre(&mut f.h, page, f.terms[5]).x;
    assert!(v.iter().filter(|s| s.n == 1).all(|s| (s.a.y - two[0].a.y).abs() > 1.0), "1-4 and 5-8 never read as one bar: {v:?}");
    assert!(two.iter().any(|s| (s.b.x - (x6 + ecad_electrical::terminal_strips::jumper_bars::STUB_MM)).abs() < 1e-6), "{two:?}");
    // A skip jumper bar over 1-4 runs on a line of its own above the row, with a dot on 2 and 4 alone.
    f.jumper(json!({"strip": f.strip.hex(), "positions": "2, 4", "skip": true}));
    let v = parts(&mut f);
    let (at2, at4) = (centre(&mut f.h, page, f.terms[1]), centre(&mut f.h, page, f.terms[3]));
    let three: Vec<_> = v.iter().filter(|s| s.n == 3).collect();
    assert!(three.iter().all(|s| s.a.y == s.b.y && s.a.y > at2.y + 1.0), "{v:?}");
    assert!(three.iter().filter(|s| s.dot.is_none()).all(|s| v.iter().all(|o| o.n == 3 || o.a.y != s.a.y || o.a.x > at4.x)), "{v:?}");
    let dots: std::collections::BTreeSet<i64> = three.iter().filter(|s| s.dot.is_some()).map(|s| s.a.x.round() as i64).collect();
    assert_eq!(dots, [at2.x, at4.x].map(|x| x.round() as i64).into(), "{v:?}");
    // The page as projected shows them, and verify mode agrees.
    f.h.check();
    let lines = f.h.p(|p| p.pages.get(&page).map(|v| v.map.clone()));
    assert!(lines.is_some());
}

/// Drawn 1, 2 and 5, offer 6, `jumper_bar.1 = 2-3`; renumbering 5 to 3 must not let the moved
/// terminal join jumper bar 1 silently, and colliding places merge.
#[test]
fn renumbering_onto_a_spare_position_in_a_jumper_bar() {
    let mut h = H::new(0x30_08);
    h.first_page();
    for x in [50.0, 90.0, 130.0] {
        h.run("wire", json!({"points": pts(&[(x, 220.0), (x, 100.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [30, 160], "to": [150, 160]})).unwrap();
    let strip: DeviceId = id(&v, "strip");
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    // Every side of the third terminal takes label 5.
    let doc = h.doc();
    let mut ops = Vec::new();
    for side in sides_of(&doc, terms[2]) {
        let before = doc.connection_points()[&side].clone();
        let mut after = before.clone();
        after.label = Some("5".parse().unwrap());
        ops.push(ecad_model::Op::RemoveConnectionPoint { id: side, connection_point: before });
        ops.push(ecad_model::Op::AddConnectionPoint { id: side, connection_point: after });
    }
    h.cfg(|p| p.ledger.commit(ecad_model::Author::User, "label 5", ops)).unwrap();
    let mut f = F { h, strip, terms };
    f.h.run("strip", json!({"strip": strip.hex(), "offer": "6"})).unwrap();
    f.h.run("jumperbar", json!({"strip": strip.hex(), "positions": "2-3"})).unwrap();
    f.acc(json!({"at": "3", "items": ["end_plate"]}));
    f.acc(json!({"at": "5", "items": ["partition"]}));
    let pv = f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all", "preview": true})).unwrap();
    let lines = pv["accessories"].to_string();
    assert!(lines.contains("jumper bar 2-3 removed (3 now drawn by a renumbered terminal)"), "{pv}");
    assert!(lines.contains("partition after 5 → after 3"), "{pv}");
    let head = f.h.head();
    f.h.run("renumber", json!({"kind": "terminal_blocks", "scope": "all"})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    assert_eq!(f.h.doc().connection_points()[&f.terms[2]].label.as_deref(), Some("3"));
    assert_eq!(f.prop("jumper_bar.1"), None, "the jumper bar is not silently extended to the moved terminal");
    assert!(!f.same_net(1, 2));
    assert_eq!(f.prop("after.3").as_deref(), Some("end_plate,partition"), "merged, nothing lost");
    f.same_as_built();
}

/// Both halves keep the jumper bar's own part; a side of one position is refused in words.
#[test]
fn split_keeps_the_part_and_never_drops_a_side() {
    let mut f = fixture(0x30_09);
    let s = f.strip.hex();
    f.jumper(json!({"strip": s, "positions": "1-4"}));
    f.h.run("strippart", json!({"strip": s, "jumper_bar": 1, "manufacturer_part_no": "JB-RD"})).unwrap();
    let head = f.h.head();
    let e = f.h.run("jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "split_at": "3"})).unwrap_err();
    assert!(e.contains("would leave 4 alone") && e.contains("Shorten"), "{e}");
    assert_eq!(f.h.head(), head);
    f.jumper(json!({"jumper_bar": {"strip": s, "n": 1}, "split_at": "2"}));
    assert_eq!(f.prop("jumper_bar.1").as_deref(), Some("1-2"));
    assert_eq!(f.prop("jumper_bar.2").as_deref(), Some("3-4"));
    assert_eq!(f.prop("jumper_bar.2.manufacturer_part_no").as_deref(), Some("JB-RD"));
    f.same_as_built();
}

struct A {
    h: H,
    page: PageId,
    x1: DeviceId,
    /// `-X01:1…4` at x 100, 150, 200, 250 on y 170.
    t: [ConnectionPointId; 4],
    coil: DeviceId,
}

/// Fixture T with its strip, bridge and offer: `-X01:1…4` on the first page, a wire bridge 3–4,
/// `terminals 12+2PE`, one PE terminal. `parts` adds fixture A's project defaults.
fn fixture_json(seed: u64, parts: bool) -> A {
    let mut h = H::numbered(seed);
    let page = h.first_page();
    h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 150], [400, 280]]})).unwrap();
    h.run("locationbox", json!({"location": "+FIELD", "corners": [[20, 20], [400, 140]]})).unwrap();
    let k1: DeviceId = id(&place(&mut h, "coil", (100.0, 220.0)), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", (150.0, 220.0)), "device");
    h.run("place", json!({"symbol": "no", "at": [200, 220], "device": k1.hex()})).unwrap();
    h.run("place", json!({"symbol": "no", "at": [250, 220], "device": k2.hex()})).unwrap();
    place(&mut h, "motor3", (105.0, 50.0));
    place(&mut h, "pbno", (250.0, 60.0));
    let routes = [
        vec![(100.0, 215.0), (100.0, 60.0)],
        vec![(150.0, 215.0), (150.0, 100.0), (105.0, 100.0), (105.0, 60.0)],
        vec![(200.0, 215.0), (200.0, 95.0), (110.0, 95.0), (110.0, 60.0)],
        vec![(250.0, 215.0), (250.0, 65.0)],
    ];
    for r in &routes {
        h.run("wire", json!({"points": pts(r)})).unwrap();
    }
    let v = h.run("cableslash", json!({"from": [90, 120], "to": [260, 120], "tag": "-W01"})).unwrap();
    let cable: ecad_model::CableId = id(&v, "cable");
    h.run("setprop", json!({"cable": cable.hex(), "key": "cores", "value": "YSLY-JZ 7G1.5"})).unwrap();
    let v = h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let t: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    assert_eq!(t.len(), 4, "{v}");
    h.run("bridge", json!({"from": t[2].hex(), "to": t[3].hex()})).unwrap();
    h.run("strip", json!({"strip": x1.hex(), "offer": "12+2PE"})).unwrap();
    h.run("place", json!({"symbol": "terminal_block_pe", "at": [360, 250], "device": x1.hex()})).unwrap();
    if parts {
        for (item, number) in [("end_stop", "ES-1"), ("end_plate", "EP-1"), ("partition", "TP-1"), ("marker", "MK-1")] {
            h.run("strippart", json!({"project": true, "item": item, "manufacturer_part_no": number})).unwrap();
        }
        h.run("strip", json!({"project": true, "marker_card": 10})).unwrap();
    }
    let coil = k1;
    A { h, page, x1, t: [t[0], t[1], t[2], t[3]], coil }
}

/// A second strip `-X02:1,2` on two wires of its own (x 320, 330).
fn second_strip(h: &mut H) -> (DeviceId, Vec<ConnectionPointId>) {
    for x in [320.0, 330.0] {
        h.run("wire", json!({"points": pts(&[(x, 270.0), (x, 160.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [310, 200], "to": [340, 200]})).unwrap();
    (id(&v, "strip"), v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect())
}

fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| {
        let kept = p.reports().clone();
        (kept, ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK))
    });
    assert!(kept.strips == built.strips, "strips differ from a rebuild");
    h.checks_as_built("strips");
    assert_eq!(kept.bom_table(Group::Location), built.bom_table(Group::Location));
    assert_eq!(kept.bom_table(Group::Part), built.bom_table(Group::Part));
    assert_eq!(kept.wire_table(), built.wire_table());
}

fn model_parts(d: &Document) -> impl PartialEq + std::fmt::Debug + '_ {
    (d.devices(), d.connection_points(), d.wires(), d.cables(), d.pages(), d.page_order(), d.representations(), d.items(), d.display())
}

/// One write: exactly one transaction; `u` gives back the document before it and `redo` the one
/// after it; the kept strips and reports equal a rebuild after each step.
fn step(h: &mut H, cmd: &str, params: Value) -> Value {
    let before = h.doc();
    let head = h.head();
    let v = h.run(cmd, params.clone()).unwrap_or_else(|e| panic!("{cmd} {params}: {e}"));
    assert_eq!(h.head(), head + 1, "{cmd} {params}: one transaction ({v})");
    let after = h.doc();
    same_as_built(h);
    h.cmdline("u");
    assert_eq!(model_parts(&h.doc()), model_parts(&before), "{cmd} {params}: undo");
    same_as_built(h);
    h.run("redo", Value::Null).unwrap();
    assert_eq!(model_parts(&h.doc()), model_parts(&after), "{cmd} {params}: redo");
    same_as_built(h);
    v
}

/// The device's properties, with a strip's jumper bars as `jumper_bar.<n>` (positions) and `jumper_bar.<n>.manufacturer_part_no`.
fn props(h: &mut H, c: DeviceId) -> BTreeMap<String, String> {
    let doc = h.doc();
    let d = &doc.devices()[&c];
    let mut out: BTreeMap<String, String> = d.properties.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    let strip = d.device_type.as_strip();
    for (s, (n, j)) in strip.into_iter().flat_map(|s| s.jumper_bars.iter().map(move |j| (s, j))) {
        out.insert(format!("jumper_bar.{n}"), s.positions_of(j).text());
        if let Some(p) = j.part.as_ref().and_then(|p| p.manufacturer_part_no()) {
            out.insert(format!("jumper_bar.{n}.manufacturer_part_no"), p.to_string());
        }
    }
    out
}

/// What is on strip `c`'s rail, in order: each block's label, each accessory's word.
fn rail(doc: &Document, c: DeviceId) -> Vec<String> {
    let of = |i: &ecad_model::objects::devices::StripItem| match i.as_accessory() {
        Some(a) => a.item.to_string(),
        None => i.as_block().unwrap().label.to_string(),
    };
    doc.devices()[&c].device_type.as_strip().unwrap().items.iter().map(of).collect()
}

fn prop(h: &mut H, c: DeviceId, key: &str) -> Option<String> {
    crate::common::strip_value(&h.doc(), c, key)
}

/// A jumper bar or accessory value without spaces, for comparing canonical forms.
fn squash(v: Option<String>) -> Option<String> {
    v.map(|s| s.chars().filter(|c| !c.is_whitespace()).collect())
}

fn plan(h: &mut H, strip: DeviceId) -> Value {
    h.run("stripplan", json!({"strip": strip.hex()})).unwrap()["strips"][0].clone()
}

/// The gap rows of a strip's plan, in order: (accessory, gap).
fn gap_rows(plan: &Value) -> Vec<(String, String)> {
    plan["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "accessory")
        .map(|r| (r["accessory"].as_str().unwrap_or("?").to_string(), r["gap"].as_str().unwrap_or("?").to_string()))
        .collect()
}

/// Each row in order as `T:<label>` or `A:<accessory>`.
fn row_seq(plan: &Value) -> Vec<String> {
    plan["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            if r["kind"] == "accessory" {
                format!("A:{}", r["accessory"].as_str().unwrap_or("?"))
            } else {
                format!("T:{}", r["label"].as_str().unwrap_or("?"))
            }
        })
        .collect()
}

fn qty(v: &Value) -> u64 {
    v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())).unwrap_or(0)
}

/// BOM rows (by location) whose part number is `part`.
fn bom_rows(h: &mut H, part: &str) -> Vec<Value> {
    let bom = h.run("bom", json!({"limit": 5000})).unwrap();
    bom["rows"].as_array().unwrap().iter().filter(|r| r["manufacturer_part_no"] == part).cloned().collect()
}

fn bom_qty(h: &mut H, part: &str) -> u64 {
    bom_rows(h, part).iter().map(|r| qty(&r["qty"])).sum()
}

fn checks_of(h: &mut H, kind: &str) -> Vec<Value> {
    let v = h.run("checks", json!({"kinds": [kind]})).unwrap();
    v["checks"].as_array().cloned().unwrap_or_default()
}

/// Every Checks row of `kind` carries a fix or a go-to (an object it points at).
/// The required-blank row of strip accessories without a part number.
fn accessory_rows(h: &mut H) -> Vec<Value> {
    checks_of(h, "required-blank")
        .into_iter()
        .filter(|r| r.to_string().contains("strip accessor") && r.to_string().contains("no Manufacturer Part No"))
        .collect()
}

fn rows_have_a_way_out(h: &mut H, kind: &str) {
    let rows = ecad_engine::checks::all(&h.doc(), 1e-6);
    let mine: Vec<_> = rows.iter().filter(|c| c.kind.name() == kind).collect();
    assert!(!mine.is_empty(), "no {kind} row");
    for c in mine {
        assert!(c.fix.is_some() || c.object != ecad_electrical::checks::Object::None, "{kind} row without a fix or go-to: {c:?}");
    }
}

fn net_number(h: &mut H, t: ConnectionPointId) -> Value {
    h.run("net", json!({"connection_point": t.hex()})).unwrap()["number"].clone()
}

fn click(h: &mut H, at: ecad_model::Pt) -> ecad_canvas::Result<()> {
    let p = Vec2::new(at.x, at.y);
    h.s.cursor = p;
    h.s.input(Input::Point(p))
}

fn prompt(h: &H) -> String {
    h.s.current_prompt().map(|p| p.display()).unwrap_or_default()
}

fn last_echo(h: &H) -> String {
    h.s.log.last().cloned().unwrap_or_default()
}

/// `Mapped` variants of the ordinary drawing; any other variant on a page is accessory or jumper bar drawing.
const OLD_MAPPED: [&str; 9] = ["Item(", "Marker(", "Fan(", "RefText(", "Tag(", "Label(", "Frame(", "DeviceReference(", "Tee("];

struct Drawn {
    handle: ecad_canvas::doc::Handle,
    linetype: String,
    pts: Vec<(f64, f64)>,
}

/// The jumper bar lines on `page` (the page must be open).
fn jumper_bar_lines(h: &mut H, page: PageId) -> Vec<Drawn> {
    h.activate(page);
    let ents = h.pv(|p, pg| pg.entities_of(p, page));
    let mut out = Vec::new();
    for e in ents {
        let Some(m) = h.mapped(page, e.handle) else { continue };
        let name = format!("{m:?}");
        if OLD_MAPPED.iter().any(|k| name.starts_with(k)) {
            continue;
        }
        let pts = match &e.kind {
            EntityKind::Line(l) => vec![(l.a.x, l.a.y), (l.b.x, l.b.y)],
            EntityKind::LwPolyline(p) => p.vertices.iter().map(|v| (v.p.x, v.p.y)).collect(),
            _ => continue,
        };
        out.push(Drawn { handle: e.handle, linetype: e.common.linetype.clone(), pts });
    }
    out
}

/// Where a jumper bar line meets terminal `t` on `page`: the west point of its circle (its leftmost side).
/// A terminal's circle centre on `page`: the middle of its side points.
fn centre(h: &mut H, page: PageId, t: ConnectionPointId) -> ecad_model::Pt {
    let doc = h.doc();
    let sides = sides_of(&doc, t);
    let pts: Vec<ecad_model::Pt> = ecad_model::connectivity::derive::connection_point_positions(&doc, page)
        .into_iter()
        .filter(|(x, _, _)| sides.contains(x))
        .map(|(_, _, p)| p)
        .collect();
    assert!(!pts.is_empty(), "terminal shown");
    let n = pts.len() as f64;
    ecad_model::Pt::new(pts.iter().map(|p| p.x).sum::<f64>() / n, pts.iter().map(|p| p.y).sum::<f64>() / n)
}

fn extent(lines: &[Drawn]) -> (f64, f64, f64, f64) {
    let all = lines.iter().flat_map(|d| d.pts.iter().copied());
    all.fold((f64::MAX, f64::MAX, f64::MIN, f64::MIN), |(a, b, c, d), (x, y)| (a.min(x), b.min(y), c.max(x), d.max(y)))
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

fn has_acc_or_jumper_bar_key(d: &Document) -> bool {
    d.devices().values().any(|c| c.properties.keys().any(|k| k.starts_with("acc.") || k.starts_with("jumper_bar.") || k.starts_with("jumper.")))
}

// ---------------------------------------------------------------------------------------------

/// Fixture A as loaded shows no accessories: no gap rows in the plan, no
/// accessory rows on the BOM, no accessory or jumper bar keys stored.
#[test]
fn a_fixture_a_shows_no_accessories() {
    let mut a = fixture_json(0x7030_0001, true);
    let p = plan(&mut a.h, a.x1);
    assert!(gap_rows(&p).is_empty(), "{p}");
    for part in ["ES-1", "EP-1", "TP-1", "MK-1"] {
        assert!(bom_rows(&mut a.h, part).is_empty(), "{part} on the BOM with nothing placed");
    }
    assert!(!has_acc_or_jumper_bar_key(&a.h.doc()));
    same_as_built(&mut a.h);
    a.h.check();
}

/// End stops and end plates at the ends, a partition after 4, markers
/// on 1…12 in one call. Plan rows in position order, BOM rows per part, each write one
/// transaction that `u` takes back exactly.
#[test]
fn placing_accessories_plan_bom_undo_redo() {
    let mut a = fixture_json(0x7030_0002, true);
    a.h.cfg(|p| {
        p.checks();
    });
    let s = a.x1.hex();
    // End stops and end plates.
    let v = step(&mut a.h, "accessory", json!({"strip": s, "at": "start", "items": ["end_stop"]}));
    assert_eq!(v["changed"], true, "{v}");
    step(&mut a.h, "accessory", json!({"strip": s, "at": "end", "items": ["end_plate", "end_stop"]}));
    assert_eq!(squash(prop(&mut a.h, a.x1, "start")).as_deref(), Some("end_stop"));
    assert_eq!(squash(prop(&mut a.h, a.x1, "end")).as_deref(), Some("end_plate,end_stop"));
    let p = plan(&mut a.h, a.x1);
    let seq = row_seq(&p);
    assert_eq!(seq.first().map(String::as_str), Some("A:end_stop"), "{seq:?}");
    assert_eq!(&seq[seq.len() - 2..], ["A:end_plate", "A:end_stop"], "{seq:?}");
    assert_eq!(gap_rows(&p), [("end_stop".into(), "start".into()), ("end_plate".into(), "end".into()), ("end_stop".into(), "end".into())]);
    assert_eq!(bom_qty(&mut a.h, "ES-1"), 2);
    assert_eq!(bom_qty(&mut a.h, "EP-1"), 1);
    for r in bom_rows(&mut a.h, "ES-1") {
        assert_eq!(r["tags"], "-X01", "{r}");
    }
    // A partition.
    step(&mut a.h, "accessory", json!({"strip": s, "at": "4", "add": ["partition"]}));
    let seq = row_seq(&plan(&mut a.h, a.x1));
    let i4 = seq.iter().position(|x| x == "T:4").unwrap();
    assert_eq!(seq[i4 + 1], "A:partition", "{seq:?}");
    assert_eq!(bom_qty(&mut a.h, "TP-1"), 1);
    // Markers on every position, one call, one transaction.
    let labels: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
    let v = step(&mut a.h, "accessory", json!({"strip": s, "at": labels, "on": true, "items": ["marker"]}));
    let _ = v;
    for n in 1..=12 {
        assert_eq!(prop(&mut a.h, a.x1, &format!("on.{n}")).as_deref(), Some("marker"));
    }
    let p = plan(&mut a.h, a.x1);
    let marked = p["rows"].as_array().unwrap().iter().filter(|r| r["marker"] == true).count();
    assert_eq!(marked, 12, "{p}");
    assert_eq!(gap_rows(&p).len(), 4, "markers are not rows: {p}");
    assert_eq!(bom_qty(&mut a.h, "MK-1"), 2, "ceil(12 / 10) cards");
    let card = &bom_rows(&mut a.h, "MK-1")[0];
    assert!(card["description"].as_str().unwrap_or("").to_lowercase().contains("card"), "{card}");
    // Clearing the marker part: no marker row; the accessory part number's required-blank row counts the 12 markers.
    step(&mut a.h, "strippart", json!({"project": true, "item": "marker", "manufacturer_part_no": null}));
    assert!(bom_rows(&mut a.h, "MK-1").is_empty());
    let rows = accessory_rows(&mut a.h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].to_string().contains("12"), "{}", rows[0]);
    // `items: null` clears the partition.
    step(&mut a.h, "accessory", json!({"strip": s, "at": "4", "items": null}));
    assert_eq!(prop(&mut a.h, a.x1, "after.4"), None);
    assert!(bom_rows(&mut a.h, "TP-1").is_empty());
    // `remove` takes one occurrence.
    step(&mut a.h, "accessory", json!({"strip": s, "at": "end", "remove": ["end_stop"]}));
    assert_eq!(squash(prop(&mut a.h, a.x1, "end")).as_deref(), Some("end_plate"));
    // `{terminal}` names the strip and the label: an end plate after 2.
    step(&mut a.h, "accessory", json!({"connection_point": a.t[1].hex(), "items": ["end_plate"]}));
    assert_eq!(prop(&mut a.h, a.x1, "after.2").as_deref(), Some("end_plate"));
    // Typed through setprop: spaces and case ignored, stored canonical.
    step(&mut a.h, "accessory", json!({"strip": s, "at": "start", "items": [" End_Stop ", " STRIP_LABEL "]}));
    assert_eq!(prop(&mut a.h, a.x1, "start").as_deref(), Some("end_stop,strip_label"));
    a.h.check();
}

/// Marker cards use the strip's `marker.per_card` before the project's; with no card size
/// markers are counted singly.
#[test]
fn marker_cards_follow_per_card_strip_then_project() {
    let mut a = fixture_json(0x7030_0003, true);
    let s = a.x1.hex();
    let labels: Vec<String> = (1..=12).map(|n| n.to_string()).collect();
    a.h.run("accessory", json!({"strip": s, "at": labels, "on": true, "items": ["marker"]})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "MK-1"), 2);
    step(&mut a.h, "strip", json!({"strip": s, "marker_card": 4}));
    assert_eq!(bom_qty(&mut a.h, "MK-1"), 3, "strip per_card 4 beats the project's 10");
    a.h.run("strip", json!({"strip": s, "marker_card": null})).unwrap();
    a.h.run("strip", json!({"project": true, "marker_card": null})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "MK-1"), 12, "no card size: markers counted singly");
    // A strip part number wins over the project's.
    a.h.run("strippart", json!({"strip": s, "item": "marker", "manufacturer_part_no": "MK-OWN"})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "MK-OWN"), 12);
    assert!(bom_rows(&mut a.h, "MK-1").is_empty());
    same_as_built(&mut a.h);
    a.h.check();
}

/// Swapping 1 and 2 in drawing order, `renumber {kind: "terminal_blocks"}`
/// moves `acc.after.*` and `acc.on.*` with their terminals and rewrites `jumper_bar.<n>` in the same
/// transaction; the preview lists the moves and writes nothing; `u` restores all.
#[test]
fn renumber_moves_acc_and_jumper_bar_keys_in_one_transaction() {
    let mut a = fixture_json(0x7030_0004, true);
    let s = a.x1.hex();
    a.h.run("accessory", json!({"strip": s, "at": "1", "items": ["partition"]})).unwrap();
    a.h.run("accessory", json!({"strip": s, "at": "2", "items": ["end_plate"]})).unwrap();
    a.h.run("accessory", json!({"strip": s, "at": "1", "on": true, "items": ["marker"]})).unwrap();
    a.h.run("jumperbar", json!({"strip": s, "positions": "1, 3", "skip": true})).unwrap();
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("1,3"));
    // Swap 1 and 2 by moving (wires follow).
    let doc = a.h.doc();
    // The strip's first symbol is of its own definition: its terminal is matched by key and its
    // `connection_points` is empty; the other terminals are mapped.
    let item_of = |d: &Document, term: ConnectionPointId| {
        let mut reps = d.representations_of(ecad_model::Subject::Device(a.x1));
        let mapped =
            d.representations_of(ecad_model::Subject::Device(a.x1)).find(|(_, r)| r.connection_points.contains_key(&term)).map(|(_, r)| r.items[0]);
        mapped.or_else(|| reps.find(|(_, r)| r.connection_points.is_empty()).map(|(_, r)| r.items[0])).unwrap()
    };
    let (i1, i2) = (item_of(&doc, a.t[0]), item_of(&doc, a.t[1]));
    let (h1, h2) = (a.h.handle_of(a.page, i1), a.h.handle_of(a.page, i2));
    a.h.run("move", json!({"handles": [h1.hex()], "delta": [60, 0]})).unwrap();
    a.h.run("move", json!({"handles": [h2.hex()], "delta": [-60, 0]})).unwrap();
    // Preview: lists the moves, writes nothing.
    let head = a.h.head();
    let pv = a.h.run("renumber", json!({"kind": "terminal_blocks", "preview": true})).unwrap();
    assert_eq!(a.h.head(), head, "the preview writes nothing");
    let text = pv.to_string();
    assert!(text.contains("partition after 1"), "preview lists the partition move: {pv}");
    assert!(text.contains("jumper bar"), "preview lists the jumper bar rewrite: {pv}");
    let before = a.h.doc();
    a.h.run("renumber", json!({"kind": "terminal_blocks"})).unwrap();
    assert_eq!(a.h.head(), head + 1, "one transaction");
    let d = a.h.doc();
    assert_eq!(d.connection_points()[&a.t[0]].label.as_deref(), Some("2"));
    assert_eq!(d.connection_points()[&a.t[1]].label.as_deref(), Some("1"));
    assert_eq!(prop(&mut a.h, a.x1, "after.2").as_deref(), Some("partition"), "partition follows old 1");
    assert_eq!(prop(&mut a.h, a.x1, "after.1").as_deref(), Some("end_plate"), "end plate follows old 2");
    assert_eq!(prop(&mut a.h, a.x1, "on.2").as_deref(), Some("marker"));
    assert_eq!(prop(&mut a.h, a.x1, "on.1"), None);
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("2-3"), "the jumper bar keeps its terminals, re-collapsed");
    same_as_built(&mut a.h);
    a.h.cmdline("u");
    assert_eq!(model_parts(&a.h.doc()), model_parts(&before), "one u restores labels and keys");
    a.h.run("redo", Value::Null).unwrap();
    assert_eq!(prop(&mut a.h, a.x1, "after.2").as_deref(), Some("partition"));
    a.h.check();
}

/// Positions that go: the accessory after one stays on the rail, and the jumper bar's Checks row has ways out that clear it.
#[test]
fn positions_that_go_and_their_fixes() {
    let mut a = fixture_json(0x7030_0005, true);
    let s = a.x1.hex();
    a.h.run("accessory", json!({"strip": s, "at": "10", "items": ["partition"]})).unwrap();
    a.h.run("jumperbar", json!({"strip": s, "positions": "3-6"})).unwrap();
    // Lower the offer: 10, 5 and 6 are gone; nothing is refused.
    a.h.run("strip", json!({"strip": s, "offer": "4+1PE"})).unwrap();
    let kept = rail(&a.h.doc(), a.x1);
    assert_eq!(kept.iter().filter(|w| *w == "partition").count(), 1, "the partition is still on the rail: {kept:?}");
    let rows = checks_of(&mut a.h, "jumper-bar-orphan");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0]["which"].as_str().unwrap_or("").contains("jumper bar 3-6"), "{}", rows[0]);
    rows_have_a_way_out(&mut a.h, "jumper-bar-orphan");
    // Drop missing positions.
    let head = a.h.head();
    a.h.run("jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "positions": "3-4"})).unwrap();
    assert_eq!(a.h.head(), head + 1);
    assert!(checks_of(&mut a.h, "jumper-bar-orphan").is_empty());
    a.h.cmdline("u");
    assert_eq!(checks_of(&mut a.h, "jumper-bar-orphan").len(), 1);
    // Delete jumper bar.
    step(&mut a.h, "jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "delete": true}));
    assert_eq!(prop(&mut a.h, a.x1, "jumper_bar.1"), None);
    assert!(checks_of(&mut a.h, "jumper-bar-orphan").is_empty());
    // An accessory with no part number is counted (Note) with Show.
    a.h.run("accessory", json!({"strip": s, "at": "start", "items": ["strip_label"]})).unwrap();
    let rows = accessory_rows(&mut a.h);
    assert_eq!(rows.len(), 1, "a strip label has no part number: {rows:?}");
    rows_have_a_way_out(&mut a.h, "required-blank");
    same_as_built(&mut a.h);
    a.h.check();
}

/// A jumper bar across a partition is a warning, never a refusal: Split jumper bar at 4 and Remove
/// partition each clear the row in one transaction.
#[test]
fn jumper_bar_across_partition_is_a_warning_with_fixes() {
    let mut a = fixture_json(0x7030_0006, true);
    let s = a.x1.hex();
    a.h.run("accessory", json!({"strip": s, "at": "4", "items": ["partition"]})).unwrap();
    let v = a.h.run("jumperbar", json!({"strip": s, "positions": "3-6"}));
    assert!(v.is_ok(), "a jumper bar across a partition is never refused: {v:?}");
    let rows = checks_of(&mut a.h, "jumper-bar-across-partition");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["which"], "-X01: jumper bar 3-6 crosses the partition after 4", "{}", rows[0]);
    assert_eq!(rows[0]["severity"], "warning", "{}", rows[0]);
    rows_have_a_way_out(&mut a.h, "jumper-bar-across-partition");
    // Split jumper bar at 4: two jumper bars, one transaction.
    step(&mut a.h, "jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "split_at": "4"}));
    let jumper_bars: Vec<String> = props(&mut a.h, a.x1)
        .into_iter()
        .filter(|(k, _)| k.starts_with("jumper_bar.") && k[11..].chars().all(|c| c.is_ascii_digit()))
        .map(|(_, v)| v.replace(' ', ""))
        .collect();
    assert_eq!(jumper_bars.len(), 2, "{jumper_bars:?}");
    assert!(jumper_bars.contains(&"3-4".to_string()) && jumper_bars.contains(&"5-6".to_string()), "{jumper_bars:?}");
    assert!(checks_of(&mut a.h, "jumper-bar-across-partition").is_empty());
    a.h.cmdline("u");
    assert_eq!(checks_of(&mut a.h, "jumper-bar-across-partition").len(), 1);
    // Remove partition.
    step(&mut a.h, "accessory", json!({"strip": s, "at": "4", "remove": ["partition"]}));
    assert!(checks_of(&mut a.h, "jumper-bar-across-partition").is_empty());
    same_as_built(&mut a.h);
    a.h.check();
}

/// An accessory key reaches its own strip's plan and checks; a project default those of the strips that inherit it.
#[test]
fn an_accessory_key_reaches_its_own_strip_and_a_default_the_strips_that_inherit_it() {
    let mut a = fixture_json(0x7030_0007, true);
    let (x2, _) = second_strip(&mut a.h);
    a.h.run("accessory", json!({"strip": a.x1.hex(), "at": "start", "items": ["end_stop"]})).unwrap();
    a.h.run("accessory", json!({"strip": x2.hex(), "at": "start", "items": ["end_stop"]})).unwrap();
    a.h.run("strippart", json!({"strip": x2.hex(), "item": "end_stop", "manufacturer_part_no": "ES-OWN"})).unwrap();
    a.h.cfg(|p| {
        p.checks();
    });
    let x2_before = plan(&mut a.h, x2);
    a.h.run("accessory", json!({"strip": a.x1.hex(), "at": "2", "items": ["partition"]})).unwrap();
    assert_eq!(plan(&mut a.h, x2), x2_before);
    same_as_built(&mut a.h);
    // A project default: only -X01 inherits it (-X02 has its own end stop part).
    a.h.run("strippart", json!({"project": true, "item": "end_stop", "manufacturer_part_no": "ES-2"})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "ES-2"), 1);
    assert_eq!(bom_qty(&mut a.h, "ES-OWN"), 1);
    same_as_built(&mut a.h);
    // A strip part key recomputes that strip.
    a.h.run("strippart", json!({"strip": x2.hex(), "item": "partition", "manufacturer": "Acme"})).unwrap();
    // Unrelated: a coil wired to no strip (the strips' map recomputes the strips whose rows end on a
    // device, so the fixture's coils, wired to -X01, are not unrelated): its part number, a move.
    let free: DeviceId = id(&place(&mut a.h, "coil", (330.0, 60.0)), "device");
    a.h.run("partset", json!({"device": free.hex(), "manufacturer": "Maker", "manufacturer_part_no": "K-99"})).unwrap();
    let item = a.h.symbol_item(free);
    let hd = a.h.handle_of(a.page, item);
    a.h.run("move", json!({"handles": [hd.hex()], "delta": [0, 5]})).unwrap();
    a.h.run("strip", json!({"project": true, "bar_length": 6})).unwrap();
    same_as_built(&mut a.h);
    a.h.check();
}

/// The Jumper tool picks 1, then 4, Enter: `jumper_bar.1 = 1-4` in one transaction,
/// the same as the JSON form; 1–4 share one wire number; Skip makes a skip jumper bar; Esc writes
/// nothing; a terminal of another strip is refused and the tool carries on. The line is dashed,
/// through 1–4, with no stub; a skip jumper bar runs in its own lane.
#[test]
fn jumper_tool_range_skip_and_wire_numbers() {
    // The JSON form on an identical fixture, for comparing the transaction.
    let json_tx = {
        let mut b = fixture_json(0x7030_0008, true);
        second_strip(&mut b.h);
        b.h.run("jumperbar", json!({"connection_points": [b.t[0].hex(), b.t[3].hex()]})).unwrap();
        b.h.p(|p| p.ledger.log().last().cloned()).unwrap()
    };
    let mut a = fixture_json(0x7030_0008, true);
    let (_x2, y) = second_strip(&mut a.h);
    a.h.activate(a.page);
    let at: Vec<_> = a.t.iter().map(|t| a.h.connection_point_pos(a.page, *t)).collect();
    let line_at: Vec<_> = a.t.iter().map(|t| centre(&mut a.h, a.page, *t)).collect();
    let y_at = a.h.connection_point_pos(a.page, y[0]);
    let (n1, n4) = (net_number(&mut a.h, a.t[0]), net_number(&mut a.h, a.t[3]));
    assert_ne!(n1, n4, "1 and 4 are different nets before the jumper bar");
    // Esc writes nothing.
    let head = a.h.head();
    a.h.s.start("jumperbar").unwrap();
    // The prompt asks for the first terminal; the build also offers Skip here.
    assert!(prompt(&a.h).starts_with("Select first terminal"), "{}", prompt(&a.h));
    click(&mut a.h, at[0]).unwrap();
    assert!(prompt(&a.h).starts_with("Next terminal of -X01"), "{}", prompt(&a.h));
    click(&mut a.h, at[1]).unwrap();
    a.h.s.input(Input::Cancel).unwrap();
    assert!(a.h.s.running.is_none());
    assert_eq!(a.h.head(), head, "Esc writes nothing");
    // Skip: 1 then 3 only.
    a.h.s.start("jumperbar").unwrap();
    click(&mut a.h, at[0]).unwrap();
    a.h.s.input(Input::Keyword("Skip".into())).unwrap();
    click(&mut a.h, at[2]).unwrap();
    a.h.s.input(Input::Enter).unwrap();
    assert_eq!(a.h.head(), head + 1);
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("1,3"));
    a.h.cmdline("u");
    assert_eq!(a.h.head(), head + 2);
    assert_eq!(prop(&mut a.h, a.x1, "jumper_bar.1"), None);
    // Range: 1, (another strip: refused, carries on), 4, Enter.
    let head = a.h.head();
    a.h.s.start("jumperbar").unwrap();
    click(&mut a.h, at[0]).unwrap();
    let r = click(&mut a.h, y_at);
    let said = match r {
        Err(e) => e.to_string(),
        Ok(()) => last_echo(&a.h),
    };
    assert!(said.contains("another strip"), "{said}");
    assert!(a.h.s.running.is_some(), "the tool carries on");
    click(&mut a.h, at[3]).unwrap();
    a.h.s.input(Input::Enter).unwrap();
    assert_eq!(a.h.head(), head + 1, "one transaction");
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("1-4"));
    let tx = a.h.p(|p| p.ledger.log().last().cloned()).unwrap();
    assert_eq!(tx.ops, json_tx.ops, "the tool records what the JSON form records");
    assert_eq!(tx.label, json_tx.label);
    assert!(tx.label.contains("Jumper bar -X01 1-4"), "{}", tx.label);
    // One wire number on 1–4; undo splits them again.
    let n: Vec<Value> = a.t.iter().map(|t| net_number(&mut a.h, *t)).collect::<Vec<_>>();
    assert!(n.iter().all(|x| *x == n[0]) && !n[0].is_null(), "one wire number on 1-4: {n:?}");
    same_as_built(&mut a.h);
    a.h.cmdline("u");
    assert_ne!(net_number(&mut a.h, a.t[0]), net_number(&mut a.h, a.t[3]), "u splits the numbers again");
    a.h.run("redo", Value::Null).unwrap();
    // The line: dashed, centre to centre through 1-4 on y 170, no stub (5…12 are not in the jumper bar).
    let lines = jumper_bar_lines(&mut a.h, a.page);
    assert!(!lines.is_empty(), "the page draws the jumper bar line");
    assert!(lines.iter().any(|d| d.linetype.to_lowercase().contains("dash")), "dashed: {:?}", lines.iter().map(|d| &d.linetype).collect::<Vec<_>>());
    let (x0, y0, x1, y1) = extent(&lines);
    assert!(near(x0, line_at[0].x) && near(x1, line_at[3].x), "through 1..4, centre to centre, no stub: {x0}..{x1}");
    assert!(near(y0, line_at[0].y) && near(y1, line_at[0].y), "lane 0 through the centres: {y0}..{y1}");
    // A skip jumper bar 1, 3 overlaps: lane 1 of the plan, and on the page a line of its own off the row.
    a.h.run("jumperbar", json!({"connection_points": [a.t[0].hex(), a.t[2].hex()], "skip": true})).unwrap();
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.2")).as_deref(), Some("1,3"));
    let p = plan(&mut a.h, a.x1);
    let lanes: Vec<(u64, u64)> =
        p["jumper_bars"].as_array().unwrap().iter().map(|l| (l["jumper_bar"].as_u64().unwrap(), l["lane"].as_u64().unwrap())).collect();
    assert_eq!(lanes, [(1, 0), (2, 1)], "{p}");
    let lines = jumper_bar_lines(&mut a.h, a.page);
    let ys: std::collections::BTreeSet<i64> =
        lines.iter().flat_map(|d| d.pts.windows(2).filter(|w| near(w[0].1, w[1].1)).map(|w| (w[0].1 * 100.0).round() as i64)).collect();
    let base = (line_at[0].y * 100.0).round() as i64;
    assert!(ys.len() == 2 && ys.contains(&base) && ys.iter().all(|y| *y == base || (y - base).abs() >= 150), "two lines clear of each other: {ys:?}");
    a.h.check();
}

/// A jumper bar whose last terminal is drawn on another page: the first page draws the pieces of
/// the terminals it shows with a 6 mm stub past its last shown one; the other page draws only a stub back; a
/// change of the jumper bar updates both pages.
#[test]
fn jumper_bar_line_on_every_page_with_stub() {
    let mut a = fixture_json(0x7030_0009, true);
    let p2: PageId = id(&a.h.run("newpage", json!({"title": "Two"})).unwrap(), "page");
    a.h.activate(p2);
    a.h.run("wire", json!({"points": pts(&[(100.0, 200.0), (100.0, 100.0)])})).unwrap();
    let v = a.h.run("place", json!({"symbol": "terminal_block", "at": [100, 150], "device": a.x1.hex()})).unwrap();
    let doc = a.h.doc();
    // The terminal drawn on page 2 (PE terminals have numeric labels too, so pick by page).
    let far: ConnectionPointId = ecad_model::connectivity::derive::connection_point_positions(&doc, p2)
        .into_iter()
        .map(|(x, _, _)| x)
        .find(|x| doc.connection_points().get(x).is_some_and(|t| t.device() == Some(a.x1)))
        .unwrap_or_else(|| panic!("{v}"));
    let far_label = doc.connection_points()[&far].label.clone().unwrap();
    a.h.run("jumperbar", json!({"strip": a.x1.hex(), "positions": format!("3-{far_label}")})).unwrap();
    let at3 = centre(&mut a.h, a.page, a.t[2]);
    let at4 = centre(&mut a.h, a.page, a.t[3]);
    // The fixture's PE terminal (label 5, drawn on page 1 at 360,250) lies between 4 and the far
    // terminal, so page 1 draws 3, 4, 5 and the stub runs past 5.
    let pe = ecad_model::connectivity::derive::connection_point_positions(&a.h.doc(), a.page)
        .into_iter()
        .find(|(x, _, _)| {
            a.t.iter().all(|t| !sides_of(&doc, *t).contains(x)) && doc.connection_points().get(x).is_some_and(|t| t.device() == Some(a.x1))
        })
        .map(|(x, _, _)| x)
        .expect("the PE terminal on page 1");
    let last = centre(&mut a.h, a.page, pe);
    let lines = jumper_bar_lines(&mut a.h, a.page);
    let (x0, _, _, _) = extent(&lines);
    assert!(near(x0, at3.x), "starts at the centre of 3 (3 is the jumper bar's first position): {x0}");
    let pts: Vec<(f64, f64)> = lines.iter().flat_map(|d| d.pts.clone()).collect();
    // 5's earth mark is on the stub's side, so its line is beside the terminal, clear of the mark.
    assert!(
        lines
            .iter()
            .any(|d| d.pts.windows(2).any(|w| {
                near(w[0].1, w[1].1) && w[0].1 > last.y + 1.0 && w[0].0.min(w[1].0) <= last.x && near(w[0].0.max(w[1].0), last.x + STUB)
            })),
        "a piece passes 5, with a 6 mm stub past it: {pts:?}"
    );
    assert!(pts.iter().all(|p| p.0 <= last.x + STUB + 0.05), "nothing beyond the stub: {pts:?}");
    let atf = centre(&mut a.h, p2, far);
    let lines = jumper_bar_lines(&mut a.h, p2);
    assert!(!lines.is_empty(), "page 2 draws the stub");
    let (x0, y0, x1, y1) = extent(&lines);
    assert!(
        near(x0, atf.x - STUB) && near(x1, atf.x) && near(y0, atf.y) && near(y1, atf.y),
        "only a stub to the left, toward the position before it: {x0},{y0}..{x1},{y1}"
    );
    // Shorten to 3-4: page 2 has no line, page 1 no stub.
    a.h.run("jumperbar", json!({"jumper_bar": {"strip": a.x1.hex(), "n": 1}, "positions": "3-4"})).unwrap();
    assert!(jumper_bar_lines(&mut a.h, p2).is_empty(), "page 2 updated when the jumper bar changed");
    let (_, _, x1, _) = extent(&jumper_bar_lines(&mut a.h, a.page));
    assert!(near(x1, at4.x), "no stub now: {x1}");
    a.h.check();
}

/// Extend, Shorten (inner position → a skip), Split, Delete are one transaction
/// and one `u` each; Erase on the selected line deletes the jumper bar and says so.
#[test]
fn extend_shorten_split_delete_each_one_transaction() {
    let mut a = fixture_json(0x7030_000a, true);
    let s = a.x1.hex();
    a.h.run("jumperbar", json!({"strip": s, "positions": "3-6"})).unwrap();
    let l1 = json!({"strip": s, "n": 1});
    let v = step(&mut a.h, "jumperbar", json!({"jumper_bar": l1, "add": ["7", "8"]}));
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("3-8"), "{v}");
    step(&mut a.h, "jumperbar", json!({"jumper_bar": l1, "remove": ["5"]}));
    assert_eq!(squash(prop(&mut a.h, a.x1, "jumper_bar.1")).as_deref(), Some("3-4,6-8"));
    a.h.run("strippart", json!({"strip": s, "jumper_bar": 1, "manufacturer_part_no": "JB-RD"})).unwrap();
    step(&mut a.h, "jumperbar", json!({"jumper_bar": l1, "split_at": "4"}));
    let jumper_bars: BTreeMap<String, String> =
        props(&mut a.h, a.x1).into_iter().filter(|(k, _)| k.starts_with("jumper_bar.") && k[11..].chars().all(|c| c.is_ascii_digit())).collect();
    assert_eq!(jumper_bars.len(), 2, "{jumper_bars:?}");
    assert_eq!(squash(jumper_bars.get("jumper_bar.1").cloned()).as_deref(), Some("3-4"));
    let (k2, v2) = jumper_bars.iter().find(|(k, _)| *k != "jumper_bar.1").unwrap();
    assert_eq!(squash(Some(v2.clone())).as_deref(), Some("6-8"));
    let n2: u64 = k2[11..].parse().unwrap();
    assert!(n2 >= 2, "a new number, never reused: {k2}");
    // Delete jumper bar 1 clears its part keys too.
    step(&mut a.h, "jumperbar", json!({"jumper_bar": l1, "delete": true}));
    let left: Vec<String> = props(&mut a.h, a.x1).into_keys().filter(|k| k.starts_with("jumper_bar.1")).collect();
    assert!(left.iter().all(|k| !(k == "jumper_bar.1" || k.starts_with("jumper_bar.1."))), "{left:?}");
    // Erase on the line of the remaining jumper bar (3-4 drawn on page 1 is gone; 6-8 are spares, so
    // make a drawn one first).
    a.h.run("jumperbar", json!({"strip": s, "positions": "1-2"})).unwrap();
    let lines = jumper_bar_lines(&mut a.h, a.page);
    assert!(!lines.is_empty());
    let head = a.h.head();
    let v = a.h.run("erase", json!({"handles": [lines[0].handle.hex()]})).unwrap();
    assert_eq!(a.h.head(), head + 1, "one transaction");
    let _ = v; // the message is probed by `erase_on_a_jumper_bar_line_says_deleted_jumper_bar` (defect)
    assert!(props(&mut a.h, a.x1).values().all(|v| v.replace(' ', "") != "1-2"));
    // `move` on the line is refused (never geometry).
    a.h.cmdline("u");
    let lines = jumper_bar_lines(&mut a.h, a.page);
    let r = a.h.run("move", json!({"handles": [lines[0].handle.hex()], "delta": [0, 10]}));
    assert!(r.is_err() || a.h.head() == head + 2, "the line is never moved as geometry: {r:?}");
    same_as_built(&mut a.h);
    a.h.check();
}

/// Bars per jumper bar = ceil(span / bar size); bar size from the strip, else the
/// project, else 10; a jumper bar's own part number gives its own row.
#[test]
fn jumper_bars_on_the_bom() {
    let mut a = fixture_json(0x7030_000b, true);
    let s = a.x1.hex();
    a.h.run("strippart", json!({"project": true, "item": "jumper_bar", "manufacturer_part_no": "JB-10"})).unwrap();
    a.h.run("jumperbar", json!({"strip": s, "positions": "1-12"})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 2, "12 positions, bar 10");
    step(&mut a.h, "strip", json!({"strip": s, "bar_length": 4}));
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 3, "strip bar 4");
    a.h.run("strip", json!({"strip": s, "bar_length": null})).unwrap();
    step(&mut a.h, "strip", json!({"project": true, "bar_length": 5}));
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 3, "project bar 5");
    a.h.run("strip", json!({"strip": s, "bar_length": 12})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 1, "the strip's value wins over the project's");
    // A skip jumper bar's span counts every position between its ends (spares too).
    a.h.run("jumperbar", json!({"strip": s, "positions": "1, 3, 5", "skip": true})).unwrap();
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 2);
    step(&mut a.h, "strippart", json!({"strip": s, "jumper_bar": 2, "manufacturer_part_no": "JB-10-BU"}));
    assert_eq!(bom_qty(&mut a.h, "JB-10-BU"), 1, "its own row");
    assert_eq!(bom_qty(&mut a.h, "JB-10"), 1);
    let p = plan(&mut a.h, a.x1);
    let bars: Vec<u64> = p["jumper_bars"].as_array().unwrap().iter().map(|l| l["bars"].as_u64().unwrap()).collect();
    assert_eq!(bars, [1, 1], "{p}");
    let by_part = a.h.run("bom", json!({"group": "part"})).unwrap();
    assert!(by_part.to_string().contains("JB-10-BU"));
    same_as_built(&mut a.h);
    a.h.check();
}

/// The reads that must survive a reopen.
fn reads(h: &mut H) -> Value {
    let mut checks = h.run("checks", json!({})).unwrap();
    if let Some(o) = checks.as_object_mut() {
        o.remove("revision");
    }
    json!({
        "stripplan": h.run("stripplan", json!({})).unwrap(),
        "bom": h.run("bom", json!({"limit": 5000})).unwrap(),
        "bom_part": h.run("bom", json!({"group": "part", "limit": 5000})).unwrap(),
        "wirelist": h.run("wirelist", json!({})).unwrap(),
        "checks": checks,
    })
}

/// Every accessory, part and jumper bar key, the plan, the BOM and the checks are the
/// same after save, close and reopen at a Windows-style path; open adds no transaction.
#[test]
fn save_reopen_keeps_everything() {
    let dir = tmp_dir("j");
    let mut a = fixture_json(0x7030_000c, true);
    let s = a.x1.hex();
    a.h.run("accessory", json!({"strip": s, "at": "start", "items": ["end_stop", "strip_label"]})).unwrap();
    a.h.run("accessory", json!({"strip": s, "at": "end", "items": ["end_plate", "end_stop"]})).unwrap();
    a.h.run("accessory", json!({"strip": s, "at": "PE1", "items": ["end_plate"]})).unwrap_or_default();
    a.h.run("accessory", json!({"strip": s, "at": "2", "items": ["partition"]})).unwrap();
    a.h.run("accessory", json!({"strip": s, "at": ["1", "2", "3"], "on": true, "items": ["marker"]})).unwrap();
    a.h.run("strippart", json!({"strip": s, "item": "end_plate_pe", "manufacturer_part_no": "EP-PE"})).unwrap();
    a.h.run("strip", json!({"strip": s, "marker_card": 4})).unwrap();
    a.h.run("jumperbar", json!({"strip": s, "positions": "1-2"})).unwrap();
    a.h.run("jumperbar", json!({"strip": s, "positions": "3, 7", "skip": true})).unwrap();
    a.h.run("strippart", json!({"strip": s, "jumper_bar": 2, "manufacturer_part_no": "JB-BU"})).unwrap();
    a.h.run("strip", json!({"strip": s, "bar_length": 8})).unwrap();
    a.h.run("strippart", json!({"project": true, "item": "jumper_bar", "manufacturer_part_no": "JB-10"})).unwrap();
    a.h.run("strip", json!({"project": true, "bar_length": 10})).unwrap();
    a.h.check();
    let before_reads = reads(&mut a.h);
    let before_doc = a.h.doc();
    let before_head = a.h.head();
    a.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("Klemmen -X01 (Rev A).ecadproj").display().to_string();
    a.h.run("saveas", json!({"path": path})).unwrap();
    a.h.close_all();
    drop(a.h);
    let mut h2 = reopen(&path, 0x7030_000d);
    assert_eq!(h2.head(), before_head, "open adds no transaction");
    assert_eq!(model_parts(&h2.doc()), model_parts(&before_doc));
    assert_eq!(reads(&mut h2), before_reads);
    assert_eq!(h2.head(), before_head, "reads record nothing");
    same_as_built(&mut h2);
    h2.check();
    h2.close_all();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A strip file without accessory keys (strip, offer, PE, bridge) reopens with no transaction, shows
/// no accessories or jumper bars, and its log is unchanged by open, read and close.
#[test]
fn a_strip_file_without_accessory_keys_reopens_unchanged() {
    let dir = tmp_dir("old");
    let mut a = fixture_json(0x7030_000e, false);
    assert!(!has_acc_or_jumper_bar_key(&a.h.doc()));
    a.h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("old 028.ecadproj").display().to_string();
    a.h.run("saveas", json!({"path": path})).unwrap();
    let head = a.h.head();
    let before = reads(&mut a.h);
    a.h.close_all();
    drop(a.h);
    let mut h2 = reopen(&path, 0x7030_000f);
    assert_eq!(h2.head(), head);
    let p = h2.run("stripplan", json!({})).unwrap();
    assert!(p["strips"].as_array().unwrap().iter().all(|s| gap_rows(s).is_empty()), "{p}");
    assert_eq!(reads(&mut h2), before, "the same reads as before the save");
    assert!(!has_acc_or_jumper_bar_key(&h2.doc()));
    assert_eq!(h2.head(), head, "reads record nothing");
    h2.check();
    h2.close_all();
    drop(h2);
    let mut again = reopen(&path, 0x7030_0010);
    assert_eq!(again.head(), head);
    again.close_all();
    drop(again);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Hostile input is refused in words (or listed by Checks where a Checks row is the answer),
/// writes nothing when refused, and never panics.
#[test]
fn hostile_input_refused_without_panic() {
    let mut a = fixture_json(0x7030_0011, true);
    let s = a.x1.hex();
    let coil = a.coil.hex();
    let head = a.h.head();
    let many: Vec<String> = (0..5000).map(|n| n.to_string()).collect();
    let refused: Vec<(&str, Value)> = vec![
        ("accessory", json!({"strip": s, "at": "start", "items": "partition,".repeat(1000)})),
        ("accessory", json!({"strip": s, "at": "start", "items": vec!["end_stop"; 9]})),
        ("accessory", json!({"strip": s, "at": "start", "items": ["marker"]})),
        ("accessory", json!({"strip": s, "at": "4", "on": true, "items": ["partition"]})),
        ("accessory", json!({"strip": s, "at": "4", "items": ["plate"]})),
        ("accessory", json!({"strip": s, "at": "15", "items": ["partition"]})),
        ("accessory", json!({"strip": s, "at": many, "on": true, "items": ["marker"]})),
        ("accessory", json!({"strip": coil, "at": "start", "items": ["end_stop"]})),
        ("accessory", json!({"strip": "nothex", "at": "start", "items": ["end_stop"]})),
        ("accessory", json!({"strip": s, "at": 4, "items": ["end_stop"]})),
        ("accessory", json!({"strip": s})),
        ("accessory", json!({"strip": s, "at": "4", "on": true, "items": "partition"})),
        ("accessory", json!({"strip": s, "at": "4", "items": ["marker"]})),
        ("strip", json!({"strip": s, "marker_card": 0})),
        ("strip", json!({"strip": s, "marker_card": 101})),
        ("strip", json!({"strip": s, "marker_card": "1e400"})),
        ("strip", json!({"strip": s, "bar_length": 0})),
        ("strip", json!({"strip": s, "bar_length": 1})),
        ("strip", json!({"strip": s, "bar_length": 51})),
        ("strip", json!({"strip": s, "bar_length": -3})),
        // The old free-text keys are refused in words.
        ("setprop", json!({"device": s, "key": "jumper_bar.1", "value": "1-4"})),
        ("setprop", json!({"device": s, "key": "acc.start", "value": "end_stop"})),
        ("strip", json!({"project": true, "bar_length": 0})),
        ("strip", json!({"project": true, "marker_card": 1000})),
        ("jumperbar", json!({"positions": "1-4"})),
        ("jumperbar", json!({"strip": s, "positions": "1\u{2013}x"})),
        ("jumperbar", json!({"strip": s, "positions": ""})),
        ("jumperbar", json!({"strip": coil, "positions": "1-2"})),
        ("jumperbar", json!({"connection_points": [a.t[0].hex()]})),
        ("jumperbar", json!({"connection_points": [a.t[0].hex(), "ffffffffffffffffffffffffffffffff"]})),
        ("jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "delete": true})),
        ("jumperbar", json!({"jumper_bar": {"strip": s, "n": u64::MAX}, "add": ["1"]})),
    ];
    for (cmd, params) in refused {
        let shown = {
            let t = params.to_string();
            if t.chars().count() > 160 { format!("{}…", t.chars().take(160).collect::<String>()) } else { t }
        };
        let r = a.h.run(cmd, params);
        assert!(r.is_err(), "{cmd} {shown}: expected a refusal, got {r:?}");
        assert!(!r.unwrap_err().trim().is_empty(), "{cmd} {shown}: refused in words");
        assert_eq!(a.h.head(), head, "{cmd} {shown}: nothing written");
    }
    // The exact sentences for two of them.
    let e = a.h.run("accessory", json!({"strip": s, "at": "4", "items": ["plate"]})).unwrap_err();
    assert!(e.contains("\"plate\" is not an accessory"), "{e}");
    let e = a.h.run("accessory", json!({"strip": coil, "at": "start", "items": ["end_stop"]})).unwrap_err();
    assert!(e.contains("is not a terminal strip"), "{e}");
    let e = a.h.run("strip", json!({"strip": s, "marker_card": 0})).unwrap_err();
    assert!(e.contains("marker card size is 1 to 100"), "{e}");
    // Refusal or a Checks row: never a panic, and kept = rebuilt either way.
    let lenient: Vec<(&str, Value)> = vec![
        ("accessory", json!({"strip": s, "at": "9".repeat(10_000), "items": ["partition"]})),
        ("accessory", json!({"strip": coil, "at": "1", "items": ["partition"]})),
        ("jumperbar", json!({"strip": coil, "positions": "1-2"})),
        ("jumperbar", json!({"strip": s, "positions": "1-99999"})),
        ("jumperbar", json!({"strip": s, "positions": "1-4"})),
        ("jumperbar", json!({"strip": s, "positions": "1-4"})),
        ("jumperbar", json!({"strip": s, "positions": "3"})),
        ("jumperbar", json!({"strip": s, "positions": ",".repeat(5000)})),
        ("jumperbar", json!({"strip": s, "positions": "1-".repeat(3000)})),
        ("jumperbar", json!({"strip": s, "positions": "1-99999"})),
        ("jumperbar", json!({"strip": s, "positions": "4-1"})),
        ("accessory", json!({"strip": s, "at": "4", "on": true, "items": "marker,".repeat(8)})),
    ];
    for (cmd, params) in lenient {
        let shown = {
            let t = params.to_string();
            if t.chars().count() > 160 { format!("{}…", t.chars().take(160).collect::<String>()) } else { t }
        };
        let head = a.h.head();
        match a.h.run(cmd, params) {
            Err(e) => {
                assert!(!e.trim().is_empty(), "{cmd} {shown}");
                assert_eq!(a.h.head(), head, "{cmd} {shown}: refused but written");
            }
            Ok(_) => {
                let _ = a.h.run("checks", json!({})).unwrap();
                let _ = a.h.run("stripplan", json!({"limit": 5000})).unwrap();
                let _ = a.h.run("bom", json!({})).unwrap();
            }
        }
        same_as_built(&mut a.h);
    }
    a.h.check();
}

/// Erase on a selected jumper bar deletes the jumper bar, saying so (`Deleted jumper bar -X01 1-4.`).
/// Defect: the erase deletes the jumper bar's keys (translate.rs) but echoes no note.
#[test]
fn erase_on_a_jumper_bar_line_says_deleted_jumper_bar() {
    let mut a = fixture_json(0x7030_000b, true);
    a.h.run("jumperbar", json!({"strip": a.x1.hex(), "positions": "1-2"})).unwrap();
    let lines = jumper_bar_lines(&mut a.h, a.page);
    assert!(!lines.is_empty());
    let v = a.h.run("erase", json!({"handles": [lines[0].handle.hex()]})).unwrap();
    assert_eq!(prop(&mut a.h, a.x1, "jumper_bar.1"), None, "the jumper bar is deleted");
    let said = format!("{v} {}", last_echo(&a.h));
    assert!(said.contains("Deleted jumper bar -X01 1-2"), "{said}");
}

/// A hidden jumper bar draws nothing but still joins its positions into one net and is still bought; showing it
/// draws it again. The Jumper tool's Hide makes it hidden from the start.
#[test]
fn a_hidden_jumper_bar_still_joins_its_nets() {
    let mut a = fixture_json(0x7030_0031, true);
    a.h.run("jumperbar", json!({"strip": a.x1.hex(), "positions": "1-4"})).unwrap();
    let bar = json!({"strip": a.x1.hex(), "n": 1});
    let r = a.h.run("jumperbar", json!({"jumper_bar": bar, "shown": false})).unwrap();
    assert_eq!((r["shown"].as_bool(), r["changed"].as_bool()), (Some(false), Some(true)), "{r}");
    assert!(r["bars"].as_u64().unwrap_or(0) > 0, "still bought: {r}");
    assert!(jumper_bar_lines(&mut a.h, a.page).is_empty(), "a hidden jumper bar draws nothing");
    let n: Vec<Value> = a.t.iter().take(4).map(|t| net_number(&mut a.h, *t)).collect();
    assert!(n.iter().all(|x| *x == n[0]) && !n[0].is_null(), "one net on 1-4 while hidden: {n:?}");
    same_as_built(&mut a.h);
    // The same again changes nothing.
    let r = a.h.run("jumperbar", json!({"jumper_bar": bar, "shown": false})).unwrap();
    assert_eq!(r["changed"].as_bool(), Some(false), "{r}");
    a.h.run("jumperbar", json!({"jumper_bar": bar, "shown": true})).unwrap();
    assert!(!jumper_bar_lines(&mut a.h, a.page).is_empty(), "shown again, drawn again");
    // The tool: Hide, then a range 1 to 2 on another jumper bar.
    a.h.run("jumperbar", json!({"jumper_bar": bar, "delete": true})).unwrap();
    let at = [centre(&mut a.h, a.page, a.t[0]), centre(&mut a.h, a.page, a.t[1])];
    a.h.s.start("jumperbar").unwrap();
    a.h.s.input(Input::Keyword("Hide".into())).unwrap();
    click(&mut a.h, at[0]).unwrap();
    click(&mut a.h, at[1]).unwrap();
    a.h.s.input(Input::Enter).unwrap();
    assert!(jumper_bar_lines(&mut a.h, a.page).is_empty(), "made hidden by the tool");
    assert_eq!(net_number(&mut a.h, a.t[0]), net_number(&mut a.h, a.t[1]), "still one net");
    a.h.check();
}

/// The strip-rule-not-followed row's sentences, and the commands its button runs.
fn rule_rows(h: &mut H) -> Vec<(String, Vec<(String, &'static str, Value)>)> {
    h.cfg(|p| {
        let doc = p.ledger.document().clone();
        let rows = p.checks().sorted(&doc).into_iter().filter(|c| c.kind == ecad_electrical::checks::Kind::StripRuleNotFollowed);
        rows.map(|c| (c.said.english(), ecad_electrical::reports::accessory_fix_commands(&doc, p.derived().plc(&doc), c.fix.unwrap()))).collect()
    })
}

fn rule(h: &mut H, what: &str, value: &str) {
    h.run("setdefault", json!({"key": format!("terminal_block.rule.{what}"), "level": "project", "value": value})).unwrap();
}

/// A strip gets what the rule says when asked, a person's own accessories count and stay, and asked again only the rule's move.
#[test]
fn a_strip_gets_its_ends_and_partitions_by_rule() {
    let mut f = fixture(0x30_51);
    let s = f.strip.hex();
    f.acc(json!({"at": "start", "items": ["end_stop"]}));
    f.acc(json!({"at": "3", "items": ["partition"]}));
    let ask = json!({"strips": [s]});
    assert!(rule_rows(&mut f.h).is_empty(), "no rule, nothing lacking");
    let e = f.h.run("placebyrule", ask.clone()).unwrap_err();
    assert!(e.contains("No rule is set for -X01"), "{e}");
    for what in ["end_stops", "end_plates", "between_types"] {
        rule(&mut f.h, what, "yes");
    }
    f.same_as_built();
    let own = kinds(&f.plan());
    assert_eq!(own.iter().filter(|k| k.contains('@')).count(), 2, "a rule places nothing by itself: {own:?}");
    let rows = rule_rows(&mut f.h);
    assert_eq!(rows.len(), 1);
    let (said, fix) = &rows[0];
    assert!(said.contains("1 end stop") && said.contains("2 end plates"), "{said}");
    assert!(!said.contains("partition"), "an end plate closes the side already: {said}");

    let (before, head) = (f.h.doc(), f.h.head());
    f.h.run(fix[0].1, fix[0].2.clone()).unwrap();
    assert_eq!(f.h.head(), head + 1);
    let k = kinds(&f.plan());
    let placed: Vec<&str> = k.iter().map(String::as_str).filter(|k| k.contains('@')).collect();
    assert_eq!(placed, ["end_stop@start", "partition@3", "end_plate@12", "end_plate@14", "end_stop@end"], "the PE terminals are the last two: {k:?}");
    assert!(rule_rows(&mut f.h).is_empty(), "nothing lacks now");
    let one = std::collections::BTreeSet::from([f.strip]);
    let section = ecad_electrical::properties::device_section(&f.h.doc(), &ecad_drawing_style::REGISTRY, None, &one, None);
    let words = section.rows.iter().find(|r| r.key == "acc.placed").unwrap().value.clone();
    assert!(words.contains("end stop (by rule)") && words.contains("after 3: partition \u{b7}"), "{words}");
    f.same_as_built();
    let after = f.h.doc();
    f.h.run("placebyrule", ask.clone()).unwrap();
    assert!(f.h.doc() == after, "asked again it changes nothing");

    // A rule taken away takes its own with it, and leaves the partition a person placed.
    for what in ["end_stops", "end_plates", "between_types"] {
        rule(&mut f.h, what, "no");
    }
    let v = f.h.run("placebyrule", ask).unwrap();
    assert!(v["message"].as_str().unwrap().contains("Taken off -X01"), "{v}");
    assert!(f.h.doc().devices()[&f.strip] == before.devices()[&f.strip], "the strip is as the person left it");
}

/// A partition goes between two potentials that are known and differ, and never where a jumper bar passes.
#[test]
fn a_partition_by_rule_parts_potentials_and_no_jumper_bar() {
    let mut h = H::numbered(0x30_52);
    h.first_page();
    for (i, p) in ["L1", "L1", "24V", "24V", "0V"].iter().enumerate() {
        let x = 50.0 + 40.0 * f64::from(u32::try_from(i).unwrap());
        let line = h.wire_pp(&[(x, 220.0), (x, 100.0)]).unwrap()["route"].clone();
        h.run("potential", json!({"line": line, "value": p})).unwrap();
    }
    h.wire_pp(&[(250.0, 220.0), (250.0, 100.0)]).unwrap();
    let v = h.run("terminalblocks", json!({"from": [30, 160], "to": [280, 160]})).unwrap();
    let s = id::<DeviceId>(&v, "strip").hex();
    rule(&mut h, "between_potentials", "yes");
    let parted = |h: &mut H| {
        h.run("placebyrule", json!({"strips": [s]})).unwrap();
        let plan = h.run("stripplan", json!({"strip": s})).unwrap()["strips"][0].clone();
        kinds(&plan).into_iter().filter(|k| k.contains('@')).collect::<Vec<_>>()
    };
    assert_eq!(parted(&mut h), ["partition@2", "partition@4"], "the last terminal's potential is not known");
    // Where a person put an end plate, that side is closed.
    h.run("accessory", json!({"strip": s, "at": "2", "items": ["end_plate"]})).unwrap();
    assert_eq!(parted(&mut h), ["end_plate@2", "partition@4"]);
    assert!(rule_rows(&mut h).is_empty(), "and none is missing there");
    h.run("accessory", json!({"strip": s, "at": "2", "remove": ["end_plate"]})).unwrap();
    assert_eq!(rule_rows(&mut h).len(), 1);
    rule(&mut h, "between_types", "yes");
    h.run("strip", json!({"strip": s, "offer": "6+1DIS"})).unwrap();
    assert_eq!(parted(&mut h), ["partition@2", "partition@4", "partition@6"]);
    h.run("jumperbar", json!({"strip": s, "positions": "6-7"})).unwrap();
    assert_eq!(parted(&mut h), ["partition@2", "partition@4"]);
}

/// The three ticks of a strip put its end stops and end plate on and take them off, whoever placed them, and what is at the
/// end stays there when a terminal is added.
#[test]
fn a_strip_is_closed_by_three_ticks() {
    let mut f = fixture(0x30_53);
    let s = f.strip.hex();
    let bare = f.h.doc();
    let ends = |f: &mut F| kinds(&f.plan()).into_iter().filter(|k| k.contains('@')).collect::<Vec<_>>();
    let all = json!({"strips": [s], "end_stop_start": true, "end_stop_end": true, "end_plate": true});
    let head = f.h.head();
    let v = f.h.run("stripends", all.clone()).unwrap();
    assert_eq!(v["strips"][0]["ends"], json!({"end_stop_start": true, "end_stop_end": true, "end_plate": true}));
    assert_eq!(f.h.head(), head + 1, "one step");
    assert_eq!(ends(&mut f), ["end_stop@start", "end_plate@end", "end_stop@end"]);
    f.h.run("stripends", all).unwrap();
    assert_eq!(f.h.head(), head + 1, "they are there");
    // The rule wants the same and finds it.
    rule(&mut f.h, "end_stops", "yes");
    let rows = rule_rows(&mut f.h);
    assert!(rows.is_empty(), "{rows:?}");
    f.h.run("stripposition", json!({"strip": s, "edit": "insert", "at": "14"})).unwrap();
    assert_eq!(ends(&mut f), ["end_stop@start", "end_plate@end", "end_stop@end"], "a terminal more is before them");
    f.h.run("undo", json!({})).unwrap();
    f.same_as_built();
    // One a person placed after the last terminal is the same plate.
    f.h.run("stripends", json!({"strips": [s], "end_stop_start": false, "end_stop_end": false, "end_plate": false})).unwrap();
    assert!(f.h.doc().devices()[&f.strip] == bare.devices()[&f.strip]);
    f.acc(json!({"at": "14", "items": ["end_plate"]}));
    f.acc(json!({"at": "3", "items": ["end_plate"]}));
    let v = f.h.run("stripends", json!({"strips": [s], "end_stop_start": false})).unwrap();
    assert_eq!((&v["changed"], &v["strips"][0]["ends"]["end_plate"]), (&json!(false), &json!(true)));
    f.h.run("stripends", json!({"strips": [s], "end_plate": false})).unwrap();
    assert_eq!(ends(&mut f), ["end_plate@3"], "the one between two terminals stays");
}
