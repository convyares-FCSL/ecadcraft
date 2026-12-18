//! A card drawn as a pack draws it, on the demo (docs/user/plc.md, "Channels"): cells placed one by one or as spares
//! at a pitch wider than a cell share one frame with one top edge and one divider between two cells; a body placed
//! after the cells, near their line, sits in that frame; a thermocouple card numbers its pins for the count it is made
//! with.

use ecad_electrical::references::devices::table::Shape;
use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(2);
    r
}

fn id(v: &Value, key: &str) -> u128 {
    let s = v[key].as_str().unwrap();
    u128::from_str_radix(s.rsplit('-').next().unwrap_or(s), 16).unwrap()
}

fn new_page(h: &mut H) -> PageId {
    let page = PageId(id(&run(h, "newpage", json!({"title": "PLC"})), "page"));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    page
}

/// The frame's straight lines of card `c` on `page`: (horizontal at the top, vertical from the top), and the frame's
/// ends. No cell's symbol draws a line along that top edge: the edge is the frame's, one weight end to end.
fn edge_and_dividers(h: &mut H, c: DeviceId, page: PageId) -> (Vec<(f64, f64)>, Vec<f64>, (f64, f64)) {
    let d = doc(h);
    let runs = ecad_electrical::plc::draw::runs_of_card(&d, c, page);
    assert_eq!(runs.len(), 1, "one frame");
    let top = runs[0].top;
    let reps: Vec<_> = d.representations_of(ecad_model::Subject::Device(c)).map(|(r, _)| r).collect();
    for (_, r) in d.representations_of(ecad_model::Subject::Device(c)) {
        let (Some(s), Some((_, pl))) = (ecad_electrical::devices::tags::rep_starter(&d, r), ecad_electrical::devices::tags::rep_definition(&d, r))
        else {
            continue;
        };
        if ecad_electrical::plc::channels::cell_type(s).is_none() {
            continue;
        }
        for g in &s.definition().unwrap().graphics {
            if let ecad_model::Primitive::Line { a, b } = g {
                let (a, b) = (pl.apply(*a), pl.apply(*b));
                assert!(!((a.y - top).abs() < 1e-6 && (b.y - top).abs() < 1e-6), "a cell draws its own piece of the top edge: {a:?}–{b:?}");
            }
        }
    }
    let (mut edge, mut dividers) = (Vec::new(), Vec::new());
    for part in ecad_engine::plc::draw::card::parts_on_page(&d, page).into_iter().filter(|p| reps.contains(&p.rep)) {
        if let Shape::Line(a, b) = part.shape {
            if (a.y - top).abs() < 1e-6 && (b.y - top).abs() < 1e-6 {
                edge.push((a.x.min(b.x), a.x.max(b.x)));
            } else if (a.x - b.x).abs() < 1e-6 && ((a.y - top).abs() < 1e-6 || (b.y - top).abs() < 1e-6) {
                dividers.push(a.x);
            }
        }
    }
    (edge, dividers, (runs[0].left, runs[0].right))
}

/// Whether the top edge's lines cover x from `a` to `b`.
fn covers(edge: &[(f64, f64)], a: f64, b: f64) -> bool {
    let mut x = a;
    let mut lines = edge.to_vec();
    lines.sort_by(|p, q| p.0.total_cmp(&q.0));
    for (l, r) in lines {
        if l <= x + 1e-6 && r > x {
            x = r;
        }
    }
    x >= b - 1e-6
}

#[test]
fn cells_at_a_wider_pitch_share_one_edge_and_one_divider_between_two() {
    let (_tmp, mut h, _) = demo("plc-pitch");
    let page = new_page(&mut h);
    // Three AI cells placed one by one, 50 mm apart (a cell is 40 wide), then the last channel as a spare.
    let card = DeviceId(id(&run(&mut h, "place", json!({"symbol": "chai", "at": [60, 150]})), "device"));
    for (ch, x) in [(1, 110), (2, 160)] {
        run(&mut h, "place", json!({"symbol": "chai", "at": [x, 150], "device": card.hex(), "channel": ch}));
    }
    let narrow = h.state_mut().cad.run("plcchannels", json!({"card": card.hex(), "rest": true, "pitch": 30}));
    assert!(narrow.is_err_and(|e| e.to_string().contains("40")), "a pitch narrower than the cell is refused, naming its width");
    run(&mut h, "plcchannels", json!({"card": card.hex(), "rest": true}));
    let d = doc(&mut h);
    let mut xs: Vec<f64> = d
        .representations_of(ecad_model::Subject::Device(card))
        .filter_map(|(_, r)| ecad_electrical::devices::tags::rep_definition(&d, r))
        .map(|(_, pl)| pl.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.windows(2).all(|w| (w[1] - w[0] - 50.0).abs() < 1e-6), "the spare keeps the cells' pitch: {xs:?}");
    let (edge, dividers, (l, r)) = edge_and_dividers(&mut h, card, page);
    assert!(covers(&edge, l, r), "one unbroken top edge from end to end: {edge:?}");
    for w in xs.windows(2) {
        let between = dividers.iter().filter(|x| **x > w[0] + 20.0 - 1e-6 && **x < w[1] - 20.0 + 1e-6).count();
        assert_eq!(between, 1, "one divider between cells at {} and {}: {dividers:?}", w[0], w[1]);
    }
}

