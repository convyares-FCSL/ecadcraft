//! Device, on the demo project: it opens the Symbol library where it stands and puts the panels back afterwards, and what
//! can be given before the click is set in the Device card, with the tool card only for what is asked beyond that.

use ecad_app::inspector::{HEAD_TITLE, OPTION, PLACE_AS, TAG, TURNED};
use ecad_app::shell::app::App;
use ecad_app::shell::cards::{Card, Column, Drop};
use ecad_app::shell::placing::Step;
use ecad_app::shell::symbol_library::{CONNECTOR, SEARCH, TILE};
use ecad_app::shell::tool_card;
use eframe::egui::{self, Event, Key, Modifiers, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Collect, Deltas, doc, ok, screen, shot};
use crate::common::{ById, click, pointer_to};
use crate::pages::project_panel::new_app;

type H = Harness<'static, App>;

const SIZES: [(f32, f32); 2] = [(1920.0, 1080.0), (1366.0, 768.0)];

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

/// A new page of its own to place on, clear of the panels.
fn free_page(h: &mut H) {
    let page = h.state_mut().cad.run("newpage", serde_json::json!({"title": "Trial"})).unwrap()["page"].as_str().unwrap().to_string();
    h.state_mut().show_page(ecad_model::PageId::parse(&page).unwrap()).unwrap();
    h.run_steps(6);
}

fn press_device(h: &mut H) {
    h.state_mut().start_tool(ecad_app::commands::actions::find("place.symbol").unwrap());
    h.run_steps(4);
}

fn stop(h: &mut H) {
    h.state_mut().cad.session.cancel();
    h.run_steps(4);
}

fn search(h: &mut H, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

fn choose(h: &mut H, text: &str) {
    press_device(h);
    search(h, text);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().placing_step(), Step::Point, "{text}");
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(20);
    let at = h.get_by_id(id).rect().center();
    click(h, at);
    h.run_steps(4);
}

/// What the text or the field `id` says.
fn says(h: &H, id: &str) -> String {
    let n = h.get_by_id(id);
    n.accesskit_node().value().unwrap_or_default()
}

/// Type `text` in the field `id` of the Device card, in place of what is in it.
fn type_in(h: &mut H, id: &str, text: &str) {
    press(h, id);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    if text.is_empty() {
        h.key_press(Key::Delete);
    } else {
        h.event(Event::Text(text.into()));
    }
    h.run_steps(2);
}

fn query(h: &H) -> String {
    h.state().shell.tools.symbol_library.query.clone()
}

fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase())
}

fn body(h: &H, card: Card) -> Option<Rect> {
    h.state().shell.slots.unwrap().bodies[card.index()]
}

#[test]
fn device_opens_the_symbol_library_where_it_stands_and_puts_it_back() {
    let places: [(&str, fn(&mut App)); 5] = [
        ("shut", |_| {}),
        ("hidden", |t| t.set_card_on(Card::SymbolLibrary, false)),
        ("at the right", |t| t.shell.state.cards.place(Card::SymbolLibrary, Drop::Column(Column::Right, 0), pos2(0.0, 0.0))),
        ("floating", |t| t.shell.state.cards.place(Card::SymbolLibrary, Drop::Free(pos2(500.0, 300.0)), pos2(0.0, 0.0))),
        ("open with a search", |t| {
            t.open_card(Card::SymbolLibrary);
            t.shell.tools.symbol_library.query = "motor".into();
        }),
    ];
    for size in SIZES {
        let (_tmp, mut h) = window(size, Deltas::default());
        for (name, set) in places {
            let start = h.state().shell.state.clone();
            h.state_mut().open_card(Card::Browser);
            set(h.state_mut());
            h.run_steps(4);
            let (cards, stood, typed) = (h.state().shell.state.card_open, h.state().shell.state.cards.clone(), query(&h));
            let unfolded = h.state().shell.tools.symbol_library.open.clone();
            press_device(&mut h);
            let name = format!("{name} {size:?}");
            let library = body(&h, Card::SymbolLibrary).unwrap_or_else(|| panic!("{name}: open"));
            assert!(h.ctx.content_rect().contains_rect(library) && library.height() > 150.0, "{name}: {library:?}");
            assert_eq!(h.state().shell.state.cards, stood, "{name}: where it stands");
            assert!(h.state().card_is_open(Card::Device), "{name}: what is placed shows");
            assert_eq!(query(&h), "", "{name}: the search is ready");
            assert!(!ecad_canvas::view::framework::widget_has_keyboard(&h.ctx), "{name}: the page has the keyboard");
            search(&mut h, "fuse");
            assert_eq!(query(&h), "fuse", "{name}");
            h.key_press(Key::Enter);
            h.run_steps(3);
            assert_eq!(h.state().placing_step(), Step::Point, "{name}");
            assert!(h.state().card_is_open(Card::SymbolLibrary), "{name}: open for the next symbol");
            stop(&mut h);
            assert_eq!(h.state().shell.state.card_open, cards, "{name}: the panels are as they were");
            assert_eq!((query(&h), &h.state().shell.tools.symbol_library.open), (typed, &unfolded), "{name}: and the search");
            h.state_mut().shell.state = start;
            h.state_mut().shell.tools.symbol_library.query.clear();
            h.run_steps(3);
        }
    }
}

