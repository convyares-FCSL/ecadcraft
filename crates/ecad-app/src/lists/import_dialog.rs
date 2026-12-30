//! The Import a list dialog: the file and its sheet, which column is which field, and what each row does, before
//! anything is made. Import runs `importlist` with the preview's `based_on`, one step to undo; a preview the file or
//! the project has moved on from is refused by the command and computed again here.
//!
//! Update map: the preview is computed when the file, the sheet, a column or a ticked row changes, never on commits.

use std::collections::BTreeSet;

use ecad_electrical::lists::columns::{ListColumn, ListField, ListKind, Wanted};
use ecad_electrical::lists::commands::{ImportlistParams, ImportlistReply, ListRow, RowState};
use ecad_text_macros::tr;
use ecad_widgets::control::Select;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Checkbox, Kind, Segmented, Tone};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui;

use crate::shell::pick::{PathSpec, TABLES, path_field};

/// The dialog's window id.
pub const DIALOG_ID: &str = "ecad.importlist.dialog";
/// The file's field.
pub const PATH: &str = "ecad.importlist.path";
/// Which wire type a table of wire is of.
pub const WIRE_TYPE: &str = "ecad.importlist.wire_type";
/// The Import button.
pub const IMPORT: &str = "ecad.importlist.import";
const LIST_FILE: PathSpec = PathSpec::open(TABLES, Some(("CSV, Excel", &["csv", "txt", "xlsx"])));
/// Every row, for the preview.
const EVERY_ROW: usize = usize::MAX;

/// The widest the dialog is, and its lists' heights.
const WIDTH: f32 = 1000.0;
const COLUMNS_H: f32 = 9.0 * size::ROW_TABLE;
const ROWS_H: f32 = 9.0 * size::ROW_TABLE;
/// The slots to be added that are named.
const SLOTS_SAID: usize = 6;
/// The columns of the two lists.
const LETTER_W: f32 = 40.0;
const HEADING_W: f32 = 240.0;
const FIELD_W: f32 = 220.0;
const TICK_W: f32 = 72.0;
const STATE_W: f32 = 96.0;
const TAG_W: f32 = 130.0;
const PLACE_W: f32 = 150.0;

/// What the dialog asks of the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Compute the preview.
    Preview(ImportlistParams),
    /// Import.
    Import(ImportlistParams),
    Cancel,
}

/// The dialog's state.
#[derive(Debug, Clone, Default)]
pub struct ImportDialog {
    pub kind: ListKind,
    pub path: String,
    /// The path the preview is of.
    asked: String,
    sheet: Option<String>,
    columns: Wanted,
    leave_out: BTreeSet<u32>,
    /// Which rows are listed: 0 all, else [`SHOWN`]'s.
    shown: usize,
    pub preview: Option<ImportlistReply>,
    pub error: Option<String>,
    pub read_only: bool,
    /// The wire types of the project, and which of them a table of wire is of where its rows do not say; empty for none.
    types: Vec<String>,
    pub wire_type: String,
}

/// The states a person can list by themselves.
const SHOWN: [RowState; 4] = [RowState::New, RowState::Changed, RowState::Same, RowState::Unread];

fn state_words(s: RowState) -> &'static str {
    match s {
        RowState::New => tr!("devices.renumber_dialog.new"),
        RowState::Changed => tr!("shell.home.changed"),
        RowState::Same => tr!("lists.import.same"),
        RowState::Unread => tr!("lists.import.unread"),
        RowState::LeftOut => tr!("reports.bom_setup.wires_out"),
    }
}

fn state_ink(s: RowState) -> ecad_model::palette::Color {
    let shell = ecad_widgets::SHELL;
    match s {
        RowState::New => Tone::Ok.text(),
        RowState::Changed => Tone::Warning.text(),
        RowState::Unread => Tone::Error.text(),
        RowState::Same | RowState::LeftOut => shell.text_3,
    }
}

/// Where row `r`'s channel is: `-N01 / 2 / 5` for a node, a slot and a channel.
fn place_words(r: &ListRow) -> String {
    let Some(p) = &r.place else { return "\u{2013}".into() };
    let number = |n: Option<u32>| n.map_or_else(|| "\u{2013}".to_string(), |n| n.to_string());
    format!("{} / {} / {}", p.node.as_deref().unwrap_or("\u{2013}"), number(p.slot_number), number(p.channel))
}

