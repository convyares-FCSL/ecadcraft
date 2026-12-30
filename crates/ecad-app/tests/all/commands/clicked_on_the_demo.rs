//! Everything a person can do has a place to click: a ribbon button, its object's wheel, a key or a menu, never the
//! search alone.

use ecad_app::commands::actions::{self, ACTIONS};
use ecad_app::commands::ribbon::{self, Run};
use ecad_app::shell::Tab;
use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use ecad_canvas::doc::color::Color;
use ecad_model::{DeviceId, RepresentationId, WireId};
use eframe::egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};
use std::collections::BTreeSet;

use crate::canvas::mouse::{doc, screen};
use crate::shell::on_the_demo::{demo, ribbon as press_ribbon, ribbon_greyed};

type H = Harness<'static, App>;

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let v = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(3);
    v
}

fn id<T: serde::de::DeserializeOwned>(v: &Value) -> T {
    serde_json::from_value(v.clone()).unwrap()
}

/// Show the part of the page round `x`, `y`.
fn look_at(h: &mut H, x: f64, y: f64) {
    run(h, "zoom", json!({"mode": "window", "p1": [x - 60.0, y - 35.0], "p2": [x + 60.0, y + 35.0]}));
}

fn pointer(h: &mut H, at: Pos2, button: PointerButton, pressed: bool) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
    h.run_steps(2);
}

/// A right-click on the page at `x`, `y`: the wheel stays open.
fn wheel_at(h: &mut H, x: f64, y: f64) {
    let at = screen(h, x, y);
    pointer(h, at, PointerButton::Secondary, true);
    pointer(h, at, PointerButton::Secondary, false);
    assert!(h.state().wheel_target().is_some(), "a wheel is open at {x}, {y}");
}

/// Rest the pointer on the wheel's slot `slot`, so its list opens.
fn open_list(h: &mut H, slot: &str) {
    let c = h.state().shell.tools.wheel.as_ref().map(|w| w.widget.center).unwrap();
    let at = h
        .get_all_by_label(slot)
        .map(|n| n.rect().center())
        .find(|p| (*p - c).length() <= ecad_widgets::tokens::wheel::OUTER_RADIUS)
        .unwrap_or_else(|| panic!("the slot {slot}"));
    h.event(Event::PointerMoved(at));
    h.run_steps(3);
}

/// The wheel's rows beside `slot`.
fn offered(h: &H, slot: &str) -> Vec<&'static str> {
    let w = h.state().shell.tools.wheel.as_ref().unwrap();
    let i = w.slots.iter().position(|a| a.is_some_and(|a| a.label == slot)).unwrap_or_else(|| panic!("the slot {slot}"));
    w.also[i].iter().map(|a| a.label).collect()
}

