//! Terminal strips on the demo project, as the review saw them: a strip placed across wires on a page with a function
//! and a location takes both, as every other device placed there does, and a PE terminal block placed into a
//! feed-through strip stays a PE terminal block.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::terminal_strips::terminal_blocks::positions;
use serde_json::json;

#[test]
fn a_strip_takes_its_pages_function_and_location_and_keeps_a_pe_block() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Terminals"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    ok(&mut h, r#"pageprops {"function":"=CONV","location":"+CP1"}"#);
    for x in [100, 120, 140] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},100],[{x},200]]}}"#));
    }
    let placed = h.state_mut().cad.run("terminalblocks", json!({"from": [90, 150], "to": [130, 150]})).unwrap();
    let strip: ecad_model::DeviceId = serde_json::from_value(placed["strip"].clone()).unwrap();
    let d = doc(&mut h);
    let x = &d.devices()[&strip];
    for a in [Aspect::Function, Aspect::Location] {
        let want = designations::page_key(&d.pages()[&page], a);
        assert!(want.is_some(), "the page has its {a:?}");
        assert_eq!(designations::device_key(x, a), want, "the strip takes the page's {a:?}");
    }
    // A PE terminal block into that feed-through strip.
    h.state_mut().cad.run("terminalblocks", json!({"from": [135, 150], "to": [145, 150], "strip": strip, "pe": true})).unwrap();
    let d = doc(&mut h);
    let types: Vec<(String, StarterKey)> = positions(&d, strip).into_iter().map(|p| (p.label, p.ty.key)).collect();
    assert_eq!(types.len(), 3, "{types:?}");
    assert_eq!(types.iter().filter(|(_, k)| *k == StarterKey::TerminalBlockPe).count(), 1, "one PE position: {types:?}");
}

/// A two-deck sensor terminal on the demo: one position holds two decks of S, + and −, each level labelled from
/// its deck number and role (`1.1S` … `1.2-`) in the strip plan and on the strip page, as a double-deck 3-wire
/// sensor terminal is printed.
#[test]
fn a_two_deck_sensor_terminal_labels_each_deck_and_role() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-sen2-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Sensors"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},100],[{x},400]]}}"#));
    }
    // One fence per level, top deck first, across the same two wires: positions 1 and 2 take all six levels.
    let levels = ["1S", "1+", "1-", "2S", "2+", "2-"];
    let mut strip: Option<ecad_model::DeviceId> = None;
    for (i, level) in levels.iter().enumerate() {
        let y = 120 + 40 * i;
        let mut p = json!({"type": "SEN2", "level": level, "from": [90, y], "to": [130, y]});
        if let Some(s) = strip {
            p["strip"] = json!(s);
        }
        let placed = h.state_mut().cad.run("terminalblocks", p).unwrap_or_else(|e| panic!("level {level}: {e}"));
        strip = Some(serde_json::from_value(placed["strip"].clone()).unwrap());
    }
    let strip = strip.unwrap();
    let d = doc(&mut h);
    let ps = positions(&d, strip);
    assert_eq!(ps.len(), 2, "two positions");
    assert!(ps.iter().all(|p| p.ty.count() == 6 && p.levels.len() == 6), "each position has its six levels");
    let plan = h.state_mut().cad.run("stripplan", json!({"strip": strip, "limit": 100})).unwrap();
    let labels: Vec<String> = plan["strips"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] != "accessory")
        .filter_map(|r| r["label"].as_str().map(String::from))
        .collect();
    for p in ["1", "2"] {
        for l in levels {
            let want = format!("{p}.{l}");
            assert!(labels.contains(&want), "the plan prints {want}: {labels:?}");
        }
    }
    // The strip page prints the same labels, sheet by sheet.
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::NewStripPage);
    h.run_steps(6);
    let strip_page = *doc(&mut h).page_order().last().unwrap();
    let mut printed = Vec::new();
    for i in 0..8 {
        h.state_mut().show_page(strip_page).unwrap();
        if !h.state_mut().show_sheet(strip_page, i) && i > 0 {
            break;
        }
        h.run_steps(4);
        let Ok(d) = h.state().cad.session.doc() else { continue };
        printed.extend(d.model.iter().filter_map(|e| match &e.kind {
            cadcraft_engine::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        }));
    }
    for p in ["1", "2"] {
        for l in levels {
            let want = format!("{p}.{l}");
            assert!(printed.contains(&want), "the strip page prints {want}: {printed:?}");
        }
    }
    // A terminal strip's tag, as every other terminal type's.
    let tag = ecad_electrical::devices::tags::tag_of(&doc(&mut h), strip).map(String::from);
    assert!(tag.as_deref().is_some_and(|t| t.starts_with("-X")), "{tag:?}");
}

