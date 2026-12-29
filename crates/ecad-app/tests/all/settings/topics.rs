//! Settings' grouped list and its topic pages, on the demo project: the list folds to its five headings and walks by
//! keyboard; a topic page's default is set and reset through `setdefault`, one transaction each.

use crate::canvas::mouse::{doc, harness_with, head};
use crate::checks::ui::demo_file;
use crate::common::ById;
use ecad_app::settings::{ADVANCED, Group, Section, topic};
use eframe::egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

type H = Harness<'static, ecad_app::shell::app::App>;

fn demo(name: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-topics-{name}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn focused(h: &H) -> Option<String> {
    use egui_kittest::kittest::NodeT;
    h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.is_focused())).find_map(|n| n.accesskit_node().author_id().map(str::to_string))
}

fn key(h: &mut H, k: Key) {
    h.key_press(k);
    h.run_steps(2);
}

#[test]
fn the_list_folds_to_its_groups_and_walks_by_keyboard() {
    let (_tmp, mut h) = demo("keys");
    h.state_mut().open_settings(Section::Checks);
    h.run_steps(3);
    // Only the open page's group is unfolded.
    for g in Group::ALL {
        for s in g.sections() {
            assert_eq!(h.query_by_id(s.name()).is_some(), g == Group::Release, "{}", s.name());
        }
    }
    // Fold Release from its heading: every group folded, five headings left.
    h.get_by_id(Group::Release.name()).click();
    h.run_steps(2);
    assert!(Section::ALL.iter().all(|s| h.query_by_id(s.name()).is_none()), "all folded");
    // The keyboard on Project's heading: Down moves between the headings.
    h.get_by_id(Group::Project.name()).focus();
    h.run_steps(2);
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::ArrowDown);
    assert_eq!(focused(&h).as_deref(), Some(Group::Content.name()), "two headings down");
    // Right unfolds Content; Right again goes to its first page; Enter opens that page.
    key(&mut h, Key::ArrowRight);
    assert!(h.query_by_id(Section::Wires.name()).is_some(), "Content unfolded");
    key(&mut h, Key::ArrowRight);
    assert_eq!(focused(&h).as_deref(), Some(Section::Wires.name()));
    key(&mut h, Key::ArrowDown);
    key(&mut h, Key::Enter);
    assert_eq!(h.state().settings.section, Section::Terminals, "Enter opens the page");
    // Left goes back to the heading, Left again folds it, and once more goes to Advanced, which folds them all.
    key(&mut h, Key::ArrowLeft);
    assert_eq!(focused(&h).as_deref(), Some(Group::Content.name()));
    key(&mut h, Key::ArrowLeft);
    assert!(h.query_by_id(Section::Wires.name()).is_none(), "Content folded");
    assert_eq!(h.state().settings.section, Section::Terminals, "folding leaves the page open");
    key(&mut h, Key::ArrowLeft);
    assert_eq!(focused(&h).as_deref(), Some(ADVANCED));
    key(&mut h, Key::ArrowLeft);
    assert!(Group::ALL.iter().all(|g| h.query_by_id(g.name()).is_none()), "Advanced folded");
    key(&mut h, Key::ArrowUp);
    key(&mut h, Key::Enter);
    assert_eq!(h.state().settings.section, Section::Everyday);
}

#[test]
fn a_topic_page_sets_and_resets_its_default_in_one_transaction() {
    let (_tmp, mut h) = demo("default");
    h.state_mut().open_settings(Section::Plc);
    h.run_steps(4);
    let key = "plc.spare.text";
    let value = format!("{}.{key}", topic::VALUE);
    assert!(h.query_by_id(&value).is_some(), "PLC shows its spare text");
    assert!(h.query_by_id(&format!("{}.wiring.label_rule", topic::VALUE)).is_none(), "and not Wires' defaults");
    let entry = ecad_drawing_style::REGISTRY.entries().find(|e| e.key == key).expect("the entry");
    // The project's own value, if it sets one.
    let stored = |h: &mut H| {
        let d = doc(h);
        let r = ecad_model::registry::resolve(&d, entry, ecad_model::registry::Scope::project());
        (r.from == ecad_model::registry::Source::Project).then(|| r.text())
    };
    assert_eq!(stored(&mut h), None, "the built-in at first");
    h.get_by_id(&value).focus();
    h.run_steps(1);
    h.get_by_id(&value).type_text("Reserve");
    h.run_steps(2);
    let before = head(&mut h);
    h.get_by_id(&format!("{}.{key}", topic::APPLY)).click();
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(stored(&mut h).is_some_and(|v| v.contains("Reserve")), "the project's own value: {:?}", stored(&mut h));
    h.get_by_id(&format!("{}.{key}", topic::RESET)).click();
    h.run_steps(3);
    assert_eq!(head(&mut h), before + 2, "Reset is one transaction too");
    assert_eq!(stored(&mut h), None, "back to the built-in");
    // Where it comes from: Standards, at that default.
    h.get_by_id(&format!("{}.{key}", topic::CHAIN)).click();
    h.run_steps(3);
    assert_eq!(h.state().settings.section, Section::Standards);
    let focus = h.state().settings.standards.focus.and_then(|k| h.state().settings.standards.defaults.entry(k)).map(|e| e.key);
    assert_eq!(focus, Some(key));
}

