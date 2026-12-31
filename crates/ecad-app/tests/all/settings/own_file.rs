//! Your own settings saved to a file and taken in on another computer (docs/user/projects.md, "Your settings in a file").

use ecad_app::settings::Section;
use ecad_app::settings::carry::{FORMAT, Group, OPEN, OPEN_PATH, OwnSettings, SAVE, SAVE_PATH, TAKE_IN, TICK, Ticks};
use ecad_app::shell::keymap::{self, Chord, Keymap};
use ecad_engine::agent::access::Mode;
use ecad_engine::agent::folders::Folders;
use ecad_engine::cables::views::Settings;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::common::{H, Opts, by_id, harness, save_shot, shots};

const ALL: Ticks = [true; 5];

/// A window with its own settings folder in `dir`.
fn computer(dir: &std::path::Path) -> H {
    let mut h = harness(Opts::new().size(1920.0, 1080.0).panels());
    h.state_mut().agent.use_settings(Settings::at(dir));
    h.run_steps(2);
    h
}

/// A window whose own settings are none of those ECAD starts with; `folder` is there.
fn changed(dir: &std::path::Path, folder: &std::path::Path) -> H {
    let mut h = computer(dir);
    let t = h.state_mut();
    t.language_command("ui.language fr");
    t.theme_command("ui.theme light");
    t.long_lists_command("ui.longlists scroll");
    t.auto_collapse_command("ui.autocollapse off");
    let s = &mut t.shell.state;
    (s.join_in_line, s.join_in_line_mm, s.ask_cable, s.points_shown, s.grid, s.grid_lines) = (false, 12.5, false, true, false, true);
    (s.projects_folder, s.copies_folder, s.copies_kept) = (folder.display().to_string(), folder.display().to_string(), 14);
    t.agent.set_folders(Folders::Only(vec![folder.to_path_buf()]));
    t.agent.last_on = Mode::Write;
    h
}

fn press(h: &mut H, id: &str) {
    h.get(by_id(id)).scroll_to_me();
    h.run_steps(30);
    h.get(by_id(id)).click();
    h.run_steps(3);
}

fn type_path(h: &mut H, id: &str, path: &std::path::Path) {
    press(h, id);
    h.get(by_id(id)).type_text(&path.to_string_lossy());
    h.run_steps(2);
}

fn tick(group: Group) -> String {
    format!("{TICK}.{}", group.word())
}

fn ticked(h: &H, group: Group) -> bool {
    format!("{:?}", h.get(by_id(&tick(group))).accesskit_node().toggled()) == "Some(True)"
}

/// Saved and taken in by hand: Folders and Agent stay as they are until they are ticked, on both computers.
#[test]
fn settings_go_to_another_computer_by_a_file_with_folders_and_agent_only_when_ticked() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("mine.json");
    let mut h = changed(&tmp.path().join("one"), tmp.path());
    h.state_mut().language_command("ui.language en");
    h.state_mut().open_settings(Section::Folders);
    h.run_steps(4);
    assert_eq!(Group::ALL.map(|g| ticked(&h, g)), [true, true, false, false, true]);
    type_path(&mut h, SAVE_PATH, &file);
    press(&mut h, SAVE);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let parts: Vec<&String> = v.as_object().unwrap().keys().collect();
    assert_eq!(parts, ["drawing", "format", "keys", "look"], "what was not ticked is not in the file");
    // Again, with everything, and never over a file by a typed name.
    std::fs::remove_file(&file).unwrap();
    press(&mut h, &tick(Group::Folders));
    press(&mut h, &tick(Group::Agent));
    press(&mut h, SAVE);
    let all = std::fs::read_to_string(&file).unwrap();
    assert!(OwnSettings::from_text(&all).is_ok_and(|f| Group::ALL.iter().all(|g| f.has(*g))));
    std::fs::write(&file, format!("{all} ")).unwrap();
    press(&mut h, SAVE);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), format!("{all} "), "a file there is not replaced");

    let mut other = computer(&tmp.path().join("two"));
    let before = other.state().shell.state.clone();
    other.state_mut().open_settings(Section::Folders);
    other.run_steps(4);
    type_path(&mut other, OPEN_PATH, &file);
    press(&mut other, OPEN);
    assert_eq!(other.state().shell.state.grid, before.grid, "nothing is taken in yet");
    assert_eq!(Group::ALL.map(|g| ticked(&other, g)), [true, true, false, false, true]);
    press(&mut other, &tick(Group::Folders));
    press(&mut other, TAKE_IN);
    let s = &other.state().shell.state;
    assert_eq!((s.grid, s.join_in_line_mm, s.copies_kept), (false, 12.5, 14));
    assert_eq!(s.projects_folder, tmp.path().display().to_string());
    assert_eq!(other.state().agent.folders(), &Folders::OpenProject, "Agent was not ticked");
}