/// What row `r` sets, and what of it could not be read.
fn row_words(r: &ListRow) -> (String, String) {
    let set: Vec<String> = r
        .changes
        .iter()
        .map(|c| {
            let field = crate::text::label(c.field.label());
            match &c.from {
                Some(from) => format!("{field}: {from} \u{2192} {}", c.to),
                None => format!("{field}: {}", c.to),
            }
        })
        .collect();
    let wrong: Vec<String> = r
        .problems
        .iter()
        .map(|p| match &p.column {
            Some(c) => format!("{c}{}: {}", r.row, p.words),
            None => p.words.clone(),
        })
        .collect();
    (set.join("; "), wrong.join(" "))
}

/// `text` in a cell `width` wide, cut to it; the whole of it on hover.
fn cell(ui: &mut egui::Ui, width: f32, text: &str, ink: ecad_model::palette::Color) -> egui::Response {
    ui.allocate_ui_with_layout(egui::vec2(width, size::ROW_TABLE), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_width(width);
        let text = egui::RichText::new(text).size(ui_type::BODY.size).color(ecad_widgets::color(ink));
        ui.add(egui::Label::new(text).truncate())
    })
    .inner
}

impl ImportDialog {
    /// The dialog for lists of `kind`, with no file yet.
    pub fn new(kind: ListKind, read_only: bool) -> Self {
        ImportDialog { kind, read_only, ..ImportDialog::default() }
    }

    /// What the dialog is set to, as the command takes it.
    pub fn params(&self, dry_run: bool) -> ImportlistParams {
        ImportlistParams {
            path: Some(self.asked.clone()),
            kind: Some(self.kind),
            sheet: self.sheet.clone(),
            columns: (!self.columns.is_empty()).then(|| self.columns.clone()),
            leave_out: (!self.leave_out.is_empty()).then(|| self.leave_out.iter().copied().collect()),
            dry_run: Some(dry_run),
            most_rows: Some(if dry_run { EVERY_ROW } else { 0 }),
            based_on: self.preview.as_ref().filter(|_| !dry_run).map(|p| p.based_on.clone()),
            wire_type: Some(self.wire_type.clone()).filter(|t| self.kind == ListKind::WireTypes && !t.is_empty()),
            ..ImportlistParams::default()
        }
    }

    /// This dialog for lists of `kind` and the file at `path`, with nothing chosen of its columns and rows.
    fn afresh(&mut self, kind: ListKind, path: String) -> Self {
        let (types, wire_type) = (std::mem::take(&mut self.types), std::mem::take(&mut self.wire_type));
        ImportDialog { path: self.path.clone(), asked: path, types, wire_type, ..ImportDialog::new(kind, self.read_only) }
    }

