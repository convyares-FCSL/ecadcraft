//! The tool card, on the demo project: where it stands, that it follows the panels and stays in the window, that the page
//! keeps the keyboard, and that Enter, Cancel and Escape do on it what they do on the page.

use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_app::shell::placing::{self, Shown};
use ecad_app::shell::state::ShellState;
use ecad_app::shell::tool_card::{self, Spot};
use eframe::egui::{self, Event, Key, Modifiers, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Collect, Deltas, shot};
use crate::common::{ById, by_id, click, drag, pointer_to};
use crate::pages::project_panel::new_app;

type H = Harness<'static, App>;

fn window(w: f32, h: f32, deltas: Deltas) -> (tempfile::TempDir, H) {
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

fn start(h: &mut H, action: &str) {
    h.state_mut().start_tool(ecad_app::commands::actions::find(action).unwrap());
    h.run_steps(4);
}

fn stop(h: &mut H) {
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
}

fn card(h: &H) -> Rect {
    h.state().shell.tools.card.rect.expect("the tool's card")
}

fn running(h: &H) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase())
}

fn type_on_page(h: &mut H, text: &str) {
    h.event(Event::Text(text.into()));
    h.run_steps(3);
}

fn stand(h: &mut H, spot: Spot) {
    h.get_by_label(tool_card::PLACE).click();
    h.run_steps(3);
    h.get_by_label(spot.label()).click();
    h.run_steps(4);
}

#[test]
fn the_card_stands_where_it_was_put_for_every_tool() {
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let (_tmp, mut h) = window(w, tall, Deltas::default());
        for spot in [Spot::TopMiddle, Spot::TopRight, Spot::Floating, Spot::TopLeft] {
            start(&mut h, "place.symbol");
            stand(&mut h, spot);
            assert!(running(&h).is_some(), "the menu leaves the tool running");
            stop(&mut h);
            assert!(h.state().shell.tools.card.rect.is_none(), "no tool, no card");
            for tool in ["place.symbol", "place.connector", "wire.multi", "place.terminal_blocks", "cable.slash", "wire.tool"] {
                start(&mut h, tool);
                let (c, slots) = (card(&h), h.state().shell.slots.unwrap());
                let name = format!("{tool} {spot:?} {w}");
                assert!(slots.title_bar.union(h.ctx.content_rect()).contains_rect(c), "{name}: {c:?} in the window");
                assert!(c.top() >= slots.ribbon.bottom(), "{name}: clear of the ribbon");
                assert!(c.bottom() <= slots.status.top(), "{name}: clear of the bottom bar");
                let clear = slots.clear();
                match spot {
                    Spot::TopLeft => assert!((c.left() - clear.left()).abs() < 1.5, "{name}: beside the left panels"),
                    Spot::TopMiddle => assert!((c.center().x - clear.center().x).abs() < 1.5, "{name}"),
                    Spot::TopRight => assert!((c.right() - clear.right()).abs() < 1.5, "{name}: beside the right panels"),
                    Spot::Floating => {}
                }
                if let Some(line) = h.ctx.memory(|m| m.area_rect(egui::Id::unique("ecad.shell.intent"))).filter(|_| tool == "wire.tool") {
                    assert!(!line.intersects(c), "{name}: the line at the top is clear of it: {line:?} {c:?}");
                }
                stop(&mut h);
            }
        }
    }
}

#[test]
fn the_card_follows_the_panels_at_its_side() {
    let (_tmp, mut h) = window(1920.0, 1080.0, Deltas::default());
    start(&mut h, "place.symbol");
    let at = card(&h).left();
    h.state_mut().shell.state.side_width = [Some(400.0), Some(420.0)];
    h.run_steps(3);
    let wider = card(&h).left();
    assert!(wider > at, "{wider} after {at}");
    for c in [Card::Browser, Card::Devices, Card::History, Card::SymbolLibrary] {
        h.state_mut().set_card_on(c, false);
    }
    h.run_steps(3);
    assert!(card(&h).left() < at, "no panel at the left: it stands at the window's edge");
    stand(&mut h, Spot::TopRight);
    let at = card(&h).right();
    h.state_mut().shell.state.side_width[1] = None;
    h.run_steps(3);
    assert!(card(&h).right() > at);
}

