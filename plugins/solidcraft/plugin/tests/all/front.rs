//! A cabinet that stands any way round or lies: with the design's Front and Top set as it looks, everything is as in one that looks to SolidCraft's own
//! front; and how the two are read without a trace.

use ecad_solidcraft_plugin::facing::{Rotation, after, back, turned};
use ecad_solidcraft_plugin::{Host, execute};
use serde_json::{Value, json};

use crate::common::{door_device, plate_device, sealed, with_devices};
use crate::entries::{Stand, press};
use crate::export::{Cabinet, cabinet, device, on_walls};
use crate::put_on_rail::{face, rail_at, two_rails};

/// The quarter turns about the upright, on its back, on its face, and on its side: each as the columns of a turn.
const WAYS: [Rotation; 6] = [
    [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
    [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, -1.0], [0.0, 1.0, 0.0]],
    [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0], [0.0, -1.0, 0.0]],
    [[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [1.0, 0.0, 0.0]],
];

/// What Set as Front and Set as Top leave in the design of a cabinet turned by `by`.
fn front(by: &Rotation) -> Value {
    json!({"front": turned(by, [0.0, -1.0, 0.0]), "top": turned(by, [0.0, 0.0, 1.0])})
}

fn run(h: &mut dyn Host, entry: &str, params: Value) -> Value {
    serde_json::from_str(&execute(h, entry, &params.to_string()).unwrap_or_else(|e| panic!("{entry}: {e}"))).unwrap()
}

/// `h` with the whole cabinet turned by `by`, and its Front and Top set.
fn stood(mut h: Stand, by: &Rotation) -> Stand {
    h.turn(*by);
    h.front = front(by);
    h
}

/// The bodies and the tags of `h`, which was turned by `by`, as they would stand had it not been.
fn as_unturned(h: &Stand, by: &Rotation) -> (Value, Value) {
    let mut h = h.clone();
    h.turn(back(by));
    let near = |v: f64| (v * 1e6).round() / 1e6 + 0.0;
    let bodies: Vec<Value> = h.bodies.iter().map(|(n, (lo, hi))| json!([n, lo.map(near), hi.map(near)])).collect();
    let notes = h.notes.values().map(|n| {
        let at: [f64; 3] = serde_json::from_value(n["anchor"].clone()).unwrap();
        json!([n["text"], turned(&back(by), at).map(near), n["hidden"]])
    });
    (json!(bodies), notes.collect())
}

fn with_walls() -> Cabinet {
    Cabinet::of(sealed(on_walls()))
}

/// What is exported of the cabinet `make` turned by `by` that was never exported before, so that each view is drawn of one that stands so.
fn text_of(make: fn() -> Cabinet, by: Option<&Rotation>) -> String {
    let mut c = make();
    if let Some(by) = by {
        c.turn(*by);
        c.stand.front = front(by);
    }
    c.export();
    c.text()
}

#[test]
fn a_cabinet_turned_or_lying_is_exported_as_the_same_file() {
    let plain = text_of(cabinet, None);
    for by in &WAYS {
        assert_eq!(text_of(cabinet, Some(by)), plain, "{by:?}");
    }
}

#[test]
fn a_cabinet_with_parts_and_cut_outs_on_its_walls_is_too_when_it_is_turned() {
    let plain = text_of(with_walls, None);
    assert_eq!([text_of(with_walls, Some(&WAYS[0])), text_of(with_walls, Some(&WAYS[1]))], [plain.clone(), plain]);
}

#[test]
fn a_cabinet_with_parts_and_cut_outs_on_its_walls_is_too_when_it_lies() {
    let plain = text_of(with_walls, None);
    assert_eq!([text_of(with_walls, Some(&WAYS[3])), text_of(with_walls, Some(&WAYS[5]))], [plain.clone(), plain]);
}

/// The person turns the whole cabinet after an export, and sets Front and Top anew.
#[test]
fn turning_the_whole_cabinet_draws_no_view_again() {
    let mut c = with_walls();
    c.export();
    let first = c.text();
    let mut stands = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for by in &WAYS {
        c.turn(*by);
        stands = after(by, &stands);
        c.stand.front = front(&stands);
        let sent = c.export();
        assert_eq!((c.text(), &sent["views_drawn_now"], &sent["outlines_drawn_now"]), (first.clone(), &json!(0), &json!(0)), "{stands:?}");
    }
}

