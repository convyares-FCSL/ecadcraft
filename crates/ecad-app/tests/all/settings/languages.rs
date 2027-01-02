//! The interface language: the choice is kept and resolved, and ECAD's own panels (not only
//! the page view's drawing area) are drawn in the language chosen.

use ecad_app::languages::Language;
use ecad_app::settings::Section;
use ecad_app::shell::ListsView;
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
    h.state_mut().open_settings(Section::Look);
    h.run_steps(3);
    // Settings ▸ Look is ECAD's own panel, drawn outside the page view's drawing area.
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
pub(crate) fn english_left(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, language: &str) -> Vec<String> {
    use std::collections::HashMap;
    // Painted words too (the strip's and the rail's labels are painted, not widgets).
    fn painted(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| painted(s, out)),
            _ => {}
        }
    }
    // The project's own name is the person's text, not a message; so is what a text box holds (a stored value, as
    // typed), though not its placeholder.
    let name = h.state_mut().status().map(|s| s.name).unwrap_or_default();
    let typed: std::collections::HashSet<String> = h
        .query_all_by_role(egui::accesskit::Role::TextInput)
        .chain(h.query_all_by_role(egui::accesskit::Role::MultilineTextInput))
        .filter_map(|n| n.accesskit_node().value())
        .collect();
    let shown: HashMap<&str, &str> = ecad_app::text::messages(language).into_iter().collect();
    // English → whether every id carrying it has a text of its own in `language`.
    let mut english: HashMap<&str, bool> = HashMap::new();
    for (id, en) in ecad_app::text::messages("en") {
        let differs = shown.get(id).is_some_and(|f| f != &en);
        english.entry(en).and_modify(|d| *d &= differs).or_insert(differs);
    }
    let mut words: Vec<String> = h.query_all_by_label_contains("").filter_map(|n| n.accesskit_node().label()).collect();
    h.output().shapes.iter().for_each(|c| painted(&c.shape, &mut words));
    let mut left: Vec<String> =
        words.into_iter().filter(|l| *l != name && !typed.contains(l) && english.get(l.as_str()).copied().unwrap_or(false)).collect();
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
        crate::common::to_panels(&mut h);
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
        // Opened in the language of the frame, as the app opens it.
        text::scope(language, || h.state_mut().open_new_page(ecad_app::pages::new_page::At::Folder(None)));
        h.run_steps(3);
        seen.push(("New page", english_left(&mut h, language)));
        h.state_mut().dialogs.new_page = None;
        // The picture of the title block in Project info reads as the pages print: in the drawing's language.
        run(
            &mut h,
            "setdefault",
            serde_json::json!({"key": "print.language", "level": "project", "value": if language == "fr" { "french" } else { "german" }}),
        );
        for section in Section::ALL.into_iter() {
            h.state_mut().open_settings(section);
            h.run_steps(3);
            seen.push((section.name(), english_left(&mut h, language)));
        }
        let left: Vec<_> = seen.into_iter().filter(|(_, l)| !l.is_empty()).collect();
        assert!(left.is_empty(), "English left on {language} screens: {left:#?}");
    }
}

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn reports(h: &H) -> &ecad_app::reports::panel::Reports {
    h.state().dialogs.reports.as_ref().expect("the lists")
}

/// The headings of a list's columns, shown or not.
fn titles(list: &impl ecad_widgets::table::TableSource) -> Vec<String> {
    list.columns().iter().map(|c| c.title.to_string()).collect()
}

