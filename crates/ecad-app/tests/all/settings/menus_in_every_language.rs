//! A menu does the same in every UI language: its words are translated, the command it runs is not.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_app::reports::panel::Tab;
use ecad_app::shell::Workspace;
use ecad_app::shell::state::Companion;
use ecad_model::DeviceId;
use egui_kittest::kittest::Queryable;
use serde_json::json;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo's Reports beside a page in `language`, on `tab` of -X01.
fn reports(language: &'static str, tab: Tab) -> (tempfile::TempDir, H, DeviceId) {
    let tmp = tempfile::Builder::new().prefix("ecad-menu-languages-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let x01 = doc(&mut h).components_tagged("-X01")[0];
    h.state_mut().set_workspace(Workspace::Draw);
    h.state_mut().shell.state.companion = Some(Companion::default());
    h.state_mut().reports_view();
    h.run_steps(4);
    let reports = h.state_mut().dialogs.reports.as_mut().unwrap();
    (reports.tab, reports.strip) = (tab, Some(x01));
    h.run_steps(4);
    (tmp, h, x01)
}

/// Click what reads `english` in English, in the language shown: the one drawn last, so an open menu's.
fn click(h: &mut H, language: &'static str, english: &str) {
    let shown = ecad_app::text::scope(language, || ecad_app::text::label(english).to_string());
    h.get_all_by_label(&shown).last().unwrap().click();
    h.run_steps(4);
}

/// What each item of the Reports window's Accessory menu leaves on -X01, clicked one after another in `language`.
fn accessory_menu_in(language: &'static str) -> Vec<String> {
    let (_tmp, mut h, x01) = reports(language, Tab::TerminalBlocks);
    let mut left = Vec::new();
    for item in ["At start: end stop", "At end: end plate", "Marker on every position", "Remove every marker", "Clear the ends"] {
        click(&mut h, language, "Accessory \u{25be}");
        click(&mut h, language, item);
        let d = doc(&mut h);
        let items = &d.devices()[&x01].device_type.as_strip().unwrap().items;
        let on_it: Vec<_> = items.iter().map(|i| (i.as_accessory(), i.as_block().map(|b| (&b.label, b.marker)))).collect();
        left.push(format!("{on_it:?}"));
    }
    left
}

#[test]
fn the_reports_accessory_menu_places_the_same_in_every_language() {
    let english = accessory_menu_in("en");
    assert!(english.windows(2).all(|w| w[0] != w[1]), "each item changes the strip");
    for language in ["fr", "de"] {
        assert_eq!(accessory_menu_in(language), english, "{language}");
    }
}

#[test]
fn the_parts_lists_last_rating_column_turns_off_in_every_language() {
    for language in ["en", "fr", "de"] {
        let (_tmp, mut h, _) = reports(language, Tab::Bom);
        let columns = |h: &H| h.state().dialogs.reports.as_ref().unwrap().shown_table().headers.len();
        let without = columns(&h);
        let word = ecad_electrical::reports::bom::rating_column_choices()[0].0;
        h.state_mut().cad.run("setdefault", json!({"level": "project", "key": "bom.column.rating", "value": word})).unwrap();
        h.run_steps(4);
        assert!(columns(&h) > without, "{language}: the column is on");
        click(&mut h, language, "Columns \u{25be}");
        click(&mut h, language, "Rating \u{25b8}");
        click(&mut h, language, ecad_electrical::reports::bom::rating_column_choices()[0].1);
        assert_eq!(columns(&h), without, "{language}: the column is off");
    }
}

/// The text of the call that starts at `from`, up to its closing bracket.
fn call(source: &str, from: usize) -> &str {
    let mut depth = 0;
    for (i, c) in source[from..].char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 1 => return &source[from..from + i],
            ')' => depth -= 1,
            _ => {}
        }
    }
    &source[from..]
}

/// Every menu and button runs its command line as written in the code, never from a text the languages translate.
#[test]
fn no_menu_runs_a_translated_command_line() {
    let mut folders = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")];
    let (mut calls, mut translated) = (0, Vec::new());
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path()) {
            if entry.is_dir() {
                folders.push(entry);
                continue;
            }
            let source = std::fs::read_to_string(&entry).unwrap();
            for runs in ["Out::Run(", "ListAction::Run(", ".run_line(", ".run_value(", ".cmdline(", ".cad.run(", ".cad.start(", "session.execute("] {
                for (at, _) in source.match_indices(runs) {
                    calls += 1;
                    let text = call(&source, at);
                    if ["tr!(", "text::label(", "format_id("].iter().any(|t| text.contains(t)) {
                        translated.push(format!("{}: {text})", entry.display()));
                    }
                }
            }
        }
    }
    assert!(calls > 0, "the calls that run a command are found");
    assert!(translated.is_empty(), "{translated:#?}");
}
