//! A slot drawn as a pack draws it, on the demo (docs/user/plc.md, "Channels"): cells placed one by one or as spares
//! at a pitch wider than a cell share one frame with one top edge and one divider between two cells; a body placed
//! after the cells, near their line, sits in that frame; a thermocouple slot numbers its pins for the count it is made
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

/// The frame's straight lines of slot `c` on `page`: (horizontal at the top, vertical from the top), and the frame's
/// ends. A cell's own share of the top edge lies under the frame's line, so the edge prints in one weight end to end.
fn edge_and_dividers(h: &mut H, c: DeviceId, page: PageId) -> (Vec<(f64, f64)>, Vec<f64>, (f64, f64)) {
    let d = doc(h);
    let runs = ecad_electrical::plc::draw::runs_of_slot(&d, c, page);
    assert_eq!(runs.len(), 1, "one frame");
    let top = runs[0].top;
    let reps: Vec<_> = d.representations_of(ecad_model::Subject::Device(c)).map(|(r, _)| r).collect();
    let mut shares = Vec::new();
    for (_, r) in d.representations_of(ecad_model::Subject::Device(c)) {
        let (Some(s), Some((_, pl))) = (ecad_electrical::devices::tags::rep_starter(&d, r), ecad_electrical::devices::tags::rep_definition(&d, r))
        else {
            continue;
        };
        if ecad_electrical::plc::channels::cell_type(s).is_none() {
            continue;
        }
        for g in &s.definition().unwrap().graphics {
            if let ecad_model::Primitive::Line { a, b } = &g.shape {
                let (a, b) = (pl.apply(*a), pl.apply(*b));
                if (a.y - top).abs() < 1e-6 && (b.y - top).abs() < 1e-6 {
                    shares.push((a.x.min(b.x), a.x.max(b.x)));
                }
            }
        }
    }
    let (mut edge, mut dividers) = (Vec::new(), Vec::new());
    for part in ecad_engine::plc::draw::slot::parts_on_page(&d, page).into_iter().filter(|p| reps.contains(&p.rep)) {
        if let Shape::Line(a, b) = part.shape {
            if (a.y - top).abs() < 1e-6 && (b.y - top).abs() < 1e-6 {
                edge.push((a.x.min(b.x), a.x.max(b.x)));
            } else if (a.x - b.x).abs() < 1e-6 && ((a.y - top).abs() < 1e-6 || (b.y - top).abs() < 1e-6) {
                dividers.push(a.x);
            }
        }
    }
    for (l, r) in shares {
        assert!(covers(&edge, l, r), "a cell's share of the top edge, {l} to {r}, is not under the frame's: {edge:?}");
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
    // Three AI cells placed one by one, 90 mm apart (a cell is 80 wide), then the last channel as a spare.
    let slot = DeviceId(id(&run(&mut h, "place", json!({"symbol": "chai", "at": [60, 150]})), "device"));
    for (ch, x) in [(1, 150), (2, 240)] {
        run(&mut h, "place", json!({"symbol": "chai", "at": [x, 150], "device": slot.hex(), "channel": ch}));
    }
    let narrow = h.state_mut().cad.run("plcchannels", json!({"slot": slot.hex(), "rest": true, "pitch": 70}));
    assert!(narrow.is_err_and(|e| e.to_string().contains("80")), "a pitch narrower than the cell is refused, naming its width");
    run(&mut h, "plcchannels", json!({"slot": slot.hex(), "rest": true}));
    let d = doc(&mut h);
    let mut xs: Vec<f64> = d
        .representations_of(ecad_model::Subject::Device(slot))
        .filter_map(|(_, r)| ecad_electrical::devices::tags::rep_definition(&d, r))
        .map(|(_, pl)| pl.origin.x)
        .collect();
    xs.sort_by(f64::total_cmp);
    assert!(xs.windows(2).all(|w| (w[1] - w[0] - 90.0).abs() < 1e-6), "the spare keeps the cells' pitch: {xs:?}");
    let (edge, dividers, (l, r)) = edge_and_dividers(&mut h, slot, page);
    assert!(covers(&edge, l, r), "one unbroken top edge from end to end: {edge:?}");
    for w in xs.windows(2) {
        let between = dividers.iter().filter(|x| **x > w[0] + 40.0 - 1e-6 && **x < w[1] - 40.0 + 1e-6).count();
        assert_eq!(between, 1, "one divider between cells at {} and {}: {dividers:?}", w[0], w[1]);
    }
}

#[test]
fn a_body_placed_after_the_cells_near_their_line_sits_in_the_slots_frame() {
    let (_tmp, mut h, _) = demo("plc-body-after");
    let page = new_page(&mut h);
    // Wires running down from the cells, so the cells are turned 180°.
    for x in [100, 120, 140, 160] {
        run(&mut h, "wire", json!({"points": [[x, 240], [x, 120]]}));
    }
    let slot = DeviceId(id(&run(&mut h, "plcchannels", json!({"plc_type": "DQ", "from": [90, 230], "to": [170, 230]})), "slot"));
    // The body turned and mirrored as the pack's, its points 2 mm off the cells' line.
    run(&mut h, "place", json!({"symbol": "plcdq", "device": slot.hex(), "at": [190, 257], "rotation": 180, "mirror": true}));
    let d = doc(&mut h);
    let runs = ecad_electrical::plc::draw::runs_of_slot(&d, slot, page);
    assert_eq!(runs.len(), 1, "the body joins the cells' frame, no second one beside it");
    assert!(runs[0].spans.iter().any(|s| !s.2), "the body is a piece of that frame: {:?}", runs[0].spans);
    let (edge, _, (l, r)) = edge_and_dividers(&mut h, slot, page);
    assert!(covers(&edge, l, r), "one unbroken top edge over the cells and the body: {edge:?}");
}

#[test]
fn a_thermocouple_slot_numbers_its_pins_for_the_count_it_is_made_with() {
    let (_tmp, mut h, _) = demo("plc-tc-count");
    new_page(&mut h);
    let pins = |r: &Value| r["connection_points"].as_array().unwrap().iter().map(|t| t["label"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    // Made from its first cell with 8 channels.
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [40, 150], "channels": 8}));
    assert_eq!(pins(&r), ["1", "9"], "channel 0 of 8: {r}");
    let slot = r["device"].as_str().unwrap().to_string();
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [70, 150], "device": slot, "channel": 1}));
    assert_eq!(pins(&r), ["2", "10"]);
    let refused = h.state_mut().cad.run("place", json!({"symbol": "chtc", "at": [100, 150], "device": slot, "channels": 4}));
    assert!(refused.is_err(), "a slot that exists keeps its count");
    // Added on no page as an AI slot whose channels carry thermocouples, then drawn with chtc cells.
    let r = run(&mut h, "plcadd", json!({"plc_type": "AI", "node": null, "signal": "Thermocouple K", "channels": 8}));
    let slot = r["device"].as_str().unwrap().to_string();
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [40, 100], "device": slot}));
    assert_eq!(pins(&r), ["1", "9"], "{r}");
    let wrong = h.state_mut().cad.run("plcadd", json!({"symbol": "plcdi", "node": null, "signal": "Thermocouple K"}));
    assert!(wrong.is_err(), "a DI slot's channels carry no thermocouples");
}

