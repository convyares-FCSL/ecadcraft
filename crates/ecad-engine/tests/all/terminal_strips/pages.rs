//! Graphical terminal-strip pages. Fixture G is built through the
//! commands' JSON forms: `-X01` at `+CP1` with four feed-through positions on fixture T's wires,
//! one PE and one fuse position drawn, an offer adding spares of every kind, `-W01`
//! (`YSLY-JZ 7G1.5`) with four cores, `jumper_bar.1 = 1-4`, a wire bridge 3–4, end stops at both ends, a
//! partition after 2 and markers on 1–3.

use std::collections::BTreeSet;

use ecad_canvas::doc::EntityKind;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_engine::pages::frame::Part;
use ecad_model::{CableId, ConnectionPointId, DeviceId, PageId, PointKey};
use serde_json::{Value, json};

use crate::common::place;
use crate::common::{H, id};

/// Fixture G's objects.
struct G {
    h: H,
    schematic: PageId,
    x1: DeviceId,
    cable: CableId,
    terms: Vec<ConnectionPointId>,
    m1: DeviceId,
}

fn fixture(seed: u64) -> G {
    let mut h = H::new(seed);
    let schematic = h.first_page();
    h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 150], [400, 280]]})).unwrap();
    h.run("locationbox", json!({"location": "+FIELD", "corners": [[20, 20], [400, 140]]})).unwrap();
    let k1: DeviceId = id(&place(&mut h, "coil", (100.0, 220.0)), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", (150.0, 220.0)), "device");
    h.run("place", json!({"symbol": "no", "at": [200, 220], "device": k1.hex()})).unwrap();
    h.run("place", json!({"symbol": "no", "at": [250, 220], "device": k2.hex()})).unwrap();
    let m1: DeviceId = id(&place(&mut h, "motor3", (105.0, 50.0)), "device");
    h.run("setprop", json!({"device": m1.hex(), "key": "description", "value": "Pump"})).unwrap();
    let s1: DeviceId = id(&place(&mut h, "pbno", (250.0, 60.0)), "device");
    // The boxes only propose; the devices store the location of the box they are in.
    h.run("setlocation", json!({"devices": [k1.hex(), k2.hex()], "value": "+CP1"})).unwrap();
    h.run("setlocation", json!({"devices": [m1.hex(), s1.hex()], "value": "+FIELD"})).unwrap();
    for r in [
        vec![(100.0, 215.0), (100.0, 60.0)],
        vec![(150.0, 215.0), (150.0, 100.0), (105.0, 100.0), (105.0, 60.0)],
        vec![(200.0, 215.0), (200.0, 95.0), (110.0, 95.0), (110.0, 60.0)],
        vec![(250.0, 215.0), (250.0, 65.0)],
    ] {
        h.wire_pp(&r).unwrap();
    }
    let v = h.run("cableslash", json!({"from": [90, 120], "to": [260, 120], "tag": "-W01"})).unwrap();
    let cable: CableId = id(&v, "cable");
    h.run("setprop", json!({"cable": cable.hex(), "key": "cores", "value": "YSLY-JZ 7G1.5"})).unwrap();
    let v = h.run("terminalblocks", json!({"from": [90, 170], "to": [260, 170]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    h.run("setlocation", json!({"device": x1.hex(), "value": "+CP1"})).unwrap();
    let terms: Vec<ConnectionPointId> = v["connection_points"].as_array().unwrap().iter().map(|x| id(x, "connection_point")).collect();
    // A PE and a fuse position on wires of their own.
    for x in [300.0, 340.0] {
        h.wire_pp(&[(x, 260.0), (x, 160.0)]).unwrap();
    }
    h.run("terminalblocks", json!({"strip": x1.hex(), "type": "PE", "level": "All", "from": [290, 200], "to": [310, 200]})).unwrap();
    let f = h.run("terminalblocks", json!({"strip": x1.hex(), "type": "FUSE", "level": "All", "from": [330, 200], "to": [350, 200]})).unwrap();
    let fuse_label = f["connection_points"][0]["label"].as_str().unwrap_or("6").to_string();
    let s = x1.hex();
    h.run("strip", json!({"strip": s, "offer": "12+2PE+3LNPE+2FUSE"})).unwrap();
    h.run("jumperbar", json!({"strip": s, "positions": "1-4"})).unwrap();
    h.run("setprop", json!({"device": s, "key": format!("rating.{fuse_label}"), "value": "2A"})).unwrap();
    h.run("bridge", json!({"from": terms[2].hex(), "to": terms[3].hex()})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "start", "items": ["end_stop"]})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "end", "items": ["end_stop"]})).unwrap();
    h.run("accessory", json!({"strip": s, "at": "2", "items": ["partition"]})).unwrap();
    h.run("accessory", json!({"strip": s, "at": ["1", "2", "3"], "on": true, "items": ["marker"]})).unwrap();
    G { h, schematic, x1, cable, terms, m1 }
}