    /// Draw it; what it asks, if anything.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let title = tr!("workspace.frame.import_a_list");
        let n = self.preview.as_ref().map_or(0, |p| p.counts.new + p.counts.changed);
        let blocked = if self.read_only { Some(tr!("lists.import.read_only")) } else { (n == 0).then_some(tr!("lists.import.nothing")) };
        let width = (ctx.content_rect().width() - 4.0 * space::L).clamp(size::DIALOG_M, WIDTH);
        let shown = Dialog::new(egui::Id::unique(DIALOG_ID), title, DIALOG_ID).width(width).show(
            ctx,
            |ui| self.body(ui),
            |ui| {
                // Laid right to left: the primary first.
                let import = action(ui, &tr!("lists.import.import_n", n = n.to_string()), Kind::Primary, IMPORT, blocked).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.importlist.cancel", None).clicked();
                (import, cancel)
            },
        );
        let (import, cancel) = shown.footer;
        if import {
            return Some(Out::Import(self.params(false)));
        }
        if cancel || shown.closed {
            return Some(Out::Cancel);
        }
        shown.body.then(|| Out::Preview(self.params(true)))
    }

    /// The file, the columns and the rows. Whether the preview is to be computed again.
    fn body(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.spacing_mut().item_spacing.y = space::XS;
        prim::property_row(ui, tr!("lists.import.one_row_is"), |ui| {
            const KINDS: [ListKind; 5] = [ListKind::Devices, ListKind::Io, ListKind::Cables, ListKind::Wires, ListKind::WireTypes];
            let mut k = KINDS.iter().position(|x| *x == self.kind).unwrap_or(0);
            let words = [
                tr!("lists.import.a_device"),
                tr!("lists.import.a_channel"),
                tr!("lists.import.a_cable"),
                tr!("lists.import.a_wire"),
                tr!("lists.import.a_wire_size"),
            ];
            let r = Segmented::new(&mut k, &words).name("ecad.importlist.kind").show(ui);
            if r.clicked.is_some()
                && let Some(kind) = KINDS.get(k).filter(|x| **x != self.kind)
            {
                // The same file as the other list: its columns are matched afresh.
                let sheet = self.sheet.take();
                *self = ImportDialog { sheet, ..self.afresh(*kind, self.asked.clone()) };
                changed = !self.asked.is_empty();
            }
        });
        prim::property_row(ui, tr!("developer.debugger.file"), |ui| {
            let r = path_field(ui, &mut self.path, PATH, LIST_FILE, None);
            // A typed path is read once it is whole: when the field is left.
            if self.path != self.asked && !r.has_focus() && !self.path.trim().is_empty() {
                *self = self.afresh(self.kind, self.path.clone());
                changed = true;
            }
        });
        if self.kind == ListKind::WireTypes {
            prim::property_row(ui, tr!("settings.potentials.wire_type"), |ui| {
                let mut names = vec![tr!("lists.import.as_the_rows_say")];
                names.extend(self.types.iter().map(String::as_str));
                let mut k = self.types.iter().position(|t| *t == self.wire_type).map_or(0, |i| i + 1);
                let r = Select::new(&mut k, &names, tr!("settings.potentials.wire_type")).author_id(WIRE_TYPE).width(FIELD_W).show(ui);
                if r.changed() {
                    self.wire_type = k.checked_sub(1).and_then(|i| self.types.get(i)).cloned().unwrap_or_default();
                    changed |= !self.asked.is_empty();
                }
            });
        }
        if self.asked.is_empty() {
            let hint = match self.kind {
                ListKind::Devices => tr!("lists.import.hint_devices"),
                ListKind::Io => tr!("lists.import.hint_io"),
                ListKind::Cables => tr!("lists.import.hint_cables"),
                ListKind::Wires => tr!("lists.import.hint_wires"),
                ListKind::WireTypes => tr!("lists.import.hint_wire_types"),
            };
            prim::note(ui, hint, Tone::Neutral);
        }
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        let Some(p) = self.preview.take() else { return changed };
        if p.sheets.len() > 1 {
            prim::property_row(ui, tr!("inspector.page.sheet"), |ui| {
                let names: Vec<&str> = p.sheets.iter().map(String::as_str).collect();
                let mut k = p.sheets.iter().position(|s| Some(s) == p.sheet.as_ref()).unwrap_or(0);
                let r = Select::new(&mut k, &names, tr!("inspector.page.sheet")).author_id("ecad.importlist.sheet").width(FIELD_W).show(ui);
                if r.changed()
                    && let Some(s) = p.sheets.get(k)
                {
                    // Another sheet has its own columns and rows.
                    self.sheet = Some(s.clone());
                    self.columns.clear();
                    self.leave_out.clear();
                    changed = true;
                }
            });
        }
        changed |= self.columns_table(ui, &p);
        ui.add_space(space::S);
        match &p.needs {
            Some(needs) => {
                prim::note(ui, needs, Tone::Warning);
            }
            None => changed |= self.rows_table(ui, &p),
        }
        self.preview = Some(p);
        changed
    }

    /// Each column with its field, any of which can be changed.
    fn columns_table(&mut self, ui: &mut egui::Ui, p: &ImportlistReply) -> bool {
        let s = ecad_widgets::SHELL;
        let mut changed = false;
        let fields = ListField::of(self.kind);
        let mut names: Vec<&str> = vec![tr!("cables.list.not_used")];
        names.extend(fields.iter().map(|f| crate::text::label(f.label())));
        let used = p.columns.iter().filter(|c| c.field.is_some()).count();
        prim::caption(ui, &tr!("lists.import.columns_n", used = used.to_string(), n = p.columns.len().to_string()));
        // A row more than the columns, for the page bar when there are many.
        let height = COLUMNS_H.min((p.columns.len() + 1) as f32 * size::ROW_TABLE);
        ui.allocate_ui(egui::vec2(ui.available_width(), height), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ecad_widgets::paging::list(ui, egui::Id::unique("ecad.importlist.columns"), p.columns.len(), size::ROW_TABLE, None, |ui, i| {
                if let Some(c) = p.columns.get(i) {
                    ui.horizontal(|ui| {
                        cell(ui, LETTER_W, &c.column, s.text_3);
                        cell(ui, HEADING_W, &c.heading, if c.field.is_some() { s.text } else { s.text_2 });
                        let mut k = c.field.and_then(|f| fields.iter().position(|x| *x == f)).map_or(0, |i| i + 1);
                        let name = tr!("lists.import.column_c", c = format!("{} {}", c.column, c.heading));
                        let id = format!("ecad.importlist.column.{}", c.column);
                        if Select::new(&mut k, &names, &name).author_id(&id).width(FIELD_W).show(ui).changed() {
                            self.set_column(&p.columns, c, k.checked_sub(1).and_then(|i| fields.get(i)).copied());
                            changed = true;
                        }
                        ui.add_space(space::M);
                        let rest = ui.available_width();
                        cell(ui, rest, c.example.as_deref().unwrap_or_default(), s.text_3);
                    });
                }
            });
        });
        changed
    }

    /// Make `column` the field `to`; the column that was it is not used any more.
    fn set_column(&mut self, all: &[ListColumn], column: &ListColumn, to: Option<ListField>) {
        // The rest stay as they are shown: a column set by hand must not move another.
        for c in all {
            self.columns.insert(c.column.clone(), c.field.filter(|f| Some(*f) != to));
        }
        self.columns.insert(column.column.clone(), to);
    }

    /// Each row with what it does; a row not ticked is left out.
    fn rows_table(&mut self, ui: &mut egui::Ui, p: &ImportlistReply) -> bool {
        let s = ecad_widgets::SHELL;
        let mut changed = false;
        let n = &p.counts;
        let counts = [n.new, n.changed, n.same, n.unread];
        let mut items = vec![tr!("lists.import.all_n", n = p.rows.len().to_string())];
        items.extend(SHOWN.iter().zip(counts).map(|(s, n)| format!("{} {n}", state_words(*s))));
        let items: Vec<&str> = items.iter().map(String::as_str).collect();
        Segmented::new(&mut self.shown, &items).name("ecad.importlist.shown").show(ui);
        if !p.slots.is_empty() {
            let slots: Vec<String> = p
                .slots
                .iter()
                .take(SLOTS_SAID)
                .map(|x| {
                    tr!("lists.import.slot_added", node = x.node, slot = x.slot_number.to_string(), plc_type = x.plc_type, n = x.channels.to_string())
                })
                .collect();
            let more = if p.slots.len() > SLOTS_SAID { ", \u{2026}" } else { "" };
            prim::body(ui, &tr!("lists.import.slots_added", slots = format!("{}{more}", slots.join(", "))), true);
        }
        let only = self.shown.checked_sub(1).and_then(|i| SHOWN.get(i));
        let rows: Vec<&ListRow> = p.rows.iter().filter(|r| only.is_none_or(|s| r.state == *s)).collect();
        ui.allocate_ui(egui::vec2(ui.available_width(), ROWS_H), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ecad_widgets::paging::list(ui, egui::Id::unique("ecad.importlist.rows"), rows.len(), size::ROW_TABLE, None, |ui, i| {
                if let Some(r) = rows.get(i) {
                    ui.horizontal(|ui| {
                        // A row that could not be read does not go in, ticked or not.
                        let read = r.state != RowState::Unread;
                        let mut on = read && !self.leave_out.contains(&r.row);
                        let tick = ui
                            .allocate_ui_with_layout(egui::vec2(TICK_W, size::ROW_TABLE), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_width(TICK_W);
                                ui.add_enabled_ui(read, |ui| Checkbox::new(&mut on, &r.row.to_string()).show(ui)).inner
                            })
                            .inner;
                        prim::author_id(&tick, &format!("ecad.importlist.row.{}", r.row));
                        if tick.changed() {
                            if on {
                                self.leave_out.remove(&r.row);
                            } else {
                                self.leave_out.insert(r.row);
                            }
                            changed = true;
                        }
                        cell(ui, STATE_W, state_words(r.state), state_ink(r.state));
                        cell(ui, TAG_W, r.name.as_deref().unwrap_or("\u{2013}"), s.text);
                        if self.kind == ListKind::Io {
                            cell(ui, PLACE_W, &place_words(r), s.text).on_hover_text(tr!("lists.import.place"));
                        }
                        let (set, wrong) = row_words(r);
                        let rest = ui.available_width();
                        match (set.is_empty(), wrong.is_empty()) {
                            (_, true) => cell(ui, rest, &set, s.text_2),
                            (true, false) => cell(ui, rest, &wrong, Tone::Error.text()),
                            // What is wrong first: it is what a person has to see.
                            (false, false) => {
                                cell(ui, rest * 0.55, &wrong, Tone::Error.text());
                                let rest = ui.available_width();
                                cell(ui, rest, &set, s.text_2)
                            }
                        };
                    });
                }
            });
        });
        changed
    }
}