/// The lists on the demo project, so every list has rows and column headings: each and its right panel are in the language shown, the CSV headings stay English.
#[test]
fn the_reports_list_and_previews_leave_no_english_message_untranslated() {
    let tmp = tempfile::Builder::new().prefix("ecad-languages-reports-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    const DEMO: &str = include_str!("../../../../../examples/demo/commands.jsonl");
    let path = crate::checks::ui::demo_file(&dir);
    for language in ["fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.state_mut().reports_view();
        h.run_steps(4);
        let mut seen = Vec::new();
        for list in [ListsView::Reports, ListsView::PurchaseList, ListsView::TerminalBlocks, ListsView::Cables, ListsView::Wires] {
            h.state_mut().show_list(list);
            h.run_steps(6);
            // A heading with no message would not be caught as English left: each is translated (in one
            // language at least, as "Page" and "Type" are French words too).
            let english = |h: &str| ["fr", "de"].into_iter().all(|l| ecad_app::text::scope(l, || ecad_app::text::label(h) == h));
            let headings: Vec<String> = match list {
                ListsView::TerminalBlocks => titles(&reports(&h).connection_points.source),
                ListsView::Cables => titles(&reports(&h).cables.source),
                ListsView::Wires => titles(&reports(&h).wires.source),
                _ => {
                    assert!(!reports(&h).table().rows.is_empty(), "{list:?} has rows on the demo");
                    reports(&h).table().headers.iter().map(|h| h.to_string()).collect()
                }
            };
            // So are those of the tables the files and the release have.
            let models = ecad_electrical::reports::kept::ReportModels::build(&crate::canvas::mouse::doc(&mut h));
            let tables = [models.terminal_block_table(None).0, models.cable_table(), models.wire_table(), models.wire_type_table(&[])];
            let headings = headings.into_iter().chain(tables.into_iter().flat_map(|t| t.headers).map(str::to_string));
            let mut left: Vec<String> = headings.into_iter().filter(|h| !h.is_empty() && english(h)).collect();
            // The demo's own words (a device's function text) are project data, and so is a description the project
            // takes from its defaults (a PE terminal's is its symbol's name).
            let default_words = |w: &str| ecad_electrical::symbols::catalogue::STARTERS.iter().any(|s| s.name == w);
            left.extend(english_left(&mut h, language).into_iter().filter(|w| !DEMO.contains(&format!("\"{w}\"")) && !default_words(w)));
            seen.push((list, left));
        }
        let left: Vec<_> = seen.into_iter().filter(|(_, l)| !l.is_empty()).collect();
        assert!(left.is_empty(), "English left on {language} Reports: {left:#?}");
    }
}

#[test]
fn the_rails_labels_fit_in_french_and_german() {
    for language in ["en", "fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(3);
        let slots = h.state().shell.slots.expect("laid out");
        let bars = [slots.rail];
        let (mut texts, mut marks) = (Vec::new(), Vec::new());
        // Labels, and marks (small triangles).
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
        assert!(!marks.is_empty(), "{language}: the rail has its marks");
        let mut inside = 0;
        for (text, r) in &texts {
            let Some(bar) = bars.iter().find(|b| b.contains(r.center())) else { continue };
            inside += 1;
            assert!(r.left() >= bar.left() && r.right() <= bar.right(), "{language}: {text:?} ({r:?}) runs out of its bar ({bar:?})");
            // The glyphs' own box, not the galley's line height: a mark beside a label must not touch it.
            let ink = egui::Rect::from_min_max(egui::pos2(r.left(), r.top() + 2.0), egui::pos2(r.right(), r.bottom() - 2.0));
            assert!(!marks.iter().any(|m| m.expand(1.0).intersects(ink)), "{language}: {text:?} ({r:?}) touches a mark");
        }
        assert!(inside > 0, "{language}: the rail paints its labels");
    }
}

#[test]
fn the_book_foot_keeps_every_button_in_french_and_german() {
    use ecad_app::pages::project_panel::{NEW_FOLDER, NEW_PAGE};
    use ecad_app::text;
    for language in ["fr", "de"] {
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.state_mut().set_left_tab(ecad_app::shell::state::LeftTab::Pages);
        h.run_steps(4);
        let panel = h.state().shell.slots.and_then(|s| s.bodies[ecad_app::shell::cards::Card::Browser.index()]).expect("the Book is open");
        // Every word painted in the panel's foot is whole and inside what is shown of it.
        let mut shown = Vec::new();
        for c in &h.output().shapes {
            if let egui::Shape::Text(t) = &c.shape {
                let r = t.galley.rect.translate(t.pos.to_vec2());
                if panel.contains(r.center()) && r.top() > panel.bottom() - 140.0 {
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
/// load) is not taken for the page view's English "Last" and shown as "Letzter".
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

/// A table kept between frames (Settings ▸ Standard) follows a change of language: its column headings are read
/// in the language shown each time they are drawn, not when the table was made.
#[test]
fn a_table_shown_before_a_language_change_follows_it() {
    use eframe::egui::accesskit::Role;
    let mut h = harness_with(None);
    h.state_mut().open_settings(Section::Standard);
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

/// A conductor's size is headed by the word for a cross-section; a device's or a sheet's by the word for how big it is.
#[test]
fn a_conductors_size_and_a_devices_size_are_two_words_in_french_and_german() {
    use ecad_app::text;
    let wire = ecad_electrical::reports::kept::WireColumn::CrossSection.header();
    for (language, section) in [("fr", "Section"), ("de", "Querschnitt")] {
        text::scope(language, || {
            assert_eq!(text::label(wire), section);
            assert_ne!(text::by_id("cables.list.size"), section);
        });
    }
}

/// Every accessible name and painted text on screen.
pub(crate) fn all_words(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>) -> std::collections::BTreeSet<String> {
    fn painted(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().for_each(|s| painted(s, out)),
            _ => {}
        }
    }
    let mut words: Vec<String> = h.query_all_by_label_contains("").filter_map(|n| n.accesskit_node().label()).collect();
    h.output().shapes.iter().for_each(|c| painted(&c.shape, &mut words));
    words.into_iter().map(|w| w.trim().to_string()).filter(|w| !w.is_empty()).collect()
}

/// The demo's surfaces a review reads in `language`: the Checks tab (the project's rows), a wire's Properties,
/// -K01's Properties and Layout tab, and placing a coil; each with every word on it.
fn demo_surfaces(language: &str) -> Vec<(&'static str, std::collections::BTreeSet<String>)> {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-lang-demo-{language}-")).tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(2);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = crate::canvas::mouse::doc(&mut h);
    let mut out = Vec::new();
    // Checks: the whole project's rows, on the Checks screen; then back to the page it left.
    let page = h.state().panel.active;
    h.state_mut().show_checks();
    h.run_steps(4);
    out.push(("checks", all_words(&mut h)));
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    if let Some(p) = page {
        h.state_mut().show_page(p).unwrap();
    }
    h.run_steps(3);
    // A wire with a potential: its Properties.
    // A wire carrying a potential: the first in book order (page, then top to bottom, then left to right), the same
    // whatever ids the run gave.
    let order = |r: &ecad_model::RouteId| {
        let x = &d.routes()[r];
        let page = d.page_order().iter().position(|p| *p == x.page).unwrap_or(usize::MAX);
        let at = x.points.first().copied().unwrap_or(ecad_model::Pt::new(0.0, 0.0));
        (page, (-at.y * 1000.0) as i64, (at.x * 1000.0) as i64)
    };
    let wire = d
        .routes()
        .keys()
        .copied()
        .filter(|r| ecad_electrical::wires::routes::wire_of_route(&d, *r).and_then(|w| d.wires().get(&w)).is_some_and(|w| w.potential.is_some()))
        .min_by_key(order);
    if let Some(route) = wire {
        let page = d.routes()[&route].page;
        h.state_mut().show_page(page).unwrap();
        h.run_steps(3);
        let handle = {
            let t = h.state_mut();
            let p = t.project().unwrap().clone();
            p.read(&mut t.cad.session, |p, _| {
                let (_, item, _) = ecad_electrical::wires::routes::route_item(p.ledger.document(), route)?;
                p.pages.get(&page)?.map.item(item)
            })
            .unwrap()
        };
        h.state_mut().cad.session.set_selection(handle.into_iter().collect());
        h.state_mut().open_inspector();
        h.run_steps(4);
        out.push(("wire", all_words(&mut h)));
    }
    // -K01's coil: Properties and Layout. The coil by its role, not the first of -K01's symbols by id: ids differ from
    // run to run, and the first could be -K01's footprint on the panel layout page.
    let k01 = d.components_tagged("-K01")[0];
    let rep = d
        .representations_of(ecad_model::Subject::Device(k01))
        .find(|(_, r)| r.role.part() == Some(ecad_model::PartRole::Head))
        .map(|(r, _)| r)
        .expect("-K01's coil");
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(4);
    out.push(("device", all_words(&mut h)));
    h.state_mut().open_inspector();
    h.run_steps(4);
    out.push(("layout", all_words(&mut h)));
    // The page's own Layout tab, nothing selected.
    h.state_mut().cad.session.set_selection(Vec::new());
    h.run_steps(4);
    out.push(("page layout", all_words(&mut h)));
    // Placing a coil: the intent line and the placing panel.
    h.state_mut().cad.session.cancel();
    let _ = h.state_mut().submit_command("place");
    h.run_steps(4);
    out.push(("placing", all_words(&mut h)));
    out
}

/// Words that read the same in English and in `language`: names and words the language shares.
const SAME_IN: [(&str, &[&str]); 2] = [
    (
        "de",
        &[
            "Auto",
            "Detail",
            "Phase",
            "Status",
            "Potential",
            "Revision",
            "Version",
            "Name",
            "Logo",
            "Letter",
            "Legal",
            "Tabloid",
            "Code",
            "SolidCraft",
            "Excel",
            "Simulation",
            "Live",
            "Agent",
            "Ortho",
            "Text",
            "Text (T)",
            "Layout",
            "Symbol",
            "Signal",
            "Position",
            "Motor",
            "Ctrl K",
            "Ctrl",
            "Shift",
            "Space",
        ],
    ),
    (
        "fr",
        &[
            "Version",
            "Agent",
            "Phase",
            "Signal",
            "Excel",
            "Simulation",
            "Pause",
            "Images",
            "Pixels",
            "kB",
            "Horizontal",
            "Vertical",
            "Auto",
            "NO",
            "Code",
            "Logo",
            "Distance",
            "Distance (Q)",
            "Letter",
            "Legal",
            "Tabloid",
            "Portrait",
            "A4 portrait",
            "A3 portrait",
            "A2 portrait",
            "A1 portrait",
            "A0 portrait",
            "Letter portrait",
            "Legal portrait",
            "Tabloid portrait",
            "ANSI C portrait",
            "ANSI D portrait",
            "ANSI E portrait",
            "Structure",
            "Positions",
            "Type",
            "Face",
            "Rail",
            "Rails",
            "Source",
            "Sources",
            "Contacts",
            "Protection",
            "Rectangle",
            "image",
            "Branches",
            "Section",
            "SolidCraft",
            "Ortho",
            "Position",
            "Ctrl K",
            "Ctrl",
            "Shift",
            "Space",
            "Layout",
            "Text (T)",
            "Page",
            "Pages",
            "Points",
            "Point",
            "Point (C)",
            "Licence",
            "Contact",
            "Placement",
            "Rotation",
            "auto",
            "Message",
            "Note",
            "Notes",
        ],
    ),
];

/// The project's own words on the demo: page titles, devices' descriptions, the generated pages' titles and the
/// wires' type names.
fn demo_data() -> Vec<String> {
    let tmp = tempfile::Builder::new().prefix("ecad-lang-demo-data-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(2);
    let d = crate::canvas::mouse::doc(&mut h);
    let pages = d.pages().values().map(|p| p.title.to_string());
    // The generated pages' titles and the demo's maker.
    let reports = ["Parts list", "Cable schedule", "Revision history", "Terminal plan", "Generic"].map(String::from);
    // The wires' types, by name in brackets: styles the project names.
    let in_brackets: Vec<String> = d
        .wires()
        .keys()
        .filter_map(|w| ecad_electrical::styles::wire::wire_draw(&d, *w).wire_type)
        .map(|id| format!("({})", ecad_model::registry::styles::name(&d, &ecad_electrical::styles::wire::CATALOGUE, &id)))
        .collect();
    let descriptions = d.devices().values().filter_map(|x| x.description.as_ref().map(ToString::to_string));
    // What a connector's pins carry, as the project says it.
    let pins = d.devices().values().filter_map(|x| x.device_type.as_connector()).flat_map(|c| c.pin_descriptions.values().map(ToString::to_string));
    // What a PLC's channels are for, their variables and what their values stand for.
    let channels: Vec<String> = d
        .devices()
        .keys()
        .filter_map(|c| ecad_electrical::plc::edit::slot_of(&d, *c))
        .flat_map(|s| s.channels().iter().map(|(_, c)| *c).collect::<Vec<_>>())
        .flat_map(|c| {
            let range = c.range.as_ref().map(|r| r.text());
            let unit = range.as_ref().and_then(|r| Some(r.rsplit_once(' ')?.1.to_string()));
            [c.text.as_ref().map(ToString::to_string), c.plc_variable.as_ref().map(ToString::to_string), range, unit]
        })
        .flatten()
        .collect();
    // A symbol's name is library data (the symbols are imported, not part of the interface), and a device takes it as its description.
    let symbols = ecad_electrical::symbols::catalogue::STARTERS.iter().map(|s| s.name.to_string());
    // Every wire type's name on its own, as the legend gives it.
    let wire_types: Vec<String> =
        ecad_model::registry::styles::rows(&d, &ecad_electrical::styles::wire::CATALOGUE).into_iter().map(|r| r.name).collect();
    // The title block editor's field texts are the block's own words: what a dropped row writes on the block.
    let fields: Vec<String> = ecad_app::title_blocks::fields::PALETTE
        .iter()
        .filter_map(|r| match r.drops {
            ecad_app::title_blocks::fields::Drops::Fields(f) => Some(f.iter().map(|(_, text)| text.to_string()).collect::<Vec<_>>()),
            _ => None,
        })
        .flatten()
        .collect();
    // The pictures of the project, by the names it gave them. One word, `Logo`, would take every row about logos out of the check.
    let pictures = d.images().values().map(|i| i.name.to_string()).filter(|n| n.contains(' '));
    // What the program's own libraries say of themselves: the name with the version, who made it, its licence and its language by its own name.
    let shelf = ecad_engine::libraries::Shelf::new(ecad_engine::cables::views::Settings::none());
    let listed = shelf.listed();
    let libraries = listed.iter().filter_map(|l| l.header()).flat_map(|h| {
        let said = [h.made_by.clone(), h.licence.clone()].into_iter().flatten();
        said.chain([format!("{} {}", h.name, h.version), "English".to_string()]).collect::<Vec<_>>()
    });
    // The built-in frame's name (a style), the demo's project and branch, and the built-in title block's own field labels.
    let built_in = ["ecad-demo", "main", "Title", "Description", "Sheet"].map(String::from);
    pages
        .chain(reports)
        .chain(built_in)
        .chain(descriptions)
        .chain(pins)
        .chain(channels)
        .chain(in_brackets)
        .chain(symbols)
        .chain(wire_types)
        .chain(fields)
        .chain(pictures)
        .chain(libraries)
        .filter(|w| !w.is_empty())
        .collect()
}

/// A dotted lower-case message id such as `publish.range`: what a missing translation leaves as a name.
fn is_author_id(w: &str) -> bool {
    w.contains('.')
        && !w.ends_with(".pdf")
        && w.split('.')
            .all(|p| p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'))
}

pub(crate) type Surfaces = Vec<(String, std::collections::BTreeSet<String>)>;

/// The words of `shown` that are the same as in the English run `en` of the same surface and are not the project's
/// data, a number, a name or a word `language` shares: English left.
pub(crate) fn english_left_in(language: &str, en: &Surfaces, shown: &Surfaces) -> Vec<String> {
    let same = SAME_IN.iter().find(|(l, _)| *l == language).map(|(_, s)| *s).unwrap_or(&[]);
    let data = demo_data();
    let mut left = Vec::new();
    for ((name, e), (_, g)) in en.iter().zip(shown) {
        // An author id (`publish.range`) used as a name is never a word in any language.
        left.extend(g.iter().filter(|w| is_author_id(w)).map(|w| format!("{name}: raw id {w}")));
        for w in e.intersection(g) {
            // The contact words are upper case and short: `NO`, `NC`, `CO` are English left too.
            let english = w.chars().filter(char::is_ascii_lowercase).count() >= 3 || matches!(w.as_str(), "NO" | "NC" | "CO");
            let named = w.starts_with('-')
                || w.starts_with('+')
                || w.starts_with("Zoom")
                || w.contains(" \u{203a} ")
                // A trip class as it is typed and stored (`class 10`).
                || w.strip_prefix("class ").is_some_and(|n| n.chars().next().is_some_and(|c| c.is_ascii_digit()))
                // A part's description Core writes with its size, and a file's name.
                || w.contains(" \u{d7} ")
                || w.ends_with(".pdf")

                || w.strip_prefix("Page ").is_some_and(|n| n.chars().all(|c| c.is_ascii_digit()));
            // Words the language shares, with numbers and places (a chip's `Notes 13`, a symbol's `contact 31–32 ·
            // 4/B3`), are not English left.
            let shared = w.split_whitespace().all(|t| {
                t.chars().any(|c| c.is_ascii_digit())
                    || !t.chars().any(char::is_alphabetic)
                    || (t.len() == 3 && t.starts_with('(') && t.ends_with(')'))
                    || same.iter().any(|s| s.eq_ignore_ascii_case(t))
            });
            // A narrow row shows the start of the project's words and an ellipsis.
            let cut = w.strip_suffix('\u{2026}').is_some_and(|start| data.iter().any(|x| x.starts_with(start)));
            if english && !named && !shared && !cut && !same.contains(&w.as_str()) && !data.iter().any(|x| w.contains(x.as_str())) {
                left.push(format!("{name}: {w}"));
            }
        }
    }
    left
}

/// The demo's surfaces read in German and in French show no English: every word identical to the English run is
/// the project's own data (page titles, tags, locations, descriptions), a number, or a word the language shares.
#[test]
fn the_demo_surfaces_in_german_and_french_leave_no_english_words() {
    let en: Surfaces = demo_surfaces("en").into_iter().map(|(n, w)| (n.to_string(), w)).collect();
    for language in ["de", "fr"] {
        let shown: Surfaces = demo_surfaces(language).into_iter().map(|(n, w)| (n.to_string(), w)).collect();
        let left = english_left_in(language, &en, &shown);
        assert!(left.is_empty(), "English left in {language}: {left:#?}");
    }
}

/// Every workspace with each of its tabs, and the left panels, on the demo project, with every word on them.
fn workspace_surfaces(language: &str) -> Surfaces {
    use ecad_app::shell::{LeftTab, Workspace};
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-lang-spaces-{language}-")).tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(2);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    // What a person wrote is in no language of the program.
    let details = ["title", "project_number", "drawing_number", "customer", "site", "status", "company", "notice"];
    let blank = details.iter().map(|k| (k.to_string(), serde_json::Value::Null)).collect();
    h.state_mut().cad.run("projectprops", serde_json::Value::Object(blank)).unwrap();
    h.run_steps(3);
    let mut out = Vec::new();
    for w in Workspace::ALL {
        h.state_mut().set_workspace(w);
        for tab in w.tabs() {
            h.state_mut().shell.state.set_tab(*tab);
            h.run_steps(4);
            out.push((format!("{w:?} {tab:?}"), all_words(&mut h)));
        }
    }
    // The left panels, beside the page and beside a table.
    for w in [Workspace::Draw, Workspace::Wiring] {
        h.state_mut().set_workspace(w);
        for tab in LeftTab::ALL {
            h.state_mut().set_left_tab(tab);
            h.run_steps(4);
            out.push((format!("{w:?} left {tab:?}"), all_words(&mut h)));
        }
    }
    // The right-hand panel for every device, in the order of their tags.
    h.state_mut().set_workspace(Workspace::Draw);
    let d = crate::canvas::mouse::doc(&mut h);
    let devices: std::collections::BTreeMap<_, _> = d.devices().iter().filter_map(|(id, x)| Some((x.tag.tag()?.to_string(), *id))).collect();
    for (tag, id) in devices {
        // Its place on the panel when it has one, else its first symbol.
        let reps: Vec<_> = d.representations_of(ecad_model::Subject::Device(id)).collect();
        let on_panel = reps.iter().find(|(_, r)| r.form.footprint().is_some());
        let Some((rep, _)) = on_panel.or(reps.first()).copied() else { continue };
        if h.state_mut().goto_symbols(&[rep]).is_err() {
            continue;
        }
        h.state_mut().open_inspector();
        h.run_steps(4);
        out.push((format!("right panel {tag}"), all_words(&mut h)));
        card_words(&mut h, &format!("right panel {tag}"), &mut out);
    }
    // A cable, a panel layout item and the PLC cards, each with its cards.
    use ecad_app::shell::ListsView;
    h.state_mut().show_project_tab(ListsView::Cables);
    h.run_steps(6);
    let d = crate::canvas::mouse::doc(&mut h);
    let cable = d.cables_tagged("-W01")[0];
    let row = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == cable).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([row]);
    h.state_mut().dialogs.reports.as_mut().unwrap().cables.details = true;
    h.run_steps(8);
    card_words(&mut h, "cable", &mut out);
    h.state_mut().set_workspace(Workspace::Panels);
    let d = crate::canvas::mouse::doc(&mut h);
    if let Some((item, enclosure)) = d.panel_items().iter().next().map(|(i, it)| (*i, it.enclosure)) {
        let page = ecad_electrical::panel::page_of(&d, enclosure).expect("the item's page");
        h.state_mut().show_page(page).unwrap();
        h.run_steps(4);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let handles = p.read(&mut t.cad.session, |p, _| p.pages[&page].map.panel_handles(ecad_engine::panel::draw::PanelObject::Item(item))).unwrap();
        h.state_mut().cad.session.set_selection(handles);
        h.run_steps(5);
        card_words(&mut h, "panel item", &mut out);
    }
    h.state_mut().set_workspace(Workspace::Draw);
    for (i, key) in ["plccpu", "plcdi", "plcdq", "plcai"].iter().enumerate() {
        h.state_mut().cad.run("place", serde_json::json!({"symbol": key, "at": [30 + 40 * i, 700]})).unwrap();
    }
    h.run_steps(3);
    h.state_mut().show_list(ListsView::Plc);
    h.run_steps(6);
    let slots = h.state().dialogs.reports.as_ref().unwrap().io.strip.len();
    for i in 1..slots.min(4) {
        h.state_mut().dialogs.reports.as_mut().unwrap().io.select(i);
        h.run_steps(6);
        card_words(&mut h, &format!("plc card {i}"), &mut out);
    }
    out
}

/// The words each of the four selection cards (Page, Device, Symbol, Checks) paints with the others closed, as surfaces
/// named `what / card`; the cards are left as they were.
fn card_words(h: &mut egui_kittest::Harness<'static, ecad_app::shell::app::App>, what: &str, out: &mut Surfaces) {
    use ecad_app::shell::cards::Card;
    let was = Card::SELECTION.map(|c| h.state().shell.state.card_open.open[c.index()]);
    for card in Card::SELECTION {
        for c in Card::SELECTION {
            h.state_mut().shell.state.card_open.open[c.index()] = c == card;
        }
        h.run_steps(4);
        out.push((format!("{what} / {card:?} card"), all_words(h)));
    }
    for (c, open) in Card::SELECTION.into_iter().zip(was) {
        h.state_mut().shell.state.card_open.open[c.index()] = open;
    }
    h.run_steps(2);
}

/// Every workspace, tab and left panel of the demo in German and French shows no English left.
#[test]
fn every_workspace_and_tab_in_german_and_french_leaves_no_english_words() {
    let en = workspace_surfaces("en");
    for language in ["de", "fr"] {
        let left = english_left_in(language, &en, &workspace_surfaces(language));
        assert!(left.is_empty(), "English left in {language}: {left:#?}");
    }
}

/// -K01's Layout tab in English, German and French: each text slot's name fits its column, on one line or wrapped onto more (it never runs into its check box),
/// and nothing reaches past the panel's right edge.
#[test]
fn the_layout_tab_fits_its_longer_german_and_french_words() {
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-layout-fit-{language}-")).tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let path = crate::checks::ui::demo_file(&dir);
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        let d = crate::canvas::mouse::doc(&mut h);
        let k01 = d.components_tagged("-K01")[0];
        let rep = d.representations_of(ecad_model::Subject::Device(k01)).map(|(r, _)| r).next().unwrap();
        h.state_mut().goto_symbols(&[rep]).unwrap();
        h.state_mut().open_inspector();
        h.run_steps(5);
        let panel = h.state().shell.slots.unwrap().right;
        let slots: Vec<&str> = ["inspector.layout_tab.pin_labels", "cables.editor.tag"]
            .iter()
            .map(|id| ecad_app::text::scope(language, || ecad_app::text::by_id(id)))
            .collect();
        let font = egui::FontId::proportional(ecad_widgets::tokens::ui_type::BODY.size);
        for name in slots {
            let Some(node) = h.query_all_by_label(name).find(|n| panel.contains(n.rect().center())) else { continue };
            let need = h.ctx.fonts_mut(|f| f.layout_no_wrap(name.to_string(), font.clone(), egui::Color32::WHITE).size().x);
            // On one line, or wrapped onto two in a taller row.
            let r = node.rect();
            assert!(r.width() + 0.5 >= need || r.height() * r.width() >= need * 18.0, "{language}: {name} needs {need} px, its column is {r:?}");
        }
        let past: Vec<String> = h
            .query_all_by_label_contains("")
            .filter(|n| panel.contains(n.rect().left_center()) && n.rect().right() > panel.right() + 1.0)
            .filter_map(|n| n.accesskit_node().label())
            .collect();
        assert!(past.is_empty(), "{language}: past the panel\x27s edge: {past:?}");
    }
}

/// What the right-hand panel paints that does not fit: a word cut by its clip, a word past the panel's edges, two
/// words on top of each other.
pub(crate) fn unfitted(h: &egui_kittest::Harness<'_, ecad_app::shell::app::App>, panel: egui::Rect) -> Vec<String> {
    // Shapes come in paint order: a word an opaque fill painted after it covers is hidden (the page under Settings, a card
    // under another), so it is dropped.
    enum Painted {
        Text(String, egui::Rect, egui::Rect),
        Fill(egui::Rect),
    }
    fn texts(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Painted>) {
        match shape {
            egui::Shape::Text(t) => out.push(Painted::Text(t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()), clip)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, clip, out)),
            egui::Shape::Rect(r) if r.fill.a() == 255 => out.push(Painted::Fill(r.rect.intersect(clip))),
            _ => {}
        }
    }
    let mut painted = Vec::new();
    h.output().shapes.iter().for_each(|c| texts(&c.shape, c.clip_rect, &mut painted));
    let mut all = Vec::new();
    for (i, x) in painted.iter().enumerate() {
        if let Painted::Text(t, r, clip) = x
            && r.intersects(*clip)
            // Hidden when a later opaque fill covers more than a third of it (what sits under a panel or a card).
            && !painted[i + 1..].iter().any(|y| matches!(y, Painted::Fill(f) if f.intersect(r.intersect(*clip)).area() > r.intersect(*clip).area() / 3.0))
        {
            // What a fill hides of its start or end is not there to be overlapped.
            let mut seen = *clip;
            for y in &painted[i + 1..] {
                let Painted::Fill(f) = y else { continue };
                let word = r.intersect(seen);
                if f.top() <= word.top() && f.bottom() >= word.bottom() {
                    if f.left() <= word.left() {
                        seen.min.x = seen.min.x.max(f.right());
                    } else if f.right() >= word.right() {
                        seen.max.x = seen.max.x.min(f.left());
                    }
                }
            }
            all.push((t.clone(), *r, *clip, seen));
        }
    }
    let inside: Vec<_> = all.into_iter().filter(|(t, r, ..)| !t.trim().is_empty() && panel.contains(r.center())).collect();
    // A text field shows what is typed in it as far as it reaches, and scrolls the rest: its text is not cut by the layout.
    // Its text is clipped to it; a word of a panel over the field is not, and counts.
    let fields: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::TextInput).map(|n| n.rect().expand(4.0)).collect();
    let mut bad = Vec::new();
    for (t, r, clip, _) in &inside {
        // Sideways only: what is below the panel's foot is scrolled away, not cut.
        let sideways = r.left() < clip.left() - 0.5 || r.right() > clip.right() + 0.5;
        if fields.iter().any(|f| f.contains_rect(*clip)) {
            continue;
        }
        if sideways {
            bad.push(format!("{t:?} is cut ({r:?} in {clip:?})"));
        } else if r.right() > panel.right() + 0.5 || r.left() < panel.left() - 0.5 {
            bad.push(format!("{t:?} runs past the panel ({r:?} in {panel:?})"));
        }
    }
    for (i, (a, ra, _, ca)) in inside.iter().enumerate() {
        for (b, rb, _, cb) in &inside[i + 1..] {
            // What a scroll area or a clip leaves out is not on screen to overlap. The glyphs' own box (not the line's height), so
            // lines one under the other do not count.
            let (ia, ib) = (ra.intersect(*ca).shrink2(egui::vec2(0.0, 2.0)), rb.intersect(*cb).shrink2(egui::vec2(0.0, 2.0)));
            let hit = ia.intersect(ib);
            if hit.width() > 2.0 && hit.height() > 2.0 {
                bad.push(format!("{a:?} and {b:?} overlap ({ra:?}, {rb:?})"));
            }
        }
    }
    bad
}

/// What the right column paints that does not fit, with each of the four selection cards (Page, Device, Symbol, Checks)
/// open on its own, so each has the whole column; the cards are left as they were.
fn card_problems(h: &mut egui_kittest::Harness<'_, ecad_app::shell::app::App>, panel: egui::Rect, what: &str) -> Vec<String> {
    use ecad_app::shell::cards::Card;
    let was = Card::SELECTION.map(|c| h.state().shell.state.card_open.open[c.index()]);
    let mut out = Vec::new();
    for card in Card::SELECTION {
        for c in Card::SELECTION {
            h.state_mut().shell.state.card_open.open[c.index()] = c == card;
        }
        h.run_steps(4);
        out.extend(unfitted(h, panel).into_iter().map(|p| format!("{what} / {card:?} card: {p}")));
    }
    for (c, open) in Card::SELECTION.into_iter().zip(was) {
        h.state_mut().shell.state.card_open.open[c.index()] = open;
    }
    h.run_steps(2);
    out
}

/// The names of a part's fields read at one size in the right-hand panel, in every language: none is made smaller than
/// `Manufacturer` to fit its column.
#[test]
fn a_parts_field_names_read_at_one_size_in_every_language() {
    use ecad_app::shell::cards::Card;
    fn sizes(shape: &egui::Shape, name: &str, out: &mut Vec<f32>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text() == name => out.extend(t.galley.job.sections.iter().map(|s| s.format.font_id.size)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| sizes(s, name, out)),
            _ => {}
        }
    }
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-part-names-{language}-")).tempdir().unwrap();
        let path = crate::checks::ui::demo_file(tmp.path());
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        let d = crate::canvas::mouse::doc(&mut h);
        let k01 = d.components_tagged("-K01")[0];
        let rep = ecad_electrical::symbols::reps::goto(&d, k01, None).unwrap();
        h.state_mut().goto_symbols(&[rep]).unwrap();
        for c in [Card::Page, Card::Symbol, Card::Checks] {
            h.state_mut().shell.state.card_open.close(c);
        }
        h.state_mut().settings.inspector.folded.set_folded("rating", false, true);
        h.run_steps(6);
        crate::reports::part_lines::more(&mut h, 0);
        let size = |id: &str| {
            let name = ecad_app::text::scope(language, || ecad_app::text::by_id(id));
            let mut out = Vec::new();
            h.output().shapes.iter().for_each(|c| sizes(&c.shape, name, &mut out));
            out.into_iter().reduce(f32::min).unwrap_or_else(|| panic!("{language}: {name} is not shown"))
        };
        let full = size("checks.which.field_manufacturer");
        for id in ["checks.which.field_manufacturer_part_no", "checks.which.field_supplier_part_no"] {
            assert!(size(id) >= full, "{language}: {id} reads at {} beside {full}", size(id));
        }
    }
}

/// The right-hand panel for a device of each tag prefix, in German and French: no word cut, past the edge or over
/// another, beyond what the English panel does too (a project's own long text is not the language's doing).
#[test]
fn the_right_hand_panels_fit_their_longer_german_and_french_words() {
    use ecad_app::shell::Workspace;
    let mut english = Vec::new();
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-right-fit-{language}-")).tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let path = crate::checks::ui::demo_file(&dir);
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        h.state_mut().set_workspace(Workspace::Draw);
        let d = crate::canvas::mouse::doc(&mut h);
        let mut seen = std::collections::BTreeSet::new();
        let mut problems = Vec::new();
        for (id, x) in d.devices() {
            let Some(tag) = x.tag.tag() else { continue };
            let prefix: String = tag.chars().take_while(|c| !c.is_ascii_digit()).collect();
            if !seen.insert(prefix.clone()) {
                continue;
            }
            let Some(rep) = d.representations_of(ecad_model::Subject::Device(*id)).map(|(r, _)| r).next() else { continue };
            if h.state_mut().goto_symbols(&[rep]).is_err() {
                continue;
            }
            h.state_mut().open_inspector();
            h.run_steps(5);
            let panel = h.state().shell.slots.unwrap().right;
            problems.extend(card_problems(&mut h, panel, &prefix));
        }
        if language == "en" {
            english = problems;
            continue;
        }
        // The words, not the places: a text is the same text in every language.
        let words = |p: &str| p.split('(').next().unwrap_or_default().to_string();
        problems.retain(|p| !english.iter().any(|e| words(e) == words(p)));
        assert!(problems.is_empty(), "{language}: {problems:#?}");
    }
}