/// A group a topic names that no default carries would leave that topic's defaults out without a word.
#[test]
fn every_group_a_topic_names_has_defaults() {
    let groups: std::collections::BTreeSet<&str> = ecad_drawing_style::REGISTRY.entries().map(|e| e.group).collect();
    for (sec, names) in topic::TOPICS {
        for g in *names {
            assert!(groups.contains(g), "{sec:?} names group {g:?}, which no default has");
        }
    }
}

/// Terminals and connectors' strip defaults: an entry left changed writes the project's default through `strippart` or
/// `strip` (one transaction), Esc writes nothing and keeps Settings open, a refused value leaves the project as it was.
#[test]
fn terminals_sets_the_projects_strip_defaults() {
    use ecad_app::settings::strip_defaults::{PART, SIZE};
    use ecad_model::objects::devices::StripPart;
    let (_dir, mut h) = demo("strips");
    h.state_mut().open_settings(Section::Terminals);
    h.run_steps(4);
    let manufacturer = format!("{PART}.end_stop.manufacturer");
    let pe_order = format!("{PART}.terminal_block_pe.supplier_part_no");
    let bar = format!("{SIZE}.bar_length");
    assert!(h.query_by_id(&pe_order).is_some(), "a terminal type's row");
    let type_in = |h: &mut H, id: &str, text: &str| {
        h.get_by_id(id).focus();
        h.run_steps(1);
        h.get_by_id(id).type_text(text);
        h.run_steps(1);
        key(h, Key::Enter);
        h.run_steps(2);
    };
    let before = head(&mut h);
    type_in(&mut h, &manufacturer, "Acme");
    assert_eq!(head(&mut h), before + 1, "one transaction");
    let strips = |h: &mut H| doc(h).settings().strips.clone();
    assert_eq!(strips(&mut h).parts.get(&StripPart::EndStop).and_then(|l| l.manufacturer().map(str::to_string)).as_deref(), Some("Acme"));
    // Escape puts the text back and writes nothing.
    h.get_by_id(&manufacturer).focus();
    h.run_steps(1);
    h.get_by_id(&manufacturer).type_text("x");
    h.run_steps(1);
    key(&mut h, Key::Escape);
    assert!(h.state().shell.settings_open, "Esc in a box leaves the box, not Settings");
    h.run_steps(2);
    assert_eq!(head(&mut h), before + 1, "Escape writes nothing");
    // The bar length: a value out of range is refused; a good one is set.
    type_in(&mut h, &bar, "99");
    assert_eq!(head(&mut h), before + 1, "refused");
    assert_eq!(strips(&mut h).bar_length, None);
    assert!(h.state().settings.strip_defaults.error().is_some(), "the refusal is shown");
    h.get_by_id(&bar).focus();
    h.run_steps(1);
    key(&mut h, Key::End);
    for _ in 0..2 {
        key(&mut h, Key::Backspace);
    }
    h.get_by_id(&bar).type_text("12");
    h.run_steps(1);
    key(&mut h, Key::Enter);
    h.run_steps(2);
    assert_eq!(strips(&mut h).bar_length, Some(12));
    assert_eq!(head(&mut h), before + 2);
}

