//! Home: a greyed row says why when hovered, and the Recent row of the open project counts its pages as
//! they are now, not as they were when it was last saved.

use crate::pages::project_panel::new_app;
use ecad_app::shell::app::App;
use eframe::egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn home() -> H {
    let mut h = Harness::builder()
        .with_context_setup(cadcraft_ui_egui::framework::install_headless)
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
    for (row, why) in [("Import…", "DWG import is not built yet."), ("Report a bug", "there is no place to send a report to yet.")] {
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

/// Help's search finds a word in a guide's text, not only in its title.
#[test]
fn help_search_finds_a_word_in_the_guide_text() {
    let mut h = home();
    h.state_mut().shell.home.view = ecad_app::shell::home::View::Learn;
    h.state_mut().shell.home.search = "enclosure".into();
    h.run_steps(4);
    assert!(h.query_by_label("ecad.help.guide.panel-layout").is_some(), "the panel layout guide, by its text");
    assert!(h.query_by_label("ecad.help.guide.quick-start").is_none(), "a guide without the word is left out");
}