impl crate::shell::app::App {
    /// Open the Import a list dialog for lists of `kind`.
    pub fn open_import_list(&mut self, kind: ListKind) {
        if self.project_open() {
            let mut d = ImportDialog::new(kind, !self.writable());
            if let Some(p) = self.project.clone() {
                use ecad_model::registry::styles::rows;
                let names = p.read(&mut self.cad.session, |p, _| {
                    let types = rows(p.ledger.document(), &ecad_electrical::styles::wire::CATALOGUE);
                    types.into_iter().map(|r| r.name).collect()
                });
                d.types = names.unwrap_or_default();
                if kind == ListKind::WireTypes && self.wire_types_shown() {
                    d.wire_type = self.settings.wire_types.row().map(|r| r.name.clone()).unwrap_or_default();
                }
            }
            self.dialogs.import_list = Some(d);
        }
    }

    /// Compute the dialog's preview.
    fn import_preview(&mut self, p: ImportlistParams) {
        let r = self.call::<ecad_electrical::lists::commands::Importlist>(p);
        let Some(d) = &mut self.dialogs.import_list else { return };
        match r {
            Ok(r) => (d.preview, d.error) = (Some(r), None),
            Err(e) => (d.preview, d.error) = (None, Some(e.to_string())),
        }
    }

