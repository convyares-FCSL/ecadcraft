//! New project: the name, the folder and what it starts from, asked before it is made.

use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use super::{Do, NEW_FOLDER, NEW_NAME, NEW_STANDARD, NEW_STANDARD_FROM, StartStandard};
use crate::shell::app::App;
use crate::shell::title_bar;

/// The New project dialog: name, folder, the standard and the language in use.
pub(crate) fn new_dialog(t: &mut App, ctx: &egui::Context) {
    // A new project starts on the built-in standard, in the language shown.
    let language =
        crate::languages::Language::parse(crate::text::current()).and_then(crate::languages::Language::native_name).unwrap_or(crate::text::current());
    let Some(d) = &mut t.shell.home.new else { return };
    let no_folder = d.folder.trim().is_empty().then_some(tr!("shell.home.choose_a_folder"));
    let not_yet = d.name.trim().is_empty().then_some(tr!("history.panel.name")).or(no_folder);
    let title = crate::text::label(title_bar::NEW);
    let mut enter = false;
    let shown = Dialog::new(egui::Id::unique("ecad.home.new"), title, "ecad.home.new").medium().show(
        ctx,
        |ui| {
            prim::heading(ui, tr!("inspector.checks_tab.project"));
            let name =
                control::row(ui, tr!("history.panel.name"), |ui| TextEntry::new(&mut d.name, tr!("history.panel.name")).author_id(NEW_NAME).show(ui));
            if name.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                enter = not_yet.is_none();
            }
            if !d.focused {
                name.request_focus();
                d.focused = true;
            }
            control::row(ui, tr!("devices.renumber_dialog.folder"), |ui| {
                crate::shell::pick::path_field(
                    ui,
                    &mut d.folder,
                    NEW_FOLDER,
                    crate::shell::pick::PathSpec::folder(crate::shell::pick::PROJECTS),
                    None,
                )
            });
            match &d.missing {
                Some(folder) if d.folder.trim().is_empty() => prim::note(ui, &tr!("shell.home.folder_gone", folder = folder), Tone::Warning),
                _ => prim::note(ui, tr!("shell.home.folder_hint"), Tone::Neutral),
            };
            let fixed = tr!("shell.home.why_fixed");
            match &d.sample {
                Some(sample) => {
                    control::row(ui, tr!("shell.home.starts_from"), |ui| {
                        control::read_text(ui, &sample.name, Default::default(), tr!("shell.home.starts_from"))
                    });
                }
                None => standard(ui, d),
            }
            control::row(ui, tr!("settings.appearance.language"), |ui| {
                Select::new(&mut 0, &[language], tr!("settings.appearance.language"))
                    .author_id("ecad.home.new.language")
                    .read_only(true)
                    .show(ui)
                    .on_hover_text(fixed)
            });
        },
        |ui| {
            let create = action(ui, tr!("shell.home.create"), Kind::Primary, tr!("shell.home.create"), not_yet).clicked();
            let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, tr!("agent.undo_session.cancel"), None).clicked();
            (create, cancel)
        },
    );
    let step = if shown.footer.0 || enter { Some(Do::Create(d.clone())) } else { (shown.footer.1 || shown.closed).then_some(Do::CancelNew) };
    if let Some(step) = step {
        t.home_do(step);
    }
}

/// The standard the project starts on, and the project it is copied from.
fn standard(ui: &mut egui::Ui, d: &mut super::NewDraft) {
    let mut which = usize::from(d.standard == StartStandard::FromProject);
    control::row(ui, tr!("library.browser.standard"), |ui| {
        Select::new(&mut which, &[tr!("shell.home.standard_iec"), tr!("shell.home.standard_from_project")], tr!("library.browser.standard"))
            .author_id(NEW_STANDARD)
            .show(ui)
    });
    d.standard = if which == 1 { StartStandard::FromProject } else { StartStandard::Iec };
    if d.standard == StartStandard::FromProject {
        control::row(ui, tr!("shell.home.standard_project"), |ui| {
            crate::shell::pick::path_field(ui, &mut d.standard_from, NEW_STANDARD_FROM, crate::shell::pick::ECAD_FILE, None)
        });
    }
}
