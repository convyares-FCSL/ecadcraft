//! How a schematic page draws jumper bars, on the demo: at the clamp a bar joins on a terminal that breaks the net, and
//! never so that two bars read as one.

use super::bar_clamps_on_the_demo::strip;
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};
use ecad_canvas::doc::EntityKind;
use ecad_electrical::terminal_strips::terminal_blocks::{level_of, position_label};
use ecad_engine::Mapped;
use ecad_model::{DeviceId, Document, PageId, Pt};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// A straight piece of bar `n`'s line, or a dot (`a` and `b` the same).
#[derive(Debug, Clone, Copy)]
struct Piece {
    n: u32,
    a: Pt,
    b: Pt,
}

impl Piece {
    fn dot(&self) -> bool {
        self.a == self.b
    }
    fn flat(&self) -> bool {
        !self.dot() && (self.a.y - self.b.y).abs() < 1e-6
    }
    fn upright(&self) -> bool {
        !self.dot() && (self.a.x - self.b.x).abs() < 1e-6
    }
    /// Whether the piece passes through or ends at `p`.
    fn on(&self, p: Pt) -> bool {
        let between = |a: f64, b: f64, c: f64| a.min(b) - 1e-6 <= c && c <= a.max(b) + 1e-6;
        between(self.a.x, self.b.x, p.x) && between(self.a.y, self.b.y, p.y)
    }
}

/// The page strip `s` is drawn on.
fn page_of(d: &Document, s: DeviceId) -> PageId {
    d.representations_of(ecad_model::Subject::Device(s)).next().unwrap().1.page
}

/// The jumper bars drawn on `page`, as its entities, with the entity each piece is.
fn drawn(h: &mut H, page: PageId) -> Vec<(ecad_canvas::doc::Handle, Piece)> {
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let entities: Vec<_> = h.state().cad.session.doc().unwrap().model.iter().map(|e| (e.handle, e.kind.clone())).collect();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| {
        let map = &p.pages[&page].map;
        entities
            .into_iter()
            .filter_map(|(handle, kind)| {
                let Some(Mapped::JumperBar(_, n)) = map.get(handle) else { return None };
                Some((handle, piece(n, &kind)))
            })
            .collect()
    })
    .unwrap()
}

fn piece(n: u32, kind: &EntityKind) -> Piece {
    match kind {
        EntityKind::Line(l) => Piece { n, a: Pt::new(l.a.x, l.a.y), b: Pt::new(l.b.x, l.b.y) },
        // A dot is a closed line round its centre, wide enough to fill it.
        EntityKind::LwPolyline(p) if p.closed && p.const_width > 0.0 => {
            let [a, b] = p.vertices[..] else { panic!("a dot is two half circles: {p:?}") };
            let centre = Pt::new((a.p.x + b.p.x) / 2.0, (a.p.y + b.p.y) / 2.0);
            Piece { n, a: centre, b: centre }
        }
        k => panic!("a jumper bar is lines and dots: {k:?}"),
    }
}

fn pieces(h: &mut H, s: DeviceId) -> Vec<Piece> {
    let page = page_of(&doc(h), s);
    drawn(h, page).into_iter().map(|(_, p)| p).collect()
}

/// Where each terminal of `s` has its clamps, by the label of its position and its level: clamp 1, clamp 2. Of the four
/// points of a one-level terminal's circle, its top and bottom.
fn clamps(d: &Document, s: DeviceId) -> BTreeMap<(String, u32), [Pt; 2]> {
    let mut points: BTreeMap<(String, u32), Vec<(u8, Pt)>> = BTreeMap::new();
    for (t, _, at) in ecad_model::connectivity::derive::connection_point_positions(d, page_of(d, s)) {
        if d.connection_points()[&t].device() == Some(s) {
            let (level, clamp) = level_of(d, t);
            points.entry((position_label(d, t), level)).or_default().push((clamp, at));
        }
    }
    let of = |ps: &[(u8, Pt)], clamp: u8| ps.iter().filter(move |(c, _)| *c == clamp).map(|(_, p)| *p).collect::<Vec<_>>().into_iter();
    points
        .into_iter()
        .map(|(k, ps)| {
            let one = of(&ps, 1).max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
            let two = of(&ps, 2).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
            (k, [one, two])
        })
        .collect()
}

