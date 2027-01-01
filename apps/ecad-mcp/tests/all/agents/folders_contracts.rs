//! The folders the person lets an agent use hold for every file, whichever way round it is tried, together with the two folders the
//! server is started with; no command an agent has reaches the setting; and what an agent did is kept without what it drew.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use ecad_canvas::file_access::AutomationRoots;
use ecad_engine::agent::access::{self, Mode, Preference};
use ecad_engine::agent::folders::Folders;
use ecad_engine::agent::{lately, policy};
use ecad_engine::cables::views::{SETTINGS_ENV, Settings};
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::common::Client;

/// What a refusal names.
const SETTING: &str = "Settings ▸ Agent";

/// `mine` with a project in it, `other`, and the settings folder.
struct Place {
    tmp: tempfile::TempDir,
    settings: Settings,
}

impl Place {
    fn new() -> Place {
        let tmp = tempfile::Builder::new().prefix("ecad-folders-").tempdir().unwrap();
        for d in ["mine", "other", "settings"] {
            std::fs::create_dir(tmp.path().join(d)).unwrap();
        }
        let settings = Settings::at(tmp.path().join("settings"));
        Place { tmp, settings }
    }

    fn at(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.tmp.path().to_path_buf(), |p, part| p.join(part))
    }

    fn set(&self, folders: &[&str]) {
        access::store_folders(&self.settings, &Folders::Only(folders.iter().map(|f| self.at(f)).collect())).unwrap();
    }

    /// A client on a new project at `path`, started with everything here as its folders.
    fn client(&self, path: &str) -> Client {
        let mut mcp = EcadMcp::create(&self.at(path).to_string_lossy(), Options { write: true, ..Options::default() }).unwrap();
        mcp.set_roots(AutomationRoots::new(Some(self.tmp.path()), Some(self.tmp.path())).unwrap()).unwrap();
        mcp.use_settings(self.settings.clone()).unwrap();
        Client::new(mcp)
    }
}

fn print(path: &Path) -> Value {
    json!({"command": "printbook", "params": {"path": path.to_string_lossy()}})
}

fn wire(y: f64) -> Value {
    json!({"points": [[0.0, y], [60.0, y]]})
}

