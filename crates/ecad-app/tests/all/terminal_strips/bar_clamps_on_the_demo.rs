//! Which side of a fuse a jumper bar is on, on the demo: a fuse or disconnect terminal is two nets, so the strip page
//! draws a bar beside the clamp it joins and the terminal plan, the strip report and its CSV name that clamp.

use super::strip_page_on_the_demo::strip_page;
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};
use ecad_canvas::doc::EntityKind;
use ecad_model::DeviceId;
use ecad_widgets::table::TableSource;
use serde_json::json;
use std::collections::BTreeSet;

/// The demo with one strip of a terminal per entry of `types` (`""`: feed-through), each on a wire of its own that runs
/// on to a strip above and one below, a rating of `6.3A` on every fuse, and a jumper bar for each of `bars`.
pub(super) fn strip(tag: &str, types: &[&str], bars: &[&str]) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"newpage {"title":"Fused outputs"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut run = |cmd: &str, v: serde_json::Value| h.state_mut().cad.run(cmd, v.clone()).unwrap_or_else(|e| panic!("{cmd} {v}: {e}"));
    let mut strip = serde_json::Value::Null;
    for (i, ty) in types.iter().enumerate() {
        let x = 40 + 15 * i;
        run("wire", json!({"points": [[x, 40], [x, 240]]}));
        let mut at = json!({"from": [x - 3, 150], "to": [x + 3, 150]});
        if !ty.is_empty() {
            at["type"] = json!(ty);
        }
        if !strip.is_null() {
            at["strip"] = strip.clone();
        }
        strip = run("terminalblocks", at)["strip"].clone();
    }
    let right = 40 + 15 * types.len();
    run("terminalblocks", json!({"from": [35, 210], "to": [right, 210]}));
    run("terminalblocks", json!({"from": [35, 70], "to": [right, 70]}));
    let s: DeviceId = serde_json::from_value(strip.clone()).unwrap();
    for (i, _) in types.iter().enumerate().filter(|(_, t)| **t == "FUSE") {
        run("setprop", json!({"device": s.hex(), "key": format!("rating.{}", i + 1), "value": "6.3A"}));
    }
    for b in bars {
        run("jumperbar", json!({"strip": strip, "positions": b}));
    }
    h.run_steps(2);
    (tmp, h, s)
}

/// A box on the page: left, bottom, right, top.
type Box4 = (f64, f64, f64, f64);

/// The strip as the page draws it.
pub(super) struct Drawn {
    /// Per terminal, left to right: its body.
    bodies: Vec<Box4>,
    /// Straight lines, flat or upright.
    lines: Vec<((f64, f64), (f64, f64))>,
    dots: BTreeSet<(i64, i64)>,
    /// The terminals' numbers (with the rating), as printed, and roughly the room each takes.
    numbers: Vec<(String, Box4)>,
    boxes: Vec<Box4>,
}