/// The kept models, built on first show.
fn reports(h: &mut H) -> ReportPages {
    h.cfg(|p| p.reports_with_pages().clone())
}

/// The page's parts as Print Book and the window draw them.
fn parts(h: &mut H, page: PageId) -> Vec<Part> {
    let o = reports(h);
    let doc = h.doc();
    ecad_engine::pages::generated::parts_of(&doc, page, Some(&o))
}

fn texts(parts: &[Part]) -> Vec<(String, f64)> {
    parts
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some((t.value.clone(), t.height)),
            _ => None,
        })
        .collect()
}

fn has(parts: &[Part], s: &str) -> bool {
    texts(parts).iter().any(|(t, _)| t == s)
}

/// Run `cmd` on the session, then look at the page in the window. How often that was drawn again, and the pages a picture
/// of may have changed.
fn counted(h: &mut H, cmd: &str, params: Value) -> (u64, Option<BTreeSet<PageId>>) {
    let (before, n) = h.p(|p| (p.counts.projections, p.change_count()));
    h.s.execute(cmd, &params).unwrap();
    h.project.follow_reports(&mut h.s, true);
    h.p(|p| (p.counts.projections - before, p.shown_changes_since(n)))
}

fn strip_page(g: &mut G) -> PageId {
    let head = g.h.head();
    let v = g.h.run("newpage", json!({"generated": "terminal_blocks", "style": "graphic", "strip": g.x1.hex()})).unwrap();
    assert_eq!(g.h.head(), head + 1, "one transaction");
    id(&v, "page")
}

