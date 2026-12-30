//! "Panels ▸ Manage" in `docs/user/panel-layout.md`: the enclosures, what is in the one picked, and the ribbon's group for each,
//! on the demo.

use crate::canvas::mouse::{Deltas, shot};
use crate::common::ById;
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo, greyed_in, press_in};
use ecad_app::shell::{Tab, Workspace};
use ecad_electrical::panel;
use ecad_model::objects::panel::PanelItemKind;
use ecad_model::{DeviceId, EnclosureId, PanelItemId};
use eframe::egui::accesskit::Role;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn manage(h: &mut H) {
    h.state_mut().choose_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
}

fn run(h: &mut H, cmd: &str, params: serde_json::Value) -> serde_json::Value {
    let done = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    done
}

/// The enclosure of `+CP1`, its first rail and a device that stands on it.
fn cp1(h: &mut H) -> (EnclosureId, PanelItemId, DeviceId, String) {
    let d = doc(h);
    let e = *d.enclosures().iter().find(|(_, e)| panel::checks::code(&d, e) == "+CP1").expect("+CP1 has an enclosure").0;
    let on: Vec<_> = panel::footprints(&d, e).into_iter().filter(|f| f.place.rail.is_some()).collect();
    let f = on.first().expect("a device on a rail");
    let tag = ecad_electrical::devices::tags::tag_of(&d, f.device).unwrap().to_string();
    (e, f.place.rail.unwrap(), f.device, tag)
}

/// The row of a list that starts with `first`.
fn row<'a>(h: &'a H, first: &str) -> egui_kittest::Node<'a> {
    let named = |l: String| l.split(", ").next() == Some(first);
    let found = h.query_all_by_role(Role::Row).find(|n| n.accesskit_node().label().is_some_and(named));
    found.unwrap_or_else(|| panic!("the row {first}"))
}

fn pick(h: &mut H, first: &str) {
    row(h, first).click();
    h.run_steps(4);
}

/// Pick the row of Contents that starts with `first`, wherever it is in the list.
fn pick_content(h: &mut H, first: &str) {
    search(h, first);
    pick(h, first);
    search(h, "");
}

/// Type `words` in the search of Contents, in place of what is there.
fn search(h: &mut H, words: &str) {
    h.get_by_label("Search contents").focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.key_press(Key::Backspace);
    if !words.is_empty() {
        h.event(eframe::egui::Event::Text(words.to_string()));
    }
    h.run_steps(4);
}

fn listed(h: &H, first: &str) -> bool {
    h.query_all_by_role(Role::Row).any(|n| n.accesskit_node().label().is_some_and(|l| l.split(", ").next() == Some(first)))
}

fn at(h: &H) -> (Workspace, Tab) {
    let s = h.state().shell_state();
    (s.workspace, s.tab())
}

fn heading_left(h: &H, text: &str, below: f32) -> f32 {
    let drawn = h.output().shapes.iter().filter_map(|c| match &c.shape {
        eframe::egui::Shape::Text(t) if t.galley.text() == text => Some(t.visual_bounding_rect()),
        _ => None,
    });
    let mut found: Vec<_> = drawn.filter(|r| r.top() > below).collect();
    found.sort_by(|a, b| a.top().total_cmp(&b.top()));
    found.first().unwrap_or_else(|| panic!("the heading {text}")).left()
}

/// The menu's item `item`: below the ribbon, which may have a button of the same name.
fn choose(h: &mut H, first: &str, item: &str) {
    row(h, first).click_secondary();
    h.run_steps(4);
    let below = h.state().shell.slots.expect("laid out").ribbon.bottom();
    let named = |l: String| l.split(" (").next() == Some(item);
    let found = h
        .query_all_by_role(Role::Button)
        .rfind(|n| n.rect().top() > below && n.accesskit_node().label().is_some_and(named))
        .unwrap_or_else(|| panic!("{item} is on the menu"));
    found.click();
    h.run_steps(8);
}