pub(super) fn drawn(h: &mut H, s: DeviceId, count: usize) -> Drawn {
    let page = strip_page(h, s);
    let boxes: Vec<Box4> = page
        .iter()
        .filter_map(|e| match e {
            EntityKind::LwPolyline(p) if p.closed && p.vertices.len() == 4 => {
                let (xs, ys): (Vec<f64>, Vec<f64>) = p.vertices.iter().map(|v| (v.p.x, v.p.y)).unzip();
                let least = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
                let most = |v: &[f64]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                Some((least(&xs), least(&ys), most(&xs), most(&ys)))
            }
            _ => None,
        })
        .collect();
    let numbered = |t: &str| (1..=count).any(|n| t == n.to_string() || t == format!("{n} 6.3 A"));
    let mut numbers: Vec<(String, Box4)> = page
        .iter()
        .filter_map(|e| match e {
            EntityKind::Text(t) if t.rotation > 1.0 && numbered(&t.value) => {
                let long = t.value.chars().count() as f64 * t.height * t.width_factor * 0.6 / 2.0;
                let (x, y, high) = (t.insert.x, t.insert.y, t.height / 2.0);
                Some((t.value.clone(), (x - high, y - long, x + high, y + long)))
            }
            _ => None,
        })
        .collect();
    numbers.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    // A terminal's body is the smallest box round its number that is wider than the number and a fuse.
    let bodies = numbers
        .iter()
        .map(|(_, n)| {
            let round = |b: &&Box4| b.0 < n.0 && n.2 < b.2 && b.1 < n.1 && n.3 < b.3;
            *boxes.iter().filter(round).min_by(|a, b| (a.2 - a.0).total_cmp(&(b.2 - b.0))).expect("a body round the number")
        })
        .collect();
    let lines = page.iter().filter_map(|e| if let EntityKind::Line(l) = e { Some(((l.a.x, l.a.y), (l.b.x, l.b.y))) } else { None }).collect();
    let dots = page.iter().filter_map(|e| if let EntityKind::Circle(c) = e { Some((key(c.center.x), key(c.center.y))) } else { None }).collect();
    Drawn { bodies, lines, dots, numbers, boxes }
}