/// Feed-through terminals placed with a given `position` past a gap keep it, as a pack numbers a strip `27–34`
/// after its first terminals: the first crossing takes the given number, the next ones count on from it, and the
/// reply names the positions used. A given position already on the strip is refused.
#[test]
fn a_given_feed_through_position_past_a_gap_is_kept() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-gap-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Gap"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120, 140, 160, 180, 200] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},100],[{x},400]]}}"#));
    }
    let first = h.state_mut().cad.run("terminalblocks", json!({"from": [90, 150], "to": [130, 150]})).unwrap();
    let strip: ecad_model::DeviceId = serde_json::from_value(first["strip"].clone()).unwrap();
    let placed = h.state_mut().cad.run("terminalblocks", json!({"from": [135, 150], "to": [190, 150], "strip": strip, "position": "27"})).unwrap();
    let used: Vec<&str> = placed["connection_points"].as_array().unwrap().iter().filter_map(|p| p["position"].as_str()).collect();
    assert_eq!(used, ["27", "28", "29"], "the reply names the positions used: {placed}");
    let d = doc(&mut h);
    let labels: Vec<String> = positions(&d, strip).into_iter().map(|p| p.label).collect();
    assert_eq!(labels, ["1", "2", "27", "28", "29"], "the gap is kept on the strip");
    // A given position the strip already has is refused, and nothing is placed.
    let taken = h.state_mut().cad.run("terminalblocks", json!({"from": [195, 160], "to": [205, 160], "strip": strip, "position": "28"}));
    assert!(taken.is_err(), "position 28 is taken: {taken:?}");
    assert_eq!(positions(&doc(&mut h), strip).len(), 5, "nothing placed on a refusal");
    // As the bench calls it: the type and level named.
    let named = h
        .state_mut()
        .cad
        .run("terminalblocks", json!({"from": [195, 170], "to": [205, 170], "strip": strip, "type": "Feedthrough", "level": "1", "position": "40"}))
        .unwrap();
    assert_eq!(named["connection_points"][0]["position"], "40", "{named}");
}

/// A fuse terminal prints its position's rating to its left, at mid-height, in the drawing's short form (`6.3A T`), built
/// from the typed rating; a position with no rating prints nothing. One symbol's rating can be hidden on its own.
#[test]
fn a_fuse_terminal_prints_its_rating_to_its_left() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-fuse-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Fuses"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 140, 180] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},100],[{x},400]]}}"#));
    }
    let placed = h.state_mut().cad.run("terminalblocks", json!({"type": "FUSE", "from": [90, 250], "to": [190, 250]})).unwrap();
    let strip = placed["strip"].clone();
    let at: Vec<String> = placed["connection_points"].as_array().unwrap().iter().map(|p| p["position"].as_str().unwrap().to_string()).collect();
    assert_eq!(at.len(), 3);
    for (p, v) in [(&at[0], "6.3A T"), (&at[1], "2A T")] {
        h.state_mut().cad.run("setprop", json!({"device": strip, "key": format!("rating.{p}"), "value": v})).unwrap();
    }
    h.run_steps(2);
    let ratings = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>| -> Vec<(String, f64, String, bool)> {
        let texts = h.state_mut().cad.run("pagetexts", json!({})).unwrap();
        texts["texts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["kind"] == "description" && t["component"] == strip)
            .map(|t| {
                (
                    t["value"].as_str().unwrap().to_string(),
                    t["at"][0].as_f64().unwrap(),
                    t["representation"].as_str().unwrap().to_string(),
                    t["shown"] == true,
                )
            })
            .collect::<Vec<_>>()
    };
    let by_x = |mut v: Vec<(String, f64, String, bool)>| {
        v.sort_by(|a, b| a.1.total_cmp(&b.1));
        v
    };
    let shown = by_x(ratings(&mut h));
    let values: Vec<&str> = shown.iter().map(|r| r.0.as_str()).collect();
    assert_eq!(values, ["6.3A T", "2A T"], "the rated positions print, in the drawing's form; the third prints nothing");
    for (r, x) in shown.iter().zip([100.0, 140.0]) {
        assert!(r.1 < x, "{} sits left of its terminal at x={x}: {}", r.0, r.1);
    }
    // Hidden on the first symbol alone.
    h.state_mut().cad.run("textplace", json!({"representation": shown[0].2, "kind": "rating", "shown": false})).unwrap();
    let after = by_x(ratings(&mut h));
    assert_eq!(after.iter().map(|r| r.3).collect::<Vec<_>>(), [false, true], "{after:?}");
}