/// Where a person clicks for what they also find by asking for it by name.
enum Place {
    /// This button of the ribbon group with this caption.
    Ribbon(&'static str, &'static str),
    /// This slot of an object's wheel, or a row of the list beside the slot.
    Wheel(Kind, &'static str),
    /// Somewhere else on the window: neither a ribbon nor a wheel.
    Else(&'static str),
}
use Place::{Else, Ribbon, Wheel};
use ecad_app::commands::actions::{ALSO, Slot};
use ecad_app::commands::reach::{of_action, of_run};
use ecad_electrical::devices::kinds::ObjectKind as Kind;

/// What a person finds only by asking for it by name, with where they click for the same instead.
const CLICKED_ELSEWHERE: &[(&str, Place)] = &[
    ("select", Else("Esc ends any tool, and so does V")),
    ("agent.panel", Else("the title bar's agent button")),
    ("page.folder", Ribbon("New", "Folder")),
    ("symbol.update", Else("the Symbol panel, when its symbol has a newer version")),
    ("symbol.updatestarters", Else("the Symbol library, when a built-in symbol is out of date")),
    ("component.convert", Ribbon("New", "Symbol from drawing")),
    ("device.mirrortable", Else("the Symbol panel's contact table")),
    ("structure.moveup", Else("the buttons over the Structure list")),
    ("structure.moveunder", Else("the buttons over the Structure list")),
    ("device.deleteany", Else("Delete, and each wheel's own")),
    ("object.setprop", Else("the Device panel's fields")),
    ("wire.above", Else("a wire's wheel, where the number is inline and another has Inline")),
    ("terminal_block.onenumber", Else("a terminal's wheel, where another has New number after")),
    ("text.show", Else("a hidden text's wheel, where another has Hide")),
    ("text.hidden", Ribbon("Display", "Show hidden text")),
    ("wire.order", Ribbon("Order", "Wire order")),
    ("device.propertiestool", Wheel(Kind::Device, "Properties")),
    ("device.deletetool", Wheel(Kind::Device, "Delete device")),
    ("numbering.renumber", Ribbon("Devices", "Renumber devices")),
    ("numbering.finalise", Else("the Renumber box, and Release")),
    ("plc.flip", Else("a PLC slot's wheel, where another device has Rotate")),
    ("plc.channel", Else("the row of a channel in the PLC list")),
    ("plc.address", Ribbon("Node", "Addresses")),
    ("panel.export3d", Ribbon("SolidCraft", "Export for 3D")),
    ("panel.update3d", Ribbon("SolidCraft", "Update from 3D")),
    ("panel.detach3d", Ribbon("3D link", "Detach from 3D")),
    ("panel.follow3d", Ribbon("3D link", "Follow 3D again")),
    ("simulation.export", Ribbon("developer.debugger.file", "simulation.export.title")),
    ("simulation.plc.setup", Ribbon("simulation.plc.link", "simulation.plc.setup")),
    ("simulation.plc.connect", Ribbon("simulation.plc.link", "commands.actions.connect")),
];

/// Whether what action `id` does is done from `place` as it is named: the button or the slot is there, and runs the same command.
fn is_there(id: &str, place: &Place) -> bool {
    let Some(a) = actions::find(id) else { return false };
    match place {
        Ribbon(caption, label) => {
            let buttons = ribbon::all().filter(|g| g.caption == *caption).flat_map(|g| g.buttons);
            buttons.filter(|b| b.label == *label).any(|b| of_run(b.run).contains(&of_action(a)))
        }
        Wheel(kind, label) => {
            let slots = ACTIONS.iter().filter(|x| Slot::ALL.iter().any(|s| x.wheel.contains(&(*kind, *s))));
            let mut shown: Vec<&actions::Action> = Vec::new();
            for x in slots {
                shown.push(x);
                shown.extend(ALSO.iter().filter(|(of, _)| *of == x.id).flat_map(|(_, ids)| ids.iter().filter_map(|i| actions::find(i))));
            }
            shown.iter().any(|x| x.label == *label && x.command == a.command)
        }
        Else(words) => !words.is_empty() && !words.contains('>') && !words.contains("ribbon"),
    }
}

/// Every action the search lists is on a ribbon, on a wheel or on a key, or is named in the list with where the person
/// clicks instead.
#[test]
fn every_action_has_a_place_to_click() {
    let mut clicked: BTreeSet<&str> = BTreeSet::new();
    let of = |r: Run| match r {
        Run::Action(id) => vec![id],
        Run::Group(g) => g.tools().iter().map(|a| a.id).collect(),
        Run::Menu(m) => {
            m.group(Default::default()).buttons.iter().filter_map(|b| if let Run::Action(id) = b.run { Some(id) } else { None }).collect()
        }
        _ => Vec::new(),
    };
    for g in ribbon::all() {
        clicked.extend(g.buttons.iter().flat_map(|b| of(b.run).into_iter().chain(b.run.more().map_or_else(Vec::new, |m| of(Run::Menu(m))))));
        clicked.extend(g.tools.iter().flat_map(|t| t.tools().into_iter().chain(t.link())).map(|a| a.id));
    }
    clicked.extend(actions::ALSO.iter().flat_map(|(_, ids)| ids.iter().copied()));
    clicked.extend(ACTIONS.iter().filter(|a| !a.wheel.is_empty() || a.key.is_some()).map(|a| a.id));
    let hidden: Vec<(&str, &str)> = ACTIONS.iter().filter(|a| a.searchable && !clicked.contains(a.id)).map(|a| (a.id, a.label)).collect();
    let named = |id: &str| CLICKED_ELSEWHERE.iter().any(|(x, _)| *x == id);
    let missing: Vec<_> = hidden.iter().filter(|(id, _)| !named(id)).collect();
    assert!(missing.is_empty(), "found by the search alone: put them on a ribbon or a wheel, or name where they are clicked: {missing:#?}");
    let wrong: Vec<_> = CLICKED_ELSEWHERE.iter().filter(|(id, place)| !is_there(id, place)).map(|(id, _)| id).collect();
    assert!(wrong.is_empty(), "the button or the slot named for these is not there, or does something else: {wrong:#?}");
    for (x, _) in CLICKED_ELSEWHERE {
        assert!(hidden.iter().any(|(id, _)| id == x), "{x} has a place of its own, or is no action: take it off the list");
    }
}

/// What is only on a wheel, as it is of the object clicked.
const ON_ITS_OBJECT: &[&str] = &[
    // Its row in a list, where it goes on, and its fields.
    "cable.row",
    "device.row",
    "page.row",
    "reference.row",
    "wire.row",
    "wire.net",
    "reference.goto",
    "reference.preview",
    "page.open",
    "page.preview",
    // Its own words.
    "text.edit",
    "terminal_block.label",
    "connector.renamepin",
    "wire.potential",
    // Delete, as the Delete key does, named for what it is of.
    "device.delete",
    "footprint.remove",
    "panelitem.delete",
    "device.unlinksymbols",
    // Of one symbol.
    "symbol.make",
    "component.addpoint",
    "device.mainsymbol",
];

/// Every command has somewhere to click, and what is on a wheel is on a ribbon too, or is of the object clicked alone
/// ([`ON_ITS_OBJECT`]).
#[test]
fn nothing_is_left_with_no_place_or_a_wheel_alone() {
    let none: Vec<&str> = actions::PROGRAMMATIC_ONLY.iter().filter(|(_, why)| why.starts_with("None yet")).map(|(c, _)| *c).collect();
    assert!(none.is_empty(), "commands with no place to click: give each one: {none:?}");

    let mut on_ribbon: Vec<_> = Vec::new();
    for g in ribbon::all() {
        on_ribbon
            .extend(g.buttons.iter().flat_map(|b| of_run(b.run).into_iter().chain(b.run.more().map_or_else(Vec::new, |m| of_run(Run::Menu(m))))));
        on_ribbon.extend(g.tools.iter().flat_map(|t| t.tools().into_iter().chain(t.link())).map(of_action));
    }
    let on_a_wheel = |a: &&actions::Action| !a.wheel.is_empty() || ALSO.iter().any(|(_, ids)| ids.contains(&a.id));
    let alone: BTreeSet<&str> =
        (ACTIONS.iter().filter(on_a_wheel).filter(|a| a.key.is_none() && !on_ribbon.contains(&of_action(a)))).map(|a| a.id).collect();
    let listed: BTreeSet<&str> = ON_ITS_OBJECT.iter().copied().collect();
    let missing: Vec<_> = alone.difference(&listed).collect();
    assert!(missing.is_empty(), "on a wheel alone: put them in a group's panel: {missing:#?}");
    let stale: Vec<_> = listed.difference(&alone).collect();
    assert!(stale.is_empty(), "on the ribbon now, or on no wheel: {stale:#?}");
}

/// Choose `row` in the list beside the wheel's slot `slot`.
fn choose(h: &mut H, slot: &str, row: &str) {
    open_list(h, slot);
    let r = h.get_all_by_label(row).last().unwrap().rect().center();
    pointer(h, r, PointerButton::Primary, true);
    pointer(h, r, PointerButton::Primary, false);
    h.run_steps(4);
}

/// A page of its own at the end of the demo, shown.
fn new_page(h: &mut H) {
    run(h, "newpage", json!({"title": "Spare"}));
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
}

/// Pick everything drawn of `wires`.
fn pick_wires(h: &mut H, wires: &[WireId]) {
    let page = h.state().panel.active.unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let of = |w: &WireId| ecad_electrical::checks::Object::Wire(*w);
    let handles = p.read(&mut t.cad.session, |p, _| wires.iter().flat_map(|w| ecad_engine::checks::handles_of(p, page, of(w))).collect()).unwrap();
    t.cad.session.set_selection(handles);
    h.run_steps(3);
}

/// The texts on the page shown that hold `text`: where each starts and its colour.
fn texts(h: &H, text: &str) -> Vec<(f64, Color)> {
    let mut v: Vec<(f64, Color)> = (h.state().cad.session.doc().unwrap().model.iter())
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) if t.value.contains(text) => {
                Some((ecad_canvas::doc::entity_bounds(h.state().cad.session.doc().unwrap(), e, 0).min.x, e.common.color))
            }
            _ => None,
        })
        .collect();
    v.sort_by(|a, b| a.0.total_cmp(&b.0));
    v
}

