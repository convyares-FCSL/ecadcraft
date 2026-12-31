//! A setting stands once on its page of Settings (docs/user/projects.md, "The pages of Settings"): what the project's own rows
//! set is not among the page's defaults below them. On the demo project.

use crate::canvas::mouse::{Deltas, doc, harness_with, head};
use crate::checks::ui::demo_file;
use crate::common::{ById, save_shot};
use ecad_app::settings::{Section, page, search};
use ecad_app::shell::app::App;
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, App>;

/// The settings with a row of the project's own: their page, that row and their default.
const OWN: &[(Section, &str, &str)] = &[
    (Section::Text, "ecad.projectsettings.padding", "tags.padding"),
    (Section::Wires, "ecad.projectsettings.colours.code2", "wiring.colour_style"),
    (Section::Wires, "ecad.projectsettings.label_rule.net", "wiring.label_rule"),
    (Section::Wires, "ecad.projectsettings.label_min_length", "wiring.label_min_length"),
    (Section::Text, "ecad.projectsettings.text.font", "text.font"),
    (Section::Text, "ecad.setting.value.text.continuation_name.show", "text.continuation_name.show"),
    (Section::Text, "ecad.setting.value.text.continuation_caption.show", "text.continuation_caption.show"),
    (Section::Text, "ecad.setting.value.text.location.show", "text.location.show"),
    (Section::Text, "ecad.setting.value.text.wire_label.show", "text.wire_label.show"),
    (Section::Text, "ecad.setting.value.text.table_header.show", "text.table_header.show"),
    (Section::Text, "ecad.setting.value.text.channel_number.show", "text.channel_number.show"),
    (Section::Text, "ecad.setting.value.text.cable_length.show", "text.cable_length.show"),
];

fn demo() -> (tempfile::TempDir, H, Deltas) {
    let tmp = tempfile::Builder::new().prefix("ecad-stands-once-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    h.set_size(egui::vec2(1920.0, 1080.0));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h, deltas)
}

fn open(h: &mut H, section: Section) {
    h.state_mut().open_settings(section);
    h.run_steps(5);
}

#[test]
fn a_setting_stands_once_on_its_page() {
    let (_tmp, mut h, _) = demo();
    let mut twice = Vec::new();
    for (section, row, key) in OWN {
        crate::common::open_setting(&mut h, key);
        assert_eq!(h.state().settings.section, *section);
        assert!(h.query_by_id(row).is_some(), "{row} is on {section:?}");
        // A row of the table of texts is the default itself.
        let value = format!("{}.{key}", page::VALUE);
        if h.query_all_by_id(&value).count() > usize::from(value == *row) {
            twice.push(*key);
        }
    }
    assert!(twice.is_empty(), "on their page twice: {twice:?}");
}

/// Each is still found by the words of its default, and the page by the words of its row.
#[test]
fn a_setting_with_a_row_of_its_own_is_found() {
    for (_, _, key) in OWN {
        let entry = ecad_drawing_style::REGISTRY.find(key).unwrap();
        assert!(search::find(entry.label).iter().any(|f| f.key == Some(key)), "{key}");
    }
    assert!(search::find("font").iter().any(|f| f.section == Section::Text));
}

/// Settings ▸ Text and tags (docs/user/styles.md, "Text styles"): **Shown** of the wire labels takes them off the pages, in the
/// one step.
#[test]
fn wire_labels_are_hidden_in_the_table_of_texts() {
    let (_tmp, mut h, _) = demo();
    let labels = |h: &mut H| {
        let d = doc(h);
        d.page_order().iter().map(|p| ecad_engine::wires::draw::labels_on_page(&d, *p).len()).sum::<usize>()
    };
    assert!(labels(&mut h) > 0);
    crate::common::open_setting(&mut h, "text.wire_label.show");
    let show = "ecad.setting.value.text.wire_label.show";
    assert!(!h.get_by_id(show).accesskit_node().is_disabled(), "it can be picked");
    let before = head(&mut h);
    h.get_by_id(show).click();
    h.run_steps(4);
    assert_eq!(head(&mut h), before + 1, "one step");
    assert_eq!(labels(&mut h), 0);
}

/// The pictures of the three pages, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_pages() {
    if crate::common::shots().is_none() {
        return;
    }
    let (_tmp, mut h, deltas) = demo();
    let sizes = [(1920.0, 1080.0), (1366.0, 768.0)];
    for (theme, (wide, high)) in ["light", "dark"].into_iter().flat_map(|t| sizes.map(|s| (t, s))) {
        h.set_size(egui::vec2(wide, high));
        h.state_mut().theme_command(&format!("ui.theme {theme}"));
        for (section, last) in
            [(Section::Text, "tags.sub.separator"), (Section::Wires, "wiring.junction_dot"), (Section::Text, "text.bold_stroke_weight")]
        {
            open(&mut h, section);
            save_shot(&h, &deltas, &format!("{section:?}-{theme}-{wide}-top.png"));
            crate::common::open_setting(&mut h, last);
            save_shot(&h, &deltas, &format!("{section:?}-{theme}-{wide}-{last}.png"));
        }
        crate::settings::leaving::open_own(&mut h, ecad_app::settings::lines::Own::LetterWords);
        save_shot(&h, &deltas, &format!("Letters-{theme}-{wide}.png"));
        h.state_mut().open_setting("text.tag.show");
        h.run_steps(5);
        save_shot(&h, &deltas, &format!("Texts-{theme}-{wide}.png"));
    }
    h.state_mut().theme_command("ui.theme dark");
}
