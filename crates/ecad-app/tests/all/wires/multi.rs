//! Multi-wire on the demo (docs/user/wires.md, "Several wires at once").

use ecad_app::commands::actions::{find, search};
use ecad_electrical::wires::multi::takes::Pick;
use ecad_electrical::wires::multi::{Conductor, Turn, Wires};
use ecad_engine::wires::multi::{Choice, Given};
use ecad_model::{PageId, Pt, RouteId, Word};
use eframe::egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, head, screen};
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

fn new_page(h: &mut H, title: &str) -> PageId {
    h.state_mut().cad.session.cancel();
    let v = run(h, "newpage", json!({"type": "schematic", "title": title}));
    let page = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    page
}

fn move_to(h: &mut H, at: Pos2) {
    h.event(Event::PointerMoved(at));
    h.run_steps(2);
}

fn click(h: &mut H, x: f64, y: f64) {
    let at = screen(h, x, y);
    move_to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    // Longer than a double-click's time.
    h.run_steps(30);
}

fn key(h: &mut H, key: Key) {
    // The letter comes with its key, in one frame, as a keyboard sends it.
    let pressed = |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
    let events = &mut h.input_mut().events;
    events.push(pressed(true));
    if key == Key::F {
        events.push(Event::Text("f".into()));
    }
    events.push(pressed(false));
    h.run_steps(3);
}

/// The part of the page between two corners, clear of the panels and the strip; the card stands on the right.
fn see(h: &mut H, a: [f64; 2], b: [f64; 2]) {
    h.state_mut().shell.state.tool_card.spot = ecad_app::shell::tool_card::Spot::TopRight;
    let (w, t) = ((b[0] - a[0]) / 4.0, (b[1] - a[1]) / 5.0);
    let (a, b) = ([a[0] - w, a[1] - t / 2.0], [b[0] + w, b[1] + t]);
    run(h, "zoom", json!({"mode": "window", "p1": a, "p2": b}));
    h.run_steps(20);
}

/// What Multi-wire has chosen in the project.
fn chosen(h: &mut H) -> (Choice, Given) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| (p.defaults.multi.clone(), p.defaults.multi_given.clone())).unwrap()
}

fn choose(h: &mut H, to: impl FnOnce(&mut Choice, &mut Given)) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.configure(&mut t.cad.session, |p| to(&mut p.defaults.multi, &mut p.defaults.multi_given)).unwrap();
}

fn potential(h: &mut H, name: &str) -> ecad_model::PotentialId {
    doc(h).settings().wiring.potential(name).unwrap_or_else(|| panic!("no potential {name}")).id
}

/// Multi-wire started from nothing chosen before, with `wires`: as many as a number says, or a kind and its wires
/// (`3P L1 L2 L3`), from L1.
fn start(h: &mut H, wires: &str) {
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    let l1 = potential(h, "L1");
    choose(h, |choice, given| {
        *choice = Choice { begun: true, ..Choice::default() };
        *given = Given { picks: [(Conductor::L1, Pick::Of(l1))].into(), ..Given::default() };
        let mut words = wires.split(' ');
        let first = words.next().unwrap();
        match first.parse::<usize>() {
            Ok(n) => (choice.kind, choice.control) = (Wires::Control, n),
            Err(_) => {
                choice.kind = Wires::parse(first).unwrap();
                choice.ticked.insert(choice.kind, words.map(|w| Conductor::parse(w).unwrap()).collect());
            }
        }
    });
    h.state_mut().cad.session.start("multiwire").unwrap();
    h.run_steps(4);
}

fn points(h: &mut H, page: PageId, device: &str) -> Vec<(String, Pt)> {
    let d = doc(h);
    let id = ecad_model::DeviceId::parse(device).unwrap();
    ecad_model::connectivity::derive::connection_point_positions(&d, page)
        .into_iter()
        .filter(|(t, _, _)| d.connection_points().get(t).is_some_and(|c| c.owner == id.into()))
        .map(|(t, _, p)| (ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(&d, t), p))
        .collect()
}

fn erase(h: &mut H, routes: &[RouteId]) {
    let d = doc(h);
    let lines: Vec<_> = routes.iter().map(|r| (d.routes()[r].page, ecad_electrical::wires::routes::route_item(&d, *r).unwrap().1)).collect();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let handles: Vec<String> =
        p.read(&mut t.cad.session, |p, _| lines.iter().map(|(page, item)| p.pages[page].map.item(*item).unwrap().hex()).collect()).unwrap();
    run(h, "erase", json!({"handles": handles}));
}