/// The wheel's Copy number shows a wire's number again where the wheel was opened, in blue; the number itself keeps its
/// place and its colour, and stays the first when a copy is made before it on the line. The colour is a setting.
#[test]
fn a_copied_number_is_blue_and_the_number_itself_is_not() {
    let (_tmp, mut h, _) = demo("copy-number");
    new_page(&mut h);
    for (tag, x, y) in [("K90", 100.0, 120.0), ("K91", 200.0, 60.0)] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, y], "tag": tag}));
    }
    let drawn = run(&mut h, "wire", json!({"points": [[100, 115], [100, 95], [200, 95], [200, 65]]}));
    let wire: WireId = id(&drawn["wire"]);
    run(&mut h, "wirenumber", json!({"wire": wire.hex(), "value": "907"}));
    run(&mut h, "textplace", json!({"kind": "wire_label", "wire": wire.hex(), "at": [150, 95]}));
    look_at(&mut h, 150.0, 95.0);
    let own = texts(&h, "907");
    assert_eq!(own.len(), 1, "{own:?}");
    for x in [185.0, 115.0] {
        wheel_at(&mut h, x, 95.0);
        assert_eq!(offered(&h, "Edit number"), ["Free number", "Copy number", "Align"]);
        choose(&mut h, "Edit number", "Copy number");
    }
    let is_blue = |c: Color| matches!(c.resolve(Color::Index(7), Color::Index(7)), ecad_canvas::doc::color::Rgb(r, _, b) if b > r);
    let now = texts(&h, "907");
    assert_eq!(now.len(), 3, "{now:?}");
    assert_eq!(now[1], own[0], "the number itself, between its copies, is as it was");
    assert!(is_blue(now[0].1) && is_blue(now[2].1) && now[0].1 != own[0].1, "{now:?}");

    run(&mut h, "setdefault", json!({"key": "wiring.label_copy_colour", "level": "project", "value": "none"}));
    h.run_steps(3);
    assert!(texts(&h, "907").iter().all(|(_, c)| *c == own[0].1), "none draws a copy as the number is");
}

