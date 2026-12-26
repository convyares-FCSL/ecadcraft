//! The printed strip page on the demo, as a technician reads it: each jumper bar a line of its own with a dot on
//! exactly the terminals it joins, whatever levels they are on.

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};
use ecad_canvas::doc::EntityKind;
use ecad_model::DeviceId;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};

/// Put the wire on level `level` of terminal `label` of strip `s` on `potential`.
fn carry(h: &mut H, s: DeviceId, label: &str, level: u32, potential: &str) {
    let d = doc(h);
    let at = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, s).into_iter().find(|p| p.label == label).expect("the terminal");
    let wire = at.levels[&level].iter().flat_map(|t| d.ends_at(*t)).map(|(w, _)| w).next().expect("a wire on it");
    h.state_mut().cad.run("potential", json!({"wire": wire.hex(), "value": potential})).unwrap();
}

/// The demo with a strip of four L/N/PE terminals, every level drawn on a wire of its own and L and N on their
/// potentials, and a jumper bar for each of `bars`.
fn strip(tag: &str, bars: &[&str]) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"newpage {"title":"Installation terminals"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut strip = serde_json::Value::Null;
    for p in 0..4 {
        for (k, level) in ["L", "N", "PE"].into_iter().enumerate() {
            let x = 40 + 45 * p + 15 * k;
            let mut run = |cmd: &str, v: serde_json::Value| h.state_mut().cad.run(cmd, v.clone()).unwrap_or_else(|e| panic!("{cmd} {v}: {e}"));
            run("wire", json!({"points": [[x, 100], [x, 200]]}));
            let mut at = json!({"type": "lnpe", "level": level, "position": (p + 1).to_string(), "from": [x - 3, 150], "to": [x + 3, 150]});
            if !strip.is_null() {
                at["strip"] = strip.clone();
            }
            strip = run("terminalblocks", at)["strip"].clone();
        }
    }
    // Each wire runs on to a strip of its own above.
    h.state_mut().cad.run("terminalblocks", json!({"from": [35, 185], "to": [210, 185]})).unwrap();
    let s: DeviceId = serde_json::from_value(strip.clone()).unwrap();
    for p in 1..=4 {
        for (level, potential) in [(1, "L1"), (2, "N"), (3, "PE")] {
            carry(&mut h, s, &p.to_string(), level, potential);
        }
    }
    for b in bars {
        h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": b})).unwrap_or_else(|e| panic!("{b}: {e}"));
    }
    h.run_steps(2);
    (tmp, h, s)
}