/// Each group comes back as it was, and taking in Agent never lets an agent connect.
#[test]
fn every_setting_comes_back_and_agent_access_stays_off() {
    let tmp = tempfile::tempdir().unwrap();
    let one = changed(&tmp.path().join("one"), tmp.path());
    let mut km = Keymap::default();
    let id = keymap::TABLE.iter().find(|e| e.rebindable).unwrap().id;
    km.set(id, vec![Chord::parse("Ctrl+Shift+Alt+F9").unwrap()]).unwrap();
    keymap::install(km.clone());
    let file = OwnSettings::from_text(&one.state().own_settings(ALL).to_text()).unwrap();
    keymap::install(Keymap::default());
    let mut two = computer(&tmp.path().join("two"));
    // The keys have no settings folder to be kept in here, which is said; all else is taken in.
    let _ = two.state_mut().take_in_settings(&file, ALL);
    assert_eq!(two.state().own_settings(ALL), file);
    assert_eq!(keymap::with(Keymap::clone), km);
    assert_eq!(two.state().agent.pref.mode, Mode::Off);
    assert_eq!(two.state().agent.last_on, Mode::Write);
    keymap::install(Keymap::default());
}

/// The file holds the settings named here and nothing else of this computer.
#[test]
fn the_file_holds_no_project_no_place_of_the_window_and_no_token() {
    let tmp = tempfile::tempdir().unwrap();
    let one = changed(&tmp.path().join("one"), tmp.path());
    let v: Value = serde_json::from_str(&one.state().own_settings(ALL).to_text()).unwrap();
    let names = |part: &str| v[part].as_object().unwrap().keys().cloned().collect::<Vec<_>>().join(" ");
    assert_eq!(v["format"], json!(FORMAT));
    assert_eq!(v.as_object().unwrap().len(), 6);
    assert_eq!(names("look"), "auto_collapse dark_theme language light_theme long_lists theme");
    assert_eq!(names("drawing"), "ask_cable grid grid_lines join_in_line join_in_line_mm points_shown tool_card");
    assert_eq!(names("folders"), "daily_copies days_kept link_3d new_projects");
    assert_eq!(names("agent"), "may only_folders port");
}

