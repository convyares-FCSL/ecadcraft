//! Long lists on the demo project: with the room a short window leaves, the Devices list shows pages and a page
//! bar, PageDown turns the page while the pointer is over it, and the setting Scroll takes the bar away. With
//! `ECAD_TESTER_SHOTS` set, writes screenshots of the page bar.

use crate::canvas::mouse::{Collect, Deltas};
use crate::pages::project_panel::rev3_app as new_app;
use ecad_app::shell::ListsView;
use ecad_app::shell::app::App;
use ecad_app::shell::state::LongLists;
use eframe::egui::{self, Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, App>;

fn demo(deltas: Deltas, size: egui::Vec2, tag: &str) -> (tempfile::TempDir, H) {
    let mut h = Harness::builder()
        .with_context_setup(ecad_app::shell::runtime::install_headless)
        .with_size(size)
        .with_step_dt(1.0 / 60.0)
        .renderer(Collect(deltas))
        .build_ui_state(
            |ui, t: &mut App| {
                let r = ui.ctx().content_rect();
                ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
                    ui.set_clip_rect(r);
                    t.logic(&ui.ctx().clone());
                    t.ui(ui);
                });
            },
            new_app(),
        );
    h.run_steps(5);
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-paging-{tag}-")).tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    (tmp, h)
}

#[test]
fn a_long_list_shows_pages_and_a_page_bar_until_the_setting_says_scroll() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone(), vec2(1500.0, 520.0), "pages");
    assert!(h.query_by_label_contains("Page 1 of").is_some(), "the Devices list is longer than its room: a page bar");
    crate::pages::project_panel::take(&h, &deltas, "lang-lists-pages-1.png");
    h.event(egui::Event::PointerMoved(egui::pos2(700.0, 300.0)));
    h.run_steps(2);
    h.key_press(Key::PageDown);
    h.run_steps(3);
    assert!(h.query_by_label_contains("Page 2 of").is_some(), "PageDown turns the page");
    crate::pages::project_panel::take(&h, &deltas, "lang-lists-pages-2.png");
    h.state_mut().long_lists_command("ui.longlists scroll");
    h.run_steps(3);
    assert!(h.query_by_label_contains("Page 2 of").is_none(), "Scroll has no page bar");
    assert_eq!(h.state().shell.state.long_lists, LongLists::Scroll);
}

