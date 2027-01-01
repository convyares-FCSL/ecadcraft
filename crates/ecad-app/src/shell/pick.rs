//! The system's own file pickers: Open, Save As, and every path a person gives (exports, a page's background, imports).
//!
//! The program installs a picker service ([`crate::shell::app::Files::picker`]; the desktop installs the native
//! panels, which never block the window). A pick is asked for with what its answer is for ([`PickFor`]) and
//! answered on a later frame ([`App::take_picks`]); the path chosen then goes where a typed path went: the same
//! field and the same command (`saveas`, `printbook`, `exportdxf`, `release`, `panelexport`, `underlay`, …), so
//! agents and the command line still pass a path.
//!
//! A path in a panel or dialog is a [`path_field`]: with the system's pickers it shows the path as a read value
//! beside **Choose…**, and the path is only ever chosen; it is typed only where no picker exists (headless runs) or
//! after the system's dialog could not be shown. Open, Save As and one's own settings likewise fall back to
//! the app's own path dialog only then.
//!
//! # Semantics
//! - Open asks for the file first and closes the current project only once a file is chosen; Cancel keeps it.
//! - Save As lets the system's dialog make folders and ask about replacing a file, so the chosen path is saved to
//!   with no further question. A Save As that a close waits for continues the close once saved; Cancel keeps the
//!   project open.
//! - Find the file, on Home, closes nothing: the file chosen is compared with the project it is sought for.
//! - A pick starts in the folder of the path it replaces (or the folder for new projects) and suggests its file name.
//! - A picker that cannot be shown says so; from then on paths are typed in this session.

use std::path::{Path, PathBuf};

use craft_host::{PickRequest, Picked};
use ecad_file::binding::ENDING;
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::shell::app::{App, DialogKind};

/// What a pick's answer is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickFor {
    /// The project file to open.
    OpenProject,
    /// Where the project on Home's list with this path is now.
    FindProject(String),
    /// Where Save As writes the project.
    SaveAs,
    /// Publish's PDF file (its folder and name fields).
    PdfFile,
    /// A picture to add to the project, or to put in place of this image.
    Image(Option<ecad_model::ImageId>),
    /// A picture that goes with a report of a problem.
    ReportPicture,
    /// The DXF to put on the page shown as its background.
    Background,
    /// The test to try the circuit with.
    Test,
    /// Where the test shown is written, or what came of it.
    SaveTest(crate::simulation::script::Kept),
    /// Where the PDF of the test results is written.
    TestsPdf,
    /// Where the graph of the circuit tried is written.
    SaveGraph(crate::simulation::graph::GraphFile),
    /// Where ECADCraft's certificate is written, for an OPC UA server.
    SaveCertificate,
    /// Where one's own settings are written.
    SaveOwnSettings,
    /// The file of one's own settings to take in.
    OpenOwnSettings,
    /// The library file to open.
    Library,
    /// The [`path_field`] with this id.
    Field(String),
}

/// What a [`path_field`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    /// An existing file, read.
    Open,
    /// A file to write.
    Save,
    /// A folder.
    Folder,
}

/// A [`path_field`]'s kind, its file type (name and extensions; none offers every file) and the purpose the
/// system remembers a last folder for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PathSpec {
    pub kind: PathKind,
    pub types: Option<(&'static str, &'static [&'static str])>,
    pub purpose: &'static str,
}

impl PathSpec {
    /// An existing file of `types`, for `purpose`.
    #[must_use]
    pub const fn open(purpose: &'static str, types: Option<(&'static str, &'static [&'static str])>) -> Self {
        PathSpec { kind: PathKind::Open, types, purpose }
    }
    /// A file of `types` to write, for `purpose`.
    #[must_use]
    pub const fn save(purpose: &'static str, types: Option<(&'static str, &'static [&'static str])>) -> Self {
        PathSpec { kind: PathKind::Save, types, purpose }
    }
    /// A folder, for `purpose`.
    #[must_use]
    pub const fn folder(purpose: &'static str) -> Self {
        PathSpec { kind: PathKind::Folder, types: None, purpose }
    }
}

