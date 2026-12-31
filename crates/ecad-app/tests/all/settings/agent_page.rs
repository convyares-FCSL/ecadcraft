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
        for k in 0..20 {
            let at = ecad_engine::project::now_ms().unwrap() - (k + 2) * 90_000_000 - i as u64;
            lately::note(&settings, Visit { agent: "assistant".into(), project: "Pump station".into(), changes: 3, began_ms: at, last_ms: at })
                .unwrap();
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

/// Lately has the page bar where its rows are more than the page has room for, and each visit is on one page of it.
#[test]
fn what_agents_did_lately_is_in_pages() {
    use egui_kittest::kittest::Queryable;
    let tmp = tempfile::tempdir().unwrap();
    let settings = Settings::at(tmp.path());
    let mut h = harness(Opts::new().size(1366.0, 768.0).panels());
    h.state_mut().agent.use_settings(settings.clone());
    let now = ecad_engine::project::now_ms().unwrap();
    let names: Vec<String> = (0..lately::KEPT).map(|k| format!("Project {k:02}")).collect();
    for (k, project) in names.iter().enumerate() {
        let at = now - (lately::KEPT - k) as u64 * 90_000_000;
        lately::note(&settings, Visit { agent: "assistant".into(), project: project.clone(), changes: 1, began_ms: at, last_ms: at }).unwrap();
    }
    h.state_mut().open_settings(Section::Agent);
    h.run_steps(5);
    let shown = |h: &crate::common::H| names.iter().filter(|n| h.query_by_label(n).is_some()).cloned().collect::<Vec<_>>();
    let mut seen = shown(&h);
    assert!(!seen.is_empty() && seen.len() < names.len());
    for page in 2..=names.len() {
        let label = format!("Page {page}");
        let Some(next) = h.query_by_label(&label) else { break };
        next.click();
        h.run_steps(4);
        seen.extend(shown(&h));
    }
    seen.sort();
    assert_eq!(seen, names);
}
