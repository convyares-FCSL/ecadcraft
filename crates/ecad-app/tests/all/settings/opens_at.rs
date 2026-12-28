//! Where Settings opens: at Everyday the first time, then at the section used last, or always at Everyday when chosen in
//! Appearance (`ui.settingsopens everyday`); and what was left open under Advanced stays so when the app starts again.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use crate::common::ById;
use ecad_app::settings::{Group, Section};
use egui_kittest::kittest::Queryable;

#[test]
fn settings_opens_at_everyday_or_the_last_section() {
    let tmp = tempfile::Builder::new().prefix("ecad-settings-opens-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let reopen = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        h.state_mut().close_settings();
        h.run_steps(2);
        h.state_mut().open_settings_where_chosen();
        h.run_steps(3);
        h.state().settings.section
    };
    assert_eq!(reopen(&mut h), Section::Everyday, "the first time");
    assert!(h.query_by_id(Group::Project.name()).is_none(), "Advanced is folded");
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::PageTypes, "the section used last");
    assert!(h.query_by_id(Section::PageTypes.name()).is_some(), "Advanced is as it was left");
    // The state kept for this computer has it.
    let kept = &h.state().shell.state;
    assert_eq!((kept.settings_section.as_str(), kept.settings_advanced), (Section::PageTypes.name(), true));
    // Appearance has the choice.
    h.state_mut().open_settings(Section::Display);
    h.run_steps(4);
    assert!(h.query_by_label("Settings opens").is_some(), "the choice in Appearance");
    h.state_mut().settings_opens_command("ui.settingsopens everyday");
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Everyday);
    h.state_mut().settings_opens_command("ui.settingsopens last");
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(3);
    // With no project a section of the project gives way, one of this computer does not.
    h.state_mut().close_settings();
    h.state_mut().close_project();
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Everyday, "a section of the project has nothing to show");
    h.state_mut().open_settings(Section::Shortcuts);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Shortcuts);
}
