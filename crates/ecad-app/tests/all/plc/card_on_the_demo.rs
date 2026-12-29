//! PLC's tool card, on the demo project: a slot goes down with its points where it is clicked, all of them or some, either
//! way up, and a new node or slot is made on the card.

use std::collections::BTreeSet;

use ecad_app::commands::actions::find;
use ecad_app::shell::app::App;
use ecad_app::shell::plc_card::{EDGE, FROM, LEFT, NEW_NODE, NEW_SLOT, SLOT, TO};
use ecad_model::{DeviceId, PageId, Pt};
use eframe::egui::{Event, Key, Modifiers, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;
use serde_json::{Value, json};

use crate::canvas::mouse::{Collect, Deltas, doc, screen, shot};
use crate::common::{ById, click, pointer_to};
use crate::pages::project_panel::new_app;

type H = Harness<'static, App>;

fn window((w, h): (f32, f32), deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(w, h))
        .with_step_dt(1.0 / 60.0)
        .renderer(Collect(deltas))
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    (tmp, h)
}

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(4);
    r
}

fn new_page(h: &mut H) -> PageId {
    let page = run(h, "newpage", json!({"title": "Trial"}))["page"].as_str().unwrap().to_string();
    let page = PageId::parse(&page).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(6);
    page
}

/// A slot of `n` channels on no page, in a node of its own.
fn slot(h: &mut H, ty: &str, n: u32) -> DeviceId {
    let node = run(h, "plcadd", json!({"plc_type": "CPU"}))["node"].as_str().unwrap().to_string();
    DeviceId::parse(run(h, "plcadd", json!({"plc_type": ty, "node": node, "channels": n}))["device"].as_str().unwrap()).unwrap()
}

fn start(h: &mut H) {
    h.state_mut().start_tool(find("place.plc_slot").unwrap());
    h.run_steps(6);
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(20);
    let at = h.get_by_id(id).rect().center();
    click(h, at);
    h.run_steps(4);
}

