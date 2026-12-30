//! New project: the name, the project number, the folder, what it starts from and the language of its drawings, asked before
//! it is made. **More** has the other details its title block prints. Only the name and the folder are needed.

use ecad_model::{Language, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use super::{Do, NEW_FACT, NEW_FOLDER, NEW_LANGUAGE, NEW_MORE, NEW_NAME, NEW_STANDARD, NEW_STANDARD_FROM, NewDraft, StartStandard};
use crate::settings::project::detail_label;
use crate::shell::app::App;
use crate::shell::title_bar;

/// The New project dialog.
pub(crate) fn new_dialog(t: &mut App, ctx: &egui::Context) {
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
            fact(ui, "project_number", detail_label("project_number"), &mut d.facts.project_number);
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
            match &d.sample {
                Some(sample) => {
                    control::row(ui, tr!("shell.home.starts_from"), |ui| {
                        control::read_text(ui, &sample.name, Default::default(), tr!("shell.home.starts_from"))
                    });
                }
                None => standard(ui, d),
            }
            language(ui, d);
            more(ui, d);
        },
        |ui| {
            let create = action(ui, tr!("shell.home.create"), Kind::Primary, tr!("shell.home.create"), not_yet).clicked();
            let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, tr!("agent.undo_session.cancel"), None).clicked();
            (create, cancel)
        },
    );
    let step =
        if shown.footer.0 || enter { Some(Do::Create(Box::new(d.clone()))) } else { (shown.footer.1 || shown.closed).then_some(Do::CancelNew) };
    if let Some(step) = step {
        t.home_do(step);
    }
}

/// The standard the project starts on, and the project it is copied from.
fn standard(ui: &mut egui::Ui, d: &mut NewDraft) {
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

/// The language the drawings print in: one of those there are, or the one of the standard or sample it starts from.
fn language(ui: &mut egui::Ui, d: &mut NewDraft) {
    let own = match (&d.sample, d.standard) {
        (Some(_), _) => tr!("shell.home.language_of_sample"),
        (None, StartStandard::FromProject) => tr!("shell.home.language_of_standard"),
        // The built-in standard is in English.
        (None, StartStandard::Iec) => "",
    };
    let all: Vec<Option<Language>> = (!own.is_empty()).then_some(None).into_iter().chain(Language::ALL.iter().copied().map(Some)).collect();
    let names: Vec<&str> = all.iter().map(|l| l.map_or(own, |l| crate::languages::Language::of_drawing(l).name())).collect();
    let chosen = d.language.or_else(|| own.is_empty().then(Language::default));
    let was = all.iter().position(|l| *l == chosen).unwrap_or(0);
    let mut at = was;
    let label = tr!("shell.home.drawings_in");
    control::row(ui, label, |ui| Select::new(&mut at, &names, label).author_id(NEW_LANGUAGE).show(ui));
    if at != was {
        d.language = all.get(at).copied().flatten();
    }
    prim::note(ui, tr!("shell.home.drawings_in_how"), Tone::Neutral);
}

/// The other details of the title block, folded away until they are wanted.
fn more(ui: &mut egui::Ui, d: &mut NewDraft) {
    let head = ecad_widgets::panel::section_header(ui, d.more, tr!("inspector.device.more"), tr!("shell.home.more_what"));
    prim::author_id(&head, NEW_MORE);
    if head.clicked() {
        d.more = !d.more;
    }
    if !d.more {
        return;
    }
    let f = &mut d.facts;
    for (key, value) in [("customer", &mut f.customer), ("site", &mut f.site), ("company", &mut f.company), ("drawing_number", &mut f.drawing_number)]
    {
        fact(ui, key, detail_label(key), value);
    }
    fact(ui, "drawn", tr!("shell.home.drawn_by"), &mut f.drawn);
}

/// The box of one detail of the project.
fn fact(ui: &mut egui::Ui, key: &str, label: &str, value: &mut String) {
    control::row(ui, label, |ui| TextEntry::new(value, label).author_id(&format!("{NEW_FACT}{key}")).show(ui));
}
