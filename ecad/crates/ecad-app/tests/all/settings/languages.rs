//! The interface language: the choice is kept and resolved, and ECAD's own panels (not only
//! CADCraft's drawing area) are drawn in the language chosen.

use ecad_app::languages::Language;
use ecad_app::reports::panel::Tab;
use ecad_app::settings::Section;
use ecad_app::shell::state::ShellState;
use eframe::egui;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::canvas::mouse::{harness_with, head};

#[test]
fn the_language_choice_is_kept_and_auto_follows_the_computer_when_ecad_has_its_language() {
    let mut s = ShellState::default();
    assert_eq!(s.language, Language::Auto);
    s.language = Language::German;
    let (back, why) = ShellState::from_stored(Some(&s.to_stored()));
    assert_eq!((back.language, why), (Language::German, None));
    // A code this version does not know reads as Auto, and the rest of the state survives.
    let stored = s.to_stored().replace("\"de\"", "\"xx\"");
    let (back, why) = ShellState::from_stored(Some(&stored));
    assert_eq!((back.language, back.theme, why), (Language::Auto, s.theme, None));

    let tags = |t: &[&str]| t.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(Language::Auto.resolve(&tags(&["de_AT.UTF-8"])), Language::German);
    assert_eq!(Language::Auto.resolve(&tags(&["es-ES", "fr-CA"])), Language::French, "the first language ECAD has");
    assert_eq!(Language::Auto.resolve(&tags(&["es-ES"])), Language::English);
    assert_eq!(Language::French.resolve(&tags(&["de-DE"])), Language::French, "a chosen language is kept");
}

#[test]
fn ecad_panels_are_drawn_in_the_chosen_language_and_the_project_is_untouched() {
    let mut h = harness_with(None);
    h.state_mut().set_cad_chrome(false);
    h.state_mut().open_settings(Section::Display);
    h.run_steps(3);
    // Settings ▸ Appearance is ECAD's own panel, drawn outside CADCraft's drawing area.
    assert!(h.query_by_label("Langue").is_none() && h.query_by_label("Language").is_some(), "English first");
    let before = head(&mut h);
    h.state_mut().language_command("ui.language fr");
    h.run_steps(3);
    assert_eq!(h.state().shell_state().language, Language::French);
    assert!(h.query_by_label("Langue").is_some(), "the Language card's title in French");
    assert!(h.state().developer.reply.iter().any(|l| l.contains("Français")), "{:?}", h.state().developer.reply);
    assert_eq!(head(&mut h), before, "choosing a language records nothing in the project");
    h.state_mut().language_command("ui.language xx");
    assert_eq!(h.state().shell_state().language, Language::French, "an unknown code changes nothing");
    h.state_mut().language_command("ui.language en");
    h.run_steps(3);
    assert!(h.query_by_label("Langue").is_none() && h.query_by_label("Language").is_some());
}

/// Every word on screen (accessible names and painted text) that is an English message translated
/// differently in `language`.
fn english_left(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, language: &str) -> Vec<String> {
    use std::collections::HashMap;
    // Painted words too (the strip's and the rail's labels are painted, not widgets).
    fn painted(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| painted(s, out)),
            _ => {}
        }
    }
    // The project's own name is the person's text, not a message.
    let name = h.state_mut().status().map(|s| s.name).unwrap_or_default();
    let shown: HashMap<&str, &str> = ecad_app::text::messages(language).into_iter().collect();
    // English → whether every id carrying it has a text of its own in `language`.
    let mut english: HashMap<&str, bool> = HashMap::new();
    for (id, en) in ecad_app::text::messages("en") {
        let differs = shown.get(id).is_some_and(|f| f != &en);
        english.entry(en).and_modify(|d| *d &= differs).or_insert(differs);
    }
    let mut words: Vec<String> = h.query_all_by_label_contains("").filter_map(|n| n.accesskit_node().label()).collect();
    h.output().shapes.iter().for_each(|c| painted(&c.shape, &mut words));
    let mut left: Vec<String> = words.into_iter().filter(|l| *l != name && english.get(l.as_str()).copied().unwrap_or(false)).collect();
    left.sort();
    left.dedup();
    left
}