/// Terminals and connectors: the saved connector types are renamed and deleted there, and the default type is picked from the
/// list, a name of one's own being typed.
#[test]
fn terminals_keeps_the_saved_connector_types_and_picks_the_default_from_the_list() {
    use ecad_app::settings::connector_types::{DELETE, NEW_NAME, RENAME};
    use ecad_electrical::connectors::saved;
    let (_dir, mut h) = demo("connector-types");
    let save = serde_json::json!({"name": "Level sensor", "family": "m12_a", "pins": 4, "parts": {"plug": ["hood"]}});
    h.state_mut().cad.run("connectortype", save).unwrap();
    h.state_mut().open_settings(Section::Terminals);
    h.run_steps(4);
    let stored = |h: &mut H| doc(h).display().get("connector.builder.family").cloned();
    let pick = format!("{}.connector.builder.family", topic::VALUE);
    let choose = |h: &mut H, words: &str| {
        h.get_by_id(&pick).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&pick).click();
        h.run_steps(3);
        // A long list scrolls.
        h.get_all_by_label(words).last().unwrap().scroll_to_me();
        h.run_steps(3);
        h.get_all_by_label(words).last().unwrap().click();
        h.run_steps(4);
    };
    choose(&mut h, "Level sensor");
    let own = saved::list(&doc(&mut h))[0].0.clone();
    assert_eq!(stored(&mut h), Some(own.text()), "stored by its id, so a new name keeps it");

    // Rename, then a refused name: the reason shows and nothing changes.
    for (name, after) in [("Tank sensor", "Tank sensor"), ("Plain", "Tank sensor")] {
        h.get_by_id(&format!("{RENAME}.0")).scroll_to_me();
        h.run_steps(3);
        h.get_by_id(&format!("{RENAME}.0")).click();
        h.run_steps(3);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
        h.get_by_id(NEW_NAME).type_text(name);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
        assert_eq!(saved::list(&doc(&mut h))[0].1, after);
    }
    assert!(h.query_by_label_contains("is a connector type already").is_some());

    // A listed type, then one of one's own by its name.
    choose(&mut h, "M12 A-coded");
    assert_eq!(stored(&mut h).as_deref(), Some("m12a"));
    choose(&mut h, "Custom\u{2026}");
    h.get_by_id(&format!("{pick}.name")).type_text("Hopper plug");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(stored(&mut h).as_deref(), Some("custom:Hopper plug"));

    // Deleted while it is the default: the default goes with it.
    choose(&mut h, "Tank sensor");
    h.get_by_id(&format!("{DELETE}.0")).scroll_to_me();
    h.run_steps(3);
    h.get_by_id(&format!("{DELETE}.0")).click();
    h.run_steps(4);
    assert!(saved::list(&doc(&mut h)).is_empty());
    assert_eq!(stored(&mut h), None);
}

/// The value the drop-down of `key` on Text styles shows, in `language`.
fn text_choice(h: &mut H, language: &str, key: &str) -> String {
    use egui_kittest::kittest::NodeT;
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(4);
    h.get_by_id(&format!("{}.{key}", topic::VALUE)).accesskit_node().value().unwrap_or_default()
}

/// Settings ▸ Text styles (docs/user/styles.md, "Show and hide text"): a drop-down says its choice in words, not in the
/// word it is stored as.
#[test]
fn a_text_setting_reads_as_words_in_every_language() {
    use ecad_model::registry::Kind;
    let (_tmp, mut h) = demo("words");
    h.state_mut().open_settings(Section::TextStyles);
    h.run_steps(4);
    for e in topic::entries(Section::TextStyles) {
        let Kind::Choice(raw) = e.kind else { continue };
        let shown = text_choice(&mut h, "en", e.key);
        assert!(!shown.is_empty() && !raw.contains(&shown.as_str()), "{} shows {shown:?}", e.key);
    }
    for (key, words) in [
        ("text.tag.show", ["Shown", "Affiché", "Angezeigt"]),
        ("text.tag.form", ["Tag", "Repère", "Kennzeichen"]),
        ("text.function.show", ["Only where it differs from the page", "Seulement s'il diffère de la page", "Nur wo abweichend vom Blatt"]),
        ("text.place.side", ["Under the description", "Sous la description", "Unter der Beschreibung"]),
    ] {
        for (language, want) in ["en", "fr", "de"].into_iter().zip(words) {
            assert_eq!(text_choice(&mut h, language, key), want, "{key} in {language}");
        }
    }
}
