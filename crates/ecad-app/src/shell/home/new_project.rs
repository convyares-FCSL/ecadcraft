//! New project: the name, the project number, the folder, what it starts from and the language of its drawings, asked before
//! it is made. What it takes from a sample or a template, and what starts empty, is said beside the choice. **More** has the other details its title block prints. Only the name and the folder are needed.

use ecad_engine::samples::Sample;
use ecad_model::{Language, Word as _};
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui;

use super::{
    Do, NEW_FACT, NEW_FOLDER, NEW_LANGUAGE, NEW_MORE, NEW_NAME, NEW_STANDARD, NEW_STANDARD_FROM, NEW_START, NEW_TEMPLATE, NewDraft, StartFrom,
    StartStandard,
};
use crate::settings::project::detail_label;
use crate::shell::app::App;
use crate::shell::title_bar;

/// The New project dialog.
pub(crate) fn new_dialog(t: &mut App, ctx: &egui::Context) {
    if t.shell.home.new.is_none() {
        return;
    }
    // A list that cannot be read is said in the Samples view.
    let samples = t.samples().unwrap_or_default();
    let Some(d) = &mut t.shell.home.new else { return };
    let no_folder = d.folder.trim().is_empty().then_some(tr!("shell.home.choose_a_folder"));
    let no_template = matches!(&d.start, StartFrom::Template(p) if p.trim().is_empty()).then_some(tr!("shell.home.choose_template"));
    let not_yet = d.name.trim().is_empty().then_some(tr!("history.panel.name")).or(no_folder).or(no_template);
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
            start(ui, d, samples);
            if d.start == StartFrom::Nothing {
                standard(ui, d);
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

/// What the project starts from: nothing, one of the `samples`, or a project of the person's own; and what it has of it.
fn start(ui: &mut egui::Ui, d: &mut NewDraft, samples: Vec<Sample>) {
    let mut all: Vec<StartFrom> = std::iter::once(StartFrom::Nothing).chain(samples.into_iter().map(StartFrom::Sample)).collect();
    all.push(if let StartFrom::Template(_) = &d.start { d.start.clone() } else { StartFrom::Template(String::new()) });
    if !all.contains(&d.start) {
        // A sample opened from elsewhere is not on the list.
        all.insert(1, d.start.clone());
    }
    let names: Vec<String> = all
        .iter()
        .map(|s| match s {
            StartFrom::Nothing => tr!("shell.home.start_empty").to_string(),
            StartFrom::Sample(s) => tr!("shell.home.start_sample", name = s.name.clone()),
            StartFrom::Template(_) => tr!("shell.home.start_template").to_string(),
        })
        .collect();
    let was = all.iter().position(|s| *s == d.start).unwrap_or(0);
    let mut at = was;
    let label = tr!("shell.home.starts_from");
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    control::row(ui, label, |ui| Select::new(&mut at, &names, label).author_id(NEW_START).show(ui));
    if at != was {
        d.start = all.swap_remove(at);
    }
    if let StartFrom::Template(path) = &mut d.start {
        control::row(ui, tr!("shell.home.template"), |ui| {
            crate::shell::pick::path_field(ui, path, NEW_TEMPLATE, crate::shell::pick::ECAD_FILE, None)
        });
    }
    if d.start != StartFrom::Nothing {
        prim::note(ui, tr!("shell.home.template_keeps"), Tone::Neutral);
        prim::note(ui, tr!("shell.home.template_empties"), Tone::Neutral);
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

/// The language the drawings print in: one of those there are, or the one of the standard, sample or template it starts from.
fn language(ui: &mut egui::Ui, d: &mut NewDraft) {
    let own = match (&d.start, d.standard) {
        (StartFrom::Sample(_), _) => tr!("shell.home.language_of_sample"),
        (StartFrom::Template(_), _) => tr!("shell.home.language_of_template"),
        (StartFrom::Nothing, StartStandard::FromProject) => tr!("shell.home.language_of_standard"),
        // The built-in standard is in English.
        (StartFrom::Nothing, StartStandard::Iec) => "",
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
