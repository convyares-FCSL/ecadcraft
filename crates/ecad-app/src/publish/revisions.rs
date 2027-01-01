//! Release ▸ Revisions: the project's revisions as one table on the backdrop, newest first. The first row is the
//! pending revision: its cells are typed here and written with `revision`, one undo step each. Issued rows
//! are read. Release, Reopen, Open folder and Issue are the ribbon's; Properties shows the picked revision.
//! After the six every project has come the project's own columns ([`edit_columns`]): **+ Column** adds one, and a right-click
//! on its title renames it or takes it out. They are the standard's when the project has one, so a project that starts on it
//! has them too.
//!
//! **Update map:** the copy is `projectprops {}`'s reply, read again (with the release folders on disk) only
//! when the project's change count moves.

use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams, Revision, RevisionParams};
use ecad_electrical::releases::revisions::{COLUMNS_KEY, ColumnEdit, SIX, edit_columns};
use ecad_electrical::styles::commands::defaults::{self as default_cmds, Target};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};

use crate::commands::ribbon::RevisionRun;
use crate::reports::report::DASH;
use crate::settings::sheets::{RevRow, Revisions};
use crate::shell::app::{App, NameBoxKind};
use crate::shell::ribbon::Greyed;
use crate::workspace::panels::Stack;

const STATE: ColumnId = ColumnId(6);
const FOLDER: ColumnId = ColumnId(7);
/// The first id of the project's own columns.
const OWN: u16 = 16;
/// The stable id of **+ Column**, and its room in the table's head.
pub const NEW_COLUMN: &str = "ecad.publish.revisions.new_column";
const NEW_COLUMN_W: f32 = 120.0;

/// An id for each of `fields`, the project's own columns. It comes from the field's name, so what a person chose for a column
/// (its width, its place) stays with it when another is taken out.
fn own_ids(fields: &[(String, String)]) -> Vec<ColumnId> {
    let mut out: Vec<ColumnId> = Vec::new();
    for (field, _) in fields {
        let from = field.bytes().fold(0_u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
        let id = |k: u32| ColumnId(OWN + u16::try_from(from.wrapping_add(k) % 60_000).unwrap_or(0));
        out.extend((0..=u32::from(OWN)).map(id).find(|i| !out.contains(i)));
    }
    out
}

#[derive(Debug, Default)]
pub(crate) struct Rows {
    cols: Vec<Column>,
    /// The pending row's six values, then the issued rows, newest first.
    pending: [String; 6],
    issued: Vec<RevRow>,
    /// The project's own columns: each one's id, field and title, and what the pending row says in it.
    own: Vec<(ColumnId, String, String)>,
    own_pending: Vec<String>,
    keys: Vec<usize>,
    writable: bool,
}

impl TableSource for Rows {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let read = |t: &str| Cell::Read { text: if t.is_empty() { DASH.into() } else { t.to_string() }, go: false };
        if let Some(i) = self.own.iter().position(|o| o.0 == col) {
            let said = if k == 0 { self.own_pending.get(i) } else { self.issued.get(k - 1).and_then(|r| r.extra.get(i)) };
            let said = said.map_or("", String::as_str);
            return if k == 0 && self.writable { Cell::Input(said.to_string()) } else { read(said) };
        }
        let field = usize::from(col.0);
        // Row 0 is the pending revision.
        if k == 0 {
            return match col {
                STATE => Cell::Badge(ecad_text_macros::tr!("history.panel.pending").into(), ecad_widgets::prim::Tone::Provisional),
                FOLDER => read(""),
                _ if self.writable => self.pending.get(field).map_or(Cell::Empty, |v| Cell::Input(v.clone())),
                _ => self.pending.get(field).map_or(Cell::Empty, |v| read(v)),
            };
        }
        let Some(r) = self.issued.get(k - 1) else { return Cell::Empty };
        match col {
            STATE => read(ecad_text_macros::tr!("publish.revisions.issued")),
            FOLDER => match (&r.released, r.folder_exists) {
                (Some(f), true) => Cell::Read { text: f.clone(), go: true },
                (Some(f), false) => {
                    Cell::Badge(format!("{f} \u{b7} {}", ecad_text_macros::tr!("publish.revisions.not_found")), ecad_widgets::prim::Tone::Warning)
                }
                (None, _) => read(""),
            },
            _ if field == 0 => r.fields.first().map_or(Cell::Empty, |v| Cell::Text(v.clone())),
            _ => r.fields.get(field).map_or(Cell::Empty, |v| read(v)),
        }
    }
    fn column_menu(&self, col: ColumnId) -> Vec<MenuItem> {
        if !self.writable || !self.own.iter().any(|o| o.0 == col) {
            return Vec::new();
        }
        [ecad_text_macros::tr!("publish.revisions.rename_column"), ecad_text_macros::tr!("publish.revisions.take_out")]
            .map(|w| MenuItem { label: w.to_string(), greyed: None, key: None })
            .into()
    }
}