/// The purposes the service remembers a last folder for.
pub const PROJECTS: &str = "project";
pub const OUTPUTS: &str = "export";
pub const DRAWINGS: &str = "drawing";
pub const TABLES: &str = "table";
pub const PICTURES: &str = "picture";
pub const TESTS: &str = "test";
/// A library file's folder.
pub const LIBRARIES: &str = "library";

/// One's own settings in a file.
const SETTINGS: &str = "ecad.settings";

/// The extensions of a picture file.
pub const PICTURE_TYPES: &[&str] = &["png", "jpg", "jpeg"];

/// The paths most fields hold.
pub const ECAD_FILE: PathSpec = PathSpec::open(PROJECTS, Some(("ECAD", &[ENDING])));
pub const DXF_FILE: PathSpec = PathSpec::open(DRAWINGS, Some(("DXF", &["dxf"])));
pub const LOGO_FILE: PathSpec = PathSpec::open(PICTURES, Some(("PNG, JPEG, DXF", &["png", "jpg", "jpeg", "dxf"])));
pub const CSV_FILE: PathSpec = PathSpec::open(TABLES, Some(("CSV", &["csv", "txt"])));
pub const CSV_OUT: PathSpec = PathSpec::save(OUTPUTS, Some(("CSV", &["csv"])));
pub const XLSX_OUT: PathSpec = PathSpec::save(OUTPUTS, Some(("Excel", &["xlsx"])));
pub const PDF_OUT: PathSpec = PathSpec::save(OUTPUTS, Some(("PDF", &["pdf"])));

/// The file a list is written to, of the kind `path` names.
pub(crate) fn list_out(path: &str) -> PathSpec {
    if ecad_electrical::reports::is_excel(path) { XLSX_OUT } else { CSV_OUT }
}

/// The frame's facts the app leaves for the fields, and the picks the fields ask for, in egui's frame data.
const CAN: &str = "ecad.pick.can";
const TYPED: &str = "ecad.pick.typed";
const ASKED: &str = "ecad.pick.asked";

/// The room **Choose…** takes beside the entry, and the narrowest entry.
const MIN_W: f32 = 120.0;

fn answer_id(id: &str) -> egui::Id {
    egui::Id::unique(("ecad.pick.answer", id))
}

/// A **Choose…** button beside a path; greyed, saying the path is typed, where no picker can be shown.
/// Whether it was clicked.
pub(crate) fn choose_button(ui: &mut egui::Ui, can_pick: bool) -> bool {
    let b = ecad_widgets::prim::Button::new(tr!("publish.choose")).small();
    let b = if can_pick { b } else { b.disabled(tr!("shell.pick.type_the_path_no_file_dialog")) };
    ui.add(b).clicked()
}

/// Whether paths are typed in this frame (no system picker, or it could not be shown).
#[must_use]
pub(crate) fn typed(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::unique(TYPED))).unwrap_or(true)
}

