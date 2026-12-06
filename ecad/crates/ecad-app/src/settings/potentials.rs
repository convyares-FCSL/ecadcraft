//! Settings ▸ Pages and sheets ▸ Potentials (its own tab): the project's potentials as one table. Each cell writes at
//! once, one undo step each, outside the section's Save and Cancel: a name by `renamepotential` (the
//! table row, its wires and the wire type that names it, in one transaction), every other cell by
//! `wiresettings` with the whole table. **Add potential** writes a new row; **Remove** drops the selected
//! one. A refusal shows under its cell. Kind is picked from its words. When the project cannot be
//! changed here the table is read-only and Add and Remove say why.
//!
//! **Update map:** none. The copy is `wiresettings {}`'s reply, read again after each commit while the
//! table is shown.

use ecad_electrical::wires::commands::nets::{PotentialRowParam, PotentialSetting, SupplyInput, Wiresettings, WiresettingsParams};
use ecad_electrical::wires::commands::potentials::{Renamepotential, RenamepotentialParams};
use ecad_text_macros::tr;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::error::AppError;
use crate::shell::app::App;

pub const NAME: ColumnId = ColumnId(0);
pub const PREFIX: ColumnId = ColumnId(1);
pub const NUMBERED: ColumnId = ColumnId(2);
pub const SUPPLY: ColumnId = ColumnId(3);
pub const KIND: ColumnId = ColumnId(4);
pub const FED_BY: ColumnId = ColumnId(5);

/// The element names.
pub const TABLE: &str = "ecad.projectsettings.potentials";
pub const ADD: &str = "ecad.projectsettings.potentials.add";
pub const REMOVE: &str = "ecad.projectsettings.potentials.remove";
pub const MERGE: &str = "ecad.projectsettings.potentials.merge";
const NEW_NAME: &str = "ecad.projectsettings.potentials.new";
pub const EMPTY: &str = "No potentials. Add one, or set one on a wire.";

/// The potentials table as a table source.
#[derive(Debug, Default)]
pub struct PotentialsSource {
    cols: Vec<Column>,
    pub rows: Vec<PotentialSetting>,
    keys: Vec<usize>,
    /// The project can be changed here: cells are fields, else read text.
    pub writable: bool,
}

/// Kind's words, the empty one for none.
const KINDS: &[&str] = &["", "line", "return", "earth"];

fn kind_word(k: Option<ecad_model::connectivity::wiring::PotentialKind>) -> String {
    use ecad_model::naming::words::Word;
    k.map(|k| k.word().to_string()).unwrap_or_default()
}

impl TableSource for PotentialsSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        if !self.writable {
            let text = match col {
                NAME => r.name.to_string(),
                PREFIX => r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
                NUMBERED => if r.numbered { tr!("widgets.table.yes") } else { tr!("widgets.table.no") }.to_string(),
                SUPPLY => r.supply.map(|s| s.to_string()).unwrap_or_default(),
                KIND => kind_word(r.kind),
                FED_BY => r.fed_by.clone().unwrap_or_default(),
                _ => return Cell::Empty,
            };
            return Cell::Read { text, go: false };
        }
        match col {
            NAME => Cell::Input(r.name.to_string()),
            PREFIX => Cell::Input(r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()),
            NUMBERED => Cell::Toggle(r.numbered),
            SUPPLY => Cell::Input(r.supply.map(|s| s.to_string()).unwrap_or_default()),
            KIND => Cell::Input(kind_word(r.kind)),
            FED_BY => Cell::Input(r.fed_by.clone().unwrap_or_default()),
            _ => Cell::Empty,
        }
    }
}

/// The table's state and its copy.
#[derive(Debug)]
pub struct Potentials {
    pub source: PotentialsSource,
    pub table: Table<usize>,
    /// The name being typed for a new row.
    pub adding: Option<String>,
    /// Focus the new row's name field on the next frame (once, so a click elsewhere takes focus).
    focus_new: bool,
    /// A refused add or remove, shown above the table.
    pub refusal: Option<String>,
    /// A rename refused because the new name is a potential already: from, to.
    pub merge: Option<(String, String)>,
    seen: Option<u64>,
}

impl Default for Potentials {
    fn default() -> Self {
        let mut table = Table::new(TABLE, "potentials");
        table.toolbar = false;
        table.empty = EMPTY;
        let cols = columns();
        Self {
            source: PotentialsSource { cols, ..PotentialsSource::default() },
            table,
            adding: None,
            focus_new: false,
            refusal: None,
            merge: None,
            seen: None,
        }
    }
}

