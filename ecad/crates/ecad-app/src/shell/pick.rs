//! The system's own file pickers: Open, Save As, and the files and folders that exports and Place drawing use.
//!
//! The program installs a picker service ([`crate::shell::app::Files::picker`]; the desktop installs the native
//! panels, which never block the window). A pick is asked for with what its answer is for ([`PickFor`]) and
//! answered on a later frame ([`App::take_picks`]); the path chosen then goes where a typed path goes: the same
//! command (`saveas`, `printbook`, `exportdxf`, `release`, `panelexport`, `underlay`) through the same field, so agents and the command
//! line still pass a path. Without a service that can pick (headless runs), Open and Save As show the app's own
//! path dialog and the **Choose…** buttons are greyed, with the path typed instead.
//!
//! # Semantics
//! - Open asks for the file first and closes the current project only once a file is chosen; Cancel keeps it.
//! - Save As lets the system's dialog make folders and ask about replacing a file, so the chosen path is saved to
//!   with no further question. A Save As that a close waits for continues the close once saved; Cancel keeps the
//!   project open.
//! - A pick starts in the folder of the path it replaces (or the default projects folder) and suggests its file name.
//! - A picker that cannot be shown says so, and Open and Save As fall back to the path dialog.

use std::path::{Path, PathBuf};

use craft_host::{PickRequest, Picked};
use ecad_text_macros::tr;

use crate::shell::app::{App, DialogKind};

/// What a pick's answer is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickFor {
    /// The project file to open.
    OpenProject,
    /// Where Save As writes the project.
    SaveAs,
    /// Publish's PDF file.
    PdfFile,
    /// Publish's DXF folder.
    DxfFolder,
    /// The folder a release writes into.
    ReleaseFolder,
    /// Where Panels ▸ 3D's Export for 3D writes.
    ThreeDExport,
    /// The drawing Panels ▸ 3D's Place drawing reads.
    PlaceDrawing,
    /// The folder of Home's New project.
    NewProjectFolder,
    /// The project whose standard Home's New project copies.
    NewProjectStandard,
}

/// The purposes the service remembers a last folder for.
const PROJECTS: &str = "project";
const OUTPUTS: &str = "export";
const DRAWINGS: &str = "drawing";

/// A **Choose…** button beside a path field; greyed, saying the path is typed, where no picker can be shown.
/// Whether it was clicked.
pub(crate) fn choose_button(ui: &mut eframe::egui::Ui, can_pick: bool) -> bool {
    let b = ecad_widgets::prim::Button::new(tr!("publish.choose")).small();
    let b = if can_pick { b } else { b.disabled(tr!("shell.pick.type_the_path_no_file_dialog")) };
    ui.add(b).clicked()
}

impl App {
    /// Whether the installed service can show the system's pickers (the **Choose…** buttons are greyed otherwise).
    #[must_use]
    pub fn can_pick(&self) -> bool {
        self.files.picker.can_pick()
    }

    /// Whether a pick is waiting for its answer.
    #[must_use]
    pub fn picking(&self) -> bool {
        !self.files.picks.is_empty()
    }

    /// Ask the system's picker for `what`. Without a picker, Open and Save As show the app's path dialog and the
    /// rest do nothing (their path is typed).
    pub fn choose_file(&mut self, what: PickFor) {
        if !self.can_pick() {
            match what {
                PickFor::OpenProject => self.close_then(crate::shell::app::AfterClose::Open),
                PickFor::SaveAs => {
                    let closing = self.files.pick_close.take();
                    self.show_path_dialog(DialogKind::SaveAs, closing);
                }
                _ => {}
            }
            return;
        }
        let Some(request) = self.request_for(what) else { return };
        let id = self.files.picker.pick(request);
        self.files.picks.push((id, what));
    }

