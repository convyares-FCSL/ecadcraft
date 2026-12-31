//! A project made from another one, or from a sample, beside the window: a large one takes seconds to read.
//!
//! # Semantics
//! - A dialog says what is being done, and its **Cancel** ends it: no project is made.
//! - Cancelled, or not made because of a fault, New project's dialog comes back with everything that was typed in it.
//! - The project is shown once it is whole. Its file is made after that, while it can be worked on.
//!
//! Excluded: what is kept of the other project ([`ecad_electrical::template`]) and reading it ([`ecad_engine::template`]).

use std::sync::Arc;
use std::time::Duration;

use ecad_engine::background::{At, Jobs};
use ecad_engine::project::Opening;
use ecad_engine::template::{Part, Progress};
use ecad_engine::{ProjectError, session_seed};
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind};
use eframe::egui;

use crate::AppError;
use crate::shell::app::{App, NewProject};

/// The dialog, and its **Cancel**.
pub const DIALOG: &str = "ecad.making";
pub const CANCEL: &str = "ecad.making.cancel";

/// How often the window looks whether it is made.
const LOOK: Duration = Duration::from_millis(50);
/// The one job there is: nothing it was asked for can change while it runs.
const AT: At = At { project: ecad_model::ProjectId(0), head: 0 };

/// A project being made.
pub(crate) struct Making {
    /// What it is called, and the file it starts from.
    name: String,
    from: String,
    asked: NewProject,
    progress: Arc<Progress>,
    job: Jobs<Result<Opening, ProjectError>>,
}

impl App {
    /// Make the project `name` from the one in the file `from`, as New project's dialog `asked`, on the background pool.
    pub(crate) fn start_making(&mut self, from: String, name: String, asked: NewProject) {
        let settings = crate::shell::host::host().settings.clone();
        let (progress, seed) = (Arc::new(Progress::default()), session_seed());
        let mut job = Jobs::default();
        let (path, called, seen) = (from.clone(), name.clone(), progress.clone());
        job.spawn(AT, move || ecad_engine::template::make(&path, &called, seed, &settings, &seen));
        self.files.making = Some(Box::new(Making { name, from, asked, progress, job }));
    }

    /// Show the project being made once it is there. Called every frame.
    pub(crate) fn follow_making(&mut self, ctx: &egui::Context) {
        let Some(m) = self.files.making.as_mut() else { return };
        let Some(done) = m.job.take(AT).pop() else {
            ctx.request_repaint_after(LOOK);
            return;
        };
        let Some(m) = self.files.making.take() else { return };
        let made = done.unwrap_or_else(|e| Err(ProjectError::refused(e.to_string()))).map_err(AppError::from);
        let shown = made
            .and_then(|o| o.attach(&mut self.cad.session).map_err(|e| AppError::from(ProjectError::from(e))))
            .and_then(|(p, _)| self.show_new(p, &m.name, Some(m.asked)));
        match shown {
            Ok(()) => self.shell.home.asked = None,
            Err(e) => self.not_made(&e),
        }
        ctx.request_repaint();
    }

    /// The new project could not be made: why, over New project's dialog as it was.
    pub(crate) fn not_made(&mut self, why: &AppError) {
        self.show_error(why.to_string());
        self.ask_again();
    }

    /// What is being done for the new project, and a way to end it.
    pub(crate) fn making_dialog(&mut self, ctx: &egui::Context) {
        let Some(m) = &self.files.making else { return };
        let from = std::path::Path::new(&m.from).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let (heading, does) = (tr!("shell.making.making_name", name = m.name.clone()), words(m.progress.part(), &from));
        ecad_widgets::live::announce_new(ctx, "ecad.making.said", &does);
        let shown = Dialog::new(egui::Id::unique(DIALOG), &heading, DIALOG).small().show(
            ctx,
            |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(ecad_widgets::tokens::ui_type::BODY.line));
                    prim::body(ui, &does, false);
                });
            },
            |ui| action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, CANCEL, None).clicked(),
        );
        if shown.footer || shown.closed {
            m.progress.stop();
            self.files.making = None;
            self.ask_again();
        }
    }
}

/// What `part` is, and which of the three it is; `from` is the name of the other project.
fn words(part: Part, from: &str) -> String {
    match part {
        Part::Reading => tr!("shell.making.reading", name = from),
        Part::Taking => tr!("shell.making.taking").to_string(),
        Part::Listing => tr!("shell.making.listing").to_string(),
    }
}