/// The pictures of the tool, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_several_wires() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    h.run_steps(3);
    let shot = |h: &H, name: &str| drop(crate::canvas::mouse::shot(h, &deltas, &out.join(name)));

    // The strip, and a turn both ways.
    new_page(&mut h, "Turns");
    see(&mut h, [30.0, 40.0], [300.0, 190.0]);
    start(&mut h, "3P L1 L2 L3 N PE");
    shot(&h, "1-strip.png");
    click(&mut h, 40.0, 180.0);
    click(&mut h, 110.0, 180.0);
    let at = screen(&h, 110.0, 90.0);
    move_to(&mut h, at);
    shot(&h, "2-turn-lanes-preview.png");
    click(&mut h, 110.0, 90.0);
    key(&mut h, Key::Enter);
    click(&mut h, 180.0, 180.0);
    click(&mut h, 250.0, 180.0);
    key(&mut h, Key::F);
    assert_eq!(chosen(&mut h).0.turn, Turn::FirstStays);
    click(&mut h, 250.0, 90.0);
    key(&mut h, Key::Enter);
    let at = screen(&h, 150.0, 70.0);
    move_to(&mut h, at);
    shot(&h, "3-turns-drawn.png");

    // Three phases, breaker to contactor, in line and one beside the other.
    let page = new_page(&mut h, "Breaker to contactor");
    let put = |h: &mut H, s: &str, x: f64, y: f64| run(h, "place", json!({"symbol": s, "at": [x, y]}))["device"].as_str().unwrap().to_string();
    let q = put(&mut h, "mcb3", 60.0, 190.0);
    let k = put(&mut h, "power3", 60.0, 140.0);
    let q2 = put(&mut h, "mcb3", 130.0, 190.0);
    let k2 = put(&mut h, "power3", 170.0, 140.0);
    let (pq, pk, pq2, pk2) = (points(&mut h, page, &q), points(&mut h, page, &k), points(&mut h, page, &q2), points(&mut h, page, &k2));
    let low = |v: &[(String, Pt)]| v.iter().map(|x| x.1).min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()).unwrap();
    let high = |v: &[(String, Pt)]| v.iter().map(|x| x.1).min_by(|a, b| (-a.y, a.x).partial_cmp(&(-b.y, b.x)).unwrap()).unwrap();
    // The incoming set across the top, and three teed off it onto the breakers.
    see(&mut h, [20.0, 100.0], [230.0, 270.0]);
    start(&mut h, "3P L1 L2 L3 N PE");
    click(&mut h, 30.0, 250.0);
    click(&mut h, 220.0, 250.0);
    key(&mut h, Key::Enter);
    start(&mut h, "3P L1 L2 L3");
    for (a, b) in [(&pq, &pk), (&pq2, &pk2)] {
        let (a, b) = (low(a), high(b));
        click(&mut h, a.x, a.y);
        let at = screen(&h, b.x, b.y);
        move_to(&mut h, at);
        shot(&h, &format!("4-breaker-to-contactor-preview-{}.png", b.x));
        click(&mut h, b.x, b.y);
    }
    for v in [&pq, &pq2] {
        let b = high(v);
        click(&mut h, b.x, 250.0);
        click(&mut h, b.x, b.y);
    }
    let at = screen(&h, 100.0, 120.0);
    move_to(&mut h, at);
    shot(&h, "5-breaker-to-contactor.png");

    // Eight channels of a PLC slot to a strip.
    h.state_mut().cad.session.cancel();
    let di = run(&mut h, "place", json!({"symbol": "plcdi", "at": [40.0, 40.0]}))["device"].as_str().unwrap().to_string();
    let v = run(&mut h, "plcpage", json!({"slot": di}));
    let page = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    // The strip, its field wires drawn: closer than the channels.
    see(&mut h, [50.0, 150.0], [300.0, 280.0]);
    start(&mut h, "8");
    choose(&mut h, |c, _| c.spacing_mm = Some(5.0));
    let first = points(&mut h, page, &di).iter().find(|p| p.0 == "1").unwrap().1;
    run_multi(&mut h, &[[110.0, 240.0], [110.0, 265.0]], 5.0);
    h.state_mut().cad.session.cancel();
    run(&mut h, "terminalblocks", json!({"from": [105.0, 245.0], "to": [150.0, 245.0]}));
    // What is left of the wires below the strip.
    let d = doc(&mut h);
    let short: Vec<_> = d.routes_on(page).filter(|r| d.routes()[r].points.iter().all(|p| p.y < 246.0 && p.y > 230.0)).collect();
    erase(&mut h, &short);
    start(&mut h, "8");
    let at = screen(&h, first.x, first.y);
    move_to(&mut h, at);
    shot(&h, "6-plc-over-channel.png");
    click(&mut h, first.x, first.y);
    let at = screen(&h, 110.0, 244.0);
    move_to(&mut h, at);
    shot(&h, "7-plc-to-strip-preview.png");
    click(&mut h, 110.0, 244.0);
    let at = screen(&h, 60.0, 250.0);
    move_to(&mut h, at);
    shot(&h, "8-plc-to-strip.png");
}

/// Eight wires drawn by the command.
fn run_multi(h: &mut H, points: &[[f64; 2]], spacing: f64) -> Value {
    h.state_mut().cad.session.cancel();
    run(h, "multiwire", json!({"points": points, "wires": 8, "spacing": spacing}))
}

// ---------------------------------------------------------------- what is drawn

