//! A device on a panel layout page moved as a person moves it: a click takes the whole of it, **M** and the ribbon's Move
//! carry it along its rail by what is typed or clicked, and what cannot be done says why. The same for a device drawn as a
//! box and for one with a picture from 3D, and a place changed on both sides is asked with both places.

use eframe::egui::{Event, Key, Pos2};
use serde_json::json;

use super::from_3d::Panel;
use super::from_3d::design::{move_to, of};
use crate::canvas::mouse::{doc, head, screen};
use ecad_app::commands::actions;
use ecad_app::commands::ribbon::Run;
use ecad_app::panels::questions_from_3d::UPDATE as TAKE;
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::panel::{LABEL_LAYER, PANEL_DERIVED, footprint_of};
use ecad_model::objects::panel::FacePt;

/// `-K01` as a box, or with a picture from 3D that has lines in it.
fn panel(from_3d: bool) -> Panel {
    if !from_3d {
        let mut p = Panel::new();
        layout_page(&mut p);
        return p;
    }
    let (mut p, mut d) = Panel::linked();
    let k = p.k[0];
    of(&mut d, k)["lines"] = json!([{"path": [[500, 1000], [4000, 1000]]}, {"path": [[500, 2000], [4000, 2000]]}]);
    p.send(&d);
    p.press();
    assert!(!p.asks());
    layout_page(&mut p);
    p
}

fn layout_page(p: &mut Panel) {
    let page = doc(&mut p.h).pages().iter().find(|(_, x)| x.kind.enclosure().is_some()).map(|(id, _)| *id).unwrap();
    p.h.state_mut().choose_workspace(Workspace::Panels);
    p.h.state_mut().shell.state.set_tab(Tab::Layout);
    p.h.state_mut().show_page(page).unwrap();
    p.settle();
    p.h.state_mut().fit_sheet();
    p.h.run_steps(5);
}

fn page_point(p: &mut Panel, dx: f64, dy: f64) -> [f64; 2] {
    let d = doc(&mut p.h);
    let f = footprint_of(&d, p.k[0]).unwrap();
    let page = d.representations()[&f.rep].page;
    let enclosure = d.enclosures().values().next().unwrap();
    let at = FacePt::new(f.place.at.x.0 + dx, f.place.at.y.0 + dy);
    let q = ecad_electrical::panel::layout::layout(&d, page, enclosure).unwrap().to_page(f.place.face, at).unwrap();
    [q.x, q.y]
}

/// Where the point `dx`, `dy` from the middle of `-K01` is on the screen.
fn on_k01(p: &mut Panel, dx: f64, dy: f64) -> Pos2 {
    let [x, y] = page_point(p, dx, dy);
    screen(&p.h, x, y)
}

fn click(p: &mut Panel, dx: f64, dy: f64) {
    let at = on_k01(p, dx, dy);
    crate::common::click(&mut p.h, at);
    p.h.run_steps(3);
}

/// `keys` one after the other, each in a frame of its own; what is no name of a key is typed.
fn keys(p: &mut Panel, keys: &[&str]) {
    for k in keys {
        match *k {
            "Tab" => p.h.key_press(Key::Tab),
            "Enter" => p.h.key_press(Key::Enter),
            "M" => p.h.key_press(Key::M),
            text => p.h.event(Event::Text(text.into())),
        }
        p.h.run_steps(2);
    }
}

fn running(p: &Panel) -> Option<String> {
    p.h.state().cad.session.running.as_ref().map(|r| r.id.clone())
}

fn select_k01(p: &mut Panel) {
    // The left edge of the box, and of the picture.
    click(p, -22.5, 15.0);
    assert!(!p.h.state().cad.session.selection().is_empty(), "a click takes the device");
}

