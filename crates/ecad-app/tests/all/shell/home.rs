//! Home: what it offers and in which order, the open project's card as the project is now, Help, What's new and the
//! banner after an update. The list itself is in [`super::home_list`].

use crate::common::{self, ById};
use crate::pages::project_panel::new_app;
use ecad_app::shell::app::App;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn home() -> H {
    let mut h = common::harness(common::Opts::new().size(1920.0, 1080.0).sixty().app(new_app()));
    h.state_mut().set_home(true);
    h.run_steps(5);
    h
}

#[test]
fn home_offers_only_what_is_built() {
    let mut h = home();
    for word in ["Import", "Templates", "Lay out the panel", "Release a revision"] {
        assert!(h.query_by_label_contains(word).is_none(), "Home offers no {word}");
    }
    h.get_by_label("Report a problem…").click();
    h.run_steps(4);
    assert!(h.state().dialogs.report.is_some() && h.query_by_label("Open on GitHub").is_some());
}

/// The side list: what is started, what is read, and what is about ECAD itself, About last.
#[test]
fn the_side_list_has_help_under_whats_new_and_about_last() {
    let h = home();
    let wanted = ["New project", "Open project…", "Recent", "Samples", "What's new", "Help", "Settings", "Report a problem…", "About ECAD"];
    // Those of the title bar are higher than Home.
    let top = |h: &H, word: &str| {
        let rows = h.query_all_by_label_contains(word).map(|n| n.rect()).filter(|r| r.left() < 360.0 && r.top() > 100.0);
        rows.map(|r| r.top()).max_by(f32::total_cmp).unwrap_or_else(|| panic!("{word}: a row"))
    };
    let tops: Vec<f32> = wanted.iter().map(|w| top(&h, w)).collect();
    assert!(tops.is_sorted(), "{wanted:?} at {tops:?}");
}

/// The open project's card counts its pages and its checks now, not as they were when it was last in its file.
#[test]
fn the_card_of_the_open_project_counts_its_pages_and_checks_now() {
    let mut h = home();
    let tmp = crate::common::Tmp::new("home-card");
    let path = tmp.0.join("recent.ecadproj").display().to_string();
    h.state_mut().save_as(&path).expect("saved");
    h.run_steps(4);
    let before = (h.state_mut().status().map(|s| s.pages).unwrap(), h.state().checks_count());
    h.state_mut().cad.run("newpage", serde_json::json!({})).expect("a page");
    for x in [60, 120] {
        h.state_mut().cad.run("place", serde_json::json!({"symbol": "coil", "at": [x, 150]})).expect("a coil");
    }
    h.run_steps(6);
    let (all, errors) = h.state().checks_count();
    assert_ne!((all, errors), before.1, "the new devices add checks");
    h.state_mut().set_home(true);
    h.run_steps(6);
    assert!(h.query_by_label(&format!("{} pages", before.0 + 1)).is_some());
    let label = h.get_by_id(ecad_app::shell::home::AT_CHECKS).accesskit_node().label().unwrap_or_default();
    for (n, word) in [(errors, "error"), (all - errors, "warning")] {
        assert_eq!(label.contains(word), n > 0, "{label}");
        assert!(n == 0 || label.contains(&format!("{n} {word}")), "{label}: {n} now");
    }
}