/// Each wire of a reply as its corners.
fn lines(v: &Value) -> Vec<Vec<Pt>> {
    let at = |p: &Value| Pt::new(p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
    v["wires"].as_array().unwrap().iter().map(|w| w["points"].as_array().unwrap().iter().map(at).collect()).collect()
}

fn legs(w: &[Pt]) -> Vec<(Pt, Pt)> {
    w.windows(2).map(|x| (x[0], x[1])).collect()
}

/// How many times two wires of a set cross or touch.
fn crossings(set: &[Vec<Pt>]) -> usize {
    let meet = |(a, b): (Pt, Pt), (c, d): (Pt, Pt)| {
        let over = |a: f64, b: f64, c: f64, d: f64| a.min(b) <= c.max(d) + 1e-9 && c.min(d) <= a.max(b) + 1e-9;
        over(a.x, b.x, c.x, d.x) && over(a.y, b.y, c.y, d.y)
    };
    let mut n = 0;
    for (i, a) in set.iter().enumerate() {
        for b in &set[i + 1..] {
            n += legs(a).iter().flat_map(|x| legs(b).into_iter().map(|y| (*x, y))).filter(|(x, y)| meet(*x, *y)).count();
        }
    }
    n
}

fn square(set: &[Vec<Pt>]) -> bool {
    set.iter().flat_map(|w| legs(w)).all(|(a, b)| (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9)
}

fn numbers(v: &Value) -> Vec<String> {
    v["wires"].as_array().unwrap().iter().map(|w| w["number"].as_str().unwrap_or("-").to_string()).collect()
}

/// A slot of 16 inputs on its own page and a strip of `n` terminals, `gap` apart, above it: the page, the channels'
/// points in order, and the terminals' lower points.
fn card_and_strip(h: &mut H, n: usize, gap: f64) -> (PageId, Vec<Pt>, Vec<Pt>) {
    let on = new_page(h, "Slot");
    let di = run(h, "place", json!({"symbol": "plcdi", "at": [40.0, 40.0]}))["device"].as_str().unwrap().to_string();
    let page = PageId::parse(run(h, "plcpage", json!({"slot": di}))["page"].as_str().unwrap()).unwrap();
    assert_ne!(on, page);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let mut channels: Vec<Pt> = points(h, page, &di).into_iter().map(|p| p.1).collect();
    channels.sort_by(|a, b| a.x.total_cmp(&b.x));
    let (x, y) = (channels[0].x + 40.0, 245.0);
    let v = run(h, "multiwire", json!({"points": [[x, y - 5.0], [x, y + 20.0]], "wires": n, "spacing": gap}));
    assert_eq!(lines(&v).len(), n);
    run(h, "terminalblocks", json!({"from": [x - 2.0, y], "to": [x + gap * n as f64, y]}));
    let d = doc(h);
    let below: Vec<_> = d.routes_on(page).filter(|r| d.routes()[r].points.iter().all(|p| p.y < y + 1.0)).collect();
    let mut ends: Vec<Pt> = below.iter().map(|r| d.routes()[r].points.iter().copied().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap()).collect();
    ends.sort_by(|a, b| a.x.total_cmp(&b.x));
    erase(h, &below);
    assert_eq!((channels.len(), ends.len()), (16, n));
    (page, channels, ends)
}

/// Sixteen channels to a strip closer together: each on its own terminal in order, square, none crossing, numbered from
/// the first wire on, in one step of undo.
#[test]
fn channels_land_on_the_strip_in_order_in_one_step() {
    let (_t, mut h, _) = demo("multi-plc");
    let (_, channels, terminals) = card_and_strip(&mut h, 16, 5.0);
    let (a, b) = (channels[0], terminals[0]);
    let at = head(&mut h);
    let before = doc(&mut h);
    let v = run(&mut h, "multiwire", json!({"points": [[a.x, a.y], [b.x, b.y]], "wires": 16}));
    assert_eq!(head(&mut h), at + 1, "one change");
    let set = lines(&v);
    let ends: Vec<(Pt, Pt)> = set.iter().map(|w| (w[0], *w.last().unwrap())).collect();
    assert_eq!(ends, channels.iter().copied().zip(terminals.iter().copied()).collect::<Vec<_>>());
    assert!(square(&set), "{set:?}");
    assert_eq!(crossings(&set), 0, "{set:?}");
    let drawn: Vec<u32> = numbers(&v).iter().map(|n| n.parse().unwrap()).collect();
    assert!(drawn.windows(2).all(|w| w[1] == w[0] + 1), "the first wire first: {drawn:?}");
    run(&mut h, "undo", json!({}));
    let after = doc(&mut h);
    assert_eq!((after.routes(), after.wires()), (before.routes(), before.wires()));
    // Drawn one by one along the same lines, they are the same wires with the same numbers.
    let one: Vec<String> = set
        .iter()
        .map(|w| {
            let points: Vec<[f64; 2]> = w.iter().map(|p| [p.x, p.y]).collect();
            let v = run(&mut h, "wire", json!({"points": points}));
            v["number"].as_str().unwrap_or("-").to_string()
        })
        .collect();
    assert_eq!(one, numbers(&v));
}

/// Where the strip is too near for the channels to turn to it, nothing is drawn and it says so.
#[test]
fn a_set_with_no_room_to_turn_is_refused() {
    let (_t, mut h, _) = demo("multi-room");
    let page = new_page(&mut h, "No room");
    let q = run(&mut h, "place", json!({"symbol": "mcb3", "at": [100.0, 180.0]}))["device"].as_str().unwrap().to_string();
    let low = points(&mut h, page, &q).into_iter().map(|p| p.1).min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()).unwrap();
    let at = head(&mut h);
    let to = json!([[low.x, low.y], [low.x + 60.0, low.y]]);
    let no = h.state_mut().cad.run("multiwire", json!({"points": to, "wires": 3})).unwrap_err().to_string();
    assert!(no.contains("no room"), "{no}");
    assert_eq!(head(&mut h), at);
}

/// The incoming set across the top of a page, and three wires teed off it onto a breaker: they take the poles' spacing
/// from the start, so none has a step, and each is on its own phase.
#[test]
fn three_phases_teed_off_the_incoming_set_reach_the_poles_straight() {
    let (_t, mut h, _) = demo("multi-tee");
    let page = new_page(&mut h, "Incoming");
    let q = run(&mut h, "place", json!({"symbol": "mcb3", "at": [100.0, 180.0]}))["device"].as_str().unwrap().to_string();
    let top = points(&mut h, page, &q).iter().map(|p| p.1.y).fold(f64::MIN, f64::max);
    let mut poles: Vec<Pt> = points(&mut h, page, &q).into_iter().map(|p| p.1).filter(|p| p.y == top).collect();
    poles.sort_by(|a, b| a.x.total_cmp(&b.x));
    let incoming = run(&mut h, "multiwire", json!({"points": [[30.0, 250.0], [230.0, 250.0]], "potentials": ["L1", "L2", "L3", "N", "PE"]}));
    let set = lines(&incoming);
    assert_eq!(set.len(), 5);
    assert_eq!(incoming["spacing"], json!(10.0), "the standard's");
    assert!(set.iter().zip(&set[1..]).all(|(a, b)| a[0].y - b[0].y == 10.0 && a[0].x == b[0].x && a[1].x == b[1].x), "level ends: {set:?}");
    let v = run(&mut h, "multiwire", json!({"points": [[poles[0].x, 250.0], [poles[0].x, poles[0].y]], "potentials": ["L1", "L2", "L3"]}));
    for (i, w) in lines(&v).iter().enumerate() {
        assert_eq!(w.as_slice(), [Pt::new(poles[i].x, 250.0 - 10.0 * i as f64), poles[i]], "straight down from its phase");
    }
    let d = doc(&mut h);
    let route = |i: usize| RouteId::parse(incoming["wires"][i]["route"].as_str().unwrap()).unwrap();
    let kept: Vec<Option<String>> = (0..5).map(|i| ecad_electrical::wires::joining::line_potential(&d, route(i))).collect();
    assert_eq!(kept, ["L1", "L2", "L3", "N", "PE"].map(|p| Some(p.to_string())));
    // One phase and neutral, taken from the lines that carry them.
    let two = run(&mut h, "place", json!({"symbol": "mcb2", "at": [160.0, 180.0]}))["device"].as_str().unwrap().to_string();
    let p = points(&mut h, page, &two).into_iter().map(|p| p.1).min_by(|a, b| (-a.y, a.x).partial_cmp(&(-b.y, b.x)).unwrap()).unwrap();
    let v = run(&mut h, "multiwire", json!({"points": [[p.x, 250.0], [p.x, p.y]], "potentials": ["L1", "N"]}));
    let from: Vec<f64> = lines(&v).iter().map(|w| w[0].y).collect();
    assert_eq!(from, [250.0, 220.0], "from L1 and from N");
}

/// A turn like lanes crosses nowhere and keeps its spacing; one with the first wire staying on the left or on top
/// crosses every pair once where the inside of the corner is not its own.
#[test]
fn a_set_turns_like_lanes_or_with_the_first_wire_first() {
    let (_t, mut h, _) = demo("multi-turn");
    new_page(&mut h, "Turns");
    let mut draw = |x: f64, way: f64, turn: &str| {
        let points = json!([[x, 150.0], [x + 60.0, 150.0], [x + 60.0, 150.0 + way]]);
        let v = run(&mut h, "multiwire", json!({"points": points, "wires": 4, "spacing": 5.0, "turn": turn}));
        run(&mut h, "undo", json!({}));
        lines(&v)
    };
    for way in [-70.0, 70.0] {
        // Turning up to the right the first wire is on the inside already: the two turns are one.
        for (turn, crossed) in [("lanes", 0), ("first_stays", if way < 0.0 { 6 } else { 0 })] {
            let set = draw(30.0, way, turn);
            assert_eq!(crossings(&set), crossed, "{turn} {way}");
            assert!(set.iter().zip(&set[1..]).all(|(a, b)| a[0].y - b[0].y == 5.0), "the first on top");
            let last: Vec<f64> = set.iter().map(|w| w.last().unwrap().x).collect();
            assert!(last.windows(2).all(|w| (w[1] - w[0]).abs() == 5.0), "the spacing after the corner: {last:?}");
            if turn == "first_stays" {
                assert!(last.windows(2).all(|w| w[1] > w[0]), "the first on the left");
            }
            assert!(set.iter().all(|w| w.last().unwrap().y == 150.0 + way), "level ends");
        }
    }
}

/// A set goes round a symbol as one: no wire of it runs through the symbol, or along another wire.
#[test]
fn a_set_goes_round_what_is_in_its_way() {
    let (_t, mut h, _) = demo("multi-round");
    let page = new_page(&mut h, "Round");
    run(&mut h, "place", json!({"symbol": "power3", "at": [100.0, 150.0]}));
    let v = run(&mut h, "multiwire", json!({"points": [[100.0, 190.0], [130.0, 110.0]], "wires": 3, "spacing": 5.0}));
    let d = doc(&mut h);
    let shown = ecad_model::connectivity::derive::connection_point_positions(&d, page);
    let (lo, hi) = shown.iter().fold((Pt::new(f64::MAX, f64::MAX), Pt::new(f64::MIN, f64::MIN)), |(lo, hi), (_, _, p)| {
        (Pt::new(lo.x.min(p.x), lo.y.min(p.y)), Pt::new(hi.x.max(p.x), hi.y.max(p.y)))
    });
    let set = lines(&v);
    for (a, b) in set.iter().flat_map(|w| legs(w)) {
        let clear = a.x.max(b.x) <= lo.x || a.x.min(b.x) >= hi.x || a.y.max(b.y) <= lo.y || a.y.min(b.y) >= hi.y;
        assert!(clear, "{a:?} to {b:?} runs through {lo:?} {hi:?}");
    }
    assert!(square(&set));
    assert_eq!(crossings(&set), 0);
}

/// In a project in inches the spacing is typed, drawn and offered in inches; the standard's 10 mm is what it is there.
#[test]
fn an_inch_project_has_its_spacing_in_inches() {
    let (_t, mut h, _) = demo("multi-inch");
    new_page(&mut h, "Inches");
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let before = p.read(&mut t.cad.session, |p, _| p.ledger.document().settings().clone()).unwrap();
    let after = ecad_model::ProjectSettings { length_unit: ecad_model::LengthUnit::Inch, ..before.clone() };
    p.apply_ops(&mut t.cad.session, "settings", vec![ecad_model::Op::SetProjectSettings { before, after }]).unwrap();
    h.run_steps(3);
    let v = run(&mut h, "multiwire", json!({"points": [[1.0, 6.0], [4.0, 6.0]], "wires": 3}));
    let apart = |v: &Value| {
        let set = lines(v);
        set[0][0].y - set[1][0].y
    };
    assert!((apart(&v) - 10.0 / 25.4).abs() < 1e-9, "{}", apart(&v));
    let v = run(&mut h, "multiwire", json!({"points": [[1.0, 4.0], [4.0, 4.0]], "wires": 3, "spacing": 0.5}));
    assert!((apart(&v) - 0.5).abs() < 1e-9);
    // On the line at the top, the box says inches and takes a fraction.
    start(&mut h, "3P L1 L2 L3");
    let of = |h: &H| h.get_by_id("ecad.wireset.spacing").value().unwrap_or_default();
    assert_eq!(of(&h), "0.3937");
    type_spacing(&mut h, "3/8");
    let mm = chosen(&mut h).0.spacing_mm.unwrap();
    assert!((mm - 25.4 * 3.0 / 8.0).abs() < 1e-9, "{mm}");
}

fn type_spacing(h: &mut H, text: &str) {
    let node = h.get_by_id("ecad.wireset.spacing");
    node.focus();
    h.run_steps(2);
    let all = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    h.key_press_modifiers(all, Key::A);
    h.run_steps(1);
    h.event(Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(2);
}

// ---------------------------------------------------------------- the tool

/// By hand: the choices on the line at the top, F for the turn, a double-click's Enter to end, and the choices there
/// again the next time.
#[test]
fn the_tool_draws_what_the_line_at_the_top_says_and_keeps_it() {
    let (_t, mut h, _) = demo("multi-tool");
    let page = new_page(&mut h, "By hand");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    start(&mut h, "3P L1 L2 L3");
    press(&mut h, "ecad.wireset.tick.N");
    let four: std::collections::BTreeSet<Conductor> = [Conductor::L1, Conductor::L2, Conductor::L3, Conductor::N].into();
    assert_eq!(chosen(&mut h).0.conductors(), four);
    // Slid a step of 2.5 mm, then typed.
    type_spacing(&mut h, "10");
    h.get_by_id("ecad.wireset.spacing.slider").focus();
    h.run_steps(2);
    h.key_press(Key::ArrowRight);
    h.run_steps(3);
    assert_eq!(chosen(&mut h).0.spacing_mm, Some(12.5));
    type_spacing(&mut h, "7.5");
    click(&mut h, 60.0, 200.0);
    click(&mut h, 140.0, 200.0);
    let view = screen(&h, 0.0, 0.0);
    key(&mut h, Key::F);
    assert_eq!(screen(&h, 0.0, 0.0), view, "F turns the corner and leaves the view");
    assert_eq!(chosen(&mut h).0.turn, Turn::FirstStays);
    click(&mut h, 140.0, 120.0);
    let before = head(&mut h);
    key(&mut h, Key::Enter);
    assert_eq!(head(&mut h), before + 1);
    let line = h.state().intent_text();
    assert!(line.ends_with("4 wires drawn."), "nothing joined, nothing said of it: {line}");
    assert!(h.query_by_label(ecad_app::shell::intent::SHOW_IT).is_none(), "they are where the pointer is");
    let d = doc(&mut h);
    let set: Vec<Vec<Pt>> = d.routes_on(page).map(|r| d.routes()[&r].points.clone()).collect();
    assert_eq!((set.len(), crossings(&set)), (4, 6));
    let mut tops: Vec<f64> = set.iter().map(|w| w[0].y).collect();
    tops.sort_by(|a, b| b.total_cmp(a));
    assert_eq!(tops, [200.0, 192.5, 185.0, 177.5]);
    // Esc ends it; the next time it starts as it was left.
    key(&mut h, Key::Escape);
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    h.state_mut().cad.session.start("multiwire").unwrap();
    h.run_steps(3);
    let kept = chosen(&mut h).0;
    assert_eq!((kept.conductors(), kept.turn, kept.spacing_mm), (four, Turn::FirstStays, Some(7.5)));
    assert_eq!(h.state().shell.state.wire_set, kept, "the window has it for the next session");
}

/// A click on a wire finishes the set there; Esc takes back one click at a time, then leaves the tool.
#[test]
fn a_set_is_finished_on_a_wire_and_esc_takes_back_one_click() {
    let (_t, mut h, _) = demo("multi-ends");
    let page = new_page(&mut h, "Ends");
    run(&mut h, "multiwire", json!({"points": [[60, 110], [280, 110]], "potentials": ["L1", "L2", "L3"]}));
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    let lines = |h: &mut H| doc(h).routes_on(page).count();
    let asks = |h: &H| h.state().cad.session.prompt_text();
    start(&mut h, "3P L1 L2 L3");
    click(&mut h, 100.0, 200.0);
    click(&mut h, 100.0, 110.0);
    assert_eq!(lines(&mut h), 6, "finished on the wire: {}", asks(&h));
    assert!(asks(&h).contains("Specify first point"), "{}", asks(&h));
    click(&mut h, 200.0, 200.0);
    click(&mut h, 200.0, 160.0);
    for left in ["Specify next point", "Specify first point"] {
        key(&mut h, Key::Escape);
        assert!(asks(&h).contains(left), "{}", asks(&h));
    }
    key(&mut h, Key::Escape);
    assert!(h.state().cad.session.running.is_none(), "the tool is left");
    assert_eq!(lines(&mut h), 6);
}

/// More wires than the device has points: the rest start free beside them, and the tool says so before the click.
#[test]
fn wires_with_no_point_start_free() {
    let (_t, mut h, _) = demo("multi-free");
    let page = new_page(&mut h, "Free");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    let q = run(&mut h, "place", json!({"symbol": "mcb3", "at": [100.0, 180.0]}))["device"].as_str().unwrap().to_string();
    let low = points(&mut h, page, &q).into_iter().map(|p| p.1).min_by(|a, b| (a.y, a.x).partial_cmp(&(b.y, b.x)).unwrap()).unwrap();
    start(&mut h, "3P L1 L2 L3 N PE");
    let at = screen(&h, low.x, low.y);
    move_to(&mut h, at);
    let cursor = h.state().cad.session.cursor;
    let says = h.state().cad.session.says(cursor).unwrap().text;
    assert!(says.contains("2, 4, 6") && says.ends_with("2 wires are free"), "{says}");
    click(&mut h, low.x, low.y);
    click(&mut h, low.x, low.y - 40.0);
    key(&mut h, Key::Enter);
    let line = h.state().intent_text();
    assert!(line.ends_with("5 wires drawn, 3 ends connected."), "{line}");
    let d = doc(&mut h);
    let mut from: Vec<f64> = d.routes_on(page).map(|r| d.routes()[&r].points[0].x).collect();
    from.sort_by(f64::total_cmp);
    assert_eq!(from, [0.0, 5.0, 10.0, 15.0, 20.0].map(|x| low.x + x));
}

// ---------------------------------------------------------------- the card

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(3);
}

/// Takes `words` from the list `id`.
fn pick(h: &mut H, id: &str, words: &str) {
    press(h, id);
    h.get_all_by_label(words).last().unwrap().click();
    h.run_steps(4);
}

fn fill(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).focus();
    h.run_steps(2);
    let all = Modifiers { ctrl: true, command: true, ..Modifiers::NONE };
    h.key_press_modifiers(all, Key::A);
    h.run_steps(1);
    h.event(Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

fn shows(h: &H, id: &str) -> String {
    let n = h.get_by_id(id);
    n.value().or_else(|| n.accesskit_node().label()).unwrap_or_default()
}

/// The card of Multi-wire and of Wire at two sizes of the window, for a person to look at (written only when
/// `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_card() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(eframe::egui::vec2(w, tall));
        h.run_steps(3);
        new_page(&mut h, "Card");
        see(&mut h, if w > 1500.0 { [0.0, 60.0] } else { [-90.0, 60.0] }, [300.0, 240.0]);
        h.state_mut().shell.state.tool_card.spot = ecad_app::shell::tool_card::Spot::TopLeft;
        let shot = |h: &mut H, name: &str| {
            h.run_steps(20);
            drop(crate::canvas::mouse::shot(h, &deltas, &out.join(format!("{name}-{w}.png"))));
        };
        let draw = |h: &mut H| {
            click(h, 180.0, 180.0);
            let at = screen(h, 225.0, 120.0);
            move_to(h, at);
        };
        start(&mut h, "3P L1 L2 L3 PE");
        draw(&mut h);
        shot(&mut h, "1-three-phase");
        if doc(&mut h).settings().wiring.potential("24V-B").is_none() {
            h.state_mut().cad.session.cancel();
            let add = json!([{"name": "24V-B", "kind": "dc_plus"}]);
            run(&mut h, "multiwire", json!({"points": [[200, 80], [280, 80]], "potentials": ["24V-B", "0V"], "add_potentials": add}));
        }
        start(&mut h, "DC + 0 -");
        draw(&mut h);
        shot(&mut h, "2-dc-several-fit");
        pick(&mut h, "ecad.wire.card.potential.+", "24V-B");
        pick(&mut h, "ecad.wire.card.potential.-", "Add a new one…");
        fill(&mut h, "ecad.wire.card.colour", "RD");
        draw(&mut h);
        shot(&mut h, "3-dc-by-hand-and-a-new-one");
        start(&mut h, "8");
        draw(&mut h);
        shot(&mut h, "4-control");
        h.state_mut().cad.session.cancel();
        h.state_mut().cad.session.start("wire").unwrap();
        h.run_steps(3);
        pick(&mut h, "ecad.wire.card.potential", "L1");
        draw(&mut h);
        shot(&mut h, "5-wire");
        h.state_mut().cad.session.cancel();
        h.state_mut().cad.session.cancel();
    }
}

