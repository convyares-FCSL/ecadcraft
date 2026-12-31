//! The Device browser on the demo: its four groupings on the search's line, what a group's head and a device's row say, the
//! row's right-click menu, and a long group folded again. The guide: docs/user/devices.md, "Find and list devices".

use ecad_app::devices::panel::{Grouping, SEARCH};
use ecad_app::settings::lines;
use ecad_app::shell::LeftTab;
use ecad_app::shell::cards::Card;
use eframe::egui::Shape;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{Deltas, shot};
use crate::common::by_id;
use crate::pages::project_panel::{doc, head, ok, open_panel, shots};
use crate::shell::on_the_demo::{H, demo};

/// The demo with the Device browser open, grouped by `by`.
fn browser(tag: &str, by: Grouping) -> (tempfile::TempDir, H) {
    let (tmp, mut h, _) = demo(tag);
    open_panel(&mut h, LeftTab::Devices);
    group(&mut h, by);
    (tmp, h)
}

fn group(h: &mut H, by: Grouping) {
    h.get_by_label(by.label()).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.devices.grouping, by);
}

/// The names of what starts with `start`, top to bottom.
fn named(h: &H, start: &str) -> Vec<String> {
    let mut all: Vec<(f32, String)> = h
        .query_all_by_label_contains(start)
        .filter_map(|n| Some((n.rect().top(), n.accesskit_node().label().filter(|l| l.starts_with(start))?)))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|(_, l)| l).collect()
}

/// Right-click `-K01`'s row and choose `item`.
fn choose(h: &mut H, item: &str) {
    h.query_all_by_label_contains("Device -K01").next().expect("-K01's row").click_secondary();
    h.run_steps(4);
    h.get_by_label(item).click();
    h.run_steps(6);
}

#[test]
fn the_four_groupings_stand_on_the_search_s_line_in_their_order() {
    let (_tmp, h) = browser("groupings", Grouping::Type);
    let search = h.get_by_label(SEARCH).rect();
    let at = ["By type", "By location", "By function", "Not grouped"].map(|l| h.get_by_label(l).rect());
    assert!(at.iter().all(|r| (r.center().y - search.center().y).abs() < 2.0), "one line: {search:?} {at:?}");
    assert!(at[0].left() >= search.right() && at.windows(2).all(|w| w[0].right() <= w[1].left()), "in order: {at:?}");
}

