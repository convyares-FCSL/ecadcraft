//! The built-in symbols that draw themselves, and those for a single-line drawing, through the program's own commands.

use std::collections::BTreeSet;

use ecad_electrical::symbols::catalogue::{STARTERS, by_key};
use ecad_electrical::symbols::{SYMBOL_GRID_MM, Starter};
use ecad_model::{DeviceId, RepresentationId, Subject};
use serde_json::json;

use crate::common::{H, id};

fn place(h: &mut H, symbol: &str, at: (f64, f64)) -> (DeviceId, RepresentationId) {
    let v = h.run("place", json!({"symbol": symbol, "at": [at.0, at.1]})).unwrap_or_else(|e| panic!("{symbol}: {e}"));
    let c: DeviceId = id(&v, "device");
    let rep = h.doc().representations_of(Subject::Device(c)).next().unwrap().0;
    (c, rep)
}

fn labels(h: &mut H, c: DeviceId) -> BTreeSet<String> {
    h.doc().connection_points_of(c).filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string)).collect()
}

/// The numbers a symbol may draw.
fn allowed(s: &Starter) -> Vec<usize> {
    s.iso_definition().unwrap().smart.as_ref().and_then(|x| x.repeat.as_ref()).map(|r| r.allowed.all()).unwrap_or_default()
}

/// Every one of them is drawn with the fewest and with the most it may have: each point on the grid, and no name twice on its device.
#[test]
fn each_symbol_that_repeats_is_drawn_with_the_fewest_and_the_most() {
    let mut tried = 0;
    for s in STARTERS.iter() {
        let all = allowed(s);
        let (Some(fewest), Some(most)) = (all.first(), all.last()) else { continue };
        tried += 1;
        let mut h = H::new(5101);
        let (c, rep) = place(&mut h, s.key.to_string().as_str(), (100.0, 150.0));
        for n in [*most, *fewest] {
            h.run("symboldraws", json!({"copy": rep.hex(), "count": n})).unwrap_or_else(|e| panic!("{} with {n}: {e}", s.key));
            let doc = h.doc();
            doc.check_index().unwrap();
            doc.check().unwrap();
            let (def, _) = ecad_electrical::devices::tags::rep_definition(&doc, &doc.representations()[&rep]).unwrap();
            for p in &def.connection_points {
                let off = |v: f64| (v / SYMBOL_GRID_MM - (v / SYMBOL_GRID_MM).round()).abs() > 1e-9;
                assert!(!off(p.at.x) && !off(p.at.y), "{} with {n}: {} is off the grid", s.key, p.key);
            }
            let places: BTreeSet<_> = def.connection_points.iter().map(|p| (p.at.x as i64, p.at.y as i64)).collect();
            assert_eq!(places.len(), def.connection_points.len(), "{} with {n}: two points at one place", s.key);
            assert_eq!(labels(&mut h, c).len(), def.connection_points.len(), "{} with {n}: a name twice", s.key);
        }
    }
    assert!(tried >= 20, "{tried}");
}

/// What is printed at the points as more are drawn.
#[test]
fn the_names_go_on_as_they_do_on_a_device() {
    for (key, n, want) in [
        ("estop", 3, "11 12 21 22 31 32"),
        ("pbno", 2, "13 14 23 24"),
        ("tempnc", 2, "11 12 21 22"),
        ("power", 4, "L1 L2 L3 L4 T1 T2 T3 T4"),
        ("mcb1", 3, "1 2 3 4 5 6"),
        ("mccb", 4, "1 2 3 4 5 6 7 8"),
        ("rcd", 3, "1 2 3 4 5 6 N1 N2"),
        ("netswitch", 8, "+ - P1 P2 P3 P4 P5 P6 P7 P8 PE"),
    ] {
        let mut h = H::new(5102);
        let (c, rep) = place(&mut h, key, (100.0, 150.0));
        h.run("symboldraws", json!({"copy": rep.hex(), "count": n})).unwrap();
        assert_eq!(labels(&mut h, c).into_iter().collect::<Vec<_>>().join(" "), want, "{key}");
    }
}

/// One that joins a device is named by what is printed at its points, never by where they are in the symbol.
#[test]
fn power_contacts_join_a_contactor_by_their_printed_names() {
    let mut h = H::new(5103);
    let (k, _) = place(&mut h, "coil", (100.0, 150.0));
    h.run("place", json!({"symbol": "power", "device": k.hex(), "at": [200, 150]})).unwrap();
    assert_eq!(labels(&mut h, k).into_iter().collect::<Vec<_>>(), ["A1", "A2", "L1", "L2", "L3", "T1", "T2", "T3"]);
}

