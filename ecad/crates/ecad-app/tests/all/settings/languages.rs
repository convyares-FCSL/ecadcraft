//! The interface language: the choice is kept and resolved, and ECAD's own panels (not only
//! CADCraft's drawing area) are drawn in the language chosen.

use ecad_app::languages::Language;
use ecad_app::settings::Section;
use ecad_app::shell::state::ShellState;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{harness_with, head};

#[test]
fn the_language_choice_is_kept_and_auto_follows_the_computer_when_ecad_has_its_language() {
    let mut s = ShellState::default();
    assert_eq!(s.language, Language::Auto);
    s.language = Language::German;
    let (back, why) = ShellState::from_stored(Some(&s.to_stored()));
    assert_eq!((back.language, why), (Language::German, None));
    // A code this version does not know reads as Auto, and the rest of the state survives.
    let stored = s.to_stored().replace("\"de\"", "\"xx\"");
    let (back, why) = ShellState::from_stored(Some(&stored));
    assert_eq!((back.language, back.theme, why), (Language::Auto, s.theme, None));

    let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(Language::Auto.resolve(&tags(&["de_AT.UTF-8"])), Language::German);
    assert_eq!(Language::Auto.resolve(&tags(&["es-ES", "fr-CA"])), Language::French, "the first language ECAD has");
    assert_eq!(Language::Auto.resolve(&tags(&["es-ES"])), Language::English);
    assert_eq!(Language::French.resolve(&tags(&["de-DE"])), Language::French, "a chosen language is kept");
}

#[test]
fn ecad_panels_are_drawn_in_the_chosen_language_and_the_project_is_untouched() {
    let mut h = harness_with(None);
    h.state_mut().set_cad_chrome(false);
    h.state_mut().open_settings(Section::Display);
    h.run_steps(3);
    // Settings ▸ Appearance is ECAD's own panel, drawn outside CADCraft's drawing area.
    assert!(h.query_by_label("Langue").is_none() && h.query_by_label("Language").is_some(), "English first");
    let before = head(&mut h);
    h.state_mut().language_command("ui.language fr");
    h.run_steps(3);
    assert_eq!(h.state().shell_state().language, Language::French);
    assert!(h.query_by_label("Langue").is_some(), "the Language card's title in French");
    assert!(h.state().developer.reply.iter().any(|l| l.contains("Français")), "{:?}", h.state().developer.reply);
    assert_eq!(head(&mut h), before, "choosing a language records nothing in the project");
    h.state_mut().language_command("ui.language xx");
    assert_eq!(h.state().shell_state().language, Language::French, "an unknown code changes nothing");
    h.state_mut().language_command("ui.language en");
    h.run_steps(3);
    assert!(h.query_by_label("Langue").is_none() && h.query_by_label("Language").is_some());
}
