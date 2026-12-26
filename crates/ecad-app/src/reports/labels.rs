//! The **Labels** dialog (Report ▸ Labels): what to export labels for, of the whole project or one location, and how many
//! labels each gives. Export writes one CSV file for each kind ticked, for the label printer's program.
//!
//! Update map: the counts are worked out when the report models or the choices change, never on other frames.

use std::collections::BTreeSet;

use crate::AppError;
use crate::shell::app::App;
use crate::shell::pick::{OUTPUTS, PathSpec, path_field};
use ecad_electrical::language::{Language, Prints};
use ecad_electrical::locations::designations::{Aspect, entries};
use ecad_electrical::reports::commands::labels::{LabelCount, MAX_QUANTITY};
use ecad_electrical::reports::labels::{LabelKind, Scope, WireLabel};
use ecad_model::Word;
use ecad_text_macros::tr;
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Checkbox, Kind, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

/// The dialog's stable id, and those of its parts (author ids). A kind's tick is [`TICK`] and its word.
pub const DIALOG: &str = "ecad.labels";
pub const TICK: &str = "ecad.labels.tick";
pub const LOCATION: &str = "ecad.labels.location";
pub const WIRE_LABEL: &str = "ecad.labels.wire_label";
pub const QUANTITY: &str = "ecad.labels.quantity";
pub const SPREADSHEET: &str = "ecad.labels.spreadsheet";
pub const FOLDER: &str = "ecad.labels.folder";
pub const EXPORT: &str = "ecad.labels.export";
pub const CLOSE: &str = "ecad.labels.close";
const FOLDER_SPEC: PathSpec = PathSpec::folder(OUTPUTS);

/// A choice's width, a number's, and the ticks' column.
const FIELD_W: f32 = 280.0;
const NUMBER_W: f32 = 72.0;
const TICK_W: f32 = 180.0;

/// The dialog's state.
#[derive(Debug, Clone)]
pub struct LabelsDialog {
    pub ticked: BTreeSet<LabelKind>,
    /// The designation of the location the labels are of; none for the whole project.
    pub location: Option<String>,
    pub wire_label: WireLabel,
    /// How many of each label, as typed.
    pub quantity: String,
    /// Keep a spreadsheet from running a cell as a formula.
    pub spreadsheet: bool,
    pub folder: String,
    /// What each file's name starts with.
    stem: String,
    /// How many labels each kind gives; empty while the reports are worked out.
    pub counts: Vec<LabelCount>,
    /// The project's locations, in tree order.
    places: Vec<String>,
    /// The report models and choices the counts are of.
    counted: Option<(u64, Option<String>)>,
    /// What the last Export said.
    pub note: Option<Note>,
}

/// What Export said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// The files it wrote.
    Wrote(String),
    /// Why it could not.
    Failed(String),
}

/// What the dialog asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Out {
    Export,
    Close,
}

fn kind_words(k: LabelKind) -> &'static str {
    match k {
        LabelKind::Wires => tr!("devices.renumber_dialog.wires"),
        LabelKind::CableCores => tr!("reports.labels.cable_cores"),
        LabelKind::Cables => tr!("devices.renumber_dialog.cables"),
        LabelKind::Terminals => tr!("reports.panel.terminals"),
        LabelKind::TerminalStrips => tr!("generated.terminal_strips"),
        LabelKind::Devices => tr!("devices.panel.devices"),
    }
}

/// How many labels `c` gives at `quantity` of each, and what has none.
fn count_words(c: &LabelCount, quantity: usize) -> String {
    let n = (c.labels * quantity).to_string();
    let n = if c.labels * quantity == 1 { tr!("reports.labels.n1_label").to_string() } else { tr!("reports.labels.n_labels", n = n) };
    if c.unnamed == 0 {
        return n;
    }
    let none = c.unnamed.to_string();
    let none = match c.kind {
        LabelKind::Wires | LabelKind::CableCores | LabelKind::Terminals => tr!("reports.labels.n_without_a_number", n = none),
        LabelKind::Cables | LabelKind::TerminalStrips | LabelKind::Devices => tr!("reports.labels.n_without_a_tag", n = none),
    };
    format!("{n}, {none}")
}

impl LabelsDialog {
    fn new(folder: String, stem: String) -> LabelsDialog {
        LabelsDialog {
            ticked: LabelKind::ALL.iter().copied().collect(),
            location: None,
            wire_label: WireLabel::default(),
            quantity: "1".into(),
            spreadsheet: true,
            folder,
            stem,
            counts: Vec::new(),
            places: Vec::new(),
            counted: None,
            note: None,
        }
    }