fn type_in(h: &mut H, id: &str, text: &str) {
    press(h, id);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

fn says(h: &H, id: &str) -> String {
    let n = h.get_by_id(id);
    let n = n.accesskit_node();
    n.value().or(n.label()).unwrap_or_default()
}

/// The row of the slot tagged `tag`.
fn row_of(h: &H, tag: &str) -> String {
    let named = |id: &String| h.query_by_id(id).is_some_and(|n| n.accesskit_node().label().unwrap_or_default().starts_with(tag));
    (0..40).map(|i| format!("{SLOT}.{i}")).find(named).unwrap_or_else(|| panic!("no row of {tag}"))
}

/// Choose slot `c` as a person does who types its tag.
fn take(h: &mut H, c: DeviceId) -> String {
    let tag = ecad_electrical::devices::tags::tag_words(&doc(h), c);
    for answer in [ecad_canvas::Input::Keyword("Slot".into()), ecad_canvas::Input::Text(tag.clone())] {
        h.state_mut().cad.session.input(answer).unwrap();
    }
    h.run_steps(6);
    tag
}

fn click_page(h: &mut H, x: f64, y: f64) {
    let at = screen(h, x, y);
    click(h, at);
    h.run_steps(6);
}

/// The channels of `c` drawn on `page` with the place of their first terminal, left to right.
fn drawn(h: &mut H, c: DeviceId, page: PageId) -> Vec<(u32, Pt)> {
    let d = doc(h);
    let at: std::collections::BTreeMap<_, _> =
        ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().map(|(t, _, p)| (t, p)).collect();
    let mut v: Vec<(u32, Pt)> =
        ecad_electrical::plc::channels::points(&d, c).into_iter().filter_map(|(i, p)| Some((i, *at.get(&p.first()?.1)?))).collect();
    v.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    v
}

fn wired_side_is_top(h: &mut H, c: DeviceId, page: PageId) -> bool {
    let run = ecad_electrical::plc::draw::runs_on_page(&doc(h), page).into_iter().find(|r| r.slot == c).unwrap();
    run.dir < 0.0
}

#[test]
fn a_card_of_32_goes_down_in_two_halves_and_says_what_is_left() {
    let (_tmp, mut h) = window((1920.0, 1080.0), Deltas::default());
    let c = slot(&mut h, "DI", 32);
    let page = new_page(&mut h);
    start(&mut h);
    let tag = take(&mut h, c);
    let first = ecad_electrical::plc::channels::first_number(&doc(&mut h), c);
    let shown = |i: u32| (i + first).to_string();
    assert_eq!((says(&h, FROM), says(&h, TO)), (shown(0), shown(15)), "as many as a sheet takes");
    assert!(says(&h, LEFT).contains(&format!("{}-{}", shown(16), shown(31))), "{}", says(&h, LEFT));
    // Fewer: the first eight.
    type_in(&mut h, TO, &shown(7));
    assert!(says(&h, LEFT).contains(&format!("{}-{}", shown(8), shown(31))));
    click_page(&mut h, 220.0, 150.0);
    let on = drawn(&mut h, c, page);
    assert_eq!(on.iter().map(|x| x.0).collect::<Vec<_>>(), (0..8).collect::<Vec<_>>());
    assert!(on.iter().all(|(_, p)| (p.y - on[0].1.y).abs() < 1e-6), "aligned: {on:?}");
    let steps: BTreeSet<i64> = on.windows(2).map(|w| ((w[1].1.x - w[0].1.x) * 1000.0).round() as i64).collect();
    assert_eq!(steps.len(), 1, "evenly apart: {on:?}");
    // The rest stays on the pointer, and its row says so.
    assert!(h.state().cad.session.running.is_some());
    assert_eq!(says(&h, FROM), shown(8));
    let row = row_of(&h, &tag);
    assert!(says(&h, &row).contains(&format!("{}-{}", shown(8), shown(31))), "{}", says(&h, &row));
    // All of the rest, on another page: the tool starts with it again.
    h.state_mut().cad.session.cancel();
    h.run_steps(4);
    new_page(&mut h);
    start(&mut h);
    type_in(&mut h, FROM, &shown(8));
    type_in(&mut h, TO, &shown(31));
    assert!(h.query_by_id(LEFT).is_none(), "nothing stays");
    click_page(&mut h, 220.0, 150.0);
    assert!(h.state().cad.session.running.is_none(), "it is whole");
    let d = doc(&mut h);
    assert_eq!(ecad_electrical::plc::channels::points(&d, c).len(), 32);
    // One step each: undone, the second half is still to place.
    h.state_mut().cad.run("u", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(ecad_electrical::plc::channels::points(&doc(&mut h), c).len(), 8);
}

#[test]
fn a_new_slot_is_made_on_the_card_and_turned_over_before_it_is_placed() {
    let (_tmp, mut h) = window((1366.0, 768.0), Deltas::default());
    let page = new_page(&mut h);
    let devices = |h: &mut H| doc(h).devices().keys().copied().collect::<BTreeSet<DeviceId>>();
    let before = devices(&mut h);
    start(&mut h);
    press(&mut h, &format!("{NEW_NODE}.CPU"));
    let made: Vec<DeviceId> = devices(&mut h).difference(&before).copied().collect();
    assert_eq!(made.len(), 2, "the node and its CPU");
    let before = devices(&mut h);
    press(&mut h, NEW_SLOT);
    press(&mut h, &format!("{NEW_SLOT}.DI"));
    let made: Vec<DeviceId> = devices(&mut h).difference(&before).copied().collect();
    let [di] = made[..] else { panic!("one slot: {made:?}") };
    // It is the one on the pointer. Turned over, then placed.
    press(&mut h, &format!("{EDGE}.at the bottom"));
    click_page(&mut h, 220.0, 120.0);
    assert_eq!(drawn(&mut h, di, page).len(), 16);
    assert!(!wired_side_is_top(&mut h, di, page));
    assert_eq!(drawn(&mut h, di, page)[0].1.y, 120.0, "its first terminal is where it was clicked");
}

#[test]
fn the_same_is_typed_at_the_prompt() {
    let (_tmp, mut h) = window((1366.0, 768.0), Deltas::default());
    let c = slot(&mut h, "DQ", 16);
    let page = new_page(&mut h);
    start(&mut h);
    take(&mut h, c);
    let first = ecad_electrical::plc::channels::first_number(&doc(&mut h), c);
    let was = h.state_mut().cad.session.current_prompt().unwrap().message;
    for text in ["P".to_string(), format!("{}-{}", first + 2, first + 5), "F".to_string()] {
        h.event(Event::Text(text));
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(4);
    }
    assert_eq!(h.state_mut().cad.session.current_prompt().unwrap().message, was);
    h.run_steps(4);
    assert_eq!((says(&h, FROM), says(&h, TO)), ((first + 2).to_string(), (first + 5).to_string()));
    click_page(&mut h, 300.0, 120.0);
    assert_eq!(drawn(&mut h, c, page).iter().map(|x| x.0).collect::<Vec<_>>(), [2, 3, 4, 5]);
    assert!(wired_side_is_top(&mut h, c, page), "outputs stand at the bottom until they are flipped");
}

/// Pictures of the card and of what it puts down in the folder `ECAD_PLC_CARD_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_PLC_CARD_SHOTS set: writes pictures"]
fn child_pictures_of_the_plc_card() {
    let Some(out) = std::env::var_os("ECAD_PLC_CARD_SHOTS").map(std::path::PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    for size in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas = Deltas::default();
        let (_tmp, mut h) = window(size, deltas.clone());
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let point = |h: &mut H, at: Option<(f64, f64)>| {
            let at = at.map_or(pos2(size.0 * 0.7, size.1 * 0.9), |(x, y)| screen(h, x, y));
            pointer_to(h, at);
            h.run_steps(6);
        };
        let save = |h: &H, name: &str| {
            let _ = shot(h, &deltas, &out.join(format!("{name}-{}x{}.png", size.0, size.1)));
        };
        let big = slot(&mut h, "DI", 32);
        new_page(&mut h);
        start(&mut h);
        press(&mut h, &format!("{NEW_NODE}.CPU"));
        point(&mut h, Some((180.0, 170.0)));
        save(&h, "1-new-node");
        press(&mut h, NEW_SLOT);
        save(&h, "2-new-slot-types");
        press(&mut h, &format!("{NEW_SLOT}.DI"));
        press(&mut h, &format!("{EDGE}.at the bottom"));
        point(&mut h, Some((40.0, 120.0)));
        save(&h, "3-slot-flipped-under-the-pointer");
        click_page(&mut h, 40.0, 120.0);
        point(&mut h, None);
        save(&h, "4-slot-flipped-placed");
        let page = new_page(&mut h);
        start(&mut h);
        take(&mut h, big);
        point(&mut h, Some((40.0, 110.0)));
        save(&h, "5-card-of-32-points-1-to-16");
        click_page(&mut h, 40.0, 110.0);
        point(&mut h, None);
        save(&h, "6-first-half-placed");
        h.state_mut().cad.session.cancel();
        // A lamp over each, wired straight to it.
        for (_, p) in drawn(&mut h, big, page) {
            run(&mut h, "place", json!({"symbol": "lamp", "at": [p.x, p.y + 62.5]}));
            let d = doc(&mut h);
            let ends = ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().map(|x| x.2);
            let end = ends.filter(|q| (q.x - p.x).abs() < 0.01 && q.y > p.y + 1.0).map(|q| q.y).fold(f64::INFINITY, f64::min);
            run(&mut h, "wire", json!({"points": [[p.x, p.y], [p.x, end]]}));
        }
        run(&mut h, "renumberwires", json!({}));
        point(&mut h, None);
        save(&h, "7-wired");
    }
}