/// The entities of strip `s`'s graphic page, opened new.
pub(super) fn strip_page(h: &mut H, s: DeviceId) -> Vec<EntityKind> {
    ok(h, &format!(r#"newpage {{"generated":"terminal_blocks","style":"graphic","strip":"{}"}}"#, s.hex()));
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    h.state().cad.session.doc().unwrap().model.iter().map(|e| e.kind.clone()).collect()
}

/// The middle of the filled dot `e` is, of the size of a wire T's: one closed line of two half circles as wide as its
/// own radius, so that it covers its middle and reaches the dot's edge. `None` for anything else, a smaller dot too.
pub(super) fn dot(e: &EntityKind) -> Option<(f64, f64)> {
    let EntityKind::LwPolyline(p) = e else { return None };
    let [a, b] = &p.vertices[..] else { return None };
    let round = p.closed && [a, b].iter().all(|v| (v.bulge - 1.0).abs() < 1e-9);
    let ring = (a.p.x - b.p.x).hypot(a.p.y - b.p.y) / 2.0;
    let filled = p.const_width / 2.0 >= ring - 1e-9;
    let radius = ring + p.const_width / 2.0;
    (round && filled && (radius - ecad_electrical::wires::TEE_DOT_RADIUS).abs() < 1e-6).then_some(((a.p.x + b.p.x) / 2.0, (a.p.y + b.p.y) / 2.0))
}

/// The page's jumper bars: per drawn line, the terminals with a dot on it.
fn bars(h: &mut H, s: DeviceId, page: &[EntityKind]) -> Vec<BTreeSet<String>> {
    let shown: BTreeSet<String> = h.state_mut().cad.run("stripplan", json!({"strip": s, "limit": 200})).unwrap()["strips"][0]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["label"].as_str().map(String::from))
        .collect();
    let key = |v: f64| (v * 100.0).round() as i64;
    let columns: Vec<(f64, String)> = page
        .iter()
        .filter_map(|e| match e {
            EntityKind::Text(t) if shown.contains(&t.value) => Some((t.insert.x, t.value.clone())),
            _ => None,
        })
        .collect();
    // Flat lines, joined end to end into runs.
    let mut runs: BTreeMap<i64, Vec<(f64, f64)>> = BTreeMap::new();
    for e in page {
        if let EntityKind::Line(l) = e
            && (l.a.y - l.b.y).abs() < 1e-9
        {
            runs.entry(key(l.a.y)).or_default().push((l.a.x.min(l.b.x), l.a.x.max(l.b.x)));
        }
    }
    let mut out = Vec::new();
    for (y, mut parts) in runs {
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut joined: Vec<(f64, f64)> = Vec::new();
        for (a, b) in parts {
            match joined.last_mut() {
                // A dashed piece's gap is about 1 mm.
                Some(l) if a <= l.1 + 1.6 => l.1 = l.1.max(b),
                _ => joined.push((a, b)),
            }
        }
        for (a, b) in joined {
            let on: BTreeSet<String> = page
                .iter()
                .filter_map(dot)
                .filter(|at| key(at.1) == y && a - 0.1 <= at.0 && at.0 <= b + 1.1)
                .filter_map(|at| columns.iter().min_by(|p, q| (p.0 - at.0).abs().total_cmp(&(q.0 - at.0).abs())).map(|(_, l)| l.clone()))
                .collect();
            if on.len() > 1 {
                out.push(on);
            }
        }
    }
    out.sort();
    out
}

fn sets(v: &[&[&str]]) -> Vec<BTreeSet<String>> {
    let mut v: Vec<BTreeSet<String>> = v.iter().map(|s| s.iter().map(|x| (*x).to_string()).collect()).collect();
    v.sort();
    v
}

#[test]
fn bars_on_several_levels_print_as_a_line_each() {
    let (_tmp, mut h, s) = strip("bar-levels", &["1.1-4.1", "1.2-3.2", "1.3-4.3"]);
    let page = strip_page(&mut h, s);
    assert_eq!(bars(&mut h, s, &page), sets(&[&["1.L", "2.L", "3.L", "4.L"], &["1.N", "2.N", "3.N"], &["1.PE", "2.PE", "3.PE", "4.PE"]]));
}

#[test]
fn a_bar_across_levels_has_a_dot_on_the_terminals_it_joins_and_no_others() {
    // N and PE of terminal 1 with the N of terminal 2; and L of 2 with PE of 3, named one by one.
    let (_tmp, mut h, s) = strip("bar-across", &["1.2-2.2, 1.2-1.3", "2.1, 3.3"]);
    let page = strip_page(&mut h, s);
    assert_eq!(bars(&mut h, s, &page), sets(&[&["1.N", "1.PE", "2.N"], &["2.L", "3.PE"]]));
}

/// The demo with a feed-through strip across one wire per entry of `potentials` (`""`: a wire with none), each wire
/// running on to a second strip.
fn feed_through(tag: &str, potentials: &[&str]) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"newpage {"title":"Supplies"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for i in 0..potentials.len() {
        let x = 40 + 15 * i;
        h.state_mut().cad.run("wire", json!({"points": [[x, 60], [x, 220]]})).unwrap();
    }
    let right = 40 + 15 * potentials.len();
    let mut across = |y: i32| h.state_mut().cad.run("terminalblocks", json!({"from": [35, y], "to": [right, y]})).unwrap()["strip"].clone();
    let s = across(150);
    across(200);
    let s: DeviceId = serde_json::from_value(s).unwrap();
    for (i, p) in potentials.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        carry(&mut h, s, &(i + 1).to_string(), 1, p);
    }
    h.run_steps(2);
    (tmp, h, s)
}

/// The columns' centres of terminals `labels`, from the page's own numbers.
fn columns(page: &[EntityKind], labels: &[&str]) -> Vec<f64> {
    let at = |l: &&str| {
        page.iter().find_map(|e| if let EntityKind::Text(t) = e { (t.value == *l && t.rotation > 1.0).then_some(t.insert.x) } else { None })
    };
    labels.iter().map(|l| at(l).unwrap_or_else(|| panic!("no terminal {l}"))).collect()
}

