//! The symbol builder's smart options and its three sides, in the app at 1920 × 1080: ready-drawn contacts, a part that repeats, positions
//! that a click on a contact closes, and the panel side (screenshots only when `ECAD_TESTER_SHOTS` names a folder).

use ecad_app::library::draft::{Draft, Picked};
use ecad_app::library::sides::{self, Side};
use ecad_app::library::smart::Role;
use ecad_app::library::{details, works};
use ecad_model::objects::behaviour::{FunctionKind, Spring, Springs};
use ecad_model::objects::devices::PoleKind;
use ecad_model::objects::panel::{CutOutShape, Mounting};
use ecad_model::{DeviceEdge, Primitive, Pt};
use egui_kittest::kittest::{NodeT, Queryable};

use super::symbol_builder::{H, click_at, fill, press_save, shell};
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use crate::pages::project_panel::{doc, head};

thread_local! {
    /// What the renderer of this test's window was given, for a picture of it.
    static DELTAS: Deltas = Deltas::default();
}

/// A picture of the window, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
fn shot(h: &mut H, name: &str) {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    h.run_steps(6);
    let _ = DELTAS.with(|d| crate::canvas::mouse::shot(h, d, &out.join(format!("{name}.png"))));
}

fn new_symbol() -> H {
    let mut h = shell(crate::pages::project_panel::shots().map(|_| DELTAS.with(Clone::clone)));
    h.state_mut().new_symbol();
    h.run_steps(4);
    h
}

fn draft(h: &mut H) -> &mut Draft {
    &mut h.state_mut().library.builder.as_mut().expect("the builder").draft
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(4);
    h.get_by_id(id).click();
    h.run_steps(3);
}

/// The tab of a side, by its words.
fn side(h: &mut H, side: Side) {
    let main = h.state().shell.slots.unwrap().main;
    let tabs = h.query_all_by_label(side.words()).filter_map(|t| t.accesskit_node().bounding_box().map(|_| t.rect().center()));
    let to = tabs.filter(|c| main.contains(*c)).min_by(|a, b| a.y.total_cmp(&b.y)).expect("its tab");
    click_at(h, to);
    h.run_steps(3);
    assert_eq!(h.state().library.builder.as_ref().unwrap().side, side);
}

fn name_it(h: &mut H, name: &str, key: &str, prefix: &str) {
    side(h, Side::Symbol);
    draft(h).add_slot("tag", Pt::new(-15.0, 0.0)).unwrap();
    for (field, text) in [(details::NAME, name), (details::KEY, key), (details::PREFIX, prefix)] {
        h.get_by_id(field).scroll_to_me();
        h.run_steps(3);
        fill(h, field, text);
    }
    h.run_steps(3);
}

fn labels(h: &mut H) -> Vec<String> {
    draft(h).made().points.iter().filter_map(|p| p.label.as_ref().map(ToString::to_string)).collect()
}

#[test]
fn a_plain_symbol_shows_two_buttons_and_is_drawn_as_it_always_was() {
    let mut h = new_symbol();
    draft(&mut h).add_graphic(Primitive::Line { a: Pt::new(0.0, 0.0), b: Pt::new(0.0, 5.0) });
    draft(&mut h).add_point(Pt::new(0.0, 5.0)).unwrap();
    h.run_steps(3);
    assert!(h.query_by_id(sides::ADD_CONTACTS).is_some() && h.query_by_id(sides::ADD_REPEAT).is_some());
    for field in [sides::MORE, sides::ALLOWED, sides::ROLE, sides::POSITIONS] {
        assert!(h.query_by_id(field).is_none(), "{field} is not asked of a plain symbol");
    }
    let d = draft(&mut h);
    assert_eq!((d.made().graphics, d.made().points), (d.shape.graphics.clone(), d.shape.points.clone()));
    shot(&mut h, "smart-1-plain");
}