/// Nothing worked on here yet: what to start with, in place of an empty list.
#[test]
fn the_first_start_offers_what_to_start_with() {
    let mut h = home();
    h.state_mut().close_project();
    h.run_steps(4);
    assert!(h.state().shell.views.recent.is_empty());
    assert!(h.query_by_label("No project yet").is_some());
    h.get_by_id("ecad.home.first.guide").click();
    h.run_steps(3);
    assert_eq!(h.state().shell.home.view, ecad_app::shell::home::View::Learn);
    assert!(h.query_all_by_label("Quick start").any(|n| n.rect().left() > 600.0), "Help, at the quick start: its title over the text");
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

/// What's new reads areas and their changes from the files of a release, each area once, as plain sentences.
#[test]
fn whats_new_reads_areas_and_changes() {
    use ecad_app::shell::whats_new::{parse, releases};
    let rows: &[(&str, &[(&str, &[&str])])] = &[
        ("## Files\n\n- **Open** uses the `system` dialog.\n- Save says so.\n", &[("Files", &["Open uses the system dialog.", "Save says so."])]),
        ("- Before any area.\n## A\n- one\n## Empty\nprose\n", &[("", &["Before any area."]), ("A", &["one"])]),
        // A change goes on over its lines, and a link is its words, wherever a line ends.
        (
            "## A\n- The **length\n  at the slash** hides. See [Change\n  a list](../a.md#b).\n- two\n\nprose\n",
            &[("A", &["The length at the slash hides. See Change a list.", "two"])],
        ),
        // An area of several files is one: what is right under it first, then its parts, each once.
        (
            "## A\n- one\n### Part\n- in it\n## B\n- b\n## A\n- two\n### Part\n- in it too\n",
            &[("A", &["one", "two", "in it", "in it too"]), ("B", &["b"])],
        ),
        ("", &[]),
    ];
    for (text, want) in rows {
        let read: Vec<(String, Vec<String>)> = parse(text).iter().map(|a| (a.name.clone(), a.changes().map(str::to_string).collect())).collect();
        let want: Vec<_> = want.iter().map(|(n, c)| ((*n).to_string(), c.iter().map(|s| (*s).to_string()).collect::<Vec<_>>())).collect();
        assert_eq!(read, want, "{text:?}");
    }
    assert!(!releases().is_empty(), "there are changes listed");
    for r in releases() {
        let names: std::collections::BTreeSet<_> = r.areas.iter().map(|a| &a.name).collect();
        assert_eq!(names.len(), r.areas.len(), "{}: an area is there once", r.number);
        for c in r.areas.iter().flat_map(ecad_app::shell::whats_new::Area::changes) {
            assert!(!c.contains("](") && c.ends_with(['.', '?', '!', ')', ':']), "{}: cut short or a raw link: {c}", r.number);
        }
    }
}

/// The newest release is open at its first area and the others are folded; a link in it opens Help, and the roadmap opens in
/// the browser. Pictures in both themes when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn whats_new_opens_the_newest_release_and_folds_the_others() {
    use ecad_app::shell::home::View;
    use ecad_app::shell::whats_new::releases;
    let deltas = crate::common::Deltas::default();
    let mut h = common::harness(common::Opts::new().size(1920.0, 1080.0).sixty().deltas(Some(deltas.clone())).app(new_app()));
    h.state_mut().open_home_at(View::WhatsNew);
    h.run_steps(5);
    let shown = |h: &H, change: &str| h.query_all_by_label_contains(change).next().is_some();
    let first = |r: usize, a: usize| releases()[r].areas[a].changes().next().unwrap().to_string();
    assert!(shown(&h, &first(0, 0)), "the newest release's first area is open");
    assert!(!shown(&h, &first(1, 0)));
    let (older, area) = (releases()[1].number, &releases()[1].areas[0].name);
    for fold in [format!("ecad.home.news.{older}"), format!("ecad.home.news.{older}.{area}")] {
        let fold = |h: &H| h.query_all_by_id(&fold).next().map(|n| n.rect()).unwrap_or_else(|| panic!("no {fold}"));
        h.get_by_id(&format!("ecad.home.news.{older}")).scroll_to_me();
        h.run_steps(8);
        let at = fold(&h).left_center() + vec2(40.0, 0.0);
        h.event(eframe::egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            let button = eframe::egui::PointerButton::Primary;
            h.event(eframe::egui::Event::PointerButton { pos: at, button, pressed, modifiers: Default::default() });
        }
        h.run_steps(4);
    }
    assert!(shown(&h, &first(1, 0)), "{older}, {area}");
    if let Some(out) = crate::pages::project_panel::shots() {
        for (theme, name) in [(ecad_widgets::Theme::LIGHT, "light"), (ecad_widgets::Theme::DARK, "dark")] {
            h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
            h.run_steps(6);
            drop(crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("news-older-{name}.png"))));
        }
    }
    h.state_mut().files.open_web = |a| {
        assert!(a.as_str().ends_with("/docs/roadmap.md"), "{}", a.as_str());
        Err(std::io::Error::other("no browser here"))
    };
    h.get_by_id("ecad.home.roadmap").scroll_to_me();
    h.run_steps(8);
    h.get_by_id("ecad.home.roadmap").click();
    h.run_steps(4);
    assert!(h.query_all_by_label_contains("no browser here").next().is_some(), "the roadmap was asked for");
}