/// The potentials of the lines on `page`, from the top down.
fn on_page(h: &mut H, page: PageId) -> Vec<Option<String>> {
    let d = doc(h);
    let mut lines: Vec<(f64, RouteId)> = d.routes_on(page).map(|r| (d.routes()[&r].points[0].y, r)).collect();
    lines.sort_by(|a, b| b.0.total_cmp(&a.0));
    lines.into_iter().map(|(_, r)| ecad_electrical::wires::joining::line_potential(&d, r)).collect()
}

/// The wires `d` has that `before` had not.
fn new_wires(d: &ecad_model::Document, before: &ecad_model::Document) -> Vec<ecad_model::WireId> {
    d.wires().keys().filter(|w| !before.wires().contains_key(*w)).copied().collect()
}

/// The colours the tool draws under the pointer now, each once, as `RRGGBB`.
fn seen(h: &H) -> std::collections::BTreeSet<String> {
    use ecad_canvas::doc::{EntityKind, color::Color};
    let s = &h.state().cad.session;
    let colour = |e: ecad_canvas::doc::Entity| match (e.kind, e.common.color) {
        (EntityKind::Line(_), Color::True(c)) => Some(format!("{c:?}")),
        _ => None,
    };
    s.preview(s.cursor).into_iter().filter_map(colour).collect()
}

