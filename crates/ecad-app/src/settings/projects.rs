//! Settings ▸ Projects and copies: where ECAD keeps a project's daily copies and how many. For this computer.

use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use eframe::egui;

use crate::settings::{card, row};
use crate::shell::app::App;
use crate::shell::pick::{PathKind, PathSpec, path_field};

/// The folder of the daily copies.
pub const COPIES_FOLDER: &str = "settings.projects.copies_folder";
/// The button that goes back to ECAD's own folder.
pub const OWN_FOLDER: &str = "settings.projects.own_folder";
/// The numbers of days offered.
const DAYS: [u16; 4] = [3, ecad_engine::copies::DAYS, 14, 30];

const FOLDERS: PathSpec = PathSpec { kind: PathKind::Folder, types: None, purpose: "ecad.copies" };

fn note(ui: &mut egui::Ui, words: &str) {
    ui.label(egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
}

/// The row of a folder of this computer: `chosen`, or `own` while none is, and under it a button back to that one.
fn folder(ui: &mut egui::Ui, chosen: &mut String, own: &str, id: &str, back: (&str, &str)) {
    let mut path = if chosen.is_empty() { own.to_string() } else { chosen.clone() };
    row(ui, tr!("devices.renumber_dialog.folder"), |ui| path_field(ui, &mut path, id, FOLDERS, None));
    *chosen = if path.trim() == own || path.trim().is_empty() { String::new() } else { path };
    if !chosen.is_empty() {
        let r = ui.add(ecad_widgets::prim::Button::new(back.0).small());
        ecad_widgets::prim::author_id(&r, back.1);
        if r.clicked() {
            chosen.clear();
        }
    }
}

/// Draw the section.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    ui.set_max_width(ui.available_width().min(760.0));
    let own = t.own_copies_folder().map(|f| f.display().to_string()).unwrap_or_default();
    let state = &mut t.shell.state;
    card(
        ui,
        tr!("settings.projects.daily_copies"),
        |_| {},
        |ui| {
            note(ui, tr!("settings.projects.copies_note"));
            let label = tr!("settings.projects.days_kept");
            let mut choices = DAYS.to_vec();
            if !choices.contains(&state.copies_kept) {
                choices.push(state.copies_kept);
            }
            let names: Vec<String> = choices.iter().map(ToString::to_string).collect();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut at = choices.iter().position(|d| *d == state.copies_kept).unwrap_or(0);
            row(ui, label, |ui| Select::new(&mut at, &names, label).show(ui));
            state.copies_kept = choices.get(at).copied().unwrap_or(ecad_engine::copies::DAYS);
            folder(ui, &mut state.copies_folder, &own, COPIES_FOLDER, (tr!("settings.projects.use_own_folder"), OWN_FOLDER));
            note(ui, tr!("settings.projects.folder_note"));
        },
    );
}
