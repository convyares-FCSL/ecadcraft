//! Settings sections that show what exists today and say what comes later (a UI-only
//! round, so nothing new is set here): **Libraries** (the symbol sources and their counts),
//! **Versions and backups** (Revisions opens the existing dialog) and **Shortcuts** (the keys, read
//! only).

use ecad_text_macros::tr;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::settings::{card, later_box, row};
use crate::shell::app::App;

/// Accessible names.
pub const REVISIONS: &str = "settings.versions.revisions";
pub(crate) const LIBRARIES: &str = "settings.libraries.sources";

/// The keys, read only (the shell's keys and the action table's; [`crate::shell::keys`]).
pub(crate) const KEYS: &[(&str, &str)] = &[
    ("V", "Select"),
    ("D", "Draw"),
    ("T", "Text"),
    ("W", "Wire"),
    ("C", "Cable"),
    ("]", "Collapse or expand the inspector"),
    ("Ctrl 1–4", "Draw, Project, Library, Publish"),
    ("Ctrl K", "Search"),
    ("Ctrl /", "Commands panel"),
    ("PgUp, PgDn", "Previous and next page"),
    ("F", "Fit the sheet"),
    ("Alt ←, Alt →", "Back and forward"),
    ("Del", "Delete"),
    ("F2", "Edit the selected device's tag (in the Book and History: rename)"),
    ("R", "Rotate"),
    ("X", "Mirror"),
    ("Ctrl C, Ctrl V", "Copy and paste"),
    ("Ctrl D", "Duplicate"),
    ("Ctrl Z, Ctrl Y", "Undo and redo"),
    ("Ctrl =, Ctrl -", "Interface larger or smaller"),
    ("Esc", "Cancel, or leave Settings"),
];

/// Settings ▸ Libraries: the sources the Library reads, with their counts.
pub(crate) fn libraries(t: &mut App, ui: &mut egui::Ui) {
    let builtin = ecad_electrical::symbols::catalogue::STARTERS.len();
    let project = t
        .project
        .clone()
        .filter(|p| p.is_attached(&t.cad.session))
        .and_then(|p| p.read(&mut t.cad.session, |p, _| ecad_electrical::symbols::project::project_symbols(p.ledger.document()).len()).ok());
    ui.set_max_width(760.0);
    card(
        ui,
        tr!("library.browser.sources"),
        |_| {},
        |ui| {
            row(ui, tr!("library.browser.iec_built_in"), |ui| {
                ui.label(tr!("settings.later.builtin_symbols_read_only", builtin = builtin.to_string()))
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, LIBRARIES));
            });
            row(ui, tr!("library.browser.this_project"), |ui| match project {
                Some(n) => ui.label(tr!("settings.later.n_symbols", n = n.to_string())),
                None => ui.label(tr!("publish.no_project_is_open")),
            });
            row(ui, tr!("settings.later.libraries"), |ui| later_box(ui, tr!("settings.later.open_an_ecadlib_comes_with_shared"), 28.0));
        },
    );
}

/// Settings ▸ Versions and backups: Revisions (the existing dialog); versions and backups later.
pub(crate) fn versions(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(760.0);
    let open = t.project_open();
    let mut revisions = false;
    card(
        ui,
        tr!("inspector.page.revisions"),
        |_| {},
        |ui| {
            ui.label(
                egui::RichText::new(tr!("settings.later.released_revisions_and_the_pending_one"))
                    .color(ecad_widgets::color(ecad_widgets::SHELL.text_2)),
            );
            ui.add_space(space::S);
            let b = ui.add_enabled(open, ecad_widgets::prim::Button::new(tr!("settings.later.revisions")).small());
            b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, open, REVISIONS));
            revisions = b.clicked();
        },
    );
    ui.add_space(space::L);
    card(
        ui,
        tr!("settings.later.named_versions_and_backups"),
        |_| {},
        |ui| {
            later_box(ui, tr!("settings.later.named_versions_and_automatic_backups_come"), 32.0);
        },
    );
    // The Revisions dialog is a window over the drawing: Settings, which covers the window, closes first.
    if revisions {
        t.close_settings();
        t.open_revisions();
    }
}

/// Settings ▸ Shortcuts: the keys, read only.
pub(crate) fn shortcuts(ui: &mut egui::Ui) {
    ui.set_max_width(760.0);
    card(
        ui,
        tr!("settings.later.keys"),
        |ui| {
            ui.label(
                egui::RichText::new(tr!("settings.later.changing_a_key_comes_later")).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
            );
        },
        |ui| {
            for (k, what) in KEYS {
                row(ui, crate::text::label(what), |ui| {
                    ecad_widgets::prim::keycap(ui, k);
                });
            }
        },
    );
}
