//! How a slot is laid out on the pages made for it: one grid, a line between channels only, relay contacts, further
//! sheets, turning it over, the supplies of the rail and the row of wire numbers.

use ecad_electrical::references::devices::table::Shape;
use ecad_electrical::wires::labels::WireLabel;
use ecad_model::{DeviceId, Document, PageId, Pt};
use serde_json::{Value, json};

use crate::common::{H, id, pts};
use crate::plc::contracts::{checks_of, placed_node, same_as_built, step, text_values};

/// A slot of `channels` channels drawn on no page, with the terminals `rows` say, if any.
fn slot(h: &mut H, symbol: &str, channels: u32, rows: &str) -> DeviceId {
    let c: DeviceId = id(&h.run("plcadd", json!({"symbol": symbol, "channels": channels.to_string()})).unwrap(), "device");
    if !rows.is_empty() {
        h.run("plcterminals", json!({"slot": c.hex(), "rows": rows})).unwrap();
    }
    c
}

fn relays(h: &mut H, c: DeviceId, channels: u32) {
    let all: Vec<u32> = (0..channels).collect();
    h.run("plcchannel", json!({"slot": c.hex(), "channels": all, "signal": "relay"})).unwrap();
}

/// Sixteen inputs, a supply and a common.
fn inputs_with_supplies() -> String {
    let signals: String = (0..16).map(|i| format!("{};signal;{i}\n", i + 1)).collect();
    format!("{signals}L+;supply in;0-15;24V\nM;common")
}

/// Eight relay outputs, each with a common of its own.
fn relays_in_pairs() -> String {
    (0..8).map(|i| format!("{};signal;{i}\n{};common;{i}\n", 2 * i + 1, 2 * i + 2)).collect()
}

/// Eight relay outputs, four to a common.
fn relays_in_fours() -> String {
    let signals: String = (0..8).map(|i| format!("{};signal;{i}\n", i + 1)).collect();
    format!("{signals}9;common;0-3\n10;common;4-7")
}

/// The pages Add to project makes for `c`, in order.
fn made(h: &mut H, c: DeviceId) -> Vec<PageId> {
    let v = h.run("plcpage", json!({"slot": c.hex()})).unwrap();
    let further = v["further"].as_array().cloned().unwrap_or_default();
    std::iter::once(&v).chain(&further).map(|x| id(x, "page")).collect()
}

/// Slot `c`'s points on `page`, left to right.
fn points(d: &Document, page: PageId, c: DeviceId) -> Vec<Pt> {
    let mut v: Vec<Pt> = ecad_model::connectivity::derive::connection_point_positions(d, page)
        .into_iter()
        .filter(|(t, ..)| d.connection_points().get(t).and_then(|x| x.device()) == Some(c))
        .map(|x| x.2)
        .collect();
    v.sort_by(|a, b| a.x.total_cmp(&b.x));
    v
}

/// The lines and the texts drawn for the slots of `page`.
fn drawn(d: &Document, page: PageId) -> (Vec<(Pt, Pt)>, Vec<(String, Pt)>) {
    let (mut lines, mut texts) = (Vec::new(), Vec::new());
    for p in ecad_engine::plc::draw::slot::parts_on_page(d, page) {
        match p.shape {
            Shape::Line(a, b) => lines.push((a, b)),
            Shape::Text { value, at, .. } => texts.push((value, at)),
        }
    }
    (lines, texts)
}

fn dividers(d: &Document, page: PageId) -> Vec<f64> {
    ecad_electrical::plc::draw::runs_on_page(d, page).into_iter().flat_map(|r| r.dividers).collect()
}

fn labels(h: &mut H, page: PageId) -> Vec<WireLabel> {
    ecad_engine::wires::draw::labels_on_page(&h.doc(), page)
}

/// A lamp over (or, with `up` −1, under) each of `at`, wired straight to it, the wires of four lengths; then numbered.
fn wired(h: &mut H, page: PageId, at: &[Pt], up: f64) {
    h.run("openpage", json!({"page": page.hex()})).unwrap();
    for (i, p) in at.iter().enumerate() {
        let far = p.y + up * (40.0 + 7.5 * (i % 4) as f64);
        h.run("place", json!({"symbol": "lamp", "at": [p.x, far + up * 12.5]})).unwrap();
        let end = {
            let d = h.doc();
            let all = ecad_model::connectivity::derive::connection_point_positions(&d, page);
            let on = all.into_iter().map(|x| x.2).filter(|q| (q.x - p.x).abs() < 0.01 && (q.y - p.y) * up > 1.0);
            on.min_by(|a, b| (a.y - p.y).abs().total_cmp(&(b.y - p.y).abs())).unwrap()
        };
        h.run("wire", json!({"points": pts(&[(p.x, p.y), (p.x, end.y)])})).unwrap();
    }
    h.run("renumberwires", json!({})).unwrap();
}

/// The frame of `page`: left, right, bottom over the title block, top.
fn frame(d: &Document, page: PageId) -> (f64, f64, f64, f64) {
    use ecad_model::document::sheet;
    let (s, m) = (sheet::sheet_of(d, page), sheet::margins_of(d, page));
    (m.left, f64::from(s.width) - m.right, m.bottom + sheet::keep_out(d, page), f64::from(s.height) - m.top)
}

