//! The **Save as Excel** dialog: the rows a table shows, as an `.xlsx` in the file chosen.
//!
//! Update map: it holds the rows as they were when it was opened, and works nothing out per frame.

use ecad_electrical::lists::xlsx;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use ecad_widgets::table::export::{Grid, Value};
use eframe::egui;

use crate::AppError;
use crate::shell::app::App;
use crate::shell::pick::{XLSX_OUT, path_field};

/// The dialog's stable id, and those of its parts (author ids).
pub const DIALOG: &str = "ecad.excel";
pub const PATH: &str = "ecad.excel.path";
pub const SAVE: &str = "ecad.excel.save";
pub const CLOSE: &str = "ecad.excel.close";
/// The rows a table asked to save, until the app takes them.
const ASKED: &str = "ecad.excel.asked";

/// The dialog's state.
#[derive(Debug, Clone)]
pub struct ExcelDialog {
    sheet: xlsx::Sheet,
    pub path: String,
    /// What the last Save said, and whether it failed.
    pub note: Option<(String, Tone)>,
}

/// Ask for the dialog on `grid`.
pub(crate) fn ask(ctx: &egui::Context, grid: Grid) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(ASKED), grid));
    ctx.request_repaint();
}

fn sheet_of(g: Grid) -> xlsx::Sheet {
    let value = |v: Value| match v {
        Value::Text(t) => xlsx::Value::Text(t),
        Value::Number(n, unit) => xlsx::Value::Number(n, unit),
    };
    xlsx::Sheet { name: g.name, headings: g.headings, rows: g.rows.into_iter().map(|r| r.into_iter().map(value).collect()).collect() }
}

impl App {
    /// The Save as Excel dialog per frame: opened on what a table asked for, and its Save.
    pub(crate) fn excel_window(&mut self, ctx: &egui::Context) {
        if let Some(g) = ctx.data_mut(|d| d.remove_temp::<Grid>(egui::Id::unique(ASKED))) {
            self.open_excel(sheet_of(g));
        }
        let Some(d) = &mut self.dialogs.excel else { return };
        let greyed = d.path.trim().is_empty().then(|| tr!("lists.excel.choose_a_file"));
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("lists.excel.title"), DIALOG).medium().show(
            ctx,
            |ui| {
                prim::property_row(ui, tr!("developer.debugger.file"), |ui| path_field(ui, &mut d.path, PATH, XLSX_OUT, None));
                if let Some((words, tone)) = &d.note {
                    prim::note(ui, words, *tone);
                }
            },
            |ui| {
                let save = action(ui, tr!("reports.panel.save"), Kind::Primary, SAVE, greyed).clicked();
                let close = action(ui, tr!("developer.debugger.close"), Kind::Secondary, CLOSE, None).clicked();
                (save, close)
            },
        );
        let (save, close) = shown.footer;
        if save {
            let d = d.clone();
            let note = match self.write_sheet(&d) {
                Ok(path) => {
                    let done = tr!("lists.excel.wrote", rows = d.sheet.rows.len().to_string(), path = path);
                    self.cad.session.echo(done.clone());
                    (done, Tone::Neutral)
                }
                Err(e) => (e.to_string(), Tone::Error),
            };
            if let Some(d) = &mut self.dialogs.excel {
                d.note = Some(note);
            }
        } else if close || shown.closed {
            self.dialogs.excel = None;
        }
    }

    /// Open the dialog on `sheet`, with a file in the project's export folder.
    pub(crate) fn open_excel(&mut self, sheet: xlsx::Sheet) {
        let (folder, stem) = self.exports();
        let path = folder.join(format!("{stem} {}.xlsx", sheet.name)).to_string_lossy().into_owned();
        self.dialogs.excel = Some(ExcelDialog { sheet, path, note: None });
    }

    /// Write the dialog's list to its file; the file's path.
    fn write_sheet(&self, d: &ExcelDialog) -> Result<String, AppError> {
        let path = self.report_path(&d.path)?;
        let bytes = xlsx::write(std::slice::from_ref(&d.sheet)).map_err(AppError::from)?;
        ecad_engine::export::printbook::write_file(&path, &bytes).map_err(AppError::from)?;
        Ok(path)
    }

    /// The folder the project's exports go in, and what their names start with.
    pub(crate) fn exports(&mut self) -> (std::path::PathBuf, String) {
        let read = |p: &ecad_engine::Project| (ecad_engine::export::output_folder(p), ecad_engine::export::output_stem(p));
        let (folder, stem) = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| read(p)).ok()).unwrap_or_default();
        (folder.unwrap_or_else(|| self.in_default_folder(ecad_engine::export::OUTPUT_DIR).into()), stem)
    }
}
