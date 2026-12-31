//! **Restore this page's defaults** on a page of Settings (docs/user/projects.md, "Project info and project settings"): it
//! asks with what changes, takes the project's own values off in one step, and leaves what a person typed.

use crate::common::{ById, H, Opts, click_key, doc, harness, head, ok, run};
use ecad_app::settings::Section;
use ecad_app::settings::lines::{LINES, Own};
use ecad_app::settings::restore::RESTORE;
use ecad_app::shell::sure;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

fn show(h: &mut H, section: Section) {
    h.state_mut().open_settings(section);
    h.run_steps(5);
}

#[test]
fn it_says_what_changes_and_is_one_step() {
    let mut h = harness(Opts::new().size(1920.0, 1080.0));
    run(&mut h, "projectprops", json!({"customer": "Northern Pumps", "tag_padding": 3, "tag_prefixes": {"coil": "Q"}}));
    run(&mut h, "setdefault", json!({"key": "wiring.label_rule", "value": "each"}));
    let set = doc(&mut h);
    let before = head(&mut h);
    show(&mut h, Section::Text);
    click_key(&mut h, RESTORE);
    h.run_steps(3);
    let names: Vec<String> = h.query_all_by_label_contains("\u{2192}").map(|n| format!("{:?}", n.accesskit_node().value())).collect();
    for line in ["Digits in a tag: 3 \u{2192} 2", "Tag letter, Contactor / relay coil: -Q \u{2192} -K"] {
        assert!(h.query_by_label(line).is_some(), "{line} in {names:?}");
    }
    click_key(&mut h, sure::NO);
    assert_eq!(head(&mut h), before, "No changes nothing");
    click_key(&mut h, RESTORE);
    h.run_steps(3);
    click_key(&mut h, sure::YES);
    h.run_steps(3);
    let now = doc(&mut h);
    assert_eq!((head(&mut h), now.settings().tag_padding()), (before + 1, 2));
    assert_eq!(now.settings().wiring.label_rule, set.settings().wiring.label_rule, "another page's stays");
    assert_eq!(now.project(), set.project());
    ok(&mut h, "u");
    assert_eq!(doc(&mut h).settings(), set.settings());
}

/// A page of what a person typed, and one of this computer, have no button; a page with nothing of the project's says so.
#[test]
fn a_page_with_nothing_to_restore_does_not_ask() {
    let mut h = harness(Opts::new().size(1920.0, 1080.0));
    for section in [Section::Project, Section::Look] {
        show(&mut h, section);
        assert!(h.query_by_id(RESTORE).is_none(), "{section:?}");
    }
    show(&mut h, Section::Checks);
    let before = head(&mut h);
    click_key(&mut h, RESTORE);
    h.run_steps(3);
    assert!(h.query_by_id(sure::YES).is_none());
    assert!(h.query_by_label("This project sets nothing on this page: every value is the standard's.").is_some());
    assert_eq!(head(&mut h), before);
}

/// Each line that is no default is taken back with its page, or is what a person made.
#[test]
fn every_line_is_restored_or_a_persons_own() {
    let kept = |own: Own| matches!(own, Own::LetterWords | Own::StripParts | Own::PowerGroups | Own::PageTypes | Own::Wiring | Own::Catalogue(_));
    for line in LINES.iter().filter(|l| l.keys.is_empty()) {
        let own = line.own.expect("a line holds a default or a setting");
        assert_eq!(ecad_app::settings::restore::setting(own).is_none(), kept(own), "{own:?}");
    }
}