/// The space between jumper bars (by themselves, and beside a fuse) and between cables' bars, a cable's box and its line's
/// weight are the project's, and Reset draws the strip as it was.
#[test]
fn the_strips_look_is_the_projects() {
    let mut g = fixture(0x46_31);
    let (page, s) = (strip_page(&mut g), g.x1.hex());
    // One bar inside another, and one cable's cores between another's.
    g.h.run("jumperbar", json!({"strip": s, "positions": "2-3"})).unwrap();
    g.h.activate(g.schematic);
    let cored: Vec<String> = g.h.doc().cables()[&g.cable].cores.iter().filter_map(|c| c.wire()).map(|w| w.hex()).collect();
    g.h.run("cabletakeoff", json!({"wires": cored[1..3]})).unwrap();
    g.h.run("cableslash", json!({"from": [103, 97], "to": [210, 97], "tag": "-W02"})).unwrap();
    let changes = |g: &mut G, looks: &[(&str, f64)]| {
        let plain = parts(&mut g.h, page);
        for (key, value) in looks {
            g.h.run("setdefault", json!({"key": key, "value": value})).unwrap();
            assert!(parts(&mut g.h, page) != plain, "{key}");
            g.h.run("setdefault", json!({"key": key, "reset": true})).unwrap();
            assert!(parts(&mut g.h, page) == plain, "{key} reset");
        }
    };
    changes(
        &mut g,
        &[
            ("strippage.jumper_bar_gap", 1.0),
            ("strippage.cable_gap", 5.0),
            ("strippage.cable_box_width", 12.5),
            ("strippage.cable_box_height", 30.0),
            ("wiring.cable_weight", 0.5),
        ],
    );
    g.h.run("jumperbar", json!({"strip": s, "positions": "4-6"})).unwrap();
    changes(&mut g, &[("strippage.jumper_bar_gap", 1.0)]);
    // A text above a lead is made narrower where it has no more room, and the boxes of the end devices are as high as they are set.
    let coils: Vec<DeviceId> = g.h.doc().devices().iter().filter(|(_, d)| d.tag().is_some_and(|t| t.contains('K'))).map(|(id, _)| *id).collect();
    for (i, coil) in coils.iter().enumerate() {
        g.h.run("setprop", json!({"device": coil.hex(), "key": "tag", "value": format!("-K{i}{}", "1".repeat(20))})).unwrap();
    }
    changes(&mut g, &[("strippage.target_above", 15.0), ("strippage.target_below", 15.0)]);
    g.h.run("setdefault", json!({"key": "strippage.end_devices", "value": "yes"})).unwrap();
    changes(&mut g, &[("strippage.end_box_height", 12.0), ("page.line.thin", 0.35)]);
}

/// The page draws the tag box, the columns, leads, texts, the cable box and the far device; spares
/// are dashed, the fuse shows its rating.
#[test]
fn a_graphic_page_draws_the_strip_as_wired() {
    let mut g = fixture(0x46_01);
    let page = strip_page(&mut g);
    let doc = g.h.doc();
    assert_eq!(doc.pages()[&page].title, "Terminal strip -X01", "a page of one strip is titled by it");
    assert_eq!(ecad_electrical::terminal_strips::pages::style_of(&doc, page), ecad_electrical::terminal_strips::pages::Style::Graphic);
    let p = parts(&mut g.h, page);
    let o = reports(&mut g.h);
    let s = o.rows.strips.get(g.x1).unwrap();
    // Every plan row's shown label is drawn (spares too).
    for r in &s.rows {
        assert!(texts(&p).iter().any(|(t, _)| t == &r.shown || t.starts_with(&format!("{} ", r.shown))), "label {} missing", r.shown);
    }
    for want in ["-X01", "+CP1", "-K01:A2", "-M01:U1", "-W01", "7G1.5", "-M01", "Pump", "+FIELD", "jumper bars \u{25b8}", "bridges \u{25b8}"] {
        assert!(has(&p, want), "{want} not drawn: {:?}", texts(&p));
    }
    // Wire numbers on both clamps, and core labels on -W01's cores.
    let r0 = &s.rows[0];
    if let Some(w) = r0.clamp(1).first().and_then(|c| c.wire.clone()) {
        assert!(texts(&p).iter().filter(|(t, _)| *t == w).count() >= 2, "wire number {w} above and below");
    }
    for c in s.rows.iter().flat_map(|r| r.clamp(2)).filter(|c| c.cable.is_some()) {
        if let Some(core) = &c.core {
            assert!(has(&p, core), "core {core}");
        }
    }
    // The fuse's rating beside its label.
    assert!(texts(&p).iter().any(|(t, _)| t.ends_with(" 2 A")), "fuse rating");
    // The title names the strip and counts its sheets.
    let titles: Vec<String> = texts(&p).into_iter().map(|(t, _)| t).filter(|t| t.starts_with("-X01") && t.ends_with("(1/1)")).collect();
    assert!(!titles.is_empty(), "sheet title");
    g.h.checks_as_built("strip page");
}