/// The demo has four phases (L beside L1, L2 and L3), so the card asks for the first and fills in the next two in their order;
/// the neutral and the earth are the only ones of their kind. What is drawn has them.
#[test]
fn the_card_fills_in_what_fits_and_asks_where_several_do() {
    let (_t, mut h, _) = demo("multi-card");
    let page = new_page(&mut h, "Card");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    start(&mut h, "3P L1 L2 L3 PE");
    choose(&mut h, |_, given| given.picks.clear());
    h.run_steps(3);
    let of = |h: &H, c: &str| shows(h, &format!("ecad.wire.card.potential.{c}"));
    assert!(of(&h, "L1").contains("Pick one"), "{}", of(&h, "L1"));
    assert_eq!(of(&h, "PE"), "PE");
    pick(&mut h, "ecad.wire.card.potential.L1", "L1");
    assert_eq!(["L1", "L2", "L3", "PE"].map(|c| of(&h, c)), ["L1", "L2", "L3", "PE"]);
    assert_eq!(shows(&h, "ecad.wire.card.brings.L1"), "BN 2.5 mm²");
    click(&mut h, 60.0, 200.0);
    let at = screen(&h, 140.0, 200.0);
    move_to(&mut h, at);
    assert!(seen(&h).len() >= 4, "each in its own colour: {:?}", seen(&h));
    click(&mut h, 140.0, 200.0);
    let before = head(&mut h);
    key(&mut h, Key::Enter);
    assert_eq!(head(&mut h), before + 1);
    assert_eq!(on_page(&mut h, page), ["L1", "L2", "L3", "PE"].map(|p| Some(p.to_string())));
}