    /// The Import a list dialog per frame: its preview, Import, and the list the devices are in after it.
    pub(crate) fn import_list_window(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.dialogs.import_list else { return };
        match d.show(ctx) {
            Some(Out::Preview(p)) => self.import_preview(p),
            Some(Out::Import(p)) => match self.call::<ecad_electrical::lists::commands::Importlist>(p) {
                Ok(_) => {
                    let kind = self.dialogs.import_list.take().map(|d| d.kind).unwrap_or_default();
                    let list = match kind {
                        ListKind::Devices => crate::shell::ListsView::Devices,
                        ListKind::Io => crate::shell::ListsView::Plc,
                        ListKind::Cables => crate::shell::ListsView::Cables,
                        ListKind::Wires => crate::shell::ListsView::Wires,
                        ListKind::WireTypes => return self.open_wire_types(),
                    };
                    self.show_project_tab(list);
                }
                Err(e) => {
                    // The file or the project has moved on: the preview is made again, under the reason.
                    if let Some(p) = self.dialogs.import_list.as_ref().map(|d| d.params(true)) {
                        self.import_preview(p);
                    }
                    if let Some(d) = &mut self.dialogs.import_list {
                        d.error = Some(e.to_string());
                    }
                }
            },
            Some(Out::Cancel) => self.dialogs.import_list = None,
            None => {}
        }
    }
}