/// A file that cannot be used whole is refused in words, and changes nothing.
#[test]
fn a_damaged_or_newer_file_is_refused_whole() {
    let tmp = tempfile::tempdir().unwrap();
    let one = changed(&tmp.path().join("one"), tmp.path());
    let good = one.state().own_settings(ALL).to_text();
    let with = |pointer: &str, value: Value| {
        let mut v: Value = serde_json::from_str(&good).unwrap();
        *v.pointer_mut(pointer).unwrap() = value;
        v.to_string()
    };
    let mut unknown: Value = serde_json::from_str(&good).unwrap();
    unknown["look"]["sparkle"] = json!(true);
    for (what, text, says) in [
        ("cut off", good[..good.len() / 2].to_string(), "damaged"),
        ("not JSON", "hello".into(), "damaged"),
        ("a newer version", with("/format", json!("ecad-own-settings/2")), "newer"),
        ("another file", with("/format", json!("ecad-keys/1")), "not a file"),
        ("a field it does not know", unknown.to_string(), "damaged"),
        ("a theme it does not have", with("/look/theme", json!("sparkle")), "sparkle"),
        ("a language it does not have", with("/look/language", json!("xx")), "xx"),
        ("a distance out of range", with("/drawing/join_in_line_mm", json!(-1.0)), "join_in_line_mm"),
        ("no copies", with("/folders/days_kept", json!(0)), "days_kept"),
        ("a port it does not take", with("/agent/port", json!(80)), "80"),
        ("a kind it does not have", with("/agent/may", json!("anything")), "damaged"),
        ("a key that is none", with("/keys", json!({"nothing.at.all": ["Ctrl+Q"]})), "nothing.at.all"),
    ] {
        let why = OwnSettings::from_text(&text).expect_err(what).to_string();
        assert!(why.contains(says), "{what}: {why}");
    }
    // By hand: it says why, and there is nothing to take in.
    let file = tmp.path().join("damaged.json");
    std::fs::write(&file, &good[..good.len() / 2]).unwrap();
    let mut two = computer(&tmp.path().join("two"));
    let before = two.state().own_settings(ALL);
    two.state_mut().open_settings(Section::Folders);
    two.run_steps(4);
    type_path(&mut two, OPEN_PATH, &file);
    press(&mut two, OPEN);
    assert!(two.query(by_id(TAKE_IN)).is_none());
    assert_eq!(two.state().own_settings(ALL), before);
}

/// Folders that are not on this computer cannot be ticked, and are not taken in.
#[test]
fn folders_of_the_other_computer_are_not_taken_in() {
    let tmp = tempfile::tempdir().unwrap();
    let gone = tmp.path().join("gone");
    std::fs::create_dir(&gone).unwrap();
    let one = changed(&tmp.path().join("one"), &gone);
    let file = tmp.path().join("mine.json");
    std::fs::write(&file, one.state().own_settings(ALL).to_text()).unwrap();
    std::fs::remove_dir(&gone).unwrap();
    let mut two = computer(&tmp.path().join("two"));
    two.state_mut().open_settings(Section::Folders);
    two.run_steps(4);
    type_path(&mut two, OPEN_PATH, &file);
    press(&mut two, OPEN);
    for g in [Group::Folders, Group::Agent] {
        assert!(two.get(by_id(&tick(g))).accesskit_node().is_disabled(), "{g:?}");
    }
    let _ = two.state_mut().take_in_settings(&OwnSettings::from_text(&std::fs::read_to_string(&file).unwrap()).unwrap(), ALL);
    assert_eq!(two.state().shell.state.projects_folder, "");
    assert_eq!(two.state().agent.folders(), &Folders::OpenProject);
}

/// The card, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_settings_file() {
    if shots().is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut h = harness(Opts::new().size(1920.0, 1080.0).panels().deltas(Some(deltas.clone())));
    h.state_mut().agent.use_settings(Settings::at(tmp.path()));
    h.state_mut().agent.set_folders(Folders::Only(vec![std::path::PathBuf::from("/projects/that/are/gone")]));
    let file = tmp.path().join("my settings.json");
    std::fs::write(&file, h.state().own_settings(ALL).to_text()).unwrap();
    for theme in ["light", "dark"] {
        h.state_mut().theme_command(&format!("ui.theme {theme}"));
        h.state_mut().open_settings(Section::Folders);
        h.run_steps(5);
        save_shot(&h, &deltas, &format!("{theme}-own-file.png"));
        type_path(&mut h, OPEN_PATH, &file);
        press(&mut h, OPEN);
        save_shot(&h, &deltas, &format!("{theme}-own-file-taking-in.png"));
        press(&mut h, ecad_app::settings::carry::CANCEL);
    }
}