/// A colour typed on the card is on the wires under the pointer at once, and by hand on those drawn; the potential's comes
/// back when the box is emptied.
#[test]
fn what_is_changed_on_the_card_shows_at_once_and_is_by_hand() {
    let (_t, mut h, _) = demo("multi-hand");
    new_page(&mut h, "By hand");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    for (x, y) in [(60.0, 200.0), (60.0, 190.0), (160.0, 200.0), (160.0, 190.0)] {
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": [x, y], "tag": format!("X{}", x as u32)}));
    }
    start(&mut h, "DC + 0");
    click(&mut h, 90.0, 150.0);
    let at = screen(&h, 140.0, 150.0);
    move_to(&mut h, at);
    let blue = seen(&h);
    assert_eq!(blue.len(), 1, "both are blue: {blue:?}");
    fill(&mut h, "ecad.wire.card.colour", "RD");
    let red = seen(&h);
    assert!(red.len() == 1 && red != blue, "{red:?}");
    fill(&mut h, "ecad.wire.card.colour", "tartan");
    assert!(h.query_by_id("ecad.wire.card.wrong").is_some());
    fill(&mut h, "ecad.wire.card.colour", "");
    assert_eq!(seen(&h), blue);
    fill(&mut h, "ecad.wire.card.colour", "RD");
    fill(&mut h, "ecad.wire.card.size", "1.5");
    h.state_mut().cad.session.cancel();
    h.state_mut().cad.session.cancel();
    let v = run(&mut h, "multiwire", json!({"points": [[60, 200], [160, 200]], "potentials": ["24V", "0V"]}));
    let d = doc(&mut h);
    let id = |v: &Value| ecad_model::WireId::parse(v.as_str().unwrap()).unwrap();
    let w = &d.wires()[&id(&v["wires"][0]["wire"])];
    assert_eq!((w.colours.as_ref(), w.size), (None, None), "an agent's command never reads the card");
    run(&mut h, "undo", json!({}));
    h.state_mut().cad.session.start("multiwire").unwrap();
    h.run_steps(4);
    let before = doc(&mut h);
    click(&mut h, 60.0, 200.0);
    click(&mut h, 160.0, 200.0);
    let d = doc(&mut h);
    let drawn = new_wires(&d, &before);
    assert_eq!(drawn.len(), 2);
    for w in drawn {
        let w = &d.wires()[&w];
        let given = (w.colours.as_ref().map(ToString::to_string), w.size.map(|s| s.to_string()), w.wire_type.clone());
        assert_eq!(given, (Some("RD".into()), Some("1.5".into()), None));
    }
}