/// A panel the person closes or opens while placing stays as they left it.
#[test]
fn a_panel_changed_while_placing_stays_so() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    h.state_mut().open_card(Card::SymbolLibrary);
    h.state_mut().close_card(Card::Device);
    h.run_steps(3);
    choose(&mut h, "coil");
    h.state_mut().close_card(Card::SymbolLibrary);
    h.state_mut().open_card(Card::History);
    h.run_steps(3);
    stop(&mut h);
    assert!(!h.state().card_is_open(Card::SymbolLibrary) && h.state().card_is_open(Card::History));
    assert!(!h.state().card_is_open(Card::Device), "the one the tool opened is shut again");
}

/// A key's text comes with it, a frame after it or as an input method gives it, and again while the key is held.
#[test]
fn the_keys_that_ask_for_a_symbol_type_nothing() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    let key = |h: &mut H, key, pressed| {
        h.event(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
        h.step();
    };
    let texts: [fn(&str) -> Event; 2] = [|t| Event::Text(t.into()), |t| Event::Ime(egui::ImeEvent::Commit(t.into()))];
    for text in texts {
        for (k, letter) in [(Key::A, "a"), (Key::P, "p")] {
            pointer_to(&mut h, pos2(1100.0, 500.0));
            if k == Key::P {
                choose(&mut h, "coil");
            }
            key(&mut h, k, true);
            h.event(text(letter));
            h.step();
            // Held: pressed again with no release between.
            key(&mut h, k, true);
            h.event(text(letter));
            h.run_steps(3);
            assert_eq!(h.state().placing_step(), Step::Symbol, "{letter}");
            assert_eq!((query(&h).as_str(), h.state().cad.cmd.buffer.as_str()), ("", ""), "{letter} types nothing");
            key(&mut h, k, false);
            // Let go, it is a letter like any other.
            key(&mut h, k, true);
            h.event(text(letter));
            h.run_steps(2);
            assert_eq!(query(&h), letter);
            key(&mut h, k, false);
            stop(&mut h);
        }
    }
}

