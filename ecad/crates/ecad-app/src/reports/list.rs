//! Devices ▸ Parts list: the project's parts with how many of each (the BOM), which is the Reports
//! window's BOM hosted in place under one line (its name, how it is shown, its page).
//!
//! Each other report is its workspace's own table (Terminals, PLC, Wiring), put in the book with
//! that workspace's Add to project. [`REPORTS`] still names them for Properties and for the page
//! the parts list makes. The report generator is not built: its layout and place in the book show
//! a dash or are greyed.
//!
//! **Update map.** Nothing of its own; the hosted window keeps its own.

use ecad_text_macros::{en, tr};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableSource, Width};
use eframe::egui;

use crate::reports::panel::Tab;
use crate::shell::ribbon::Greyed;

/// One report: its name, what it reads, how it is grouped and sorted, what else it exports, and
/// the Reports tab that previews it (`None`: the PLC tab is its preview).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
    pub name: &'static str,
    pub reads: &'static str,
    pub grouped: &'static str,
    pub exports: &'static str,
    pub tab: Option<Tab>,
}

/// The reports there are today.
pub(crate) const REPORTS: [Report; 5] = [
    Report { name: "Parts list", reads: "Devices, part sets", grouped: "Location or part", exports: "CSV", tab: Some(Tab::Bom) },
    Report { name: "Terminal plans", reads: "Terminals, cables", grouped: "Strip, then position", exports: "CSV", tab: Some(Tab::TerminalBlocks) },
    Report { name: "Cable list", reads: "Cables, cores", grouped: "Cable tag", exports: "CSV", tab: Some(Tab::Cables) },
    Report { name: "PLC rack overview", reads: "PLC cards, channels", grouped: "Rack, then slot", exports: crate::reports::report::DASH, tab: None },
    Report { name: "Wire list", reads: "Wires", grouped: "Wire number", exports: "CSV", tab: Some(Tab::Wires) },
];

pub(crate) const REPORT: ColumnId = ColumnId(0);
pub(crate) const READS: ColumnId = ColumnId(1);
pub(crate) const GROUPED: ColumnId = ColumnId(2);
pub(crate) const LAYOUT: ColumnId = ColumnId(3);
pub(crate) const IN_BOOK: ColumnId = ColumnId(4);
pub(crate) const GENERATED: ColumnId = ColumnId(5);
pub(crate) const EXPORTS: ColumnId = ColumnId(6);

/// The list as a table source.
#[derive(Debug)]
pub struct ListSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
}

impl Default for ListSource {
    fn default() -> Self {
        Self {
            cols: vec![
                Column::read(REPORT.0, en!("reports.list.report"), Width::Initial(230.0)),
                Column::read(READS.0, en!("reports.detail.reads"), Width::Initial(180.0)),
                Column::read(GROUPED.0, en!("reports.list.grouped_and_sorted_by"), Width::Initial(220.0)),
                Column::read(LAYOUT.0, en!("reports.detail.layout"), Width::Initial(160.0)),
                Column::read(IN_BOOK.0, en!("reports.detail.in_the_book"), Width::Initial(180.0)),
                Column::read(GENERATED.0, en!("reports.list.last_generated"), Width::Initial(500.0)),
                Column::read(EXPORTS.0, en!("reports.list.also_exports"), Width::Remainder),
            ],
            keys: (0..REPORTS.len()).collect(),
        }
    }
}

impl TableSource for ListSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(r) = REPORTS.get(key) else { return Cell::Empty };
        match col {
            REPORT => Cell::Text(crate::text::label(r.name).into()),
            READS => Cell::read(crate::text::label(r.reads)),
            GROUPED => Cell::read(crate::text::label(r.grouped)),
            EXPORTS => Cell::read(r.exports),
            GENERATED => Cell::Badge(tr!("reports.list.on_demand").into(), Tone::Neutral),
            _ => Cell::read(crate::reports::report::DASH),
        }
    }
}

/// The Reports tab's list.
#[derive(Debug)]
pub struct ReportsList {
    pub source: ListSource,
    pub table: Table<usize>,
    /// The report picked last frame: a new pick sets Reports' tab; otherwise the list follows
    /// the tab (Show plan, a report opened from elsewhere).
    last: Option<usize>,
    /// Devices ▸ Parts list's own table.
    pub parts: PartsTable,
}

impl Default for ReportsList {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.reports", "reports");
        table.toolbar = false;
        let source = ListSource::default();
        table.update(&source, Changed::All);
        table.selection.set([0]);
        Self { source, table, last: Some(0), parts: PartsTable::default() }
    }
}

impl ReportsList {
    /// The selected report.
    pub fn selected(&self) -> Option<&'static Report> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        REPORTS.get(k)
    }
}