/// The text a PDF's pages draw (in no set order), each text-show with its glyph numbers left out: the fonts are subsetted in a different
/// order each run, so the numbers differ between two runs of the same book; where each text is drawn and how long it is
/// do not.
fn shown_text(pdf: &[u8]) -> Vec<String> {
    use std::io::Read;
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = pdf[at..].windows(6).position(|w| w == b"stream") {
        let start = at + i + 6;
        let start = start + pdf[start..].iter().take_while(|b| **b == b'\r' || **b == b'\n').count();
        let Some(len) = pdf[start..].windows(9).position(|w| w == b"endstream") else { break };
        let mut text = Vec::new();
        if flate2::read::ZlibDecoder::new(&pdf[start..start + len]).read_to_end(&mut text).is_ok() {
            let page: String = text.iter().map(|b| char::from(*b)).collect();
            if page.contains(")Tj") {
                // Each text shown: where it is placed (its matrix) and how many bytes it is.
                let mut shown = Vec::new();
                let mut from = 0;
                while let Some(i) = page[from..].find(")Tj") {
                    let end = from + i;
                    let Some(open) = page[..end].rfind("Tm(") else { break };
                    let Some(cm) = page[..open].rfind(" cm") else { break };
                    let Some(q) = page[..cm].rfind("q ") else { break };
                    // The bytes of the string (a backslash starts an octal number or escapes one character).
                    let (mut n, mut chars) = (0, page[open + 3..end].chars().peekable());
                    while let Some(c) = chars.next() {
                        if c == '\\' {
                            if chars.peek().is_some_and(char::is_ascii_digit) {
                                (0..3).for_each(|_| {
                                    chars.next_if(char::is_ascii_digit);
                                });
                            } else {
                                chars.next();
                            }
                        }
                        n += 1;
                    }
                    shown.push(format!("{}:{n}", &page[q + 2..cm]));
                    from = end + 3;
                }
                // The order the shapes are drawn in, and how lines are joined into paths, is not fixed; the text and where it is is.
                shown.sort_unstable();
                out.push(shown.join("\n"));
            }
        }
        at = start + len + 9;
    }
    out
}