#[test]
fn a_door_that_stands_open_is_shut_whichever_way_the_cabinet_looks_and_none_is_none() {
    let opened = |by: Option<&Rotation>| {
        let mut c = cabinet();
        let (lo, _) = c.stand.corners("Door");
        let way = |c: &Cabinet, name: &str| json!([c.stand.components[c.stand.at(name)].placements[0].0]);
        let open = json!([[0, 1, 0, lo[0] - lo[1]], [-1, 0, 0, lo[1] + lo[0]], [0, 0, 1, 0], [0, 0, 0, 1]]);
        for path in [way(&c, "Door"), way(&c, "-K2")] {
            c.turned(&path, &open);
        }
        if let Some(by) = by {
            c.turn(*by);
            c.stand.front = front(by);
        }
        c.export();
        c.text()
    };
    let bare = |by: Option<&Rotation>| {
        let mut c = cabinet();
        c.stand.delete_component("Door");
        if let Some(by) = by {
            c.turn(*by);
            c.stand.front = front(by);
        }
        c.export();
        c.text()
    };
    let plain = (opened(None), bare(None));
    for by in [&WAYS[0], &WAYS[1], &WAYS[3]] {
        assert_eq!((opened(Some(by)), bare(Some(by))), plain, "{by:?}");
    }
}

/// Assigned while the design had no Front of its own, and it is set only then: the parts have not moved, so their turns are what they were.
#[test]
fn a_front_set_after_the_parts_were_assigned_changes_no_turn() {
    for by in &WAYS {
        let mut c = cabinet();
        for component in &mut c.stand.components {
            component.properties.as_object_mut().unwrap().remove("ecad.base");
        }
        c.turn(*by);
        for tag in ["Mounting plate", "-K1", "-K2", "-K3"] {
            let id = c.stand.components[c.stand.at(tag)].id;
            c.stand.selection = vec![json!({"kind": "occurrence", "component": {"id": id}})];
            let row = if tag == "Mounting plate" { "plate" } else { tag };
            press(&mut c.stand, "unassign", row).unwrap();
            press(&mut c.stand, "assign", row).unwrap();
        }
        c.stand.front = front(by);
        c.export();
        assert_eq!(device(&c.file(), "-K3")["placement"]["turn"], 90, "{by:?}");
    }
}

#[test]
fn auto_locate_make_box_tags_rails_and_devices_are_the_same_whichever_way_it_looks() {
    let done = |by: Option<&Rotation>| {
        let mut h = Cabinet::of(sealed(on_walls())).stand;
        if let Some(by) = by {
            h = stood(h, by);
        }
        let located = run(&mut h, "auto-locate", json!({}));
        h.delete_component("-K4");
        let made = press(&mut h, "make-box", "-K4").unwrap();
        run(&mut h, "refresh", json!({}));
        let lists: Vec<String> = h.lists().rails.iter().chain(h.rows()).map(|r| r.cells().join("|")).collect();
        (located, made["message"].clone(), lists, h)
    };
    let (located, made, lists, plain) = done(None);
    let still = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for by in &WAYS {
        let (l, m, s, h) = done(Some(by));
        assert_eq!((&l, &m, &s), (&located, &made, &lists), "{by:?}");
        assert_eq!(as_unturned(&h, by), as_unturned(&plain, &still), "{by:?}");
    }
}