#[test]
fn a_new_device_is_turned_and_tagged_in_the_device_card() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    free_page(&mut h);
    choose(&mut h, "coil");
    assert!(h.state().shell.tools.card.rect.is_none(), "nothing of it is in a tool card");
    press(&mut h, &format!("{OPTION}.rotate"));
    press(&mut h, &format!("{OPTION}.mirror"));
    assert_eq!(says(&h, TURNED), "90\u{b0}, mirrored");
    let next = says(&h, TAG);
    // Refused: why is said under the field, and the tool waits for its point all the same.
    type_in(&mut h, TAG, "K 1 ?");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(h.state().placing_step(), Step::Point);
    assert!(h.state().cad.session.current_prompt().unwrap().accept.point, "{:?}", h.state().cad.session.current_prompt());
    type_in(&mut h, TAG, "K77");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(says(&h, HEAD_TITLE), "-K77");
    // Emptied, it is the next free tag again.
    type_in(&mut h, TAG, "");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!((says(&h, HEAD_TITLE), says(&h, TAG)), (next.clone(), next));
    // Typed and not confirmed: the click on the page takes it.
    type_in(&mut h, TAG, "K78");
    let at = screen(&h, 150.0, 150.0);
    click(&mut h, at);
    h.run_steps(4);
    let d = doc(&mut h);
    let k = ecad_electrical::devices::tags::device_named(&d, "-K78").expect("the device placed");
    let (_, rep) = d.representations_of(ecad_model::Subject::Device(k)).next().unwrap();
    let placed = rep.items.iter().find_map(|i| match &d.items()[i].kind {
        ecad_model::ItemKind::Symbol(s) => Some(s.placement),
        _ => None,
    });
    let placed = placed.expect("its symbol");
    assert!(placed.mirror && (placed.rotation.0.to_degrees() - 90.0).abs() < 1e-6, "{placed:?}");
}

#[test]
fn one_more_symbol_of_a_device_is_chosen_in_the_device_card() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    free_page(&mut h);
    ok(&mut h, r#"place {"symbol":"coil","at":[100,150],"tag":"K81"}"#);
    choose(&mut h, "no");
    press(&mut h, &format!("{OPTION}.rotate"));
    let row = (0..10)
        .map(|i| format!("{PLACE_AS}.{i}"))
        .find(|id| h.query_by_id(id).is_some_and(|n| n.accesskit_node().label().unwrap_or_default().contains("-K81")));
    press(&mut h, &row.expect("-K81 takes a contact"));
    assert_eq!((says(&h, HEAD_TITLE).as_str(), says(&h, TURNED).as_str()), ("-K81", "90\u{b0}"), "still turned");
    // Back to a new device, and to -K81 by typing its tag: that is asked in the tool card, which goes once answered.
    press(&mut h, &format!("{PLACE_AS}.0"));
    assert_ne!(says(&h, HEAD_TITLE), "-K81");
    type_in(&mut h, TAG, "K81");
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(h.state().shell.tools.card.rect.is_some(), "asked: {:?}", h.state().cad.session.current_prompt());
    let yes = h.get_all_by_label("Yes").next().unwrap().rect().center();
    click(&mut h, yes);
    h.run_steps(4);
    assert!(h.state().shell.tools.card.rect.is_none());
    assert_eq!(says(&h, HEAD_TITLE), "-K81");
    let devices = doc(&mut h).devices().len();
    let at = screen(&h, 130.0, 150.0);
    click(&mut h, at);
    let d = doc(&mut h);
    let k = ecad_electrical::devices::tags::device_named(&d, "-K81").unwrap();
    assert_eq!((d.devices().len(), d.representations_of(ecad_model::Subject::Device(k)).count()), (devices, 2));
}

