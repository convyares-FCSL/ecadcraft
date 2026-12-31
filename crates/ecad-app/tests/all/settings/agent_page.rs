//! Settings ▸ Agent, for a person to look at.

use ecad_app::settings::Section;
use ecad_app::settings::agent::MORE;
use ecad_engine::agent::folders::Folders;
use ecad_engine::agent::lately::{self, Visit};
use ecad_engine::cables::views::Settings;

use crate::common::{Opts, by_id, harness, save_shot, shots};

/// The page as it is at first, and with folders, visits and More open (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_agent_page() {
    use egui_kittest::kittest::Queryable;
    if shots().is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings::at(tmp.path());
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness(Opts::new().size(1920.0, 1080.0).panels().deltas(Some(deltas.clone())));
    h.state_mut().agent.use_settings(settings.clone());
    for (i, theme) in ["light", "dark"].into_iter().enumerate() {
        h.state_mut().theme_command(&format!("ui.theme {theme}"));
        h.state_mut().agent.set_folders(Folders::OpenProject);
        h.state_mut().open_settings(Section::Agent);
        h.run_steps(5);
        save_shot(&h, &deltas, &format!("{theme}-agent-at-first.png"));
        h.state_mut().close_settings();
        h.run_steps(3);
        for (agent, project, changes, ago) in
            [("assistant", "Pump station", 18, 0), ("reviewer", "Filter skid", 0, 3_600_000), ("assistant", "Filter skid", 1, 90_000_000)]
        {
            let at = ecad_engine::project::now_ms().unwrap() - ago - i as u64;
            lately::note(&settings, Visit { agent: agent.into(), project: project.into(), changes, began_ms: at, last_ms: at }).unwrap();
        }
        let list = vec![std::env::temp_dir(), std::path::PathBuf::from("/projects/that/are/gone")];
        h.state_mut().agent.set_folders(Folders::Only(list));
        h.state_mut().open_settings(Section::Agent);
        h.run_steps(5);
        if i == 0 {
            h.get(by_id(MORE)).click();
            h.run_steps(5);
        }
        save_shot(&h, &deltas, &format!("{theme}-agent-folders.png"));
        h.state_mut().close_settings();
        h.run_steps(3);
    }
}