#[test]
fn a_file_outside_the_folders_is_refused_whichever_way_it_is_named() {
    let p = Place::new();
    p.set(&["mine"]);
    let mut c = p.client("mine/a.ecadproj");
    c.ok("execute", print(&p.at("mine/new/book.pdf")));
    assert!(p.at("mine/new/book.pdf").exists());
    let ways = vec![p.at("other/x.pdf"), p.at("mine").join("..").join("other").join("x.pdf"), p.at("mine2/x.pdf"), p.at("settings/x.pdf")];
    #[cfg(unix)]
    let ways = {
        std::os::unix::fs::symlink(p.at("other"), p.at("mine/link")).unwrap();
        std::fs::write(p.at("other/there.pdf"), b"theirs").unwrap();
        std::os::unix::fs::symlink(p.at("other/there.pdf"), p.at("mine/there.pdf")).unwrap();
        std::os::unix::fs::symlink(p.at("other/nowhere.pdf"), p.at("mine/nowhere.pdf")).unwrap();
        let links = vec![p.at("mine/link/x.pdf"), p.at("mine/there.pdf"), p.at("mine/nowhere.pdf"), p.at("mine/link").join("..").join("x.pdf")];
        [ways, links].concat()
    };
    for way in ways {
        let mut call = print(&way);
        call["params"]["replace"] = json!(true);
        let m = c.refused("execute", call);
        // A link to nothing says that instead: where it would lead is not looked for.
        let why = if way.ends_with("nowhere.pdf") { "a link that leads nowhere" } else { SETTING };
        assert!(m.contains(why) && m.ends_with("Nothing was written."), "{}: {m}", way.display());
    }
    // A relative name starts at the server's folder, which is in neither list.
    let m = c.refused("execute", print(Path::new("ecad-folders-relative.pdf")));
    assert!(m.contains("outside"), "{m}");
    let left: Vec<_> = std::fs::read_dir(p.at("other")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert!(left.iter().all(|n| n == "there.pdf"), "{left:?}");
    if cfg!(unix) {
        assert_eq!(std::fs::read(p.at("other/there.pdf")).unwrap(), b"theirs");
    }
}

/// Neither list widens the other, whichever is the narrower.
#[test]
fn the_folders_of_the_start_and_of_the_window_both_count() {
    let p = Place::new();
    p.set(&["mine", "other"]);
    let mut c = p.client("mine/a.ecadproj");
    c.s.set_roots(AutomationRoots::new(Some(&p.at("mine")), Some(&p.at("mine"))).unwrap()).unwrap();
    let m = c.refused("execute", print(&p.at("other/x.pdf")));
    assert!(m.contains("write root"), "set in the window, not at the start: {m}");
    c.s.set_roots(AutomationRoots::new(Some(p.tmp.path()), Some(p.tmp.path())).unwrap()).unwrap();
    p.set(&["mine"]);
    assert!(c.refused("execute", print(&p.at("other/x.pdf"))).contains(SETTING), "given at the start, not in the window");
    c.ok("execute", print(&p.at("mine/x.pdf")));
}

/// The project itself has to lie in them, at every call: a list made shorter while an agent works holds at once.
#[test]
fn a_project_outside_the_folders_is_neither_read_nor_changed() {
    let p = Place::new();
    let mut c = p.client("mine/a.ecadproj");
    c.exec("wire", wire(0.0));
    let before = c.log().len();
    for set in [&["other"][..], &[], &["gone"], &["mine/a.ecadproj"]] {
        p.set(set);
        for (tool, args) in [
            ("execute", json!({"command": "wire", "params": wire(5.0)})),
            ("execute", json!({"command": "wirelist", "params": {}})),
            ("ecad_project", json!({})),
            ("ecad_history", json!({})),
            ("inspect_drawing", json!({})),
            ("render", json!({})),
            ("save", json!({})),
        ] {
            let m = c.refused(tool, args);
            assert!(m.starts_with("Refused: ") && m.contains(SETTING), "{set:?} {tool}: {m}");
        }
    }
    assert_eq!(c.log().len(), before);
    p.set(&["mine"]);
    c.exec("wire", wire(5.0));
    // A setting nobody can read lets it use nothing.
    std::fs::write(p.at("settings").join(access::FILE_NAME), "{").unwrap();
    assert!(c.refused("ecad_project", json!({})).contains(SETTING));
}

#[cfg(unix)]
#[test]
fn a_project_reached_by_a_link_lies_where_the_link_leads() {
    let p = Place::new();
    drop(p.client("other/a.ecadproj"));
    std::os::unix::fs::symlink(p.at("other"), p.at("mine/link")).unwrap();
    p.set(&["mine"]);
    let (mut mcp, _) = EcadMcp::open(&p.at("mine/link/a.ecadproj").to_string_lossy(), Options { write: true, ..Options::default() }).unwrap();
    mcp.use_settings(p.settings.clone()).unwrap();
    assert!(Client::new(mcp).refused("ecad_project", json!({})).contains(SETTING));
}

/// No command an agent has takes the folders, and `agentaccess`, the person's own, has no field for them.
#[test]
fn an_agent_cannot_reach_the_setting() {
    let p = Place::new();
    p.set(&["mine"]);
    let mut c = p.client("mine/a.ecadproj");
    let kept = std::fs::read(p.at("settings").join(access::FILE_NAME)).unwrap();
    for params in [json!({}), json!({"mode": "write"}), json!({"folders": null}), json!({"folders": [p.at("other").to_string_lossy()]})] {
        let m = c.refused("execute", json!({"command": "agentaccess", "params": params}));
        assert_eq!(m, policy::AGENT_ACCESS);
    }
    assert!(ecad_canvas::find_command("agentaccess").is_some());
    let as_person = c.s.with_session(|s, _| s.execute("agentaccess", &json!({"folders": null})).map_err(|e| e.to_string())).unwrap();
    assert!(as_person.unwrap_err().contains("folders"), "it has no such field, for anyone");
    let tools = c.request("tools/list", json!({}));
    assert!(!tools.to_string().contains(access::FILE_NAME) && !tools.to_string().contains(lately::FILE_NAME));
    assert_eq!(std::fs::read(p.at("settings").join(access::FILE_NAME)).unwrap(), kept);
    // The mode set by the person leaves the folders, and nothing of ECAD's own settings is refused to ECAD.
    access::store(&p.settings, &Preference { mode: Mode::Write, port: 50000 }).unwrap();
    assert_eq!(access::load(&p.settings).folders, Folders::Only(vec![p.at("mine")]));
}

#[test]
fn what_an_agent_did_is_kept_without_what_it_drew() {
    let p = Place::new();
    let mut c = p.client("mine/pump.ecadproj");
    c.ok("ecad_project", json!({}));
    assert_eq!(lately::load(&p.settings)[0].changes, 0, "it only read");
    c.exec("text", json!({"at": [0, 0], "text": "SECRET WORDS", "height": 5}));
    c.exec("wire", wire(0.0));
    c.s.bye();
    let list = lately::load(&p.settings);
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!((list[0].agent.as_str(), list[0].project.as_str(), list[0].changes), (crate::common::AGENT, "pump", 2));
    let text = std::fs::read_to_string(p.at("settings").join(lately::FILE_NAME)).unwrap();
    let row: Value = serde_json::from_str::<Value>(&text).unwrap()["visits"][0].clone();
    let keys: Vec<&String> = row.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["agent", "began_ms", "changes", "last_ms", "project"], "no token, no path, no text");
    assert!(!text.contains("SECRET") && !text.contains(&*p.tmp.path().to_string_lossy()));
}

/// The program itself reads the person's setting, and does not start on a project outside it.
#[test]
fn the_program_does_not_start_on_a_project_outside_the_folders() {
    let p = Place::new();
    drop(p.client("other/a.ecadproj"));
    p.set(&["mine"]);
    let root = p.tmp.path().to_string_lossy().into_owned();
    let out = Command::new(env!("CARGO_BIN_EXE_ecad-mcp"))
        .args(["--automation-read-root", &root, "--automation-write-root", &root, &p.at("other/a.ecadproj").to_string_lossy()])
        .env(SETTINGS_ENV, p.at("settings"))
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{said}");
    assert!(said.contains(SETTING), "{said}");
}
