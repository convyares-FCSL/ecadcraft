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
/// Read from the wires on the potential: their wire type, colour and size, and how many there are.
pub(crate) const WIRE_TYPE: ColumnId = ColumnId(6);
pub(crate) const COLOUR: ColumnId = ColumnId(7);
pub(crate) const SIZE: ColumnId = ColumnId(8);
pub(crate) const WIRES: ColumnId = ColumnId(9);
/// How its wires are drawn on screen: placed, nothing keeps it yet.
pub(crate) const LINE: ColumnId = ColumnId(10);

/// What the wire list says of one potential's wires.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnIt {
    pub wires: usize,
    pub wire_type: String,
    pub colour: String,
    pub size: String,
}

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
    /// Each row's wires, read from the wire list.
    pub on_it: Vec<OnIt>,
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
        // What the wire list says of its wires is read, whoever may write.
        let on = self.on_it.get(k);
        let dash = || Cell::Read { text: crate::reports::report::DASH.into(), go: false };
        match col {
            WIRE_TYPE => return on.filter(|o| !o.wire_type.is_empty()).map_or_else(dash, |o| Cell::Read { text: o.wire_type.clone(), go: false }),
            COLOUR => {
                return match on.and_then(|o| crate::workspace::detail::swatch(&o.colour).map(|c| (c, o.colour.clone()))) {
                    Some(((solid, dashes), code)) => Cell::Colour(std::iter::once(solid).chain(dashes).collect(), code),
                    None => dash(),
                };
            }
            SIZE => return on.and_then(|o| o.size.trim().parse::<f64>().ok()).map_or_else(dash, |mm2| Cell::Number(mm2, "mm\u{b2}")),
            WIRES => return Cell::Number(on.map_or(0.0, |o| o.wires as f64), ""),
            LINE => return dash(),
            _ => {}
        }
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
    /// Shown as Wiring ▸ Potentials: its head and its Add and Remove are the workspace's (a panel head, the
    /// ribbon), which ask through the two flags.
    pub(crate) hosted: bool,
    pub(crate) ask_add: bool,
    pub(crate) ask_remove: bool,
    /// The workspace panel's head.
    pub(crate) stack: crate::workspace::panels::Stack,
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
            hosted: false,
            ask_add: false,
            ask_remove: false,
            stack: crate::workspace::panels::Stack::new(1),
        }
    }
}

