//! A jumper bar is strip data: it names positions and levels whether or not a page draws them, as a strip's plan
//! links terminals inside it. Two bars that meet in a level no page draws join through it.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use ecad_model::ConnectionPointId;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn opened(path: &str) -> H {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(path).unwrap();
    h.run_steps(3);
    h
}

fn point(r: &Value) -> ConnectionPointId {
    serde_json::from_value(r["connection_points"][0]["connection_point"].clone()).unwrap()
}

fn joined(h: &mut H, a: ConnectionPointId, b: ConnectionPointId) -> bool {
    let d = doc(h);
    let c = d.connectivity();
    c.net_of_connection_point(a).is_some() && c.net_of_connection_point(a) == c.net_of_connection_point(b)
}

#[test]
fn jumper_bars_meeting_in_a_level_no_page_draws_join_through_it() {
    let tmp = tempfile::Builder::new().prefix("ecad-jumper-undrawn-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    ok(&mut h, r#"newpage {"title":"Undrawn level"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120] {
        ok(&mut h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    // A three-level strip: position 1 drawn on level 1, position 2 on level 2; 2.1 is drawn nowhere.
    let r = h.state_mut().cad.run("terminalblocks", json!({"from": [90, 150], "to": [110, 150], "type": "x3", "level": "1"})).unwrap();
    let strip = r["strip"].clone();
    let a = point(&r);
    let p = json!({"from": [110, 150], "to": [130, 150], "strip": strip, "type": "x3", "level": "2", "position": "2"});
    let b = point(&h.state_mut().cad.run("terminalblocks", p).unwrap());
    // 1.1 to 2.1 on level 1, then 2.1 to 2.2: two bars that meet in the undrawn 2.1.
    let run = h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": "1-2"})).unwrap();
    h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": "2.1-2.2"})).unwrap();
    h.run_steps(2);
    assert!(joined(&mut h, a, b), "1.1 and 2.2 are one net through the undrawn 2.1");
    // Taking the first bar away parts them again.
    h.state_mut().cad.run("jumperbar", json!({"jumper_bar": {"strip": strip, "n": run["jumper_bar"]}, "delete": true})).unwrap();
    h.run_steps(2);
    assert!(!joined(&mut h, a, b), "without the level-1 bar, 2.2 is not joined to 1.1");
    h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": "1-2"})).unwrap();
    // The joined nets hold after a save and reopen.
    h.state_mut().save_as(&path).unwrap();
    h.state_mut().close_project();
    h.run_steps(2);
    drop(h);
    let mut h = opened(&path);
    assert!(joined(&mut h, a, b), "after a reopen, 1.1 and 2.2 are still one net");
}

/// Two-deck sensor terminals (SEN2) with the + level of both decks drawn in one row and the other levels elsewhere.
/// Returns the strip, the + row's points (2.1+, 2.2+, 3.1+, 3.2+, 4.1+, 4.2+, left to right) and position 2's other levels
/// (2.1S, 2.1-, 2.2S, 2.2-).
fn sensor_rows(h: &mut H) -> (Value, Vec<ConnectionPointId>, Vec<ConnectionPointId>) {
    ok(h, r#"newpage {"title":"Sensor decks"}"#);
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120, 140, 160, 180, 200, 260, 280, 300, 320] {
        ok(h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    let mut strip = Value::Null;
    let mut place = |h: &mut H, x: i32, position: &str, level: &str| {
        let mut p = json!({"from": [x - 10, 150], "to": [x + 10, 150], "type": "SEN2", "level": level, "position": position});
        if !strip.is_null() {
            p["strip"] = strip.clone();
        }
        let r = h.state_mut().cad.run("terminalblocks", p).unwrap();
        strip = r["strip"].clone();
        point(&r)
    };
    let mut plus = Vec::new();
    for (i, position) in ["2", "3", "4"].into_iter().enumerate() {
        let x = 100 + 40 * i32::try_from(i).unwrap();
        plus.push(place(h, x, position, "1+"));
        plus.push(place(h, x + 20, position, "2+"));
    }
    let others = vec![place(h, 260, "2", "1S"), place(h, 280, "2", "1-"), place(h, 300, "2", "2S"), place(h, 320, "2", "2-")];
    h.run_steps(2);
    (strip, plus, others)
}

/// The jumper bar pieces drawn on the current page.
fn pieces(h: &mut H) -> Vec<ecad_electrical::terminal_strips::jumper_bars::JumperBarPart> {
    let page = *doc(h).page_order().last().unwrap();
    ecad_electrical::terminal_strips::jumper_bars::parts_on_page(&doc(h), page)
}

/// One line from the first terminal of the + row to the last, and nothing else: no stubs, no loop.
fn one_line_through(h: &mut H, plus: &[ConnectionPointId]) {
    let ps = pieces(h);
    let d = doc(h);
    let at = |t: ConnectionPointId| {
        let all = ecad_model::connectivity::derive::connection_point_positions(&d, *d.page_order().last().unwrap());
        let xs: Vec<f64> = all.into_iter().filter(|(x, _, _)| *x == t).map(|(_, _, p)| p.x).collect();
        assert!(!xs.is_empty(), "{t:?} is drawn on the page");
        xs.iter().sum::<f64>() / xs.len() as f64
    };
    let (first, last) = (at(plus[0]), at(plus[plus.len() - 1]));
    assert!(first < last, "the + row runs left to right");
    let left = ps.iter().map(|p| p.a.x.min(p.b.x)).fold(f64::INFINITY, f64::min);
    let right = ps.iter().map(|p| p.a.x.max(p.b.x)).fold(f64::NEG_INFINITY, f64::max);
    assert!(ps.iter().all(|p| (p.a.y - p.b.y).abs() < 1e-6 && (p.a.y - ps[0].a.y).abs() < 1e-6), "one straight row: {ps:?}");
    assert!(left >= first - 1e-6 && right <= last + 1e-6, "nothing sticks out past the row's ends: {ps:?}");
    let covered = |x: f64| ps.iter().any(|p| p.a.x.min(p.b.x) <= x + 1e-6 && x - 1e-6 <= p.a.x.max(p.b.x));
    let mut x = first;
    while x <= last {
        assert!(covered(x), "the line runs unbroken through x = {x}: {ps:?}");
        x += 0.5;
    }
}

/// A jumper bar joins only the levels it names: picking 2.1+ and 2.2+ (the + level of both decks of one sensor
/// terminal) joins those two, never the levels between them, and the + row then draws as one line.
#[test]
fn a_jumper_bar_between_decks_joins_only_the_levels_it_names() {
    let tmp = tempfile::Builder::new().prefix("ecad-jumper-decks-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    let (strip, plus, others) = sensor_rows(&mut h);
    let [s1, minus1, s2, minus2] = others[..] else { panic!("{others:?}") };
    // Per deck, one bar from each + terminal to the next (bars that meet at a terminal), then one between the decks
    // of position 2.
    for (a, b) in [(0, 2), (2, 4), (1, 3), (3, 5)] {
        h.state_mut().cad.run("jumperbar", json!({"connection_points": [plus[a], plus[b]]})).unwrap();
    }
    h.state_mut().cad.run("jumperbar", json!({"connection_points": [plus[0], plus[1]], "skip": true})).unwrap();
    h.run_steps(2);
    assert!(joined(&mut h, plus[0], plus[5]), "the + levels of both decks are one net");
    for t in [s1, minus1, s2, minus2] {
        assert!(!joined(&mut h, plus[0], t), "a level between 2.1+ and 2.2+ stays out of the + net");
    }
    assert!(!joined(&mut h, minus1, s2), "the levels between are not joined to each other either");
    one_line_through(&mut h, &plus);
    // The same row as one bar picked along it.
    for n in 1..=5 {
        h.state_mut().cad.run("jumperbar", json!({"jumper_bar": {"strip": strip, "n": n}, "delete": true})).unwrap();
    }
    h.state_mut().cad.run("jumperbar", json!({"connection_points": plus})).unwrap();
    h.run_steps(2);
    assert!(joined(&mut h, plus[0], plus[5]));
    for t in [s1, minus1, s2, minus2] {
        assert!(!joined(&mut h, plus[0], t), "picked + levels join no other level");
    }
    one_line_through(&mut h, &plus);
}

/// A level named `-` is typed like any other: `2.1-` is the `-` level of deck 1 and `2.1-, 2.2-` joins that level of
/// both decks, though `-` is also the range sign.
#[test]
fn a_level_named_minus_can_be_typed_in_a_jumper_bar() {
    let tmp = tempfile::Builder::new().prefix("ecad-jumper-minus-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = opened(&path);
    let (strip, plus, others) = sensor_rows(&mut h);
    let [s1, minus1, _s2, minus2] = others[..] else { panic!("{others:?}") };
    let r = h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": "2.1-, 2.2-"}));
    assert!(r.is_ok(), "{r:?}");
    h.run_steps(2);
    assert!(joined(&mut h, minus1, minus2), "the - levels of both decks are one net");
    assert!(!joined(&mut h, minus1, s1) && !joined(&mut h, minus1, plus[0]), "no other level joins");
}