/// A click and a double-click on a location stay in Manage and open nothing; its page number opens the page.
#[test]
fn a_double_click_on_a_location_stays_in_manage() {
    let (_tmp, mut h, _) = demo("manage-stays");
    h.ctx.options_mut(|o| o.input_options.max_double_click_delay = 3.0);
    let (e, ..) = cp1(&mut h);
    let page = panel::page_of(&doc(&mut h), e);
    let drawn = h.state().panel.active;
    h.state_mut().set_workspace(Workspace::Panels);
    h.state_mut().shell.state.set_tab(Tab::PanelsManager);
    h.run_steps(6);
    assert!(drawn.is_some() && drawn != page && h.state().panel.active == drawn, "a drawn page is open");
    let on = row(&h, "+CP1").rect();
    let at_left = on.left_center() + eframe::egui::vec2(20.0, 0.0);
    crate::common::click(&mut h, at_left);
    crate::common::click(&mut h, at_left);
    h.run_steps(6);
    assert_eq!((at(&h), h.state().panel.active), ((Workspace::Panels, Tab::PanelsManager), drawn));
    crate::common::click(&mut h, on.right_center() - eframe::egui::vec2(15.0, 0.0));
    h.run_steps(6);
    assert_eq!((at(&h), h.state().panel.active), ((Workspace::Panels, Tab::Layout), page));
}

#[test]
fn the_details_and_the_contents_stand_in_the_order_read() {
    let (_tmp, mut h, _) = demo("manage-order");
    manage(&mut h);
    pick(&mut h, "+CP1");
    let below = h.state().shell.slots.unwrap().ribbon.bottom();
    let left = |h: &H, t: &str| heading_left(h, t, below);
    assert!(left(&h, "Location") < left(&h, "Description") && left(&h, "Description") < left(&h, "Function"));
    assert!(left(&h, "Function") < left(&h, "IP rating"));
    let contents = h.get_by_label("Contents").rect().top();
    let left = |h: &H, t: &str| heading_left(h, t, contents);
    assert!(left(&h, "Item") < left(&h, "Description") && left(&h, "Description") < left(&h, "Kind"));
    assert!(left(&h, "Kind") < left(&h, "Mounted on") && left(&h, "Mounted on") < left(&h, "State"));
}

/// The details in Properties: the description, the location, the function of its layout page, then the sizes.
#[test]
fn the_enclosures_details_have_its_sizes_last() {
    let (_tmp, mut h, _) = demo("manage-details");
    let (e, ..) = cp1(&mut h);
    let page = panel::page_of(&doc(&mut h), e).unwrap();
    run(&mut h, "designationadd", json!({"aspect": "function", "tag": "=LINE7"}));
    run(&mut h, "pageprops", json!({"page": page.hex(), "function": "=LINE7"}));
    manage(&mut h);
    pick(&mut h, "+CP1");
    h.state_mut().open_inspector();
    h.run_steps(6);
    let main = h.state().shell.slots.unwrap().main;
    let top = |h: &H, words: &str| {
        let drawn = h.output().shapes.iter().filter_map(|c| match &c.shape {
            eframe::egui::Shape::Text(t) if t.galley.text() == words => Some(t.visual_bounding_rect()),
            _ => None,
        });
        drawn.filter(|r| r.left() > main.right() - 1.0).map(|r| r.top()).reduce(f32::min).unwrap_or_else(|| panic!("{words} in Properties"))
    };
    let tops = ["Description", "Location", "Function", "W x H x D (mm)"].map(|w| top(&h, w));
    assert!(tops.is_sorted(), "{tops:?}");
    assert!(top(&h, "=LINE7") > tops[1]);
}

/// The search and the chips of Contents leave out the rest, and Detail draws the parts that are on.
#[test]
fn contents_is_filtered_and_detail_shows_what_is_on() {
    let (_tmp, mut h, _) = demo("manage-filter");
    let (.., tag) = cp1(&mut h);
    manage(&mut h);
    pick(&mut h, "+CP1");
    assert!(listed(&h, "Trunking 1") && listed(&h, "Rail 1"));
    h.get_by_label_contains("Rails ").click();
    h.run_steps(4);
    assert!(!listed(&h, "Trunking 1") && listed(&h, "Rail 1"));
    h.get_by_label_contains("Rails ").click();
    search(&mut h, &tag);
    assert!(listed(&h, &tag) && !listed(&h, "Rail 1"));

    let titled =
        |h: &H, words: &str| h.output().shapes.iter().any(|c| matches!(&c.shape, eframe::egui::Shape::Text(t) if t.galley.text().starts_with(words)));
    assert!(titled(&h, "Plate \u{b7} ") && titled(&h, "Door"));
    press_in(&mut h, "Detail", "Plate");
    assert!(!titled(&h, "Plate \u{b7} ") && titled(&h, "Door"));
    press_in(&mut h, "Detail", "Plate");
    assert!(titled(&h, "Plate \u{b7} "));
}