/// The columns, their titles in the language shown now.
fn columns() -> Vec<Column> {
    vec![
        Column::set(NAME.0, tr!("wires.detail.potential"), Width::Initial(110.0)),
        Column::choice(KIND.0, tr!("settings.text_styles.kind"), Width::Initial(90.0), KINDS),
        Column::set(SUPPLY.0, tr!("settings.potentials.voltage"), Width::Initial(140.0)),
        Column::read(WIRE_TYPE.0, tr!("settings.potentials.wire_type"), Width::Initial(130.0)),
        Column::read(COLOUR.0, tr!("cables.list.colour"), Width::Initial(100.0)),
        Column::read(SIZE.0, tr!("cables.list.size"), Width::Initial(90.0)),
        Column::read(LINE.0, tr!("settings.potentials.line_on_screen"), Width::Initial(120.0)),
        Column::set(FED_BY.0, tr!("settings.potentials.fed_by"), Width::Initial(140.0)),
        Column::read(WIRES.0, tr!("devices.renumber_dialog.wires"), Width::Initial(70.0)),
        Column::set(PREFIX.0, tr!("devices.renumber_dialog.prefix"), Width::Initial(80.0)),
        Column::read(NUMBERED.0, tr!("settings.potentials.numbered"), Width::Remainder),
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
        let selected = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied());
        // Add and Remove: this section's own buttons in Settings, the ribbon's in Wiring.
        let (mut add, mut remove) = (std::mem::take(&mut self.ask_add) && writable, std::mem::take(&mut self.ask_remove) && writable);
        if !self.hosted {
            ui.horizontal(|ui| {
                ecad_widgets::panel::section_header(ui, true, tr!("settings.potentials.potentials"), "");
            });
            ui.horizontal(|ui| {
                let button = if writable {
                    ecad_widgets::prim::Button::new(tr!("settings.potentials.add_potential")).small().kind(ecad_widgets::prim::Kind::Secondary)
                } else {
                    ecad_widgets::prim::Button::new(tr!("settings.potentials.add_potential")).small().disabled(why)
                };
                let r = ui.add(button);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable, ADD));
                add |= r.clicked();
                let button = ecad_widgets::prim::Button::new(tr!("cables.editor.remove")).small();
                let button = match selected {
                    _ if !writable => button.disabled(why),
                    None => button.disabled(tr!("settings.potentials.select_a_potential_to_remove")),
                    Some(_) => button,
                };
                let r = ui.add(button);
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, writable && selected.is_some(), REMOVE));
                remove |= writable && r.clicked();
            });
        }
        if add {
            self.adding = Some(String::new());
            self.focus_new = true;
            self.refusal = None;
        }
        if let Some(k) = selected.filter(|_| remove) {
            self.table.selection.set([]);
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
        // In Wiring the table takes the panel's room; in Settings it is as tall as its rows.
        let rows_h = (self.source.rows.len().max(1) as f32 + 2.0) * ecad_widgets::tokens::size::ROW_TABLE;
        let h = if self.hosted { ui.available_height().max(rows_h) } else { rows_h };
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
    /// Wiring ▸ Potentials: the same table as one panel on the backdrop, with the workspaces' panel head;
    /// Add and Remove are in the ribbon.
    pub(crate) fn potentials_view(&mut self, ui: &mut egui::Ui, main: egui::Rect) {
        use crate::workspace::panels::Stack;
        if !self.project_open() {
            return;
        }
        // The wire list is read for each potential's wires.
        self.open_reports();
        if let Some(r) = self.dialogs.reports.as_mut() {
            (r.io_shown, r.wires_shown, r.cables_shown, r.power_shown) = (false, true, false, false);
        }
        crate::shell::in_rect(ui, main, "ecad.wiring.potentials", |ui| {
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let n = self.settings.potentials.source.rows.len();
                let summary = tr!("settings.potentials.n_potential", n = n as u64);
                let mut stack = self.settings.potentials.stack.clone();
                let open = stack.head(ui, 0, tr!("settings.potentials.potentials"), "", &summary);
                self.settings.potentials.stack = stack;
                if open {
                    self.settings.potentials.hosted = true;
                    self.potentials_table(ui);
                }
            });
        });
    }

    /// Whether Wiring ▸ Potentials is shown.
    pub fn potentials_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Wiring
            && self.shell.state.tab() == crate::shell::Tab::Potentials
    }

    /// The potential picked in Wiring ▸ Potentials, as Properties shows it: a grouping, its Identity and what
    /// it holds. Every value is set in the table.
    pub(crate) fn potential_detail(&self) -> Option<crate::workspace::detail::Detail> {
        use crate::workspace::detail::{Detail, Section, kind_line, nonempty, read, set};
        let p = &self.settings.potentials;
        let k = p.table.selection.cursor().or_else(|| p.table.selection.keys().iter().next().copied())?;
        let r = p.source.rows.get(k)?;
        let on = p.source.on_it.get(k).cloned().unwrap_or_default();
        let voltage = r.supply.map(|s| s.to_string()).unwrap_or_default();
        let yes_no = if r.numbered { tr!("widgets.table.yes") } else { tr!("widgets.table.no") };
        Some(Detail {
            title: r.name.to_string(),
            subtitle: kind_line(tr!("wires.detail.potential"), &[&kind_word(r.kind), &voltage, &tr!("shell.wheel.n_wire", n = on.wires as u64)]),
            group: true,
            sections: vec![
                Section {
                    title: tr!("cables.editor.identity"),
                    hint: tr!("plc.detail.set_in_the_table").into(),
                    props: vec![
                        set(tr!("history.panel.name"), r.name.to_string(), "").bold(),
                        set(tr!("settings.text_styles.kind"), nonempty(&kind_word(r.kind)), "").choice(),
                        set(tr!("settings.potentials.voltage"), nonempty(&voltage), ""),
                        set(tr!("devices.renumber_dialog.prefix"), nonempty(&r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()), ""),
                        set(tr!("settings.potentials.numbered"), yes_no, ""),
                    ],
                    ..Section::default()
                },
                Section {
                    title: tr!("terminal_strips.strips.holds"),
                    hint: tr!("devices.detail.read_from_the_drawing").into(),
                    props: vec![
                        read(tr!("devices.renumber_dialog.wires"), on.wires.to_string()),
                        read(tr!("settings.potentials.wire_type"), nonempty(&on.wire_type)),
                        read(tr!("cables.list.colour"), nonempty(&on.colour)).swatch(&on.colour),
                        read(tr!("cables.list.size"), nonempty(&on.size)).unit(crate::workspace::detail::MM2),
                        read(tr!("settings.potentials.fed_by"), nonempty(r.fed_by.as_deref().unwrap_or_default())),
                    ],
                    ..Section::default()
                },
            ],
            ..Detail::default()
        })
    }

    /// The potentials table, its copy brought up to date and its asks run.
    fn potentials_table(&mut self, ui: &mut egui::Ui) {
        let Some(p) = self.project.clone() else { return };
        let Ok(count) = p.read(&mut self.cad.session, |p, _| p.change_count()) else { return };
        let mut view = std::mem::take(&mut self.settings.potentials);
        view.refresh(count, || self.call::<Wiresettings>(WiresettingsParams::default()).ok().map(|w| w.potentials));
        // What the wire list says of each potential's wires.
        let on_it: Vec<OnIt> = match self.dialogs.reports.as_ref() {
            Some(r) => {
                use ecad_electrical::reports::kept::WireColumn;
                let rows = &r.wires.source.rows;
                let text = |k: usize, c: WireColumn| rows.text(k, c.header());
                view.source
                    .rows
                    .iter()
                    .map(|p| {
                        let mine: Vec<usize> = rows.keys.iter().copied().filter(|k| text(*k, WireColumn::Potential) == p.name.as_str()).collect();
                        let first = |c: WireColumn| mine.iter().map(|k| text(*k, c)).find(|t| !t.trim().is_empty() && t != "?").unwrap_or_default();
                        OnIt {
                            wires: mine.len(),
                            wire_type: first(WireColumn::Category),
                            colour: first(WireColumn::Colour),
                            size: first(WireColumn::CrossSection),
                        }
                    })
                    .collect()
            }
            None => Vec::new(),
        };
        if on_it != view.source.on_it {
            view.source.on_it = on_it;
            view.table.update(&view.source, Changed::All);
        }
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