/// The columns, their titles in the language shown now.
fn columns() -> Vec<Column> {
    vec![
        Column::set(NAME.0, tr!("history.panel.name"), Width::Initial(90.0)),
        Column::set(PREFIX.0, tr!("devices.renumber_dialog.prefix"), Width::Initial(80.0)),
        Column::read(NUMBERED.0, tr!("settings.potentials.numbered"), Width::Initial(90.0)),
        Column::set(SUPPLY.0, tr!("settings.potentials.supply"), Width::Initial(180.0)),
        Column::choice(KIND.0, tr!("settings.text_styles.kind"), Width::Initial(80.0), KINDS),
        Column::set(FED_BY.0, tr!("settings.potentials.fed_by"), Width::Remainder),
    ]
}

/// A row as `wiresettings` takes it.
fn param(r: &PotentialSetting) -> PotentialRowParam {
    PotentialRowParam {
        name: r.name.to_string(),
        prefix: r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
        numbered: Some(r.numbered),
        supply: r.supply.map(SupplyInput::Fields),
        kind: r.kind,
        fed_by: r.fed_by.clone(),
        ..PotentialRowParam::default()
    }
}

/// What the table asks the app to run, and where a refusal goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// A `wiresettings` or `renamepotential` line from cell (`key`, `col`).
    Cell(usize, ColumnId, String),
    /// Add or Remove, or Merge: a refusal shows above the table.
    Table(String),
}

impl Potentials {
    /// The `wiresettings` line of the table with `edit` applied to its rows.
    fn table_line(&self, edit: impl FnOnce(&mut Vec<PotentialRowParam>) -> Result<(), AppError>) -> Result<String, AppError> {
        let mut rows: Vec<PotentialRowParam> = self.source.rows.iter().map(param).collect();
        edit(&mut rows)?;
        let p = WiresettingsParams { potentials: Some(rows), ..WiresettingsParams::default() };
        ecad_engine::commands::line::<Wiresettings>(&p).map_err(AppError::from)
    }

    /// The line a committed cell runs.
    fn commit(&self, k: usize, col: ColumnId, value: String) -> Result<String, AppError> {
        let Some(r) = self.source.rows.get(k) else { return Err(AppError::refused("")) };
        if col == NAME {
            let p = RenamepotentialParams { from: r.name.to_string(), to: value, merge: None };
            return ecad_engine::commands::line::<Renamepotential>(&p).map_err(AppError::from);
        }
        self.table_line(|rows| {
            let Some(row) = rows.get_mut(k) else { return Ok(()) };
            let v = value.trim();
            match col {
                PREFIX => row.prefix = v.to_string(),
                NUMBERED => row.numbered = Some(!r.numbered),
                SUPPLY => row.supply = (!v.is_empty()).then(|| SupplyInput::Text(v.to_string())),
                KIND if v.is_empty() => row.kind = None,
                KIND => {
                    use ecad_model::naming::words::Word;
                    let k = ecad_model::connectivity::wiring::PotentialKind::parse(&v.to_lowercase());
                    row.kind = Some(k.ok_or_else(|| AppError::refused(tr!("settings.potentials.kind_is_line_return_or_earth")))?);
                }
                FED_BY => row.fed_by = (!v.is_empty()).then(|| v.to_string()),
                _ => {}
            }
            Ok(())
        })
    }