/// Copy details takes what About ECAD shows of the build and the system and nothing of where projects are kept; a link asks
/// for its address, and a licence opens. Pictures in both themes when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn about_copies_its_details_and_opens_links_and_licences() {
    use ecad_app::shell::home::View;
    let deltas = crate::common::Deltas::default();
    let mut h = common::harness(common::Opts::new().size(1920.0, 1080.0).sixty().deltas(Some(deltas.clone())).app(new_app()));
    h.state_mut().open_home_at(View::About);
    h.run_steps(5);
    if let Some(out) = crate::pages::project_panel::shots() {
        for (theme, name) in [(ecad_widgets::Theme::LIGHT, "light"), (ecad_widgets::Theme::DARK, "dark")] {
            h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
            h.run_steps(6);
            drop(crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("about-{name}.png"))));
        }
    }
    h.get_by_id("ecad.home.about.copy").click();
    let mut copied = None;
    for _ in 0..4 {
        h.step();
        copied = copied.or(h.output().platform_output.commands.iter().find_map(|c| match c {
            eframe::egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        }));
    }
    let copied = copied.expect("the details are copied");
    let line = ecad_app::shell::title_bar::build_line();
    assert!(copied.starts_with(&format!("Version: {line}\nBuilt on: 20")), "{copied}");
    let folder = ecad_app::text::label("Projects folder");
    assert!(!copied.contains(folder), "{copied}");
    h.state_mut().files.open_web = |a| Err(std::io::Error::other(format!("asked for {}", a.as_str())));
    for (id, address) in [
        ("github", "https://github.com/convyares-FCSL/ecadcraft"),
        ("discord", ecad_app::shell::web::DISCORD),
        ("roadmap", "https://github.com/convyares-FCSL/ecadcraft/blob/dev/docs/roadmap.md"),
    ] {
        h.get_by_id(&format!("ecad.home.about.{id}")).click();
        h.run_steps(4);
        let asked = format!("asked for {address}");
        assert!(h.query_all_by_label_contains(&asked).next().is_some(), "{id}");
    }
    let height = |h: &H| h.get_by_id("ecad.home.licence.1").rect().top();
    let before = height(&h);
    h.get_by_id("ecad.home.licence.0").click();
    h.run_steps(4);
    assert!(height(&h) > before + 100.0, "the notices stand open over the next licence");
    if let Some(out) = crate::pages::project_panel::shots() {
        drop(crate::canvas::mouse::shot(&h, &deltas, &out.join("about-notices-dark.png")));
    }
}