/// The table's columns: the six, the project's own, then the state and the release folder.
fn table_columns(own: &[(ColumnId, String, String)]) -> Vec<Column> {
    let set = |i: u16, title: &'static str, w: f32| Column::set(i, title, Width::Initial(w));
    let mut cols = vec![
        set(0, ecad_text_macros::en!("history.release_dialog.rev"), 80.0),
        set(1, ecad_text_macros::en!("history.release_dialog.date"), 130.0),
        set(2, ecad_text_macros::en!("cables.editor.description"), 420.0),
        set(3, ecad_text_macros::en!("history.release_dialog.drawn"), 130.0),
        set(4, ecad_text_macros::en!("history.release_dialog.checked"), 130.0),
        set(5, ecad_text_macros::en!("history.release_dialog.approved"), 130.0),
    ];
    cols.extend(own.iter().map(|(id, _, title)| Column::set(id.0, title.clone(), Width::Initial(130.0))));
    cols.push(Column::read(STATE.0, ecad_text_macros::en!("plc.list.state"), Width::Initial(100.0)));
    cols.push(Column::read(FOLDER.0, ecad_text_macros::en!("publish.revisions.released_to"), Width::Remainder));
    cols
}

/// Release ▸ Revisions' state.
#[derive(Debug)]
pub struct RevisionsView {
    rows: Rows,
    table: Table<usize>,
    stack: Stack,
    /// The project's custom revision columns (field, header), shown in Properties.
    custom: Vec<(String, String)>,
    custom_pending: Vec<String>,
    /// The branch shown when it is not a release line: a revision is issued on main.
    off_main: Option<String>,
    /// The name of the project's standard, when it has one.
    standard: Option<String>,
    error: Option<String>,
    seen: Option<u64>,
}

impl Default for RevisionsView {
    fn default() -> Self {
        let mut table = Table::new("ecad.publish.revisions", "revisions");
        table.toolbar = false;
        Self {
            rows: Rows { cols: table_columns(&[]), keys: vec![0], ..Rows::default() },
            table,
            stack: Stack::new(1),
            custom: Vec::new(),
            custom_pending: Vec::new(),
            off_main: None,
            standard: None,
            error: None,
            seen: None,
        }
    }
}

impl RevisionsView {
    /// Where a new column goes, in words.
    pub(crate) fn belongs(&self) -> String {
        match &self.standard {
            Some(name) => ecad_text_macros::tr!("publish.revisions.column_is_the_standards", name = name.clone()),
            None => ecad_text_macros::tr!("publish.revisions.column_is_the_projects").to_string(),
        }
    }

    /// The row picked; row 0 is the pending revision.
    pub fn picked_key(&self) -> Option<usize> {
        self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())
    }

    /// The picked issued revision.
    fn picked_issued(&self) -> Option<&RevRow> {
        self.picked_key().and_then(|k| k.checked_sub(1)).and_then(|i| self.rows.issued.get(i))
    }

    /// Pick row `row` (0 is the pending revision), as a click on it does.
    pub fn pick(&mut self, row: usize) {
        self.table.selection.set([row]);
    }
}