/// Several wires picked: their wheel has Make busbar, and one busbar takes them all.
#[test]
fn picked_wires_are_made_a_busbar_from_their_wheel() {
    let (_tmp, mut h, _) = demo("busbar-wheel");
    new_page(&mut h);
    let mut wires: Vec<WireId> = Vec::new();
    for x in [100.0, 110.0, 120.0] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, 120.0]}));
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, 60.0]}));
        wires.push(id(&run(&mut h, "wire", json!({"points": [[x, 115.0], [x, 65.0]]}))["wire"]));
    }
    look_at(&mut h, 110.0, 90.0);
    pick_wires(&mut h, &wires);
    let before = doc(&mut h).devices().len();
    wheel_at(&mut h, 110.0, 85.0);
    let c = h.state().shell.tools.wheel.as_ref().unwrap().widget.center;
    let slot = h.get_all_by_label("Make busbar").map(|n| n.rect().center()).find(|p| (*p - c).length() < 200.0).expect("on the wheel");
    pointer(&mut h, slot, PointerButton::Primary, true);
    pointer(&mut h, slot, PointerButton::Primary, false);
    assert_eq!(doc(&mut h).devices().len(), before + 1, "one busbar");
}

/// Link symbols on a contact's wheel: the contact is the first, a click on another of its device links the two.
#[test]
fn a_contact_is_linked_to_another_from_its_wheel() {
    let (_tmp, mut h, _) = demo("link-wheel");
    new_page(&mut h);
    let a = run(&mut h, "place", json!({"symbol": "no", "at": [100, 100]}));
    run(&mut h, "place", json!({"symbol": "no", "at": [130, 100], "device": a["device"]}));
    let device: DeviceId = id(&a["device"]);
    look_at(&mut h, 115.0, 100.0);
    wheel_at(&mut h, 100.0, 102.0);
    choose(&mut h, "Edit symbol", "Link symbols");
    let at = screen(&h, 130.0, 102.0);
    pointer(&mut h, at, PointerButton::Primary, true);
    pointer(&mut h, at, PointerButton::Primary, false);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    assert_eq!(doc(&mut h).devices()[&device].symbol_links.len(), 1);
}