/// What is written to a file or printed does not depend on who opens the project: with a German or a French UI the
/// exported report and the Print Book PDF are the same bytes as with an English UI (the screen's headings follow the
/// UI language, Core's text is English).
#[test]
fn exported_reports_and_the_printed_book_are_the_same_in_every_ui_language() {
    use ecad_app::pages::project_panel;
    let mut written: Vec<(String, Vec<u8>, Vec<u8>)> = Vec::new();
    // One demo for every language: a demo built again records its changes at a later time, which the book prints.
    let built = tempfile::Builder::new().prefix("ecad-print-lang-demo-").tempdir().unwrap();
    let demo = crate::checks::ui::demo_file(built.path());
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-print-lang-{language}-")).tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let path = dir.join("demo.ecadproj").to_string_lossy().into_owned();
        std::fs::copy(&demo, &path).unwrap();
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        h.state_mut().panel_action(project_panel::Action::Reports);
        h.run_steps(4);
        let csv = dir.join("bom.csv");
        h.state_mut().export_report(&csv.to_string_lossy());
        h.state_mut().panel_action(project_panel::Action::PrintBook(None));
        h.run_steps(4);
        let pdf = dir.join("book.pdf");
        h.state_mut().dialogs.print_book.as_mut().unwrap().path = pdf.to_string_lossy().into_owned();
        h.run_steps(3);
        h.state_mut().print_from_dialog().unwrap();
        written.push((language.to_string(), std::fs::read(&csv).unwrap(), std::fs::read(&pdf).unwrap()));
    }
    let (_, csv_en, pdf_en) = &written[0];
    assert!(shown_text(pdf_en).iter().map(|p| p.lines().count()).sum::<usize>() > 100, "the book shows text");
    assert!(String::from_utf8_lossy(csv_en).contains("Location"), "the English report's headings");
    for (language, csv, pdf) in &written[1..] {
        assert_eq!(csv, csv_en, "{language}: the exported report is the English one");
        let (a, b) = (shown_text(pdf), shown_text(pdf_en));
        assert_eq!(a, b, "{language}: the printed book shows the English text");
    }
}

