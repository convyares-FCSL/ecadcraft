//! A terminal's wires stop at its circle: on the demo's strip -X02, each terminal offers a connection point on the
//! top, right, bottom and left of its circle, and no drawn wire segment passes inside a circle.

use ecad_app::shell::app::App;
use ecad_model::geometry::geom::Pt;
use ecad_model::{Document, Subject};
use serde_json::{Value, json};

/// The demo, built from the checked-in command list and opened.
pub(super) fn demo_app(tag: &str) -> (tempfile::TempDir, App) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-terminal-edges-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut t = App::new(None).unwrap();
    t.close_project();
    t.open_project(&path).unwrap();
    (tmp, t)
}

/// The demo's document.
fn demo_doc(tag: &str) -> Document {
    let (_tmp, mut t) = demo_app(tag);
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap()
}

/// The shortest distance from `c` to the segment `a`–`b`.
fn distance(c: Pt, a: Pt, b: Pt) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((c.x - a.x) * dx + (c.y - a.y) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (px, py) = (a.x + t * dx, a.y + t * dy);
    ((c.x - px).powi(2) + (c.y - py).powi(2)).sqrt()
}

#[test]
fn a_terminals_wires_stop_at_its_circle_and_it_offers_four_sides() {
    let doc = demo_doc("x02");
    let x02 = doc.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&doc, *c) == Some("-X02")).expect("-X02");
    let mut circles = Vec::new();
    for (_, r) in doc.representations_of(Subject::Device(x02)) {
        let Some((def, pl)) = ecad_electrical::devices::tags::rep_definition(&doc, r) else { continue };
        let centre_and_radius = def.graphics.iter().find_map(|g| match g {
            ecad_model::Primitive::Circle { center, radius } => Some((pl.apply(*center), *radius)),
            _ => None,
        });
        let Some((centre, radius)) = centre_and_radius else { continue };
        assert_eq!(def.connection_points.len(), 4, "a terminal offers a connection point on each side of its circle");
        for p in &def.connection_points {
            let d = ((p.at.x - 0.0).powi(2) + (p.at.y - 0.0).powi(2)).sqrt();
            assert!((d - radius).abs() < 1e-9, "each point sits on the circle: {:?} at {d} from the centre", p.key);
        }
        circles.push((centre, radius, r.page));
    }
    assert_eq!(circles.len(), 3, "-X02 is drawn as three terminals");
    for route in doc.routes().values() {
        for w in route.points.windows(2) {
            for (centre, radius, page) in &circles {
                if route.page != *page {
                    continue;
                }
                let d = distance(*centre, w[0], w[1]);
                assert!(d >= radius - 1e-6, "a wire segment {:?}–{:?} passes inside the terminal at {centre:?} ({d} < {radius})", w[0], w[1]);
            }
        }
    }
}