fn new(seed: u64) -> H {
    let mut h = H::new(seed);
    placed_node(&mut h, "plccpu", 50.0, 400.0);
    h
}

#[test]
fn every_terminal_is_one_step_of_the_grid_from_the_next() {
    let mut h = new(7701);
    let pairs = relays_in_pairs();
    let fours = relays_in_fours();
    let supplies = inputs_with_supplies();
    for (symbol, n, rows, terminals) in
        [("plcdi", 16, supplies.as_str(), 18), ("plcdq", 8, pairs.as_str(), 16), ("plcdq", 8, fours.as_str(), 10), ("plcai", 4, "", 16)]
    {
        let c = slot(&mut h, symbol, n, rows);
        let page = made(&mut h, c)[0];
        let d = h.doc();
        let at = points(&d, page, c);
        assert!(at.len() >= terminals, "{symbol}: {at:?}");
        for w in at.windows(2) {
            assert!((w[1].x - w[0].x - 20.0).abs() < 1e-6 && (w[1].y - w[0].y).abs() < 1e-6, "{symbol}: {w:?}");
        }
        for p in &at {
            assert!((p.x / 2.5).fract().abs() < 1e-6 && (p.y / 2.5).fract().abs() < 1e-6, "{symbol}: {p:?} is off the snap");
        }
        // In the middle of the sheet, 10 mm clear of its frame, with 40 mm over its terminals.
        let run = ecad_electrical::plc::draw::runs_on_page(&d, page).remove(0);
        let (left, right, low, high) = frame(&d, page);
        assert!(((run.left + run.right) / 2.0 - (left + right) / 2.0).abs() <= 1.25, "{symbol}: {} to {}", run.left, run.right);
        assert!(run.left >= left + 10.0 - 1.25 && run.right <= right - 10.0 + 1.25, "{symbol}: {} to {}", run.left, run.right);
        let clear = if symbol == "plcdq" { run.top - low } else { high - run.top };
        assert!(clear >= 40.0, "{symbol}: {clear} mm");
    }
}

#[test]
fn a_dividing_line_stands_between_channels_only() {
    let mut h = new(7702);
    let c = slot(&mut h, "plcdi", 16, &inputs_with_supplies());
    let page = made(&mut h, c)[0];
    let d = h.doc();
    let at = points(&d, page, c);
    // One after each channel; the two supplies stand together with none between them.
    let want: Vec<f64> = at.iter().take(16).map(|p| p.x + 10.0).collect();
    assert_eq!(dividers(&d, page), want);
    let c = slot(&mut h, "plcdq", 8, &relays_in_pairs());
    let page = made(&mut h, c)[0];
    let d = h.doc();
    let want: Vec<f64> = points(&d, page, c).chunks(2).take(8).map(|p| p[1].x + 10.0).collect();
    assert_eq!(dividers(&d, page), want, "an output and its own common are one group, and its supplies stand after the last");
    let c = slot(&mut h, "plcai", 4, "");
    let page = made(&mut h, c)[0];
    let d = h.doc();
    let at = points(&d, page, c);
    let got = dividers(&d, page);
    for k in 1..4 {
        assert!(got.contains(&(at[4 * k].x - 10.0)), "{got:?}");
    }
    assert!(at.windows(2).enumerate().all(|(i, w)| i >= 15 || (i + 1) % 4 == 0 || !got.contains(&(w[0].x + 10.0))), "none inside a channel: {got:?}");
}

/// Whether an upright line starts on the slot's edge at the terminal at `x`, `y`.
fn lead(lines: &[(Pt, Pt)], x: f64, y: f64) -> bool {
    let at = |p: &Pt| (p.x - x).abs() < 1e-6 && (p.y - y).abs() < 1e-6;
    lines.iter().any(|(a, b)| (a.x - b.x).abs() < 1e-6 && (at(a) || at(b)))
}

#[test]
fn a_channels_address_and_mark_are_in_the_middle_of_its_terminals() {
    let mut h = new(7703);
    let c = slot(&mut h, "plcdq", 8, &relays_in_pairs());
    relays(&mut h, c, 8);
    let page = made(&mut h, c)[0];
    let d = h.doc();
    let at = points(&d, page, c);
    let (lines, _) = drawn(&d, page);
    let texts = h.cfg(|p| ecad_electrical::devices::texts::all_texts_measured(p.ledger.document(), page, None, &ecad_engine::styles::draw::LOOK));
    let addresses: Vec<f64> =
        texts.iter().filter(|t| t.shown && t.text.kind == ecad_model::look::TextKind::Address).map(|t| t.text.at.x).collect::<Vec<_>>();
    for pair in at[..16].chunks(2) {
        let (own, common) = (pair[0], pair[1]);
        let middle = (own.x + common.x) / 2.0;
        assert!(addresses.iter().any(|x| (x - middle).abs() < 0.01), "{middle}: {addresses:?}");
        // The contact reaches from the one terminal to the other, right to the slot's edge at each.
        let from = |x: f64| {
            lines.iter().any(|(a, b)| (a.y - b.y).abs() < 1e-6 && ((a.x - x).abs() < 1e-6 || (b.x - x).abs() < 1e-6) && a.y != own.y)
                && lead(&lines, x, own.y)
        };
        assert!(from(own.x) && from(common.x), "{lines:?}");
    }
}