/// A cable's, a panel item's and a PLC card's right-hand panel, in German and French: no word cut, past the edge or over
/// another, beyond what the English panel does too.
#[test]
fn the_cable_panel_item_and_plc_card_panels_fit_their_longer_german_and_french_words() {
    use ecad_app::shell::{ListsView, Workspace};
    let mut english = Vec::new();
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-more-fit-{language}-")).tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let path = crate::checks::ui::demo_file(&dir);
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        let mut problems = Vec::new();
        // A cable: the Cables list's details.
        h.state_mut().show_project_tab(ListsView::Cables);
        h.run_steps(6);
        let d = crate::canvas::mouse::doc(&mut h);
        let cable = d.cables_tagged("-W01")[0];
        let row = h.state().dialogs.reports.as_ref().unwrap().cables.ids.iter().position(|c| *c == cable).unwrap();
        h.state_mut().dialogs.reports.as_mut().unwrap().cables.table.selection.set([row]);
        h.state_mut().dialogs.reports.as_mut().unwrap().cables.details = true;
        h.run_steps(8);
        let panel = h.state().shell.slots.unwrap().right;
        problems.extend(card_problems(&mut h, panel, "cable"));
        // A panel layout item: the first rail or trunking run of the demo's panel page.
        h.state_mut().set_workspace(Workspace::Panels);
        let d = crate::canvas::mouse::doc(&mut h);
        let item = d.panel_items().iter().next().map(|(i, it)| (*i, it.enclosure));
        if let Some((item, enclosure)) = item {
            let page = ecad_electrical::panel::page_of(&d, enclosure).expect("the item's page");
            h.state_mut().show_page(page).unwrap();
            h.run_steps(4);
            let t = h.state_mut();
            let p = t.project().unwrap().clone();
            let handles =
                p.read(&mut t.cad.session, |p, _| p.pages[&page].map.panel_handles(ecad_engine::panel::draw::PanelObject::Item(item))).unwrap();
            h.state_mut().cad.session.set_selection(handles);
            h.run_steps(5);
            let panel = h.state().shell.slots.unwrap().right;
            problems.extend(card_problems(&mut h, panel, "panel item"));
        }
        // PLC cards (the demo has none: a CPU and three cards are placed): the Cards tab, each slot's card selected in turn.
        h.state_mut().set_workspace(Workspace::Draw);
        for (i, key) in ["plccpu", "plcdi", "plcdq", "plcai"].iter().enumerate() {
            h.state_mut().cad.run("place", serde_json::json!({"symbol": key, "at": [30 + 40 * i, 700]})).unwrap();
        }
        h.run_steps(3);
        h.state_mut().show_list(ListsView::Plc);
        h.run_steps(6);
        let slots = h.state().dialogs.reports.as_ref().unwrap().io.strip.len();
        let mut seen = 0;
        for i in 1..slots.min(4) {
            h.state_mut().dialogs.reports.as_mut().unwrap().io.select(i);
            h.run_steps(6);
            let panel = h.state().shell.slots.unwrap().right;
            problems.extend(card_problems(&mut h, panel, &format!("plc card {i}")));
            seen += 1;
        }
        assert!(seen > 0, "{language}: the demo has a PLC card");
        assert!(item.is_some(), "{language}: the demo has a panel item");
        if language == "en" {
            english = problems;
            continue;
        }
        let words = |p: &str| p.split('(').next().unwrap_or_default().to_string();
        problems.retain(|p| !english.iter().any(|e| words(e) == words(p)));
        assert!(problems.is_empty(), "{language}: {problems:#?}");
    }
}