/// Every termination point of an earth bar is on one piece of copper and is earth, however many there are.
#[test]
fn an_earth_bar_with_more_points_is_still_one_net_of_earth() {
    let mut h = H::new(5104);
    let (bar, rep) = place(&mut h, "earthbar", (100.0, 200.0));
    for n in [4, 24] {
        h.run("symboldraws", json!({"copy": rep.hex(), "count": n})).unwrap();
        let doc = h.doc();
        let points: Vec<_> = doc.connection_points_of(bar).collect();
        assert!(points.len() == n && points.iter().all(|(_, p)| p.protective_earth), "{n}");
        let nets: BTreeSet<_> = points.iter().map(|(t, _)| doc.connectivity().net_of_connection_point(*t)).collect();
        assert_eq!(nets.len(), 1, "one net of {n}");
    }
}

/// So has a copy of it in the project, with more termination points than it starts with, and every one of them is earth.
#[test]
fn a_copy_of_the_earth_bar_is_one_net_of_earth_too() {
    let bar = by_key("earthbar").unwrap().iso_definition().unwrap();
    let smart = bar.smart.as_ref().unwrap();
    let shape = |g: &ecad_model::Graphic| serde_json::to_value(ecad_file::records::Primitive::from(&g.shape)).unwrap();
    let graphics: Vec<_> = smart.graphics.iter().map(|g| json!({"graphic": shape(&g.piece), "more": g.more})).collect();
    let points: Vec<_> = smart.points.iter().map(|p| json!({"key": p.piece.key, "at": [p.piece.at.x, p.piece.at.y], "more": p.more})).collect();
    let content = json!({"name": "Our bar", "key": "ourbar", "graphics": graphics, "points": points, "slots": [{"text": "tag", "at": [-10, 0]}],
        "defaults": {"prefix": "XE"}, "smart": {"repeat": smart.repeat}, "from": by_key("earthbar").unwrap().id.hex()});
    // With its joined points left as they were, and with them said.
    for (seed, bridges) in [(5106, None), (5107, Some(json!(bar.bridges)))] {
        let mut h = H::new(seed);
        let mut content = content.clone();
        if let Some(b) = bridges {
            content["bridges"] = b;
        }
        h.run("symbolnew", content).unwrap();
        let (c, rep) = place(&mut h, "ourbar", (100.0, 200.0));
        h.run("symboldraws", json!({"copy": rep.hex(), "count": 24})).unwrap();
        let doc = h.doc();
        let nets: BTreeSet<_> = doc.connection_points_of(c).map(|(t, _)| doc.connectivity().net_of_connection_point(t)).collect();
        assert_eq!((doc.connection_points_of(c).count(), nets.len()), (24, 1));
        assert!(doc.connection_points_of(c).all(|(_, p)| p.protective_earth));
    }
}