    /// The quantity typed, when it is one.
    fn number(&self) -> Option<u32> {
        self.quantity.trim().parse().ok().filter(|n| (1..=MAX_QUANTITY).contains(n))
    }

    /// Why nothing can be exported.
    fn greyed(&self) -> Option<&'static str> {
        if self.number().is_none() {
            return Some(tr!("reports.labels.quantity_is"));
        }
        if self.folder.trim().is_empty() {
            return Some(tr!("reports.labels.choose_a_folder"));
        }
        let any = self.counts.iter().any(|c| c.labels > 0 && self.ticked.contains(&c.kind));
        (!any).then(|| tr!("reports.labels.nothing_ticked"))
    }

    fn body(&mut self, ui: &mut egui::Ui) {
        let label = tr!("reports.labels.labels_of");
        prim::property_row(ui, label, |ui| {
            let words: Vec<&str> = std::iter::once(tr!("reports.labels.whole_project")).chain(self.places.iter().map(String::as_str)).collect();
            let mut at = self.location.as_ref().and_then(|l| self.places.iter().position(|p| p == l)).map_or(0, |i| i + 1);
            if Select::new(&mut at, &words, label).author_id(LOCATION).width(FIELD_W).show(ui).changed() {
                self.location = at.checked_sub(1).and_then(|i| self.places.get(i)).cloned();
            }
        });
        let label = tr!("reports.labels.on_a_wire");
        prim::property_row(ui, label, |ui| {
            let words = [tr!("reports.labels.its_number"), tr!("reports.labels.its_number_and_target")];
            let mut at = WireLabel::ALL.iter().position(|w| *w == self.wire_label).unwrap_or(0);
            if Select::new(&mut at, &words, label).author_id(WIRE_LABEL).width(FIELD_W).show(ui).changed()
                && let Some(w) = WireLabel::ALL.get(at)
            {
                self.wire_label = *w;
            }
        });
        let label = tr!("reports.labels.of_each");
        prim::property_row(ui, label, |ui| {
            let bad = self.number().is_none().then(|| tr!("reports.labels.quantity_is"));
            TextEntry::new(&mut self.quantity, label).author_id(QUANTITY).number("").invalid(bad).width(NUMBER_W).show(ui);
        });
        ui.add_space(space::S);
        let quantity = self.number().unwrap_or(1) as usize;
        for kind in LabelKind::ALL {
            ui.horizontal(|ui| {
                let mut on = self.ticked.contains(kind);
                let r = ui
                    .allocate_ui(egui::vec2(TICK_W, ui.spacing().interact_size.y), |ui| {
                        ui.set_width(TICK_W);
                        Checkbox::new(&mut on, kind_words(*kind)).show(ui)
                    })
                    .inner;
                prim::author_id(&r, &format!("{TICK}.{}", kind.word()));
                if r.changed() {
                    if on {
                        self.ticked.insert(*kind)
                    } else {
                        self.ticked.remove(kind)
                    };
                }
                match self.counts.iter().find(|c| c.kind == *kind) {
                    Some(c) => prim::body(ui, &count_words(c, quantity), true),
                    None => prim::body(ui, tr!("checks.panel.running"), true),
                };
            });
        }
        ui.add_space(space::S);
        let r = Checkbox::new(&mut self.spreadsheet, tr!("reports.labels.for_a_spreadsheet")).show(ui);
        prim::author_id(&r, SPREADSHEET);
        if self.spreadsheet {
            prim::note(ui, tr!("reports.labels.spreadsheet_note"), Tone::Neutral);
        }
        prim::property_row(ui, tr!("devices.renumber_dialog.folder"), |ui| path_field(ui, &mut self.folder, FOLDER, FOLDER_SPEC, None));
        match &self.note {
            Some(Note::Wrote(done)) => {
                prim::note(ui, done, Tone::Neutral);
            }
            Some(Note::Failed(why)) => {
                prim::note(ui, why, Tone::Error);
            }
            None => {}
        }
    }

    /// The dialog, each frame.
    fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let greyed = self.greyed();
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("settings.sheets.labels"), DIALOG).medium().show(
            ctx,
            |ui| self.body(ui),
            |ui| {
                let export = action(ui, tr!("plc.list.export"), Kind::Primary, EXPORT, greyed).clicked();
                let close = action(ui, tr!("developer.debugger.close"), Kind::Secondary, CLOSE, None).clicked();
                (export, close)
            },
        );
        let (export, close) = shown.footer;
        if export {
            return Some(Out::Export);
        }
        (close || shown.closed).then_some(Out::Close)
    }
}