/// One bar under -W01's cores (drawn heavier than the leads) and one box.
#[test]
fn one_cable_bar_and_one_box_per_cable() {
    let mut g = fixture(0x46_02);
    let page = strip_page(&mut g);
    let p = parts(&mut g.h, page);
    let heavy = p.iter().filter(|x| matches!(x.kind, EntityKind::Line(_)) && x.weight == Some(140)).count();
    assert_eq!(heavy, 1, "one cable bar");
    assert_eq!(texts(&p).iter().filter(|(t, _)| t == "-W01").count(), 1, "one cable box");
    let _ = (g.cable, g.m1, g.schematic);
}

/// 45 positions run onto a second sheet; no position split; per-strip titles; the book's Total counts
/// both; a jumper bar over the break draws its stub on both sheets.
#[test]
fn a_long_strip_runs_onto_a_second_sheet() {
    let mut g = fixture(0x46_03);
    let s = g.x1.hex();
    g.h.run("strip", json!({"strip": s, "offer": "45"})).unwrap();
    g.h.run("jumperbar", json!({"strip": s, "positions": "30-45"})).unwrap();
    let page = strip_page(&mut g);
    let o = reports(&mut g.h);
    let doc = g.h.doc();
    assert_eq!(ecad_electrical::pages::generated::sheets_of(&doc, page, Some(&o)), 2);
    let before = ecad_electrical::pages::generated::book_sheets_of(&doc, Some(&o));
    assert_eq!(before, doc.page_order().len() + 1, "Total counts both sheets");
    let p = parts(&mut g.h, page);
    // `<tag> <description> (k/n)`: each sheet is titled by its strip and which of the strip's sheets it is.
    let titles: Vec<String> = texts(&p).into_iter().map(|(t, _)| t).filter(|t| t.starts_with("-X01") && t.ends_with("/2)")).collect();
    assert!(titles.len() == 2 && titles[0].ends_with("(1/2)") && titles[1].ends_with("(2/2)"), "{titles:?}");
    // No position split: every position's levels are on one sheet (the layout is by block).
    let strip = o.rows.strips.get(g.x1).unwrap();
    let geometry = ecad_electrical::terminal_strips::pages::Geometry::of(&doc);
    let (cols, blocks) = ecad_electrical::terminal_strips::pages::columns(strip, &geometry);
    let sheets = ecad_electrical::terminal_strips::pages::paginate(
        &blocks,
        geometry.available(&ecad_model::document::sheet::sheet_of(&doc, page), &doc.margins()),
    );
    assert_eq!(sheets.len(), 2);
    assert_eq!(blocks.iter().map(|b| b.end - b.first).sum::<usize>(), cols.len(), "blocks cover every column");
    // jumper_bar.2 (30-45) crosses the break: a stub past the first column of sheet 2 and past the last
    // of sheet 1. Each stub is a 4 mm line ending at a column centre.
    let stubs = p
        .iter()
        .filter_map(|x| match &x.kind {
            EntityKind::Line(l) => Some((l.a, l.b)),
            _ => None,
        })
        .filter(|(a, b)| (a.y - b.y).abs() < 1e-9 && ((b.x - a.x).abs() - 4.0).abs() < 1e-6)
        .count();
    assert!(stubs >= 2, "continuation stubs on both sheets ({stubs})");
    g.h.checks_as_built("strip page");
}