#[test]
fn the_screens_shown_in_french_and_german_leave_no_english_message_untranslated() {
    use ecad_app::shell::tool_strip::GROUPS;
    use ecad_app::text;
    for language in ["fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().set_cad_chrome(false);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(3);
        let shown = |english: &str| text::scope(language, || text::label(english).to_string());
        let mut seen = vec![("frame", english_left(&mut h, language))];
        // The groups the schematic page shows; the panel layout page's follow below.
        for g in GROUPS.iter().skip(1) {
            let Some(at) = h.query_by_label(&shown(g.label)).map(|n| n.rect().center()) else { continue };
            for _ in 0..2 {
                h.hover_at(at);
                h.run_steps(3);
            }
            seen.push((g.label, english_left(&mut h, language)));
        }
        // A panel layout page: its strip has the panel groups (rail, trunking, cut-out …).
        let run = |h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, cmd: &str, params: serde_json::Value| {
            let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
            h.run_steps(3);
            v
        };
        let coil = run(&mut h, "place", serde_json::json!({"symbol": "coil", "at": [100, 100]}))["device"].clone();
        run(&mut h, "setprop", serde_json::json!({"device": coil, "key": "location", "value": "+CP1"}));
        run(&mut h, "newpage", serde_json::json!({"location": "+CP1"}));
        assert!(h.state_mut().on_panel_page(), "a panel layout page is shown");
        let mut panel_groups = 0;
        for g in GROUPS.iter().skip(1) {
            let Some(at) = h.query_by_label(&shown(g.label)).map(|n| n.rect().center()) else { continue };
            panel_groups += 1;
            for _ in 0..2 {
                h.hover_at(at);
                h.run_steps(3);
            }
            seen.push((g.label, english_left(&mut h, language)));
        }
        assert!(panel_groups > 0, "{language}: the panel layout page's groups are drawn");
        h.hover_at(egui::pos2(900.0, 500.0));
        h.run_steps(2);
        h.get_by_label(&shown(ecad_app::shell::title_bar::FILE_MENU)).click();
        h.run_steps(3);
        seen.push(("project menu", english_left(&mut h, language)));
        h.state_mut().open_new_page_picker(None, false, None, None);
        h.run_steps(3);
        seen.push(("+ page", english_left(&mut h, language)));
        for section in Section::ALL.into_iter().chain([Section::TextStyles, Section::Developer]) {
            h.state_mut().open_settings(section);
            h.run_steps(3);
            seen.push(("settings", english_left(&mut h, language)));
        }
        let left: Vec<_> = seen.into_iter().filter(|(_, l)| !l.is_empty()).collect();
        assert!(left.is_empty(), "English left on {language} screens: {left:#?}");
    }
}