/// The clamps of terminal `at` that `pieces` touch, each on its wire: from the clamp outwards. A piece between the two
/// clamps would cross the break.
fn sides(pieces: &[Piece], at: [Pt; 2]) -> BTreeSet<u8> {
    let [one, two] = at;
    let (dx, dy) = (two.x - one.x, two.y - one.y);
    let whole = dx.hypot(dy);
    let mut out = BTreeSet::new();
    for p in pieces {
        // How far along the terminal, from clamp 1 (0) to clamp 2 (1), the piece meets its wires' line.
        let along = |q: Pt| ((q.x - one.x) * dx + (q.y - one.y) * dy) / (whole * whole);
        let across = |q: Pt| ((q.x - one.x) * dy - (q.y - one.y) * dx) / whole;
        if across(p.a).min(across(p.b)) > 1e-6 || across(p.a).max(across(p.b)) < -1e-6 {
            continue;
        }
        let (a, b) = (along(p.a), along(p.b));
        assert!(a.max(b) < 1e-6 || a.min(b) > 1.0 - 1e-6, "a bar crosses the break of the terminal at {at:?}: {p:?}");
        out.insert(if a < 0.5 { 1 } else { 2 });
    }
    out
}

/// No two bars have pieces along one line where nothing keeps them apart: they would read as one.
fn no_two_on_one_line(pieces: &[Piece]) {
    for p in pieces.iter().filter(|p| !p.dot()) {
        for q in pieces.iter().filter(|q| q.n != p.n && !q.dot()) {
            let line = (p.flat() && q.flat() && (p.a.y - q.a.y).abs() < 0.5) || (p.upright() && q.upright() && (p.a.x - q.a.x).abs() < 0.5);
            assert!(!line, "two bars lie on one line: {p:?} and {q:?}");
        }
    }
}

/// The terminals bar `n` has a dot on.
fn dotted(pieces: &[Piece], n: u32, clamps: &BTreeMap<(String, u32), [Pt; 2]>) -> BTreeSet<(String, u32)> {
    let mut out = BTreeSet::new();
    for p in pieces.iter().filter(|p| p.n == n && p.dot()) {
        let on: Vec<_> = clamps.iter().filter(|(_, [a, _])| (a.x - p.a.x).abs() < 1e-6).map(|(k, _)| k.clone()).collect();
        assert_eq!(on.len(), 1, "a dot off every terminal: {p:?}");
        out.extend(on);
    }
    out
}

/// No bar runs through a terminal's number, the strip's tag or a wire's number.
fn texts_clear(h: &mut H, s: DeviceId, pieces: &[Piece]) {
    let d = doc(h);
    let page = page_of(&d, s);
    let r = h.state_mut().cad.run("pagetexts", json!({"page": page})).unwrap();
    let mut texts: Vec<(String, Pt, Pt)> = Vec::new();
    for t in r["texts"].as_array().unwrap().iter().filter(|t| t["shown"] == true) {
        let n = |i: usize, j: usize| t["box"][i][j].as_f64().unwrap();
        texts.push((t["value"].to_string(), Pt::new(n(0, 0), n(0, 1)), Pt::new(n(1, 0), n(1, 1))));
    }
    let draws = ecad_electrical::styles::wire::WireDraws::new(&d);
    for l in ecad_electrical::wires::labels::labels_measured(
        &d,
        &ecad_electrical::wires::routes::LineWires::new(&d),
        page,
        &BTreeSet::new(),
        &ecad_engine::styles::draw::LOOK,
        &draws,
    ) {
        let (a, b) = ecad_electrical::wires::labels::label_box(&l);
        texts.push((l.text.clone(), a, b));
    }
    assert!(!texts.is_empty());
    for (text, a, b) in texts {
        for p in pieces {
            let clear = p.a.x.max(p.b.x) <= a.x.min(b.x)
                || p.a.x.min(p.b.x) >= a.x.max(b.x)
                || p.a.y.max(p.b.y) <= a.y.min(b.y)
                || p.a.y.min(p.b.y) >= a.y.max(b.y);
            assert!(clear, "a bar runs through {text}: {p:?}, {a:?} {b:?}");
        }
    }
}

#[test]
fn a_bar_is_drawn_at_the_clamp_it_joins_never_across_the_break() {
    for ty in ["FUSE", "DIS"] {
        for (bar, side) in [("1-3", 1), ("1.1/2-3.1/2", 2)] {
            let (_tmp, mut h, s) = strip("line-clamps", &[ty; 4], &[bar]);
            let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
            for n in ["1", "2", "3"] {
                assert_eq!(sides(&ps, at[&(n.to_string(), 1)]), BTreeSet::from([side]), "{ty} {bar}: terminal {n}");
            }
            assert!(sides(&ps, at[&("4".to_string(), 1)]).is_empty(), "{ty} {bar}: terminal 4 is not joined");
            assert!(ps.iter().all(|p| !p.dot()), "a bar alone in its row needs no dots");
            texts_clear(&mut h, s, &ps);
        }
    }
}