/// A path a person gives: with the system's pickers, the path as a read value and **Choose…** beside it; where
/// paths are typed, an entry (and **Choose…** greyed). `id` names the field (its accessible name, and the pick's
/// answer). A path chosen in an earlier frame is put in `path` here. The entry's response.
pub fn path_field(ui: &mut egui::Ui, path: &mut String, id: &str, spec: PathSpec, width: Option<f32>) -> egui::Response {
    if let Some(chosen) = take_answer(ui.ctx(), id) {
        *path = chosen;
    }
    let typed = typed(ui.ctx());
    let can = ui.data(|d| d.get_temp::<bool>(egui::Id::unique(CAN))).unwrap_or(false);
    ui.horizontal(|ui| {
        // The entry leaves room for **Choose…** in the width it is given (by default the row's).
        let choose = crate::shell::bar::text_width(ui, tr!("publish.choose"), ui_type::BODY_EMPHASIS) + 2.0 * space::L;
        let all = width.unwrap_or_else(|| ui.available_width());
        let end = ui.cursor().left() + all;
        let w = all - choose.ceil() - space::M;
        let entry = ecad_widgets::control::TextEntry::new(path, tr!("shell.pick.path")).author_id(id).read_only(!typed).width(w.max(MIN_W));
        let r = entry.show(ui);
        // At the right end of the width, where the boxes of the other rows end.
        let rest = egui::vec2((end - ui.cursor().left()).max(choose), ecad_widgets::tokens::size::CONTROL);
        let left = egui::Layout::right_to_left(egui::Align::Center);
        if ui.allocate_ui_with_layout(rest, left, |ui| choose_button(ui, can)).inner {
            ask_path(ui.ctx(), id, spec, path);
        }
        r
    })
    .inner
}

/// The path chosen for `id` in an earlier frame ([`ask_path`]), once.
pub(crate) fn take_answer(ctx: &egui::Context, id: &str) -> Option<String> {
    ctx.data_mut(|d| d.remove_temp::<String>(answer_id(id)))
}

/// Ask for the system's picker for the [`path_field`] `id`, starting from its path `current` (what **Choose…**
/// does). The app shows it at the end of the frame; the path chosen comes back to the field.
pub fn ask_path(ctx: &egui::Context, id: &str, spec: PathSpec, current: &str) {
    let at = (!current.trim().is_empty()).then(|| PathBuf::from(current.trim()));
    let mut r = match spec.kind {
        PathKind::Open => PickRequest::open(spec.purpose),
        PathKind::Save => PickRequest::save(spec.purpose),
        PathKind::Folder => PickRequest::folder(spec.purpose),
    };
    if let Some((name, exts)) = spec.types {
        r = r.filter(name, exts);
        if spec.kind == PathKind::Save
            && let Some(first) = exts.first()
        {
            r = r.suggested_extension(*first);
        }
    }
    let dir = match spec.kind {
        PathKind::Folder => at.clone(),
        _ => at.as_deref().and_then(Path::parent).map(Path::to_path_buf),
    };
    if let Some(d) = dir.filter(|d| !d.as_os_str().is_empty()) {
        r = r.directory(d);
    }
    if spec.kind == PathKind::Save
        && let Some(n) = at.as_deref().and_then(Path::file_name)
    {
        r = r.file_name(n.to_string_lossy());
    }
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Vec<(String, PickRequest)>>(egui::Id::unique(ASKED)).push((id.to_string(), r)));
}

impl App {
    /// Whether the installed service can show the system's pickers (the **Choose…** buttons are greyed otherwise).
    #[must_use]
    pub fn can_pick(&self) -> bool {
        self.files.picker.can_pick()
    }

    /// Whether paths are typed: no system picker, or one that could not be shown this session.
    #[must_use]
    pub fn typed_paths(&self) -> bool {
        !self.can_pick() || self.files.picker_failed
    }

    /// Whether a pick is waiting for its answer.
    #[must_use]
    pub fn picking(&self) -> bool {
        !self.files.picks.is_empty()
    }

    /// Ask the system's picker for `what`. Where paths are typed, the app's path dialog asks for a file
    /// that has no path box of its own.
    pub fn choose_file(&mut self, what: PickFor) {
        if self.typed_paths() {
            self.type_file(what);
            return;
        }
        let Some(request) = self.request_for(&what) else { return };
        let id = self.files.picker.pick(request);
        self.files.picks.push((id, what));
    }