/// A default gone to is on the page shown, also when its row was picked already and the list has been turned since.
#[test]
fn a_default_gone_to_turns_the_list_to_its_page() {
    let (_tmp, mut h) = demo(Deltas::default(), vec2(1500.0, 520.0), "goto");
    h.state_mut().open_standard(None);
    h.run_steps(4);
    let v = &h.state().settings.standards;
    let last = v.table.view.visible_keys().last().copied();
    let key = ecad_drawing_style::REGISTRY.entries().map(|e| e.key).find(|k| v.defaults.key_of(k) == last).unwrap();
    let shown = |h: &H| {
        let rows = h.query_all_by_role(egui::accesskit::Role::Row);
        rows.into_iter().any(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
    };
    for again in [false, true] {
        h.state_mut().open_standard(Some(key));
        h.run_steps(4);
        assert!(shown(&h), "again: {again}");
        // The list of topics beside it, at the left, has pages of its own.
        h.query_all_by_label("Page 1").max_by(|a, b| a.rect().left().total_cmp(&b.rect().left())).unwrap().click();
        h.run_steps(4);
        assert!(!shown(&h), "the first page has not got the row");
    }
}

/// The scrolling areas screens may still build themselves, by file and how many, each with why it is not a list of
/// rows: a form or a page of mixed content, a gallery of tiles, a grid, a text, or a dialog's body. A list of rows
/// goes through `ecad_widgets::paging` (or the table), so the setting "Long lists" decides how every one of them
/// is shown.
const SCROLLS: &[(&str, usize, &str)] = &[
    ("agent/panel.rs", 1, "the agent's conversation"),
    ("developer/debugger.rs", 2, "the debugger's views and its trail: dumps of text and values"),
    ("developer/mod.rs", 2, "the command reply and the inspector's dump"),
    ("history/merge_dialog.rs", 1, "a dialog body: each conflict is a block of its own height"),
    ("history/panel.rs", 1, "the panel body: cards and sections of different heights, its changes held to a few by Show more"),
    ("history/release_dialog.rs", 1, "a dialog body: check groups of different heights"),
    ("inspector/mod.rs", 2, "a panel's form"),
    ("inspector/part_pick.rs", 1, "the pick list that drops under a field as one types: it follows the keys, as a combo box does"),
    ("library/browser.rs", 1, "a gallery of symbol tiles under group names"),
    ("library/review.rs", 1, "a grid of the review's rows in the drawer"),
    ("library/view.rs", 1, "a panel's form"),
    ("panels/mod.rs", 1, "a page of three panels in a low window: a list, a picture and a list, each list paged by the table"),
    ("panels/questions_from_3d.rs", 1, "a dialog body: questions that wrap, under headings, with folded lists below"),
    ("publish/mod.rs", 2, "a gallery of page tiles; the right panel's form"),
    ("settings/mod.rs", 2, "a settings page: a form; the sixteen pages under two headings, which scroll in a short window"),
    ("settings/pages.rs", 1, "a form"),
    ("settings/project.rs", 1, "two forms"),
    ("settings/standards.rs", 1, "the fields of one style beside its table: a form"),
    ("settings/page.rs", 1, "a page of settings: lines of different heights, those out of view not drawn"),
    ("shell/connector.rs", 2, "the connector types as chips under group names; the pins of one connector, 64 at most, typed in place"),
    ("shell/help.rs", 1, "a guide's text"),
    ("shell/help/topics.rs", 1, "a gallery of topic tiles, nine of them"),
    ("shell/home.rs", 1, "Home: a page of cards"),
    ("shell/home/about.rs", 1, "a licence's text"),
    ("shell/report_problem.rs", 1, "a report's text, as it would be sent"),
    ("shell/sure.rs", 1, "a question's text: what changes, a sentence each"),
    ("shell/symbol_library.rs", 1, "a gallery of symbol tiles under type headings, as the Library's browser"),
    ("shell/table_editor.rs", 1, "a dialog's rows of text boxes, edited in place and capped at a few dozen"),
    ("simulation/steps.rs", 1, "a test's steps: sentences that wrap, with fields in them and what was found below, which follow the step at work"),
    ("shell/tool_card.rs", 1, "the tool card's body: a tool's lines of settings, a form, in a card no taller than the page"),
    ("title_blocks/list.rs", 1, "a gallery of title block pictures of different heights, under group names"),
    ("title_blocks/new.rs", 1, "a dialog body: a gallery of title block pictures"),
    ("workspace/detail.rs", 1, "a details pane: a form"),
];

fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// No screen builds its own scrolling list of rows: every `ScrollArea` in the app is one of the named few that are
/// not a list, so a list that is long is shown the way the setting says, in every screen.
#[test]
fn no_screen_builds_its_own_scrolling_list() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    sources(&root, &mut files);
    let mut found: std::collections::BTreeMap<String, usize> = Default::default();
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        let n = text.matches("ScrollArea::").count();
        if n > 0 {
            let name = f.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            found.insert(name, n);
        }
    }
    for (name, n) in &found {
        let allowed = SCROLLS.iter().find(|(f, _, _)| f == name).map_or(0, |(_, n, _)| *n);
        assert!(*n <= allowed, "{name} builds {n} scrolling area(s), {allowed} allowed: a list of rows goes through ecad_widgets::paging");
    }
    for (name, n, why) in SCROLLS {
        assert_eq!(found.get(*name), Some(n), "{name} ({why}) no longer has {n} scrolling area(s): update SCROLLS");
    }
}