#[test]
fn relay_outputs_that_share_a_common_hang_on_one_line_from_it() {
    let mut h = new(7704);
    let c = slot(&mut h, "plcdq", 8, &relays_in_fours());
    relays(&mut h, c, 8);
    let page = made(&mut h, c)[0];
    let d = h.doc();
    let at = points(&d, page, c);
    let names: Vec<String> = {
        let mut v: Vec<(f64, String)> = ecad_model::connectivity::derive::connection_point_positions(&d, page)
            .into_iter()
            .map(|(t, _, p)| (p.x, d.connection_points()[&t].label.as_deref().unwrap_or_default().to_string()))
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    };
    assert_eq!(names, ["1", "2", "3", "4", "9", "5", "6", "7", "8", "10"], "each common last in its group");
    let (lines, _) = drawn(&d, page);
    for g in [0, 5] {
        let (first, common) = (at[g].x, at[g + 4].x);
        let bus = lines.iter().any(|(a, b)| {
            (a.y - b.y).abs() < 1e-6 && a.y > at[0].y + 1.0 && (a.x.min(b.x) - first).abs() < 1e-6 && (a.x.max(b.x) - common).abs() < 1e-6
        });
        assert!(bus, "from {common} to {first}: {lines:?}");
        assert!(at[g..g + 5].iter().all(|p| lead(&lines, p.x, p.y)), "each to its terminal: {lines:?}");
    }
}

#[test]
fn what_does_not_fit_goes_on_a_further_sheet_and_each_says_where_the_rest_is() {
    let mut h = new(7705);
    let c = slot(&mut h, "plcai", 8, "");
    let v = step(&mut h, "plcpage", json!({"slot": c.hex()}));
    assert_eq!(v["channels"], json!([0, 1, 2, 3, 4, 5, 6, 7]), "{v}");
    let further = v["further"].as_array().cloned().unwrap_or_default();
    assert_eq!(further.len(), 1, "{v}");
    assert_eq!(further[0]["channels"], json!([4, 5, 6, 7]));
    let (first, second): (PageId, PageId) = (id(&v, "page"), id(&further[0], "page"));
    let says = |h: &mut H, page: PageId, from: &str| -> String {
        text_values(h, page).into_iter().find(|t| t.starts_with(from)).unwrap_or_else(|| panic!("{from}"))
    };
    let number = |h: &mut H, p: PageId| ecad_electrical::references::cables::page_number(&h.doc(), p);
    let (a, b) = (number(&mut h, first), number(&mut h, second));
    assert!(says(&mut h, first, "channels 4-7: ").contains(&b));
    assert!(says(&mut h, second, "channels 0-3: ").contains(&a));
    // A break mark in the side where it goes on, and there only.
    let slanted = |h: &mut H, page: PageId| -> Vec<bool> {
        let d = h.doc();
        let run = ecad_electrical::plc::draw::runs_on_page(&d, page).remove(0);
        let (lines, _) = drawn(&d, page);
        [run.left, run.right].iter().map(|x| lines.iter().any(|(a, b)| a.x != b.x && a.y != b.y && ((a.x + b.x) / 2.0 - x).abs() < 0.01)).collect()
    };
    assert_eq!(slanted(&mut h, first), [false, true]);
    assert_eq!(slanted(&mut h, second), [true, false]);
    // The place is live.
    h.run("pageprops", json!({"page": second.hex(), "number": "77"})).unwrap();
    assert!(says(&mut h, first, "channels 4-7: ").contains("77"));
    h.check();
}

#[test]
fn a_smaller_sheet_takes_fewer_terminals() {
    let mut h = new(7706);
    let c = slot(&mut h, "plcdi", 16, "");
    let first = h.first_page();
    h.run("projectprops", json!({"sheet": "A4"})).unwrap();
    let pages = made(&mut h, c);
    let d = h.doc();
    assert!(pages.len() > 1, "{} pages on {:?}", pages.len(), ecad_model::document::sheet::sheet_of(&d, first));
    for p in &pages {
        let run = ecad_electrical::plc::draw::runs_on_page(&d, *p).remove(0);
        let (left, right, ..) = frame(&d, *p);
        assert!(run.left >= left + 10.0 - 1.25 && run.right <= right - 10.0 + 1.25, "{} to {} in {left} to {right}", run.left, run.right);
    }
    assert!(pages.iter().map(|p| points(&d, *p, c).len()).sum::<usize>() >= 16);
}

