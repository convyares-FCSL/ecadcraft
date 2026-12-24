//! Wiring ▸ Potentials: the project's potentials as one table. Each cell writes at once, one undo step each: a
//! name by `renamepotential` (the table row, its wires and the wire type that names it, in one transaction),
//! every other cell by `wiresettings` with the whole table. The ribbon's **Add potential** opens a line for a
//! new row's name; its **Remove** drops the selected one. A refusal shows under its cell. Kind is picked from
//! its words. Over the table is the project's incoming supply, picked from the usual ones or typed (`setdefault`): the
//! rows that follow it change with it, in one undo step. **Voltage from** says which do, and is where one is put back to
//! following; a voltage typed in a row is the row's own. **Check** cleared leaves the potential out of the checks on
//! supplies and joins. When the project cannot be changed the table is read-only and the ribbon says why.
//!
//! **Update map:** none. The copy is `wiresettings {}`'s reply, read again after each commit while the
//! table is shown.

use ecad_electrical::commands::input::TextOrNumber;
use ecad_electrical::styles::commands::defaults::{Setdefault, SetdefaultParams};
use ecad_electrical::wires::commands::nets::{PotentialRowParam, PotentialSetting, SupplyInput, Wiresettings, WiresettingsParams};
use ecad_electrical::wires::commands::potentials::{Renamepotential, RenamepotentialParams};
use ecad_electrical::wires::incoming::{IncomingSetting, is_earth};
use ecad_text_macros::{en, tr};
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
/// Whether its voltage is the incoming supply's or its own.
pub const FROM: ColumnId = ColumnId(11);
/// Whether the checks on supplies and joins count it.
pub const CHECK: ColumnId = ColumnId(12);

/// What a person says of it.
pub const DESCRIPTION: ColumnId = ColumnId(13);

/// What the wire list says of one potential's wires.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OnIt {
    pub wires: usize,
    pub wire_type: String,
    pub colour: String,
    pub size: String,
}

/// The table's id salt, and the stable ids (author ids) tests and the control channel find controls by.
pub const TABLE: &str = "ecad.projectsettings.potentials";
pub const MERGE: &str = "ecad.projectsettings.potentials.merge";
/// The incoming supply's entry, over the table.
pub const INCOMING: &str = "ecad.projectsettings.potentials.incoming";
/// The line a new potential's name is typed in.
pub const NEW_NAME: &str = "ecad.projectsettings.potentials.new";
pub const EMPTY: &str = "No potentials. Add one, or set one on a wire.";

/// The potentials table as a table source.
#[derive(Debug, Default)]
pub struct PotentialsSource {
    cols: Vec<Column>,
    pub rows: Vec<PotentialSetting>,
    /// The project's incoming supply, which rows follow it, and the usual ones to pick from.
    pub incoming: IncomingSetting,
    keys: Vec<usize>,
    /// The project can be changed here: cells are fields, else read text.
    pub writable: bool,
    /// Each row's wires, read from the wire list.
    pub on_it: Vec<OnIt>,
}

/// Kind's words, the empty one for none.
const KINDS: &[&str] = &["", "line", "return", "earth"];

/// Voltage from's words: none, the incoming supply, its own.
const FROMS: &[&str] = &["", FOLLOWS, OWN];
const FOLLOWS: &str = en!("settings.potentials.incoming_supply");
const OWN: &str = en!("settings.potentials.own");

fn kind_word(k: Option<ecad_model::connectivity::wiring::PotentialKind>) -> String {
    use ecad_model::naming::words::Word;
    k.map(|k| k.word().to_string()).unwrap_or_default()
}

/// Where a row's voltage comes from: one of [`FROMS`], none for a row with no voltage that does not follow.
fn voltage_from(r: &PotentialSetting) -> &'static str {
    match (r.follows_incoming, r.supply) {
        (true, _) => FOLLOWS,
        (false, Some(_)) => OWN,
        (false, None) => "",
    }
}

fn said(r: &PotentialSetting) -> String {
    r.description.as_ref().map(ToString::to_string).unwrap_or_default()
}

