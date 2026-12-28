//! What the window says for a moment, in plain words and in the room there is: opening after a crash or beside another
//! window, a paste's answer in a list, a new project's file, and the page numbers of the project that is open.

use ecad_app::shell::Workspace;
use ecad_app::shell::app::App;
use eframe::egui::{Key, Modifiers, accesskit};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::canvas::mouse::harness_with;

type H = Harness<'static, App>;

fn temp(name: &str) -> tempfile::TempDir {
    tempfile::Builder::new().prefix(&format!("ecad-messages-{name}-")).tempdir().unwrap()
}

/// A window with a project in its own file, `name`, in `dir`.
fn with_file(dir: &std::path::Path, name: &str) -> (H, String) {
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    new_project(&mut h, dir, name);
    (h, dir.join(format!("{name}.ecadproj")).display().to_string())
}

fn new_project(h: &mut H, dir: &std::path::Path, name: &str) {
    h.state_mut().ask_new_project();
    let d = h.state_mut().shell.home.new.as_mut().unwrap();
    d.name = name.into();
    d.folder = dir.display().to_string();
    h.state_mut().create_new_project();
    assert!(crate::common::saved_and_opened(h), "the new project has its file");
}

fn wire(h: &mut H, y: f64) {
    h.state_mut().cad.run("wire", json!({"points": [[0, y], [40, y]], "join": false})).unwrap();
}

/// After a crash the window says how many changes were put back, with nothing to answer, and it goes by itself.
#[test]
fn opening_after_a_crash_says_only_what_was_put_back() {
    let dir = temp("crash");
    let (mut h, path) = with_file(dir.path(), "Panel");
    h.state_mut().write_rest().unwrap();
    for i in 0..3 {
        wire(&mut h, 10.0 * f64::from(i));
    }
    // The process ends here: the window is dropped, and its lock file is left with what it wrote in it.
    drop(h);
    std::fs::write(format!("{path}.lock"), "ecad 0.0.0, process 1, since 2000-01-01 00:00:00 UTC").unwrap();
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    assert!(h.state().notice().is_none(), "nothing to answer: {:?}", h.state().notice());
    assert_eq!(h.state().intent_text(), "ECAD stopped before it had finished saving. Your last 3 changes were put back.");
    let said = h.state().cad.session.log.join("\n");
    for word in ["transaction", "lock", "process", "session"] {
        assert!(!said.contains(word), "the command window speaks of a {word}: {said}");
    }
    h.run_steps((60.0 * (ecad_app::shell::intent::RESULT_SECONDS + 1.0)) as usize);
    assert_eq!(h.state().intent_text(), "", "it goes by itself");
}

/// A project another window has open says so in the same way, and is read-only.
#[test]
fn a_project_open_in_another_window_says_so_without_a_question() {
    let dir = temp("second");
    let (h, path) = with_file(dir.path(), "Panel");
    let mut second = harness_with(None);
    second.state_mut().close_project();
    second.state_mut().open_project(&path).unwrap();
    second.run_steps(3);
    assert!(second.state().notice().is_none(), "nothing to answer: {:?}", second.state().notice());
    assert_eq!(second.state().intent_text(), "Opened read-only: another window has this project open. Save As can save a copy.");
    assert!(second.state_mut().status().unwrap().file.read_only.is_some());
    drop(h);
}

/// Where the bottom bar shows no page, what it says has the whole bar.
#[test]
fn a_list_s_answer_has_the_empty_room_of_the_bottom_bar() {
    let mut h = harness_with(None);
    h.state_mut().set_workspace(Workspace::Terminals);
    h.run_steps(3);
    let words = "14 rows pasted into -X1: 12 positions changed, 2 not changed because the drawing has wires on them already, and no row was left out";
    h.state_mut().ribbon.said = Some(words.into());
    h.run_steps(2);
    let bar = h.state().shell.slots.unwrap().status;
    let shown = h.get_all_by_label(words).map(|n| n.rect()).find(|r| bar.contains(r.center())).expect("the bar says it");
    let font = ecad_widgets::fonts::font(&h.ctx, ecad_widgets::tokens::ui_type::SMALL);
    let alone = h.ctx.fonts_mut(|f| f.layout_no_wrap(words.into(), font, eframe::egui::Color32::BLACK).size().x);
    assert!(shown.width() >= alone - 1.0, "{} of {alone} px", shown.width());
}

/// A new project's file is said by itself, not under the name of the tool used last in the project before.
#[test]
fn a_new_project_s_file_is_not_headed_by_the_last_tool() {
    let dir = temp("new");
    let (mut h, _) = with_file(dir.path(), "One");
    h.state_mut().submit_command("wire");
    h.run_steps(2);
    for p in ["0,0", "40,0"] {
        h.state_mut().submit_command(p);
        h.run_steps(1);
    }
    h.key_press_modifiers(Modifiers::NONE, Key::Enter);
    h.run_steps(3);
    assert!(h.state().intent_text().starts_with("Wire: "), "the wire is said: {:?}", h.state().intent_text());
    new_project(&mut h, dir.path(), "Two");
    let path = dir.path().join("Two.ecadproj").display().to_string();
    assert_eq!(h.state().intent_text(), format!("Saved to {path}."));
}

/// The page numbers in the bottom bar are those of the project that is open.
#[test]
fn a_new_project_s_bar_shows_its_own_pages() {
    let dir = temp("pages");
    let file = crate::checks::ui::demo_file(dir.path());
    let (mut h, _) = with_file(dir.path(), "First");
    // The list of pages was read as many times in the project before as it will be in the new one.
    let reads = h.state().panel.rebuilds;
    h.state_mut().close_project();
    h.state_mut().open_project(&file).unwrap();
    h.run_steps(5);
    h.state_mut().panel.rebuilds = reads;
    h.run_steps(2);
    let pages = |h: &H| {
        let bar = h.state().shell.slots.unwrap().status;
        let of = |n: &egui_kittest::Node<'_>| n.accesskit_node().role() == accesskit::Role::Button && bar.contains(n.rect().center());
        h.query_all_by_label_contains("Page ").filter(of).filter_map(|n| n.accesskit_node().label()).collect::<Vec<_>>()
    };
    assert!(!pages(&h).is_empty(), "the demo's pages are in the bar");
    new_project(&mut h, dir.path(), "One page");
    assert_eq!((h.state().panel.rebuilds, h.state().book_place()), (reads, (1, 1)));
    assert_eq!(pages(&h), Vec::<String>::new(), "one page, and it is the one shown");
}