#[test]
fn a_click_takes_the_whole_device() {
    for from_3d in [false, true] {
        let mut p = panel(from_3d);
        select_k01(&mut p);
        let selected = p.h.state().cad.session.selection().len();
        let target = p.h.state_mut().target_from_selection().unwrap();
        assert_eq!(target.component, Some(p.k[0]));
        assert_eq!(selected, target.handles.len(), "every line of it, from 3D: {from_3d}");
        assert!(!from_3d || selected > 3, "its picture has lines");
        // Near enough that most of it is clear of any line.
        let [x, y] = page_point(&mut p, 0.0, 0.0);
        let _ =
            p.h.state_mut().cad.session.state_mut().unwrap().set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(x, y), height: 40.0 });
        p.h.run_steps(3);
        for (dx, dy) in [(-11.0, 21.0), (13.0, 9.0), (-15.0, -23.0), (7.0, -31.0), (17.0, 33.0)] {
            p.h.state_mut().cad.session.set_selection(Vec::new());
            click(&mut p, dx, dy);
            assert_eq!(p.h.state().cad.session.selection().len(), selected, "clicked at {dx}, {dy}, from 3D: {from_3d}");
        }
    }
}

/// A person clicks the middle, where the tag stands.
#[test]
fn a_click_on_the_tag_takes_the_device_and_the_next_one_the_tag() {
    for from_3d in [false, true] {
        let mut p = panel(from_3d);
        let k = p.k[0];
        let tag = {
            let d = p.h.state().cad.session.doc().unwrap().clone();
            let is_tag =
                |e: &&std::sync::Arc<ecad_canvas::doc::Entity>| matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "-K01");
            let e = d.model.iter().find(|e| is_tag(e) && e.common.layer == LABEL_LAYER).unwrap();
            let b = ecad_canvas::doc::entity_bounds(&d, e, 0);
            (e.handle, b.center())
        };
        let at = screen(&p.h, tag.1.x, tag.1.y);
        crate::common::click(&mut p.h, at);
        let whole = p.h.state().cad.session.selection();
        assert!(!whole.contains(&tag.0) && whole.len() > 1, "the device, from 3D: {from_3d}: {whole:?}");
        assert_eq!(p.h.state_mut().target_from_selection().unwrap().component, Some(k));
        p.h.run_steps(60);
        crate::common::click(&mut p.h, at);
        assert_eq!(p.h.state().cad.session.selection(), [tag.0], "then its tag");
        let before = head(&mut p.h);
        let target = p.h.state_mut().target_from_selection();
        p.h.state_mut().run_action(actions::find("edit.delete").unwrap(), target.as_ref(), None).unwrap();
        p.h.run_steps(3);
        assert_eq!(head(&mut p.h), before + 1, "a tag may be deleted");
        assert!(footprint_of(&doc(&mut p.h), k).is_some(), "the device stays");
    }
}

/// Its outline and its centre line are one thing, also clicked between them.
#[test]
fn a_rail_is_one_thing() {
    let mut p = panel(false);
    for dy in [0.0, 9.0, 17.5] {
        click(&mut p, 50.0, dy);
        let selected = p.h.state().cad.session.selection();
        let t = p.h.state_mut().target_from_selection().unwrap();
        assert_eq!(t.kind, ecad_electrical::devices::kinds::ObjectKind::PanelItem);
        assert!(selected.len() > 1 && selected.len() == t.handles.len(), "clicked {dy} from its middle: {selected:?}");
    }
}

#[test]
fn the_move_key_takes_a_device_along_its_rail_by_the_millimetres_typed() {
    for from_3d in [false, true] {
        let mut p = panel(from_3d);
        select_k01(&mut p);
        let before = head(&mut p.h);
        keys(&mut p, &["M"]);
        assert_eq!(running(&p).as_deref(), Some("panelmove"), "from 3D: {from_3d}");
        click(&mut p, 0.0, 0.0);
        keys(&mut p, &["3", "Tab", "0", "Enter"]);
        assert!((p.x(0) - 103.0).abs() < 1e-9, "3 mm on the plate, whatever the page's scale: {} (from 3D: {from_3d})", p.x(0));
        assert_eq!(head(&mut p.h), before + 1, "one step");
        assert!(running(&p).is_none());
        let place = footprint_of(&doc(&mut p.h), p.k[0]).unwrap().place;
        assert!(place.rail.is_some() && place.at.y.0 == 600.0, "still on its rail: {place:?}");
    }
}