/// One tile for each symbol that draws itself and none for a size of it. A size is placed by its key, and a project that has it opens as it was.
#[test]
fn a_ready_size_is_in_no_list_and_still_placed_and_opened() {
    let sizes: Vec<&Starter> = STARTERS.iter().filter(|s| s.is_size()).collect();
    assert_eq!(sizes.len(), 14);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("sizes.ecadproj");
    let mut h = H::new(5108);
    let listed = h.run("symbols", json!({})).unwrap();
    let listed: Vec<String> = listed["symbols"].as_array().unwrap().iter().map(|s| s["key"].as_str().unwrap().to_string()).collect();
    for key in STARTERS.iter().filter(|s| !allowed(s).is_empty()).map(|s| s.key.to_string()) {
        assert_eq!(listed.iter().filter(|k| **k == key).count(), 1, "{key}");
    }
    let from = ecad_iso::symbols();
    for (i, s) in sizes.iter().enumerate() {
        let key = s.key.to_string();
        assert!(
            !listed.contains(&key)
                && ecad_electrical::symbols::project::search(&ecad_model::Document::default(), s.name).iter().all(|f| f.key != s.key),
            "{key}"
        );
        let of = from.iter().find(|a| a.key == key).and_then(|a| a.size_of.clone()).unwrap();
        assert!(!allowed(by_key(&of).unwrap()).is_empty(), "{key} is a size of {of}, which draws itself");
        place(&mut h, &key, (40.0 + 120.0 * (i % 5) as f64, 40.0 + 60.0 * (i / 5) as f64));
    }
    let before = h.doc();
    h.cfg(|p| p.storage.persistence = ecad_engine::Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    h.close_all();
    assert_eq!(crate::common::reopen(path.to_str().unwrap(), 5108).doc(), before);
}

/// A single-line symbol has points of its own, and can be looked at and not placed. No list of what can be placed has one.
#[test]
fn a_single_line_symbol_is_not_put_on_a_page() {
    let single: Vec<&Starter> = STARTERS.iter().filter(|s| !s.goes_on_a_page()).collect();
    assert_eq!(single.len(), 30);
    let schematic: BTreeSet<String> = STARTERS
        .iter()
        .filter(|s| s.goes_on_a_page())
        .flat_map(|s| s.iso_definition().unwrap().connection_points.iter().map(|p| p.key.to_string()))
        .collect();
    let mut h = H::new(5105);
    let listed = h.run("symbols", json!({})).unwrap();
    let listed: BTreeSet<&str> = listed["symbols"].as_array().unwrap().iter().filter_map(|s| s["key"].as_str()).collect();
    assert!(listed.contains("fuse") && single.iter().all(|s| !listed.contains(s.key.to_string().as_str())));
    let (motor, _) = place(&mut h, "motor3", (100.0, 200.0));
    let head = h.head();
    for s in single {
        for p in &s.iso_definition().unwrap().connection_points {
            assert!(!schematic.contains(&p.key.to_string()), "{} {}", s.key, p.key);
        }
        for p in
            [json!({"symbol": s.key.to_string(), "at": [200, 200]}), json!({"symbol": s.key.to_string(), "at": [200, 200], "device": motor.hex()})]
        {
            let why = h.run("place", p).unwrap_err();
            assert!(why.contains("single-line drawing"), "{}: {why}", s.key);
        }
        assert!(ecad_electrical::symbols::project::search(&ecad_model::Document::default(), s.name).iter().all(|f| f.key != s.key), "{}", s.key);
    }
    assert_eq!(h.head(), head, "nothing was placed");
    assert!(by_key("slfuse").is_some(), "it can be opened by its key");
}

/// In a project in inches a step is 0.2 in, so each point that is on a step of 5 mm in millimetres is on a step there too, and the
/// few that are on none, as those on the ring of a terminal block, are as far from it at that size.
#[test]
fn a_project_in_inches_draws_every_symbol_in_steps_of_a_fifth_of_an_inch() {
    let mut tried = 0;
    for (n, s) in STARTERS.iter().enumerate().filter(|(_, s)| s.goes_on_a_page()) {
        let mut h = H::new(5200 + n as u64);
        in_inches(&mut h);
        let page = h.first_page();
        if h.run("place", json!({"symbol": s.key.to_string(), "at": [4.0, 6.0]})).is_err() {
            continue;
        }
        let points: Vec<f64> = s.iso_definition().unwrap().connection_points.iter().flat_map(|p| [p.at.x, p.at.y]).collect();
        let is_step = |v: f64| (v / 5.0 - (v / 5.0).round()).abs() < 1e-6;
        tried += usize::from(points.iter().all(|v| is_step(*v)));
        let doc = h.doc();
        for (_, _, p) in ecad_model::connectivity::derive::connection_point_positions(&doc, page) {
            let off = |v: f64| (v / 0.2 - (v / 0.2).round()).abs() > 1e-6;
            let on_no_step = |v: f64| {
                points.iter().any(|d| !is_step(*d) && ((v / 0.2 - (v / 0.2).round()).abs() - (d / 5.0 - (d / 5.0).round()).abs()).abs() < 1e-6)
            };
            assert!((!off(p.x) || on_no_step(p.x)) && (!off(p.y) || on_no_step(p.y)), "{}: {p:?}", s.key);
            assert!((p.x - 4.0).abs() < 9.0 && (p.y - 6.0).abs() < 9.0, "{}: {p:?}", s.key);
        }
    }
    assert!(tried > 150, "{tried}");
}

fn in_inches(h: &mut H) {
    let before = h.doc().settings().clone();
    let after = ecad_model::ProjectSettings { length_unit: ecad_model::LengthUnit::Inch, ..before.clone() };
    h.project.apply_ops(&mut h.s, "settings", vec![ecad_model::Op::SetProjectSettings { before, after }]).unwrap();
}

/// A symbol that repeats says every contact it may have, and the device's list has those it draws here, each with its numbers.
#[test]
fn a_symbol_that_repeats_lists_the_contacts_it_draws_and_no_more() {
    for key in ["pbnc", "pbno", "power"] {
        let mut h = H::new(5400);
        let (c, rep) = place(&mut h, key, (100.0, 200.0));
        let first = by_key(key).unwrap().iso_definition().unwrap().smart.as_ref().unwrap().repeat.as_ref().unwrap().count;
        for n in [first, 2, 4] {
            if n != first {
                h.run("symboldraws", json!({"copy": rep.hex(), "count": n})).unwrap();
            }
            let drawn = ecad_electrical::references::devices::classify::device(&h.doc(), c).poles;
            assert_eq!(drawn.len(), n, "{key}");
            assert!(drawn.iter().all(|p| p.labels.len() == 2 && p.labels.iter().all(|l| l != "?")), "{key} {n}: {drawn:?}");
        }
    }
}