#[test]
fn a_switch_1_0_2_is_made_with_clicks_and_the_project_knows_how_it_works() {
    let mut h = new_symbol();
    press(&mut h, sides::ADD_CONTACTS);
    press(&mut h, sides::MORE);
    press(&mut h, sides::MORE);
    press(&mut h, sides::FEWER);
    assert_eq!(labels(&mut h), ["13", "14", "23", "24"], "added and taken away at the end");
    side(&mut h, Side::Works);
    press(&mut h, "library.works.is.switch");
    press(&mut h, "library.works.ready.1");
    // At rest in 0: a third contact is made one that is closed there, with one click.
    side(&mut h, Side::Symbol);
    press(&mut h, sides::MORE);
    side(&mut h, Side::Works);
    let at_rest = h.state().library.builder.as_ref().unwrap().position;
    assert_eq!(at_rest, 1, "it opens at rest");
    press(&mut h, "library.works.contact.3");
    h.state_mut().library.builder.as_mut().unwrap().position = 2;
    h.run_steps(2);
    press(&mut h, "library.works.contact.3");
    shot(&mut h, "smart-5-works");
    assert_eq!(labels(&mut h), ["13", "14", "23", "24", "31", "32"]);
    draft(&mut h).shape.works.positions[2].back = Some(1);
    name_it(&mut h, "Hand off auto", "hoa", "S");
    shot(&mut h, "smart-2-contacts");
    let before = head(&mut h);
    press_save(&mut h);
    h.run_steps(4);
    assert!(h.state().library.builder.is_none(), "saved");
    let d = doc(&mut h);
    let v = ecad_electrical::symbols::project::project_by_key(&d, "hoa").expect("in the project");
    let main = &d.definitions()[&v.id].behaviour.main;
    assert_eq!(main.kind, Some(FunctionKind::Selector));
    let names: Vec<String> = main.figures.position_names.iter().map(ToString::to_string).collect();
    assert_eq!((names, main.figures.rest, main.figures.positions), (["1", "0", "2"].map(String::from).to_vec(), Some(1), None));
    assert_eq!(main.figures.springs, Some(Springs::Back(vec![Spring { from: 2, to: 1 }])));
    let ways: Vec<(PoleKind, Vec<u32>)> = main.ways.iter().map(|w| (w.pole, w.closed_in.clone())).collect();
    assert_eq!(ways, [(PoleKind::No, vec![0]), (PoleKind::No, vec![2]), (PoleKind::Nc, vec![1])]);
    assert_eq!(head(&mut h), before + 1, "one step to undo");
    // Opened again it has the options it was made with, and saving it as it is changes nothing.
    h.state_mut().edit_symbol(v.id, None).unwrap();
    h.run_steps(4);
    assert!(!draft(&mut h).changed());
    let works = draft(&mut h).shape.works.clone();
    assert_eq!((works.is, works.positions.len(), works.positions[2].back, works.rest), (Some(works::Is::Switch), 3, Some(1), 1));
    assert_eq!(draft(&mut h).shape.contacts.as_ref().map(|c| c.list.len()), Some(3));
}

#[test]
fn a_click_on_a_contact_is_one_step_to_undo() {
    let mut h = new_symbol();
    press(&mut h, sides::ADD_CONTACTS);
    side(&mut h, Side::Works);
    press(&mut h, "library.works.is.switch");
    let before = draft(&mut h).shape.clone();
    press(&mut h, "library.works.contact.1");
    assert_ne!(draft(&mut h).shape.contacts, before.contacts);
    h.event(eframe::egui::Event::PointerMoved(h.get_by_id("library.works.contact.1").rect().center()));
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::Z);
    h.run_steps(3);
    assert_eq!(draft(&mut h).shape, before);
}

#[test]
fn save_waits_while_a_contact_never_changes_and_says_which() {
    let mut h = new_symbol();
    press(&mut h, sides::ADD_CONTACTS);
    works::set_ready(&mut draft(&mut h).shape, works::Ready::OffBetween);
    name_it(&mut h, "Hand off auto", "hoa", "S");
    works::click(&mut draft(&mut h).shape, 0, 0);
    h.run_steps(3);
    side(&mut h, Side::Works);
    assert!(h.get_by_id(details::SAVE).accesskit_node().is_disabled());
    assert!(h.query_by_label_contains("Contact 1 never changes").is_some());
}

