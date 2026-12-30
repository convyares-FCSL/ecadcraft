//! A setting stands once on its page of Settings (docs/user/projects.md, "Settings", Topic pages): what the project's own rows
//! set is not among the page's defaults below them. On the demo project.

use crate::canvas::mouse::{Deltas, doc, harness_with, head};
use crate::checks::ui::demo_file;
use crate::common::{ById, save_shot};
use ecad_app::settings::{Section, search, topic};
use ecad_app::shell::app::App;
use ecad_model::look::{Shown, TextKind};
use egui_kittest::Harness;
use egui_kittest::kittest::NodeT;

type H = Harness<'static, App>;

/// The settings with a row of the project's own: their page, that row and their default.
const OWN: &[(Section, &str, &str)] = &[
    (Section::Tags, "ecad.projectsettings.padding", "tags.padding"),
    (Section::Wires, "ecad.projectsettings.colours.code2", "wiring.colour_style"),
    (Section::Wires, "ecad.projectsettings.label_rule.net", "wiring.label_rule"),
    (Section::Wires, "ecad.projectsettings.label_min_length", "wiring.label_min_length"),
    (Section::TextStyles, "ecad.projectsettings.text.font", "text.font"),
    (Section::TextStyles, "ecad.projectsettings.text.continuation_name.show", "text.continuation_name.show"),
    (Section::TextStyles, "ecad.projectsettings.text.continuation_caption.show", "text.continuation_caption.show"),
    (Section::TextStyles, "ecad.projectsettings.text.location.show", "text.location.show"),
    (Section::TextStyles, "ecad.projectsettings.text.wire_label.show", "text.wire_label.show"),
    (Section::TextStyles, "ecad.projectsettings.text.table_header.show", "text.table_header.show"),
    (Section::TextStyles, "ecad.projectsettings.text.channel_number.show", "text.channel_number.show"),
    (Section::TextStyles, "ecad.projectsettings.text.cable_length.show", "text.cable_length.show"),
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
        open(&mut h, *section);
        assert!(h.query_by_id(row).is_some(), "{row} is on {section:?}");
        if h.query_by_id(&format!("{}.{key}", topic::VALUE)).is_some() {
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
    assert!(search::find("font").iter().any(|f| f.section == Section::TextStyles && f.key.is_none()));
}

/// Settings ▸ Text styles (docs/user/styles.md, "Text styles"): **Shown** of the wire labels takes them off the pages, in the
/// one step OK writes.
#[test]
fn wire_labels_are_hidden_in_the_table_of_texts() {
    let (_tmp, mut h, _) = demo();
    let labels = |h: &mut H| {
        let d = doc(h);
        d.page_order().iter().map(|p| ecad_engine::wires::draw::labels_on_page(&d, *p).len()).sum::<usize>()
    };
    assert!(labels(&mut h) > 0);
    open(&mut h, Section::TextStyles);
    let show = "ecad.projectsettings.text.wire_label.show";
    assert!(!h.get_by_id(show).accesskit_node().is_disabled(), "it can be picked");
    let props = h.state_mut().dialogs.project_props.as_mut().unwrap();
    let row = props.text.as_mut().unwrap().rows.iter_mut().find(|r| r.kind == TextKind::WireLabel).unwrap();
    row.show = Some(ecad_model::Word::word(Shown::Off).into());
    h.run_steps(2);
    let before = head(&mut h);
    crate::common::click_key(&mut h, "ecad.projectprops.ok");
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
    for theme in ["light", "dark"] {
        h.state_mut().theme_command(&format!("ui.theme {theme}"));
        for (section, last) in
            [(Section::Tags, "tags.sub.separator"), (Section::Wires, "wiring.junction_dot"), (Section::TextStyles, "text.bold_stroke_weight")]
        {
            open(&mut h, section);
            save_shot(&h, &deltas, &format!("{section:?}-{theme}-top.png"));
            h.get_by_id(&format!("{}.{last}", topic::VALUE)).scroll_to_me();
            h.run_steps(5);
            save_shot(&h, &deltas, &format!("{section:?}-{theme}-foot.png"));
        }
    }
    h.state_mut().theme_command("ui.theme dark");
}