#[test]
fn a_slots_own_address_style_overrides_its_nodes_and_reads_back() {
    let (_tmp, mut h, _) = demo("plc-slot-style");
    new_page(&mut h);
    let node = run(&mut h, "plcadd", json!({"symbol": "plccpu"}))["node"].as_str().unwrap().to_string();
    let one = run(&mut h, "plcadd", json!({"symbol": "plcai", "node": node, "slot_number": 4}))["device"].as_str().unwrap().to_string();
    let two = run(&mut h, "plcadd", json!({"symbol": "plcai", "node": node, "slot_number": 5}))["device"].as_str().unwrap().to_string();
    run(&mut h, "plcaddress", json!({"node": node, "style": "none"}));
    run(&mut h, "plcaddress", json!({"slot": two, "style": "slot"}));
    let addresses = |h: &mut H, slot: &str| -> Vec<Option<String>> {
        let r = run(h, "iolist", json!({"slot": slot}));
        r["rows"].as_array().unwrap().iter().map(|x| x["address"].as_str().map(str::to_string)).collect()
    };
    assert!(addresses(&mut h, &one).iter().all(Option::is_none), "the node's none");
    assert!(addresses(&mut h, &two).iter().all(Option::is_some), "the slot's own style prints its addresses");
    // Null follows the node's again.
    run(&mut h, "plcaddress", json!({"slot": two, "style": null}));
    assert!(addresses(&mut h, &two).iter().all(Option::is_none));
}

/// Every channel pin of slot `slot`, by channel and in its cell's order.
fn pins_of(h: &mut H, slot: &str) -> Vec<Vec<String>> {
    let c = DeviceId(u128::from_str_radix(slot.rsplit('-').next().unwrap(), 16).unwrap());
    ecad_electrical::plc::channels::points(&doc(h), c).into_values().map(|v| v.into_iter().map(|(_, _, pin)| pin).collect()).collect()
}