#[test]
fn the_page_keeps_the_keyboard_until_a_field_is_clicked() {
    let (_tmp, mut h) = window(1920.0, 1080.0, Deltas::default());
    let focused = |h: &H| ecad_canvas::view::framework::widget_has_keyboard(&h.ctx);
    start(&mut h, "place.symbol");
    assert!(!focused(&h), "the picker opened");
    type_on_page(&mut h, "fuse");
    assert_eq!((h.state().shell.tools.placing.list.query.as_str(), focused(&h)), ("fuse", false), "typed over the page, it searches");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(running(&h), None, "Escape ends the tool");
    // From a field of the card too.
    for tool in ["place.symbol", "wire.multi"] {
        start(&mut h, tool);
        let field = if tool == "place.symbol" { h.get_by_label(placing::FIELD).rect() } else { h.get(by_id("ecad.wireset.spacing")).rect() };
        click(&mut h, field.center());
        h.run_steps(2);
        assert!(focused(&h), "{tool}: a click into the field");
        h.key_press(Key::Escape);
        h.run_steps(3);
        assert_eq!((running(&h), focused(&h)), (None, false), "{tool}");
    }
}

#[test]
fn enter_and_cancel_do_what_the_keys_do() {
    let (_tmp, mut h) = window(1920.0, 1080.0, Deltas::default());
    let asked = |h: &H| h.state().cad.session.current_prompt().map(|p| p.message.clone());
    // A question that no click answers, with what Enter takes.
    let ask = |h: &mut H| {
        start(h, "wire.tool");
        h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Wire type".into())).unwrap();
        h.run_steps(3);
    };
    let press = |h: &mut H, label: &str| {
        let button = h.get_all_by_role(egui::accesskit::Role::Button).find(|n| n.accesskit_node().label().as_deref() == Some(label));
        button.unwrap_or_else(|| panic!("{label}")).click();
        h.run_steps(4);
    };
    // With the keys, then with the buttons.
    ask(&mut h);
    let first = asked(&h);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let by_key = asked(&h);
    assert_ne!(first, by_key);
    stop(&mut h);
    ask(&mut h);
    press(&mut h, tool_card::ENTER);
    assert_eq!(asked(&h), by_key);
    stop(&mut h);
    ask(&mut h);
    press(&mut h, tool_card::CANCEL);
    assert_eq!(running(&h), None);
    // What is typed over the page shows in the card's field, and Enter there gives it.
    start(&mut h, "wire.potentialline");
    type_on_page(&mut h, "12V");
    assert_eq!(h.get_by_id("ecad.tool_card.answer").accesskit_node().value().as_deref(), Some("12V"));
    press(&mut h, tool_card::ENTER);
    assert_eq!(asked(&h).as_deref(), Some("Specify where the line starts"), "the potential is given");
    // A tool that only waits for a click has nothing to confirm.
    assert!(h.query_by_label(tool_card::CANCEL).is_none());
}

#[test]
fn a_dragged_card_floats_and_a_larger_one_shows_more() {
    let (_tmp, mut h) = window(1920.0, 1080.0, Deltas::default());
    start(&mut h, "place.symbol");
    // More symbols than a card has room for as it starts.
    type_on_page(&mut h, "con");
    let tiles = |h: &H| h.query_all_by_label_contains("").filter(|n| card(h).contains(n.rect().center()) && n.rect().height() > 90.0).count();
    let (before, was) = (card(&h), tiles(&h));
    let corner = before.right_bottom() - vec2(4.0, 4.0);
    drag(&mut h, corner, corner + vec2(260.0, 100.0));
    h.run_steps(4);
    let larger = card(&h);
    assert!(larger.width() > before.width() + 200.0 && larger.height() > before.height() + 80.0, "{before:?} {larger:?}");
    assert_eq!(larger.min, before.min, "it stays where it is held");
    assert!(tiles(&h) > was, "{} tiles after {was}", tiles(&h));
    let head = larger.min + vec2(120.0, 16.0);
    drag(&mut h, head, head + vec2(300.0, 60.0));
    h.run_steps(4);
    assert_eq!(h.state().shell.state.tool_card.spot, Spot::Floating);
    let to = card(&h);
    assert!((to.min - (larger.min + vec2(300.0, 60.0))).length() < 2.0, "{to:?}");
    // Another tool stands there too, as large as it needs; the picker keeps its size, also in the next session.
    stop(&mut h);
    start(&mut h, "place.terminal_blocks");
    assert_eq!(card(&h).min, to.min);
    assert!(card(&h).height() < to.height());
    stop(&mut h);
    let kept = serde_json::to_string(&h.state().shell.state).unwrap();
    let next: ShellState = serde_json::from_str(&kept).unwrap();
    assert_eq!(next.tool_card, h.state().shell.state.tool_card);
    start(&mut h, "place.symbol");
    assert_eq!(card(&h), to);
    // Dragged out of the window it stays inside; Reset layout puts it back.
    let head = to.min + vec2(120.0, 16.0);
    drag(&mut h, head, egui::pos2(1900.0, 1070.0));
    h.run_steps(4);
    assert!(h.ctx.content_rect().contains_rect(card(&h)), "{:?}", card(&h));
    h.state_mut().shell.state.reset_layout();
    h.run_steps(4);
    assert_eq!(card(&h), before);
}

