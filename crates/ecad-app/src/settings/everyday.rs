//! Settings ▸ Everyday: the few settings a person changes in the first week, on one page: the project's details, paper,
//! tags and wire numbers, and this computer's folder, language and theme.
//!
//! Each row is the one its own section draws, over the same state: the project's rows are the project settings copy
//! ([`crate::settings::sheets::ProjectProps`]), written by OK as on a topic page; a default and this computer's rows apply at
//! once. Nothing is set here that cannot be set under Advanced, and nothing has a value of its own here.

use ecad_text_macros::tr;
use ecad_widgets::prim::{self, PropertyGrid};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::sheets::Popout;
use crate::settings::{card, display, in_rect, projects, standards, topic};
use crate::shell::app::App;

/// The button that opens Standards.
pub const STANDARDS: &str = "settings.everyday.standards";

/// The project's details here, of those in Project info.
const DETAILS: [&str; 4] = ["title", "project_number", "customer", "company"];

/// The width the page's two columns take at most.
const MAX_W: f32 = 1180.0;

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    let open = t.project_open();
    if open && t.dialogs.project_props.as_ref().is_none_or(|d| d.popout != Popout::Settings) {
        t.fill_project_props(Popout::Settings);
    }
    let full = ui.max_rect();
    let foot_h = if open { topic::foot_height(t) } else { 0.0 };
    let body = egui::Rect::from_min_max(full.min, egui::pos2(full.right(), full.bottom() - foot_h));
    in_rect(ui, body, "ecad.everyday.body", |ui| {
        egui::ScrollArea::vertical().id_salt("ecad.everyday.scroll").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(MAX_W));
            if !open {
                prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
                ui.add_space(space::L);
                this_computer(t, ui);
                return;
            }
            ui.spacing_mut().item_spacing.x = space::XL;
            ui.columns(2, |sides| {
                let [left, right] = sides else { return };
                for ui in [&mut *left, &mut *right] {
                    ui.spacing_mut().item_spacing.x = space::S;
                }
                project(t, left);
                left.add_space(space::L);
                this_computer(t, left);
                drawing(t, right);
            });
            ui.add_space(space::L);
            topic::default_rows(t, ui, "everyday", tr!("library.details.defaults"), |e| {
                (e.key == ecad_model::connectivity::wiring::NUMBER_AUTO_KEY).then_some(0)
            });
        });
    });
    if open {
        topic::foot(t, ui, full, foot_h, MAX_W);
    }
}

/// The project: its details, its standard and its paper.
fn project(t: &mut App, ui: &mut egui::Ui) {
    let standard = standards::name_in_use(t);
    let mut to_standards = false;
    card(
        ui,
        tr!("inspector.checks_tab.project"),
        |_| {},
        |ui| {
            let Some(d) = t.dialogs.project_props.as_mut() else { return };
            let ro = d.read_only;
            PropertyGrid::new().show(ui, |g| {
                for k in DETAILS {
                    g.row(crate::settings::project::detail_label(k), |ui| d.detail(ui, k));
                }
                g.row(tr!("library.browser.standard"), |ui| {
                    prim::body(ui, &standard, false);
                    let b = ui.add(prim::Button::new(tr!("settings.everyday.open_standards")).small());
                    prim::author_id(&b, STANDARDS);
                    to_standards = b.clicked();
                });
                g.row(tr!("settings.everyday.paper"), |ui| ui.add_enabled_ui(!ro, |ui| d.size_row(ui)));
            });
            d.sheet_note(ui);
        },
    );
    if to_standards {
        t.open_standards(None);
    }
}

/// How the drawing is written: tags, and wire numbers and labels.
fn drawing(t: &mut App, ui: &mut egui::Ui) {
    if let Some(d) = t.dialogs.project_props.as_mut() {
        let ro = d.read_only;
        card(
            ui,
            tr!("settings.everyday.tags"),
            |_| {},
            |ui| {
                ui.add_enabled_ui(!ro, |ui| PropertyGrid::new().show(ui, |g| d.tag_scheme_rows(g)));
            },
        );
        ui.add_space(space::L);
        card(
            ui,
            tr!("settings.everyday.wire_numbers_and_labels"),
            |_| {},
            |ui| {
                ui.add_enabled_ui(!ro, |ui| {
                    if let Some(w) = d.labels.as_mut() {
                        PropertyGrid::new().show(ui, |g| {
                            w.number_row(g);
                            w.rule_row(g);
                        });
                    }
                });
            },
        );
    }
}

/// This computer: where new projects go, the language and the theme.
fn this_computer(t: &mut App, ui: &mut egui::Ui) {
    card(
        ui,
        tr!("settings.group.this_computer"),
        |_| {},
        |ui| {
            projects::new_projects(t, ui, tr!("shell.home.new_projects"));
            ui.add_space(space::S);
            display::language(t, ui);
            display::theme(t, ui);
        },
    );
}