/// Where the page says `name` across the sheet, left to right: its x and y.
fn said(page: &[EntityKind], name: &str) -> Vec<(f64, f64)> {
    let mut v: Vec<(f64, f64)> = page
        .iter()
        .filter_map(
            |e| if let EntityKind::Text(t) = e { (t.value == name && t.rotation.abs() < 1e-9).then_some((t.insert.x, t.insert.y)) } else { None },
        )
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

#[test]
fn a_potentials_name_prints_once_over_the_terminals_it_carries() {
    let (_tmp, mut h, s) = feed_through("potentials", &["L1", "L1", "L1", "24V", "24V", "", "24V"]);
    let page = strip_page(&mut h, s);
    let x = columns(&page, &["1", "2", "3", "4", "5", "6", "7"]);
    let (l1, v24) = (said(&page, "L1"), said(&page, "24V"));
    assert_eq!((l1.len(), v24.len()), (1, 2), "once a group: L1 over 1 to 3, 24V over 4 and 5 and again over 7");
    let over = |at: f64, a: usize, b: usize| x[a] <= at && at < x[b];
    assert!(over(l1[0].0, 0, 1) && over(v24[0].0, 3, 4) && v24[1].0 >= x[6], "each name starts over its first terminal: {l1:?} {v24:?} {x:?}");
    // The line from the name reaches the group's last terminal and stops before the next group's.
    let reach = |y: f64, from: f64, to: f64| {
        page.iter()
            .filter_map(|e| {
                if let EntityKind::Line(l) = e { ((l.a.y - y).abs() < 1e-6 && (l.b.y - y).abs() < 1e-6).then_some(l.a.x.max(l.b.x)) } else { None }
            })
            .filter(|x| *x > from && *x < to)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let end = reach(l1[0].1, x[0], x[3]);
    assert!(end > x[2] && end < x[3], "L1's line ends at terminal 3: {end} {x:?}");
    let end = reach(v24[0].1, x[3], x[6]);
    assert!(end > x[4] && end < x[5], "24V's line ends at terminal 5: {end} {x:?}");
    // The page follows the potential's name.
    h.state_mut().cad.run("renamepotential", json!({"from": "24V", "to": "24VDC"})).unwrap();
    h.run_steps(4);
    let page: Vec<EntityKind> = h.state().cad.session.doc().unwrap().model.iter().map(|e| e.kind.clone()).collect();
    assert_eq!((said(&page, "24V").len(), said(&page, "24VDC").len()), (0, 2));
}

#[test]
fn a_bar_that_joins_two_potentials_names_both() {
    let (_tmp, mut h, s) = feed_through("joined", &["L1", "L3", "N"]);
    h.state_mut().cad.run("jumperbar", json!({"strip": s, "positions": "1-2"})).unwrap();
    let page = strip_page(&mut h, s);
    assert_eq!((said(&page, "L1 + L3").len(), said(&page, "L1").len(), said(&page, "N").len()), (1, 0, 1));
}

#[test]
fn a_picked_terminal_is_given_a_number_of_its_own_in_the_inspector() {
    use crate::common::ById;
    use ecad_app::shell::state::RightTab;
    use eframe::egui::{Key, Modifiers};
    let (_tmp, mut h, s) = feed_through("own-number", &["L1", "L1"]);
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    let d = doc(&mut h);
    let first = ecad_electrical::terminal_strips::terminal_blocks::positions(&d, s)[0].levels[&1][0];
    let rep = d.representations().iter().find(|(_, r)| r.connection_points.contains_key(&first)).map(|(r, _)| *r).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector(RightTab::Device);
    h.run_steps(5);
    // The Device card alone, so its sections have the column's room.
    for c in ecad_app::shell::cards::Card::SELECTION {
        h.state_mut().shell.state.card_open.open[c.index()] = c == ecad_app::shell::cards::Card::Device;
    }
    h.run_steps(5);
    const FIELD: &str = "ecad.props.device.numbering.1";
    if h.query_by_id(FIELD).is_none() {
        h.get_by_id(&ecad_app::inspector::section_name("notes")).click();
        h.run_steps(5);
    }
    let own = |h: &mut H| {
        let d = doc(h);
        let at = d.devices()[&s].device_type.as_strip().unwrap().own_numbering();
        at.iter().map(|(p, n)| (p.to_string(), *n)).collect::<Vec<_>>()
    };
    for (word, left) in [("new_number", vec![("1".to_string(), ecad_model::objects::devices::TerminalNumbering::NewNumber)]), ("as_strip", vec![])] {
        h.get_by_id(FIELD).focus();
        h.run_steps(1);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.get_by_id(FIELD).type_text(word);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(own(&mut h), left, "{word}: only the picked terminal's");
    }
}