/// Project ▸ Reports on the demo project, so every report's preview has rows and column headings: the
/// list, the preview and the right panel are in the language shown, the CSV headings stay English.
#[test]
fn the_reports_list_and_previews_leave_no_english_message_untranslated() {
    const DEMO: &str = include_str!("../../../../../examples/demo/commands.jsonl");
    let dir = std::env::temp_dir().join(format!("ecad-languages-reports-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let path = crate::checks::ui::demo_file(&dir);
    for language in ["fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().set_cad_chrome(false);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.state_mut().reports_view();
        h.run_steps(4);
        let mut seen = Vec::new();
        for tab in [Tab::Bom, Tab::TerminalBlocks, Tab::Cables, Tab::Wires] {
            h.state_mut().dialogs.reports.as_mut().unwrap().tab = tab;
            h.run_steps(4);
            let table = h.state().dialogs.reports.as_ref().unwrap().table().clone();
            assert!(!table.rows.is_empty(), "{tab:?} has rows on the demo");
            // A heading with no message would not be caught as English left: each is translated (in one
            // language at least, as "Page" and "Type" are French words too).
            let english = |h: &str| ["fr", "de"].into_iter().all(|l| ecad_app::text::scope(l, || ecad_app::text::label(h) == h));
            let mut left: Vec<String> = table.headers.iter().filter(|h| english(h)).map(|h| h.to_string()).collect();
            // The demo's own words (a device's function text) are project data, and so is a description the project
            // takes from its defaults (a PE terminal's is its symbol's name).
            let default_words = |w: &str| ecad_electrical::symbols::catalogue::STARTERS.iter().any(|s| s.name == w);
            left.extend(english_left(&mut h, language).into_iter().filter(|w| !DEMO.contains(&format!("\"{w}\"")) && !default_words(w)));
            seen.push((tab, left));
        }
        let left: Vec<_> = seen.into_iter().filter(|(_, l)| !l.is_empty()).collect();
        assert!(left.is_empty(), "English left on {language} Reports: {left:#?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_strip_and_the_rail_grow_so_their_labels_fit_in_french_and_german() {
    for language in ["en", "fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().set_cad_chrome(false);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(3);
        let slots = h.state().shell.slots.expect("laid out");
        let bars: Vec<egui::Rect> = slots.tool_strip.into_iter().chain([slots.rail]).collect();
        let (mut texts, mut marks) = (Vec::new(), Vec::new());
        // Labels, and the flyouts' corner marks (small triangles).
        fn painted(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>, marks: &mut Vec<egui::Rect>) {
            match shape {
                egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
                egui::Shape::Path(p) if p.points.len() == 3 => marks.push(egui::Rect::from_points(&p.points)),
                egui::Shape::Vec(v) => v.iter().for_each(|s| painted(s, out, marks)),
                _ => {}
            }
        }
        h.output().shapes.iter().for_each(|c| painted(&c.shape, &mut texts, &mut marks));
        marks.retain(|m| bars.iter().any(|b| b.contains(m.center())));
        assert!(!marks.is_empty(), "{language}: the strip's groups carry their corner marks");
        let mut inside = 0;
        for (text, r) in &texts {
            let Some(bar) = bars.iter().find(|b| b.contains(r.center())) else { continue };
            inside += 1;
            assert!(r.left() >= bar.left() && r.right() <= bar.right(), "{language}: {text:?} ({r:?}) runs out of its bar ({bar:?})");
            // The glyphs' own box, not the galley's line height: a mark beside a label must not touch it.
            let ink = egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + 2.0), egui::pos2(r.right(), r.bottom() - 2.0));
            assert!(!marks.iter().any(|m| m.expand(1.0).intersects(ink)), "{language}: {text:?} ({r:?}) touches a flyout's corner mark");
        }
        assert!(inside > 0, "{language}: the strip and the rail paint their labels");
    }
}

#[test]
fn the_book_foot_keeps_every_button_in_french_and_german() {
    use ecad_app::pages::project_panel::{NEW_FOLDER, NEW_PAGE};
    use ecad_app::text;
    for language in ["fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().set_cad_chrome(false);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.state_mut().shell.state.left.tab = ecad_app::shell::state::LeftTab::Pages;
        h.run_steps(4);
        let panel = h.state().shell.slots.and_then(|s| s.panel).expect("the Book is open");
        // Every word painted in the panel's foot is whole and inside what is shown of it.
        let mut shown = Vec::new();
        for c in &h.output().shapes {
            if let egui::Shape::Text(t) = &c.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                if panel.contains(r.center()) && r.top() > panel.bottom() - 100.0 {
                    assert!(c.clip_rect.expand(0.5).contains_rect(r), "{language}: {:?} is cut ({r:?} in {:?})", t.galley.text(), c.clip_rect);
                    shown.push(t.galley.text().to_string());
                }
            }
        }
        for english in [NEW_PAGE, NEW_FOLDER] {
            let words = text::scope(language, || text::label(english).to_string());
            assert!(shown.contains(&words), "{language}: the foot shows {words:?}: {shown:?}");
        }
    }
}

/// The UI kit's translator is ECAD's catalog alone: a heading already in German ("Last", the electrical
/// load) is not taken for CADCraft's English "Last" and shown as "Letzter".
#[test]
fn the_ui_kit_does_not_translate_a_german_word_again() {
    let mut h = harness_with(None);
    h.state_mut().language_command("ui.language de");
    h.run_steps(3);
    let ctx = h.ctx.clone();
    let shown = ecad_app::text::scope("de", || ecad_widgets::i18n::t(&ctx, "Last").to_string());
    assert_eq!(shown, "Last");
    let yes = ecad_app::text::scope("de", || ecad_widgets::i18n::t(&ctx, "yes").to_string());
    assert_ne!(yes, "yes", "the kit's own words still come from the catalog");
}

/// A table kept between frames (Settings ▸ Standards) follows a change of language: its column headings are read
/// in the language shown each time they are drawn, not when the table was made.
#[test]
fn a_table_shown_before_a_language_change_follows_it() {
    use eframe::egui::accesskit::Role;
    let mut h = harness_with(None);
    h.state_mut().set_cad_chrome(false);
    h.state_mut().open_settings(Section::Standards);
    h.run_steps(4);
    let headings = |h: &egui_kittest::Harness<'static, ecad_app::shell::app::App>| -> Vec<String> {
        h.query_all(egui_kittest::kittest::By::new().role(Role::ColumnHeader)).filter_map(|n| n.accesskit_node().label()).collect()
    };
    let english = headings(&h);
    assert!(!english.is_empty(), "the table has headings");
    h.state_mut().language_command("ui.language de");
    h.run_steps(4);
    let german = headings(&h);
    let want: Vec<String> = english.iter().map(|t| ecad_app::text::scope("de", || ecad_app::text::label(t).to_string())).collect();
    assert_eq!(german, want, "the headings in German, from {english:?}");
    assert_ne!(german, english, "some heading is translated");
}