/// Del and Ctrl+D are for the list clicked last: a device picked in Contents goes off the panel and stays in the project, and
/// on a location Del asks about its enclosure.
#[test]
fn the_keys_are_for_the_list_clicked_last() {
    let (_tmp, mut h, _) = demo("manage-keys");
    let (.., device, tag) = cp1(&mut h);
    manage(&mut h);
    pick(&mut h, "+CP1");
    let was = head(&mut h);
    h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    h.run_steps(4);
    assert_eq!((head(&mut h), at(&h).1), (was, Tab::PanelsManager), "an enclosure is not duplicated");
    h.key_press(Key::Delete);
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("Delete +CP1's enclosure").next().is_some());
    h.key_press(Key::Escape);
    h.run_steps(4);

    search(&mut h, &tag);
    pick(&mut h, &tag);
    h.key_press(Key::Delete);
    h.run_steps(6);
    let d = doc(&mut h);
    assert!(d.devices().contains_key(&device) && panel::footprint_of(&d, device).is_none());
    assert_eq!(head(&mut h), was + 1, "one step");
    assert!(greyed_in(&h, "Contents", "Delete") && !greyed_in(&h, "Contents", "Place"), "it is to place now");
    h.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    h.run_steps(6);
    assert!(panel::footprint_of(&doc(&mut h), device).is_some());
}

/// The Contents buttons open the layout page with the thing picked on it, or with the tool that needs a place running.
#[test]
fn a_thing_is_gone_to_copied_and_placed_on_its_layout_page() {
    let (_tmp, mut h, _) = demo("manage-tools");
    let (e, _, device, tag) = cp1(&mut h);
    let page = panel::page_of(&doc(&mut h), e);
    let running = |h: &H| h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase());
    for (group, button, runs) in
        [("Contents", "On panel", None), ("Contents", "Duplicate", Some("panelcopy")), ("Detail", "Gland plate", Some("fittedplate"))]
    {
        manage(&mut h);
        pick(&mut h, "+CP1");
        pick_content(&mut h, &tag);
        press_in(&mut h, group, button);
        assert_eq!((at(&h), h.state().panel.active), ((Workspace::Panels, Tab::Layout), page), "{button}");
        assert_eq!(running(&h).as_deref(), runs, "{button}");
        if runs.is_none() {
            assert!(!h.state().cad.session.selection().is_empty(), "{tag} is selected");
        }
        h.state_mut().cad.session.cancel();
        h.run_steps(3);
    }
    run(&mut h, "removefootprint", json!({"device": device.hex()}));
    manage(&mut h);
    pick(&mut h, "+CP1");
    pick_content(&mut h, &tag);
    press_in(&mut h, "Contents", "Place");
    assert_eq!((at(&h).1, running(&h).as_deref()), (Tab::Layout, Some("placefootprint")));
}

/// The menus do what the ribbon does, to the row they were opened on.
#[test]
fn the_menus_of_a_location_and_of_a_thing_in_its_enclosure() {
    let (_tmp, mut h, _) = demo("manage-menus");
    let (e, ..) = cp1(&mut h);
    run(&mut h, "cutout", json!({"location": "+CP1", "face": "door-outside", "at": [60, 100], "size": "22.5"}));
    let cut_outs = |h: &mut H| {
        let d = doc(h);
        d.panel_items().values().filter(|it| it.enclosure == e && matches!(it.kind, PanelItemKind::CutOut { .. })).count()
    };
    let were = cut_outs(&mut h);
    manage(&mut h);
    pick(&mut h, "+CP1");
    h.get_by_label_contains("Cut-outs ").click();
    h.run_steps(4);
    choose(&mut h, "Cut-out 1", "Delete");
    assert_eq!(cut_outs(&mut h), were - 1);
    choose(&mut h, "+CP1", "Go to its page");
    assert_eq!(at(&h), (Workspace::Panels, Tab::Layout));
}

