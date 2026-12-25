//! A wire's wheel on the demo project: a click on **Add to cable** makes a new cable at once, and the list beside it
//! puts the wire in a cable that exists. The list says each cable's tag, type and spare cores.

use ecad_model::{CableId, WireId};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc, head, screen};
use crate::common::{Opts, click, harness, pointer_to};
use crate::shell::on_the_demo::H;

/// The demo with three wires between coils placed clear of its drawing on page 1 (the first at y = 135, then 30
/// lower each), a 5-core cable with all its cores spare, and a 1-core cable that holds the third wire.
fn wires_and_cables(deltas: &Deltas) -> (tempfile::TempDir, H, Vec<WireId>, CableId) {
    let tmp = tempfile::Builder::new().prefix("ecad-add-to-cable-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = harness(Opts::new().size(1920.0, 1080.0).deltas(Some(deltas.clone())));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    let mut wires = Vec::new();
    for (i, y) in [140.0, 110.0, 80.0].into_iter().enumerate() {
        for (j, x) in [350.0, 380.0].into_iter().enumerate() {
            run(&mut h, "place", json!({"symbol": "coil", "at": [x, y], "tag": format!("K{}", 70 + 2 * i + j)}));
        }
        let before = doc(&mut h);
        run(&mut h, "wire", json!({"points": [[350.0, y - 5.0], [380.0, y - 5.0]]}));
        wires.extend(doc(&mut h).wires().keys().filter(|w| !before.wires().contains_key(w)).copied());
    }
    assert_eq!(wires.len(), 3, "three wires drawn");
    let made = run(&mut h, "cablenew", json!({"tag": "-W05", "type": "\u{d6}LFLEX CLASSIC 110 5G1.5"}));
    let five: CableId = serde_json::from_value(made["cable"].clone()).unwrap();
    let one = run(&mut h, "cablenew", json!({"tag": "-W06", "cores": "1"}));
    run(&mut h, "cableadd", json!({"cable": one["cable"], "wires": [wires[2].hex()]}));
    run(&mut h, "zoom", json!({"mode": "window", "p1": [320, 60], "p2": [410, 160]}));
    h.run_steps(3);
    (tmp, h, wires, five)
}

fn run(h: &mut H, command: &str, params: serde_json::Value) -> serde_json::Value {
    let r = h.state_mut().cad.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
    h.run_steps(2);
    r
}

/// The wheel of the wire drawn at `y`, and the middle of its **Add to cable** slot.
fn wheel(h: &mut H, y: f64) -> Pos2 {
    let at = screen(h, 365.0, y);
    pointer_to(h, at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
        h.run_steps(2);
    }
    let c = h.state().shell.tools.wheel.as_ref().expect("the wire's wheel").widget.center;
    let r = ecad_widgets::tokens::wheel::OUTER_RADIUS;
    let slot = h.get_all_by_label("Add to cable").map(|n| n.rect().center()).find(|p| (*p - c).length() <= r);
    slot.expect("the Add to cable slot")
}

/// The list's row for the cable tagged `tag`: its words, whether it is greyed, and its middle.
fn row(h: &H, tag: &str) -> Option<(String, bool, Pos2)> {
    let n = h.query_all_by_label_contains(tag).find(|n| n.accesskit_node().label().is_some_and(|l| l.contains("spare")))?;
    Some((n.accesskit_node().label().unwrap_or_default(), n.accesskit_node().is_disabled(), n.rect().center()))
}

#[test]
fn add_to_cable_lists_the_cables_and_a_plain_click_still_makes_one() {
    let deltas = Deltas::default();
    let (_tmp, mut h, wires, five) = wires_and_cables(&deltas);
    // Hovering the slot lists the cables: tag, type and spare cores.
    let slot = wheel(&mut h, 135.0);
    pointer_to(&mut h, slot);
    h.run_steps(3);
    if let Some(dir) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &dir.join("wires-wir7.png"));
    }
    let (words, greyed, at) = row(&h, "-W05").expect("-W05 is listed");
    assert!(words.contains("5G1.5") && words.contains("5 spare") && !greyed, "{words}");
    let (full, greyed, full_at) = row(&h, "-W06").expect("a cable with no spare core is listed");
    assert!(greyed, "{full}");
    // A cable with no spare core cannot be picked.
    let before = head(&mut h);
    pointer_to(&mut h, slot + vec2(20.0, -20.0));
    click(&mut h, full_at);
    assert_eq!(head(&mut h), before, "nothing changed");
    assert!(h.state().wheel_target().is_some(), "the list stays open");
    // -W05 can: the wire takes its first spare core, in one step.
    click(&mut h, at);
    let d = doc(&mut h);
    assert_eq!(d.cables_of(wires[0]), &[five]);
    assert_eq!(head(&mut h), before + 1);
    assert!(h.state().wheel_target().is_none(), "the wheel closed");
    // A plain click on the slot makes a new cable, with nothing to choose.
    let cables = d.cables().len();
    let slot = wheel(&mut h, 105.0);
    click(&mut h, slot);
    let d = doc(&mut h);
    assert_eq!(d.cables().len(), cables + 1);
    assert!(!d.cables_of(wires[1]).is_empty() && d.cables_of(wires[1]) != [five]);
    // A wire in a cable says so, and stays where it is.
    let before = head(&mut h);
    let slot = wheel(&mut h, 135.0);
    pointer_to(&mut h, slot);
    h.run_steps(3);
    assert!(row(&h, "-W05").is_none(), "no list for a wire in a cable");
    assert!(h.query_all_by_label_contains("is already in cable -W05").next().is_some(), "the slot says which cable");
    click(&mut h, slot);
    assert_eq!(head(&mut h), before);
    assert_eq!(doc(&mut h).cables_of(wires[0]), &[five]);
}

