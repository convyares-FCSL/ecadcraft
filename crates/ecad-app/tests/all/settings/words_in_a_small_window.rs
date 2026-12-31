//! Words that have to be whole in a small window (1366 x 768) in every language: the button that makes a new entry of a list
//! in Settings and the last heading of a list, beside its Columns button. And one English word with two meanings.

use ecad_app::settings::Section;
use ecad_app::shell::ListsView;
use ecad_app::text;
use ecad_model::StyleCatalogue;
use eframe::egui::{self, accesskit::Role};
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, harness_with};
use crate::common::H;
use crate::settings::languages::unfitted;

const LANGUAGES: [&str; 3] = ["en", "fr", "de"];
const WINDOWS: [egui::Vec2; 2] = [egui::vec2(1366.0, 768.0), egui::vec2(1920.0, 1080.0)];

/// The demo project in a window of its own, in `language`.
fn demo(dir: &std::path::Path, language: &str) -> (H, Deltas) {
    let path = crate::checks::ui::demo_file(dir);
    let deltas = Deltas::default();
    let mut h = harness_with(crate::common::shots().map(|_| deltas.clone()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.state_mut().language_command(&format!("ui.language {language}"));
    h.run_steps(3);
    (h, deltas)
}

/// What is painted, with where it stands.
fn painted(h: &H) -> Vec<(String, egui::Rect)> {
    fn texts(shape: &egui::Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) if t.galley.elided => out.push(("\u{2026}".into(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Text(t) => out.push((t.galley.text().to_string(), t.galley.rect.translate(t.pos.to_vec2()))),
            egui::Shape::Vec(v) => v.iter().for_each(|s| texts(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|c| texts(&c.shape, &mut out));
    out
}

/// Each list of Settings that has the row to make a new entry shows its button whole, at both sizes.
#[test]
fn the_button_that_makes_a_new_entry_is_whole_in_every_language() {
    let lists = [
        (StyleCatalogue::Gland, "wires.rating.gland_type"),
        (StyleCatalogue::HeatTransfer, "wires.rating.heat_transfer_entry"),
        (StyleCatalogue::Cable, "wires.rating.cable_type"),
        (StyleCatalogue::RatingTable, "wires.rating.rating_table"),
    ];
    let mut problems = Vec::new();
    for language in LANGUAGES {
        let tmp = tempfile::tempdir().unwrap();
        let (mut h, deltas) = demo(tmp.path(), language);
        for size in WINDOWS {
            h.set_size(size);
            for (of, one) in lists {
                h.state_mut().open_catalogue(of);
                h.run_steps(6);
                crate::common::save_shot(&h, &deltas, &format!("new-{of}-{language}-{}.png", size.x));
                let words = text::scope(language, || text::format_id("wires.rating.new_one", &[("one", text::by_id(one).to_string())]));
                let at = format!("{language}, {} px, {of}", size.x);
                if !painted(&h).iter().any(|(t, _)| *t == words) {
                    problems.push(format!("{at}: no {words:?}"));
                }
                let window = h.ctx.content_rect();
                problems.extend(unfitted(&h, window).into_iter().filter(|p| p.contains(&words)).map(|p| format!("{at}: {p}")));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// No heading of a list stands under its Columns button, and the short one of the purchase list's last column in view is whole.
#[test]
fn the_headings_of_a_list_keep_clear_of_its_columns_button() {
    let mut problems = Vec::new();
    for language in LANGUAGES {
        let tmp = tempfile::tempdir().unwrap();
        let (mut h, deltas) = demo(tmp.path(), language);
        let name = text::scope(language, || text::label("Columns"));
        for size in WINDOWS {
            h.set_size(size);
            for list in ListsView::ALL {
                h.state_mut().show_list(list);
                h.run_steps(6);
                let qty = text::scope(language, || text::label("Qty"));
                if list == ListsView::PurchaseList && language != "de" && !painted(&h).iter().any(|(t, _)| t == qty) {
                    problems.push(format!("{language}, {} px: {qty} is cut", size.x));
                }
                crate::common::save_shot(&h, &deltas, &format!("list-{list:?}-{language}-{}.png", size.x));
                let headings: Vec<egui::Rect> = h.query_all_by_role(Role::ColumnHeader).map(|n| n.rect()).collect();
                for button in h.query_all_by_role_and_label(Role::Button, name).map(|n| n.rect()) {
                    // The ribbon has a Columns of its own: a list's is in the line of its headings.
                    let line: Vec<_> = headings.iter().filter(|r| r.y_range().contains(button.center().y) && r.left() < button.right()).collect();
                    let Some(last) = line.iter().max_by(|a, b| a.right().total_cmp(&b.right())) else { continue };
                    let words = painted(&h);
                    let words = words.iter().filter(|(_, r)| r.width() > 0.0 && last.y_range().contains(r.center().y) && r.intersects(button));
                    problems.extend(words.map(|(t, r)| format!("{language}, {} px, {list:?}: {t:?} at {r:?}, the button at {button:?}", size.x)));
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// **Group** over the names of the groups of the defaults is the noun, and the button that groups a list is the verb.
#[test]
fn group_is_a_noun_over_a_column_and_a_verb_on_a_button() {
    for (language, noun, verb) in [("en", "Group", "Group"), ("fr", "Groupe", "Grouper"), ("de", "Gruppe", "Gruppieren")] {
        let tmp = tempfile::tempdir().unwrap();
        let (mut h, deltas) = demo(tmp.path(), language);
        for size in WINDOWS {
            h.set_size(size);
            h.state_mut().show_list(ListsView::Devices);
            h.run_steps(6);
            // The ribbon of a small window keeps the button in a menu.
            assert!(size.x < 1900.0 || painted(&h).iter().any(|(t, _)| t == verb), "{language}: the button on the ribbon says {verb}");
            h.state_mut().open_settings(Section::Standard);
            h.run_steps(6);
            crate::common::save_shot(&h, &deltas, &format!("standard-{language}-{}.png", size.x));
            let over = |title: &str| h.query_all_by_role_and_label(Role::ColumnHeader, title).count();
            assert_eq!(over(noun), 1, "{language}: the column on Standard says {noun}");
            h.state_mut().close_settings();
            h.run_steps(2);
        }
    }
}