fn yes_no(yes: bool) -> &'static str {
    if yes { tr!("widgets.table.yes") } else { tr!("widgets.table.no") }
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
            // An earth is at 0 V: it follows nothing.
            FROM if r.supply.is_none() && is_earth(&r.name, r.kind) => return dash(),
            _ => {}
        }
        if !self.writable {
            let text = match col {
                NAME => r.name.to_string(),
                PREFIX => r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
                NUMBERED => yes_no(r.numbered).to_string(),
                CHECK => yes_no(r.checked).to_string(),
                FROM if voltage_from(r).is_empty() => return dash(),
                FROM => crate::text::label(voltage_from(r)).to_string(),
                SUPPLY => r.supply.map(|s| s.to_string()).unwrap_or_default(),
                KIND => crate::text::label(&kind_word(r.kind)).to_string(),
                FED_BY => r.fed_by.clone().unwrap_or_default(),
                DESCRIPTION => said(r),
                _ => return Cell::Empty,
            };
            return Cell::Read { text, go: false };
        }
        match col {
            NAME => Cell::Input(r.name.to_string()),
            PREFIX => Cell::Input(r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()),
            NUMBERED => Cell::Toggle(r.numbered),
            CHECK => Cell::Check(r.checked),
            FROM => Cell::Input(voltage_from(r).into()),
            SUPPLY => Cell::Input(r.supply.map(|s| s.to_string()).unwrap_or_default()),
            KIND => Cell::Input(kind_word(r.kind)),
            FED_BY => Cell::Input(r.fed_by.clone().unwrap_or_default()),
            DESCRIPTION => Cell::Input(said(r)),
            _ => Cell::Empty,
        }
    }
}

/// The table's state and its copy.
#[derive(Debug)]
pub struct Potentials {
    pub source: PotentialsSource,
    pub table: Table<usize>,
    /// The incoming supply being typed.
    typing: Option<String>,
    /// A refused incoming supply, shown under it.
    pub incoming_refusal: Option<String>,
    /// The name being typed for a new row.
    pub adding: Option<String>,
    /// Focus the new row's name field on the next frame (once, so a click elsewhere takes focus).
    focus_new: bool,
    /// A refused add or remove, shown above the table.
    pub refusal: Option<String>,
    /// A rename refused because the new name is a potential already: from, to.
    pub merge: Option<(String, String)>,
    seen: Option<u64>,
    /// Add and Remove, asked for by the ribbon.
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
            typing: None,
            incoming_refusal: None,
            adding: None,
            focus_new: false,
            refusal: None,
            merge: None,
            seen: None,
            ask_add: false,
            ask_remove: false,
            stack: crate::workspace::panels::Stack::new(1),
        }
    }
}

/// The columns, their titles in English (the table shows them in the language shown).
fn columns() -> Vec<Column> {
    vec![
        Column::set(NAME.0, en!("wires.detail.potential"), Width::Initial(110.0)),
        Column::set(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(190.0)),
        Column::choice(KIND.0, en!("settings.text_styles.kind"), Width::Initial(90.0), KINDS),
        Column::set(SUPPLY.0, en!("settings.potentials.voltage"), Width::Initial(160.0)).retyped(),
        Column::choice(FROM.0, en!("settings.potentials.voltage_from"), Width::Initial(130.0), FROMS),
        Column::read(CHECK.0, en!("settings.checks.check"), Width::Initial(70.0)),
        Column::read(WIRE_TYPE.0, en!("settings.potentials.wire_type"), Width::Initial(110.0)),
        Column::read(COLOUR.0, en!("cables.list.colour"), Width::Initial(100.0)),
        Column::read(SIZE.0, en!("checks.which.field_size"), Width::Initial(70.0)),
        Column::read(LINE.0, en!("settings.potentials.line_on_screen"), Width::Initial(110.0)),
        Column::set(FED_BY.0, en!("settings.potentials.fed_by"), Width::Initial(120.0)),
        Column::read(WIRES.0, en!("devices.renumber_dialog.wires"), Width::Initial(70.0)),
        Column::set(PREFIX.0, en!("devices.renumber_dialog.prefix"), Width::Initial(80.0)),
        Column::read(NUMBERED.0, en!("settings.potentials.numbered"), Width::Remainder),
    ]
}