/// Resting on a cable in the list opens its spare cores; the wire takes the one clicked.
#[test]
fn the_core_picked_beside_a_cable_is_the_one_the_wire_takes() {
    let deltas = Deltas::default();
    let (_tmp, mut h, wires, five) = wires_and_cables(&deltas);
    let slot = wheel(&mut h, 135.0);
    pointer_to(&mut h, slot);
    h.run_steps(3);
    let (_, _, at) = row(&h, "-W05").expect("-W05 is listed");
    pointer_to(&mut h, at);
    h.run_steps(3);
    if let Some(dir) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &dir.join("wires-core-picked.png"));
    }
    let core = h.query_all_by_label_contains("core 3").next().expect("its spare cores are listed").rect().center();
    pointer_to(&mut h, core);
    h.run_steps(2);
    click(&mut h, core);
    let d = doc(&mut h);
    let on = d.cables()[&five].cores.iter().find(|c| c.wire() == Some(wires[0])).and_then(|c| c.label_str());
    assert_eq!(on, Some("3"));
    assert!(h.state().wheel_target().is_none(), "the wheel closed");
}

/// The wheel of a wire in a cable offers the way off it: the greyed slot's next step.
#[test]
fn a_wire_in_a_cable_is_taken_off_it_from_its_wheel() {
    let deltas = Deltas::default();
    let (_tmp, mut h, wires, five) = wires_and_cables(&deltas);
    run(&mut h, "cableadd", json!({"cable": five.hex(), "wires": [wires[0].hex()]}));
    let slot = wheel(&mut h, 135.0);
    click(&mut h, slot);
    h.run_steps(3);
    if let Some(dir) = crate::pages::project_panel::shots() {
        let _ = crate::canvas::mouse::shot(&h, &deltas, &dir.join("wires-take-off.png"));
    }
    let off = h.get_by_label("Take off cable").rect().center();
    click(&mut h, off);
    let d = doc(&mut h);
    assert!(d.wires().contains_key(&wires[0]) && d.cables_of(wires[0]).is_empty(), "the wire stays, off the cable");
    assert!(h.state().wheel_target().is_none(), "the wheel closed");
}