#[test]
fn a_bar_from_clamp_1_to_clamp_2_shows_at_each() {
    let (_tmp, mut h, s) = strip("line-mixed", &["FUSE"; 5], &["1, 2.1/2", "3-4", "4.1/2-5.1/2"]);
    let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
    let side = |n: u32, t: &str| sides(&ps.iter().copied().filter(|p| p.n == n).collect::<Vec<_>>(), at[&(t.to_string(), 1)]);
    assert_eq!((side(1, "1"), side(1, "2")), (BTreeSet::from([1]), BTreeSet::from([2])));
    assert_eq!((side(2, "3"), side(2, "4")), (BTreeSet::from([1]), BTreeSet::from([1])));
    assert_eq!((side(3, "4"), side(3, "5")), (BTreeSet::from([2]), BTreeSet::from([2])), "two bars on one terminal, one at each clamp");
    no_two_on_one_line(&ps);
    texts_clear(&mut h, s, &ps);
}

/// A strip of `symbol`s turned with their wires, which run across the page, one below the other.
fn turned(tag: &str, symbol: &str, count: usize, bars: &[&str]) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"newpage {"title":"Across the page"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut strip = Value::Null;
    for i in 0..count {
        let y = 220 - 20 * i;
        let mut v = json!({"symbol": symbol, "at": [150, y], "rotation": 90});
        if !strip.is_null() {
            v["device"] = strip.clone();
        }
        let r = h.state_mut().cad.run("place", v).unwrap();
        if strip.is_null() {
            strip = r["device"].clone();
        }
    }
    let s: DeviceId = serde_json::from_value(strip.clone()).unwrap();
    for at in clamps(&doc(&mut h), s).values() {
        for p in at {
            let far = if p.x < 150.0 { 90.0 } else { 210.0 };
            h.state_mut().cad.run("wire", json!({"points": [[p.x, p.y], [far, p.y]]})).unwrap();
        }
    }
    for b in bars {
        h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": b})).unwrap();
    }
    h.run_steps(2);
    (tmp, h, s)
}

#[test]
fn a_bar_on_turned_terminals_runs_across_their_wires_at_its_clamp() {
    for (bar, side) in [("1-3", 1), ("1.1/2-3.1/2", 2)] {
        let (_tmp, mut h, s) = turned("line-turned", "terminal_block_fuse", 4, &[bar]);
        let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
        assert!(at.values().all(|[a, b]| (a.y - b.y).abs() < 1e-6 && (a.x - b.x).abs() > 1.0), "turned: {at:?}");
        assert!(!ps.is_empty() && ps.iter().all(Piece::upright), "a piece along a wire is not seen: {ps:?}");
        for n in ["1", "2", "3"] {
            assert_eq!(sides(&ps, at[&(n.to_string(), 1)]), BTreeSet::from([side]), "{bar}: terminal {n}");
        }
        texts_clear(&mut h, s, &ps);
    }
}