#[test]
fn a_body_placed_after_the_cells_near_their_line_sits_in_the_cards_frame() {
    let (_tmp, mut h, _) = demo("plc-body-after");
    let page = new_page(&mut h);
    // Wires running down from the cells, so the cells are turned 180°.
    for x in [100, 120, 140, 160] {
        run(&mut h, "wire", json!({"points": [[x, 240], [x, 120]]}));
    }
    let card = DeviceId(id(&run(&mut h, "plcchannels", json!({"type": "DQ", "from": [90, 230], "to": [170, 230]})), "card"));
    // The body turned and mirrored as the pack's, its points 2 mm off the cells' line.
    run(&mut h, "place", json!({"symbol": "plcdq", "device": card.hex(), "at": [190, 257], "rotation": 180, "mirror": true}));
    let d = doc(&mut h);
    let runs = ecad_electrical::plc::draw::runs_of_card(&d, card, page);
    assert_eq!(runs.len(), 1, "the body joins the cells' frame, no second one beside it");
    assert!(runs[0].spans.iter().any(|s| !s.2), "the body is a piece of that frame: {:?}", runs[0].spans);
    let (edge, _, (l, r)) = edge_and_dividers(&mut h, card, page);
    assert!(covers(&edge, l, r), "one unbroken top edge over the cells and the body: {edge:?}");
}

#[test]
fn a_thermocouple_card_numbers_its_pins_for_the_count_it_is_made_with() {
    let (_tmp, mut h, _) = demo("plc-tc-count");
    new_page(&mut h);
    let pins = |r: &Value| r["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // Made from its first cell with 8 channels.
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [40, 150], "channels": 8}));
    assert_eq!(pins(&r), ["1", "9"], "channel 0 of 8: {r}");
    let card = r["device"].as_str().unwrap().to_string();
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [70, 150], "device": card, "channel": 1}));
    assert_eq!(pins(&r), ["2", "10"]);
    let refused = h.state_mut().cad.run("place", json!({"symbol": "chtc", "at": [100, 150], "device": card, "channels": 4}));
    assert!(refused.is_err(), "a card that exists keeps its count");
    // Added on no page as an RTD card whose channels carry thermocouples, then drawn with chtc cells.
    let r = run(&mut h, "plcadd", json!({"symbol": "plcrtd", "rack": null, "signal": "thermocouple", "channels": 8}));
    let card = r["device"].as_str().unwrap().to_string();
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [40, 100], "device": card}));
    assert_eq!(pins(&r), ["1", "9"], "{r}");
    let wrong = h.state_mut().cad.run("plcadd", json!({"symbol": "plcdi", "rack": null, "signal": "thermocouple"}));
    assert!(wrong.is_err(), "a DI card's channels carry no thermocouples");
}

#[test]
fn a_cards_own_address_style_overrides_its_racks_and_reads_back() {
    let (_tmp, mut h, _) = demo("plc-card-style");
    new_page(&mut h);
    let rack = run(&mut h, "plcadd", json!({"symbol": "plccpu"}))["device"].as_str().unwrap().to_string();
    let one = run(&mut h, "plcadd", json!({"symbol": "plcai", "rack": rack, "slot": 4}))["device"].as_str().unwrap().to_string();
    let two = run(&mut h, "plcadd", json!({"symbol": "plcai", "rack": rack, "slot": 5}))["device"].as_str().unwrap().to_string();
    run(&mut h, "plcaddress", json!({"rack": rack, "style": "none"}));
    run(&mut h, "plcaddress", json!({"card": two, "style": "slot"}));
    let addresses = |h: &mut H, card: &str| -> Vec<Option<String>> {
        let r = run(h, "iolist", json!({"card": card}));
        r["rows"].as_array().unwrap().iter().map(|x| x["address"].as_str().map(str::to_string)).collect()
    };
    assert!(addresses(&mut h, &one).iter().all(Option::is_none), "the rack's none");
    assert!(addresses(&mut h, &two).iter().all(Option::is_some), "the card's own style prints its addresses");
    // Null follows the rack's again.
    run(&mut h, "plcaddress", json!({"card": two, "style": null}));
    assert!(addresses(&mut h, &two).iter().all(Option::is_none));
}