/// Rename pin on a connector pin's wheel asks for the name in a box; no other symbol offers it.
#[test]
fn a_connector_pin_is_renamed_in_a_box() {
    let (_tmp, mut h, _) = demo("rename-pin");
    new_page(&mut h);
    run(&mut h, "place", json!({"symbol": "coil", "at": [150, 100]}));
    let made = run(&mut h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": [100, 100]}));
    let point: ecad_model::ConnectionPointId = id(&made["connection_points"][0]["connection_point"]);
    let d = doc(&mut h);
    let page = h.state().panel.active.unwrap();
    let at = ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().find(|(p, _, _)| *p == point).unwrap().2;
    look_at(&mut h, 125.0, 100.0);
    wheel_at(&mut h, 150.0, 101.0);
    assert!(!offered(&h, "Edit symbol").contains(&"Rename pin"), "a coil has no pin");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    // A step from the point toward the middle of the connector, on what its pin draws.
    let (x, y) = (at.x + (100.0 - at.x) * 0.3, at.y + (100.0 - at.y) * 0.3);
    wheel_at(&mut h, x, y);
    choose(&mut h, "Edit symbol", "Rename pin");
    assert!(h.state().dialogs.name_box.is_some(), "a box, not a typed line");
    h.state_mut().dialogs.name_box.as_mut().unwrap().text = "PE".into();
    h.state_mut().confirm_name_box();
    h.run_steps(3);
    assert!(h.state().dialogs.name_box.is_none(), "{:?}", h.state().dialogs.name_box);
    assert_eq!(doc(&mut h).connection_points()[&point].label.as_deref(), Some("PE"));
}

/// Make strip position on the Terminals ribbon lists the fuse terminals that are devices of their own; the one clicked
/// becomes a terminal of the strip picked. A fuse terminal's wheel has it too.
#[test]
fn a_fuse_terminal_of_its_own_joins_the_strip_picked() {
    let (_tmp, mut h, _) = demo("to-position");
    new_page(&mut h);
    let f = run(&mut h, "place", json!({"symbol": "fuse_terminal_block", "at": [100, 100]}));
    let fuse: DeviceId = id(&f["device"]);
    look_at(&mut h, 100.0, 100.0);
    wheel_at(&mut h, 100.0, 100.0);
    assert!(offered(&h, "Edit symbol").contains(&"Make strip position"), "{:?}", offered(&h, "Edit symbol"));
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    h.state_mut().show_project_tab(ecad_app::shell::ListsView::TerminalBlocks);
    h.run_steps(8);
    // In its group's list at this width.
    h.state_mut().ribbon.open = Some("Rows");
    h.run_steps(3);
    press_ribbon(&mut h, "Make strip position");
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut h), fuse);
    let row = h.get_all_by_label(&tag).last().unwrap().rect().center();
    pointer(&mut h, row, PointerButton::Primary, true);
    pointer(&mut h, row, PointerButton::Primary, false);
    h.run_steps(6);
    assert!(!doc(&mut h).devices().contains_key(&fuse), "{tag} is a terminal of the strip now");
}