/// Turn the wheel down over `at`.
fn wheel_down(h: &mut H, at: eframe::egui::Pos2, by: f32) {
    h.hover_at(at);
    let (unit, delta, phase) = (eframe::egui::MouseWheelUnit::Point, eframe::egui::vec2(0.0, -by), eframe::egui::TouchPhase::Move);
    let source = eframe::egui::MouseWheelSource::Wheel;
    h.event(eframe::egui::Event::MouseWheel { unit, delta, phase, modifiers: Modifiers::NONE, source });
    h.run_steps(20);
}

/// The rows of Contents that are whole on the screen, over the card's edge.
fn whole_rows(h: &H) -> Vec<String> {
    let under = h.get_by_label("Search contents").rect().bottom();
    let foot = h.state().shell.slots.unwrap().main.bottom() - 21.0;
    let whole = |r: eframe::egui::Rect| r.top() > under && r.bottom() <= foot && r.height() >= ecad_widgets::tokens::size::ROW_TABLE - 0.5;
    h.query_all_by_role(Role::Row).filter(|n| whole(n.rect())).filter_map(|n| n.accesskit_node().label()).collect()
}

/// Contents has the room the other two panels leave: with pages it shows whole rows and a page bar, else it scrolls in its own
/// card, as the setting for long lists says. The page itself has nothing to scroll to, in a full screen and in a laptop's.
#[test]
fn contents_takes_the_room_left_and_shows_its_rows_as_the_setting_says() {
    for (w, high, least) in [(1920.0, 1080.0, 8), (1366.0, 768.0, 4)] {
        let (_tmp, mut h, _) = demo("manage-room");
        h.set_size(eframe::egui::vec2(w, high));
        manage(&mut h);
        let first = whole_rows(&h);
        assert!(first.len() >= least, "{w}: {} rows of Contents: {first:?}", first.len());
        let search = h.get_by_label("Search contents").rect();
        let detail = h.get_all_by_label("Detail").map(|n| n.rect()).max_by(|a, b| a.top().total_cmp(&b.top())).unwrap();
        wheel_down(&mut h, detail.center(), 200.0);
        assert_eq!(h.get_by_label("Search contents").rect(), search, "{w}: the page stays");
        let bar = h.get_by_label_contains("Page 1 of").rect();
        assert!(bar.bottom() <= h.state().shell.slots.unwrap().main.bottom(), "{w}: the page bar is in the card");
        let under = h.query_all_by_role(Role::Row).filter(|n| n.rect().top() > search.bottom());
        assert_eq!(under.count(), first.len(), "{w}: every row drawn is whole");
        h.get_by_label("Next page").click();
        h.run_steps(4);
        let second = whole_rows(&h);
        assert!(second.first().is_some_and(|r| !first.contains(r)), "{w}: the next page: {second:?}");
        h.state_mut().long_lists_command("ui.longlists scroll");
        h.run_steps(4);
        assert!(h.query_by_label_contains("Page 1 of").is_none(), "{w}: no page bar");
        let search = h.get_by_label("Search contents").rect();
        let top = whole_rows(&h);
        wheel_down(&mut h, search.center_bottom() + eframe::egui::vec2(0.0, 80.0), 2000.0);
        assert_eq!(h.get_by_label("Search contents").rect(), search, "{w}: the card stays");
        let last = whole_rows(&h);
        assert!(last.last() != top.last() && last.len() >= least, "{w}: its rows scrolled: {last:?}");
    }
}

