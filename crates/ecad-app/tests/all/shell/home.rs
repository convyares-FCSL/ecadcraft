//! Home: a greyed row says why when hovered, and the Recent row of the open project counts its pages as
//! they are now, not as they were when it was last saved.

use crate::common::ById;
use crate::pages::project_panel::new_app;
use ecad_app::shell::app::App;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn home() -> H {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(vec2(1920.0, 1080.0))
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, t: &mut App| {
                t.logic(&ui.ctx().clone());
                t.ui(ui);
            },
            new_app(),
        );
    h.run_steps(5);
    h.state_mut().set_home(true);
    h.run_steps(5);
    h
}

#[test]
fn a_greyed_row_on_home_says_why_on_hover() {
    let mut h = home();
    assert!(h.query_by_label_contains("Import").is_none(), "Home offers no import");
    for (row, why) in [("Templates, 0", "Templates are not built yet"), ("Report a bug", "there is no place to send a report to yet.")] {
        // Home's row, not the title bar's chip of the same name: the lowest on the screen.
        let at = h.query_all_by_label(row).map(|n| n.rect().center()).max_by(|a, b| a.y.total_cmp(&b.y)).expect("the row");
        h.event(eframe::egui::Event::PointerMoved(at));
        h.run_steps(40);
        assert!(h.query_all_by_label_contains(why).next().is_some(), "{row}: its reason on hover");
    }
}

#[test]
fn the_recent_row_of_the_open_project_counts_its_pages_now() {
    let mut h = home();
    let dir = std::env::temp_dir().join(format!("ecad home recent {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("recent.ecad").display().to_string();
    h.state_mut().save_as(&path).expect("saved");
    h.run_steps(4);
    let pages = |h: &mut H| h.state_mut().status().map(|s| s.pages).unwrap();
    let before = pages(&mut h);
    h.state_mut().cad.run("newpage", serde_json::json!({})).expect("a page");
    h.run_steps(2);
    assert_eq!(pages(&mut h), before + 1);
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Recent;
    h.state_mut().set_home(true);
    h.run_steps(6);
    let now = format!("{} pages", before + 1);
    let row = h.query_all_by_label_contains("recent, ").find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("recent, ")));
    let row = row.expect("the open project's recent row");
    let label = row.accesskit_node().label().unwrap_or_default();
    assert!(label.contains(&now), "{label} counts {now}");
    let _ = std::fs::remove_dir_all(dir);
}