#[test]
fn inputs_stand_on_top_and_outputs_at_the_bottom_unless_the_project_says_otherwise() {
    let mut h = new(7707);
    let up = |h: &mut H, c: DeviceId| {
        let page = made(h, c)[0];
        ecad_electrical::plc::draw::runs_on_page(&h.doc(), page).remove(0).dir < 0.0
    };
    let (di, dq) = (slot(&mut h, "plcdi", 8, ""), slot(&mut h, "plcdq", 8, ""));
    assert!(up(&mut h, di) && !up(&mut h, dq));
    h.run("setdefault", json!({"key": "plc.points.inputs", "level": "project", "value": "bottom"})).unwrap();
    h.run("setdefault", json!({"key": "plc.points.outputs", "level": "project", "value": "top"})).unwrap();
    let (di, dq) = (slot(&mut h, "plcdi", 8, ""), slot(&mut h, "plcdq", 8, ""));
    assert!(!up(&mut h, di) && up(&mut h, dq));
    // A slot of both goes by the inputs.
    let mixed: DeviceId = id(&h.run("plcadd", json!({"symbol": "plcdi", "channels": "4 DI, 4 DQ"})).unwrap(), "device");
    assert!(!up(&mut h, mixed));
}

#[test]
fn a_slot_is_turned_over_with_its_wires_and_back_again() {
    let mut h = new(7708);
    let c = slot(&mut h, "plcdi", 16, &inputs_with_supplies());
    let page = made(&mut h, c)[0];
    let at = points(&h.doc(), page, c);
    wired(&mut h, page, &at, 1.0);
    // One wire with a corner, one that touches nothing else.
    let before = h.doc();
    let v = step(&mut h, "plcflip", json!({"slot": c.hex()}));
    assert_eq!(v["top"], json!(false), "{v}");
    // Every lamp is still over the slot.
    assert_eq!(v["crossing"], json!(18), "{v}");
    assert!(v["message"].as_str().unwrap().ends_with("18 wires now cross the slot: move their devices below it."), "{v}");
    let d = h.doc();
    let now = points(&d, page, c);
    let box_height = at[0].y - now[0].y;
    assert!(box_height > 25.0, "{box_height}");
    for (a, b) in at.iter().zip(&now) {
        assert!((a.x - b.x).abs() < 1e-6 && (a.y - b.y - box_height).abs() < 1e-6, "{a:?} {b:?}");
    }
    // Its frame is where it was.
    let edges = |d: &Document| {
        let (lines, _) = drawn(d, page);
        let ys = lines.iter().flat_map(|(a, b)| [a.y, b.y]);
        (ys.clone().fold(f64::INFINITY, f64::min), ys.fold(f64::NEG_INFINITY, f64::max))
    };
    assert_eq!(edges(&before), edges(&d));
    // Each wire is on the terminal it was on, and drawn to it.
    let wires = |d: &Document| d.wires().iter().map(|(w, x)| (*w, x.ends)).collect::<Vec<_>>();
    assert_eq!(wires(&before), wires(&d));
    for r in d.routes_on(page).collect::<Vec<_>>() {
        let route = &d.routes()[&r];
        for (e, p) in route.ends.iter().zip([route.points[0], *route.points.last().unwrap()]) {
            let Some(t) = e.point() else { continue };
            assert!(ecad_model::connectivity::derive::connection_point_position(&d, page, t).unwrap().near(p, 1e-6), "{route:?}");
        }
    }
    h.check();
    same_as_built(&mut h);
    let v = step(&mut h, "plcflip", json!({"slot": c.hex()}));
    assert_eq!((&v["top"], &v["crossing"]), (&json!(true), &json!(0)));
    let back = h.doc();
    assert_eq!(back.items(), before.items(), "turned over twice");
    assert_eq!(back.routes(), before.routes());
}

#[test]
fn a_wire_of_the_slot_alone_turns_over_with_it_and_a_bent_one_keeps_its_far_end() {
    let mut h = new(7709);
    let c = slot(&mut h, "plcdi", 8, "");
    let page = made(&mut h, c)[0];
    let at = points(&h.doc(), page, c);
    h.run("openpage", json!({"page": page.hex()})).unwrap();
    // A free end; one across two terminals; one that comes in level.
    h.run("wire", json!({"points": pts(&[(at[0].x, at[0].y), (at[0].x, at[0].y + 30.0)])})).unwrap();
    let over = at[2].y + 15.0;
    h.run("wire", json!({"points": pts(&[(at[2].x, at[2].y), (at[2].x, over), (at[3].x, over), (at[3].x, at[3].y)])})).unwrap();
    let before = h.doc();
    h.run("plcflip", json!({"slot": c.hex()})).unwrap();
    let d = h.doc();
    let y = points(&d, page, c)[0].y;
    for r in d.routes_on(page) {
        assert!(d.routes()[&r].points.iter().all(|p| p.y <= y + 1e-6), "under the slot now: {:?}", d.routes()[&r].points);
    }
    h.run("plcflip", json!({"slot": c.hex()})).unwrap();
    assert_eq!(h.doc().routes(), before.routes());
    // Not on this page.
    let first = h.first_page();
    h.run("openpage", json!({"page": first.hex()})).unwrap();
    let e = h.run("plcflip", json!({"slot": c.hex()})).unwrap_err();
    assert!(e.contains("is not on this page"), "{e}");
}