/// **Place as** offers a coil and a contact to devices that can have one, never to a push button or a terminal strip that
/// only has free labels; the tag of any device still reaches it.
#[test]
fn a_symbol_is_offered_only_to_devices_it_can_belong_to() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    free_page(&mut h);
    ok(&mut h, r#"place {"symbol":"no","at":[100,150],"tag":"K82"}"#);
    ok(&mut h, r#"place {"symbol":"pbno","at":[130,150],"tag":"S82"}"#);
    let offered = |h: &mut H| -> Vec<String> {
        (1..10).filter_map(|i| Some(h.query_by_id(&format!("{PLACE_AS}.{i}"))?.accesskit_node().label().unwrap_or_default())).collect()
    };
    choose(&mut h, "coil");
    let coil = offered(&mut h);
    assert!(coil.iter().any(|t| t.contains("-K82")), "a relay drawn without its coil has one: {coil:?}");
    assert!(coil.iter().all(|t| t.starts_with("-K")), "{coil:?}");
    assert!(h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Device".into())).is_ok());
    h.state_mut().cad.session.input(ecad_canvas::Input::Text("-S82".into())).unwrap();
    h.run_steps(4);
    assert_eq!(says(&h, HEAD_TITLE), "-S82", "by its tag");
    stop(&mut h);
    choose(&mut h, "no");
    let contact = offered(&mut h);
    assert!(contact.iter().any(|t| t.contains("-K82")), "{contact:?}");
    assert!(contact.iter().all(|t| !t.starts_with("-X") && !t.starts_with("-M")), "{contact:?}");
}

/// What is selected on the page does not take the Device card from the device being placed.
#[test]
fn a_selected_text_leaves_the_device_card_to_placing() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    free_page(&mut h);
    ok(&mut h, r#"text {"text":"Trial words","at":[60,200]}"#);
    let at = screen(&h, 61.0, 201.0);
    click(&mut h, at);
    h.run_steps(4);
    assert!(h.query_by_id("ecad.text.height").is_some(), "the text's own card");
    choose(&mut h, "lamp");
    assert!(h.query_by_id(TAG).is_some());
}

/// The connector builder is a tile among the symbols, found by its name.
#[test]
fn a_connector_is_started_from_the_same_list() {
    for size in SIZES {
        let (_tmp, mut h) = window(size, Deltas::default());
        let cards = h.state().shell.state.card_open;
        press_device(&mut h);
        search(&mut h, "connector");
        let first = h.get_by_id(CONNECTOR).rect();
        assert!(h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.author_id().is_some_and(|a| a.starts_with(TILE)))).all(|n| {
            let r = n.rect();
            r.top() > first.top() || r.left() > first.left()
        }));
        press(&mut h, CONNECTOR);
        assert_eq!(running(&h).as_deref(), Some("connector"));
        assert!(h.query_by_label(ecad_app::shell::connector::BUILDER).is_some(), "its card asks the rest");
        assert_eq!(h.state().shell.state.card_open, cards, "the panels are put back");
        stop(&mut h);
        press_device(&mut h);
        search(&mut h, "connector");
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(running(&h).as_deref(), Some("connector"), "Enter takes the first tile");
    }
}

#[test]
fn escape_in_the_search_ends_the_tool() {
    let (_tmp, mut h) = window(SIZES[0], Deltas::default());
    press_device(&mut h);
    press(&mut h, SEARCH);
    assert!(ecad_canvas::view::framework::widget_has_keyboard(&h.ctx));
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(running(&h), None);
    assert!(h.query_by_label(tool_card::CANCEL).is_none());
}

/// Pictures of choosing and placing in the folder `ECAD_CHOOSING_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_CHOOSING_SHOTS set: writes pictures"]
fn child_pictures_of_choosing_a_symbol() {
    let Some(out) = std::env::var_os("ECAD_CHOOSING_SHOTS").map(std::path::PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    for size in SIZES {
        let deltas = Deltas::default();
        let (_tmp, mut h) = window(size, deltas.clone());
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let take = |h: &mut H, name: &str| {
            pointer_to(h, pos2(size.0 * 0.5, size.1 * 0.62));
            h.run_steps(6);
            let _ = shot(h, &deltas, &out.join(format!("{name}-{}x{}.png", size.0, size.1)));
        };
        press_device(&mut h);
        take(&mut h, "1-device-pressed");
        search(&mut h, "power");
        take(&mut h, "2-names-on-two-lines");
        stop(&mut h);
        choose(&mut h, "coil");
        press(&mut h, &format!("{OPTION}.rotate"));
        take(&mut h, "3-a-new-device");
        stop(&mut h);
        choose(&mut h, "no");
        press(&mut h, &format!("{PLACE_AS}.1"));
        take(&mut h, "4-one-more-symbol");
        stop(&mut h);
        press_device(&mut h);
        search(&mut h, "connector");
        take(&mut h, "5-connector-in-the-list");
        press(&mut h, CONNECTOR);
        take(&mut h, "6-connector");
        stop(&mut h);
    }
}