/// Every page of Settings at four window widths (the smallest is a common 1366 px laptop), in English, German and French:
/// no word cut sideways or over another. What sits under the panel (the Book's own words, partly hidden by it) is
/// not counted.
#[test]
fn the_settings_pages_fit_their_words_in_every_language() {
    use ecad_app::settings::Section;
    for language in ["en", "de", "fr"] {
        let tmp = tempfile::Builder::new().prefix(&format!("ecad-settings-fit-{language}-")).tempdir().unwrap();
        let dir = tmp.path().to_path_buf();
        let path = crate::checks::ui::demo_file(&dir);
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(2);
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        let mut problems = Vec::new();
        for size in [egui::vec2(1920.0, 1080.0), egui::vec2(1600.0, 900.0), egui::vec2(1440.0, 810.0), egui::vec2(1366.0, 768.0)] {
            h.set_size(size);
            for section in Section::ALL.into_iter() {
                h.state_mut().open_settings(section);
                h.run_steps(6);
                let window = h.ctx.content_rect();
                problems.extend(unfitted(&h, window).into_iter().map(|p| format!("{} px, {section:?}: {p}", size.x)));
            }
        }
        if language == "en" {
            assert!(problems.is_empty(), "en: {problems:#?}");
            continue;
        }
        assert!(problems.is_empty(), "{language}: {problems:#?}");
    }
}