/// A fuse under a busbar: the fuse and its terminal repeat, the busbar lies between, and the feed is there once.
fn bank(h: &mut H) {
    let line = |a: (f64, f64), b: (f64, f64)| Primitive::Line { a: Pt::new(a.0, a.1), b: Pt::new(b.0, b.1) };
    let fuse = [(-1.0, -2.5), (1.0, -2.5), (1.0, 2.5), (-1.0, 2.5)].map(|(x, y)| Pt::new(x, y)).to_vec();
    let d = draft(h);
    d.add_graphic(line((0.0, 10.0), (0.0, 5.0)));
    d.add_graphic(line((0.0, 5.0), (0.0, -5.0)));
    d.add_graphic(Primitive::Polyline { vertices: fuse, closed: true, bulges: Default::default() });
    d.add_graphic(line((0.0, 5.0), (10.0, 5.0)));
    d.add_point(Pt::new(0.0, 10.0)).unwrap();
    d.set_label(0, "L");
    d.add_point(Pt::new(0.0, -5.0)).unwrap();
    // The fuse, its lead and its terminal.
    d.selected = [1, 2, 5].into();
    h.run_steps(3);
}

#[test]
fn a_fuse_bank_is_drawn_once_and_repeats() {
    let mut h = new_symbol();
    bank(&mut h);
    press(&mut h, sides::ADD_REPEAT);
    assert_eq!(draft(&mut h).shape.roles.graphics, [None, Some(Role::Repeats), Some(Role::Repeats), Some(Role::Between)], "the busbar was found");
    press(&mut h, "library.smart.count.more");
    h.run_steps(3);
    assert_eq!(labels(&mut h), ["L", "1", "2", "3"]);
    draft(&mut h).select(Picked::Graphic(3));
    h.run_steps(3);
    assert!(h.query_by_id(sides::ROLE).is_some(), "what is picked can be changed");
    h.get_by_id(sides::ROLE).scroll_to_me();
    shot(&mut h, "smart-3-repeat");
    name_it(&mut h, "Fuse bank", "bank", "F");
    press_save(&mut h);
    h.run_steps(4);
    let d = doc(&mut h);
    let v = ecad_electrical::symbols::project::project_by_key(&d, "bank").expect("in the project");
    assert_eq!(d.definitions()[&v.id].connection_points.len(), 4);
    let stored = d.definitions()[&v.id].smart.clone().expect("it is stored as it was drawn once");
    assert_eq!((stored.points.len(), stored.repeat.map(|r| r.count)), (2, Some(3)));
    assert!(d.definitions()[&v.id].behaviour.is_empty(), "nobody said how it works");
}

#[test]
fn the_panel_side_has_every_terminal_and_is_saved_with_the_symbol() {
    let mut h = new_symbol();
    press(&mut h, sides::ADD_CONTACTS);
    press(&mut h, sides::MORE);
    side(&mut h, Side::Panel);
    for i in 0..4 {
        assert!(h.query_by_id(&format!("library.panel.terminal.{i}")).is_some(), "terminal {i}");
    }
    press(&mut h, "library.panel.terminal.3");
    let front = h.get_by_id("library.panel.front").rect();
    click_at(&mut h, front.center());
    h.run_steps(3);
    assert_eq!(draft(&mut h).shape.stands.seats.len(), 4, "the others keep where they were shown");
    shot(&mut h, "smart-4-panel-blank");
    let d = draft(&mut h);
    let points = d.made().points;
    (d.shape.stands.mounting, d.shape.stands.width) = (Some(Mounting::Door), Some(28.0));
    d.shape.stands.put_last(&points, 3, DeviceEdge::Right);
    name_it(&mut h, "Lit button", "lit", "S");
    h.run_steps(3);
    assert!(h.get_by_id(details::SAVE).accesskit_node().is_disabled(), "a width with no height is no size");
    let stands = &mut draft(&mut h).shape.stands;
    (stands.height, stands.depth, stands.behind) = (Some(35.0), Some(12.0), Some(48.0));
    stands.hole = CutOutShape::read("22.5");
    side(&mut h, Side::Panel);
    shot(&mut h, "smart-4-panel");
    press_save(&mut h);
    h.run_steps(4);
    let d = doc(&mut h);
    let v = ecad_electrical::symbols::project::project_by_key(&d, "lit").expect("in the project");
    let stored = (*d.definitions()[&v.id].panel).clone();
    assert_eq!(stored.size.map(|s| s.typed()).as_deref(), Some("28x35x12"));
    assert_eq!((stored.mounting, stored.cut_out, stored.seats.len()), (Some(Mounting::Door), CutOutShape::read("22.5"), 4));
    let (id, name) = (v.id, v.def.name.clone());
    h.state_mut().edit_symbol(id, None).unwrap();
    h.run_steps(3);
    assert_eq!(draft(&mut h).shape.stands.stored(&points), stored, "{name} opens as it was saved");
    side(&mut h, Side::Symbol);
    h.get_by_id(details::DRAWN_FOR).scroll_to_me();
    draft(&mut h).drawn_for = ecad_model::DrawnFor::SingleLine;
    h.run_steps(3);
    shot(&mut h, "smart-5-drawn-for");
}