/// The open project's Recent row counts its checks now, as the card above it does, not as they were at the
/// last save: a device placed since adds its checks to the row.
#[test]
fn the_recent_row_of_the_open_project_counts_its_checks_now() {
    let mut h = home();
    let dir = std::env::temp_dir().join(format!("ecad home checks {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("checks.ecad").display().to_string();
    h.state_mut().save_as(&path).expect("saved");
    h.run_steps(4);
    let saved = h.state().checks_count();
    h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [60, 150]})).expect("a coil");
    h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [120, 150]})).expect("another");
    h.run_steps(6);
    let (all, errors) = h.state().checks_count();
    assert_ne!((all, errors), saved, "the new devices add checks");
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Recent;
    h.state_mut().set_home(true);
    h.run_steps(6);
    let row = h.query_all_by_label_contains("checks, ").find(|n| n.accesskit_node().label().is_some_and(|l| l.starts_with("checks, ")));
    let label = row.expect("the open project's recent row").accesskit_node().label().unwrap_or_default();
    let warnings = all - errors;
    if errors > 0 {
        assert!(label.contains(&format!("{errors} error")), "{label}: {errors} errors now");
    }
    if warnings > 0 {
        assert!(label.contains(&format!("{warnings} warning")), "{label}: {warnings} warnings now");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// What is typed in Help's search stays Help's: back on the projects, their search is as it was (empty), so no
/// project is hidden by a guide search; back in Help, its search is still there.
#[test]
fn a_help_search_does_not_filter_the_projects() {
    use ecad_app::shell::home::{SEARCH, View};
    let mut h = home();
    h.state_mut().shell.home.view = View::Learn;
    h.run_steps(3);
    h.get_by_id(SEARCH).focus();
    h.run_steps(1);
    h.get_by_id(SEARCH).type_text("wire");
    h.run_steps(2);
    assert_eq!(h.state().shell.home.guides, "wire", "typed in Help: the guide search");
    h.state_mut().shell.home.view = View::Recent;
    h.run_steps(3);
    assert_eq!(h.state().shell.home.search, "", "the projects' search is untouched");
    assert_eq!(h.get_by_id(SEARCH).accesskit_node().value().unwrap_or_default(), "", "the box shows the projects' own search");
    h.state_mut().shell.home.view = View::Learn;
    h.run_steps(3);
    assert_eq!(h.get_by_id(SEARCH).accesskit_node().value().unwrap_or_default(), "wire");
}

/// Help's search finds a word in a guide's text, not only in its title.
#[test]
fn help_search_finds_a_word_in_the_guide_text() {
    let mut h = home();
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Learn;
    h.state_mut().shell.home.guides = "enclosure".into();
    h.run_steps(4);
    assert!(h.query_by_id("ecad.help.guide.panel-layout").is_some(), "the panel layout guide, by its text");
    assert!(h.query_by_id("ecad.help.guide.quick-start").is_none(), "a guide without the word is left out");
}

/// The checks are in Help by their groups, and its search finds one by its words and by its kind's word.
#[test]
fn help_search_finds_a_check_by_its_name_and_its_kind() {
    let mut h = home();
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Learn;
    for (typed, there) in [("volt drop over", "ecad.help.check.voltdrop-over"), ("rating-under", "ecad.help.check.rating-under")] {
        h.state_mut().shell.home.guides = typed.into();
        h.run_steps(4);
        assert!(h.query_by_id(there).is_some(), "{typed}");
        assert!(h.query_by_id("ecad.help.check.open-end").is_none(), "{typed}: another check is left out");
    }
}

/// What's new reads areas and their changes from the release's files, as plain sentences; every build has at least
/// one change listed while a release is being built.
#[test]
fn whats_new_reads_areas_and_changes() {
    use ecad_app::shell::whats_new::{Area, parse};
    let rows: &[(&str, &[(&str, &[&str])])] = &[
        ("## Files\n\n- **Open** uses the `system` dialog.\n- Save says so.\n", &[("Files", &["Open uses the system dialog.", "Save says so."])]),
        ("- Before any area.\n## A\n- one\n## Empty\nprose\n", &[("", &["Before any area."]), ("A", &["one"])]),
        ("", &[]),
    ];
    for (text, want) in rows {
        let want: Vec<Area> =
            want.iter().map(|(n, c)| Area { name: (*n).to_string(), changes: c.iter().map(|s| (*s).to_string()).collect() }).collect();
        assert_eq!(parse(text), want, "{text:?}");
    }
    assert!(!ecad_app::shell::whats_new::areas().is_empty(), "this build lists its changes");
}

/// The build is named by its commit: About ECAD and the ? menu show the version and the commit the app is built at.
#[test]
fn about_and_the_help_menu_show_the_build_commit() {
    let line = ecad_app::shell::title_bar::build_line();
    let commit = std::process::Command::new("git")
        .args(["rev-parse", "--short=9", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    if let Some(commit) = commit.filter(|_| std::env::var("ECAD_BUILD_COMMIT").is_err()) {
        assert!(line.ends_with(&format!("build {commit}")), "the build line names the commit: {line}");
    }
    assert!(line.starts_with(&format!("v{}", env!("CARGO_PKG_VERSION"))), "{line}");
    let mut h = home();
    h.state_mut().shell.home.view = ecad_app::shell::home::View::About;
    h.run_steps(3);
    assert!(h.query_by_label(&line).is_some(), "About ECAD shows {line}");
    // The title bar's ? (Home has a Help of its own, lower down).
    let at = h.query_all_by_label(ecad_app::shell::title_bar::HELP).map(|n| n.rect().center()).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    h.event(eframe::egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        h.event(eframe::egui::Event::PointerButton { pos: at, button: eframe::egui::PointerButton::Primary, pressed, modifiers: Default::default() });
    }
    h.run_steps(3);
    assert_eq!(h.query_all_by_label(&line).count(), 2, "the ? menu shows {line} too, beside About");
}

#[test]
fn each_next_step_row_goes_where_it_says() {
    use ecad_app::shell::{Tab, Workspace};
    let mut h = home();
    let dir = std::env::temp_dir().join(format!("ecad home steps {}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = crate::checks::ui::demo_file(&dir);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    for (row, workspace, tab) in [
        ("Lay out the panel", Workspace::Panels, None),
        ("Release a revision", Workspace::Release, Some(Tab::Revisions)),
        ("Fix checks", Workspace::Release, Some(Tab::Checks)),
    ] {
        h.state_mut().set_workspace(Workspace::Draw);
        h.state_mut().set_home(true);
        h.run_steps(6);
        let at = h
            .query_all_by_label_contains(row)
            .map(|n| n.rect().center())
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .unwrap_or_else(|| panic!("{row}: a row"));
        h.event(eframe::egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(eframe::egui::Event::PointerButton {
                pos: at,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
        }
        h.run_steps(6);
        assert!(!h.state().home_shown(), "{row}: Home closes");
        assert_eq!(h.state().shell.state.workspace, workspace, "{row}: workspace");
        if let Some(tab) = tab {
            assert_eq!(h.state().shell.state.tab(), tab, "{row}: tab");
        }
    }
}

/// After an update Home says which release ECAD is now, until its What's new is read or the banner is closed; a first
/// install and a second start of the same release say nothing.
#[test]
fn an_update_is_said_on_home_until_it_is_read_or_closed() {
    use ecad_app::shell::ShellState;
    use ecad_app::shell::home::{UPDATED_CLOSE, UPDATED_READ, View};
    let mut h = crate::canvas::mouse::harness_with(None);
    // What is stored after a start with `stored`, and whether that start says ECAD was updated.
    let mut start = |stored: Option<&str>| {
        let shell = &mut h.state_mut().shell;
        shell.load(stored, None);
        (shell.home.updated, shell.state.to_stored())
    };
    let (said, same) = start(None);
    assert!(!said, "a first install");
    assert!(!start(Some(&same)).0, "the same release again");
    let old = ShellState { news_seen: "0.0.1".into(), ..ShellState::default() }.to_stored();
    assert!(start(Some(&old)).0 && start(Some(&old)).0, "at each start until it is pressed");
    for (button, view) in [(UPDATED_READ, View::WhatsNew), (UPDATED_CLOSE, View::Recent)] {
        h.state_mut().shell.load(Some(&old), None);
        h.state_mut().open_home_at(View::Recent);
        h.run_steps(3);
        crate::common::ById::get_by_id(&h, button).click();
        h.run_steps(3);
        assert_eq!((h.state().shell.home.updated, h.state().shell.home.view), (false, view));
        let kept = h.state().shell.state.to_stored();
        h.state_mut().shell.load(Some(&kept), None);
        assert!(!h.state().shell.home.updated, "gone for good");
    }
}