/// A key cap says what the keyboard of the language says: the search box's Ctrl is Strg in German.
#[test]
fn the_key_caps_are_in_the_language_shown() {
    let mut h = harness_with(None);
    for (language, want, other) in [("en", "Ctrl", "Strg"), ("fr", "Ctrl", "Strg"), ("de", "Strg", "Ctrl")] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(4);
        let caps = |word: &str| h.output().shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == word)).count();
        assert!(caps(want) > 0 && caps(other) == 0, "{language}: {want} {}, {other} {}", caps(want), caps(other));
        let space = ecad_app::text::scope(language, || ecad_app::text::label("Space"));
        assert_eq!(
            space,
            if language == "fr" {
                "Espace"
            } else if language == "de" {
                "Leertaste"
            } else {
                "Space"
            },
            "the space bar's cap"
        );
    }
    h.state_mut().language_command("ui.language en");
}

/// Draw with a device picked, Settings ▸ Text and tags and the setup of the purchase list, for a person to look for cut or
/// overlapping words (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_three_screens_in_french_and_german() {
    if crate::common::shots().is_none() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    for language in ["fr", "de"] {
        let deltas = crate::canvas::mouse::Deltas::default();
        let mut h = harness_with(Some(deltas.clone()));
        h.set_size(egui::vec2(1920.0, 1080.0));
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.state_mut().theme_command("ui.theme dark");
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(3);
        let k = crate::canvas::mouse::doc(&mut h).components_tagged("-K01")[0];
        crate::inspector::device_sections_on_the_demo::in_draw(&mut h, k);
        crate::common::save_shot(&h, &deltas, &format!("{language}-draw.png"));
        h.state_mut().show_list(ListsView::PurchaseList);
        h.run_steps(6);
        crate::common::click_key(&mut h, ecad_app::reports::panel::SETUP);
        h.run_steps(6);
        crate::common::save_shot(&h, &deltas, &format!("{language}-report-setup.png"));
        h.state_mut().open_settings(Section::Text);
        h.run_steps(6);
        crate::common::save_shot(&h, &deltas, &format!("{language}-settings-text.png"));
        for key in ["plc.ai.channels", "power.warn_level"] {
            crate::common::open_setting(&mut h, key);
            crate::common::save_shot(&h, &deltas, &format!("{language}-{key}.png"));
        }
        for section in [Section::Standard, Section::Keys] {
            h.state_mut().open_settings(section);
            h.run_steps(6);
            crate::common::save_both(&mut h, &deltas, &format!("{language}-settings-{section:?}"));
        }
    }
}