fn key(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

impl Drawn {
    /// The heights of the jumper bar dots on terminal `i` (from 1): those inside its body, not a lead's on its edge.
    pub(super) fn dots_on(&self, i: usize) -> Vec<f64> {
        let b = self.bodies[i - 1];
        let mid = (b.0 + b.2) / 2.0;
        self.dots
            .iter()
            .map(|(x, y)| (*x as f64 / 1000.0, *y as f64 / 1000.0))
            .filter(|(x, y)| (x - mid).abs() < 0.01 && b.1 + 0.01 < *y && *y < b.3 - 0.01)
            .map(|(_, y)| y)
            .collect()
    }

    /// Fuse terminal `i`'s fuse: its bottom and top.
    fn fuse(&self, i: usize) -> (f64, f64) {
        let b = self.bodies[i - 1];
        let inside = |x: &&Box4| b.0 < x.0 && x.2 < b.2 && b.1 < x.1 && x.3 < b.3;
        self.boxes.iter().find(inside).map(|x| (x.1, x.3)).expect("a fuse in the body")
    }

    /// The clamps the bar dots on fuse terminal `i` are at: above the fuse 1, below it 2.
    pub(super) fn clamps(&self, i: usize) -> BTreeSet<u8> {
        let (low, high) = self.fuse(i);
        self.dots_on(i)
            .into_iter()
            .map(|y| {
                assert!(y > high || y < low, "terminal {i}: a dot on the fuse itself");
                if y > high { 1 } else { 2 }
            })
            .collect()
    }

    /// Whether drawn lines lead from the dot at (`x`, `y`) to the one at (`u`, `v`) without the terminals' own conductors.
    pub(super) fn runs(&self, from: (f64, f64), to: (f64, f64)) -> bool {
        // Upright lines down a terminal's middle are its conductor and its leads.
        let mids: Vec<f64> = self.bodies.iter().map(|b| (b.0 + b.2) / 2.0).collect();
        let own = |l: &&((f64, f64), (f64, f64))| !mids.iter().any(|m| (l.0.0 - m).abs() < 0.01 && (l.1.0 - m).abs() < 0.01);
        let lines: Vec<_> = self.lines.iter().filter(own).collect();
        let near = |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01;
        let (mut at, mut seen) = (vec![from], vec![false; lines.len()]);
        while let Some(p) = at.pop() {
            if near(p, to) {
                return true;
            }
            for (k, l) in lines.iter().enumerate() {
                if !seen[k] && (near(l.0, p) || near(l.1, p)) {
                    seen[k] = true;
                    at.push(if near(l.0, p) { l.1 } else { l.0 });
                }
            }
        }
        false
    }

    /// No drawn line crosses a terminal's number.
    pub(super) fn numbers_clear(&self) {
        for (text, n) in &self.numbers {
            for (a, b) in &self.lines {
                let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
                assert!(x1 <= n.0 || n.2 <= x0 || y1 <= n.1 || n.3 <= y0, "a line runs through {text:?} {n:?}: {a:?} {b:?}");
            }
        }
    }

    pub(super) fn mid(&self, i: usize) -> f64 {
        let b = self.bodies[i - 1];
        (b.0 + b.2) / 2.0
    }
}

#[test]
fn a_bar_is_drawn_on_the_side_of_the_fuse_its_clamp_is() {
    let (_tmp, mut h, s) = strip("bar-clamps", &["FUSE"; 6], &["1-3", "4.1/2-6.1/2"]);
    let d = drawn(&mut h, s, 6);
    for i in 1..=3 {
        assert_eq!(d.clamps(i), BTreeSet::from([1]), "terminal {i}: joined on clamp 1");
    }
    for i in 4..=6 {
        assert_eq!(d.clamps(i), BTreeSet::from([2]), "terminal {i}: joined on clamp 2");
    }
    d.numbers_clear();
    assert!(d.numbers.iter().all(|(t, _)| t.ends_with(" 6.3 A")), "each rating in full: {:?}", d.numbers);
}

#[test]
fn a_bar_from_one_clamp_to_the_other_is_drawn_at_both() {
    let (_tmp, mut h, s) = strip("bar-mixed", &["FUSE"; 3], &["1, 2.1/2"]);
    let d = drawn(&mut h, s, 3);
    assert_eq!((d.clamps(1), d.clamps(2), d.clamps(3)), (BTreeSet::from([1]), BTreeSet::from([2]), BTreeSet::new()));
    let (a, z) = ((d.mid(1), d.dots_on(1)[0]), (d.mid(2), d.dots_on(2)[0]));
    assert!(d.runs(a, z), "one line from clamp 1 of terminal 1 to clamp 2 of terminal 2");
    d.numbers_clear();
}

#[test]
fn a_clamp_typed_on_a_bar_moves_the_bar_to_it() {
    let (_tmp, mut h, s) = strip("bar-typed", &["FUSE"; 3], &["1-3"]);
    let on = |h: &mut H| {
        let d = drawn(h, s, 3);
        (1..=3).map(|i| d.clamps(i).into_iter().collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    // Clamp 1 written out moves a bar back to it, as clamp 2 does, also a bar on both.
    for (typed, clamps) in
        [("1.1/2-3.1/2", [2, 2, 2]), ("1.1/1-3.1/1", [1, 1, 1]), ("1.1/2-3.1/2", [2, 2, 2]), ("1, 2.1/2, 3", [1, 2, 1]), ("1.1/1-3.1/1", [1, 1, 1])]
    {
        h.state_mut().cad.run("jumperbar", json!({"jumper_bar": {"strip": s, "n": 1}, "positions": typed})).unwrap();
        assert_eq!(on(&mut h), clamps.map(|c| vec![c]), "{typed}");
    }
}

#[test]
fn a_bar_on_a_feed_through_terminal_runs_level_to_the_clamp_of_the_fuse() {
    let (_tmp, mut h, s) = strip("bar-feed", &["", "FUSE", "", "DIS"], &["1, 2.1/2", "3-4"]);
    let d = drawn(&mut h, s, 4);
    assert_eq!(d.clamps(2), BTreeSet::from([2]));
    assert_eq!(d.dots_on(1), d.dots_on(2), "one level line to clamp 2");
    let b = d.bodies[3];
    let y = d.dots_on(4);
    assert!(y.len() == 1 && y[0] > (b.1 + b.3) / 2.0 && y == d.dots_on(3), "the disconnect's bar is on clamp 1: {y:?}");
    d.numbers_clear();
}

#[test]
fn a_bar_past_a_fuse_terminal_puts_no_dot_on_it() {
    let (_tmp, mut h, s) = strip("bar-past", &["FUSE"; 4], &["1, 3", "2.1/2, 4.1/2"]);
    let d = drawn(&mut h, s, 4);
    assert_eq!((1..=4).map(|i| d.clamps(i).into_iter().collect::<Vec<_>>()).collect::<Vec<_>>(), [[1], [2], [1], [2]]);
    d.numbers_clear();
}

/// What each list of strip `s`'s terminals 1 to 4 says of what joins them, terminal by terminal: the report, `csv` of the
/// CSV's columns, the printed plan and Project ▸ Terminals.
pub(super) fn lists(h: &mut H, s: DeviceId, csv: &str) -> Vec<(&'static str, Vec<String>)> {
    ok(h, &format!(r#"newpage {{"generated":"terminal_blocks","style":"table","strip":"{}"}}"#, s.hex()));
    let page = *doc(h).page_order().last().unwrap();
    let d = doc(h);
    let kept = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let column = |t: &ecad_electrical::reports::Table, name: &str, label: &str| -> Vec<String> {
        let at = |n: &str| t.headers.iter().position(|h| *h == n).unwrap_or_else(|| panic!("{n}"));
        let (c, l) = (at(name), at(label));
        t.rows.iter().filter(|r| ["1", "2", "3", "4"].contains(&r[l].text.as_str())).map(|r| r[c].text.clone()).collect()
    };
    let mut out = vec![("the report", column(&kept.terminal_block_table(Some(s)).0, "Jumper bars, bridges", "Terminal"))];
    let mut plan = kept.terminal_block_plan_csv(None);
    let tag = kept.strips.get(s).unwrap().tag.clone();
    plan.rows.retain(|r| r[0].text == tag);
    out.push(("the CSV", column(&plan, csv, "Terminal")));
    let laid = ecad_electrical::pages::generated::Laid::of(&d, page, ecad_model::GenKind::TerminalBlocks, Some(&kept));
    let c = laid.cols.iter().position(|(n, _)| n == "Jumper bars, bridges").unwrap();
    out.push(("the printed plan", laid.rows.iter().filter(|r| !r.heading).map(|r| r.cells[c].clone()).collect()));
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::TerminalBlocks);
    // The strips list first, then its strip.
    h.run_steps(4);
    h.state_mut().show_plan(Some(s));
    h.run_steps(6);
    let view = &h.state().dialogs.reports.as_ref().unwrap().connection_points;
    let keys: Vec<_> = view.source.keys().iter().copied().filter(|k| k.0 == s).collect();
    let lanes = ecad_widgets::table::ColumnId(8);
    let words = ecad_widgets::table::Words::default();
    out.push(("the terminals table", keys.into_iter().map(|k| view.source.cell(k, lanes).text(&words).into_owned()).collect()));
    out
}

/// Whether a list's cell names clamp 1, and clamp 2.
pub(super) fn clamps_said(cells: &[String]) -> Vec<(bool, bool)> {
    // The numbers after each "clamp" (`1, 2`, `1+2`), not a bridge's own.
    let after = |t: &String| -> String {
        t.split("clamp ").skip(1).map(|x| x.split(|c: char| !(c.is_ascii_digit() || ", +".contains(c))).next().unwrap_or("")).collect()
    };
    cells.iter().map(after).map(|n| (n.contains('1'), n.contains('2'))).collect()
}

#[test]
fn the_plan_the_report_and_the_csv_name_the_clamp_a_bar_is_on() {
    let (_tmp, mut h, s) = strip("bar-words", &["", "FUSE", "FUSE", "FUSE"], &["1-2", "3.1/2-4.1/2"]);
    for (what, cells) in lists(&mut h, s, "Jumper bars") {
        assert_eq!(clamps_said(&cells), [(false, false), (true, false), (false, true), (false, true)], "{what}: {cells:?}");
    }
}
