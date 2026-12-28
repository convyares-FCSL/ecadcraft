//! Contracts for the paths a person types: `~` is the home folder
//! from `std::env::home_dir` (not `HOME`), both `~/` and `~\` are accepted, paths are built with
//! `Path::join`, a reserved device name is refused, a case-variant spelling of the project's own
//! file is that file, and no folder literally named `~` is ever made.

use std::path::{Path, PathBuf};

use ecad_app::shell::app::{App, DialogKind, status_line};
use ecad_file::binding::HOME_UNKNOWN;
use ecad_file::binding::normalize_with;
use serde_json::json;

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-paths-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What normalising a typed path gives: the full path, or an error containing the text.
enum Expect {
    Is(String),
    Refused(&'static str),
}

fn ecad(p: &Path) -> String {
    format!("{}.ecadproj", p.display())
}

#[test]
fn typed_paths_are_expanded_completed_or_refused() {
    let profile = Path::new(if cfg!(windows) { r"C:\Users\Zoë Ünal" } else { "/home/zoë ünal" });
    use Expect::{Is, Refused};
    // (typed, home folder known?, expected)
    let rows: Vec<(&str, bool, Expect)> = vec![
        // `~` from the profile, whether or not `HOME` is set: both separators.
        ("~/demo", true, Is(ecad(&profile.join("demo")))),
        (r"~\demo", true, Is(ecad(&profile.join("demo")))),
        ("~//demo", true, Is(ecad(&profile.join("demo")))),
        ("  ~/ecad-projects/demo.ecadproj  ", true, Is(profile.join("ecad-projects").join("demo.ecadproj").display().to_string())),
        ("~/Schaltpläne/Anlage ü", true, Is(ecad(&profile.join("Schaltpläne").join("Anlage ü")))),
        // The rest is joined component by component: one separator throughout, the platform's.
        ("~/ecad-projects/demo", true, Is(ecad(&profile.join("ecad-projects").join("demo")))),
        (r"~\ecad-projects/sub\demo", true, Is(ecad(&profile.join("ecad-projects").join("sub").join("demo")))),
        // No home folder known: refused, never a folder named `~`.
        ("~/demo", false, Refused(HOME_UNKNOWN)),
        (r"~\demo", false, Refused(HOME_UNKNOWN)),
        // `~` alone, or a trailing separator, names a folder.
        ("~", true, Refused("not a folder")),
        ("~/", true, Refused("not a folder")),
        (r"C:\dev\ecad-projects\", false, Refused("not a folder")),
        // `~name` is an ordinary name, not a home folder.
        ("~demo", false, Is("~demo.ecadproj".into())),
        // Drive letters, backslashes, forward slashes, spaces, non-ASCII and UNC paths as typed.
        (r"C:\dev\ecad-projects\demo", false, Is(r"C:\dev\ecad-projects\demo.ecadproj".into())),
        (r"c:\DEV\ecad-projects\Demo.ECADPROJ", false, Is(r"c:\DEV\ecad-projects\Demo.ECADPROJ".into())),
        ("C:/dev/My Projects/demo", false, Is("C:/dev/My Projects/demo.ecadproj".into())),
        (r"D:\Projekte\Schaltschrank Ä\plan", false, Is(r"D:\Projekte\Schaltschrank Ä\plan.ecadproj".into())),
        (r"\\server\share\ecad\demo", false, Is(r"\\server\share\ecad\demo.ecadproj".into())),
        ("relative/demo", false, Is("relative/demo.ecadproj".into())),
        // Reserved device names, in any case, with or without the extension.
        ("CON.ecadproj", false, Refused("reserves for a device")),
        ("con", false, Refused("reserves for a device")),
        (r"C:\dev\Lpt1.ecadproj", false, Refused("reserves for a device")),
        ("~/nul", true, Refused("reserves for a device")),
        ("aux.backup.ecadproj", false, Refused("reserves for a device")),
        ("COM10.ecadproj", false, Is("COM10.ecadproj".into())),
        ("console.ecadproj", false, Is("console.ecadproj".into())),
        // Explorer's "Copy as path" quotes: one surrounding pair is removed.
        (r#""C:\dev\ecad-projects\demo.ecadproj""#, false, Is(r"C:\dev\ecad-projects\demo.ecadproj".into())),
        (r#"  "C:\My Projects\demo"  "#, false, Is(r"C:\My Projects\demo.ecadproj".into())),
        (r#""~/demo""#, true, Is(ecad(&profile.join("demo")))),
        (r#""""#, false, Refused("needs a file name")),
        // `.`, `..` and a bare extension are not file names.
        (".", false, Refused("not .")),
        ("..", false, Refused("not ..")),
        (r"C:\dev\..", false, Refused("not ..")),
        ("~/.", true, Refused("not .")),
        (".ecadproj", false, Refused("not .ecadproj")),
        // Drive-relative paths depend on a hidden current folder per drive.
        ("C:", false, Refused("relative to drive C:")),
        ("c:demo", false, Refused("relative to drive c:")),
        ("C:demo.ecadproj", false, Refused("relative to drive C:")),
        (r"C:\dev\a:b", false, Refused("cannot contain ':'")),
        // A trailing dot would be dropped by Windows.
        ("demo.", false, Refused("trailing dot")),
        ("demo.ecadproj.", false, Refused("trailing dot")),
        // A dot file is a name like any other.
        (".hidden", false, Is(".hidden.ecadproj".into())),
        // Other extensions and nothing at all.
        ("plan.dxf", false, Refused(".ecadproj files, not .dxf")),
        ("   ", false, Refused("needs a file name")),
    ];
    for (typed, known, expect) in rows {
        let got = normalize_with(typed, known.then_some(profile));
        match expect {
            Is(want) => {
                assert_eq!(got.as_deref(), Ok(want.as_str()), "{typed:?}");
                // Normalised once: the `saveas` command normalising again changes nothing.
                assert_eq!(normalize_with(&want, known.then_some(profile)).as_deref(), Ok(want.as_str()), "{typed:?}");
            }
            Refused(why) => {
                let e = got.expect_err(typed).to_string();
                assert!(e.contains(why), "{typed:?}: {e}");
            }
        }
    }
}

/// Run by [`the_home_folder_is_known_without_the_home_variable`] in a child process without `HOME`.
#[test]
#[ignore = "run as a child process"]
fn child_prints_its_home_folder() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_none() {
        return;
    }
    let home = ecad_engine::home().map(|h| h.display().to_string()).unwrap_or_default();
    let p = ecad_engine::normalize("~/p").unwrap_or_default();
    println!("HOME-FOLDER<{home}>\nNORMALIZED<{p}>");
}

#[test]
fn the_home_folder_is_known_without_the_home_variable() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .env("ECAD_TEST_CHILD", "1")
        .args(["--exact", "shell::paths::child_prints_its_home_folder", "--ignored", "--nocapture", "--test-threads=1"])
        .env_remove("HOME")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{text}");
    let between = |tag: &str| {
        let start = text.find(&format!("{tag}<")).unwrap() + tag.len() + 1;
        text[start..].split('>').next().unwrap().to_string()
    };
    let home = between("HOME-FOLDER");
    assert!(!home.is_empty(), "the home folder is known from the user profile: {text}");
    if cfg!(windows)
        && let Ok(profile) = std::env::var("USERPROFILE")
    {
        assert_eq!(home, profile);
    }
    let normalized = between("NORMALIZED");
    assert_eq!(normalized, ecad(&Path::new(&home).join("p")));
    assert!(!normalized.starts_with('~'));
}

/// Run by [`new_projects_go_in_the_documents_folder_the_system_names`] in a child process with folders of its own.
#[test]
#[ignore = "run as a child process"]
fn child_prints_its_projects_folder() {
    // Only as a child of its test, which sets `ECAD_TEST_CHILD`; run directly, it does nothing.
    if std::env::var_os("ECAD_TEST_CHILD").is_some() {
        println!("PROJECTS<{}>", ecad_engine::file::projects_folder().unwrap().display());
    }
}

/// Documents moved to another drive, or named in the desktop's language, is where new projects go; with none named, it
/// is Documents in the home folder.
#[test]
#[cfg(target_os = "linux")]
fn new_projects_go_in_the_documents_folder_the_system_names() {
    let home = TempDir::new("documents");
    let config = home.0.join("config");
    std::fs::create_dir_all(&config).unwrap();
    let folder = || {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .envs([("ECAD_TEST_CHILD", "1".as_ref()), ("HOME", home.0.as_os_str()), ("XDG_CONFIG_HOME", config.as_os_str())])
            .args(["--exact", "shell::paths::child_prints_its_projects_folder", "--ignored", "--nocapture", "--test-threads=1"])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let (_, rest) = text.split_once("PROJECTS<").unwrap_or_else(|| panic!("{text}"));
        std::path::PathBuf::from(rest.split_once('>').unwrap().0)
    };
    assert_eq!(folder(), home.0.join("Documents/ECADCraft"));
    for (named, at) in [("$HOME/Dokumente", home.0.join("Dokumente")), ("/data/papers", "/data/papers".into())] {
        std::fs::write(config.join("user-dirs.dirs"), format!("XDG_DOCUMENTS_DIR=\"{named}\"\n")).unwrap();
        assert_eq!(folder(), at.join("ECADCraft"), "{named}");
    }
}

fn app_with_home(home: Option<&Path>) -> App {
    ecad_engine::install();
    let mut t = App::new(None).unwrap();
    crate::common::save_as_services(&mut t);
    t.files.home = home.map(Path::to_path_buf);
    t.cad.run("wire", json!({"points": [[0, 0], [40, 0]]})).unwrap();
    t
}

/// Save As through the dialog; returns the error the dialog shows, if any.
fn save_as(t: &mut App, typed: &str) -> Option<String> {
    t.request_save_as();
    t.set_dialog_path(typed);
    t.confirm_dialog();
    let e = t.dialog().and_then(|(_, _, e)| e.map(str::to_string));
    t.cancel_dialog();
    e
}

#[test]
fn files_save_and_reopen_under_awkward_folder_names() {
    let d = TempDir::new("awkward");
    let rows = ["My Projects", "Schaltpläne Ä ü", "ünïcödé — 電気"];
    for name in rows {
        let folder = d.0.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        let typed = folder.join("demo").display().to_string();
        let mut t = app_with_home(None);
        assert_eq!(save_as(&mut t, &typed), None, "{typed}");
        let want = ecad(&folder.join("demo"));
        assert_eq!(t.status().unwrap().file.path.as_deref(), Some(want.as_str()));
        assert!(Path::new(&want).is_file());
        t.close_project();
        t.open_project(&want).unwrap();
        assert_eq!(t.status().unwrap().file.path.as_deref(), Some(want.as_str()));
    }
}

#[test]
fn tilde_paths_save_under_the_home_folder_with_either_separator() {
    let home = TempDir::new("home");
    for (typed, file) in [("~/first", "first.ecadproj"), (r"~\second", "second.ecadproj")] {
        let mut t = app_with_home(Some(&home.0));
        assert_eq!(save_as(&mut t, typed), None, "{typed}");
        let want = home.0.join(file).display().to_string();
        assert_eq!(t.status().unwrap().file.path.as_deref(), Some(want.as_str()), "{typed}");
        // Reopened through the same `~` spelling.
        t.close_project();
        t.open_project(typed).unwrap();
        assert_eq!(t.status().unwrap().file.path.as_deref(), Some(want.as_str()));
    }
    assert!(!home.0.join("~").exists());
}

#[test]
fn no_folder_named_tilde_is_ever_made() {
    let cwd = std::env::current_dir().unwrap();
    let before = cwd.join("~").exists();
    let mut t = app_with_home(None);
    for typed in ["~/ecad-projects/demo", r"~\ecad-projects\demo", "~/demo"] {
        let e = save_as(&mut t, typed).unwrap_or_default();
        assert!(e.contains(HOME_UNKNOWN), "{typed}: {e}");
    }
    assert_eq!(t.status().unwrap().file.path, None, "nothing was saved");
    assert_eq!(cwd.join("~").exists(), before, "no `~` folder in the working folder");
}

/// New projects go in ECADCraft in Documents; the first save into it creates it.
#[cfg(not(windows))]
#[test]
fn the_default_folder_is_created_under_the_home_folder() {
    let home = TempDir::new("default");
    let mut t = app_with_home(Some(&home.0));
    t.request_save_as();
    assert_eq!(t.dialog().map(|d| d.1.to_string()).as_deref(), Some("~/Documents/ECADCraft/untitled.ecadproj"));
    t.confirm_dialog();
    assert!(t.dialog().is_none(), "{:?}", t.dialog());
    assert!(home.0.join("Documents").join("ECADCraft").join("untitled.ecadproj").is_file());
    assert!(!home.0.join("~").exists());
    // Another missing folder is not created.
    let e = save_as(&mut t, "~/elsewhere/demo").unwrap_or_default();
    assert!(e.contains("not saved"), "{e}");
    assert!(!home.0.join("elsewhere").exists());
}

#[test]
fn the_dialog_suggests_the_platform_default_folder() {
    let mut t = app_with_home(None);
    t.request_save_as();
    let (kind, suggested, _) = t.dialog().unwrap();
    assert_eq!(kind, DialogKind::SaveAs);
    let sep = std::path::MAIN_SEPARATOR;
    let folder = ecad_app::shell::host::Host::default().default_folder;
    assert_eq!(suggested, format!("{folder}{sep}untitled.ecadproj"));
    t.cancel_dialog();
    t.request_open();
    assert_eq!(t.dialog().unwrap().1, format!("{folder}{sep}"));
}

#[test]
fn a_case_variant_spelling_of_the_own_file_is_the_same_file() {
    let d = TempDir::new("case");
    let mut t = app_with_home(None);
    let own = d.0.join("Demo.ecadproj").display().to_string();
    assert_eq!(save_as(&mut t, &own), None);
    t.cad.run("wire", json!({"points": [[0, 10], [40, 10]]})).unwrap();
    // Typed in another case: on Windows the same file, saved without asking to replace it; on a
    // case-sensitive file system a new file, also without asking.
    let variant = d.0.join("DEMO.ecadproj").display().to_string();
    assert_eq!(save_as(&mut t, &variant), None, "no replace prompt for the project's own file");
    let s = t.status().unwrap();
    assert_eq!(s.unsaved, 0);
    if cfg!(windows) {
        let files = std::fs::read_dir(&d.0)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case(ecad_file::binding::ENDING)));
        assert_eq!(files.count(), 1, "one project file");
    }
    // A different existing file still asks first.
    let other = d.0.join("other.ecadproj");
    std::fs::write(&other, b"someone else's file\n").unwrap();
    let e = save_as(&mut t, &other.display().to_string()).unwrap_or_default();
    assert!(e.contains("already exists"), "{e}");
}

#[test]
fn a_reserved_device_name_is_refused_with_a_message() {
    let d = TempDir::new("reserved");
    let mut t = app_with_home(None);
    for name in ["CON.ecadproj", "con", "Nul.ecadproj", "LPT1"] {
        let typed = d.0.join(name).display().to_string();
        let e = save_as(&mut t, &typed).unwrap_or_default();
        assert!(e.contains("reserves for a device") && e.contains("choose another"), "{name}: {e}");
    }
    assert_eq!(t.status().unwrap().file.path, None);
    assert_eq!(std::fs::read_dir(&d.0).unwrap().count(), 0, "nothing written");
}

#[test]
fn the_banner_names_the_file_as_saved() {
    let home = TempDir::new("banner");
    let mut t = app_with_home(Some(&home.0));
    assert!(status_line(&t.status().unwrap()).contains("no file yet"));
    assert_eq!(save_as(&mut t, "~/demo"), None);
    let file = home.0.join("demo.ecadproj").display().to_string();
    assert_eq!(status_line(&t.status().unwrap()), format!("Project \"demo\": 1 page, file {file}."));
}

#[test]
fn a_tilde_snapshots_folder_is_under_the_home_folder() {
    let home = TempDir::new("snaps-home");
    for typed in ["~/snaps", r"~\snaps"] {
        ecad_engine::install();
        let mut t = App::new(Some(PathBuf::from(typed))).unwrap();
        t.files.home = Some(home.0.clone());
        let written = t.export_snapshot("paths").unwrap();
        assert_eq!(written.parent(), Some(home.0.join("snaps").as_path()), "{typed}");
    }
    assert!(!home.0.join("~").exists());
    // With no home folder known, the export is refused and nothing is made.
    let mut t = App::new(Some(PathBuf::from("~/snaps"))).unwrap();
    t.files.home = None;
    assert_eq!(t.export_snapshot("paths").unwrap_err().to_string(), HOME_UNKNOWN);
}