/// The parts list's rows as a table source: the report's own cells, a `?` cell as a warning badge.
#[derive(Debug, Default)]
pub struct PartsSource {
    cols: Vec<Column>,
    rows: Vec<Vec<ecad_electrical::reports::Cell>>,
    keys: Vec<usize>,
}

/// The chip that keeps the rows with a cell marked `?`.
const MARKED: &str = "Marked ?";

impl TableSource for PartsSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        match self.rows.get(key).and_then(|r| r.get(usize::from(col.0))) {
            Some(c) if c.flag.is_some() => Cell::Badge(c.text.clone(), Tone::Warning),
            Some(c) if col.0 == 0 => Cell::Text(c.text.clone()),
            Some(c) => Cell::read(c.text.clone()),
            None => Cell::Empty,
        }
    }
    fn chips(&self) -> &[&'static str] {
        const CHIPS: &[&str] = &[MARKED];
        CHIPS
    }
    fn chip(&self, key: usize, _: usize) -> bool {
        self.rows.get(key).is_some_and(|r| r.iter().any(|c| c.flag.is_some()))
    }
}

/// Devices ▸ Parts list's table.
#[derive(Debug)]
pub struct PartsTable {
    pub source: PartsSource,
    pub table: Table<usize>,
    /// The report copy and its grouping the rows were taken at.
    seen: Option<(u64, bool)>,
    /// The loose item of the row picked: its row moves as it is edited (a tick puts it among the Consumables).
    pub(crate) picked: Option<ecad_model::LoosePartId>,
}

impl Default for PartsTable {
    fn default() -> Self {
        let mut table = Table::new("ecad.lists.parts_list", "parts");
        table.empty = tr!("reports.list.no_parts_yet_a_device_with");
        Self { source: PartsSource::default(), table, seen: None, picked: None }
    }
}