// What the demo's terminal strip plan, wire list and checks read: each wire under the clamp it lands on (`in` the first,
// `out` the second), whatever points a terminal offers. Rows by target and wire number, never by ID.
const STRIP_PLAN: &[&str] = &[
    "-X01 1.1 c1[] c2[-Q01:1 L1-01]",
    "-X01 2.1 c1[] c2[-Q01:3 L2-01]",
    "-X01 3.1 c1[] c2[-Q01:5 L3-01]",
    "-X01 4.1 c1[] c2[-Q02:3 N-02]",
    "-X01 5.1 c1[] c2[-G01:PE PE]",
    "-X02 1.1 c1[-F11:2  -W01 1] c2[-M01:U1 L1-06]",
    "-X02 2.1 c1[-F11:4  -W01 2] c2[-M01:V1 L2-05]",
    "-X02 3.1 c1[-F11:6  -W01 3] c2[-M01:W1 L3-05]",
];
const WIRE_LIST: &[&str] = &[
    // -W01's cores carry no number (the demo does not number cores): they are one row with none.
    ": -F11:2 -F11:4 -F11:6 -X02:1 -X02:2 -X02:3 | -W01 core 1 -W01 core 2 -W01 core 3",
    "0V-01: -G01:- -H01:X2 -H02:X2 -K01:A2",
    "24V-01: -G01:+ -K01:31 -Q03:1",
    "24V-02: -K01:23 -Q03:2 -S01:11",
    "24V-03: -K01:13 -S01:12 -S02:13",
    "24V-04: -F11:11 -K01:14 -S02:14",
    "24V-05: -F11:12 -K01:A1",
    "24V-06: -H01:X1 -K01:24",
    "24V-07: -H02:X1 -K01:32",
    "L1-01: -Q01:1 -X01:1",
    "L1-02: -Q01:2 -Q02:1 -Q11:1",
    "L1-03: -G01:L -Q02:2",
    "L1-04: -K01:1 -Q11:2",
    "L1-05: -F11:1 -K01:2",
    "L1-06: -M01:U1 -X02:1",
    "L2-01: -Q01:3 -X01:2",
    "L2-02: -Q01:4 -Q11:3",
    "L2-03: -K01:3 -Q11:4",
    "L2-04: -F11:3 -K01:4",
    "L2-05: -M01:V1 -X02:2",
    "L3-01: -Q01:5 -X01:3",
    "L3-02: -Q01:6 -Q11:5",
    "L3-03: -K01:5 -Q11:6",
    "L3-04: -F11:5 -K01:6",
    "L3-05: -M01:W1 -X02:3",
    "N-01: -G01:N -Q02:4",
    "N-02: -Q02:3 -X01:4",
    "PE: -G01:PE -X01:5",
];
const CHECKS: &[&str] = &[
    "cable-no-length -W01",
    "core-open -W01 GNYE",
    "function-unused -K01 is =PUMP, but none of its symbols is in =PUMP",
    "no-part +CP1's enclosure",
    "no-part -B01",
    "no-part -B01 X01",
    "no-part -F11",
    "no-part -H01",
    "no-part -H02",
    "no-part -Q03",
    "no-part -S01",
    "no-part -S02",
    "no-part -W01's gland M20, cabinet end",
    "no-part -W01's gland M20, field end",
    "no-part rail 1 on +CP1",
    "no-part trunking 1 on +CP1",
    "no-rating -B01 has no rating",
    "no-rating -H01 has no rating",
    "no-rating -H02 has no rating",
    "no-rating -K01 has no rating",
    "no-rating -M01 has no rating",
    "no-rating -Q02 has no rating",
    "no-rating -Q03 has no rating",
    "power-load-missing -G01 has no load whose current is known; not checked against the 5 A it gives",
    "power-load-missing -Q11 has no load whose current is known; not checked against the 4 A it gives",
    "power-no-capacity -Q03 has loads but no rated current",
    "power-no-load-data 5 loads under sources have no current, power or supply current",
    "power-no-supply 24V has no supply typed; power on its nets gives no current",
    "power-no-supply L1 has no supply typed; power on its nets gives no current",
    "power-no-supply L2 has no supply typed; power on its nets gives no current",
    "power-no-supply L3 has no supply typed; power on its nets gives no current",
    "rating-no-data 19 protected wires and cables have no rating data",
    "rating-no-table -W01: No rating table chosen",
    "required-blank 1 cable has no End location",
    "required-blank 1 cable has no Manufacturer",
    "required-blank 1 cable has no Manufacturer Part No",
    "required-blank 1 cable type has no Cores offered",
    "required-blank 1 cable type has no Manufacturer",
    "required-blank 1 cable type has no Manufacturer Part No",
    "required-blank 1 device has no Description",
    "required-blank 10 parts have no Manufacturer",
    "required-blank 10 parts have no Manufacturer Part No",
    "required-blank 15 devices have no Function",
    "required-blank 2 terminal strips' terminals have no Manufacturer",
    "required-blank 2 terminal strips' terminals have no Manufacturer Part No",
    "required-blank 3 wires have no Colours",
    "required-blank 3 wires have no Size",
    "required-blank 4 locations and functions have no Description",
    "required-blank 6 parts have no Qty",
    "required-blank 6 parts have no Unit",
    "trunking-fill-no-data Trunking 1 on +CP1: no outer diameter for 0.5, 2.5, none mm²",
    "unconnected -B01:1",
    "unconnected -B01:3",
    "unconnected -B01:4",
    "unconnected -M01:PE",
    "voltdrop-missing Cables with no volt drop, no length: 1",
    "voltdrop-missing Cables with no volt drop, no supply typed for the potential: 1",
];

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