#[test]
fn the_ribbons_move_asks_what_to_move_when_nothing_is_selected() {
    let mut p = panel(false);
    p.h.state_mut().ribbon_run(Run::Action("panel.move"));
    p.h.run_steps(3);
    assert_eq!(running(&p).as_deref(), Some("panelmove"));
    click(&mut p, 0.0, 0.0);
    click(&mut p, 0.0, 0.0);
    click(&mut p, 30.0, 0.0);
    // By clicks it goes as the grid and the points of the drawing hold them.
    assert!((p.x(0) - 130.0).abs() <= 5.0, "{}", p.x(0));
}

#[test]
fn a_move_of_nothing_says_so() {
    let mut p = panel(true);
    select_k01(&mut p);
    let before = head(&mut p.h);
    keys(&mut p, &["M"]);
    click(&mut p, 0.0, 0.0);
    click(&mut p, 0.0, 0.0);
    assert_eq!(head(&mut p.h), before);
    let r = &p.h.state().shell.tools.intent.refusal;
    assert!(r.as_ref().is_some_and(|r| r.why == "-K01 is already there."), "the line over the page says so: {r:?}");
}

#[test]
fn the_plain_edits_of_a_device_are_its_own_or_say_why_not() {
    let mut p = panel(true);
    let run = |p: &mut Panel, id: &str| {
        select_k01(p);
        let target = p.h.state_mut().target_from_selection();
        let r = p.h.state_mut().run_action(actions::find(id).unwrap(), target.as_ref(), None).map_err(|e| e.to_string());
        let started = running(p);
        p.h.state_mut().cad.session.cancel();
        (r, started)
    };
    let before = head(&mut p.h);
    assert_eq!(run(&mut p, "edit.move"), (Ok(()), Some("panelmove".into())));
    for id in ["edit.mirror", "edit.mirror_y", "edit.delete", "edit.duplicate"] {
        assert_eq!(run(&mut p, id), (Err(PANEL_DERIVED.into()), None), "{id}");
    }
    assert_eq!(head(&mut p.h), before);
    let _ = run(&mut p, "edit.rotate");
    let turned = footprint_of(&doc(&mut p.h), p.k[0]).unwrap().place;
    assert!(turned.turn.is_sideways(), "Rotate turns it: {turned:?}");
}

/// The drawing's own MOVE, typed, does not reach what is drawn from the records: it says that nothing was changed.
#[test]
fn the_drawings_own_move_says_that_nothing_was_changed() {
    let mut p = panel(true);
    select_k01(&mut p);
    let before = head(&mut p.h);
    p.h.state_mut().cad.session.start("move").unwrap();
    p.h.run_steps(2);
    click(&mut p, 0.0, 0.0);
    keys(&mut p, &["3", "Tab", "0", "Enter"]);
    assert_eq!((head(&mut p.h), p.x(0)), (before, 100.0));
    let log = &p.h.state().cad.session.log;
    assert!(log.iter().any(|l| l.contains("on a locked layer")), "the command history says so: {log:?}");
}

/// Moved here by hand and to another place in 3D: both places are shown, and the one chosen is taken.
#[test]
fn a_device_moved_by_hand_and_in_3d_is_asked_with_both_places() {
    for (answer, x) in [("as in ecad", 103.0), ("as in 3d", 140.0)] {
        let mut p = panel(true);
        let mut d = p.design();
        select_k01(&mut p);
        keys(&mut p, &["M"]);
        click(&mut p, 0.0, 0.0);
        keys(&mut p, &["3", "Tab", "0", "Enter"]);
        assert!((p.x(0) - 103.0).abs() < 1e-9);
        let k = p.k[0];
        move_to(&mut d, k, 140.0);
        p.send(&d);
        p.press();
        assert!(p.asks(), "it was moved on both sides");
        assert!(p.says("Moved on both sides"));
        assert!(p.says("103") && p.says("140"), "both places");
        p.answer(0, answer);
        p.press_in_dialog(TAKE);
        assert!(!p.asks());
        assert!((p.x(0) - x).abs() < 1e-9, "{answer}: {}", p.x(0));
    }
}