/// A row of eight fuse terminals at a 30 mm pitch, as a pack draws a strip across its circuits: the strip's tag
/// prints once, beside the first terminal of the run, and each terminal prints its number once.
#[test]
fn a_run_of_terminals_prints_its_tag_once_and_each_number_once() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-run-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Heaters"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for i in 0..8 {
        let x = 60 + 30 * i;
        ok(&mut h, &format!(r#"wire {{"points":[[{x},240],[{x},120]]}}"#));
    }
    let placed = h.state_mut().cad.run("terminalblocks", json!({"type": "FUSE", "from": [50, 200], "to": [280, 200]})).unwrap();
    let strip = placed["strip"].clone();
    h.run_steps(2);
    let texts = h.state_mut().cad.run("pagetexts", json!({})).unwrap();
    let mine: Vec<&serde_json::Value> = texts["texts"].as_array().unwrap().iter().filter(|t| t["component"] == strip && t["shown"] == true).collect();
    let tags: Vec<f64> = mine.iter().filter(|t| t["kind"] == "tag").map(|t| t["at"][0].as_f64().unwrap()).collect();
    assert_eq!(tags.len(), 1, "the strip tag prints once for the run: {tags:?}");
    assert!(tags[0] < 90.0, "beside the first terminal: {tags:?}");
    let mut numbers: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for t in mine.iter().filter(|t| t["connection_point"].is_string()) {
        *numbers.entry(t["representation"].as_str().unwrap().to_string()).or_default() += 1;
    }
    assert_eq!(numbers.len(), 8, "every terminal prints its number: {numbers:?}");
    assert!(numbers.values().all(|n| *n == 1), "once each: {numbers:?}");
}

/// A strip's tag sits to the left of the first terminal of its run, at mid-height, clear of the wire through it: a
/// feed-through strip, a level of a two-level strip, and a fuse strip, whose tag sits above the first fuse's rating.
#[test]
fn a_strips_tag_sits_left_of_its_first_terminal_clear_of_the_wire() {
    let tmp = tempfile::Builder::new().prefix("ecad-strip-demo-tag-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    ok(&mut h, r#"newpage {"title":"Strip tags"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    // Three rows of three wires each, top to bottom: feed-through, a two-level strip's level 1, fuses.
    let rows = [(300, json!({})), (200, json!({"type": "x2", "level": "1"})), (100, json!({"type": "FUSE"}))];
    for x in [60, 90, 120] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},340],[{x},60]]}}"#));
    }
    let mut strips = Vec::new();
    let mut fuse_first = None;
    for (y, extra) in &rows {
        let mut p = json!({"from": [50, y], "to": [130, y]});
        p.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let placed = h.state_mut().cad.run("terminalblocks", p).unwrap();
        strips.push(placed["strip"].clone());
        fuse_first = placed["connection_points"][0]["position"].as_str().map(str::to_string);
    }
    let fuse = strips[2].clone();
    let first = fuse_first.expect("the fuse row placed its terminals");
    h.state_mut().cad.run("setprop", json!({"device": fuse, "key": format!("rating.{first}"), "value": "6.3A T"})).unwrap();
    h.run_steps(2);
    let texts = h.state_mut().cad.run("pagetexts", json!({})).unwrap();
    let rows_of = |kind: &str, strip: &serde_json::Value| -> Vec<[f64; 4]> {
        texts["texts"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["component"] == *strip && t["shown"] == true && t["kind"] == kind)
            .map(|t| {
                let b = &t["box"];
                let (a, c) = (&b[0], &b[1]);
                let (x0, x1) = (a[0].as_f64().unwrap(), c[0].as_f64().unwrap());
                let (y0, y1) = (a[1].as_f64().unwrap(), c[1].as_f64().unwrap());
                [x0.min(x1), y0.min(y1), x0.max(x1), y0.max(y1)]
            })
            .collect()
    };
    for ((y, _), strip) in rows.iter().zip(&strips) {
        let y = f64::from(*y);
        let tags = rows_of("tag", strip);
        assert_eq!(tags.len(), 1, "one tag for the row at y={y}: {tags:?}");
        let [x0, y0, x1, y1] = tags[0];
        // The first terminal's wire runs at x=60 from y=60 to y=340: the tag's box stays left of it.
        assert!(x1 < 60.0, "the tag at y={y} sits left of the first terminal's wire: {:?}", tags[0]);
        assert!(x0 > 30.0, "and beside it, not far off: {:?}", tags[0]);
        if *strip == fuse {
            // The first fuse's rating sits at mid-height to its left; the tag sits above it, still left of the wire.
            let ratings = rows_of("description", strip);
            let r = ratings.iter().find(|r| r[2] < 60.0).copied().unwrap_or_else(|| panic!("a rating left of the first fuse: {ratings:?}"));
            assert!(y0 >= r[3], "the fuse strip's tag sits above the first rating: tag {:?}, rating {r:?}", tags[0]);
        } else {
            assert!(y0 < y && y < y1, "the tag at y={y} sits at the terminal's mid-height: {:?}", tags[0]);
        }
    }
}