/// About ECAD lists what the program holds from others, and shows the texts of the one picked; without the list, or with one
/// that is cut off, it says so. Pictures in both themes when `ECAD_TESTER_SHOTS` names a folder, of the list named by
/// `ECAD_TESTER_LICENCES` when there is one.
#[test]
fn about_lists_what_the_program_holds_from_others() {
    use ecad_app::shell::home::View;
    const LIST: &str = include_str!("licences.txt");
    let about = |h: &mut H, read: fn() -> std::io::Result<String>| {
        h.state_mut().set_home(false);
        h.run_steps(3);
        h.state_mut().files.licences = read;
        h.state_mut().open_home_at(View::About);
        h.run_steps(5);
    };
    let deltas = crate::common::Deltas::default();
    let mut h = common::harness(common::Opts::new().size(1920.0, 1080.0).sixty().deltas(Some(deltas.clone())).app(new_app()));
    about(&mut h, || Err(std::io::ErrorKind::NotFound.into()));
    assert!(h.query_all_by_label_contains("without the list").next().is_some());
    about(&mut h, || Ok(LIST[..LIST.find("===== TEXT 6").unwrap()].to_string()));
    assert!(h.query_all_by_label_contains("can't be read").next().is_some(), "a text is missing");
    about(&mut h, || Ok(LIST.to_string()));
    let text = |h: &H, name: &str| h.query_all_by_label(name).any(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::MultilineTextInput);
    assert!(!text(&h, "by-hand 1.0.0"));
    h.get_by_id("ecad.home.about.others.1").click();
    h.run_steps(4);
    assert!(text(&h, "by-hand 1.0.0"), "the texts of the one picked");
    assert!(h.query_by_label("https://example.com/by-hand").is_some(), "where it is from");
    h.run_steps(30);
    let bottom = h.query_all_by_label("by-hand 1.0.0").map(|n| n.rect().bottom()).fold(0.0, f32::max);
    assert!(bottom < 1010.0, "they are brought into view: {bottom}");
    h.get_by_id("ecad.home.about.others.1").click();
    h.run_steps(4);
    assert!(!text(&h, "by-hand 1.0.0"), "picked again, it closes");
    if let Some(out) = crate::pages::project_panel::shots() {
        about(&mut h, || std::env::var("ECAD_TESTER_LICENCES").map_or_else(|_| Ok(LIST.to_string()), std::fs::read_to_string));
        h.get_by_id("ecad.home.about.others.3").click();
        for (theme, name) in [(ecad_widgets::Theme::LIGHT, "light"), (ecad_widgets::Theme::DARK, "dark")] {
            h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
            h.run_steps(30);
            drop(crate::canvas::mouse::shot(&h, &deltas, &out.join(format!("about-licences-{name}.png"))));
        }
    }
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
    h.state_mut().files.open_web = |a| Err(std::io::Error::other(format!("asked for {}", a.as_str())));
    h.get_by_id("ecad.help.discord").click();
    h.run_steps(4);
    let asked = format!("asked for {}", ecad_app::shell::web::DISCORD);
    assert!(h.query_all_by_label_contains(&asked).next().is_some(), "the ? menu opens Discord");
}

#[test]
fn the_open_projects_card_goes_back_to_its_page_or_to_its_checks() {
    use ecad_app::shell::home::{AT_CHECKS, OPEN_PROJECT};
    use ecad_app::shell::{Tab, Workspace};
    let mut h = home();
    let tmp = crate::common::Tmp::new("home-card-steps");
    let path = crate::checks::ui::demo_file(&tmp.0);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(4);
    for (button, workspace, tab) in [(OPEN_PROJECT, Workspace::Draw, None), (AT_CHECKS, Workspace::Release, Some(Tab::Checks))] {
        h.state_mut().set_workspace(Workspace::Devices);
        h.state_mut().set_home(true);
        h.run_steps(6);
        h.get_by_id(button).click();
        h.run_steps(6);
        assert!(!h.state().home_shown(), "{button}: Home closes");
        assert_eq!(h.state().shell.state.workspace, workspace, "{button}: workspace");
        if let Some(tab) = tab {
            assert_eq!(h.state().shell.state.tab(), tab, "{button}: tab");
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

/// The mark in the title bar and the window have an icon to show, at every size.
#[test]
fn the_icon_is_in_the_program() {
    let (rgba, [w, h]) = ecad_app::shell::brand::window_icon().expect("the window's icon is read");
    assert_eq!((w, h, rgba.len()), (256, 256, 256 * 256 * 4));
}

#[test]
#[ignore = "takes a picture to look at: set ECAD_TESTER_SHOTS to a folder"]
fn about_picture() {
    let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas: crate::canvas::mouse::Deltas = Default::default();
    let mut h = crate::canvas::mouse::harness_with(Some(deltas.clone()));
    for (w, height) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        for theme in ["dark", "light"] {
            h.state_mut().theme_command(&format!("ui.theme {theme}"));
            h.set_size(vec2(w, height));
            h.state_mut().set_home(true);
            h.state_mut().shell.home.view = ecad_app::shell::home::View::About;
            h.run_steps(8);
            let name = format!("about-{theme}-{w}.png");
            assert!(crate::canvas::mouse::shot(&h, &deltas, &dir.join(name)).is_some(), "no picture");
        }
    }
}
