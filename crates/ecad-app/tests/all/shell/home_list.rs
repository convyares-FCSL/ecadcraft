//! Home's list: what it keeps of the projects worked on here, their pictures, a file that is not there, work a stopped
//! session kept, and the samples. Each runs in a process of its own: it has a settings folder and a clock of its own, and
//! the first host a process installs stays.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::canvas::mouse::{Deltas, harness_with};
use crate::common::{ById, click_key as press};
use ecad_app::settings::Section;
use ecad_app::shell::app::App;
use ecad_app::shell::home::{self, View};
use ecad_app::shell::host::Host;
use ecad_app::shell::state::Recent;
use ecad_engine::cables::views::Settings;
use ecad_file::binding::Binding;
use ecad_store::dev::drive::{Drive, Held};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

type H = Harness<'static, App>;

const LONG: Duration = Duration::from_secs(60);
const HOUR: u64 = 3_600_000;
/// The computer's clock.
static NOW: AtomicU64 = AtomicU64::new(1_900_000_000_000);

fn now() -> u64 {
    NOW.load(Ordering::Relaxed)
}

fn keep(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(path, bytes)
}

/// Run the ignored test `name` of this module in a process of its own.
fn in_child(name: &str) {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", &format!("shell::home_list::{name}"), "--ignored", "--nocapture", "--test-threads=1"])
        .output()
        .unwrap();
    let text = format!("{}\n{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success() && text.contains("1 passed"), "child failed:\n{text}");
}

/// The person's folder, ECAD's settings folder beside it and an app with no project open; `None` unless run as a child.
fn start(tag: &str) -> Option<(tempfile::TempDir, H)> {
    std::env::var_os("ECAD_TEST_CHILD")?;
    let dir = tempfile::Builder::new().prefix(tag).tempdir().unwrap();
    let mine = dir.path().join("mine");
    std::fs::create_dir_all(&mine).unwrap();
    ecad_app::shell::host::install(Host {
        now_ms: now,
        settings: Settings::at(dir.path().join("settings")),
        default_folder: mine.display().to_string(),
        keep_private: keep,
        ..Host::default()
    });
    let h = app();
    Some((dir, h))
}

fn app() -> H {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(4);
    h
}

/// The demo project as `<name>.ecadproj` in the person's folder.
fn project(dir: &tempfile::TempDir, name: &str) -> PathBuf {
    let path = dir.path().join("mine").join(format!("{name}.ecadproj"));
    let made = dir.path().join(format!("made {name}"));
    std::fs::create_dir_all(&made).unwrap();
    std::fs::rename(crate::checks::ui::demo_file(&made), &path).unwrap();
    path
}

fn open(h: &mut H, path: &Path) {
    h.state_mut().open_project_in_background(&path.display().to_string());
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
}

fn close(h: &mut H) {
    h.state_mut().close_project();
    h.run_steps(4);
    assert!(!h.state().project_open());
}

/// Home as it is once its pictures are read and its files were looked at.
fn settled(h: &mut H) {
    h.run_steps(3);
    let ctx = h.ctx.clone();
    assert!(h.state_mut().settle_recents(&ctx, LONG));
    h.run_steps(3);
}

fn entry(h: &H, path: &Path) -> Recent {
    let path = path.display().to_string();
    h.state().shell.views.recent.iter().find(|r| r.path == path).unwrap_or_else(|| panic!("{path} is on the list")).clone()
}

fn pictures(dir: &tempfile::TempDir) -> Vec<Vec<u8>> {
    let all = std::fs::read_dir(dir.path().join("settings").join("pictures"));
    all.map_or_else(|_| Vec::new(), |d| d.map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect())
}

fn row(h: &H, path: &Path) -> String {
    h.get_by_id(&format!("{}{}", home::ROW, path.display())).accesskit_node().label().unwrap_or_default()
}

/// What each row of Recover says.
fn to_recover(h: &H) -> Vec<String> {
    let row = |i: usize| h.query_by_id(&format!("{}{i}", home::RECOVER_ROW)).and_then(|n| n.accesskit_node().label());
    (0..20).map_while(row).collect()
}

fn pick(h: &mut H, path: &Path) {
    press(h, &format!("{}{}", home::ROW, path.display()));
}

fn doc(h: &mut H) -> ecad_model::Document {
    crate::canvas::mouse::doc(h)
}

fn wire(h: &mut H, y: f64) -> Result<serde_json::Value, String> {
    let made = h.state_mut().cad.run("wire", json!({"points": [[0, y], [40, y]], "join": false})).map_err(|e| e.to_string());
    h.run_steps(2);
    made
}

#[test]
fn the_list_says_when_a_project_was_worked_on_and_shows_the_page_it_was_left_on() {
    in_child("child_the_list_follows_the_work");
}

#[test]
#[ignore = "run by the_list_says_when_a_project_was_worked_on_and_shows_the_page_it_was_left_on in a child process"]
fn child_the_list_follows_the_work() {
    let Some((dir, mut h)) = start("ecad-home-list") else { return };
    let path = project(&dir, "Panel A");
    let first = now();
    open(&mut h, &path);
    let e = entry(&h, &path);
    assert_eq!((e.name.as_str(), e.worked_ms, e.star), ("Panel A", first, false));
    let id = h.state_mut().project().unwrap().clone().read(&mut h.state_mut().cad.session, |p, _| p.id.hex()).unwrap();
    assert_eq!(e.project, id);

    // Another page is shown; that is no work on it.
    NOW.fetch_add(HOUR, Ordering::Relaxed);
    let page = h.state().panel.rows()[2].clone();
    h.state_mut().show_page(page.id).unwrap();
    // Closed in the same moment.
    close(&mut h);
    let e = entry(&h, &path);
    assert_eq!((e.worked_ms, e.page.as_str()), (first, format!("{} {}", page.number, page.title).as_str()));
    settled(&mut h);
    let left_on = pictures(&dir);
    assert_eq!(left_on.len(), 1, "one picture for one project");
    assert!(h.query_by_label_contains(&format!("Page {}", e.page)).is_some(), "the card names the page");
    // Home over nothing: no project was opened to draw it.
    assert!(!h.state().project_open());

    // It opens on the page it was left on, and a change is work on it.
    open(&mut h, &path);
    assert_eq!(h.state().panel.active, Some(page.id));
    wire(&mut h, 200.0).unwrap();
    let worked = now();
    assert_eq!(entry(&h, &path).worked_ms, worked);
    close(&mut h);
    settled(&mut h);
    let changed = pictures(&dir);
    assert!(changed.len() == 1 && changed != left_on, "its picture is of the page as it was left");
    assert!(row(&h, &path).contains("Today"), "{}", row(&h, &path));

    // At its checks.
    press(&mut h, home::AT_CHECKS);
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
    assert_eq!(h.state().shell.state.tab(), ecad_app::shell::Tab::Checks);
    close(&mut h);
    settled(&mut h);

    // Off the list: its picture goes, its file is as it was.
    let before = std::fs::read(&path).unwrap();
    press(&mut h, home::TAKE_OFF);
    settled(&mut h);
    assert!(h.state().shell.views.recent.is_empty() && pictures(&dir).is_empty());
    assert!(std::fs::read(&path).unwrap() == before);
}

#[test]
fn a_file_that_is_not_there_is_found_again_only_when_it_is_the_same_project() {
    in_child("child_a_file_that_is_gone");
}

#[test]
#[ignore = "run by a_file_that_is_not_there_is_found_again_only_when_it_is_the_same_project in a child process"]
fn child_a_file_that_is_gone() {
    let Some((dir, mut h)) = start("ecad-home-gone") else { return };
    let (a, b) = (project(&dir, "Panel A"), dir.path().join("mine").join("Panel B.ecadproj"));
    // B is a project of its own.
    h.state_mut().new_project().unwrap();
    h.state_mut().save_as(&b.display().to_string()).unwrap();
    h.run_steps(4);
    close(&mut h);
    open(&mut h, &a);
    let p = h.state().project().unwrap().clone();
    p.settle_daily_copy(&mut h.state_mut().cad.session, LONG).unwrap();
    close(&mut h);
    press(&mut h, &format!("{}{}", home::STAR, a.display()));
    settled(&mut h);
    assert_eq!(pictures(&dir).len(), 2);
    let moved = dir.path().join("mine").join("Moved.ecadproj");
    std::fs::rename(&a, &moved).unwrap();
    // Home is shown again: its files are looked at again.
    open(&mut h, &b);
    close(&mut h);
    settled(&mut h);
    assert!(row(&h, &a).ends_with("File not found"), "{}", row(&h, &a));
    pick(&mut h, &a);
    assert!(h.query_by_id(home::OPEN_PROJECT).is_none(), "there is nothing to open");
    h.get_by_id(home::FIND_FILE);

    let list = h.state().shell.views.recent.clone();
    h.state_mut().find_at(&a.display().to_string(), &b.display().to_string());
    settled(&mut h);
    let said = h.state().notice().unwrap_or_default().to_string();
    assert!(said.contains("Panel B holds another project, not Panel A"), "{said}");
    assert_eq!(h.state().shell.views.recent, list);
    h.state_mut().dismiss_notice();

    h.state_mut().find_at(&a.display().to_string(), &moved.display().to_string());
    settled(&mut h);
    assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
    let e = entry(&h, &moved);
    assert!(e.star && e.name == "Moved" && h.state().shell.views.recent.len() == 2);
    assert_eq!(pictures(&dir).len(), 2, "its picture went with it");
    h.get_by_id(home::OPEN_PROJECT);

    // Gone for good: its daily copies are offered.
    std::fs::remove_file(&moved).unwrap();
    h.state_mut().shell.views.recent.iter_mut().filter(|r| r.name == "Moved").for_each(|r| r.path = a.display().to_string());
    open(&mut h, &b);
    close(&mut h);
    settled(&mut h);
    pick(&mut h, &a);
    press(&mut h, home::DAILY_COPY);
    assert!(h.query_all_by_label("Panel A.ecadproj cannot be read").next().is_some());
}

#[test]
fn work_a_stopped_session_kept_is_said_on_home_and_put_back() {
    in_child("child_work_is_put_back");
}

#[test]
#[ignore = "run by work_a_stopped_session_kept_is_said_on_home_and_put_back in a child process"]
fn child_work_is_put_back() {
    let Some((dir, mut h)) = start("ecad-home-crash") else { return };
    let path = project(&dir, "Panel A");
    open(&mut h, &path);
    // All in the file, then one more change, and the program ends there.
    h.state_mut().write_rest().unwrap();
    wire(&mut h, 200.0).unwrap();
    let live = doc(&mut h);
    let views = h.state().shell.views.to_stored();
    drop(h);

    let mut h = app();
    h.state_mut().shell.load(None, Some(&views));
    settled(&mut h);
    assert!(row(&h, &path).ends_with("Work to put back"), "{}", row(&h, &path));
    let said = h.get_by_id(home::RECOVER_BANNER).accesskit_node().value().unwrap_or_default();
    assert!(said.contains("1 project") && !said.contains("lost"), "{said}");
    press(&mut h, home::RECOVER_GO);
    settled(&mut h);
    let one = to_recover(&h);
    assert!(one.len() == 1 && one[0].starts_with("Panel A, ") && one[0].ends_with("Not all in its file"), "{one:?}");
    assert!(h.query_by_id(home::RECOVER_DISCARD).is_none(), "it has a file: there is nothing to discard");
    press(&mut h, home::RECOVER_DO);
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
    assert_eq!(doc(&mut h), live);
    close(&mut h);
    settled(&mut h);
    assert!(h.query_by_id(home::RECOVER_BANNER).is_none(), "it is in the file");
    assert_eq!(h.state().shell.home.view, View::Recent, "with nothing to recover, that page is not there");
}

/// The demo with a project number, a customer and one revision issued, closed.
fn issued(h: &mut H, path: &Path) {
    open(h, path);
    h.state_mut().cad.run("projectprops", json!({"project_number": "P-1042", "customer": "Example Ltd"})).unwrap();
    h.state_mut().cad.run("revision", json!({"description": "First issue", "drawn": "AB"})).unwrap();
    h.state_mut().cad.run("issuerevision", json!({"provisional": "issue"})).unwrap();
    h.run_steps(3);
    close(h);
}

/// Open the menu of the row of `path`, as a right-click does, and choose `item`.
fn choose(h: &mut H, path: &Path, item: &str) {
    h.get_by_id(&format!("{}{}", home::ROW, path.display())).click_secondary();
    h.run_steps(3);
    press(h, &format!("{}{item}", home::MENU));
}

#[test]
fn a_project_on_home_says_its_number_its_customer_and_its_latest_revision() {
    in_child("child_what_a_row_says");
}

#[test]
#[ignore = "run by a_project_on_home_says_its_number_its_customer_and_its_latest_revision in a child process"]
fn child_what_a_row_says() {
    let Some((dir, mut h)) = start("ecad-home-says") else { return };
    let (a, b) = (project(&dir, "Panel A"), project(&dir, "Panel B"));
    issued(&mut h, &a);
    open(&mut h, &b);
    close(&mut h);
    let rev = entry(&h, &a).revision.expect("it was open here");
    assert!(!rev.is_empty());
    // The files are away: what Home says comes from the list alone.
    for p in [&a, &b] {
        std::fs::remove_file(p).unwrap();
    }
    let views = h.state().shell.views.to_stored();
    drop(h);
    let mut h = app();
    h.state_mut().shell.load(None, Some(&views));
    settled(&mut h);
    let said = row(&h, &a);
    for word in ["P-1042", "Example Ltd", &format!("Rev {rev}")] {
        assert!(said.contains(word), "{word}: {said}");
    }
    assert!(row(&h, &b).contains("no revision"), "{}", row(&h, &b));
    h.state_mut().shell.home.search = "p-1042".into();
    h.run_steps(3);
    assert!(h.query_by_id(&format!("{}{}", home::ROW, a.display())).is_some(), "found by its number");
    assert!(h.query_by_id(&format!("{}{}", home::ROW, b.display())).is_none());
}

#[test]
fn a_project_is_renamed_on_home_and_its_properties_open_from_there() {
    in_child("child_rename_and_properties");
}

#[test]
#[ignore = "run by a_project_is_renamed_on_home_and_its_properties_open_from_there in a child process"]
fn child_rename_and_properties() {
    let Some((dir, mut h)) = start("ecad-home-rename") else { return };
    let (a, b) = (project(&dir, "Panel A"), project(&dir, "Panel B"));
    let c = dir.path().join("mine").join("Pump 1.2.ecadproj");
    for p in [&a, &b] {
        open(&mut h, p);
        close(&mut h);
    }
    press(&mut h, &format!("{}{}", home::STAR, a.display()));
    settled(&mut h);
    let rename = |h: &mut H, to: &str| {
        let field = h.get_by_id(home::RENAME_NAME);
        field.focus();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.run_steps(2);
        h.get_by_id(home::RENAME_NAME).type_text(to);
        h.run_steps(2);
        press(h, home::RENAME_DO);
    };
    // A name that is taken is refused where it was typed, and nothing changes.
    let before = std::fs::read(&b).unwrap();
    choose(&mut h, &a, home::RENAME);
    rename(&mut h, "Panel B");
    assert!(h.query_by_label_contains("already has a project called Panel B").is_some());
    assert!(a.is_file() && std::fs::read(&b).unwrap() == before);
    // Another one goes with the file, its star and its picture.
    rename(&mut h, "Pump 1.2");
    settled(&mut h);
    assert!(c.is_file() && !a.exists());
    let e = entry(&h, &c);
    assert!(e.star && e.name == "Pump 1.2" && h.state().shell.views.recent.len() == 2, "{e:?}");
    assert_eq!(pictures(&dir).len(), 2);

    // The open one is closed for it, with all its work, and opens again.
    open(&mut h, &c);
    wire(&mut h, 200.0).unwrap();
    let was = doc(&mut h);
    h.state_mut().set_home(true);
    h.run_steps(3);
    press(&mut h, home::RENAME);
    rename(&mut h, "Panel A");
    let end = std::time::Instant::now() + LONG;
    while !(h.state().project_open() && a.is_file()) {
        assert!(std::time::Instant::now() < end, "{:?}", h.state().notice());
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(4);
    assert!(!c.exists() && doc(&mut h) == was);
    assert_eq!(h.state_mut().status().unwrap().name, "Panel A");
    close(&mut h);
    settled(&mut h);
    assert_eq!(h.state().shell.views.recent.len(), 2);

    choose(&mut h, &b, home::PROPERTIES);
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
    assert_eq!(h.state_mut().status().unwrap().name, "Panel B");
    assert!(h.state().shell.settings_open && h.state().settings.section == Section::Project);
}

#[test]
fn tidying_the_list_takes_off_the_projects_whose_files_are_gone_and_no_others() {
    in_child("child_tidy");
}

#[test]
#[ignore = "run by tidying_the_list_takes_off_the_projects_whose_files_are_gone_and_no_others in a child process"]
fn child_tidy() {
    use ecad_app::shell::sure;
    let Some((dir, mut h)) = start("ecad-home-tidy") else { return };
    let (a, b) = (project(&dir, "Panel A"), project(&dir, "Panel B"));
    for p in [&a, &b] {
        open(&mut h, p);
        close(&mut h);
    }
    settled(&mut h);
    press(&mut h, home::TIDY);
    settled(&mut h);
    assert!(h.state().notice().unwrap_or_default().contains("stays as it is"), "nothing is gone");
    h.state_mut().dismiss_notice();
    h.run_steps(2);

    std::fs::remove_file(&a).unwrap();
    press(&mut h, home::TIDY);
    settled(&mut h);
    assert!(h.query_by_label_contains("goes off the list, since its file is not there: Panel A").is_some());
    press(&mut h, sure::NO);
    assert_eq!(h.state().shell.views.recent.len(), 2);
    press(&mut h, home::TIDY);
    settled(&mut h);
    press(&mut h, sure::YES);
    settled(&mut h);
    let left: Vec<PathBuf> = h.state().shell.views.recent.iter().map(|r| r.path.clone().into()).collect();
    assert!(left.len() == 1 && left[0] == b, "{left:?}");
    assert!(b.is_file() && pictures(&dir).len() == 1);
}

/// A folder of samples with the demo project in it.
fn samples(dir: &tempfile::TempDir) -> (PathBuf, PathBuf) {
    let folder = dir.path().join("samples");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("starter.ecadproj");
    std::fs::rename(project(dir, "Starter"), &path).unwrap();
    let list = json!({"format": "ecad-samples/1", "samples": [{"file": "starter.ecadproj", "name": "Motor starter", "about": "One motor."}]});
    std::fs::write(folder.join("samples.json"), list.to_string()).unwrap();
    (folder, path)
}

fn names(folder: &Path) -> Vec<String> {
    let mut all: Vec<String> = std::fs::read_dir(folder).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    all.sort();
    all
}

#[test]
fn a_sample_is_looked_round_in_unchanged_and_each_project_made_from_it_is_its_own() {
    in_child("child_samples");
}

#[test]
#[ignore = "run by a_sample_is_looked_round_in_unchanged_and_each_project_made_from_it_is_its_own in a child process"]
fn child_samples() {
    let Some((dir, mut h)) = start("ecad-home-samples") else { return };
    h.state_mut().shell.home.view = View::Samples;
    h.run_steps(3);
    assert!(h.query_by_label_contains("There are no samples").is_some());
    let (folder, path) = samples(&dir);
    let (before, beside) = (std::fs::read(&path).unwrap(), names(&folder));
    h.state_mut().files.samples = Some(folder.clone());
    h.state_mut().shell.home.view = View::Recent;
    h.state_mut().new_project().unwrap();
    h.run_steps(3);
    close(&mut h);
    h.state_mut().shell.home.view = View::Samples;
    h.run_steps(3);

    press(&mut h, &format!("{}Motor starter", home::LOOK_ROUND));
    h.state_mut().wait_opened(LONG);
    h.run_steps(4);
    assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
    let sample = doc(&mut h);
    assert!(wire(&mut h, 200.0).unwrap_err().contains("This is a sample"));
    h.state_mut().step_page(true);
    h.run_steps(3);
    h.state_mut().open_settings(Section::Folders);
    h.run_steps(3);
    h.state_mut().shell.settings_open = false;
    h.run_steps(3);
    assert_eq!(doc(&mut h), sample);
    assert!(h.query_by_label_contains("Sample, read-only").is_some(), "the window says so");
    assert!(h.state().shell.views.recent.is_empty(), "it is not on the list");
    assert_eq!(names(&folder), beside, "nothing beside it while it is open");

    // From here a project of one's own is made: two of them, then a third from the Samples view.
    let mut ids = vec![id(&mut h)];
    for n in 0..2 {
        if n == 0 {
            h.query_all_by_label("Use this sample").next().expect("offered while it is open").click();
            h.run_steps(3);
        } else {
            close(&mut h);
            h.state_mut().shell.home.view = View::Samples;
            h.run_steps(3);
            press(&mut h, &format!("{}Motor starter", home::USE_SAMPLE));
        }
        let draft = h.state().shell.home.new.clone().expect("it asks for a name and a folder");
        assert_eq!(draft.name, "Motor starter");
        assert!(h.query_by_id(home::NEW_STANDARD).is_none(), "the sample has its standard with it");
        h.state_mut().create_new_project();
        h.run_steps(4);
        assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
        let made = doc(&mut h);
        assert_eq!((made.items(), made.wires()), (sample.items(), sample.wires()));
        wire(&mut h, 200.0).unwrap();
        ids.push(id(&mut h));
    }
    let different: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(different.len(), 3, "{ids:?}");
    close(&mut h);
    let mine = names(&dir.path().join("mine"));
    assert_eq!(mine, ["Motor starter 2.ecadproj", "Motor starter.ecadproj"]);
    assert_eq!(h.state().shell.views.recent.len(), 2);
    assert_eq!(names(&folder), beside);
    assert!(std::fs::read(&path).unwrap() == before, "byte for byte");
}

/// The steps of `docs/user/projects.md`, "Use as template": from Home, from the File menu, and what New project says and asks.
#[test]
fn a_project_is_used_as_template_from_home_and_from_the_file_menu() {
    in_child("child_use_as_template");
}

#[test]
#[ignore = "run by a_project_is_used_as_template_from_home_and_from_the_file_menu in a child process"]
fn child_use_as_template() {
    let Some((dir, mut h)) = start("ecad-home-template") else { return };
    let path = project(&dir, "Old job");
    open(&mut h, &path);
    let details = json!({"title": "Old title", "project_number": "P-1", "customer": "Old customer", "company": "Our company"});
    h.state_mut().cad.run("projectprops", details).unwrap();
    let (old, old_id) = (doc(&mut h), id(&mut h));
    close(&mut h);
    settled(&mut h);
    let before = std::fs::read(&path).unwrap();

    // On its card, and in the menu of its row: New project asks, with nothing of the old job in it.
    let nothing = home::NewFacts::default();
    press(&mut h, home::TEMPLATE);
    let draft = h.state().shell.home.new.clone().unwrap();
    assert_eq!((draft.name.as_str(), &draft.start, &draft.facts), ("", &home::StartFrom::Template(path.display().to_string()), &nothing));
    h.state_mut().shell.home.new = None;
    h.run_steps(2);
    choose(&mut h, &path, home::TEMPLATE);
    assert!(h.query_by_label_contains("Kept: pages").is_some() && h.query_by_label_contains("Starts empty: title").is_some());
    assert!(h.query_by_id(home::NEW_STANDARD).is_none(), "the template has its standard with it");
    press(&mut h, "Create");
    assert!(h.state().shell.home.new.is_some() && !h.state().project_open(), "it has no name yet");
    let d = h.state_mut().shell.home.new.as_mut().unwrap();
    d.name = "New job".into();
    d.facts.customer = "New customer".into();
    h.run_steps(3);
    press(&mut h, "Create");
    h.run_steps(4);
    assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
    let made = doc(&mut h);
    let info = &made.project().info;
    assert_eq!((info.title.is_none(), info.project_number.is_none()), (true, true));
    assert_eq!((info.customer.as_deref(), info.company.as_deref()), (Some("New customer"), Some("Our company")));
    assert_eq!((made.devices(), made.wires(), made.page_order()), (old.devices(), old.wires(), old.page_order()));
    assert_ne!(id(&mut h), old_id);
    assert!(std::fs::read(&path).unwrap() == before, "the old project is only read");

    // From the project open, whose last change is not in its file yet.
    wire(&mut h, 200.0).unwrap();
    let last = doc(&mut h);
    press(&mut h, ecad_app::shell::title_bar::FILE_MENU);
    press(&mut h, "Use as template");
    let mine = dir.path().join("mine");
    assert_eq!(h.state().shell.home.new.as_ref().unwrap().start, home::StartFrom::Template(mine.join("New job.ecadproj").display().to_string()));
    h.state_mut().shell.home.new.as_mut().unwrap().name = "Third job".into();
    let open_id = id(&mut h);
    h.state_mut().create_new_project();
    until_another_is_open(&mut h, &open_id);
    assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
    assert_eq!(doc(&mut h).wires(), last.wires());
    assert!(doc(&mut h).project().info.customer.is_none());
    close(&mut h);
    assert_eq!(names(&mine), ["New job.ecadproj", "Old job.ecadproj", "Third job.ecadproj"]);
}

/// The background pool with every thread taken until this is dropped: what is asked of it waits.
struct Busy(Vec<std::sync::mpsc::Sender<()>>, ecad_engine::background::Jobs<()>);

impl Busy {
    fn all() -> Self {
        let mut held = Self(Vec::new(), ecad_engine::background::Jobs::default());
        let (begun, begins) = std::sync::mpsc::channel();
        let threads = std::thread::available_parallelism().map_or(1, std::num::NonZero::get).saturating_sub(1).max(1);
        for head in 0..threads as u64 {
            let (go, wait) = std::sync::mpsc::channel::<()>();
            let begun = begun.clone();
            held.0.push(go);
            held.1.spawn(ecad_engine::background::At { project: ecad_model::ProjectId(0), head }, move || {
                let _ = begun.send(());
                let _ = wait.recv();
            });
        }
        (0..threads).for_each(|_| begins.recv_timeout(LONG).unwrap());
        held
    }
}

/// `docs/user/projects.md`, "Use as template": of the project that is open, whose last change is still being written. That project stays
/// the open one, under its own name and in its own file, until all of it is written; only then the new one is made, from all of it.
#[test]
fn a_template_that_is_still_being_written_is_waited_for() {
    in_child("child_template_still_being_written");
}

#[test]
#[ignore = "run by a_template_that_is_still_being_written_is_waited_for in a child process"]
fn child_template_still_being_written() {
    let Some((dir, mut h)) = start("ecad-home-held") else { return };
    let mine = dir.path().join("mine");
    let drive = Drive::at(&mine);
    let in_file = |path: &Path| {
        let file = Binding::open_read_only(&path.display().to_string(), 1, "test").unwrap();
        (file.project.hex(), file.ledger.document().project().info.customer.clone(), file.ledger.document().routes().len())
    };
    for (inline, name) in [(true, "Waited for"), (false, "Beside the window")] {
        h.state_mut().builds_inline = inline;
        let path = project(&dir, &format!("Old for {name}"));
        let new = mine.join(format!("{name}.ecadproj"));
        open(&mut h, &path);
        h.state_mut().cad.run("projectprops", json!({"customer": "Old customer"})).unwrap();
        h.state_mut().write_rest().unwrap();
        let old_id = id(&mut h);

        let hold = drive.hold(Held::DatabaseFlushes);
        wire(&mut h, 200.0).unwrap();
        press(&mut h, ecad_app::shell::title_bar::FILE_MENU);
        press(&mut h, "Use as template");
        h.state_mut().shell.home.new.as_mut().unwrap().name = name.into();
        h.state_mut().create_new_project();
        h.run_steps(20);
        // However many frames pass, what is open is the old project, with its customer.
        assert_eq!(id(&mut h), old_id, "{name}");
        assert_eq!(h.state_mut().status().unwrap().file.path.map(PathBuf::from), Some(path.clone()));
        assert_eq!(doc(&mut h).project().info.customer.as_deref(), Some("Old customer"));
        assert!(!new.exists() && h.state().notice().is_none(), "{:?}", h.state().notice());
        // Drawn while it waits.
        wire(&mut h, 210.0).unwrap();
        let last = doc(&mut h);
        drop(hold);

        let made = until_another_is_open(&mut h, &old_id);
        assert_eq!((made.project().info.customer.as_ref(), made.wires()), (None, last.wires()), "{name}");
        let new_id = id(&mut h);
        h.state_mut().write_rest().unwrap();
        assert_eq!(h.state_mut().status().unwrap().file.path.map(PathBuf::from), Some(new.clone()));
        close(&mut h);
        assert_eq!(in_file(&new), (new_id, None, last.routes().len()), "{name}");
        assert_eq!(
            in_file(&path),
            (old_id, Some(ecad_model::naming::text::Text::<200>::new("Old customer").unwrap()), last.routes().len()),
            "{name}"
        );
        let says = |path: &Path| std::fs::read(path).unwrap().windows(12).any(|w| w == b"Old customer");
        assert_eq!((says(&path), says(&new)), (true, false), "{name}: nothing of the customer is left in the new file");
    }
}

/// The project open once it is another than `id`: the one before closes first, which waits for its file.
fn until_another_is_open(h: &mut H, old: &str) -> ecad_model::Document {
    let end = std::time::Instant::now() + LONG;
    while !h.state().project_open() || id(h) == old {
        assert!(std::time::Instant::now() < end && h.state().notice().is_none(), "{:?}", h.state().notice());
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(4);
    doc(h)
}

/// `docs/user/projects.md`, "Use as template": a project is made beside the window, which says what it does and lets you stop it; stopped
/// or not made, what was typed in New project is still there.
#[test]
fn a_project_is_made_from_a_template_beside_the_window() {
    in_child("child_made_beside_the_window");
}

#[test]
#[ignore = "run by a_project_is_made_from_a_template_beside_the_window in a child process"]
fn child_made_beside_the_window() {
    use ecad_app::shell::making;
    let Some((dir, h)) = start("ecad-home-making") else { return };
    drop(h);
    let (mut h, deltas) = window(1920.0, 1080.0);
    h.state_mut().builds_inline = false;
    let old = project(&dir, "Old job");
    let bad = dir.path().join("mine").join("Bad job.ecadproj");
    std::fs::write(&bad, b"not a project").unwrap();
    let mine = dir.path().join("mine");
    let ask = |h: &mut H, from: &Path| {
        h.state_mut().ask_new_project();
        let d = h.state_mut().shell.home.new.as_mut().unwrap();
        d.name = "New job".into();
        d.start = home::StartFrom::Template(from.display().to_string());
        d.facts.customer = "New customer".into();
        h.run_steps(3);
    };
    let still_there = |h: &H| {
        let d = h.state().shell.home.new.as_ref().expect("New project is open again");
        assert_eq!((d.name.as_str(), d.facts.customer.as_str()), ("New job", "New customer"));
        assert!(!h.state().project_open());
    };

    // Stopped: nothing comes of it, also once the other project was read.
    ask(&mut h, &old);
    let held = Busy::all();
    press(&mut h, "Create");
    h.run_steps(3);
    assert!(h.query_all_by_label_contains("1 of 3: reading Old job").count() > 0 && !h.state().project_open());
    take(&mut h, &deltas, "making");
    press(&mut h, making::CANCEL);
    still_there(&h);
    drop(held);
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(4);
    still_there(&h);
    assert_eq!(names(&mine), ["Bad job.ecadproj", "Old job.ecadproj"]);

    // Asked again as it stands, it is made, and its file after it.
    press(&mut h, "Create");
    let end = std::time::Instant::now() + LONG;
    while !(h.state().project_open() && mine.join("New job.ecadproj").exists() && h.query_by_id("ecad.saving.cancel").is_none()) {
        assert!(std::time::Instant::now() < end && h.state().notice().is_none(), "{:?}", h.state().notice());
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    let made = doc(&mut h);
    assert_eq!(made.project().info.customer.as_deref(), Some("New customer"));
    assert!(made.devices().len() > 3 && h.state().shell.home.new.is_none());
    h.state_mut().write_rest().unwrap();
    assert_eq!(h.state_mut().status().unwrap().file.path.map(PathBuf::from), Some(mine.join("New job.ecadproj")));
    close(&mut h);

    // One that cannot be read, beside the window and waited for.
    for inline in [false, true] {
        h.state_mut().builds_inline = inline;
        ask(&mut h, &bad);
        press(&mut h, "Create");
        let end = std::time::Instant::now() + LONG;
        while h.state().notice().is_none() {
            assert!(std::time::Instant::now() < end && !h.state().project_open());
            std::thread::sleep(Duration::from_millis(5));
            h.run_steps(1);
        }
        h.run_steps(2);
        still_there(&h);
        if !inline {
            take(&mut h, &deltas, "not-made");
        }
        press(&mut h, "OK");
        still_there(&h);
        h.state_mut().shell.home.new = None;
        h.run_steps(2);
    }
    assert_eq!(names(&mine), ["Bad job.ecadproj", "New job.ecadproj", "Old job.ecadproj"]);
}

/// New project offers an empty project, each sample and a project of one's own; Create waits until that one is chosen.
#[test]
fn new_project_offers_what_to_start_from() {
    in_child("child_what_to_start_from");
}

#[test]
#[ignore = "run by new_project_offers_what_to_start_from in a child process"]
fn child_what_to_start_from() {
    let Some((dir, mut h)) = start("ecad-home-start") else { return };
    let path = project(&dir, "Old job");
    h.state_mut().files.samples = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples"));
    // The list is read when Home is shown again.
    h.state_mut().new_project().unwrap();
    h.run_steps(3);
    close(&mut h);
    h.state_mut().ask_new_project();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Kept: pages").is_none(), "an empty project has nothing to keep");
    press(&mut h, home::NEW_START);
    assert!(h.query_by_label("Sample: Demo panel").is_some());
    press(&mut h, "A project of yours, as template");
    assert_eq!(h.state().shell.home.new.as_ref().unwrap().start, home::StartFrom::Template(String::new()));
    press(&mut h, "Create");
    assert!(!h.state().project_open(), "no project is chosen yet");
    h.state_mut().shell.home.new.as_mut().unwrap().start = home::StartFrom::Template(path.display().to_string());
    h.run_steps(3);
    press(&mut h, "Create");
    h.run_steps(4);
    assert!(h.state().notice().is_none(), "{:?}", h.state().notice());
    assert!(doc(&mut h).devices().len() > 3);
    close(&mut h);
}

fn id(h: &mut H) -> String {
    let p = h.state().project().unwrap().clone();
    p.read(&mut h.state_mut().cad.session, |p, _| p.id.hex()).unwrap()
}

#[test]
fn fifty_projects_are_kept_and_one_with_a_star_is_never_the_one_that_goes() {
    let mut views = ecad_app::shell::Views::default();
    let of = |n: u64, star| Recent { path: format!("/p/{n}.ecadproj"), worked_ms: n, star, ..Recent::default() };
    for n in 1..=50 {
        assert!(views.note_recent(of(n, n <= 2)).is_empty());
    }
    assert_eq!(views.note_recent(of(51, false)), ["/p/3.ecadproj"], "the oldest without a star");
    assert_eq!(views.recent.len(), 50);
    assert_eq!((views.recent[0].worked_ms, views.recent[49].worked_ms), (51, 1));
    let again = ecad_app::shell::Views::from_stored(Some(&views.to_stored())).0;
    assert_eq!(again.recent, views.recent, "as it was after a start");
}

/// Pictures of Home in each of its states, dark and light, when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn look_check_home_and_its_states() {
    if crate::pages::project_panel::shots().is_some() {
        in_child("child_pictures_of_home");
    }
}

#[test]
#[ignore = "run by look_check_home_and_its_states in a child process"]
fn child_pictures_of_home() {
    let Some((dir, h)) = start("ecad-home-look") else { return };
    drop(h);
    ecad_app::canvas::register_sheet_faces();
    empty_home();
    let views = ten_projects(&dir);
    never_saved(&views);
    after_a_crash(&dir, &views);
    small_window(&views);
    a_sample();
}

/// A window whose app is `w` by `tall` (the harness leaves a margin of 8 round it), with no project open.
fn window(w: f32, tall: f32) -> (Box<H>, Deltas) {
    let deltas = Deltas::default();
    let mut h = Box::new(crate::common::harness(crate::common::Opts::new().size(w + 16.0, tall + 16.0).deltas(Some(deltas.clone()))));
    h.state_mut().close_project();
    h.run_steps(4);
    (h, deltas)
}

fn take(h: &mut H, deltas: &Deltas, name: &str) {
    for theme in ecad_widgets::Theme::all() {
        let of = theme.word();
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
        settled(h);
        h.run_steps(6);
        crate::pages::project_panel::take(h, deltas, &format!("{name}-{of}.png"));
    }
}

fn empty_home() {
    let (mut h, deltas) = window(1920.0, 1080.0);
    take(&mut h, &deltas, "first-start");
    h.state_mut().ask_new_project();
    take(&mut h, &deltas, "new-project");
    press(&mut h, home::NEW_MORE);
    take(&mut h, &deltas, "new-project-more");
    h.state_mut().shell.home.new = None;
    h.state_mut().shell.home.view = View::Samples;
    take(&mut h, &deltas, "samples-none");
    h.state_mut().shell.home.view = View::WhatsNew;
    take(&mut h, &deltas, "whats-new");
}

/// The oldest first: hours ago, and the page it is left on.
const PROJECTS: [(&str, u64, usize); 10] = [
    ("Dosing/Dosing skid B", 35 * 24, 6),
    ("Dosing/Dosing skid A", 34 * 24, 5),
    ("Boiler house/Boiler house control", 21 * 24, 3),
    ("Line 4/Test/Conveyor line 4 test panel", 13 * 24, 1),
    ("Line 4/Conveyor line 4", 12 * 24, 4),
    ("Pump station 2/Pump station 2 PLC", 8 * 24, 2),
    ("Pump station 3/Pump station 3 MCC", 6 * 24, 3),
    ("Pump station 1/Pump station 1 MCC", 3 * 24, 0),
    ("Pump station 2/Rev B/Pump station 2 MCC rev B", 25, 1),
    ("Pump station 2/Pump station 2 MCC", 14, 2),
];

fn at(dir: &tempfile::TempDir, n: usize) -> PathBuf {
    dir.path().join("mine").join(format!("{}.ecadproj", PROJECTS[n].0))
}

/// Ten projects, two with a star; then one file is gone, and the program ends with work not in another's file. What the app
/// had stored by then.
fn ten_projects(dir: &tempfile::TempDir) -> String {
    let (mut h, deltas) = window(1920.0, 1080.0);
    let demo = project(dir, "demo");
    let end = now();
    for (n, (_, hours, page)) in PROJECTS.into_iter().enumerate() {
        NOW.store(end - hours * HOUR, Ordering::Relaxed);
        let path = at(dir, n);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(&demo, &path).unwrap();
        open(&mut h, &path);
        // Every one is a copy of the same project, so it opens at the page the last one was left on.
        let first = h.state().panel.rows()[0].id;
        h.state_mut().show_page(first).unwrap();
        wire(&mut h, 200.0).unwrap();
        if n % 3 != 0 {
            let number = format!("P-{}", 1030 + n);
            h.state_mut().cad.run("projectprops", json!({"project_number": number, "customer": "Example Water Ltd"})).unwrap();
        }
        if n % 2 == 1 {
            h.state_mut().cad.run("revision", json!({"description": "First issue"})).unwrap();
            h.state_mut().cad.run("issuerevision", json!({"provisional": "issue"})).unwrap();
        }
        let page = h.state().panel.rows()[page].id;
        h.state_mut().show_page(page).unwrap();
        close(&mut h);
    }
    NOW.store(end, Ordering::Relaxed);
    for star in [1, 7] {
        press(&mut h, &format!("{}{}", home::STAR, at(dir, star).display()));
    }
    pick(&mut h, &at(dir, 9));
    take(&mut h, &deltas, "ten-projects");
    h.get_by_id(&format!("{}{}", home::ROW, at(dir, 5).display())).click_secondary();
    h.run_steps(3);
    take(&mut h, &deltas, "menu");
    press(&mut h, &format!("{}{}", home::MENU, home::RENAME));
    take(&mut h, &deltas, "rename");
    press(&mut h, "ecad.home.rename.cancel");
    pick(&mut h, &at(dir, 9));
    press(&mut h, home::TEMPLATE);
    take(&mut h, &deltas, "template");
    h.state_mut().shell.home.new = None;
    h.run_steps(2);

    std::fs::rename(at(dir, 2), dir.path().join("away.ecadproj")).unwrap();
    open(&mut h, &at(dir, 9));
    h.state_mut().set_home(true);
    take(&mut h, &deltas, "over-the-open-project");
    h.state_mut().set_home(false);
    h.run_steps(3);
    press(&mut h, ecad_app::shell::title_bar::FILE_MENU);
    take(&mut h, &deltas, "file-menu");
    press(&mut h, "Use as template");
    take(&mut h, &deltas, "template-of-the-open-project");
    h.state_mut().shell.home.new = None;
    h.run_steps(2);
    close(&mut h);
    pick(&mut h, &at(dir, 2));
    take(&mut h, &deltas, "file-gone");

    open(&mut h, &at(dir, 9));
    h.state_mut().write_rest().unwrap();
    wire(&mut h, 230.0).unwrap();
    h.state().shell.views.to_stored()
}

fn after_a_crash(dir: &tempfile::TempDir, views: &str) {
    let (mut h, deltas) = window(1920.0, 1080.0);
    h.state_mut().shell.load(None, Some(views));
    h.run_steps(3);
    pick(&mut h, &at(dir, 9));
    take(&mut h, &deltas, "crash");
}

/// The banner about work to recover, Recover with one picked that has no file and one that has, and the question before a discard.
fn never_saved(views: &str) {
    let left = |titles: &[&str]| {
        let mut all: Vec<H> = titles.iter().map(|_| app()).collect();
        for (h, title) in all.iter_mut().zip(titles) {
            h.state_mut().new_project().unwrap();
            h.run_steps(3);
            if !title.is_empty() {
                h.state_mut().cad.run("projectprops", json!({"title": title})).unwrap();
            }
            wire(h, 40.0).unwrap();
        }
    };
    let home = |views: &str| {
        let (mut h, deltas) = window(1920.0, 1080.0);
        h.state_mut().shell.load(None, Some(views));
        h.run_steps(3);
        (h, deltas)
    };
    left(&["Pump panel"]);
    let (mut h, deltas) = home(views);
    take(&mut h, &deltas, "recover-banner");
    drop(h);
    left(&["", "Conveyor", "Trial"]);
    let (mut h, deltas) = home(views);
    settled(&mut h);
    press(&mut h, home::RECOVER_GO);
    take(&mut h, &deltas, "recover-in-file");
    let at = to_recover(&h).iter().position(|r| r.contains("Never saved")).unwrap();
    press(&mut h, &format!("{}{at}", home::RECOVER_ROW));
    take(&mut h, &deltas, "recover-no-file");
    press(&mut h, home::RECOVER_DISCARD);
    take(&mut h, &deltas, "recover-discard");
}

fn small_window(views: &str) {
    let (mut h, deltas) = window(1366.0, 768.0);
    h.state_mut().shell.load(None, Some(views));
    take(&mut h, &deltas, "small-1366x768");
    press(&mut h, home::TEMPLATE);
    press(&mut h, home::NEW_MORE);
    take(&mut h, &deltas, "template-small-1366x768");
}

fn a_sample() {
    let (mut h, deltas) = window(1920.0, 1080.0);
    h.state_mut().files.samples = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples"));
    // The list is read when Home is shown again.
    h.state_mut().new_project().unwrap();
    h.run_steps(3);
    close(&mut h);
    h.state_mut().shell.home.view = View::Samples;
    take(&mut h, &deltas, "samples-one");
    press(&mut h, &format!("{}Demo panel", home::USE_SAMPLE));
    take(&mut h, &deltas, "sample-use");
    h.state_mut().shell.home.new = None;
    h.run_steps(2);
    press(&mut h, &format!("{}Demo panel", home::LOOK_ROUND));
    h.state_mut().wait_opened(LONG);
    h.run_steps(6);
    take(&mut h, &deltas, "sample-open");
}

/// The app as the program starts it with no project named.
fn plain_start() -> H {
    let t = App::start::<dyn ecad_app::shell::app::StartMarks>(None, None, None).unwrap();
    crate::common::harness(crate::common::Opts::new().app(t))
}

#[test]
fn a_plain_start_shows_home_whatever_was_left_and_nothing_is_read_only() {
    in_child("child_plain_start");
}

#[test]
#[ignore = "run by a_plain_start_shows_home_whatever_was_left_and_nothing_is_read_only in a child process"]
fn child_plain_start() {
    use ecad_store::disk::LockAttempt;
    let Some((dir, h)) = start("ecad-home-start") else { return };
    drop(h);
    let (folder, mine) = (dir.path().join("settings").join(ecad_file::journal::RECOVERY_FOLDER), dir.path().join("mine"));
    // Work left behind, first with nobody using it, then held by another program.
    for held in [false, true] {
        let mut before = app();
        before.state_mut().new_project().unwrap();
        before.run_steps(3);
        wire(&mut before, 40.0).unwrap();
        drop(before);
        let left = names(&folder);
        let [journal] = left.as_slice() else { panic!("one journal: {left:?}") };
        let lock = held.then(|| match ecad_store::WriterLock::try_acquire(&folder.join(journal), "another program").unwrap() {
            LockAttempt::Acquired { lock, .. } => lock,
            LockAttempt::HeldByOther { .. } => panic!("the window before still holds it"),
        });
        let was = (names(&folder), names(&mine));

        let mut h = plain_start();
        settled(&mut h);
        assert!(!h.state().project_open(), "held {held}: nothing is open, so nothing is read-only");
        assert!(h.query_by_id(home::RECOVER_BANNER).is_some(), "held {held}: Home offers it");
        assert_eq!((names(&folder), names(&mine)), was, "held {held}: nothing is locked, moved or made");
        press(&mut h, home::RECOVER_GO);
        settled(&mut h);
        assert_eq!(to_recover(&h).len(), 1);
        if let Some(lock) = lock {
            assert!(to_recover(&h)[0].ends_with("Open elsewhere"), "{:?}", to_recover(&h));
            press(&mut h, home::RECOVER_DO);
            h.run_steps(4);
            assert!(!h.state().project_open());
            assert!(h.query_all_by_label_contains("another ECADCraft window").next().is_some(), "it says that it is in use");
            press(&mut h, "OK");
            settled(&mut h);
            assert_eq!(to_recover(&h).len(), 1, "and goes on offering it");
            drop(lock);
        }
        press(&mut h, home::RECOVER_DO);
        h.run_steps(4);
        let file = h.state_mut().status().unwrap().file;
        assert!(file.path.is_some() && file.read_only.is_none(), "held {held}: recovered, it can be worked on");
        press(&mut h, "OK");
        close(&mut h);
    }
}

#[test]
fn projects_with_no_file_are_named_on_home_and_each_is_opened_or_let_go_of() {
    in_child("child_projects_with_no_file");
}

#[test]
#[ignore = "run by projects_with_no_file_are_named_on_home_and_each_is_opened_or_let_go_of in a child process"]
fn child_projects_with_no_file() {
    use ecad_app::shell::sure;
    let Some((_dir, h)) = start("ecad-home-unfiled") else { return };
    drop(h);
    // Four windows each begin a project with no file, and end without closing it.
    let mut windows: Vec<H> = (0..4).map(|_| app()).collect();
    for (h, title) in windows.iter_mut().zip(["", "Pump panel", "Trial", "Last"]) {
        h.state_mut().new_project().unwrap();
        h.run_steps(3);
        if !title.is_empty() {
            h.state_mut().cad.run("projectprops", json!({"title": title})).unwrap();
        }
        wire(h, 40.0).unwrap();
    }
    windows.into_iter().for_each(drop);
    // The next start opens none of them. Home says how many there are, and names them once Recover is opened.
    let mut h = plain_start();
    settled(&mut h);
    let said = h.get_by_id(home::RECOVER_BANNER).accesskit_node().value().unwrap_or_default();
    assert!(said.contains("4 projects") && to_recover(&h).is_empty(), "{said}");
    press(&mut h, home::RECOVER_GO);
    settled(&mut h);
    let named = |h: &H| -> Vec<String> { to_recover(h).iter().map(|l| l.split(", ").next().unwrap().to_string()).collect() };
    let all = named(&h);
    assert_eq!(all, ["Last", "Trial", "Pump panel", "Untitled"], "the newest first");
    // Discard the first: asked first, and No keeps it.
    for (answer, left) in [(sure::NO, &all[..]), (sure::YES, &all[1..])] {
        press(&mut h, home::RECOVER_DISCARD);
        press(&mut h, answer);
        settled(&mut h);
        assert_eq!(named(&h), left);
    }
    // The one picked opens, not the newest, and gets a file.
    press(&mut h, &format!("{}1", home::RECOVER_ROW));
    press(&mut h, home::RECOVER_DO);
    h.run_steps(4);
    assert_eq!(doc(&mut h).project().info.get(ecad_model::InfoField::Title), Some("Pump panel"));
    assert!(h.state_mut().status().unwrap().file.path.is_some(), "it has a file");
    press(&mut h, "OK");
    close(&mut h);
    settled(&mut h);
    assert_eq!(named(&h), ["Trial", "Untitled"]);
    // With none left, Recover is not there.
    for _ in 0..2 {
        press(&mut h, home::RECOVER_DISCARD);
        press(&mut h, sure::YES);
        settled(&mut h);
    }
    assert_eq!(h.state().shell.home.view, View::Recent);
    assert!(h.query_by_id(home::RECOVER_BANNER).is_none());
}