#[test]
fn a_group_says_what_it_is_in_words() {
    let (_tmp, mut h) = browser("heads", Grouping::Type);
    let types = named(&h, "Group ");
    assert!(types.iter().any(|l| l.starts_with("Group K Switching: ")), "a letter, and the type of what is under it: {types:?}");
    ok(&mut h, r#"designationedit {"aspect": "location", "tag": "+CP1", "description": "Feed pumps"}"#);
    group(&mut h, Grouping::Location);
    let heads = named(&h, "Group ");
    assert!(heads.iter().any(|l| l.starts_with("Group +CP1 Feed pumps: ")), "{heads:?}");
    group(&mut h, Grouping::None);
    assert_eq!(named(&h, "Group "), Vec::<String>::new(), "a plain list has no heads");
}

/// docs/user/devices.md, "Tag settings": what a letter stands for, typed in Settings, heads its group; blank, the types of
/// the devices under it do.
#[test]
fn a_letter_s_words_typed_in_settings_head_its_group() {
    let (_tmp, mut h) = browser("letters", Grouping::Type);
    let k = |h: &H| named(h, "Group ").into_iter().find(|l| l.starts_with("Group K ")).expect("the devices under K");
    let was = k(&h);
    for (typed, head) in [("Contactors and relays", "Group K Contactors and relays: "), ("", was.as_str())] {
        let before = crate::pages::project_panel::head(&mut h);
        let line = lines::LINES.iter().find(|l| l.own == Some(lines::Own::LetterWords)).unwrap();
        h.state_mut().open_line(line, None);
        h.run_steps(5);
        let id = "ecad.projectsettings.letter.K";
        h.get(by_id(id)).focus();
        h.run_steps(2);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
        h.key_press(eframe::egui::Key::Delete);
        h.run_steps(1);
        if !typed.is_empty() {
            h.get(by_id(id)).type_text(typed);
        }
        h.run_steps(2);
        h.key_press(eframe::egui::Key::Tab);
        h.run_steps(6);
        assert_eq!(crate::pages::project_panel::head(&mut h), before + 1, "one step");
        assert!(k(&h).starts_with(head), "{}", k(&h));
    }
}

/// A row says its tag, description and place; what a device has still to draw is only its button's tip.
#[test]
fn a_row_has_no_contacts_still_to_draw() {
    let (_tmp, h) = browser("rows", Grouping::None);
    let left = h.get_by_label(SEARCH).rect();
    let words = h.output().shapes.iter().filter_map(|c| match &c.shape {
        Shape::Text(t) if t.pos.x < left.right() + 200.0 && t.pos.y > left.bottom() => Some(t.galley.text().to_string()),
        _ => None,
    });
    let words: Vec<String> = words.collect();
    assert!(words.iter().any(|w| w == "-K01"), "{words:?}");
    assert!(!words.iter().any(|w| w.starts_with("+ ")), "{words:?}");
    assert!(h.query_all_by_label_contains("Place -B01 X01: ").next().is_some(), "its button says what it places");
}

#[test]
fn a_long_group_opens_whole_and_folds_again() {
    let (_tmp, mut h) = browser("long", Grouping::Location);
    let rows = |h: &H| h.state().panel.devices.lines_shown();
    let short = rows(&h);
    let more = h.query_all_by_label_contains(" more").find(|n| n.accesskit_node().label().is_some_and(|l| l.ends_with(" more")));
    more.expect("a group of more than eight devices").click();
    h.run_steps(4);
    assert!(rows(&h) > short, "all of its devices");
    h.get_by_label("Show fewer").click();
    h.run_steps(4);
    assert_eq!(rows(&h), short, "its first devices again");
}

#[test]
fn a_device_s_menu_goes_to_it_and_changes_it() {
    let (_tmp, mut h) = browser("menu", Grouping::None);
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    choose(&mut h, "Go to");
    assert!(!h.state().cad.session.selection().is_empty(), "its symbols are selected on their page");
    choose(&mut h, "Properties");
    assert!(h.state().card_is_open(Card::Device), "Device properties opens");
    choose(&mut h, "Rename…");
    assert!(h.state().dialogs.name_box.as_ref().is_some_and(|b| b.text == "-K01"), "the box for its tag");
    h.key_press(eframe::egui::Key::Escape);
    h.run_steps(3);
    let before = (head(&mut h), doc(&mut h).devices().len());
    choose(&mut h, "Duplicate");
    assert_eq!((head(&mut h), doc(&mut h).devices().len()), (before.0 + 1, before.1 + 1), "one more, one undo step");
    choose(&mut h, "Delete");
    assert!(!doc(&mut h).devices().contains_key(&k01), "gone");
}

/// The Device browser in each grouping, dark, as pictures.
#[test]
fn look_check_the_device_browser() {
    let Some(out) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (w, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        let tmp = tempfile::Builder::new().prefix("ecad-look-devices-").tempdir().unwrap();
        let path = crate::checks::ui::demo_file(tmp.path());
        let deltas = Deltas::default();
        let mut h = crate::shell::look::window(w, high, deltas.clone());
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(4);
        let words = serde_json::json!({"K": "Contactors and relays", "M": "Motors", "Q": "Breakers and switches", "X": "Terminals and plugs"});
        h.state_mut().cad.run("tagsettings", serde_json::json!({"letter_words": words})).unwrap();
        open_panel(&mut h, LeftTab::Devices);
        for (by, name) in [(Grouping::Type, "type"), (Grouping::Location, "location"), (Grouping::Function, "function"), (Grouping::None, "plain")] {
            group(&mut h, by);
            h.event(eframe::egui::Event::PointerMoved((w * 0.5, high * 0.9).into()));
            h.run_steps(20);
            drop(shot(&h, &deltas, &out.join(format!("devices-{name}-{high}.png"))));
        }
        h.query_all_by_label_contains("Device -K01").next().expect("-K01's row").click_secondary();
        h.run_steps(8);
        drop(shot(&h, &deltas, &out.join(format!("devices-menu-{high}.png"))));
    }
}
