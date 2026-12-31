//! The table of tag letters on Settings ▸ Text and tags (docs/user/devices.md, "Tag settings"), on the demo project.

use crate::common::open_own;
use crate::common::{ById, H, doc, head, key};
use crate::settings::leaving::{demo, type_over};
use ecad_app::settings::lines::Own;
use ecad_app::settings::{Section, tag_letters};
use ecad_app::shell::sure;
use ecad_electrical::devices::type_letters;
use egui::Key;

/// Settings open at the table, with `letter` added as one of the project's own.
fn with_letter(letter: &str) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = demo(Section::Text);
    open_own(&mut h, Own::LetterWords);
    let before = head(&mut h);
    type_over(&mut h, tag_letters::NEW, letter);
    key(&mut h, Key::Tab);
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "a letter alone says nothing yet");
    type_over(&mut h, tag_letters::NEW_WORDS, "Heat tracing");
    key(&mut h, Key::Enter);
    h.run_steps(5);
    assert_eq!(head(&mut h), before + 1, "one step");
    (tmp, h)
}

fn remove(h: &mut H, letter: &str) {
    let id = format!("{}.{letter}", tag_letters::REMOVE);
    h.get_by_id(&id).scroll_to_me();
    h.run_steps(3);
    h.get_by_id(&id).click();
    h.run_steps(4);
}

#[test]
fn a_letter_of_your_own_is_added_and_taken_off() {
    let (_tmp, mut h) = with_letter("zz");
    assert_eq!(type_letters::words(&doc(&mut h), "ZZ"), Some("Heat tracing"));
    // Only one's own can be taken off.
    assert!(h.query_by_id(&format!("{}.K", tag_letters::REMOVE)).is_none());
    let before = head(&mut h);
    remove(&mut h, "ZZ");
    assert_eq!(head(&mut h), before + 1, "no device has it, so nothing is asked");
    assert_eq!(type_letters::words(&doc(&mut h), "ZZ"), None);
    assert!(h.query_by_id(&format!("{}.ZZ", tag_letters::REMOVE)).is_none());
}

/// A letter that devices have is asked about first, and they keep their tags.
#[test]
fn a_letter_in_use_goes_only_after_a_yes() {
    let (_tmp, mut h) = with_letter("ZZ");
    let d = doc(&mut h);
    let device = *d.devices().iter().find(|(_, d)| d.tag().is_some()).unwrap().0;
    crate::common::run(&mut h, "setprop", serde_json::json!({"device": device, "key": "tag", "value": "-ZZ1"}));
    h.run_steps(5);
    let before = head(&mut h);
    remove(&mut h, "ZZ");
    assert_eq!(head(&mut h), before, "it asks");
    h.get_by_id(sure::NO).click();
    h.run_steps(4);
    assert_eq!(type_letters::words(&doc(&mut h), "ZZ"), Some("Heat tracing"));
    remove(&mut h, "ZZ");
    h.get_by_id(sure::YES).click();
    h.run_steps(4);
    let d = doc(&mut h);
    assert_eq!((head(&mut h), type_letters::words(&d, "ZZ")), (before + 1, None));
    assert_eq!(d.devices().get(&device).and_then(|d| d.tag()), Some("-ZZ01"));
    assert_eq!(type_letters::table(&d).get("ZZ").map(|l| l.tags), Some(1), "it is still in the table");
}

/// The letter of a symbol, under More, is written when it is left, and the table has it.
#[test]
fn the_letter_of_a_symbol_is_set_under_more() {
    let (_tmp, mut h) = demo(Section::Text);
    open_own(&mut h, Own::TagLetters);
    let before = head(&mut h);
    type_over(&mut h, "ecad.projectsettings.prefix.coil", "QQ");
    key(&mut h, Key::Enter);
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "one step");
    let table = type_letters::table(&doc(&mut h));
    let relay = [type_letters::LetterKind::Relay].into();
    assert_eq!(table.get("QQ").map(|l| (l.given, &l.kinds)), Some((true, &relay)));
}

/// A letter without words of the project's own says what its devices are, one no symbol gives too.
#[test]
fn a_letter_says_what_its_devices_are() {
    use type_letters::LetterKind as K;
    let (_tmp, mut h) = demo(Section::Text);
    let table = type_letters::table(&doc(&mut h));
    for (letter, kind) in [("K", K::Relay), ("N", K::PlcNode), ("H", K::Lamp), ("F", K::Protection), ("W", K::Cable), ("X", K::Terminal)] {
        assert_eq!(table.get(letter).map(|l| l.kinds.iter().copied().collect::<Vec<_>>()), Some(vec![kind]), "{letter}");
    }
    assert!(table.values().all(|x| !x.kinds.is_empty() || x.tags == 0), "each letter in use has a word: {table:?}");
}