/// An additional main symbol is made the main one from its wheel, and from the Symbol panel; a main symbol offers neither.
#[test]
fn an_additional_symbol_is_made_the_main_one() {
    let (_tmp, mut h, _) = demo("main-symbol");
    new_page(&mut h);
    let a = run(&mut h, "place", json!({"symbol": "plccpu", "at": [60, 200]}));
    run(
        &mut h,
        "symbolnew",
        json!({
            "name": "Compact CPU", "key": "cpu2",
            "graphics": [{"kind": "polyline", "vertices": [[-20, -10], [20, -10], [20, 10], [-20, 10]], "closed": true}],
            "points": [{"key": "L", "label": "L", "at": [-15, 10]}],
            "slots": [{"text": "tag", "at": [-18, 6]}],
            "defaults": {"prefix": "A"},
        }),
    );
    let b = run(&mut h, "place", json!({"symbol": "cpu2", "at": [300, 100], "tag": a["tag"]}));
    let (device, first, second): (DeviceId, RepresentationId, RepresentationId) =
        (id(&a["device"]), id(&a["representation"]), id(&b["representation"]));
    let main = |h: &mut H| ecad_electrical::symbols::reps::main_symbol(&doc(h), device);
    assert_eq!(main(&mut h), Some(first));
    look_at(&mut h, 300.0, 100.0);
    wheel_at(&mut h, 310.0, 90.0);
    assert!(offered(&h, "Edit symbol").contains(&"Make main symbol"));
    choose(&mut h, "Edit symbol", "Make main symbol");
    assert_eq!(main(&mut h), Some(second));
    wheel_at(&mut h, 310.0, 90.0);
    assert!(!offered(&h, "Edit symbol").contains(&"Make main symbol"), "it is the main one");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);

    h.state_mut().goto_symbols(&[first]).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
    h.get(crate::common::by_id("ecad.inspector.symbol.main")).click();
    h.run_steps(4);
    assert_eq!(main(&mut h), Some(first));
}

/// Show hidden text on the View ribbon draws a hidden tag dimmed while it is on, and changes nothing in the project.
#[test]
fn hidden_texts_are_shown_from_the_view_ribbon() {
    let (_tmp, mut h, _) = demo("hidden-text");
    new_page(&mut h);
    run(&mut h, "place", json!({"symbol": "coil", "at": [100, 100], "tag": "K95"}));
    assert_eq!(texts(&h, "K95").len(), 1);
    run(&mut h, "showtext", json!({"kind": "tag", "show": "off"}));
    assert!(texts(&h, "K95").is_empty());
    let head = crate::canvas::mouse::head(&mut h);
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().shell.state.set_tab(Tab::View);
    h.run_steps(4);
    press_ribbon(&mut h, "Show hidden text");
    assert_eq!(texts(&h, "K95").len(), 1, "shown while it is on");
    press_ribbon(&mut h, "Show hidden text");
    assert!(texts(&h, "K95").is_empty());
    assert_eq!(crate::canvas::mouse::head(&mut h), head, "a view, not an edit");
}

/// Symbol from drawing on the Library ribbon makes the lines picked a symbol, and its wheel offers the points it still needs.
#[test]
fn drawn_lines_are_made_a_symbol_from_the_library_ribbon() {
    let (_tmp, mut h, _) = demo("symbol-from-drawing");
    new_page(&mut h);
    run(&mut h, "rectang", json!({"p1": [90, 90], "p2": [120, 110]}));
    let line = h.state_mut().cad.session.doc().unwrap().model.iter().last().unwrap().handle;
    h.state_mut().cad.session.set_selection(vec![line]);
    let before = doc(&mut h).devices().len();
    h.state_mut().set_workspace(Workspace::Library);
    h.state_mut().shell.state.set_tab(Tab::Symbols);
    h.run_steps(4);
    assert!(!ribbon_greyed(&h, "Symbol from drawing"));
    press_ribbon(&mut h, "Symbol from drawing");
    assert_eq!(doc(&mut h).devices().len(), before + 1);
    look_at(&mut h, 105.0, 100.0);
    wheel_at(&mut h, 90.0, 100.0);
    assert_eq!(offered(&h, "Make symbol"), ["Add connection point"]);
}