#[test]
fn a_supply_the_rail_brings_is_said_with_the_slot_it_comes_from_and_drawn_as_no_point() {
    let mut h = new(7710);
    let wired_to = slot(&mut h, "plcdi", 2, "1;signal;0\n2;signal;1\nL+;supply in;0-1;24V");
    // Its channels are in the group, and it has no terminal for it.
    let fed = slot(&mut h, "plcdi", 2, "1;signal;0;24V\n2;signal;1;24V");
    let first = made(&mut h, wired_to)[0];
    let page = made(&mut h, fed)[0];
    assert_eq!(points(&h.doc(), page, fed).len(), 2, "no point for the supply");
    let says = |h: &mut H| text_values(h, page).into_iter().find(|t| t.starts_with("24V supply: ")).unwrap();
    let place = ecad_electrical::references::cables::page_number(&h.doc(), first);
    let said = says(&mut h);
    assert!(said.contains("-N01S01") && said.contains(&place), "{said}");
    h.run("pageprops", json!({"page": first.hex(), "number": "88"})).unwrap();
    assert!(says(&mut h).contains("88"), "the place is live");
    // The nodes page has the chain.
    let nodes: PageId = id(&h.run("newpage", json!({"generated": "plcnodes"})).unwrap(), "page");
    let t = crate::plc::visuals::texts(&mut h, nodes);
    assert!(t.iter().any(|x| x == "24V supply: wired to -N01S01, on through the rail to -N01S02"), "{t:?}");
    same_as_built(&mut h);
}

/// How far each number starts from the slot's edge at `y`.
fn distances(labels: &[WireLabel], y: f64) -> Vec<f64> {
    labels
        .iter()
        .map(|l| {
            let (a, b) = ecad_electrical::wires::labels::label_box(l);
            (a.y - y).abs().min((b.y - y).abs())
        })
        .collect()
}

#[test]
fn the_numbers_of_the_wires_on_a_slot_stand_in_one_row() {
    let mut h = new(7711);
    let c = slot(&mut h, "plcdi", 16, "");
    let page = made(&mut h, c)[0];
    let at: Vec<Pt> = points(&h.doc(), page, c).into_iter().take(16).collect();
    wired(&mut h, page, &at, 1.0);
    let on = labels(&mut h, page);
    assert_eq!(on.len(), 16);
    let row = distances(&on, at[0].y);
    assert!(row.iter().all(|d| (d - 5.0).abs() < 1e-6), "{row:?}");
    // Off: each in the middle of its wire.
    h.run("setdefault", json!({"key": "wiring.label_row", "level": "project", "value": "no"})).unwrap();
    let off = labels(&mut h, page);
    let d = h.doc();
    let mut heights = std::collections::BTreeSet::new();
    for l in &off {
        let ecad_model::Subject::Route(r) = d.representations()[&l.rep].subject else { panic!("{l:?}") };
        let ys: Vec<f64> = d.routes()[&r].points.iter().map(|p| p.y).collect();
        let (low, high) = (ys.iter().copied().fold(f64::INFINITY, f64::min), ys.iter().copied().fold(f64::NEG_INFINITY, f64::max));
        assert!((l.at.y - (low + high) / 2.0).abs() < 1.0, "{:?} between {low} and {high}", l.at);
        heights.insert((high - low) as i64);
    }
    assert!(heights.len() > 1, "wires of several lengths");
    h.run("setdefault", json!({"key": "wiring.label_row", "level": "project", "value": "yes"})).unwrap();
    // One a person moved stays there.
    let moved = &on[3];
    let to = [moved.at.x, at[0].y + 30.0];
    let d = h.doc();
    let route = d.representations()[&moved.rep].subject;
    let ecad_model::Subject::Route(r) = route else { panic!("{route:?}") };
    h.run("textplace", json!({"kind": "wire_label", "route": r.hex(), "at": to})).unwrap();
    let after = labels(&mut h, page);
    let one = after.iter().find(|l| l.rep == moved.rep).unwrap();
    assert!((one.at.y - to[1]).abs() < 0.5, "{:?}", one.at);
    let rest: Vec<WireLabel> = after.iter().filter(|l| l.rep != moved.rep).cloned().collect();
    assert!(distances(&rest, at[0].y).iter().all(|d| (d - 5.0).abs() < 1e-6));
}

#[test]
fn a_box_across_the_wire_stands_in_the_row_too() {
    let mut h = new(7712);
    h.run("setdefault", json!({"key": "wiring.label_form", "level": "project", "value": "inline"})).unwrap();
    let c = slot(&mut h, "plcdq", 8, "");
    let page = made(&mut h, c)[0];
    let at: Vec<Pt> = points(&h.doc(), page, c).into_iter().take(8).collect();
    wired(&mut h, page, &at, -1.0);
    let row = distances(&labels(&mut h, page), at[0].y);
    assert_eq!(row.len(), 8);
    assert!(row.iter().all(|d| (d - 5.0).abs() < 1e-6), "{row:?}");
}