#[test]
fn a_device_is_put_on_the_rail_where_it_was_clicked_whichever_way_it_looks() {
    let done = |by: &Rotation| {
        let mut h = stood(two_rails(), by);
        run(&mut h, "refresh", json!({}));
        let mut to = rail_at("two", 250.0, 100.0);
        to[0]["point"] = json!(turned(by, [250.0, -7.5, 100.0]));
        // Its back is the side of the box that looks this way now.
        let out = turned(by, [0.0, 1.0, 0.0]);
        let k = (0..3).position(|k| out[k] != 0.0).unwrap();
        let seat = face(&h, "-K1", 2 * k as u64 + u64::from(out[k] > 0.0));
        let mut words = Vec::new();
        for is_preview in [true, false] {
            let mut of = h.clone();
            of.is_preview = is_preview;
            let r = run(&mut of, "put-on-rail", json!({"seat": [seat], "rail": to, "keep_open": !is_preview}));
            words.push((r["message"].clone(), as_unturned(&of, by).0));
            if !is_preview {
                // The pick of the form that opens again went with the device.
                let point: [f64; 3] = serde_json::from_value(of.filled["seat"][0]["point"].clone()).unwrap();
                words.push((json!(turned(&back(by), point).map(|v| (v * 1e6).round() / 1e6 + 0.0)), Value::Null));
                assert!(of.seats.is_some());
                words.push((json!(of.seats.as_ref().unwrap()[0][1]["seat"]["looks"]), Value::Null));
            }
        }
        words
    };
    let plain = done(&[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    for by in &WAYS {
        assert_eq!(done(by), plain, "{by:?}");
    }
}

fn two_devices() -> Stand {
    let size = Some([40.0, 80.0, 60.0]);
    crate::built::assigned(&with_devices(vec![plate_device(1, [100.0, 300.0], size, 0, false), door_device(2, [300.0, 500.0], size)]))
}

/// The last view SolidCraft was turned to: from where to where, and what is up.
fn camera(h: &Stand) -> [[f64; 3]; 3] {
    let camera = &h.calls.iter().rfind(|(c, _)| c == "view.apply").unwrap().1["camera"];
    ["eye", "target", "up"].map(|k| serde_json::from_value(camera[k].clone()).unwrap())
}

#[test]
fn a_click_on_a_row_looks_from_the_cabinets_front_and_learns_a_front_that_was_set_since() {
    let mut plain = two_devices();
    run(&mut plain, "goto", json!({"device": "-K1"}));
    for by in &WAYS {
        // Nothing has read the new Front but the click itself.
        let mut h = stood(two_devices(), by);
        run(&mut h, "goto", json!({"device": "-K1"}));
        assert_eq!(camera(&h).map(|p| turned(&back(by), p)), camera(&plain), "{by:?}");
        // The tags of the same click are at the fronts of their parts.
        assert_eq!(as_unturned(&h, by).1, as_unturned(&plain, &[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]).1, "{by:?}");
    }
}

/// SolidCraft shows a design with no Front of its own from z to a person whose up axis is Y, and tells that with the first view it turns to.
#[test]
fn with_y_as_the_up_axis_the_front_is_the_one_solidcraft_shows() {
    let lying = &WAYS[3];
    let mut h = two_devices();
    h.turn(*lying);
    h.is_y_up = true;
    run(&mut h, "goto", json!({"device": "-K1"}));
    let [eye, target, up] = camera(&h);
    assert!(eye[2] > target[2] && up == [0.0, 1.0, 0.0], "{eye:?} {target:?} {up:?}");
    assert!(run(&mut h, "auto-locate", json!({}))["message"].as_str().unwrap().contains("Located 2 devices"));
}

#[test]
fn reading_front_and_top_leaves_the_view_the_design_and_the_selection_as_they_were() {
    for entry in ["refresh", "import-refresh", "auto-locate", "export"] {
        let mut c = Cabinet::holding(stood(two_devices(), &WAYS[0]));
        c.export();
        c.stand.views = vec![json!({"name": "Mine"})];
        c.stand.selection = vec![json!({"kind": "body", "name": "Door", "component": {"id": 5}})];
        let (views, selection) = (c.stand.views.clone(), c.stand.selection.clone());
        let from = c.stand.calls.len();
        run(&mut c, entry, json!({}));
        assert_eq!((&c.stand.views, &c.stand.selection), (&views, &selection), "{entry}");
        assert!(!c.stand.calls[from..].iter().any(|(command, _)| command == "view.apply" || command == "view.frame"), "{entry}");
    }
}

/// The view that is saved to read them never stays in the design, whatever fails.
#[test]
fn a_reading_that_fails_leaves_no_view_behind() {
    let mut h = two_devices();
    h.views = vec![json!({"name": "Mine"})];
    h.views_refused = true;
    assert!(execute(&mut h, "refresh", "{}").is_err());
    assert_eq!(h.views, [json!({"name": "Mine"})]);
}

/// What was read is known while the design is open, and its record has it for another day.
#[test]
fn the_front_read_last_holds_for_the_buttons_that_do_not_read_it() {
    let mut h = stood(two_devices(), &WAYS[1]);
    run(&mut h, "refresh", json!({}));
    let tags = h.notes.clone();
    run(&mut h, "tags", json!({}));
    let on = run(&mut h, "show-or-hide", json!({"tags": true}));
    let places = |of: &std::collections::BTreeMap<i64, Value>| of.values().map(|n| n["anchor"].clone()).collect::<Vec<_>>();
    assert_eq!(places(&h.notes), places(&tags), "{on}");
    assert_eq!(h.stored.as_ref().unwrap()["front"], front(&WAYS[1]));
    // Opened again: SolidCraft gives the design another id, so what the plugin kept is of another.
    h.known_view = None;
    run(&mut h, "show-or-hide", json!({"tags": false}));
    run(&mut h, "show-or-hide", json!({"tags": true}));
    assert_eq!(places(&h.notes), places(&tags));
    // Reset: the record has none any more.
    h.turn(WAYS[1]);
    h.front = Value::Null;
    run(&mut h, "refresh", json!({}));
    run(&mut h, "show-or-hide", json!({"tags": false}));
    assert!(h.stored.as_ref().unwrap().get("front").is_none());
}

#[test]
fn a_plate_that_does_not_lie_across_the_front_is_said_with_set_as_front_as_the_way() {
    for by in [&WAYS[0], &WAYS[2], &WAYS[3], &WAYS[4]] {
        let mut c = cabinet();
        c.turn(*by);
        let stored = c.stand.stored.clone();
        let refused = c.export_with(json!({})).unwrap_err().to_string();
        let located = run(&mut c.stand, "auto-locate", json!({}))["message"].as_str().unwrap().to_string();
        assert_eq!(c.stand.stored, stored);
        c.stand.delete_component("-K1");
        let boxed = press(&mut c.stand, "make-box", "-K1").unwrap_err().to_string();
        for (words, none) in [(refused, "nothing was exported"), (located, "Nothing was located"), (boxed, "no box was made")] {
            assert!(words.contains(none) && words.contains("Set as Front") && words.contains("Set as Top") && !words.contains("Move"), "{words}");
        }
        c.stand.front = front(by);
        c.export();
    }
}