    /// The table: its heading row (Add potential, Remove), the merge question, the rows. Returns the
    /// lines to run.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Ask> {
        let mut out = Vec::new();
        let why = tr!("cables.editor.this_project_cannot_be_changed_here");
        // The titles in the language shown now: built again when the language changed.
        let cols = columns();
        self.table.empty = crate::text::label(EMPTY);
        if cols.iter().map(|c| c.title).ne(self.source.cols.iter().map(|c| c.title)) {
            self.source.cols = cols;
            self.table.update(&self.source, Changed::All);
        }
        if self.source.writable != writable {
            self.source.writable = writable;
            self.table.update(&self.source, Changed::All);
        }
        if !writable {
            self.adding = None;
        }
        ui.horizontal(|ui| {
            ecad_widgets::panel::section_header(ui, true, tr!("settings.potentials.potentials"), "");
        });
        ui.horizontal(|ui| {
            let add = if writable {
                ecad_widgets::prim::Button::new(tr!("settings.potentials.add_potential")).small().kind(ecad_widgets::prim::Kind::Secondary)
            } else {
                ecad_widgets::prim::Button::new(tr!("settings.potentials.add_potential")).small().disabled(why)
            };
            let r = ui.add(add);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable, ADD));
            if r.clicked() {
                self.adding = Some(String::new());
                self.focus_new = true;
                self.refusal = None;
            }
            let selected = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied());
            let remove = ecad_widgets::prim::Button::new(tr!("cables.editor.remove")).small();
            let remove = match selected {
                _ if !writable => remove.disabled(why),
                None => remove.disabled(tr!("settings.potentials.select_a_potential_to_remove")),
                Some(_) => remove,
            };
            let r = ui.add(remove);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable && selected.is_some(), REMOVE));
            if let Some(k) = selected.filter(|_| writable && r.clicked()) {
                self.table.selection.set([]);
                {
                    match self.table_line(|rows| {
                        if k < rows.len() {
                            rows.remove(k);
                        }
                        Ok(())
                    }) {
                        Ok(line) => out.push(Ask::Table(line)),
                        Err(e) => self.refusal = Some(e.to_string()),
                    }
                }
            }
        });
        if let Some(name) = &mut self.adding {
            let mut done = None;
            ui.horizontal(|ui| {
                let r = ecad_widgets::control::TextEntry::new(name, NEW_NAME)
                    .placeholder(tr!("settings.potentials.new_potential_s_name"))
                    .width(160.0)
                    .show(ui);
                if std::mem::take(&mut self.focus_new) {
                    r.request_focus();
                } else if r.lost_focus() {
                    // Enter adds; Esc, or a click elsewhere, leaves the table as it was.
                    let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                    done = Some(enter.then(|| name.trim().to_string()));
                }
            });
            match done {
                Some(Some(n)) if !n.is_empty() => {
                    if self.source.rows.iter().any(|r| r.name.as_str().eq_ignore_ascii_case(&n)) {
                        self.refusal = Some(tr!("settings.potentials.name_is_already_a_potential", name = n));
                        self.focus_new = true;
                    } else {
                        let line = self.table_line(|rows| {
                            rows.push(PotentialRowParam { name: n.clone(), numbered: Some(true), ..PotentialRowParam::default() });
                            Ok(())
                        });
                        match line {
                            Ok(l) => out.push(Ask::Table(l)),
                            Err(e) => self.refusal = Some(e.to_string()),
                        }
                        self.adding = None;
                    }
                }
                Some(_) => self.adding = None,
                None => {}
            }
        }
        if let Some((from, to)) = self.merge.clone() {
            ui.horizontal(|ui| {
                let q = tr!("settings.potentials.to_is_a_potential_already_merge", to = to.clone(), from = from.clone());
                ecad_widgets::prim::note(ui, &q, ecad_widgets::prim::Tone::Warning);
                let r = ui.add(ecad_widgets::prim::Button::new(tr!("agent.busy.merge")).small());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, MERGE));
                if r.clicked() {
                    let p = RenamepotentialParams { from: from.clone(), to: to.clone(), merge: Some(true) };
                    if let Ok(l) = ecad_engine::commands::line::<Renamepotential>(&p) {
                        out.push(Ask::Table(l));
                    }
                    self.merge = None;
                }
                if ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked() {
                    self.merge = None;
                }
            });
        }
        if let Some(e) = &self.refusal {
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        ui.add_space(space::XS);
        let h = (self.source.rows.len().max(1) as f32 + 2.0) * ecad_widgets::tokens::size::ROW_TABLE;
        let events = ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| self.table.show(ui, &self.source)).inner;
        for e in events {
            match e {
                TableEvent::Commit { key, col, value } if writable => match self.commit(key, col, value.clone()) {
                    Ok(line) => {
                        if col == NAME {
                            let to = value.trim().to_string();
                            if self.source.rows.iter().enumerate().any(|(i, r)| i != key && r.name.as_str().eq_ignore_ascii_case(&to)) {
                                let from = self.source.rows.get(key).map(|r| r.name.to_string()).unwrap_or_default();
                                self.merge = Some((from, to));
                                continue;
                            }
                        }
                        out.push(Ask::Cell(key, col, line));
                    }
                    Err(e) => self.table.refuse(key, col, e.to_string()),
                },
                TableEvent::Button { key, col: NUMBERED, .. } if writable => {
                    if let Ok(line) = self.commit(key, NUMBERED, String::new()) {
                        out.push(Ask::Cell(key, NUMBERED, line));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Bring the copy up to date (after each commit) from `wiresettings {}`.
    pub fn refresh(&mut self, count: u64, rows: impl FnOnce() -> Option<Vec<PotentialSetting>>) {
        if self.seen == Some(count) {
            return;
        }
        let Some(rows) = rows() else { return };
        self.seen = Some(count);
        self.source.keys = (0..rows.len()).collect();
        self.source.rows = rows;
        self.table.update(&self.source, Changed::All);
    }
}

impl App {
    /// The Potentials table, on its own tab of Pages and sheets.
    pub(crate) fn potentials_section(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.project.clone() else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let mut view = std::mem::take(&mut self.settings.potentials);
        view.refresh(count, || self.call::<Wiresettings>(WiresettingsParams::default()).ok().map(|w| w.potentials));
        let writable = self.project_writable();
        let asks = view.show(ui, writable);
        for a in asks {
            match a {
                Ask::Cell(k, col, line) => {
                    if let Some(e) = self.run_line(&line) {
                        view.table.refuse(k, col, e);
                    }
                }
                Ask::Table(line) => {
                    view.refusal = self.run_line(&line);
                }
            }
        }
        self.settings.potentials = view;
    }
}