    /// Ask for `what` with the app's own path dialog. What has a path box of its own is typed there, and nothing is asked.
    fn type_file(&mut self, what: PickFor) {
        match what {
            PickFor::OpenProject => self.close_then(crate::shell::app::AfterClose::Open),
            PickFor::FindProject(path) => self.find_typed(path),
            PickFor::SaveAs => {
                let closing = self.files.pick_close.take();
                self.show_path_dialog(DialogKind::SaveAs, closing);
            }
            PickFor::SaveOwnSettings => self.show_path_dialog(DialogKind::SaveOwnSettings, None),
            PickFor::OpenOwnSettings => self.show_path_dialog(DialogKind::OpenOwnSettings, None),
            _ => {}
        }
    }

    /// The request for `what`: its file types, the folder to start in and the suggested name.
    fn request_for(&mut self, what: &PickFor) -> Option<PickRequest> {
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
                start(here, PickRequest::open(PROJECTS).title(tr!("shell.pick.open_project")).filter(tr!("shell.pick.ecad_project"), &[ENDING]))
            }
            PickFor::FindProject(path) => {
                let was = file(path).and_then(|p| p.parent().map(Path::to_path_buf));
                start(was, PickRequest::open(PROJECTS).title(tr!("shell.home.find_file")).filter(tr!("shell.pick.ecad_project"), &[ENDING]))
            }
            PickFor::SaveAs => {
                let status = self.status();
                let current = status.as_ref().and_then(|s| s.file.path.as_deref()).and_then(file);
                let name = status.map(|s| s.name.to_lowercase()).unwrap_or_else(|| "project".into()) + "." + ENDING;
                let r = PickRequest::save(PROJECTS)
                    .title(tr!("shell.pick.save_project_as"))
                    .filter(tr!("shell.pick.ecad_project"), &[ENDING])
                    .suggested_extension(ENDING)
                    .save_as(true);
                // A first save starts in the folder for new projects; ECAD's own is made for it if missing (as a typed
                // save does), and a chosen one that is gone is not.
                if current.is_none()
                    && let (Some(d), Ok(own)) = (&default, self.resolve(&crate::shell::host::host().default_folder))
                {
                    let _ = ecad_engine::ensure_default_folder(&d.join(&name), &own);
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
            PickFor::Image(_) | PickFor::ReportPicture => {
                start(None, PickRequest::open(PICTURES).title(tr!("shell.pick.choose_a_picture")).filter("PNG, JPEG", PICTURE_TYPES))
            }
            PickFor::Background => start(None, PickRequest::open(DRAWINGS).title(tr!("shell.pick.choose_a_dxf")).filter("DXF", &["dxf"])),
            PickFor::Library => start(None, PickRequest::open(LIBRARIES).title(tr!("libraries.open_a_library")).filter("ECADLIB", &["ecadlib"])),
            PickFor::Test => start(None, PickRequest::open(TESTS).title(tr!("simulation.script.load_title")).filter("JSON", &["json"])),
            PickFor::SaveTest(kept) => {
                let r = PickRequest::save(TESTS).title(tr!("simulation.script.save_title")).filter("JSON", &["json"]).suggested_extension("json");
                start(None, r).file_name(self.simulation.script.file_name(*kept))
            }
            PickFor::TestsPdf => {
                let at = self.export_at();
                let r = PickRequest::save(OUTPUTS).title(tr!("simulation.export.save_title")).filter("PDF", &["pdf"]).suggested_extension("pdf");
                named(at.as_deref(), start(at.as_deref().and_then(Path::parent).map(Path::to_path_buf), r))
            }
            PickFor::SaveGraph(file) => {
                let (kind, ending) = file.kind();
                let r = PickRequest::save(OUTPUTS).title(tr!("simulation.graph.save_title")).filter(kind, &[ending]).suggested_extension(ending);
                start(None, r).file_name(format!("{}.{ending}", tr!("simulation.graph.file")))
            }
            PickFor::SaveCertificate => {
                let r = PickRequest::save(OUTPUTS).title(tr!("simulation.plc.opcua.save_title")).filter("DER", &["der"]).suggested_extension("der");
                start(None, r).file_name("ECADCraft.der")
            }
            PickFor::SaveOwnSettings => {
                let r = PickRequest::save(SETTINGS).title(tr!("settings.own.title")).filter("JSON", &["json"]).suggested_extension("json");
                start(None, r).file_name(crate::settings::carry::FILE_NAME)
            }
            PickFor::OpenOwnSettings => start(None, PickRequest::open(SETTINGS).title(tr!("settings.own.title")).filter("JSON", &["json"])),
            // A field's request is made by the field ([`ask_path`]).
            PickFor::Field(_) => return None,
        })
    }

    /// Each frame, before the panels: tell the fields whether paths are typed, start the picks they asked for in the
    /// last frame, and carry out the answers that came in.
    pub fn take_picks(&mut self, ctx: &egui::Context) {
        let (can, typed) = (self.can_pick() && !self.files.picker_failed, self.typed_paths());
        let asked = ctx.data_mut(|d| {
            d.insert_temp(egui::Id::unique(CAN), can);
            d.insert_temp(egui::Id::unique(TYPED), typed);
            d.remove_temp::<Vec<(String, PickRequest)>>(egui::Id::unique(ASKED))
        });
        for (field, request) in asked.unwrap_or_default() {
            if !typed {
                let id = self.files.picker.pick(request);
                self.files.picks.push((id, PickFor::Field(field)));
            }
        }
        let waiting = std::mem::take(&mut self.files.picks);
        for (id, what) in waiting {
            match self.files.picker.take_answer(id) {
                Some(picked) => self.answered(ctx, what, picked),
                None => self.files.picks.push((id, what)),
            }
        }
    }

    fn answered(&mut self, ctx: &egui::Context, what: PickFor, picked: Picked) {
        if let Picked::Unavailable(why) = &picked {
            self.show_error(tr!("shell.pick.the_file_dialog_could_not_be_shown", why = why.clone()).to_string());
            self.files.picker_failed = true;
            self.type_file(what);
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
            PickFor::FindProject(path) => self.find_at(&path, &text),
            PickFor::SaveAs => self.save_as_picked(&text),
            PickFor::PdfFile => {
                if let Some(d) = &mut self.dialogs.print_book {
                    d.path = text;
                    d.error = None;
                }
            }
            PickFor::Image(replace) => self.image_file(replace, text),
            PickFor::ReportPicture => self.report_picture(ctx, &path),
            PickFor::Background => self.background_file(&text),
            PickFor::Test => self.load_test(&text),
            PickFor::Library => self.open_library(&text),
            PickFor::SaveTest(kept) => self.save_test(kept, &text),
            PickFor::TestsPdf => self.export_to(text),
            PickFor::SaveGraph(file) => self.save_graph(file, &text),
            PickFor::SaveCertificate => self.save_certificate(&text),
            PickFor::SaveOwnSettings => {
                let done = self.save_own_settings(&text, true);
                self.own_settings_done(done);
            }
            PickFor::OpenOwnSettings => {
                let done = self.read_own_settings(&text);
                self.own_settings_done(done);
            }
            PickFor::Field(field) => {
                ctx.data_mut(|d| d.insert_temp(answer_id(&field), text));
            }
        }
    }

    /// Save As to the path the system's dialog chose (it has asked about replacing already); a close that waits
    /// for it goes on once saved. A failure is shown in a dialog and the close, if any, is cancelled.
    fn save_as_picked(&mut self, path: &str) {
        let closing = self.files.pick_close.take();
        self.files.confirming_close = closing.is_some();
        match self.start_save_as(path, true) {
            Ok(()) => self.once_copied(closing),
            Err(e) => {
                self.show_error(e.to_string());
                if closing.is_some() {
                    self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
                }
            }
        }
        self.files.confirming_close = false;
        self.sync_keep_open();
    }
}