    /// The request for `what`: its file types, the folder to start in and the suggested name.
    fn request_for(&mut self, what: PickFor) -> Option<PickRequest> {
        let default = self.resolve(&self.in_default_folder("")).ok();
        let file = |typed: &str| -> Option<PathBuf> { (!typed.trim().is_empty()).then(|| PathBuf::from(typed.trim())) };
        let start = |dir: Option<PathBuf>, r: PickRequest| match dir.or_else(|| default.clone()) {
            Some(d) => r.directory(d),
            None => r,
        };
        let named = |path: Option<&Path>, r: PickRequest| match path.and_then(Path::file_name) {
            Some(n) => r.file_name(n.to_string_lossy()),
            None => r,
        };
        Some(match what {
            PickFor::OpenProject => {
                let here = self.status().and_then(|s| s.file.path).as_deref().and_then(file).and_then(|p| p.parent().map(Path::to_path_buf));
                start(here, PickRequest::open(PROJECTS).title(tr!("shell.pick.open_project")).filter(tr!("shell.pick.ecad_project"), &["ecad"]))
            }
            PickFor::SaveAs => {
                let status = self.status();
                let current = status.as_ref().and_then(|s| s.file.path.as_deref()).and_then(file);
                let name = status.map(|s| format!("{}.ecad", s.name.to_lowercase())).unwrap_or_else(|| "project.ecad".into());
                let r = PickRequest::save(PROJECTS)
                    .title(tr!("shell.pick.save_project_as"))
                    .filter(tr!("shell.pick.ecad_project"), &["ecad"])
                    .suggested_extension("ecad")
                    .save_as(true);
                // A first save starts in the default projects folder, made for it if missing (as a typed save does).
                if current.is_none()
                    && let Some(d) = &default
                {
                    let _ = ecad_engine::ensure_default_folder(&d.join(&name), d);
                }
                let r = start(current.as_deref().and_then(Path::parent).map(Path::to_path_buf), r);
                match current {
                    Some(p) => named(Some(&p), r),
                    None => r.file_name(name),
                }
            }
            PickFor::PdfFile => {
                let at = file(&self.dialogs.print_book.as_ref()?.path);
                let r = PickRequest::save(OUTPUTS).title(tr!("shell.pick.save_the_pdf")).filter("PDF", &["pdf"]).suggested_extension("pdf");
                named(at.as_deref(), start(at.as_deref().and_then(Path::parent).map(Path::to_path_buf), r))
            }
            PickFor::DxfFolder => {
                start(file(&self.publish.dxf_folder), PickRequest::folder(OUTPUTS).title(tr!("shell.pick.folder_for_the_dxf_files")))
            }
            PickFor::ReleaseFolder => {
                let at = file(&self.dialogs.release.as_ref()?.folder);
                start(
                    at.as_deref().and_then(Path::parent).map(Path::to_path_buf),
                    PickRequest::folder(OUTPUTS).title(tr!("shell.pick.folder_for_the_release")),
                )
            }
            PickFor::ThreeDExport => {
                let at = file(&self.shell.panels.three_d.export_path);
                let r = PickRequest::save(OUTPUTS).title(tr!("shell.pick.export_for_3d")).filter("JSON", &["json"]).suggested_extension("json");
                named(at.as_deref(), start(at.as_deref().and_then(Path::parent).map(Path::to_path_buf), r))
            }
            PickFor::PlaceDrawing => {
                let at = file(&self.shell.panels.three_d.drawing_path);
                let r = PickRequest::open(DRAWINGS).title(tr!("shell.pick.drawing_to_place")).filter("DXF", &["dxf"]);
                start(at.as_deref().and_then(Path::parent).map(Path::to_path_buf), r)
            }
            PickFor::NewProjectFolder => {
                let at = self.shell.home.new.as_ref().map(|d| d.folder.clone()).and_then(|f| self.resolve(&f).ok());
                start(at, PickRequest::folder(PROJECTS).title(tr!("shell.pick.folder_for_the_project")))
            }
            PickFor::NewProjectStandard => start(
                None,
                PickRequest::open(PROJECTS)
                    .title(tr!("shell.pick.project_to_copy_the_standard_of"))
                    .filter(tr!("shell.pick.ecad_project"), &["ecad"]),
            ),
        })
    }

    /// Take the answers that came in and carry each out. Called every frame.
    pub fn take_picks(&mut self) {
        let waiting = std::mem::take(&mut self.files.picks);
        for (id, what) in waiting {
            match self.files.picker.take_answer(id) {
                Some(picked) => self.answered(what, picked),
                None => self.files.picks.push((id, what)),
            }
        }
    }

    fn answered(&mut self, what: PickFor, picked: Picked) {
        if let Picked::Unavailable(why) = &picked {
            self.dialogs.notice = Some(tr!("shell.pick.the_file_dialog_could_not_be_shown", why = why.clone()).to_string());
            match what {
                PickFor::OpenProject => self.close_then(crate::shell::app::AfterClose::Open),
                PickFor::SaveAs => {
                    let closing = self.files.pick_close.take();
                    self.show_path_dialog(DialogKind::SaveAs, closing);
                }
                _ => {}
            }
            return;
        }
        let Some(path) = picked.first_path() else {
            if what == PickFor::SaveAs && self.files.pick_close.take().is_some() {
                self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
                self.sync_keep_open();
            }
            return;
        };
        let text = path.to_string_lossy().into_owned();
        match what {
            PickFor::OpenProject => {
                self.files.pending_open = Some(text);
                self.close_then(crate::shell::app::AfterClose::Open);
            }
            PickFor::SaveAs => self.save_as_picked(&text),
            PickFor::PdfFile => {
                if let Some(d) = &mut self.dialogs.print_book {
                    d.path = text;
                    d.error = None;
                }
            }
            PickFor::DxfFolder => self.publish.dxf_folder = text,
            PickFor::ReleaseFolder => {
                if let Some(d) = &mut self.dialogs.release {
                    d.folder = text;
                }
            }
            PickFor::ThreeDExport => self.shell.panels.three_d.export_path = text,
            PickFor::PlaceDrawing => self.shell.panels.three_d.drawing_path = text,
            PickFor::NewProjectFolder => {
                if let Some(d) = &mut self.shell.home.new {
                    d.folder = text;
                }
            }
            PickFor::NewProjectStandard => {
                if let Some(d) = &mut self.shell.home.new {
                    d.standard_from = text;
                }
            }
        }
    }

    /// Save As to the path the system's dialog chose (it has asked about replacing already); a close that waits
    /// for it goes on once saved. A failure is shown in a dialog and the close, if any, is cancelled.
    fn save_as_picked(&mut self, path: &str) {
        let closing = self.files.pick_close.take();
        self.files.confirming_close = closing.is_some();
        match self.save_as_checked(path, true) {
            Ok(()) => {
                if let Some(closing) = closing {
                    // Saved: let CADCraft carry on closing (its Save finds nothing left to write).
                    self.cad.closing = Some(closing);
                    self.cad.answer_close(cadcraft_ui_egui::closing::Choice::Save);
                    self.after_logic();
                }
            }
            Err(e) => {
                self.dialogs.notice = Some(e.to_string());
                if closing.is_some() {
                    self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
                }
            }
        }
        self.files.confirming_close = false;
        self.sync_keep_open();
    }
}
