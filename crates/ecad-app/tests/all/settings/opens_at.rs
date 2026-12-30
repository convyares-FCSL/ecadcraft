//! Settings opens at the page it was left at, also when the app starts again: at Project the first time, and with no project
//! open at a page of this computer.

use crate::canvas::mouse::harness_with;
use crate::checks::ui::demo_file;
use ecad_app::settings::Section;

#[test]
fn settings_opens_at_the_page_it_was_left_at() {
    let tmp = tempfile::Builder::new().prefix("ecad-settings-opens-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let reopen = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>| {
        h.state_mut().close_settings();
        h.run_steps(2);
        h.state_mut().open_settings_where_left();
        h.run_steps(3);
        h.state().settings.section
    };
    assert_eq!(reopen(&mut h), Section::Project, "the first time");
    h.state_mut().open_settings(Section::Plc);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Plc, "the page used last");
    // The state kept for this computer has it.
    assert_eq!(h.state().shell.state.settings_section, Section::Plc.name());
    // With no project a page of the project gives way, one of this computer does not.
    h.state_mut().close_settings();
    h.state_mut().close_project();
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Look, "a page of the project has nothing to show");
    h.state_mut().open_settings(Section::Keys);
    h.run_steps(3);
    assert_eq!(reopen(&mut h), Section::Keys);
}