/// The demo has no DC −: its line says so, and a new one typed there is added with the wires, in their one step.
#[test]
fn a_potential_added_on_the_card_goes_with_its_wires() {
    let (_t, mut h, _) = demo("multi-add");
    let page = new_page(&mut h, "Add");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    start(&mut h, "DC + 0 -");
    let line = "ecad.wire.card.potential.-";
    assert_eq!(shows(&h, line), "None in project");
    pick(&mut h, line, "Add a new one…");
    fill(&mut h, "ecad.wire.card.new.-", "-15V");
    assert!(doc(&mut h).settings().wiring.potential("-15V").is_none(), "nothing is added before the wires are");
    let was = head(&mut h);
    click(&mut h, 60.0, 200.0);
    click(&mut h, 140.0, 200.0);
    key(&mut h, Key::Enter);
    assert_eq!(head(&mut h), was + 1, "one step");
    assert_eq!(on_page(&mut h, page), ["24V", "0V", "-15V"].map(|p| Some(p.to_string())));
    let kind = doc(&mut h).settings().wiring.potential("-15V").unwrap().kind;
    assert_eq!(kind, Some(ecad_model::connectivity::wiring::PotentialKind::DcMinus));
    assert_eq!(shows(&h, line), "-15V", "one of the project's now");
    run(&mut h, "undo", json!({}));
    assert!(doc(&mut h).settings().wiring.potential("-15V").is_none());
    assert_eq!(on_page(&mut h, page).len(), 0);
}