#[test]
fn a_wire_too_short_for_its_number_has_a_row_in_checks() {
    let mut h = new(7713);
    let c = slot(&mut h, "plcdi", 8, "");
    let page = made(&mut h, c)[0];
    let at: Vec<Pt> = points(&h.doc(), page, c).into_iter().take(2).collect();
    wired(&mut h, page, &at[..1], 1.0);
    assert!(checks_of(&mut h, "no-label-room").is_empty());
    // The second lamp 5 mm over its terminal.
    let p = at[1];
    h.run("place", json!({"symbol": "lamp", "at": [p.x, p.y + 10.0]})).unwrap();
    h.run("wire", json!({"points": pts(&[(p.x, p.y), (p.x, p.y + 5.0)])})).unwrap();
    assert!(checks_of(&mut h, "no-label-room").is_empty(), "with no number there is nothing to stand there");
    h.run("renumberwires", json!({})).unwrap();
    let rows: Vec<Value> = checks_of(&mut h, "no-label-room");
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0]["severity"], "note");
    h.checks_as_built("too short");
    h.run("setdefault", json!({"key": "wiring.label_row", "level": "project", "value": "no"})).unwrap();
    assert!(checks_of(&mut h, "no-label-room").is_empty(), "no row is kept");
    h.checks_as_built("no row");
}

#[test]
fn the_rest_of_a_slot_follows_the_grid_beside_what_is_drawn() {
    let mut h = new(7714);
    let page = h.first_page();
    // One channel, then the rest.
    let c: DeviceId = id(&h.run("place", json!({"symbol": "chai", "at": [100.0, 200.0]})).unwrap(), "device");
    h.run("setprop", json!({"device": c.hex(), "key": "channels", "value": "4"})).unwrap();
    h.run("plcchannels", json!({"slot": c.hex(), "rest": true})).unwrap();
    let at = points(&h.doc(), page, c);
    assert_eq!(at.len(), 16);
    assert!(at.windows(2).all(|w| (w[1].x - w[0].x - 20.0).abs() < 1e-6), "{at:?}");
}

/// A slot put down where it is asked for (`docs/user/plc.md`, "Place a slot").
#[test]
fn some_channels_go_down_and_the_rest_later_on_the_same_grid() {
    let mut h = new(940);
    let c = slot(&mut h, "plcdi", 32, "");
    let page = id(&h.run("newpage", json!({"title": "Inputs"})).unwrap(), "page");
    let v = h.run("plcplace", json!({"slot": c.hex(), "at": [40, 200], "from": 0, "to": 15})).unwrap();
    assert_eq!(v["left"], json!((16..32).collect::<Vec<u32>>()), "{v}");
    let first = points(&h.doc(), page, c);
    assert!(first.iter().all(|p| p.y == 200.0), "one row: {first:?}");
    assert_eq!(first[0].x, 40.0);
    // What is drawn already, or is not there, is refused and changes nothing.
    let before = h.doc();
    for p in [json!({"from": 3, "to": 9}), json!({"from": 16, "to": 32}), json!({"from": 20, "to": 17})] {
        let mut p = p;
        p["slot"] = json!(c.hex());
        p["at"] = json!([40, 100]);
        assert!(h.run("plcplace", p.clone()).is_err(), "{p}");
    }
    assert_eq!(before.connection_points().len(), h.doc().connection_points().len());
    // The rest, on another page.
    let next = id(&h.run("newpage", json!({"title": "More inputs"})).unwrap(), "page");
    let v = h.run("plcplace", json!({"slot": c.hex(), "at": [40, 200]})).unwrap();
    assert_eq!((v["channels"].clone(), v["left"].clone()), (json!((16..32).collect::<Vec<u32>>()), json!([])));
    let second = points(&h.doc(), next, c);
    let step = |v: &[Pt]| v.windows(2).map(|w| w[1].x - w[0].x).collect::<Vec<_>>();
    assert_eq!(step(&first)[..15], step(&second)[..15], "the same grid");
    assert!(h.run("plcplace", json!({"slot": c.hex(), "at": [40, 100]})).is_err(), "nothing is left");
}

#[test]
fn a_slot_is_placed_with_its_terminals_on_either_edge_laid_out_as_on_its_own_page() {
    let mut h = new(941);
    for (edge, up) in [("top", true), ("bottom", false)] {
        let c = slot(&mut h, "plcdi", 16, &inputs_with_supplies());
        let page = id(&h.run("newpage", json!({"title": edge})).unwrap(), "page");
        h.run("plcplace", json!({"slot": c.hex(), "at": [30, 150], "terminals": edge})).unwrap();
        let d = h.doc();
        let run = ecad_electrical::plc::draw::runs_on_page(&d, page).into_iter().find(|r| r.slot == c).unwrap();
        assert_eq!(run.dir < 0.0, up, "{edge}");
        let placed = points(&d, page, c);
        assert!(placed.iter().all(|p| p.y == 150.0), "{edge}: {placed:?}");
        let other = slot(&mut h, "plcdi", 16, &inputs_with_supplies());
        let own = made(&mut h, other)[0];
        let own = points(&h.doc(), own, other);
        let from_first = |v: &[Pt]| v.iter().map(|p| p.x - v[0].x).collect::<Vec<_>>();
        assert_eq!(from_first(&placed), from_first(&own), "{edge}");
    }
}