/// A row as `wiresettings` takes it: one that follows the incoming supply says so and names no supply.
fn param(r: &PotentialSetting) -> PotentialRowParam {
    PotentialRowParam {
        name: r.name.to_string(),
        prefix: r.prefix.as_ref().map(ToString::to_string).unwrap_or_default(),
        numbered: Some(r.numbered),
        supply: r.supply.filter(|_| !r.follows_incoming).map(SupplyInput::Fields),
        follows_incoming: r.follows_incoming.then_some(true),
        checked: (!r.checked).then_some(false),
        kind: r.kind,
        fed_by: r.fed_by.clone(),
        description: r.description.as_ref().map(ToString::to_string),
        ..PotentialRowParam::default()
    }
}

/// What the table asks the app to run, and where a refusal goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// A `wiresettings` or `renamepotential` line from cell (`key`, `col`).
    Cell(usize, ColumnId, String),
    /// The `setdefault` line of the incoming supply: a refusal shows under it.
    Incoming(String),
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
                CHECK => row.checked = r.checked.then_some(false),
                // Typed is its own, the same as the incoming supply or not.
                SUPPLY => {
                    row.supply = (!v.is_empty()).then(|| SupplyInput::Text(v.to_string()));
                    row.follows_incoming = None;
                }
                FROM => {
                    let own = v == OWN;
                    if own && r.supply.is_none() {
                        return Err(AppError::refused(tr!("settings.potentials.type_its_voltage")));
                    }
                    // A typed voltage goes only when its own cell is cleared, or for the incoming supply there is.
                    if !own && !r.follows_incoming && r.supply.is_some() {
                        if v != FOLLOWS {
                            return Err(AppError::refused(tr!("settings.potentials.clear_it_under_voltage")));
                        }
                        if self.source.incoming.supply.is_none() {
                            return Err(AppError::refused(tr!("settings.potentials.choose_the_incoming_supply_first")));
                        }
                    }
                    row.supply = r.supply.filter(|_| own).map(SupplyInput::Fields);
                    row.follows_incoming = (v == FOLLOWS).then_some(true);
                }
                KIND if v.is_empty() => row.kind = None,
                KIND => {
                    use ecad_model::naming::words::Word;
                    let k = ecad_model::connectivity::wiring::PotentialKind::parse(&v.to_lowercase());
                    row.kind = Some(k.ok_or_else(|| AppError::refused(tr!("settings.potentials.kind_is_line_return_or_earth")))?);
                    if is_earth(&r.name, row.kind) {
                        row.follows_incoming = None;
                    }
                }
                FED_BY => row.fed_by = (!v.is_empty()).then(|| v.to_string()),
                DESCRIPTION => row.description = (!v.is_empty()).then(|| v.to_string()),
                _ => {}
            }
            Ok(())
        })
    }

    /// The incoming supply: typed, or picked from the usual ones. Returns the line to run.
    fn show_incoming(&mut self, ui: &mut egui::Ui, writable: bool) -> Option<Ask> {
        const WIDE: f32 = 300.0;
        let label = tr!("settings.potentials.incoming_supply");
        let stored = self.source.incoming.supply.map(|s| s.to_string()).unwrap_or_default();
        let mut text = self.typing.clone().unwrap_or_else(|| stored.clone());
        let mut set = None;
        ui.horizontal(|ui| {
            // As high as its field, so the two are on one line.
            ui.set_min_height(ecad_widgets::tokens::size::CONTROL);
            ecad_widgets::prim::note(ui, label, ecad_widgets::prim::Tone::Neutral);
            let entry = ecad_widgets::control::TextEntry::new(&mut text, label)
                .author_id(INCOMING)
                .placeholder(tr!("settings.potentials.not_chosen"))
                .hint(if self.source.incoming.from_standard { tr!("settings.potentials.from_the_standard") } else { "" })
                .invalid(self.incoming_refusal.as_ref().map(|_| ""))
                .width(WIDE);
            if !writable {
                entry.read_only(true).show(ui);
                return;
            }
            let (r, choose) = entry.show_choice(ui, tr!("settings.potentials.usual_supplies"));
            if r.changed() {
                self.typing = Some(text.clone());
                self.incoming_refusal = None;
            }
            if r.lost_focus() {
                // Enter sets it; Esc, or a click elsewhere, leaves it as it was.
                let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                if let Some(typed) = self.typing.take().filter(|_| enter) {
                    set = Some(typed.trim().to_string());
                }
            }
            egui::Popup::menu(&choose).style(egui::containers::menu::menu_style).show(|ui| {
                for u in &self.source.incoming.usual {
                    if ui.button(&u.supply).on_hover_text(&u.source).clicked() {
                        set = Some(u.supply.clone());
                    }
                }
                ui.separator();
                if ui.button(tr!("settings.potentials.not_chosen")).clicked() {
                    set = Some(String::new());
                }
            });
        });
        if let Some(e) = &self.incoming_refusal {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.potentials.incoming", e);
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        let set = set.filter(|v| *v != stored)?;
        self.typing = None;
        let value = if set.is_empty() { ecad_electrical::wires::incoming::NONE.to_string() } else { set };
        let key = ecad_electrical::defaults::wires::INCOMING_SUPPLY.key.to_string();
        let p = SetdefaultParams { key, value: Some(TextOrNumber::Text(value)), ..SetdefaultParams::default() };
        match ecad_engine::commands::line::<Setdefault>(&p) {
            Ok(l) => Some(Ask::Incoming(l)),
            Err(e) => {
                self.incoming_refusal = Some(e.to_string());
                None
            }
        }
    }

    /// The table: the new name's line while one is added, the merge question, the rows. Returns the
    /// lines to run.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<Ask> {
        let mut out = Vec::new();
        out.extend(self.show_incoming(ui, writable));
        self.table.empty = crate::text::label(EMPTY);
        if self.source.writable != writable {
            self.source.writable = writable;
            self.table.update(&self.source, Changed::All);
        }
        if !writable {
            self.adding = None;
        }
        let selected = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied());
        // Add and Remove are the ribbon's.
        let (add, remove) = (std::mem::take(&mut self.ask_add) && writable, std::mem::take(&mut self.ask_remove) && writable);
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
                let r = ecad_widgets::control::TextEntry::new(name, tr!("settings.potentials.new_potential_s_name"))
                    .author_id(NEW_NAME)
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
                let q = format!("{q} {}", tr!("settings.potentials.merge_joins_arrows"));
                ecad_widgets::prim::note(ui, &q, ecad_widgets::prim::Tone::Warning);
                let r = ui.add(ecad_widgets::prim::Button::new(tr!("agent.busy.merge")).small());
                ecad_widgets::prim::author_id(&r, MERGE);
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
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.potentials", e);
            ecad_widgets::prim::note(ui, e, ecad_widgets::prim::Tone::Error);
        }
        ui.add_space(space::XS);
        // The table takes the panel's room, and at least its rows'.
        let rows_h = (self.source.rows.len().max(1) as f32 + 2.0) * ecad_widgets::tokens::size::ROW_TABLE;
        let h = ui.available_height().max(rows_h);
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
                TableEvent::Button { key, col: col @ (NUMBERED | CHECK), .. } if writable => {
                    if let Ok(line) = self.commit(key, col, String::new()) {
                        out.push(Ask::Cell(key, col, line));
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
                        set(tr!("cables.editor.description"), nonempty(&said(r)), ""),
                        set(tr!("settings.text_styles.kind"), nonempty(&kind_word(r.kind)), "").choice(),
                        set(tr!("settings.potentials.voltage"), nonempty(&voltage), crate::text::label(voltage_from(r))),
                        set(tr!("settings.checks.check"), yes_no(r.checked), ""),
                        set(tr!("devices.renumber_dialog.prefix"), nonempty(&r.prefix.as_ref().map(ToString::to_string).unwrap_or_default()), ""),
                        set(tr!("settings.potentials.numbered"), yes_no(r.numbered), ""),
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
                        read(tr!("checks.which.field_size"), nonempty(&on.size)).unit(crate::workspace::detail::MM2),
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
        let mut incoming = None;
        view.refresh(count, || {
            let w = self.call::<Wiresettings>(WiresettingsParams::default()).ok()?;
            incoming = Some(w.incoming);
            Some(w.potentials)
        });
        if let Some(i) = incoming {
            view.source.incoming = i;
            view.table.update(&view.source, Changed::All);
        }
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
                Ask::Incoming(line) => {
                    view.incoming_refusal = self.run_line(&line);
                }
                Ask::Table(line) => {
                    view.refusal = self.run_line(&line);
                }
            }
        }
        self.settings.potentials = view;
    }
}
