//! Where Settings opens on the demo project: at Project info by default, at the section used last when chosen in
//! Appearance (`ui.settingsopens last`), and at Appearance from Home with no project.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::settings::Section;
use egui_kittest::kittest::Queryable;

#[test]
fn settings_opens_at_project_info_or_the_last_section() {
    let dir = std::env::temp_dir().join(format!("ecad-settings-opens-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let reopen = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        h.state_mut().shell.settings_open = false;
        h.run_steps(2);
        h.state_mut().open_settings_where_chosen();
        h.run_steps(3);
        h.state().settings.section
    };
    assert_eq!(reopen(&mut h), Section::Project, "Project info by default");
    // Appearance has the choice.
    h.state_mut().open_settings(Section::Display);
    h.run_steps(4);
    assert!(h.query_by_label("Settings opens").is_some(), "the choice in Appearance");
    h.state_mut().settings_opens_command("ui.settingsopens last");
    h.state_mut().open_settings(Section::PageTypes);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::PageTypes, "the section used last");
    h.state_mut().settings_opens_command("ui.settingsopens project");
    assert_eq!(reopen(&mut h), Section::Project);
    // From Home, with no project: Appearance.
    h.state_mut().shell.settings_open = false;
    h.state_mut().close_project();
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Display, "Appearance with no project");
    let _ = std::fs::remove_dir_all(&dir);
}