#[test]
fn the_strip_plan_wire_list_and_checks_read_the_demos_connections() {
    let (_tmp, mut t) = demo_app("reads");
    let mut run = |cmd: &str| t.cad.run(cmd, json!({})).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    let plan = run("stripplan");
    let mut rows = Vec::new();
    for s in plan["strips"].as_array().unwrap() {
        for r in s["rows"].as_array().unwrap() {
            let clamp = |i: usize| {
                let mut v: Vec<String> = r["clamps"][i]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .iter()
                    .map(|x| {
                        let parts = [text(&x["target"]), text(&x["wire_number"]), text(&x["cable"]), text(&x["core"])];
                        parts.join(" ").trim().to_string()
                    })
                    .collect();
                v.sort();
                v.join("/")
            };
            rows.push(format!("{} {}.{} c1[{}] c2[{}]", text(&s["tag"]), text(&r["position"]), r["level"], clamp(0), clamp(1)));
        }
    }
    assert_eq!(rows, STRIP_PLAN, "the terminal strip plan");
    // Each wire number with every end it reaches and its cable cores: the connections, whatever order the rows pair
    // them in.
    let mut by_number: std::collections::BTreeMap<String, (std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)> =
        Default::default();
    for r in run("wirelist")["rows"].as_array().unwrap() {
        let e = by_number.entry(text(&r["wire_number"])).or_default();
        e.0.extend([text(&r["from"]), text(&r["to"])]);
        if !text(&r["cable"]).is_empty() {
            e.1.insert(text(&r["cable"]));
        }
    }
    let wires: Vec<String> = by_number
        .into_iter()
        .map(|(n, (ends, cables))| {
            let ends = ends.into_iter().collect::<Vec<_>>().join(" ");
            if cables.is_empty() { format!("{n}: {ends}") } else { format!("{n}: {ends} | {}", cables.into_iter().collect::<Vec<_>>().join(" ")) }
        })
        .collect();
    assert_eq!(wires, WIRE_LIST, "the wire list");
    let mut checks: Vec<String> =
        run("checks")["checks"].as_array().unwrap().iter().map(|c| format!("{} {}", text(&c["kind"]), text(&c["which"]))).collect();
    checks.sort();
    assert_eq!(checks, CHECKS, "the checks");
}