/// A terminal chosen to start a sheet does so in the table and in the picture, keeps doing so under its new number, and
/// stops when asked.
#[test]
fn a_terminal_chosen_to_starts_a_new_sheet_of_the_plan() {
    let mut g = fixture(0x46_10);
    let s = g.x1.hex();
    let drawn = strip_page(&mut g);
    let table: PageId = id(&g.h.run("newpage", json!({"generated": "terminal_blocks", "strip": s})).unwrap(), "page");
    let sheets = |g: &mut G| {
        let (o, doc) = (reports(&mut g.h), g.h.doc());
        let n = [drawn, table].map(|p| ecad_electrical::pages::generated::sheets_of(&doc, p, Some(&o)));
        // As many are drawn as the book counts: the table names the strip again at the top of each further one.
        let again = texts(&parts(&mut g.h, table)).iter().filter(|(t, _)| t.contains("-X01") && t.contains("(cont.)")).count();
        assert_eq!(again + 1, n[1]);
        n
    };
    let was = sheets(&mut g);
    let edit = |g: &mut G, edit: &str, at: &str| g.h.run("stripposition", json!({"strip": s, "edit": edit, "at": at})).map(|_| ());
    edit(&mut g, "new_sheet", "3").unwrap();
    assert_eq!(sheets(&mut g), was.map(|n| n + 1));
    assert!(edit(&mut g, "new_sheet", "1").is_err(), "the first starts its sheet anyway");
    edit(&mut g, "insert", "1").unwrap();
    let doc = g.h.doc();
    let marked: Vec<String> = ecad_electrical::terminal_strips::strip_of(&doc, g.x1)
        .unwrap()
        .blocks()
        .filter(|(_, b)| b.new_sheet)
        .map(|(_, b)| b.label.to_string())
        .collect();
    assert_eq!(marked, ["4"], "with its terminal");
    edit(&mut g, "same_sheet", "4").unwrap();
    assert_eq!(sheets(&mut g), was);
    g.h.checks_as_built("strip page");
}

/// Text heights follow the text styles.
#[test]
fn text_heights_follow_the_text_styles() {
    let mut g = fixture(0x46_04);
    let page = strip_page(&mut g);
    let height = |p: &[Part]| texts(p).into_iter().find(|(t, _)| t == "+CP1").map(|(_, h)| h).unwrap();
    let before = height(&parts(&mut g.h, page));
    // A text's height is its text style's; the strip's location is a location label, in the
    // `location` text style.
    g.h.run("setstyle", json!({"catalogue": "text", "id": "location", "fields": {"height": 3.5}})).unwrap();
    let after = height(&parts(&mut g.h, page));
    assert!((after - 3.5).abs() < 1e-9 && (before - 1.5).abs() < 1e-9, "{before} → {after}");
}

/// The redraw, when the page is looked at after an edit (the edit itself may draw it once with what it shows already): for a
/// wire on -X01:3, its cable's type and its far device.
/// An edit no strip shows leaves the drawing as it is.
#[test]
fn the_shown_strip_page_redraws_only_for_its_strip() {
    let mut g = fixture(0x46_05);
    let page = strip_page(&mut g);
    // An edit no strip shows.
    let other: DeviceId = id(&g.h.run("newpage", json!({"title": "P2"})).unwrap(), "page");
    let _ = other;
    let m2: DeviceId = id(&place(&mut g.h, "coil", (100.0, 200.0)), "device");
    g.h.activate(page);
    let drawn = |h: &mut H| h.pv(|p, pages| pages.doc(p.pages[&page].uid.unwrap()).unwrap().doc.model.clone());
    let before = drawn(&mut g.h);
    let (n, _) = counted(&mut g.h, "partset", json!({"device": m2.hex(), "manufacturer": "Acme", "manufacturer_part_no": "P-1"}));
    assert!(n <= 2, "looked at once, the strip page was projected {n} times");
    assert!(drawn(&mut g.h) == before, "an edit no strip shows changes nothing on the strip page");
    // A strip change: -X01:3's wire gets a number.
    let doc = g.h.doc();
    let w3 = doc.ends_at(g.terms[2]).into_iter().next().map(|(w, _)| w).unwrap();
    let (n, named) = counted(&mut g.h, "wirenumber", json!({"wire": w3.hex(), "value": "W-77"}));
    assert!((1..=2).contains(&n), "the strip page redraws: {n}");
    assert!(named.expect("pages known").contains(&page));
    g.h.checks_as_built("strip page");
    // The cable's type: only -X01 is marked, the box shows the new type.
    let (n, _) = counted(&mut g.h, "setprop", json!({"cable": g.cable.hex(), "key": "cores", "value": "5G1.5"}));
    assert!((1..=2).contains(&n), "the strip page redraws for its cable's type: {n}");
    assert!(has(&parts(&mut g.h, page), "5G1.5"));
    // The far device's description.
    let (n, _) = counted(&mut g.h, "setprop", json!({"device": g.m1.hex(), "key": "description", "value": "Fan"}));
    assert!((1..=2).contains(&n), "the strip page redraws for its far device's description: {n}");
    assert!(has(&parts(&mut g.h, page), "Fan"));
    g.h.checks_as_built("strip page");
}