/// How many wires each point of slot `c` has on `page`, left to right.
fn wires_at(d: &Document, page: PageId, c: DeviceId) -> Vec<usize> {
    let of = |t: &ecad_model::ConnectionPointId| d.connection_points().get(t).and_then(|x| x.device()) == Some(c);
    let mut own: Vec<_> = ecad_model::connectivity::derive::connection_point_positions(d, page).into_iter().filter(|(t, ..)| of(t)).collect();
    own.sort_by(|a, b| a.2.x.total_cmp(&b.2.x));
    own.into_iter().map(|(t, ..)| d.routes_at(t).count()).collect()
}

/// Sixteen wires drawn first, a slot put down on their ends (`docs/user/plc.md`, "Place a slot").
#[test]
fn a_slot_put_on_wire_ends_joins_them_and_leaves_an_end_beside_a_point_alone() {
    let mut h = new(942);
    for (edge, up) in [("top", 1.0), ("bottom", -1.0)] {
        let c = slot(&mut h, "plcdi", 16, "");
        let page = id(&h.run("newpage", json!({"title": edge})).unwrap(), "page");
        for i in 0..16 {
            let x = 40.0 + 20.0 * f64::from(i);
            h.run("wire", json!({"points": pts(&[(x, 150.0 + up * 30.0), (x, 150.0)])})).unwrap();
        }
        // One that stops half a step beside the fourth point, from a lamp.
        h.run("place", json!({"symbol": "lamp", "at": [107.5, 150.0 + up * 72.5]})).unwrap();
        let ends = ecad_model::connectivity::derive::connection_point_positions(&h.doc(), page).into_iter().map(|x| x.2.y);
        let near = ends.min_by(|a, b| (a - 150.0).abs().total_cmp(&(b - 150.0).abs())).unwrap();
        let beside = id(&h.run("wire", json!({"points": pts(&[(107.5, near), (107.5, 150.0)])})).unwrap(), "route");
        let v = h.run("plcplace", json!({"slot": c.hex(), "at": [40, 150], "terminals": edge})).unwrap();
        assert!(v["message"].as_str().unwrap().contains("16 wires"), "{v}");
        let d = h.doc();
        // Its channels, and then its supply and its common, which had no wire under them.
        assert_eq!(wires_at(&d, page, c), [vec![1; 16], vec![0; 2]].concat(), "{edge}");
        let left: &ecad_model::Route = &d.routes()[&beside];
        assert!(left.ends.contains(&ecad_model::objects::route::RouteEnd::Free), "{edge}: {left:?}");
        let open = ecad_electrical::checks::open_ends::on_page(&d, page);
        assert!(open.contains(&Pt::new(107.5, 150.0)), "{edge}: {open:?}");
        assert!(open.iter().all(|p| p.x == 107.5 || p.x > 340.0 || p.y != 150.0), "{edge}: no channel is open: {open:?}");
        // One step takes the slot off again, and the wires stay as drawn.
        h.run("u", json!({})).unwrap();
        let d = h.doc();
        assert!(points(&d, page, c).is_empty());
        assert_eq!(ecad_electrical::checks::open_ends::on_page(&d, page).iter().filter(|p| p.y == 150.0).count(), 17, "{edge}");
        h.run("redo", json!({})).unwrap();
    }
}

/// As a symbol of one point does: a wire that runs on under a terminal is cut there.
#[test]
fn a_slot_put_across_a_wire_cuts_it_at_each_terminal() {
    let mut h = new(943);
    let c = slot(&mut h, "plcdi", 4, "");
    let page = id(&h.run("newpage", json!({"title": "Across"})).unwrap(), "page");
    h.run("wire", json!({"points": pts(&[(20.0, 150.0), (120.0, 150.0)])})).unwrap();
    h.run("plcplace", json!({"slot": c.hex(), "at": [40, 150]})).unwrap();
    // Four channels, the supply on the wire's end, and the common beside it.
    assert_eq!(wires_at(&h.doc(), page, c), [2, 2, 2, 2, 1, 0]);
}

/// Slots of every way a channel is wired, of several kinds together, and with no channels, on pages made for them on sheet `size`:
/// each drawn line and text, long ones included, stays in the frame.
fn inside_the_frame(seed: u64, size: &str) {
    let mut h = new(seed);
    h.run("projectprops", json!({ "sheet": size })).unwrap();
    for (kind, signal, channels) in [
        ("DI", "", "16"),
        ("DQ", "relay", "8"),
        ("AI", "", "8"),
        ("AI", "pt100", "4"),
        ("AI", "thermocouple_k", "4"),
        ("AO", "", "4"),
        ("IOL", "", "4"),
        ("MIXED", "", "4 DI, 2 DQ, 2 AI, 1 AO"),
        ("SERVO DRIVE", "", ""),
        ("CPU", "", ""),
    ] {
        let mut ask = json!({ "plc_type": kind });
        for (key, value) in [("signal", signal), ("channels", channels)].into_iter().filter(|(_, v)| !v.is_empty()) {
            ask[key] = json!(value);
        }
        let c: DeviceId = id(&h.run("plcadd", ask).unwrap(), "device");
        for (key, value) in [
            ("description", "Hydraulic power unit, pressure and tank level, hall 2 east side"),
            ("manufacturer", "Example Automation Components"),
            ("manufacturer_part_no", "EX-134-6GD01-0BA1"),
        ] {
            h.run("setprop", json!({"device": c.hex(), "key": key, "value": value})).unwrap();
        }
        let pages = made(&mut h, c);
        let d = h.doc();
        for page in pages {
            let (left, right, low, high) = frame(&d, page);
            let inside = |p: &Pt| (left..=right).contains(&p.x) && (low..=high).contains(&p.y);
            let (lines, _) = drawn(&d, page);
            assert!(!lines.is_empty(), "{size}: {kind} {signal} is drawn");
            let past: Vec<_> = lines.iter().filter(|(a, b)| !inside(a) || !inside(b)).collect();
            assert!(past.is_empty(), "{size}: {kind} {signal}: {past:?}");
            for t in ecad_electrical::pages::printed_texts::on_page(&d, page, &ecad_engine::styles::draw::LOOK) {
                assert!(inside(&t.bx.0) && inside(&t.bx.1), "{size}: {kind} {signal}: {} at {:?}", t.text, t.bx);
            }
        }
    }
}