/// The Parts list tab: the project's parts as a table of the workspace's own. Group, Item and Export are the
/// ribbon's; the filter, the `?` chip and Columns are in the table's own head row.
pub(crate) fn show(t: &mut crate::shell::app::App, ui: &mut egui::Ui) {
    use ecad_electrical::reports::Group;
    use ecad_widgets::tokens::space;
    let Some(r) = t.dialogs.reports.as_mut() else { return };
    // The parts list is the one report shown here; the others are their workspaces' own tables.
    if r.tab != Tab::Bom {
        r.tab = Tab::Bom;
        r.strip = None;
        r.sort = None;
        r.export = None;
        r.cores_of = None;
    }
    r.list.table.selection.set([0]);
    r.list.last = Some(0);
    let mut out = None;
    if r.building {
        ecad_widgets::prim::note(ui, crate::text::label(crate::checks::panel::RUNNING), Tone::Neutral);
        return;
    }
    // The rows follow the report's copy.
    let key = (r.copies, r.group == Group::Part);
    if r.list.parts.seen != Some(key) {
        let table = r.table().clone();
        let widths = [150.0, 70.0, 220.0, 320.0, 150.0, 180.0];
        let p = &mut r.list.parts;
        // A column whose field the project renamed is headed by that name (Settings ▸ Checks).
        p.source.cols = table
            .headers
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let w = if i + 1 == table.headers.len() { Width::Remainder } else { Width::Initial(widths.get(i).copied().unwrap_or(140.0)) };
                let title: std::borrow::Cow<'static, str> = if table.named(i) { table.heading(i).to_string().into() } else { (*h).into() };
                Column::read(i as u16, title, w)
            })
            .collect();
        p.source.keys = (0..table.rows.len()).collect();
        p.source.rows = table.rows;
        p.table.update(&p.source, Changed::All);
        if let Some(at) = p.picked.and_then(|i| r.items.iter().position(|x| *x == Some(i))) {
            p.table.selection.set([at]);
        }
        p.seen = Some(key);
    }
    // Columns (what the list carries) sits over the table; the ribbon has the rest.
    ui.horizontal(|ui| {
        ui.add_space(space::S);
        let words = if r.group == Group::Part { tr!("reports.panel.by_part") } else { tr!("reports.panel.by_location") };
        ecad_widgets::prim::body(ui, &format!("{} \u{b7} {words}", tr!("reports.list.parts_list")), false);
        r.bom_tools(ui, &mut out, false);
        if let Some(n) = r.note.clone() {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.parts_list", &n);
            ecad_widgets::prim::note(ui, &n, Tone::Neutral);
        }
    });
    // Export: the ribbon asks; the path is typed here.
    if let Some(path) = r.export.as_mut() {
        let (mut go, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.add_space(space::S);
            ecad_widgets::prim::body(ui, tr!("reports.panel.save_as"), true);
            let e = crate::shell::pick::path_field(ui, path, "ecad.reports.export.path", crate::shell::pick::CSV_OUT, Some(520.0));
            go = ui.add(ecad_widgets::prim::Button::new(tr!("reports.panel.save")).kind(ecad_widgets::prim::Kind::Primary).small()).clicked()
                || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel = ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked();
        });
        if go {
            out = Some(crate::reports::panel::Out::Export(path.clone()));
        }
        if cancel || go {
            r.export = None;
        }
    }
    // + Item: the new item's description is typed here; Enter or Add adds it (`bomitem`), one step. Left blank, the
    // item is added without one (Checks names it).
    if let Some(text) = r.item.as_mut() {
        let (mut go, mut cancel) = (false, false);
        ui.horizontal(|ui| {
            ui.add_space(space::S);
            ecad_widgets::prim::body(ui, tr!("reports.list.new_item"), true);
            let e = ecad_widgets::control::TextEntry::new(text, tr!("reports.list.new_item"))
                .author_id(crate::reports::panel::ITEM_ENTRY)
                .placeholder(tr!("prompt.reports.interact.item_description"))
                .width(420.0)
                .show(ui);
            // The line takes the keys as it opens.
            if text.is_empty() && !e.has_focus() {
                e.request_focus();
            }
            go = ui.add(ecad_widgets::prim::Button::new(tr!("plc.card_editor.add")).kind(ecad_widgets::prim::Kind::Primary).small()).clicked()
                || (e.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            cancel = ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked()
                || ui.input(|i| i.key_pressed(egui::Key::Escape));
        });
        let description = text.trim().to_string();
        let adding = go;
        if adding {
            let params = if description.is_empty() { serde_json::json!({}) } else { serde_json::json!({"description": description}) };
            out = Some(crate::reports::panel::Out::Run(format!("bomitem {params}")));
        }
        if cancel || adding {
            r.item = None;
        }
    }
    ui.add_space(space::XS);
    let p = &mut r.list.parts;
    let mut open = None;
    // The table takes the room that is left, as the workspaces' other tables do.
    let room = ui.available_size();
    let events = ui
        .allocate_ui(room, |ui| {
            ui.set_min_height(room.y);
            p.table.show(ui, &p.source)
        })
        .inner;
    for e in events {
        match e {
            ecad_widgets::table::TableEvent::Export(csv) => crate::workspace::copy_csv(ui, csv),
            ecad_widgets::table::TableEvent::Open(k) => open = Some(k),
            _ => {}
        }
    }
    p.picked = p.table.selection.cursor().or_else(|| p.table.selection.keys().iter().next().copied()).and_then(|k| r.items.get(k).copied().flatten());
    // A row opened (double-click or Enter): its first device on its page; an item is on no page, which is said.
    if let Some(k) = open {
        if r.items.get(k).copied().flatten().is_some() {
            r.note = Some(crate::text::label(crate::reports::panel::ITEM_NO_PAGE).to_string());
        } else if let Some(i) = r.shown.iter().position(|x| *x == k) {
            t.goto_report_row(Tab::Bom, i);
            return;
        }
    }
    match out {
        Some(crate::reports::panel::Out::Export(path)) => t.export_report(&path),
        Some(crate::reports::panel::Out::Run(line)) => {
            let refusal = t.run_line(&line);
            if let Some(r) = t.dialogs.reports.as_mut() {
                r.ran(refusal);
            }
        }
        _ => {}
    }
}

impl crate::shell::app::App {
    /// Whether a Parts list ribbon button can run now, and why not.
    pub(crate) fn parts_run_enabled(&mut self, run: crate::commands::ribbon::PartsRun) -> Result<(), Greyed> {
        use crate::commands::ribbon::PartsRun;
        if !self.project_open() || self.dialogs.reports.is_none() {
            return Err(Greyed::from(tr!("shell.ribbon.open_a_project").to_string()));
        }
        match run {
            PartsRun::Item if !self.writable() => Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string())),
            _ => Ok(()),
        }
    }

    /// Whether the list is grouped by part (the ribbon's Group shows as on).
    pub(crate) fn parts_by_part(&self) -> bool {
        self.dialogs.reports.as_ref().is_some_and(|r| r.group == ecad_electrical::reports::Group::Part)
    }

    /// Run a Parts list ribbon button.
    pub(crate) fn parts_run(&mut self, run: crate::commands::ribbon::PartsRun) {
        use crate::commands::ribbon::PartsRun;
        use ecad_electrical::reports::Group;
        match run {
            PartsRun::Group => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.group = if r.group == Group::Part { Group::Location } else { Group::Part };
                }
            }
            PartsRun::Export => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.export = Some(format!("{}-{}.csv", r.stem, r.tab.file()));
                }
            }
            // A line over the list takes the new item's description (Enter or Add adds it).
            PartsRun::Item => {
                if let Some(r) = self.dialogs.reports.as_mut() {
                    r.item = Some(String::new());
                }
            }
        }
    }
}
