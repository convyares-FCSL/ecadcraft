//! The slots of the wheel, object by object, on the demo project: what each runs, by its name.

use crate::common::run_undrawn as run;
use ecad_app::commands::actions::{self, Action};
use ecad_app::shell::ListsView;
use ecad_app::shell::cards::Card;
use ecad_electrical::devices::kinds::ObjectKind;
use ecad_engine::pointer::kind::Target;
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::{DeviceId, WireId};
use ecad_widgets::table::{Cell, TableSource as _};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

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

/// Properties opens the right panel with it shut, and with the Agent panel open.
fn properties_opens(h: &mut H, target: &Target) {
    for shut in [true, false] {
        if shut {
            h.state_mut().close_card(Card::Device);
        } else {
            h.state_mut().set_agent_panel(true);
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
    assert_eq!(names, ["Edit tag", "Cable view", "Go to reference", "Show row", "Properties", "Delete", "Scoot", "Add reference"]);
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

/// Where the tag of `device` stands on the page shown, and where a click takes it.
fn tag_at(h: &mut H, device: DeviceId) -> (f64, f64) {
    let page = h.state().panel.active.unwrap();
    let rep = doc(h).representations_of(ecad_model::Subject::Device(device)).find(|(_, r)| r.page == page).unwrap().0;
    let shown = run(h, "pagetexts", json!({"page": page.hex()}));
    let texts = shown["texts"].as_array().unwrap();
    let tag = texts.iter().find(|t| t["representation"] == json!(rep.hex()) && t["kind"] == json!("tag")).unwrap_or_else(|| panic!("{shown}"));
    (tag["at"][0].as_f64().unwrap(), tag["at"][1].as_f64().unwrap())
}

/// The target of the text that says `words` on the page shown.
fn text(h: &mut H, words: &str) -> Target {
    let found = h.state().cad.session.doc().unwrap().model.iter().find_map(|e| match &e.kind {
        ecad_canvas::doc::EntityKind::Text(t) if t.value == words => {
            let b = ecad_canvas::doc::entity_bounds(h.state().cad.session.doc().unwrap(), e, 0);
            Some(((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0))
        }
        _ => None,
    });
    let (x, y) = found.unwrap_or_else(|| panic!("{words} is drawn"));
    let t = at(h, x, y);
    assert_eq!(t.kind, ObjectKind::Text, "{}", t.name);
    t
}

/// A click of the running tool at (`x`, `y`).
fn click(h: &mut H, x: f64, y: f64) {
    h.state_mut().cad.session.input(ecad_canvas::Input::Point(ecad_canvas::geom::Vec2::new(x, y))).unwrap();
    h.run_steps(4);
}

#[test]
fn a_devices_tag_and_a_wires_number() {
    let (_tmp, mut h, _) = demo("wheel-tags");
    let (coil, wire) = wired(&mut h);
    let words = ecad_electrical::devices::tags::tag_words(&doc(&mut h), coil);
    let tag = text(&mut h, &words);
    assert_eq!(tag.component, Some(coil));
    let s = slots(&mut h, &tag);
    let names: Vec<&str> = s.iter().map(|x| x.0).collect();
    assert_eq!(
        names,
        ["Edit tag", "Position", "Go to contacts", "Show row", "Properties", "Hide", "Scoot", "Align"],
        "a tag is hidden, never deleted"
    );
    assert_eq!(s[6].1, ["Move text", "Reset"]);

    // Scoot goes straight, on the axis the pointer went further on, and Reset puts it back.
    let was = tag_at(&mut h, coil);
    act(&mut h, "text.scoot", &tag);
    click(&mut h, tag.at[0] + 2.0, tag.at[1] + 9.2);
    let now = tag_at(&mut h, coil);
    assert!((now.0 - was.0).abs() < 1e-6 && (now.1 - was.1 - 9.0).abs() < 1e-6, "{was:?} to {now:?}");
    let tag = text(&mut h, &words);
    act(&mut h, "text.scoot", &tag);
    click(&mut h, tag.at[0] - 14.0, tag.at[1] + 3.0);
    let left = tag_at(&mut h, coil);
    assert!((left.0 - now.0 + 14.0).abs() < 1e-6 && (left.1 - now.1).abs() < 1e-6, "{now:?} to {left:?}");
    let tag = text(&mut h, &words);
    act(&mut h, "text.reset", &tag);
    assert_eq!(tag_at(&mut h, coil), was, "back where the program puts it");

    // Its Properties are its device's.
    let tag = text(&mut h, &words);
    properties_opens(&mut h, &tag);
    assert_eq!(at_selection(&mut h).component, Some(coil));

    run(&mut h, "wirenumber", json!({"wire": wire.hex(), "value": "907"}));
    let number = text(&mut h, "907");
    let s = slots(&mut h, &number);
    let names: Vec<&str> = s.iter().map(|x| x.0).collect();
    assert_eq!(names[0], "Edit number");
    assert!(["Inline", "Above"].contains(&names[1]));
    assert_eq!(names[2..], ["Show net", "Show row", "Properties", "Hide", "Scoot", "Align"]);
    assert_eq!((s[0].1.clone(), s[6].1.clone()), (vec!["Free number"], vec!["Reset"]));
    assert!(s[1].1.contains(&"Copy number"), "{:?}", s[1]);
    properties_opens(&mut h, &number);
    let picked = at_selection(&mut h);
    assert_eq!((picked.kind, picked.conductor), (ObjectKind::Wire, Some(wire)));
    // The copy goes where the next click is.
    act(&mut h, "wire.numberagain", &number);
    click(&mut h, 190.0, 95.0);
    h.state_mut().cad.session.cancel();
    let drawn = |h: &H| h.state().cad.session.doc().unwrap().model.iter().filter(|e| e.kind.text().is_some_and(|t| t.value == "907")).count();
    assert_eq!(drawn(&h), 2);
}

/// What the selection is of.
fn at_selection(h: &mut H) -> Target {
    h.state_mut().target_from_selection().expect("something is picked")
}

#[test]
fn a_text_a_person_typed_is_deleted_and_moved() {
    let (_tmp, mut h, _) = demo("wheel-text");
    new_page(&mut h);
    run(&mut h, "text", json!({"at": [100, 100], "text": "Words"}));
    h.run_steps(3);
    // On a letter: the middle of the words is the space between them.
    let t = text(&mut h, "Words");
    let names: Vec<&str> = slots(&mut h, &t).iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit", "", "", "", "Properties", "Delete", "Move", ""]);
}

#[test]
fn a_terminal() {
    let (_tmp, mut h, _) = demo("wheel-terminal");
    let d = doc(&mut h);
    let (strip, plan) = d
        .devices()
        .keys()
        .filter(|c| ecad_electrical::connectors::connector_of(&d, **c).is_none())
        .find_map(|c| ecad_electrical::terminal_strips::strip_of(&d, *c).filter(|s| s.blocks().count() > 2).map(|s| (*c, s.clone())))
        .expect("the demo has a strip");
    let (point, page, place) = d
        .connection_points_of(strip)
        .find_map(|(p, x)| {
            plan.block(x.label.as_deref()?)?;
            let (rep, r) = d.representations_of(ecad_model::Subject::Device(strip)).find(|(_, r)| r.connection_points.contains_key(&p))?;
            let _ = rep;
            let all = ecad_model::connectivity::derive::connection_point_positions(&d, r.page);
            Some((p, r.page, all.into_iter().find(|(q, _, _)| *q == p)?.2))
        })
        .expect("a terminal of it is drawn");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let mut t = at(&mut h, place.x, place.y);
    // The right-click may land on the wire's end there: the terminal is meant.
    if t.kind != ObjectKind::TerminalBlock {
        t = Target {
            kind: ObjectKind::TerminalBlock,
            component: Some(strip),
            connection_point: Some(point),
            conductor: None,
            route: None,
            end: None,
            ..t
        };
    }
    let label = |h: &mut H| doc(h).connection_points()[&t.connection_point.unwrap()].label.as_ref().unwrap().to_string();
    let s = slots(&mut h, &t);
    let names: Vec<&str> = s.iter().map(|x| x.0).collect();
    assert_eq!(names[..7], ["Edit label", "Jumper bar", "Go to strip plan", "Show row", "Properties", "Delete", "Scoot"]);
    assert_eq!(s[1].1, ["Accessory"]);

    // One number through, or a new number after: whichever it is not, and one click turns it over, for this terminal alone.
    let own = |h: &mut H| doc(h).devices().get(&strip).and_then(|_| ecad_electrical::terminal_strips::strip_of(&doc(h), strip).cloned()).unwrap();
    let was = own(&mut h).numbering_of(&label(&mut h));
    let (offered, id) = match was {
        ecad_model::objects::devices::TerminalNumbering::PassThrough => ("New number after", "terminal_block.newnumber"),
        ecad_model::objects::devices::TerminalNumbering::NewNumber => ("One number through", "terminal_block.onenumber"),
    };
    assert_eq!(names[7], offered);
    let strips_own = own(&mut h).numbering;
    act(&mut h, id, &t);
    let at_label = label(&mut h);
    assert_ne!(own(&mut h).numbering_of(&at_label), was);
    assert_eq!(own(&mut h).numbering, strips_own, "the strip's own setting stays");
    assert_ne!(slots(&mut h, &t)[7].0, offered, "turned over");

    act(&mut h, "terminal_block.row", &t);
    assert_eq!(h.state().table_shown(), Some(ListsView::TerminalBlocks));
    let picked = h.state().dialogs.reports.as_ref().unwrap().connection_points.table.selection.keys().len();
    assert!(picked > 0, "its row is picked");
    act(&mut h, "terminal_block.label", &t);
    type_in_the_box(&mut h, "T77");
    assert_eq!(label(&mut h), "T77");
}

#[test]
fn an_arrow_to_another_page() {
    let (_tmp, mut h, _) = demo("wheel-arrow");
    new_page(&mut h);
    run(&mut h, "place", json!({"symbol": "continuation", "at": [100, 100], "name": "24V"}));
    new_page(&mut h);
    run(&mut h, "place", json!({"symbol": "continuation", "at": [100, 100], "name": "Z1"}));
    let t = at(&mut h, 100.0, 98.0);
    assert_eq!(t.kind, ObjectKind::Aid, "{}", t.name);
    let names: Vec<&str> = slots(&mut h, &t).iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit name", "Preview", "Go to the other end", "Show row", "Properties", "Delete", "Scoot", "Arrow head"]);
    let head = &actions::find("arrow.head").unwrap();
    assert!(matches!(head.params, actions::Params::Choose(_)), "its heads are a list");
    act(&mut h, "reference.editname", &t);
    type_in_the_box(&mut h, "24V");
    let arrow = t.arrow.unwrap();
    assert_eq!(ecad_electrical::continuations::name_of(&doc(&mut h), arrow).as_deref(), Some("24V"));
    act(&mut h, "reference.preview", &t);
    assert!(h.state().dialogs.preview.is_some(), "the other end's page in a window");
    h.state_mut().dialogs.preview = None;
    act(&mut h, "reference.row", &t);
    let p = &h.state().settings.potentials;
    let picked: Vec<&str> = p.table.selection.keys().iter().map(|k| p.source.rows[*k].name.as_str()).collect();
    assert_eq!((h.state().potentials_shown(), picked), (true, vec!["24V"]));
    let here = *doc(&mut h).page_order().last().unwrap();
    h.state_mut().show_page(here).unwrap();
    h.run_steps(3);
    act(&mut h, "reference.goto", &t);
    assert_ne!(h.state().panel.active, Some(here));
}

#[test]
fn a_device_and_the_items_of_a_panel() {
    let (_tmp, mut h, _) = demo("wheel-panel");
    let d = doc(&mut h);
    // On the rail with the breakers: a PLC's slot has its tag from its node.
    let [upper, _] = crate::panel::demo_rails(&d);
    let (rep, device, page) = d
        .representations()
        .iter()
        .find_map(|(rep, r)| match (&r.form, r.subject) {
            (ecad_model::Form::Footprint(place), ecad_model::Subject::Device(c)) if place.rail == Some(upper) => Some((*rep, c, r.page)),
            _ => None,
        })
        .expect("the demo has a device on a rail");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    run(&mut h, "fittedplate", json!({"location": "+CP1", "face": "door-outside", "at": [250, 250], "size": "200x100"}));
    h.run_steps(4);
    // What is drawn of it, and the wheel in the middle of that.
    let mut found: Vec<Target> = Vec::new();
    let middles: Vec<(f64, f64)> = {
        let doc = h.state().cad.session.doc().unwrap();
        doc.model.iter().map(|e| ecad_canvas::doc::entity_bounds(doc, e, 0)).map(|b| ((b.min.x + b.max.x) / 2.0, (b.min.y + b.max.y) / 2.0)).collect()
    };
    for (x, y) in middles {
        let t = ecad_engine::pointer::kind::under_cursor(&h.state().cad.session, ecad_canvas::geom::Vec2::new(x, y)).unwrap();
        if matches!(t.kind, ObjectKind::Footprint | ObjectKind::PanelItem) && !found.iter().any(|f| f.handles == t.handles) {
            found.push(t);
        }
    }
    let on_panel = found.iter().find(|t| t.representation == Some(rep)).expect("it is under a click").clone();
    let s = slots(&mut h, &on_panel);
    let names: Vec<&str> = s.iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit tag", "Rotate", "Go to drawing", "Show row", "Properties", "Remove from panel", "Move", "Close up"]);
    assert_eq!(s[0].1.len(), 2, "show or hide, for the tag and for the BOM ref: {:?}", s[0].1);
    let shown = |h: &mut H| {
        let key = ecad_model::objects::panel_labels::LabelKey {
            of: ecad_model::objects::panel_labels::Labelled::Footprint(rep),
            shows: ecad_model::objects::panel_labels::LabelShows::Tag,
        };
        doc(h).pages()[&page].panel_labels.shown(key).is_some()
    };
    let was = shown(&mut h);
    act(&mut h, if was { "footprint.hidetag" } else { "footprint.showtag" }, &on_panel);
    assert_ne!(shown(&mut h), was);
    act(&mut h, "footprint.closeup", &on_panel);
    act(&mut h, "footprint.edittag", &on_panel);
    type_in_the_box(&mut h, "K77");
    assert!(ecad_electrical::devices::tags::tag_words(&doc(&mut h), device).ends_with("K77"));

    let kind = |h: &mut H, t: &Target| doc(h).panel_items()[&t.panel_item.unwrap()].kind.clone();
    let rail = found.iter().find(|t| t.panel_item.is_some() && matches!(kind(&mut h, t), PanelItemKind::Rail { .. })).expect("a rail").clone();
    let names: Vec<&str> = slots(&mut h, &rail).iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit length", "Rotate", "", "Show row", "Properties", "Delete", "Move", "Copy"]);
    // A fitted plate has its drilling drawing in the slot a rail leaves empty.
    let plate =
        found.iter().find(|t| t.panel_item.is_some() && matches!(kind(&mut h, t), PanelItemKind::FittedPlate { .. })).expect("the plate").clone();
    let names: Vec<&str> = slots(&mut h, &plate).iter().map(|x| x.0).collect();
    assert_eq!(names, ["Edit size", "Rotate", "Drilling drawing", "Show row", "Properties", "Delete", "Move", "Copy"]);
    act(&mut h, "panelitem.drilling", &plate);
    h.run_steps(4);
    let open = h.state().panel.active.unwrap();
    assert_eq!(doc(&mut h).pages()[&open].kind.plate(), plate.panel_item, "its page is made and shown");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);

    let PanelItemKind::Rail { length, .. } = kind(&mut h, &rail) else { unreachable!() };
    act(&mut h, "panelitem.editlength", &rail);
    type_in_the_box(&mut h, &format!("{} mm", length.0 + 10.0));
    let PanelItemKind::Rail { length: now, .. } = kind(&mut h, &rail) else { unreachable!() };
    assert_eq!(now.0, length.0 + 10.0);
    properties_opens(&mut h, &rail);
    for t in found.iter().filter(|t| t.panel_item.is_some()) {
        let names: Vec<&str> = slots(&mut h, t).iter().map(|x| x.0).collect();
        let (top, row) = match kind(&mut h, t) {
            PanelItemKind::Rail { .. } | PanelItemKind::Trunking { .. } => ("Edit length", "Show row"),
            PanelItemKind::Busbar { .. } => ("Edit tag", "Show row"),
            PanelItemKind::CutOut { .. } => ("Edit size", ""),
            PanelItemKind::FittedPlate { .. } => ("Edit size", "Show row"),
            PanelItemKind::Dimension { .. } => ("", ""),
        };
        assert_eq!((names[0], names[3]), (top, row), "{}", t.name);
    }
    let plate =
        found.iter().find(|t| t.panel_item.is_some() && matches!(kind(&mut h, t), PanelItemKind::FittedPlate { .. })).expect("the plate").clone();
    act(&mut h, "panelitem.editsize", &plate);
    type_in_the_box(&mut h, "220x110");
    let PanelItemKind::FittedPlate { size, .. } = kind(&mut h, &plate) else { unreachable!() };
    assert_eq!((size.width.0, size.height.0), (220.0, 110.0));
}

/// Show row on the wheel of a panel item goes to its part in the Parts list, whatever kind of item it is, and is not offered on one
/// that is not bought.
#[test]
fn show_row_of_a_panel_item_picks_its_part() {
    let (_tmp, mut h, _) = demo("wheel-panel-row");
    let d = doc(&mut h);
    let rail = crate::panel::demo_rails(&d)[0];
    let mut on_it = d.representations().values().filter_map(|r| match (&r.form, r.subject) {
        (ecad_model::Form::Footprint(place), ecad_model::Subject::Device(_)) if place.rail == Some(rail) => Some(r.page),
        _ => None,
    });
    let page = on_it.next().expect("the demo has a device on its rail");
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    run(&mut h, "fittedplate", json!({"location": "+CP1", "face": "door-outside", "at": [250, 250], "size": "200x100"}));
    run(&mut h, "trunking", json!({"location": "+CP1", "from": [20, 60], "length": 300, "size": "40x60"}));
    run(&mut h, "cutout", json!({"location": "+CP1", "at": [250, 450], "size": "60x40"}));
    let ids: Vec<_> = doc(&mut h).panel_items().keys().copied().collect();
    let on_the_page = at(&mut h, 0.0, 0.0);
    let target = |item| Target { kind: ObjectKind::PanelItem, panel_item: Some(item), ..on_the_page.clone() };
    let mut kinds = std::collections::BTreeSet::new();
    for (n, id) in ids.into_iter().enumerate() {
        let kind = doc(&mut h).panel_items()[&id].kind.clone();
        let offered = slots(&mut h, &target(id))[3].0 == "Show row";
        let command = match kind {
            _ if ecad_electrical::panel::run_part(&kind).is_none() => {
                assert!(!offered, "{kind:?} has no part");
                continue;
            }
            PanelItemKind::Rail { .. } => "rail",
            PanelItemKind::Trunking { .. } => "trunking",
            PanelItemKind::FittedPlate { .. } => "fittedplate",
            other => panic!("{other:?} has a part: name the command that types it"),
        };
        assert!(offered, "{kind:?} has a part");
        let number = format!("ROW-{n}");
        run(&mut h, command, json!({"item": id, "manufacturer_part_no": number, "manufacturer": "Generic"}));
        act(&mut h, "panelitem.row", &target(id));
        let parts = &h.state().dialogs.reports.as_ref().expect("the lists are open").list.parts;
        let has = |k: usize| parts.source.columns().iter().any(|c| parts.source.cell(k, c.id) == Cell::read(&number));
        let picked: Vec<bool> = parts.table.selection.keys().iter().map(|k| has(*k)).collect();
        assert_eq!(picked, [true], "{command}: its row alone is picked");
        kinds.insert(command);
    }
    assert_eq!(kinds.len(), 3, "one of each kind that is bought: {kinds:?}");
}

/// The ribbon's Add to cable with wires picked asks for the cable's tag: one there is, or a new one.
#[test]
fn add_to_cable_asks_for_a_tag() {
    let (_tmp, mut h, _) = demo("wheel-into-cable");
    let (_, wire) = wired(&mut h);
    let line = at(&mut h, 160.0, 95.0);
    h.state_mut().cad.session.set_selection(line.handles.clone());
    let a = actions::find("cable.add").unwrap();
    h.state_mut().run_action(a, None, None).unwrap();
    type_in_the_box(&mut h, "-W95");
    let cable = doc(&mut h).cables_tagged("-W95")[0];
    assert_eq!(doc(&mut h).cables_of(wire), [cable]);
    h.state_mut().cad.session.set_selection(Vec::new());
    assert!(h.state_mut().run_action(a, None, None).is_err(), "no wire is picked");
}
/// An empty place on a page (docs/user/drawing.md, "The wheel"): **Print…** and **Paste** each have a place,
/// and Print… opens Print on that page.
#[test]
fn an_empty_place_has_print_and_paste() {
    let (_tmp, mut h, _) = demo("wheel-empty");
    new_page(&mut h);
    let target = at(&mut h, 200.0, 150.0);
    assert_eq!(target.kind, ObjectKind::EmptyPage);
    let names: Vec<&str> = slots(&mut h, &target).into_iter().map(|s| s.0).collect();
    assert_eq!(names, ["Rename", "New page", "", "Show page in Pages", "Page properties", "", "Print…", "Paste"]);
    act(&mut h, "page.print", &target);
    assert!(h.state().dialogs.print.is_some(), "Print is open");
}

/// Every object's wheel on the demo opens at a right-click; `ECAD_TESTER_SHOTS` takes the picture of each, and where its
/// middle is beside it.
#[test]
fn the_wheel_of_every_object_opens() {
    use crate::canvas::mouse::{Deltas, screen};
    use eframe::egui::{Event, Modifiers, PointerButton};
    let deltas = Deltas::default();
    let mut h = crate::pages::project_workspace::harness(deltas.clone());
    let dir = tempfile::Builder::new().prefix("ecad wheels ").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(dir.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    // What the demo has none of, on its panel and on a page of its own.
    let d = doc(&mut h);
    let panel = d.page_order().iter().copied().find(|p| {
        d.pages()[p].kind != ecad_model::PageKind::Drawn
            && d.representations().values().any(|r| r.page == *p && matches!(r.form, ecad_model::Form::Footprint(_)))
    });
    h.state_mut().show_page(panel.expect("the demo has a panel")).unwrap();
    h.run_steps(3);
    run(&mut h, "cutout", json!({"location": "+CP1", "at": [250, 450], "size": "60x40"}));
    new_page(&mut h);
    run(&mut h, "text", json!({"at": [200, 220], "text": "Words"}));
    for x in [160, 220] {
        run(&mut h, "wire", json!({"points": [[x, 110], [x, 190]]}));
    }
    let placed = run(&mut h, "terminalblocks", json!({"from": [150, 150], "to": [230, 150]}));
    run(&mut h, "jumperbar", json!({"strip": placed["strip"], "positions": "1-2"}));
    run(&mut h, "place", json!({"symbol": "plcdi", "at": [270, 160]}));
    h.run_steps(3);
    let d = doc(&mut h);
    let mut left: Vec<&str> = vec![
        "device",
        "plc-card",
        "wire",
        "cable",
        "device-tag",
        "wire-tag",
        "terminal",
        "reference",
        "cable-reference",
        "contact-place",
        "panel-device",
        "rail",
        "trunking",
        "cut-out",
        "wire-end",
        "typed-text",
        "location-box",
        "jumper-bar",
        "empty-place",
    ];
    let called = |d: &ecad_model::Document, t: &Target| -> Option<&'static str> {
        use ecad_model::objects::panel::PanelItemKind;
        Some(match t.kind {
            ObjectKind::Device if t.plc_slot => "plc-card",
            ObjectKind::Device if !t.drawn && t.representation.is_some() => "device",
            ObjectKind::Wire if t.conductor.is_some() => "wire",
            ObjectKind::Cable => "cable",
            ObjectKind::Text if t.free_text => "typed-text",
            ObjectKind::Text if t.component.is_some() => "device-tag",
            ObjectKind::Text if t.conductor.is_some() => "wire-tag",
            ObjectKind::TerminalBlock if t.jumper_bar.is_some() => "jumper-bar",
            ObjectKind::TerminalBlock if ecad_electrical::connectors::connector_of(d, t.component?).is_none() => "terminal",
            ObjectKind::Aid if t.arrow.is_some() => "reference",
            ObjectKind::Aid => "location-box",
            ObjectKind::Reference if t.cable.is_some() => "cable-reference",
            ObjectKind::Reference if t.component.is_some() => "contact-place",
            ObjectKind::Footprint => "panel-device",
            ObjectKind::PanelItem => match d.panel_items().get(&t.panel_item?)?.kind {
                PanelItemKind::Rail { .. } => "rail",
                PanelItemKind::Trunking { .. } => "trunking",
                PanelItemKind::CutOut { .. } => "cut-out",
                _ => return None,
            },
            ObjectKind::WireEnd => "wire-end",
            ObjectKind::EmptyPage => "empty-place",
            _ => return None,
        })
    };
    for page in d.page_order().to_vec() {
        h.state_mut().show_page(page).unwrap();
        h.run_steps(4);
        // Between the ribbon and the bottom bar: nearer to one, the wheel stands off the pointer.
        let (sheet, slots) = (h.state().cad.canvas.rect.unwrap(), h.state().shell.slots.unwrap());
        let wide = eframe::egui::Rect::from_x_y_ranges(sheet.x_range(), slots.ribbon.bottom()..=slots.status.top());
        // Off the middle of a line too, where its number does not stand.
        let places: Vec<(f64, f64)> = {
            let doc = h.state().cad.session.doc().unwrap();
            let boxes = doc.model.iter().map(|e| ecad_canvas::doc::entity_bounds(doc, e, 0));
            boxes.flat_map(|b| [0.5, 0.3, 0.0].map(|k| (b.min.x + (b.max.x - b.min.x) * k, b.min.y + (b.max.y - b.min.y) * k))).collect()
        };
        for (x, y) in places {
            let Ok(t) = ecad_engine::pointer::kind::under_cursor(&h.state().cad.session, ecad_canvas::geom::Vec2::new(x, y)) else { continue };
            let Some(name) = called(&d, &t).filter(|n| left.contains(n)) else { continue };
            // Where the whole wheel has room beside the object.
            let p = screen(&h, x, y);
            if !wide.shrink2(eframe::egui::vec2(240.0, 170.0)).contains(p) {
                continue;
            }
            for pressed in [true, false] {
                h.event(Event::PointerMoved(p));
                h.event(Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
                h.run_steps(2);
            }
            let Some(open) = h.state().shell.tools.wheel.as_ref() else { continue };
            assert!(open.slots.iter().flatten().count() >= 3, "{name}: {}", open.target.name);
            let c = open.widget.center;
            h.event(Event::PointerMoved(c));
            h.run_steps(20);
            let _ = crate::pages::project_panel::take(&h, &deltas, &format!("whole-{name}.png"));
            if let Some(dir) = crate::pages::project_panel::shots() {
                std::fs::write(dir.join(format!("whole-{name}.txt")), format!("{} {}", c.x, c.y)).unwrap();
            }
            left.retain(|n| *n != name);
            h.state_mut().shell.tools.wheel = None;
            h.run_steps(2);
        }
    }
    assert!(left.is_empty(), "the demo has no {left:?} with room for a wheel");
}