impl App {
    /// Whether Release ▸ Revisions is shown.
    pub fn revisions_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Release
            && self.shell.state.tab() == crate::shell::Tab::Revisions
    }

    /// An issued revision was opened: its pages are what it shows, so a workspace with no page goes to Draw.
    pub(crate) fn show_opened_revision(&mut self) {
        if !self.shell.state.workspace.shows_page(self.shell.state.tab()) {
            self.set_workspace(crate::shell::Workspace::Draw);
        }
    }

    /// Go to Release ▸ Revisions (leaving Settings and Home).
    pub fn open_revisions_tab(&mut self) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Release);
        self.shell.state.set_tab(crate::shell::Tab::Revisions);
    }

    fn revisions_sync(&mut self) {
        let count = self.change_count();
        if self.shell.revisions.seen == Some(count) {
            return;
        }
        let read_only = self.header().read_only;
        let off_main = self.branch_info().filter(|b| !b.release_line).map(|b| b.name);
        let Ok(reply) = self.call::<Projectprops>(ProjectpropsParams::default()) else { return };
        let mut model = Revisions::from_reply(&reply, read_only || off_main.is_some());
        self.fill_folders(&mut model);
        let standard = self.read_doc(|doc| doc.company_library().map(|(_, l)| l.name.to_string())).flatten();
        let v = &mut self.shell.revisions;
        v.rows.pending = model.pending.clone();
        v.rows.issued = model.issued.clone();
        v.rows.keys = (0..=v.rows.issued.len()).collect();
        v.rows.writable = !model.read_only;
        v.rows.own = own_ids(&model.custom).into_iter().zip(&model.custom).map(|(id, (f, h))| (id, f.clone(), h.clone())).collect();
        v.rows.own_pending = model.custom_pending.clone();
        v.rows.cols = table_columns(&v.rows.own);
        v.standard = standard;
        v.custom = model.custom.clone();
        v.custom_pending = model.custom_pending.clone();
        v.off_main = off_main;
        v.table.update(&v.rows, Changed::All);
        if v.picked_key().is_none() {
            v.table.selection.set([0]);
        }
        v.seen = Some(count);
    }

    /// Pick issued revision `n`, the newest first, and scroll to it.
    pub(crate) fn show_issued(&mut self, n: usize) {
        self.revisions_sync();
        let v = &mut self.shell.revisions;
        v.table.go_to(&v.rows, &[n + 1]);
    }

    /// Whether a Revisions ribbon button can run now, and why not.
    pub(crate) fn revision_run_enabled(&mut self, run: RevisionRun) -> Result<(), Greyed> {
        if !self.project_open() {
            return Err(Greyed::from(ecad_text_macros::tr!("shell.ribbon.open_a_project").to_string()));
        }
        let v = &self.shell.revisions;
        let issued = || Err(Greyed::from(ecad_text_macros::tr!("publish.revisions.pick_an_issued_revision_first").to_string()));
        match run {
            RevisionRun::Issue | RevisionRun::AddPage | RevisionRun::Columns => Ok(()),
            RevisionRun::Compare | RevisionRun::Clouds if v.rows.issued.is_empty() => {
                Err(Greyed::from(ecad_text_macros::tr!("shell.compare.nothing_issued").to_string()))
            }
            RevisionRun::Compare | RevisionRun::Clouds => Ok(()),
            RevisionRun::Reopen => v.picked_issued().map_or_else(issued, |_| Ok(())),
            RevisionRun::OpenFolder => match v.picked_issued() {
                None => issued(),
                Some(r) if r.folder.is_some() && r.folder_exists => Ok(()),
                Some(_) => Err(Greyed::from(ecad_text_macros::tr!("publish.revisions.this_revision_has_no_release_folder").to_string())),
            },
        }
    }

    /// Run a Revisions ribbon button.
    pub(crate) fn revision_run(&mut self, run: RevisionRun) {
        let v = &mut self.shell.revisions;
        v.error = None;
        match run {
            // Issuing without a release has its own question and rules: the Revisions window asks them.
            RevisionRun::Issue => self.open_revisions(),
            RevisionRun::AddPage => self.open_add_page_of((ecad_model::GenKind::Revisions, None)),
            RevisionRun::Columns => v.table.columns_open = true,
            RevisionRun::Compare => match v.picked_issued().and_then(|r| r.fields.first().cloned()) {
                Some(rev) => self.compare(Some(rev), None),
                None => self.open_compare(),
            },
            RevisionRun::Clouds => self.shell.revisions.error = self.cloud_changes(None),
            RevisionRun::Reopen => {
                if let Some(rev) = v.picked_issued().and_then(|r| r.fields.first().cloned()) {
                    let refused = self.run_typed::<ecad_engine::pages::commands::sheets::Openrevision>(
                        &ecad_engine::pages::commands::sheets::OpenrevisionParams { rev },
                    );
                    if refused.is_none() {
                        self.show_opened_revision();
                    }
                    self.shell.revisions.error = refused;
                    self.refresh_panel();
                }
            }
            RevisionRun::OpenFolder => {
                if let Some(f) = v.picked_issued().and_then(|r| r.folder.clone())
                    && let Err(e) = crate::history::release_dialog::open_folder(&f)
                {
                    self.shell.revisions.error = Some(e.to_string());
                }
            }
        }
    }

    /// Name the column `column` of the table, or a new one, `name`: the refusal, if any.
    pub(crate) fn name_revision_column(&mut self, column: Option<ColumnId>, name: &str) -> Option<String> {
        let field = match column {
            None => None,
            Some(id) => Some(self.shell.revisions.rows.own.iter().find(|o| o.0 == id)?.1.clone()),
        };
        self.edit_revision_columns(match &field {
            None => ColumnEdit::Add(name),
            Some(field) => ColumnEdit::Rename { field, header: name },
        })
    }

    /// Write the column lists `edit` changes, each at its level: the refusal, if any.
    fn edit_revision_columns(&mut self, edit: ColumnEdit<'_>) -> Option<String> {
        let lists = match self.read_doc(|doc| edit_columns(doc, edit))? {
            Ok(lists) => lists,
            Err(e) => return Some(e.to_string()),
        };
        lists.into_iter().find_map(|(level, text)| {
            self.run_typed::<default_cmds::Setdefault>(&default_cmds::call(COLUMNS_KEY, level, Target::Project, Some(&text)))
        })
    }

    /// Release ▸ Revisions: the table, as one panel on the backdrop.
    pub(crate) fn revisions_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.revisions_sync();
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        let mut asks: Vec<String> = Vec::new();
        let mut open_folder = None;
        let (mut new_column, mut on_title) = (false, None);
        crate::shell::in_rect(ui, main, "ecad.publish.revisions.view", |ui| {
            let v = &mut self.shell.revisions;
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let pending = v.rows.pending.first().cloned().unwrap_or_default();
                let summary = format!(
                    "{} {} \u{b7} {} {pending} {}",
                    v.rows.issued.len(),
                    ecad_text_macros::tr!("publish.revisions.issued"),
                    ecad_text_macros::tr!("history.release_dialog.rev"),
                    ecad_text_macros::tr!("history.panel.pending")
                );
                let tools = |ui: &mut egui::Ui| {
                    let words = ecad_text_macros::tr!("publish.revisions.plus_column");
                    let add = ui.add_enabled_ui(v.rows.writable, |ui| ui.add(ecad_widgets::prim::Button::new(words).small())).inner;
                    ecad_widgets::prim::author_id(&add, NEW_COLUMN);
                    new_column = add.on_hover_text(ecad_text_macros::tr!("publish.revisions.new_column")).clicked();
                };
                let title = ecad_text_macros::tr!("inspector.page.revisions");
                if !v.stack.head_with(ui, 0, title, "", &summary, NEW_COLUMN_W, tools, |_| {}) {
                    return;
                }
                let note = |ui: &mut egui::Ui, words: &str, ink| {
                    ui.label(egui::RichText::new(words).font(crate::shell::bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(ink)));
                    ui.add_space(space::S);
                };
                if let Some(b) = &v.off_main {
                    note(
                        ui,
                        &format!(
                            "{} {b}. {}",
                            ecad_text_macros::tr!("publish.revisions.you_are_on_branch"),
                            ecad_text_macros::tr!("publish.revisions.a_revision_is_typed_and_issued")
                        ),
                        s.warning,
                    );
                }
                if let Some(e) = &v.error {
                    ecad_widgets::live::announce_new(ui.ctx(), "ecad.revisions", e);
                    note(ui, e, s.error);
                }
                let h = ui.available_height().max(4.0 * ecad_widgets::tokens::size::ROW_TABLE);
                ui.allocate_ui(egui::vec2(inside, h), |ui| {
                    ui.set_min_height(h);
                    for e in v.table.show(ui, &v.rows) {
                        match e {
                            // The pending row's cells: one `revision` each.
                            TableEvent::Commit { key: 0, col, value } => {
                                let own = v.rows.own.iter().position(|o| o.0 == col);
                                let (f, was) = match own {
                                    Some(i) => (v.rows.own.get(i).map(|o| o.1.as_str()), v.rows.own_pending.get(i)),
                                    None => (SIX.get(usize::from(col.0)).copied(), v.rows.pending.get(usize::from(col.0))),
                                };
                                let Some(f) = f else { continue };
                                if was.is_some_and(|was| was.trim() != value.trim()) {
                                    let p = RevisionParams::one(f, (!value.trim().is_empty()).then(|| value.trim().to_string()));
                                    asks.extend(ecad_engine::commands::line::<Revision>(&p).ok());
                                }
                            }
                            TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                                open_folder =
                                    key.checked_sub(1).and_then(|i| v.rows.issued.get(i)).and_then(|r| r.folder.clone().filter(|_| r.folder_exists));
                            }
                            TableEvent::Export(what) => crate::workspace::export(ui, what),
                            _ => {}
                        }
                    }
                    on_title = v.table.take_column_menu();
                });
            });
        });
        if new_column {
            self.open_name_box(NameBoxKind::RevisionColumn(None), String::new());
        }
        match on_title.and_then(|(id, item)| Some((self.shell.revisions.rows.own.iter().find(|o| o.0 == id)?.clone(), item))) {
            Some(((id, _, title), 0)) => self.open_name_box(NameBoxKind::RevisionColumn(Some(id)), title),
            Some(((_, field, _), _)) => self.shell.revisions.error = self.edit_revision_columns(ColumnEdit::TakeOut(&field)),
            None => {}
        }
        for l in asks {
            let refused = self.run_line_refusal(&l).map(|e| e.to_string());
            self.shell.revisions.error = refused;
        }
        if let Some(f) = open_folder
            && let Err(e) = crate::history::release_dialog::open_folder(&f)
        {
            self.shell.revisions.error = Some(e.to_string());
        }
    }

    /// The picked revision, as Properties shows it.
    pub(crate) fn revision_detail(&self) -> Option<crate::workspace::detail::Detail> {
        use crate::workspace::detail::{Detail, Section, kind_line, read};
        let v = &self.shell.revisions;
        let k = v.picked_key()?;
        let (fields, issued): (&[String; 6], Option<&RevRow>) = match k.checked_sub(1) {
            None => (&v.rows.pending, None),
            Some(i) => {
                let r = v.rows.issued.get(i)?;
                (&r.fields, Some(r))
            }
        };
        let dash = |t: &str| if t.trim().is_empty() { DASH.to_string() } else { t.to_string() };
        let typed = issued.is_none() && v.rows.writable;
        let prop = |name: &'static str, i: usize| read(name, dash(&fields[i]));
        // A name with its date, as the revision has them.
        let person = |name: &'static str, i: usize| match issued.and_then(|r| r.signed.get(i - 3)).filter(|d| !d.is_empty()) {
            Some(date) => read(name, format!("{} \u{b7} {date}", dash(&fields[i]))),
            None => prop(name, i),
        };
        let hint = if typed { ecad_text_macros::tr!("plc.detail.set_in_the_table").to_string() } else { String::new() };
        let mut sections = vec![
            Section {
                title: ecad_text_macros::tr!("cables.editor.identity"),
                hint: hint.clone(),
                props: vec![
                    prop(ecad_text_macros::tr!("history.release_dialog.rev"), 0).bold(),
                    prop(ecad_text_macros::tr!("history.release_dialog.date"), 1),
                    prop(ecad_text_macros::tr!("cables.editor.description"), 2),
                ],
                ..Section::default()
            },
            Section {
                title: ecad_text_macros::tr!("title_blocks.inspector.people"),
                hint,
                props: vec![
                    person(ecad_text_macros::tr!("history.release_dialog.drawn"), 3),
                    person(ecad_text_macros::tr!("history.release_dialog.checked"), 4),
                    person(ecad_text_macros::tr!("history.release_dialog.approved"), 5),
                ],
                ..Section::default()
            },
        ];
        // The project's own revision columns.
        let extra: Vec<(String, String)> = match issued {
            Some(r) => v.custom.iter().zip(&r.extra).map(|((_, h), x)| (h.clone(), dash(x))).collect(),
            None => v.custom.iter().zip(&v.custom_pending).map(|((_, h), x)| (h.clone(), dash(x))).collect(),
        };
        if !extra.is_empty() {
            sections.push(Section { title: ecad_text_macros::tr!("publish.revisions.other_columns"), lines: extra, ..Section::default() });
        }
        if let Some(r) = issued {
            sections.push(Section {
                title: ecad_text_macros::tr!("publish.revisions.released_to"),
                hint: if r.folder_exists { String::new() } else { ecad_text_macros::tr!("publish.revisions.not_found").to_string() },
                props: vec![read(ecad_text_macros::tr!("devices.renumber_dialog.folder"), r.released.clone().unwrap_or_else(|| DASH.into()))],
                note: Some(ecad_text_macros::tr!("publish.revisions.open_folder_in_the_ribbon_shows")),
                ..Section::default()
            });
        }
        let state = if issued.is_some() { ecad_text_macros::tr!("publish.revisions.issued") } else { ecad_text_macros::tr!("history.panel.pending") };
        Some(Detail {
            title: format!("{} {}", ecad_text_macros::tr!("history.release_dialog.rev"), dash(&fields[0])),
            subtitle: kind_line(ecad_text_macros::tr!("publish.revision"), &[state, &fields[1], &fields[2]]),
            sections,
            ..Detail::default()
        })
    }
}
