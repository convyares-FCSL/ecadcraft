//! The slots of the wheel, object by object, on the demo project: what each runs, by its name.

use ecad_app::commands::actions::{self, Action};
use ecad_app::shell::cards::Card;
use ecad_app::shell::{ListsView, RightTab};
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_engine::pointer::kind::Target;
use ecad_model::{DeviceId, WireId};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// A page of its own at the end of the demo, shown whole.
fn new_page(h: &mut H) {
    run(h, "newpage", json!({"title": "Spare"}));
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
}

/// The wheel's target at (`x`, `y`) on the page shown, as a right-click there finds it.
fn at(h: &mut H, x: f64, y: f64) -> Target {
    run(h, "zoom", json!({"mode": "extents"}));
    h.run_steps(3);
    let mut t = ecad_engine::pointer::kind::under_cursor(&h.state().cad.session, ecad_canvas::geom::Vec2::new(x, y)).unwrap();
    t.pointed = true;
    t
}

/// The slots `target`'s wheel opens with, and each slot's list, by name.
fn slots(h: &mut H, target: &Target) -> Vec<(&'static str, Vec<&'static str>)> {
    let c = h.state().cad.canvas.rect.unwrap().center();
    h.state_mut().open_wheel(c, target.clone(), false);
    let open = h.state_mut().shell.tools.wheel.take().unwrap();
    let list = |k: usize| open.also[k].iter().map(|a| a.label).collect();
    open.slots.iter().enumerate().map(|(k, a)| (a.map_or("", |a| a.label), list(k))).collect()
}

/// Run the action `id` on `target`, as its slot does.
fn act(h: &mut H, id: &str, target: &Target) {
    let a: &'static Action = actions::find(id).unwrap();
    h.state_mut().run_action(a, Some(target), None).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(8);
}

/// Type `text` in the box that is open, and OK.
fn type_in_the_box(h: &mut H, text: &str) {
    h.state_mut().dialogs.name_box.as_mut().expect("a small box is open").text = text.into();
    h.state_mut().confirm_name_box();
    h.run_steps(4);
    assert!(h.state().dialogs.name_box.is_none(), "{:?}", h.state().dialogs.name_box);
}

/// Properties opens the right panel with it shut, and with another tab in front.
fn properties_opens(h: &mut H, target: &Target) {
    for shut in [true, false] {
        if shut {
            h.state_mut().close_card(Card::Device);
        } else {
            h.state_mut().open_inspector(RightTab::Checks);
        }
        h.run_steps(3);
        act(h, "object.properties", target);
        assert!(h.state().card_is_open(Card::Device), "{} (shut: {shut})", target.name);
    }
}

/// Two coils with a wire between them, in a cable: the wire at (150, 95), a coil at (100, 120).
fn wired(h: &mut H) -> (DeviceId, WireId) {
    new_page(h);
    let a = run(h, "place", json!({"symbol": "coil", "at": [100.0, 120.0], "tag": "K90"}));
    run(h, "place", json!({"symbol": "coil", "at": [200.0, 60.0], "tag": "K91"}));
    let drawn = run(h, "wire", json!({"points": [[100, 115], [100, 95], [200, 95], [200, 65]]}));
    let id = |v: &Value| ecad_model::hex_id(v.as_str().unwrap()).unwrap();
    (DeviceId(id(&a["device"])), WireId(id(&drawn["wire"])))
}

#[test]
fn a_device_a_wire_and_a_cable() {
    let (_tmp, mut h, _) = demo("wheel-dwc");
    let (coil, wire) = wired(&mut h);
    let device = at(&mut h, 100.0, 120.0);
    assert_eq!((device.kind, device.component), (ObjectKind::Device, Some(coil)));
    let s = slots(&mut h, &device);
    assert_eq!(s[0], ("Edit tag", vec![]));
    assert_eq!(s[1], ("Rotate", vec!["Mirror X", "Mirror Y", "Duplicate", "Lock in place"]));
    assert_eq!((s[2].0, s[3].0, s[4].0, s[5].0), ("Go to contacts", "Show row", "Properties", "Delete device"));
    assert_eq!(s[6], ("Scoot", vec!["Move", "Grab"]));
    assert_eq!(s[7].0, "Edit symbol");
    act(&mut h, "symbol.lock", &device);
    assert_eq!(slots(&mut h, &device)[1].1.last(), Some(&"Unlock"), "whichever it is not");
    act(&mut h, "symbol.unlock", &device);
    properties_opens(&mut h, &device);
    let page = h.state().panel.active.unwrap();
    act(&mut h, "device.row", &device);
    assert_eq!((h.state().table_shown(), h.state().panel.devices.selected), (Some(ListsView::Devices), Some(coil)));
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);

    let line = at(&mut h, 160.0, 95.0);
    assert_eq!((line.kind, line.conductor), (ObjectKind::Wire, Some(wire)));
    let s = slots(&mut h, &line);
    assert_eq!((s[0].0, s[1].0, s[2].0, s[3].0), ("Edit number", "Add to cable", "Show net", "Show row"));
    assert!(s[0].1.contains(&"Copy number") && s[0].1.contains(&"Align"), "{:?}", s[0]);
    assert_eq!((s[4].0, s[5].0, s[7].0), ("Properties", "Delete", "Set potential"));
    assert!(["Inline", "Above"].contains(&s[6].0));
    properties_opens(&mut h, &line);
    act(&mut h, "wire.row", &line);
    assert_eq!(h.state().table_shown(), Some(ListsView::Wires));
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let picked: Vec<WireId> = r.wires.table.selection.keys().iter().map(|k| r.wires.source.ids[*k]).collect();
    assert_eq!(picked, [wire], "its row is picked");

    run(&mut h, "cableadd", json!({"wires": [wire.hex()], "tag": "-W90"}));
    let cable = doc(&mut h).cables_tagged("-W90")[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let mut core = at(&mut h, 160.0, 95.0);
    assert_eq!(slots(&mut h, &core)[1].0, "Take off cable");
    // The cable by any of its marks.
    core.kind = ObjectKind::Cable;
    core.cable = Some(cable);
    let s = slots(&mut h, &core);
    let names: Vec<&str> = s.iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit tag", "Cable view", "Go to reference", "Show row", "Properties", "Delete", "Scoot", "Reference"]);
    assert_eq!((s[0].1.clone(), s[7].1.clone()), (vec!["Core labels"], vec!["Join"]));
    act(&mut h, "cable.edittag", &core);
    type_in_the_box(&mut h, "-W91");
    assert_eq!(doc(&mut h).cables_tagged("-W91"), [cable]);
    act(&mut h, "cable.row", &core);
    assert_eq!(h.state().table_shown(), Some(ListsView::Cables));
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let picked: Vec<_> = r.cables.table.selection.keys().iter().map(|k| r.cables.ids[*k]).collect();
    assert_eq!(picked, [cable], "its row is picked");
}