/// The buttons used now and then are on Draw's other tabs and not on Home, whatever the width. On Home those at the right
/// give way first; Wire and Move never do; and from a full screen up the whole row stands.
#[test]
fn a_button_used_now_and_then_never_folds_a_daily_one() {
    use ecad_app::commands::ribbon::PageType;
    let (_tmp, mut h, _) = demo("ribbon-widths");
    h.state_mut().set_workspace(Workspace::Draw);
    let shown = |h: &H, label: &str| {
        let named = |l: String| l.strip_prefix(label).is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("));
        h.query_all_by_role(eframe::egui::accesskit::Role::Button).any(|n| n.accesskit_node().label().is_some_and(named) && n.rect().top() < 110.0)
    };
    let groups = ribbon::groups(Workspace::Draw, Tab::Page, PageType::Schematic);
    let buttons = || groups.iter().flat_map(|g| g.buttons.iter());
    let row: Vec<&str> = buttons().map(|b| b.label).collect();
    let others = Workspace::Draw.tabs().iter().filter(|t| t.draws()).flat_map(|t| ribbon::groups(Workspace::Draw, *t, PageType::Schematic));
    let others: Vec<&str> = others.flat_map(|g| g.buttons).map(|b| b.label).filter(|l| !row.contains(l)).collect();
    for w in (1100..=2700).step_by(100) {
        h.set_size(vec2(w as f32, 1080.0));
        h.run_steps(3);
        for b in &others {
            assert!(!shown(&h, b), "{w}: {b} is on a tab of its own");
        }
        assert!(shown(&h, "Wire") && shown(&h, "Move"), "{w}");
        if shown(&h, "Location") {
            assert!(["Text", "Rotate", "Scoot", "Device"].iter().all(|b| shown(&h, b)), "{w}: Location goes before them");
        }
        if w >= 1900 {
            let gone: Vec<&&str> = row.iter().filter(|b| !shown(&h, b)).collect();
            assert!(gone.is_empty(), "{w}: {gone:?}");
        }
    }
}

/// No two of a wheel's words lie over each other, on every object's wheel with each of its lists open: the chip, the names
/// of the slots and the open list, in the middle of the window and where the wheel is pushed against its edges.
#[test]
fn no_two_labels_of_a_wheel_overlap() {
    use ecad_electrical::devices::kinds::ObjectKind;
    use ecad_widgets::wheel::{Row, SlotSpec, Wheel, label_rects};
    let ctx = eframe::egui::Context::default();
    let window = eframe::egui::Rect::from_min_size(Pos2::ZERO, vec2(1366.0, 768.0));
    let mut out = ctx.run_ui(eframe::egui::RawInput { screen_rect: Some(window), ..Default::default() }, |ui| {
        ecad_app::shell::runtime::install_headless(ui.ctx())
    });
    out.textures_delta.clear();
    let also = |id: &str| {
        actions::ALSO
            .iter()
            .find(|(x, _)| *x == id)
            .map(|(_, ids)| ids.iter().filter_map(|a| actions::find(a)).map(|a| Row::from(a.label)).collect::<Vec<_>>())
    };
    for kind in ObjectKind::ALL {
        // As the wheel is, then with each action that can stand in another's slot; with its words, then as long as they
        // are in a language that takes twice the room.
        let swaps = [None, Some((7, "symbol.make")), Some((7, "wire.busbar")), Some((6, "jumper.hide")), Some((1, "wire.takeoffcable"))];
        for (swap, times) in swaps.into_iter().flat_map(|s| [(s, 1), (s, 2)]) {
            let mut on = actions::wheel(kind);
            if let Some((i, id)) = swap {
                on[i] = actions::find(id);
            }
            let slots = on.map(|a| {
                let a = a?;
                let mut s = SlotSpec::new(a.label.repeat(times), a.icon);
                s.list = also(a.id);
                s.quick = s.list.is_some();
                if matches!(a.params, actions::Params::Choose(_) | actions::Params::IdOrChoose(..)) {
                    s.list = Some(vec![Row::from("A row"); 6]);
                }
                Some(s)
            });
            for at in [window.center(), window.left_top() + vec2(150.0, 260.0), window.right_bottom() - vec2(130.0, 260.0)] {
                for open in (0..8).map(Some).filter(|i| slots[i.unwrap()].as_ref().is_some_and(|s| s.list.is_some())).chain([None]) {
                    let mut w = Wheel::new(at, false);
                    w.list = open;
                    let words = label_rects(&ctx, &w, "-K01", &slots);
                    for (i, a) in words.iter().enumerate() {
                        for b in &words[i + 1..] {
                            assert!(!a.intersects(*b), "{kind:?} at {at:?}, list {open:?}: {a:?} over {b:?}");
                        }
                    }
                }
            }
        }
    }
}