/// Switching the style is one transaction each way; undo takes it back.
#[test]
fn switching_the_style_is_one_transaction() {
    let mut g = fixture(0x46_06);
    let page = strip_page(&mut g);
    let head = g.h.head();
    g.h.run("setdefault", json!({"key": "terminal_block.plan.style", "level": "page", "page": page.hex(), "value": "table"})).unwrap();
    assert_eq!(g.h.head(), head + 1);
    let p = parts(&mut g.h, page);
    assert!(has(&p, "Clamp 1 target"), "the table");
    g.h.cmdline("u");
    let p = parts(&mut g.h, page);
    assert!(!has(&p, "Clamp 1 target") && has(&p, "-W01"), "the graphic again");
    // The project default reaches a page with no style of its own.
    let plain: PageId = id(&g.h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap(), "page");
    assert!(has(&parts(&mut g.h, plain), "Clamp 1 target"));
    g.h.run("setdefault", json!({"key": "terminal_block.plan.style", "level": "project", "value": "graphic"})).unwrap();
    assert!(!has(&parts(&mut g.h, plain), "Clamp 1 target"));
    g.h.checks_as_built("strip page");
}

/// `style` on another kind of page is refused with its words; nothing recorded.
#[test]
fn style_is_only_for_a_terminal_block_plan_page() {
    let mut g = fixture(0x46_07);
    let head = g.h.head();
    let e = g.h.run("newpage", json!({"generated": "cover", "style": "graphic"})).unwrap_err();
    assert!(e.contains("`style` is for a terminal plan page (`generated: \"terminal_blocks\"`)"), "{e}");
    let e = g.h.run("newpage", json!({"generated": "terminal_blocks", "style": "wavy"})).unwrap_err();
    assert!(e.contains(r#"`style` must be one of "table", "graphic", or null"#), "{e}");
    assert_eq!(g.h.head(), head, "nothing recorded");
}

/// Print Book draws the same parts as the page (built fresh from the document), in ink but for PE's green and yellow.
#[test]
fn print_book_prints_what_the_page_shows() {
    let mut g = fixture(0x46_08);
    let page = strip_page(&mut g);
    let shown = parts(&mut g.h, page);
    let doc = g.h.doc();
    let printed = ecad_engine::pages::generated::parts_of(&doc, page, ecad_engine::project::engine_views().report_models(&doc).as_ref());
    assert_eq!(shown, printed);
    let content: Vec<Part> = shown.iter().filter(|p| p.layer == ecad_electrical::pages::generated::LAYER).cloned().collect();
    // PE positions are green and yellow (ACI 3 and 2); anything else coloured is a `?` mark.
    let flagged = content.iter().filter(|p| p.aci.is_some_and(|a| a != 2 && a != 3)).count();
    let missing = texts(&content).iter().filter(|(t, _)| t == "?").count();
    assert!(flagged <= missing * 2, "only PE and `?` marks are coloured ({flagged} coloured, {missing} `?`)");
}

/// A terminals page with no style stored still draws the table.
#[test]
fn an_old_terminal_blocks_page_still_draws_the_table() {
    let mut g = fixture(0x46_09);
    let page: PageId = id(&g.h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap(), "page");
    let doc = g.h.doc();
    assert_eq!(ecad_electrical::terminal_strips::pages::style_of(&doc, page), ecad_electrical::terminal_strips::pages::Style::Table);
    assert!(has(&parts(&mut g.h, page), "Clamp 1 target"));
}

/// Hostile and empty states: no strips; a `strip` naming a deleted device; a huge offer.
#[test]
fn empty_and_hostile_states_draw_without_crashing() {
    let mut h = H::new(0x46_0a);
    let page: PageId = id(&h.run("newpage", json!({"generated": "terminal_blocks", "style": "graphic"})).unwrap(), "page");
    assert!(has(&parts(&mut h, page), ecad_electrical::terminal_strips::pages::NO_STRIPS));
    let mut g = fixture(0x46_0b);
    g.h.run("strip", json!({"strip": g.x1.hex(), "offer": "999"})).unwrap();
    let page = strip_page(&mut g);
    let o = reports(&mut g.h);
    let n = ecad_electrical::pages::generated::sheets_of(&g.h.doc(), page, Some(&o));
    assert!((20..=40).contains(&n), "999 positions at about 40 a sheet: {n}");
    let _ = parts(&mut g.h, page);
    // The page's `strip` names a device that is then deleted.
    let mut doc = g.h.doc();
    doc.edit_parts(|parts| {
        parts.devices.remove(&g.x1);
    });
    let p = ecad_engine::pages::generated::parts_of(&doc, page, ecad_engine::project::engine_views().report_models(&doc).as_ref());
    assert!(texts(&p).iter().any(|(t, _)| t == "?"), "a flagged `?`");
}

/// Paging never splits a block and puts a block wider than the sheet on a sheet of its own.
#[test]
fn paginate_keeps_blocks_whole() {
    use ecad_electrical::terminal_strips::pages::{PositionBlock, paginate};
    let of = |widths: &[f64]| widths.iter().map(|w| PositionBlock { first: 0, end: 1, width: *w, new_sheet: false }).collect::<Vec<_>>();
    assert_eq!(paginate(&[], 100.0), vec![(0, 0)]);
    assert_eq!(paginate(&of(&[40.0, 40.0, 40.0]), 100.0), vec![(0, 2), (2, 3)]);
    assert_eq!(paginate(&of(&[150.0, 10.0]), 100.0), vec![(0, 1), (1, 2)]);
    assert_eq!(paginate(&of(&[f64::NAN, 10.0]), 100.0).len(), 1);
}

/// A style switch changes a page's sheet count on the document alone;
/// the shown page's frame (its Total) is still redrawn.
#[test]
fn a_style_switch_moves_the_total_on_the_shown_page() {
    let mut g = fixture(0x46_0c);
    g.h.run("strip", json!({"strip": g.x1.hex(), "offer": "45"})).unwrap();
    // 20 mm columns: 18 a sheet, so the graphic page has more sheets than the table's two.
    g.h.run("setdefault", json!({"key": "strippage.pitch", "level": "project", "value": "20"})).unwrap();
    let plain: PageId = id(&g.h.run("newpage", json!({"generated": "terminal_blocks"})).unwrap(), "page");
    g.h.activate(g.schematic);
    let total = |h: &mut H| {
        let o = reports(h);
        ecad_electrical::pages::generated::book_sheets_of(&h.doc(), Some(&o))
    };
    let before = total(&mut g.h);
    let (n, _) = counted(&mut g.h, "setdefault", json!({"key": "terminal_block.plan.style", "level": "project", "value": "graphic"}));
    let after = total(&mut g.h);
    assert_ne!(before, after, "the strip page has another sheet count than the table");
    assert_eq!(n, 1, "the shown page's frame (Total) is redrawn");
    g.h.check();
    let _ = plain;
}

/// A terminal symbol of one's own with a third clamp, made through the symbol builder: the clamp is joined to the others
/// inside, is on the copy's position, and a wire on it is in every plan, on clamp 2's side. The clamp is said with the wire,
/// at the terminal, not with the far end, and the terminal keeps its potential's name.
#[test]
fn a_wire_on_a_third_clamp_says_its_clamp_at_the_terminal() {
    let mut h = H::new(0x46_12);
    place(&mut h, "coil", (100.0, 255.0));
    place(&mut h, "coil", (100.0, 145.0));
    place(&mut h, "coil", (150.0, 100.0));
    let w = h.wire_pp(&[(100.0, 250.0), (100.0, 150.0)]).unwrap();
    h.run("potential", json!({"wire": w["wire"], "value": "L1"})).unwrap();
    let v = h.run("terminalblocks", json!({"from": [90, 200], "to": [110, 200]})).unwrap();
    let x1: DeviceId = id(&v, "strip");
    let doc = h.doc();
    let def = doc.devices()[&x1].definition.unwrap();
    // The built-in's four sides on the point grid, and a third clamp.
    let points = json!([
        {"key": ".edge.n", "label": "1", "at": [0, 5]}, {"key": ".edge.e", "label": "1", "at": [5, 0]},
        {"key": ".edge.s", "label": "1", "at": [0, -5]}, {"key": ".edge.w", "label": "1", "at": [-5, 0]},
        {"key": ".1.3", "at": [5, -5]},
    ]);
    let content = json!({
        "definition": def.hex(), "name": "Three-clamp terminal", "key": "threeclamp", "points": points,
        "graphics": [{"kind": "circle", "center": [0, 0], "radius": 5}], "slots": [{"text": "tag", "at": [-6, 0]}],
        "defaults": {"prefix": "X"}, "update": "all", "builtins": true,
    });
    h.run("symboledit", content).unwrap();
    let doc = h.doc();
    let third = doc.connection_points_of(x1).find(|(_, t)| t.key == PointKey::parse(".1.3").ok()).map(|(t, _)| t).expect("clamp 3");
    assert_eq!(doc.connection_points()[&third].label.as_deref(), Some("1"), "on the copy's position");
    h.wire_pp(&[(105.0, 195.0), (150.0, 195.0), (150.0, 105.0)]).unwrap();
    let doc = h.doc();
    let first = doc.connection_points_of(x1).find(|(_, t)| t.key == PointKey::parse(".edge.n").ok()).map(|(t, _)| t).unwrap();
    let net = |t| doc.connectivity().net_of_connection_point(t).unwrap();
    assert_eq!(net(third), net(first), "one piece of metal inside");
    let o = reports(&mut h);
    let row = o.rows.strips.get(x1).unwrap().rows[0].clone();
    assert_eq!(row.potentials[1].as_deref(), Some("L1"), "{row:#?}");
    let said = |cells: &[String]| cells.iter().any(|c| c.starts_with("clamp 3")) && cells.iter().any(|c| c == "-K03:A1");
    for t in [o.rows.terminal_block_table(Some(x1)).0, o.rows.terminal_block_plan_csv(None)] {
        assert!(t.rows.iter().any(|r| said(&r.iter().map(|c| c.text.clone()).collect::<Vec<_>>())), "{t:#?}");
    }
    let plan: PageId = id(&h.run("newpage", json!({"generated": "terminal_blocks", "strip": x1.hex()})).unwrap(), "page");
    for style in ["graphic", "table"] {
        h.run("setdefault", json!({"key": "terminal_block.plan.style", "level": "project", "value": style})).unwrap();
        let on: Vec<String> = texts(&parts(&mut h, plan)).into_iter().map(|t| t.0).collect();
        assert!(said(&on), "{style}: {on:?}");
        assert!(style == "table" || on.iter().any(|t| t == "L1"), "{on:?}");
    }
}