/// A row of terminals joined by a jumper bar is drawn as a strip line: one dashed line through the row, first
/// terminal to last; and a level of a multi-level terminal block has no level tick above its circle (its label names
/// the level).
#[test]
fn a_jumpered_row_is_one_line_through_its_terminals_without_ticks() {
    let (_tmp, mut t) = demo_app("strip-line");
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let x02 = doc.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&doc, *c) == Some("-X02")).expect("-X02");
    t.cad.run("jumper", json!({"strip": serde_json::to_value(x02).unwrap(), "positions": "1-3"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let mut circles = Vec::new();
    for (_, r) in doc.representations_of(Subject::Device(x02)) {
        let Some((def, pl)) = ecad_electrical::devices::tags::rep_definition(&doc, r) else { continue };
        let Some(centre) = def.graphics.iter().find_map(|g| match g {
            ecad_model::Primitive::Circle { center, .. } => Some(*center),
            _ => None,
        }) else {
            continue;
        };
        circles.push((pl.apply(centre), r.page));
    }
    assert_eq!(circles.len(), 3, "-X02 is drawn as three terminals");
    let page = circles[0].1;
    let (lo, hi) = circles.iter().fold((f64::MAX, f64::MIN), |(lo, hi), (c, _)| (lo.min(c.x), hi.max(c.x)));
    let parts = ecad_electrical::terminal_strips::jumper_bars::parts_on_page(&doc, page);
    let through = parts.iter().any(|p| p.a.x.min(p.b.x) <= lo + 1e-6 && p.a.x.max(p.b.x) >= hi - 1e-6);
    assert!(through, "one line runs from the first terminal to the last: {parts:?}");
    // The row's position labels sit clear of the line.
    let y = circles[0].0.y;
    let rows = t.cad.run("pagetexts", json!({"page": page})).unwrap();
    let x02_value = serde_json::to_value(x02).unwrap();
    let labels: Vec<&Value> =
        rows["texts"].as_array().unwrap().iter().filter(|r| r["kind"] != "tag" && r["shown"] == true && r["component"] == x02_value).collect();
    assert!(!labels.is_empty(), "the row's labels: {rows}");
    for l in labels {
        let n = |i: usize, j: usize| l["box"][i][j].as_f64().unwrap();
        let crosses = n(0, 1).min(n(1, 1)) < y && n(0, 1).max(n(1, 1)) > y && n(0, 0).max(n(1, 0)) > lo && n(0, 0).min(n(1, 0)) < hi;
        assert!(!crosses, "label {} crosses the strip line at y {y}: {l}", l["value"]);
    }
    for t in ecad_electrical::terminal_strips::terminal_blocks::TYPES.iter().filter(|t| t.multi()) {
        for key in t.level_starters {
            for g in ecad_electrical::terminal_strips::terminal_blocks::graphics(*key).unwrap_or_default() {
                if let ecad_model::Primitive::Line { a, b } = g {
                    let above = a.y > 1.5 && b.y > 1.5 && a.x.abs() < 1.5 && b.x.abs() < 1.5;
                    assert!(!above, "{key:?} draws a level tick: {a:?}–{b:?}");
                }
            }
        }
    }
    drop(t);
}

/// An L/N/PE block's PE level draws no earth mark while its label, which names it PE, is shown: its symbol is the
/// circle alone, as packs draw it; the mark comes back only while that label is hidden.
#[test]
fn a_pe_level_shows_its_earth_mark_only_while_its_label_is_hidden() {
    let (_tmp, mut t) = demo_app("pe-mark");
    t.cad.run("newpage", json!({"title": "Earth"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let page = *doc.page_order().last().unwrap();
    t.show_page(page).unwrap();
    t.cad.run("wire", json!({"points": [[110, 100], [110, 200]]})).unwrap();
    t.cad.run("terminalblocks", json!({"from": [100, 150], "to": [120, 150], "type": "LNPE", "level": "PE"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let (rep, lines) = doc
        .representations_on(page)
        .find_map(|(rid, r)| {
            let (def, _) = ecad_electrical::devices::tags::rep_definition(&doc, r)?;
            let starter = ecad_electrical::devices::tags::rep_starter(&doc, r)?;
            ecad_electrical::terminal_strips::terminal_blocks::of_starter(starter.key)?;
            Some((rid, def.graphics.iter().filter(|g| matches!(g, ecad_model::Primitive::Line { .. })).count()))
        })
        .expect("the PE level is placed");
    assert_eq!(lines, 0, "the PE level's symbol is its circle alone");
    let marks = |doc: &Document| {
        let labelled = ecad_engine::devices::draw::all_texts_on_page(doc, page)
            .into_iter()
            .filter(|x| x.shown && matches!(x.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)))
            .map(|x| x.text.rep)
            .collect();
        ecad_electrical::terminal_strips::terminal_blocks::level_ticks(doc, page, &labelled)
    };
    assert!(marks(&doc).is_empty(), "a labelled PE level draws no mark");
    for x in ecad_engine::devices::draw::all_texts_on_page(&doc, page).iter().filter(|x| x.text.rep == rep) {
        if let ecad_electrical::devices::texts::TextOf::ConnectionPoint(p) = x.text.of {
            t.cad.run("textplace", json!({"representation": rep, "kind": "point_label", "connection_point": p, "shown": false})).unwrap();
        }
    }
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let now = marks(&doc);
    assert!(!now.is_empty() && now.iter().all(|p| p.rep == rep), "the PE level with its label hidden shows its earth mark: {now:?}");
    drop(t);
}

/// A level of a multi-level terminal block shows its level ticks only while its label, which names the level, is
/// hidden.
#[test]
fn a_level_shows_its_ticks_only_while_its_label_is_hidden() {
    let (_tmp, mut t) = demo_app("ticks");
    t.cad.run("newpage", json!({"title": "Levels"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let page = *doc.page_order().last().unwrap();
    t.show_page(page).unwrap();
    for x in [100, 120] {
        t.cad.run("wire", json!({"points": [[x, 100], [x, 200]]})).unwrap();
    }
    t.cad.run("terminalblocks", json!({"from": [90, 150], "to": [130, 150], "type": "x2", "level": "1"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let ticks = |doc: &Document| {
        let labelled = ecad_engine::devices::draw::all_texts_on_page(doc, page)
            .into_iter()
            .filter(|x| x.shown && matches!(x.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)))
            .map(|x| x.text.rep)
            .collect();
        ecad_electrical::terminal_strips::terminal_blocks::level_ticks(doc, page, &labelled)
    };
    assert!(ticks(&doc).is_empty(), "labelled levels draw no ticks");
    // Hide one level's labels.
    let shown = ecad_engine::devices::draw::all_texts_on_page(&doc, page);
    let rep = shown
        .iter()
        .find(|x| x.shown && matches!(x.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)))
        .map(|x| x.text.rep)
        .expect("a level with a shown label");
    for x in shown.iter().filter(|x| x.text.rep == rep) {
        if let ecad_electrical::devices::texts::TextOf::ConnectionPoint(p) = x.text.of {
            t.cad.run("textplace", json!({"representation": rep, "kind": "point_label", "connection_point": p, "shown": false})).unwrap();
        }
    }
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let now = ticks(&doc);
    assert!(!now.is_empty() && now.iter().all(|p| p.rep == rep), "the hidden level alone shows its ticks: {now:?}");
    drop(t);
}

/// A jumper bar whose terminals are drawn in two places: each terminal draws its own piece toward the positions it is
/// jumpered to, so the row's last terminal shows a stub toward the one drawn elsewhere, that one a stub back, and no
/// line runs between them; every piece is level (no elbows).
#[test]
fn a_jumper_bar_drawn_in_two_places_shows_two_stubs_and_no_line_between() {
    let (_tmp, mut t) = demo_app("stubs");
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let x02 = doc.devices().keys().copied().find(|c| ecad_electrical::devices::tags::tag_of(&doc, *c) == Some("-X02")).expect("-X02");
    let page = doc.representations_of(Subject::Device(x02)).next().expect("-X02 drawn").1.page;
    t.show_page(page).unwrap();
    // A fourth position of -X02, drawn away from its row.
    t.cad.run("place", json!({"symbol": "terminal_block", "at": [150, 120], "device": x02})).unwrap();
    t.cad.run("jumper", json!({"strip": serde_json::to_value(x02).unwrap(), "positions": "1-4"})).unwrap();
    let doc = t.project().unwrap().clone().read(&mut t.cad.session, |p, _| p.ledger.document().clone()).unwrap();
    let mut centres: Vec<Pt> = doc
        .representations_of(Subject::Device(x02))
        .filter_map(|(_, r)| {
            let (def, pl) = ecad_electrical::devices::tags::rep_definition(&doc, r)?;
            def.graphics.iter().find_map(|g| match g {
                ecad_model::Primitive::Circle { center, .. } => Some(pl.apply(*center)),
                _ => None,
            })
        })
        .collect();
    centres.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(centres.len(), 4, "-X02 drawn four times");
    let (row_end, far) = (centres[2], centres[3]);
    let parts = ecad_electrical::terminal_strips::jumper_bars::parts_on_page(&doc, page);
    assert!(parts.iter().all(|p| (p.a.y - p.b.y).abs() < 1e-6), "every piece is level: {parts:?}");
    let between = parts.iter().any(|p| p.a.x.min(p.b.x) < row_end.x + 5.0 && p.a.x.max(p.b.x) > far.x - 5.0);
    assert!(!between, "no line between the row and the terminal drawn elsewhere: {parts:?}");
    let stub_from = |c: Pt, right: bool| {
        parts.iter().any(|p| {
            let (l, r) = (p.a.x.min(p.b.x), p.a.x.max(p.b.x));
            let stub = ecad_electrical::terminal_strips::jumper_bars::STUB_MM + 1e-6;
            (p.a.y - c.y).abs() < 1e-6
                && if right { l <= c.x + 1e-6 && r > c.x && r <= c.x + stub } else { (r - c.x).abs() < 1e-6 && l < c.x && l >= c.x - stub }
        })
    };
    assert!(stub_from(row_end, true), "the row's last terminal shows a stub to the right: {parts:?}");
    assert!(stub_from(far, false), "the terminal drawn elsewhere shows a stub to the left: {parts:?}");
    drop(t);
}