/// A placed switch is changed in Properties: which contacts stand here, and where one is closed. A bank draws one more.
#[test]
fn a_placed_symbol_is_changed_in_properties() {
    use serde_json::json;
    let mut h = shell(crate::pages::project_panel::shots().map(|_| DELTAS.with(Clone::clone)));
    let run = |h: &mut H, cmd: &str, p: serde_json::Value| h.state_mut().cad.run(cmd, p).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    let common = |key: &str, prefix: &str| json!({"name": key, "key": key, "slots": [{"text": "tag", "at": [-15, 0]}], "defaults": {"prefix": prefix, "join": "device"}});
    let way = |n: usize, at: u32| json!({"pole": "no", "points": [format!("c{n}-1"), format!("c{n}-2")], "closed_in": [at]});
    let mut switch = common("hoa", "S");
    switch.as_object_mut().unwrap().extend(
        json!({"graphics": [], "points": [], "smart": {"contacts": {"at": [0, 0], "spacing": 10, "worked_by": "turn"}},
            "behaviour": {"main": {"kind": "selector", "figures": {"position_names": ["1", "0", "2"], "rest": 1}, "ways": [way(1, 0), way(2, 2)]}}})
        .as_object()
        .unwrap()
        .clone(),
    );
    let mut bank = common("bank", "F");
    bank.as_object_mut().unwrap().extend(
        json!({"graphics": [{"graphic": {"kind": "line", "a": [0, 5], "b": [0, -5]}, "more": "repeats"}],
            "points": [{"key": "1", "at": [0, 5], "more": "repeats"}, {"key": "2", "at": [0, -5], "more": "repeats"}],
            "smart": {"repeat": {"spacing": 10, "allowed": {"fewest": 1, "most": 4}, "count": 3}}})
        .as_object()
        .unwrap()
        .clone(),
    );
    run(&mut h, "symbolnew", switch);
    run(&mut h, "symbolnew", bank);
    run(&mut h, "place", json!({"symbol": "hoa", "at": [120, 150], "tag": "-S91"}));
    run(&mut h, "place", json!({"symbol": "bank", "at": [180, 150], "tag": "-F91"}));
    let copy = |h: &mut H, tag: &str| {
        let d = doc(h);
        let (id, _) = d.devices().iter().find(|(_, x)| x.tag.text().is_some_and(|t| t.as_str() == tag)).unwrap();
        d.representations_of(ecad_model::Subject::Device(*id)).next().unwrap().0
    };
    let select = |h: &mut H, rep| {
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.state_mut().open_inspector();
        crate::inspector::tabs::only(h, ecad_app::shell::cards::Card::Symbol);
        h.run_steps(6);
    };
    let points = |h: &mut H, rep| {
        let d = doc(h);
        d.points_of_symbol(&d.representations()[&rep]).len()
    };
    let s = copy(&mut h, "-S91");
    select(&mut h, s);
    press(&mut h, "ecad.inspector.draws.contact.1.in.2");
    let said = doc(&mut h);
    let ecad_model::Subject::Device(device) = said.representations()[&s].subject else { panic!() };
    assert_eq!(said.devices()[&device].behaviour.as_ref().unwrap().main.closed_in, [(1, vec![0, 2])].into());
    shot(&mut h, "properties-switch");
    press(&mut h, "ecad.inspector.draws.contact.2");
    assert_eq!(points(&mut h, s), 2);
    let f = copy(&mut h, "-F91");
    select(&mut h, f);
    press(&mut h, "ecad.inspector.draws.more");
    assert_eq!(points(&mut h, f), 8);
    shot(&mut h, "properties-bank");
    let before = head(&mut h);
    press(&mut h, "ecad.inspector.draws.more");
    assert_eq!(head(&mut h), before, "four is the most there may be");
}