/// Wire has the same lines: a potential, and a colour by hand; Auto leaves the potential to the net.
#[test]
fn wire_has_the_potential_and_the_type_in_its_card() {
    let (_t, mut h, _) = demo("wire-card");
    let page = new_page(&mut h, "Wire");
    see(&mut h, [30.0, 60.0], [300.0, 240.0]);
    for (x, y) in [(60.0, 200.0), (160.0, 200.0)] {
        run(&mut h, "place", json!({"symbol": "terminal_block", "at": [x, y], "tag": format!("X{}", x as u32)}));
    }
    h.state_mut().cad.session.start("wire").unwrap();
    h.run_steps(4);
    assert_eq!(shows(&h, "ecad.wire.card.potential"), "Auto");
    pick(&mut h, "ecad.wire.card.potential", "24V");
    assert_eq!(shows(&h, "ecad.wire.card.brings"), "BU 0.5 mm²");
    pick(&mut h, "ecad.wire.card.type", "Panel wire");
    fill(&mut h, "ecad.wire.card.colour", "WH");
    let before = doc(&mut h);
    click(&mut h, 60.0, 200.0);
    click(&mut h, 160.0, 200.0);
    let d = doc(&mut h);
    let route = d.routes_on(page).next().unwrap();
    assert_eq!(ecad_electrical::wires::joining::line_potential(&d, route).as_deref(), Some("24V"));
    let w = &d.wires()[&new_wires(&d, &before)[0]];
    let given = (w.wire_type.as_ref().map(ecad_model::StyleRef::text), w.colours.as_ref().map(ToString::to_string), w.size);
    assert_eq!(given, (Some("panel".into()), Some("WH".into()), None));
    pick(&mut h, "ecad.wire.card.potential", "Add a new one…");
    // The first letters are a potential the project has: the box stays until the name is typed.
    fill(&mut h, "ecad.wire.card.new", "24V-B");
    assert_eq!(shows(&h, "ecad.wire.card.new"), "24V-B");
    pick(&mut h, "ecad.wire.card.potential", "Auto");
    assert_eq!(shows(&h, "ecad.wire.card.potential"), "Auto");
}

/// Found by the words people use for it, and in the Wire group.
#[test]
fn it_is_found_by_its_words() {
    for words in ["multiple wires", "bus", "three phase", "parallel", "multi-wire"] {
        assert!(search(words, 20).iter().any(|a| a.id == "wire.multi"), "{words}");
    }
    assert_eq!(find("wire.multi").unwrap().command, "multiwire");
}