/// Enclosures is as tall as its locations need, five at most; from the sixth it has a page bar, or scrolls when the setting
/// says so.
#[test]
fn enclosures_is_as_tall_as_its_rows_and_turns_from_the_sixth() {
    let (_tmp, mut h, _) = demo("manage-tall");
    h.set_size(eframe::egui::vec2(1920.0, 1080.0));
    manage(&mut h);
    let row_h = ecad_widgets::tokens::size::ROW_TABLE;
    // Detail is under it, so its heading moves as Enclosures grows.
    let tall = |h: &H| h.get_all_by_label("Detail").map(|n| n.rect().top()).fold(0.0, f32::max);
    // The locations whose code is drawn and not cut off.
    let locations = |h: &H| {
        let foot = tall(h);
        let codes = h.query_all_by_role(Role::Row).filter(|n| n.rect().top() < foot);
        let codes: Vec<String> = codes.filter_map(|n| n.accesskit_node().label()?.split(", ").next().map(str::to_string)).collect();
        let whole = |c: &eframe::egui::epaint::ClippedShape| match &c.shape {
            eframe::egui::Shape::Text(t) => c.clip_rect.contains_rect(t.visual_bounding_rect()).then(|| t.galley.text().to_string()),
            _ => None,
        };
        let drawn: std::collections::BTreeSet<String> = h.output().shapes.iter().filter_map(whole).collect();
        codes.iter().filter(|c| drawn.contains(*c)).count()
    };
    let bars = |h: &H| h.query_all_by_label("Next page").filter(|n| n.rect().top() < tall(h)).count();
    let (three, were) = (tall(&h), locations(&h));
    assert_eq!((were, bars(&h)), (3, 0));
    let more = |h: &mut H, name: &str| {
        run(h, "designationadd", json!({"aspect": "location", "tag": name}));
        h.run_steps(6);
    };
    more(&mut h, "+L4");
    more(&mut h, "+L5");
    assert_eq!((locations(&h), bars(&h), tall(&h)), (5, 0, three + 2.0 * row_h));
    more(&mut h, "+L6");
    more(&mut h, "+L7");
    assert_eq!((locations(&h), bars(&h), tall(&h)), (5, 1, three + 3.0 * row_h), "five rows and the page bar");
    assert!(!listed(&h, "+L7"));
    let turn = h.query_all_by_label("Next page").min_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).unwrap();
    turn.click();
    h.run_steps(4);
    assert!(listed(&h, "+L7"));
    h.state_mut().long_lists_command("ui.longlists scroll");
    h.run_steps(4);
    assert_eq!((locations(&h), bars(&h), tall(&h)), (5, 0, three + 2.0 * row_h));
    assert!(!listed(&h, "+L7"));
    let on = row(&h, "+CP1").rect().center();
    wheel_down(&mut h, on, 500.0);
    assert!(listed(&h, "+L7"));
}

/// Pictures of the screens, for a person to look at (only where a folder for them is set).
#[test]
fn look_check_manage() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    let tmp = tempfile::Builder::new().prefix("ecad-look-manage-").tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas: Deltas = std::sync::Arc::default();
        let mut h = crate::shell::look::window(w, high, deltas.clone());
        h.state_mut().close_project();
        h.run_steps(3);
        h.state_mut().open_project(&path).unwrap();
        h.state_mut().files.exchange = Some(ecad_engine::underlay::exchange_folder::Folder::at(tmp.path().join("ECADCraft").join("3D link")));
        h.run_steps(3);
        manage(&mut h);
        pick(&mut h, "+CP1");
        h.run_steps(10);
        let _ = shot(&h, &deltas, &out.join(format!("manage-{w}.png")));
        for (tab, name) in [(Tab::Layout, "2d-layout"), (Tab::ThreeD, "3d")] {
            h.state_mut().shell.state.set_tab(tab);
            h.run_steps(20);
            let _ = shot(&h, &deltas, &out.join(format!("{name}-{w}.png")));
            if tab == Tab::ThreeD {
                h.get_by_id(ecad_app::panels::three_d::ABOUT).click();
                h.run_steps(10);
                let _ = shot(&h, &deltas, &out.join(format!("{name}-about-{w}.png")));
                h.state_mut().shell.state.language = ecad_app::languages::Language::German;
                h.run_steps(10);
                let _ = shot(&h, &deltas, &out.join(format!("{name}-about-de-{w}.png")));
            }
        }
    }
}
