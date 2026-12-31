//! The folders an agent may use, set on Settings ▸ Agent, against the window an agent works in: they count beside the folders its
//! server is started with, hold from the next call, and are the person's alone.

use ecad_app::settings::agent as sa;
use ecad_engine::agent::access;
use ecad_engine::agent::folders::Folders;
use ecad_engine::agent::lately;
use ecad_engine::cables::views::Settings;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use crate::window::bridge::{H, conductors, live_app, server, server_in, wire};

const SETTING: &str = "Settings ▸ Agent";

/// A window an agent can reach, with its own settings folder and its project saved in `mine`, beside `other`.
fn place() -> (tempfile::TempDir, H, u16) {
    let tmp = tempfile::Builder::new().prefix("ecad-window-folders-").tempdir().unwrap();
    for d in ["mine", "other", "settings"] {
        std::fs::create_dir(tmp.path().join(d)).unwrap();
    }
    let (mut h, port) = live_app();
    h.state_mut().agent.use_settings(Settings::at(tmp.path().join("settings")));
    h.state_mut().agent.control_flag(port);
    h.state_mut().save_as(&tmp.path().join("mine/pump.ecadproj").to_string_lossy()).unwrap();
    h.run_steps(2);
    (tmp, h, port)
}

fn only(tmp: &tempfile::TempDir, folder: &str) -> Folders {
    Folders::Only(vec![tmp.path().join(folder)])
}

/// Nothing set: the project that is open, and a file only where the server was started for it. Set: both count.
#[test]
fn the_folders_of_the_window_and_of_the_server_both_count() {
    let (tmp, mut h, port) = place();
    let mut a = server_in(port, true, "tester", Some(tmp.path().into()));
    let mut print = |h: &mut H, to: &str| {
        let r = a.tool(h, "execute", json!({"command": "printbook", "params": {"path": tmp.path().join(to).to_string_lossy()}}));
        (r["isError"] != json!(true), r["content"][0]["text"].as_str().unwrap().to_string())
    };
    assert!(print(&mut h, "other/1.pdf").0, "nothing set in the window: the folder of its start");
    h.state_mut().agent.set_folders(only(&tmp, "mine"));
    let (done, said) = print(&mut h, "other/2.pdf");
    assert!(!done && said.contains(SETTING), "{said}");
    assert!(print(&mut h, "mine/2.pdf").0);
    assert!(!tmp.path().join("other/2.pdf").exists());
}

/// With its project outside, the window tells an agent nothing of it and shows no picture of it.
#[test]
fn a_project_outside_the_folders_is_closed_to_an_agent() {
    let (tmp, mut h, port) = place();
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "wire", wire(0.0));
    h.state_mut().agent.set_folders(only(&tmp, "other"));
    let before = conductors(&mut h);
    for (tool, args) in [
        ("execute", json!({"command": "wire", "params": wire(5.0)})),
        ("ecad_project", json!({})),
        ("inspect_drawing", json!({})),
        ("render", json!({})),
        ("screenshot", json!({})),
        ("save", json!({})),
    ] {
        let m = a.refused(&mut h, tool, args);
        assert!(m.contains(SETTING) && !m.contains("pump"), "{tool}: {m}");
    }
    assert_eq!(conductors(&mut h), before);
    // Another agent that connects now learns no name either.
    let mut b = server(port, true, "second");
    assert!(!b.refused(&mut h, "ecad_project", json!({})).contains("pump"));
    h.state_mut().agent.set_folders(only(&tmp, "mine"));
    a.exec(&mut h, "wire", wire(5.0));
    assert_eq!(conductors(&mut h), before + 1);
}

/// Neither its commands nor the window's own reach the list, and it is kept in this computer's settings.
#[test]
fn an_agent_in_the_window_cannot_change_its_folders() {
    let (tmp, mut h, port) = place();
    let settings = Settings::at(tmp.path().join("settings"));
    h.state_mut().agent.set_folders(only(&tmp, "mine"));
    let mut a = server(port, true, "tester");
    for params in [json!({"folders": null}), json!({"mode": "write"}), json!({})] {
        a.exec_refused(&mut h, "agentaccess", params);
    }
    a.exec_refused(&mut h, "agentsession", json!({"do": "undo"}));
    assert_eq!(access::load(&settings).folders, only(&tmp, "mine"));
    assert_eq!(h.state().agent.folders(), &only(&tmp, "mine"));
}

#[test]
fn the_page_sets_the_folders_and_lists_what_agents_did() {
    let (tmp, mut h, port) = place();
    let settings = Settings::at(tmp.path().join("settings"));
    let mut a = server(port, true, "tester");
    a.exec(&mut h, "text", json!({"at": [0, 0], "text": "SECRET WORDS", "height": 5}));
    a.exec(&mut h, "wire", wire(0.0));
    a.bye(&mut h);
    h.run_steps(3);
    let kept = lately::load(&settings);
    assert_eq!((kept.len(), kept[0].agent.as_str(), kept[0].changes), (1, "tester", 2), "{kept:?}");
    assert!(!std::fs::read_to_string(tmp.path().join("settings").join(lately::FILE_NAME)).unwrap().contains("SECRET"));
    h.state_mut().open_settings(ecad_app::settings::Section::Agent);
    h.run_steps(3);
    assert!(h.query_by_label("2 changes").is_some());
    // Only these folders, none yet: nothing is open to an agent.
    h.get_by_label("Only these folders").click();
    h.run_steps(3);
    assert_eq!(access::load(&settings).folders, Folders::nothing());
    let add = |h: &mut H, folder: &str| {
        let entry = crate::common::by_id(sa::FOLDER_PATH);
        h.get(entry).scroll_to_me();
        h.run_steps(30);
        h.get(crate::common::by_id(sa::FOLDER_PATH)).click();
        h.run_steps(2);
        h.get(crate::common::by_id(sa::FOLDER_PATH)).type_text(folder);
        h.run_steps(2);
        h.get(crate::common::by_id(sa::ADD_FOLDER)).click();
        h.run_steps(3);
    };
    for _ in 0..2 {
        add(&mut h, &tmp.path().join("other").to_string_lossy());
        assert_eq!(access::load(&settings).folders, only(&tmp, "other"), "once, however often it is added");
    }
    add(&mut h, &tmp.path().join("nowhere").to_string_lossy());
    assert_eq!(access::load(&settings).folders, only(&tmp, "other"), "a folder that is not there is not taken");
    assert!(h.state().agent.outside().is_some(), "the open project lies elsewhere");
    h.get(crate::common::by_id(&format!("{}.0", sa::REMOVE_FOLDER))).click();
    h.run_steps(3);
    assert_eq!(access::load(&settings).folders, Folders::nothing());
    h.get_by_label("The open project").click();
    h.run_steps(3);
    assert_eq!(access::load(&settings).folders, Folders::OpenProject);
}