/// Four L/N/PE terminals with every level drawn in one row, and a bar along each level.
fn supply_row(tag: &str) -> (tempfile::TempDir, H, DeviceId) {
    let (tmp, mut h, _) = demo(tag);
    ok(&mut h, r#"newpage {"title":"Supply"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut run = |cmd: &str, v: Value| h.state_mut().cad.run(cmd, v.clone()).unwrap_or_else(|e| panic!("{cmd} {v}: {e}"));
    let mut strip = Value::Null;
    for i in 0..12 {
        let x = 60 + 15 * i;
        run("wire", json!({"points": [[x, 60], [x, 240]]}));
        let (level, position) = (["L", "N", "PE"][i % 3], (i / 3 + 1).to_string());
        let mut at = json!({"from": [x - 3, 150], "to": [x + 3, 150], "type": "LNPE", "level": level, "position": position});
        if !strip.is_null() {
            at["strip"] = strip.clone();
        }
        strip = run("terminalblocks", at)["strip"].clone();
    }
    for b in ["1.1-4.1", "1.2-4.2", "1.3-4.3"] {
        run("jumperbar", json!({"strip": strip, "positions": b}));
    }
    h.run_steps(2);
    (tmp, h, serde_json::from_value(strip).unwrap())
}

#[test]
fn bars_on_l_n_and_pe_in_one_row_read_as_three() {
    let (_tmp, mut h, s) = supply_row("line-supply");
    let page = page_of(&doc(&mut h), s);
    let found = drawn(&mut h, page);
    let ps: Vec<Piece> = found.iter().map(|(_, p)| *p).collect();
    let at = clamps(&doc(&mut h), s);
    no_two_on_one_line(&ps);
    for n in 1..=3u32 {
        let level: BTreeSet<_> = at.keys().filter(|(_, l)| *l == n).cloned().collect();
        assert_eq!(level.len(), 4);
        assert_eq!(dotted(&ps, n, &at), level, "bar {n} has a dot on exactly the terminals it joins");
        let mine = |p: &&Piece| p.n == n && p.flat();
        let dots: Vec<Pt> = ps.iter().filter(|p| p.n == n && p.dot()).map(|p| p.a).collect();
        assert!(ps.iter().filter(mine).any(|p| dots.iter().all(|d| p.on(*d))), "one line through bar {n}'s dots");
    }
    // Every line is clear of the circles it passes.
    for p in ps.iter().filter(|p| p.flat()) {
        for [one, two] in at.values() {
            assert!(p.a.y > one.y.max(two.y) + 0.1 || p.a.y < one.y.min(two.y) - 0.1, "a line touches a terminal: {p:?}");
        }
    }
    texts_clear(&mut h, s, &ps);
    // Pointing at any piece finds its own bar, and paper has the same pieces.
    let d = doc(&mut h);
    let uid = h.state().cad.session.docs[h.state().cad.session.active].uid;
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    for (handle, piece) in &found {
        let lines = p.read(&mut t.cad.session, |p, _| ecad_engine::pointer::hover::hover_lines(p, uid, *handle)).unwrap();
        let said = format!("{:?}", lines.expect("a bar's hover"));
        let level = ["1.1-4.1", "1.2-4.2", "1.3-4.3"][piece.n as usize - 1];
        let name = ["level L", "level N", "level PE"][piece.n as usize - 1];
        assert!(said.contains(level) || said.contains(name), "bar {}: {said}", piece.n);
    }
    let (print, _) = ecad_engine::export::printbook::build_in(&d, &[page], &Default::default(), 0.01, None, false, true).unwrap();
    let on_paper = print.model.iter().filter(|e| e.common.layer == ecad_electrical::terminal_strips::jumper_bars::LAYER).count();
    assert_eq!(on_paper, found.len(), "the printed page has every piece");
}

#[test]
fn bars_side_by_side_read_apart_and_bars_that_meet_read_as_one() {
    let (_tmp, mut h, s) = strip("line-beside", &[""; 9], &["1-2", "2-3", "4-5", "6-7"]);
    let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
    let height = |n: u32| -> f64 {
        let ys: Vec<f64> = ps.iter().filter(|p| p.n == n && p.flat()).map(|p| p.a.y).collect();
        assert!(!ys.is_empty() && ys.iter().all(|y| (y - ys[0]).abs() < 1e-6), "bar {n}: {ys:?}");
        ys[0]
    };
    assert!((height(1) - height(2)).abs() < 1e-6, "1-2 and 2-3 meet on terminal 2: one line");
    assert!((height(2) - height(3)).abs() > 0.5, "3 and 4 are not joined");
    assert!((height(3) - height(4)).abs() > 0.5, "5 and 6 are not joined");
    assert_eq!(dotted(&ps, 3, &at), BTreeSet::from([("4".to_string(), 1), ("5".to_string(), 1)]));
    texts_clear(&mut h, s, &ps);
}

#[test]
fn a_bar_alone_in_its_row_is_one_line_through_its_terminals() {
    let (_tmp, mut h, s) = strip("line-alone", &[""; 5], &["1-4"]);
    let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
    let [p] = ps[..] else { panic!("one piece: {ps:?}") };
    for n in ["1", "2", "3", "4"] {
        let [one, two] = at[&(n.to_string(), 1)];
        assert!(p.on(Pt::new(one.x, (one.y + two.y) / 2.0)), "through the middle of terminal {n}");
    }
}

#[test]
fn a_raised_bar_reaches_terminals_that_have_no_wire() {
    let (_tmp, mut h, _) = demo("line-bare");
    ok(&mut h, r#"newpage {"title":"No wires"}"#);
    let page = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut strip = Value::Null;
    for i in 0..4 {
        let mut v = json!({"symbol": "terminal_block", "at": [100 + 10 * i, 150]});
        if !strip.is_null() {
            v["device"] = strip.clone();
        }
        let r = h.state_mut().cad.run("place", v).unwrap();
        if strip.is_null() {
            strip = r["device"].clone();
        }
    }
    for b in ["1, 3", "2, 4"] {
        h.state_mut().cad.run("jumperbar", json!({"strip": strip, "positions": b})).unwrap();
    }
    let s: DeviceId = serde_json::from_value(strip).unwrap();
    let (ps, at) = (pieces(&mut h, s), clamps(&doc(&mut h), s));
    no_two_on_one_line(&ps);
    for (n, joined) in [(1, ["1", "3"]), (2, ["2", "4"])] {
        assert_eq!(dotted(&ps, n, &at), joined.map(|l| (l.to_string(), 1)).into());
        for l in joined {
            let top = at[&(l.to_string(), 1)][0];
            assert!(ps.iter().any(|p| p.n == n && p.upright() && p.on(top)), "bar {n} reaches terminal {l}: {ps:?}");
        }
    }
}