impl App {
    /// Open the Labels dialog. The files go beside the project's other exports.
    pub fn open_labels(&mut self) {
        let Some(p) = self.project.clone() else { return };
        let (folder, stem) =
            p.read(&mut self.cad.session, |p, _| (ecad_engine::export::output_folder(p), ecad_engine::export::output_stem(p))).unwrap_or_default();
        let folder = folder.map_or_else(|| self.in_default_folder(ecad_engine::export::OUTPUT_DIR), |f| f.to_string_lossy().into_owned());
        self.dialogs.labels = Some(LabelsDialog::new(folder, stem));
    }

    /// Count the labels again when the report models or the choices changed.
    fn count_labels(&mut self) {
        let (Some(d), Some(p)) = (&mut self.dialogs.labels, self.project.clone()) else { return };
        let inline = self.builds_inline;
        let _ = p.configure(&mut self.cad.session, |p| {
            p.warm.inline = inline;
            if !p.pump_reports() {
                return;
            }
            let (doc, o) = (p.ledger.document(), p.reports());
            let now = Some((o.build_id, d.location.clone()));
            if d.counted == now {
                return;
            }
            d.places = entries(doc, Aspect::Location).into_iter().map(|e| e.designation).collect();
            // A location taken off the list is no choice any more.
            d.location = d.location.take().filter(|l| d.places.contains(l));
            let Ok(scope) = Scope::of(doc, d.location.as_deref(), d.wire_label) else { return };
            let count = |kind: &LabelKind| {
                let l = o.labels(doc, *kind, &scope);
                LabelCount { kind: *kind, labels: l.rows.len(), unnamed: l.unnamed }
            };
            d.counts = LabelKind::ALL.iter().map(count).collect();
            d.counted = Some((o.build_id, d.location.clone()));
        });
    }

    /// Write the files of the kinds ticked that have a label, one each. Their paths.
    ///
    /// # Errors
    /// No project, a folder that cannot be resolved, or a file that cannot be written; those before it are.
    fn write_labels(&mut self, d: &LabelsDialog) -> Result<Vec<String>, AppError> {
        let p = self.project.clone().ok_or_else(|| AppError::refused(tr!("publish.no_project_is_open")))?;
        let folder = std::path::PathBuf::from(self.report_path(&d.folder)?);
        let quantity = d.number().ok_or_else(|| AppError::refused(tr!("reports.labels.quantity_is")))?;
        let files = p
            .read(&mut self.cad.session, |p, _| {
                let (doc, o) = (p.ledger.document(), p.reports());
                let scope = Scope::of(doc, d.location.as_deref(), d.wire_label)?;
                let lang = Language::of(doc);
                let file = |kind: &LabelKind| {
                    let rows = o.labels(doc, *kind, &scope).rows;
                    let text = ecad_electrical::reports::csv(&lang.table(o.label_table(*kind, &rows, quantity)), d.spreadsheet);
                    (!rows.is_empty()).then(|| (kind.file(), text))
                };
                Ok::<_, ecad_electrical::CmdError>(d.ticked.iter().filter_map(file).collect::<Vec<_>>())
            })
            .map_err(AppError::from)?
            .map_err(AppError::from)?;
        let mut out = Vec::new();
        for (name, text) in files {
            let path = folder.join(format!("{} {name}.csv", d.stem)).to_string_lossy().into_owned();
            ecad_engine::export::printbook::write_file(&path, text.as_bytes()).map_err(AppError::from)?;
            out.push(path);
        }
        Ok(out)
    }

    /// The Labels dialog per frame: its counts, and Export.
    pub(crate) fn labels_window(&mut self, ctx: &egui::Context) {
        if self.dialogs.labels.is_none() {
            return;
        }
        self.count_labels();
        if self.dialogs.labels.as_ref().is_some_and(|d| d.counts.is_empty()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        match self.dialogs.labels.as_mut().and_then(|d| d.show(ctx)) {
            Some(Out::Close) => self.dialogs.labels = None,
            Some(Out::Export) => {
                let Some(d) = self.dialogs.labels.clone() else { return };
                let note = match self.write_labels(&d) {
                    Ok(files) => {
                        let done = match files.as_slice() {
                            [one] => tr!("reports.labels.wrote_one", path = one.clone()),
                            all => tr!("reports.labels.wrote_n", n = all.len().to_string(), folder = d.folder.trim().to_string()),
                        };
                        self.cad.session.echo(done.clone());
                        Note::Wrote(done)
                    }
                    Err(e) => Note::Failed(e.to_string()),
                };
                if let Some(d) = &mut self.dialogs.labels {
                    d.note = Some(note);
                }
            }
            None => {}
        }
    }
}
