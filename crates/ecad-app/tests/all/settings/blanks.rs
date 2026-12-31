//! A box whose value is left empty shows no stored word, and leaving it empty stores that word again
//! (docs/user/projects.md, "Change a setting").

use crate::common::{ById, H, Opts, doc, harness, head, open_setting, run, set_by_hand};
use ecad_app::settings::{Section, page};
use egui_kittest::kittest::NodeT;
use serde_json::json;

/// Every default whose empty value has a word of its own, with a value to type over it.
const BLANK: [(&str, &str, &str); 5] = [
    ("rating.bundling", "none", "3 bunched"),
    ("wiring.number_pattern", "none", "{potential}.{page}-{n}"),
    ("wiring.label_copy_colour", "none", "RD"),
    ("terminal_block.level.separator", "none", ":"),
    ("tags.sub.separator", "space", "/"),
];

fn shown(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

fn stored(h: &mut H, key: &str) -> String {
    let d = doc(h);
    ecad_model::registry::resolve(&d, ecad_drawing_style::REGISTRY.find(key).unwrap(), ecad_model::registry::Scope::project()).text()
}

#[test]
fn a_box_with_nothing_set_is_empty_and_emptied_stores_its_word() {
    let mut h = harness(Opts::new().size(1920.0, 1080.0));
    for (key, word, typed) in BLANK {
        run(&mut h, "setdefault", json!({"key": key, "value": word}));
        let id = format!("{}.{key}", page::VALUE);
        open_setting(&mut h, key);
        assert_eq!(shown(&h, &id), "", "{key}");
        let before = head(&mut h);
        set_by_hand(&mut h, key, typed);
        assert_eq!((stored(&mut h, key).as_str(), head(&mut h)), (typed, before + 1), "{key}");
        assert_eq!(shown(&h, &id), typed, "{key}");
        h.get_by_id(&id).focus();
        h.run_steps(2);
        h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
        crate::common::key(&mut h, eframe::egui::Key::Backspace);
        crate::common::key(&mut h, eframe::egui::Key::Enter);
        h.run_steps(3);
        assert_eq!((stored(&mut h, key).as_str(), head(&mut h)), (word, before + 2), "{key}");
        assert_eq!(shown(&h, &id), "", "{key}");
    }
}

/// The columns of the revisions page are the title block's until it has its own.
#[test]
fn the_columns_of_the_revisions_page_are_empty_until_it_has_its_own() {
    let mut h = harness(Opts::new().size(1920.0, 1080.0));
    h.state_mut().open_settings(Section::Lists);
    h.run_steps(4);
    let before = head(&mut h);
    assert_eq!(shown(&h, "ecad.project.props.revision_page_columns"), "");
    h.state_mut().open_settings(Section::Text);
    h.run_steps(3);
    assert_eq!(head(&mut h), before, "nothing is written by looking");
}