/// A slot made by its first cell, with no count given, and grown to 8 channels numbers its pins as one made with 8,
/// whichever cell comes first.
#[test]
fn a_slot_grown_to_eight_channels_is_numbered_as_one_made_with_eight() {
    let (_tmp, mut h, _) = demo("plc-grown");
    new_page(&mut h);
    let mut y = 270;
    for cell in ["chtc", "chrtd", "chai"] {
        let r = run(&mut h, "place", json!({"symbol": cell, "at": [30, y], "channels": 8}));
        let made = r["device"].as_str().unwrap().to_string();
        // Those that do not fit beside the first go on on the next page.
        while run(&mut h, "plcchannels", json!({"slot": made, "rest": true}))["left"].is_array() {
            new_page(&mut h);
        }
        let want = pins_of(&mut h, &made);
        assert_eq!(want.len(), 8);
        for order in [[0, 1, 2, 3, 4, 5, 6, 7], [7, 0, 1, 2, 3, 4, 5, 6], [4, 2, 6, 0, 7, 1, 5, 3]] {
            y -= 40;
            let r = run(&mut h, "place", json!({"symbol": cell, "at": [30, y], "channel": order[0]}));
            let slot = r["device"].as_str().unwrap().to_string();
            for (k, i) in order.iter().enumerate().skip(1) {
                run(&mut h, "place", json!({"symbol": cell, "at": [30 + 45 * k, y], "device": slot, "channel": i}));
            }
            assert_eq!(pins_of(&mut h, &slot), want, "{cell} placed in order {order:?}");
        }
        y = 270;
        new_page(&mut h);
    }
}

/// The count raised in Properties moves the pins the slot gave itself, never one typed by hand, in one step.
#[test]
fn raising_a_slots_count_renumbers_its_pins_but_not_one_typed() {
    let (_tmp, mut h, _) = demo("plc-raised");
    new_page(&mut h);
    let r = run(&mut h, "place", json!({"symbol": "chtc", "at": [40, 150]}));
    let slot = r["device"].as_str().unwrap().to_string();
    let tag = r["tag"].clone();
    run(&mut h, "plcchannels", json!({"slot": slot, "rest": true}));
    run(&mut h, "plcchannel", json!({"slot": slot, "channel": 1, "pins": {"-": "16"}}));
    let before = pins_of(&mut h, &slot);
    let n = crate::pages::project_panel::head(&mut h);
    run(&mut h, "setprop", json!({"device": slot, "key": "plc.channels", "value": "8"}));
    assert_eq!(crate::pages::project_panel::head(&mut h), n + 1, "one step");
    let after = pins_of(&mut h, &slot);
    assert_eq!(after[0], ["1", "9"]);
    assert_eq!(after[1], ["2", "16"], "the typed pin stays");
    assert_eq!(after[3], ["4", "12"]);
    // Channel 7's own pin 16 is taken by hand, so it takes the next free one: no pin is given twice.
    run(&mut h, "plcchannels", json!({"slot": slot, "rest": true}));
    let all: Vec<String> = pins_of(&mut h, &slot).into_iter().flatten().collect();
    assert_eq!(all.iter().collect::<std::collections::BTreeSet<_>>().len(), 16, "{all:?}");
    let d = doc(&mut h);
    let c = DeviceId(u128::from_str_radix(slot.rsplit('-').next().unwrap(), 16).unwrap());
    assert_eq!(json!(ecad_electrical::devices::tags::tag_words(&d, c)), tag, "the tag stays");
    run(&mut h, "u", json!({}));
    run(&mut h, "u", json!({}));
    assert_eq!(pins_of(&mut h, &slot), before, "undone in one step each");
}

/// A line across wires numbers the cells it draws once, for the slot as it ends: a new analogue slot as one of its
/// project's count, and a slot taken beyond its count with its wired cells renumbered, their wires kept.
#[test]
fn a_fence_numbers_a_new_slot_and_a_grown_one_for_the_slot_as_it_ends() {
    let (_tmp, mut h, _) = demo("plc-fence");
    new_page(&mut h);
    for k in 0..6 {
        run(&mut h, "wire", json!({"points": [[40 + 80 * k, 60], [40 + 80 * k, 20]]}));
    }
    let r = run(&mut h, "plcchannels", json!({"plc_type": "AI", "from": [30, 40], "to": [365, 40]}));
    let slot = r["slot"].as_str().unwrap().to_string();
    let c = DeviceId(id(&r, "slot"));
    let wired = |h: &mut H| {
        let d = doc(h);
        ecad_electrical::plc::channels::points(&d, c)
            .into_values()
            .flatten()
            .filter(|(_, t, _)| d.routes().values().any(|r| r.points_landed().any(|x| x == *t)))
            .count()
    };
    let ends = wired(&mut h);
    let count = ecad_electrical::plc::node::channel_count(&doc(&mut h), c);
    let pins = pins_of(&mut h, &slot);
    assert_eq!((pins.len(), ends), (5, 5));
    let second = |n: u32, i: usize| (n + u32::try_from(i).unwrap() + 1).to_string();
    let n = count.max(5);
    assert!(pins.iter().enumerate().all(|(i, p)| p[1] == second(n, i)), "{pins:?}");
    run(&mut h, "plcchannels", json!({"slot": slot, "first": n + 1, "from": [430, 40], "to": [450, 40]}));
    let pins = pins_of(&mut h, &slot);
    let grown = n + 1 - ecad_electrical::plc::channels::first_number(&doc(&mut h), c) + 1;
    assert!(pins.iter().take(5).enumerate().all(|(i, p)| p[1] == second(grown, i)), "{pins:?}");
    assert_eq!(wired(&mut h), ends + 1, "the drawn cells keep their wires");
}