#[test]
fn the_folded_picker_opens_again_on_p() {
    let (_tmp, mut h) = window(1366.0, 768.0, Deltas::default());
    start(&mut h, "place.symbol");
    type_on_page(&mut h, "coil");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(h.state().picker_shown(), Shown::Chip);
    let folded = card(&h);
    h.key_press_modifiers(Modifiers::NONE, Key::P);
    h.run_steps(4);
    assert_eq!(h.state().picker_shown(), Shown::Open);
    assert_eq!(card(&h).min, folded.min, "the card stays where it is");
}

/// Pictures of the card in the folder `ECAD_CARD_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_CARD_SHOTS set: writes pictures"]
fn child_pictures_of_the_card() {
    let Some(out) = std::env::var_os("ECAD_CARD_SHOTS").map(std::path::PathBuf::from) else { return };
    ecad_app::canvas::register_sheet_faces();
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let deltas = Deltas::default();
        let (_tmp, mut h) = window(w, tall, deltas.clone());
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(ecad_widgets::Theme::DARK);
        let take = |h: &mut H, name: &str| {
            pointer_to(h, egui::pos2(w * 0.6, tall * 0.8));
            h.run_steps(6);
            let _ = shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png")));
        };
        for (spot, name) in [
            (Spot::TopMiddle, "picker-top-middle"),
            (Spot::TopRight, "picker-top-right"),
            (Spot::Floating, "picker-floating"),
            (Spot::TopLeft, "picker-top-left"),
        ] {
            start(&mut h, "place.symbol");
            h.state_mut().shell.state.tool_card.at = [w * 0.42, tall * 0.3];
            h.state_mut().shell.state.tool_card.spot = spot;
            take(&mut h, name);
            stop(&mut h);
        }
        for (tool, name) in [
            ("place.terminal_blocks", "terminal"),
            ("wire.multi", "multi-wire"),
            ("cable.slash", "cable"),
            ("wire.tool", "wire"),
            ("place.connector", "connector"),
        ] {
            start(&mut h, tool);
            take(&mut h, name);
            stop(&mut h);
        }
        start(&mut h, "place.symbol");
        type_on_page(&mut h, "coil");
        h.key_press(Key::Enter);
        take(&mut h, "picker-folded");
        stop(&mut h);
        start(&mut h, "place.symbol");
        let corner = card(&h).right_bottom() - vec2(4.0, 4.0);
        drag(&mut h, corner, corner + vec2(250.0, 230.0));
        take(&mut h, "picker-larger");
        stop(&mut h);
        h.state_mut().shell.state.language = ecad_app::languages::Language::French;
        start(&mut h, "wire.multi");
        take(&mut h, "multi-wire-french");
        stop(&mut h);
        h.state_mut().shell.state.language = ecad_app::languages::Language::German;
        start(&mut h, "wire.multi");
        take(&mut h, "multi-wire-german");
        stop(&mut h);
    }
}

/// Nobody reads a code: every option a tool starts with has a name of whole words, and more than four are a list.
#[test]
fn options_have_full_names_and_many_are_a_list() {
    let (_tmp, mut h) = window(1920.0, 1080.0, Deltas::default());
    let code = |w: &str| {
        let small = w.chars().any(char::is_lowercase);
        let big_inside = w.split([' ', '-', '/']).any(|w| w.chars().skip(1).any(char::is_uppercase));
        (small && big_inside) || (!small && w != "PE")
    };
    let (mut seen, mut coded) = (0, Vec::new());
    for a in ecad_app::commands::actions::ACTIONS.iter().filter(|a| matches!(a.params, ecad_app::commands::actions::Params::Start)) {
        start(&mut h, a.id);
        let Some(p) = h.state().cad.session.current_prompt() else { continue };
        // A potential's options are the potentials themselves (L1, 0V): their names, as the project gives them.
        if !p.message.to_lowercase().contains("potential") {
            coded.extend(p.keywords.iter().filter(|k| code(p.name_of(k))).map(|k| format!("{}: {k} is shown as {}", a.id, p.name_of(k))));
            seen += p.keywords.len();
        }
        stop(&mut h);
    }
    assert_eq!(coded, Vec::<String>::new());
    assert!(seen > 20, "{seen}");
    // The ways to justify a text: thirteen, in a list; one picked is taken.
    start(&mut h, "wire.tool");
    stop(&mut h);
    h.state_mut().cad.session.start("text").unwrap();
    h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Justify".into())).unwrap();
    h.run_steps(4);
    assert!(h.query_by_label("Top left").is_none(), "no row of buttons");
    h.get_by_id("ecad.tool_card.options").click();
    h.run_steps(4);
    h.get_by_label("Top left").click();
    h.run_steps(4);
    assert_ne!(h.state().cad.session.current_prompt().map(|p| p.message), Some("Enter an option".into()));
}
