//! The keys: Ctrl+Space opens the search and Ctrl+N, Ctrl+O and Ctrl+, New, Open and Settings, a key the person rebinds takes effect at once and is kept
//! in `keys.json`, a conflicting or unreadable binding is refused with words, and every listed key has its words in
//! French and German.

use crate::pages::project_panel::new_app;
use ecad_app::shell::app::App;
use ecad_app::shell::keymap::{self, Chord, Keymap};
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;

fn shell_harness() -> Harness<'static, App> {
    let mut h = Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(vec2(1920.0, 1080.0)).build_ui_state(
        |ui, t: &mut App| {
            t.logic(&ui.ctx().clone());
            t.ui(ui);
        },
        new_app(),
    );
    h.run_steps(5);
    h
}

fn press(h: &mut Harness<'static, App>, m: Modifiers, k: Key) {
    h.key_press_modifiers(m, k);
    h.run_steps(3);
}

fn chord(w: &str) -> Chord {
    Chord::parse(w).unwrap_or_else(|| panic!("{w} is a key"))
}

#[test]
fn search_opens_on_ctrl_space_alone_and_follows_a_rebinding() {
    let tmp = tempfile::Builder::new().prefix("ecad-keys-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    keymap::install(Keymap::default());
    let mut h = shell_harness();
    press(&mut h, Modifiers::COMMAND, Key::Space);
    assert!(h.state().search.open, "Ctrl+Space opens the search");
    press(&mut h, Modifiers::COMMAND, Key::Space);
    assert!(!h.state().search.open, "and closes it");
    press(&mut h, Modifiers::COMMAND, Key::K);
    assert!(!h.state().search.open, "Ctrl+K does not");
    // Rebound to F9 alone: F9 opens it and Ctrl+Space no longer does.
    let settings = ecad_engine::cables::views::Settings::at(&dir);
    keymap::change(&settings, "search", Some(vec![chord("F9")])).expect("rebinds");
    press(&mut h, Modifiers::COMMAND, Key::Space);
    assert!(!h.state().search.open, "the old key does nothing");
    press(&mut h, Modifiers::NONE, Key::F9);
    assert!(h.state().search.open, "the new key opens it");
    // It is kept: a later start reads it back; Reset restores the defaults.
    assert!(keymap::load(&settings).is_empty());
    assert_eq!(keymap::with(|k| k.chords("search")), vec![chord("F9")]);
    keymap::change(&settings, "search", None).expect("resets");
    assert_eq!(keymap::with(|k| k.chords("search")), vec![chord("Ctrl+Space")]);
    keymap::install(Keymap::default());
}

#[test]
fn the_keys_file_round_trips_and_says_what_it_leaves_out() {
    let mut km = Keymap::default();
    km.set("fit", vec![chord("Shift+J")]).expect("free");
    km.set("action.redo", vec![]).expect("unbinds");
    let (back, said) = Keymap::from_text(&km.to_text());
    assert_eq!((&back, said.len()), (&km, 0));
    // Another binding's key, an unknown id, an unreadable chord and a fixed key are each said and left out.
    let text = r#"{"format":"ecad-keys/1","keys":{"fit":["Ctrl+Space"],"nope":["F5"],"help":["Hyper+Q"],"escape":["F5"]}}"#;
    let (km, said) = Keymap::from_text(text);
    assert_eq!(said.len(), 4, "{said:?}");
    assert_eq!(km, Keymap::default(), "nothing of it applies");
    assert!(Keymap::from_text("{broken").1[0].contains("keys.json"));
}

#[test]
fn every_listed_key_has_words_in_french_and_german() {
    let names = |lang: &'static str| ecad_app::text::scope(lang, || keymap::TABLE.iter().map(|e| e.name()).collect::<Vec<_>>());
    let english = names("en");
    for lang in ["fr", "de"] {
        let shown = names(lang);
        for ((e, en), words) in keymap::TABLE.iter().zip(&english).zip(&shown) {
            assert!(!words.is_empty(), "{lang}: {} has words", e.id);
            if matches!(e.id, "forward" | "panels_left" | "panels_right") {
                assert_ne!(words, en, "{lang}: {} is translated", e.id);
            }
        }
    }
}

fn running(h: &Harness<'static, App>) -> Option<String> {
    h.state().cad.session.running.as_ref().map(|r| r.id.clone())
}

/// A key cap on the ribbon is a key that does what the button does: over the page, each hinted key starts its button's
/// tool, and every ribbon button names a key of the table.
#[test]
fn a_key_cap_on_the_ribbon_runs_its_button() {
    use ecad_app::commands::actions;
    use ecad_app::commands::ribbon::Run;
    keymap::install(Keymap::default());
    for b in ecad_app::commands::ribbon::all().flat_map(|g| g.buttons.iter()) {
        if let Some(id) = b.key {
            assert!(keymap::entry(id).is_some(), "{} names a key ({id}) the table lists", b.label);
        }
    }
    let mut h = shell_harness();
    let main = h.state().shell.slots.expect("laid out").main;
    h.event(eframe::egui::Event::PointerMoved(main.center()));
    h.run_steps(2);
    for (key, id, run) in [
        (Key::B, "tool.bridge", Run::Action("wire.bridge")),
        (Key::H, "tool.continue", Run::Action("wire.continuation")),
        (Key::A, "tool.device", Run::Group(actions::ToolGroup::Device)),
    ] {
        let command = match run {
            Run::Action(a) => actions::find(a).expect("action").command,
            Run::Group(g) => g.tools().into_iter().find(|a| a.is_tool()).expect("a tool").command,
            _ => unreachable!(),
        };
        assert_eq!(keymap::first_words(id).as_deref(), Some(key.name()), "{id}'s cap");
        h.state_mut().cad.session.cancel();
        h.run_steps(2);
        press(&mut h, Modifiers::NONE, key);
        assert_eq!(running(&h).as_deref().map(str::to_ascii_lowercase), Some(command.to_ascii_lowercase()), "{key:?} runs {id}");
    }
    h.state_mut().cad.session.cancel();
    keymap::install(Keymap::default());
}