/// The preview's box on the page, and the box -K01 then has: a hand drifts off the rail, and the device does not.
#[test]
fn the_preview_stands_where_the_device_lands() {
    for from_3d in [false, true] {
        let mut p = panel(from_3d);
        select_k01(&mut p);
        keys(&mut p, &["M"]);
        click(&mut p, 0.0, 0.0);
        let [x, y] = page_point(&mut p, 10.0, -5.0);
        let shown = p.h.state().cad.session.preview(ecad_canvas::geom::Vec2::new(x, y));
        let outline = shown.iter().find_map(|e| if let ecad_canvas::doc::EntityKind::LwPolyline(l) = &e.kind { Some(l) } else { None });
        let shown = outline.expect("the box it moves to").clone();
        assert_eq!(shown.vertices.len(), 4);
        let before = page_point(&mut p, 0.0, 0.0);
        click(&mut p, 10.0, -5.0);
        let after = page_point(&mut p, 0.0, 0.0);
        assert!((after[0] - before[0]).abs() > 1e-6 && (after[1] - before[1]).abs() < 1e-9, "it moved along its rail: {before:?} {after:?}");
        let n = shown.vertices.len() as f64;
        let middle = shown.vertices.iter().fold([0.0, 0.0], |m, v| [m[0] + v.p.x / n, m[1] + v.p.y / n]);
        assert!(
            (middle[0] - after[0]).abs() < 1e-6 && (middle[1] - after[1]).abs() < 1e-6,
            "shown at {middle:?}, landed at {after:?}, from 3D: {from_3d}"
        );
    }
}

#[test]
fn the_tip_of_a_device_names_it_and_shows_no_id() {
    let mut p = panel(true);
    p.h.state_mut().hover.delay = 0.0;
    let at = on_k01(&mut p, -22.5, 15.0);
    p.h.event(Event::PointerMoved(at));
    p.h.run_steps(4);
    let lines: Vec<String> = p.h.state().hover_lines().expect("a tip").iter().map(|l| l.text.clone()).collect();
    assert_eq!(lines[0], "Device -K01");
    let id = p.k[0].hex();
    assert!(lines.iter().all(|l| !l.contains(&id)), "{lines:?}");
}

/// Layout ▸ Modify ▸ Copy with a device selected takes it, asks for the new device by name, and puts it where it is typed.
#[test]
fn copy_in_the_modify_list_makes_another_device_beside_the_selected_one() {
    let mut p = panel(false);
    select_k01(&mut p);
    let layout = ecad_app::commands::ribbon::all().filter(|g| g.caption == "Modify").flat_map(|g| g.buttons);
    let runs: Vec<_> = layout.filter(|b| matches!(b.run, Run::Action("panel.copy" | "panel.array"))).map(|b| b.label).collect();
    assert_eq!(runs, ["Copy", "Array on panel"]);
    let (before, devices) = (head(&mut p.h), doc(&mut p.h).devices().len());
    p.h.state_mut().start_tool(actions::find("panel.copy").unwrap());
    p.h.run_steps(3);
    let prompt = p.h.state().cad.session.current_prompt().map(|x| x.display()).unwrap_or_default();
    assert!(prompt.starts_with("Make -K") && prompt.contains(", a copy of -K01?"), "{prompt}");
    keys(&mut p, &["Enter"]);
    click(&mut p, 0.0, 0.0);
    keys(&mut p, &["60", "Tab", "0", "Enter"]);
    let d = doc(&mut p.h);
    assert_eq!((head(&mut p.h), d.devices().len()), (before + 1, devices + 1));
    let first = footprint_of(&d, p.k[0]).unwrap();
    let new = ecad_electrical::panel::footprints(&d, *d.enclosures().keys().next().unwrap())
        .into_iter()
        .find(|f| (f.place.at.x.0 - first.place.at.x.0 - 60.0).abs() < 1e-6 && f.place.at.y == first.place.at.y);
    assert!(new.is_some_and(|f| f.device != p.k[0]), "60 mm to the right of the first");
}