#[test]
fn a_page_made_for_a_slot_keeps_it_inside_the_frame_on_a3() {
    inside_the_frame(7720, "A3");
}

#[test]
fn a_page_made_for_a_slot_keeps_it_inside_the_frame_on_letter() {
    inside_the_frame(7721, "Letter");
}

#[test]
fn a_page_made_for_a_slot_keeps_it_inside_the_frame_on_a4_portrait() {
    inside_the_frame(7722, "A4 portrait");
}

/// Draws the missing channels of `c` on `page`; the answer.
fn rest(h: &mut H, page: PageId, c: DeviceId, more: Value) -> Value {
    h.activate(page);
    let mut ask = json!({"slot": c.hex(), "rest": true});
    ask.as_object_mut().unwrap().extend(more.as_object().cloned().unwrap_or_default());
    step(h, "plcchannels", ask)
}

/// Each run of slot `c` on `page` lies inside the frame's sides.
fn runs_inside(h: &mut H, page: PageId, c: DeviceId) {
    let d = h.doc();
    let (left, right, ..) = frame(&d, page);
    let runs: Vec<_> = ecad_electrical::plc::draw::runs_on_page(&d, page).into_iter().filter(|r| r.slot == c).collect();
    assert!(!runs.is_empty());
    assert!(
        runs.iter().all(|r| r.left >= left - 1e-6 && r.right <= right + 1e-6),
        "{:?}",
        runs.iter().map(|r| (r.left, r.right)).collect::<Vec<_>>()
    );
}

/// The missing channels, with their terminals, stop at the frame, at any spacing (`docs/user/plc.md`, "Channels").
#[test]
fn the_missing_channels_stop_at_the_frame_and_go_on_on_another_page() {
    let mut h = new(7731);
    for (symbol, n, rows, x, more) in [
        ("plcdi", 16, inputs_with_supplies(), 70.0, json!({})),
        ("plcdi", 16, inputs_with_supplies(), 80.0, json!({})),
        ("plcdq", 8, relays_in_fours(), 250.0, json!({})),
        ("plcdq", 8, relays_in_pairs(), 250.0, json!({})),
        ("plcdi", 16, String::new(), 40.0, json!({"pitch": 50})),
        ("plcai", 8, String::new(), 50.0, json!({"pitch": 90})),
    ] {
        let c = slot(&mut h, symbol, n, &rows);
        let first = id(&h.run("newpage", json!({"title": "First"})).unwrap(), "page");
        let v = rest(&mut h, first, c, {
            let mut at = more.clone();
            at["at"] = json!([x, 200]);
            at
        });
        runs_inside(&mut h, first, c);
        let numbers = |v: &Value, key: &str| -> Vec<u32> { v[key].as_array().into_iter().flatten().map(|i| i.as_u64().unwrap() as u32).collect() };
        let (mut all, mut left) = (numbers(&v, "channels"), numbers(&v, "left"));
        assert!(!all.is_empty(), "{symbol} {v}");
        assert_eq!(!left.is_empty(), v["message"].as_str().unwrap().contains(" Still to place: channel"), "{v}");
        while !left.is_empty() {
            let page = id(&h.run("newpage", json!({"title": "Next"})).unwrap(), "page");
            let v = rest(&mut h, page, c, json!({}));
            runs_inside(&mut h, page, c);
            all.extend(numbers(&v, "channels"));
            left = numbers(&v, "left");
        }
        assert_eq!(all, (0..n).collect::<Vec<_>>(), "{symbol}: each once");
    }
    // At 50 mm apart from 40 on, eight of 20 mm end at 400; a ninth would pass the frame.
    let c = slot(&mut h, "plcdi", 16, "");
    let page = id(&h.run("newpage", json!({"title": "Apart"})).unwrap(), "page");
    let v = rest(&mut h, page, c, json!({"at": [40, 200], "pitch": 50}));
    assert_eq!(v["channels"], json!([0, 1, 2, 3, 4, 5, 6, 7]), "{v}");
    let before = h.head();
    let e = h.run("plcchannels", json!({"slot": c.hex(), "rest": true})).unwrap_err();
    assert!(e.contains("No more channels of") && e.contains("Still to place: channels 8\u{2013}15."), "{e}");
    assert_eq!(h.head(), before, "a refusal records nothing");
}
