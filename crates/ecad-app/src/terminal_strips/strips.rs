//! Project ▸ Terminals' strip list: one row per terminal strip (its tag, description, where it is, its
//! part, how many positions, levels, jumper bars and accessories it has). Selecting a strip shows its
//! terminals in the plan under it and the strip itself in Properties, where it is edited as a device.
//!
//! **Update map.** Rebuilt from the kept report models' strips when their revision or the model build
//! changed; any other commit: nothing.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::strip_model::StripData;
use ecad_model::DeviceId;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, Holds, Table, TableEvent, TableSource, Width};

pub const TAG: ColumnId = ColumnId(0);
pub const DESCRIPTION: ColumnId = ColumnId(1);
pub const LOCATION: ColumnId = ColumnId(2);
pub const FUNCTION: ColumnId = ColumnId(3);
pub const POSITIONS: ColumnId = ColumnId(4);
pub const LEVELS: ColumnId = ColumnId(5);
pub const JUMPER_BARS: ColumnId = ColumnId(6);
pub const ACCESSORIES: ColumnId = ColumnId(7);
pub const SPARE: ColumnId = ColumnId(8);
/// Its terminal plan page (a go-to).
pub const PLAN: ColumnId = ColumnId(9);
/// The room left, empty.
pub const REST: ColumnId = ColumnId(10);

/// The columns.
pub fn columns() -> Vec<Column> {
    vec![
        Column::read(TAG.0, en!("terminal_strips.detail.strip"), Width::Initial(90.0)).holds(Holds::Item),
        Column::read(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(240.0)).holds(Holds::Description),
        Column::read(LOCATION.0, en!("cables.editor.location"), Width::Initial(110.0)).groupable().holds(Holds::Location),
        Column::read(FUNCTION.0, en!("cables.editor.function"), Width::Initial(110.0)).groupable().holds(Holds::Function),
        Column::read(POSITIONS.0, en!("properties.positions"), Width::Initial(90.0)).align(Align::Right),
        Column::read(LEVELS.0, en!("terminal_strips.strips.levels"), Width::Initial(70.0)).align(Align::Right),
        Column::read(JUMPER_BARS.0, en!("terminal_strips.strips.jumper_bars"), Width::Initial(90.0)).align(Align::Right),
        Column::read(ACCESSORIES.0, en!("reports.panel.accessories"), Width::Initial(110.0)).align(Align::Right),
        Column::read(SPARE.0, en!("reports.headers.spare"), Width::Initial(90.0)).align(Align::Right),
        crate::checks::column::column(),
        Column::read(PLAN.0, en!("terminal_strips.strips.plan_page"), Width::Initial(110.0)).holds(Holds::Page),
        Column::read(REST.0, "", Width::Remainder).holds(Holds::Page),
    ]
}

/// One strip as the list shows it.
#[derive(Debug, Clone, PartialEq)]
struct StripRow {
    tag: String,
    description: String,
    location: String,
    function: String,
    /// Its terminal plan page: its number, and the page.
    plan: Option<(String, ecad_model::PageId)>,
    positions: usize,
    levels: u32,
    jumper_bars: usize,
    accessories: usize,
    spare: usize,
}

impl StripRow {
    fn of(s: &StripData, doc: &ecad_model::Document, book: &ecad_model::document::book::Book) -> Self {
        let a = &s.acc;
        let accessories = a.start.len() + a.end.len() + a.after.values().map(Vec::len).sum::<usize>() + a.markers.len();
        StripRow {
            tag: s.tag.clone(),
            description: s.description.clone().unwrap_or_default(),
            location: s.location.clone().unwrap_or_default(),
            function: doc.devices().get(&s.component).and_then(|d| d.get("function").map(str::to_string)).unwrap_or_default(),
            plan: plan_page(doc, s.component).map(|pg| (book.number(doc, pg), pg)),
            positions: s.rows.iter().map(|r| r.label.as_str()).collect::<BTreeSet<_>>().len(),
            levels: s.rows.iter().map(|r| r.level).max().unwrap_or(1),
            jumper_bars: a.jumper_bars.len(),
            accessories,
            spare: s.spare + s.spare_pe,
        }
    }
}

/// The strips as a table source.
#[derive(Debug, Default)]
pub struct StripsSource {
    cols: Vec<Column>,
    keys: Vec<DeviceId>,
    rows: BTreeMap<DeviceId, StripRow>,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for StripsSource {
    crate::checks::column::kept!();
    fn about(&self, key: DeviceId) -> Vec<About> {
        vec![About::Device(key)]
    }
}

impl TableSource for StripsSource {
    type Key = DeviceId;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[DeviceId] {
        &self.keys
    }

    fn contains(&self, key: DeviceId) -> bool {
        self.rows.contains_key(&key)
    }

    fn group_levels(&self, col: ColumnId, group: &str) -> Vec<String> {
        crate::devices::list::groups_of(col == LOCATION || col == FUNCTION, group)
    }

    fn cell(&self, key: DeviceId, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        match col {
            TAG => Cell::Text(r.tag.clone()),
            crate::checks::column::CHECKS => self.checks_cell(key),
            DESCRIPTION => Cell::read(r.description.clone()),
            LOCATION => Cell::read(r.location.clone()),
            FUNCTION => Cell::read(r.function.clone()),
            PLAN => r.plan.as_ref().map_or(Cell::Empty, |(n, _)| Cell::go(n.clone())),
            POSITIONS => Cell::Number(r.positions as f64, ""),
            LEVELS => Cell::Number(f64::from(r.levels), ""),
            JUMPER_BARS => Cell::Number(r.jumper_bars as f64, ""),
            ACCESSORIES => Cell::Number(r.accessories as f64, ""),
            SPARE => Cell::Number(r.spare as f64, ""),
            _ => Cell::Empty,
        }
    }

    fn row_label(&self, key: DeviceId, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(&key).map(|r| tr!("terminal_strips.strips.strip_tag", tag = r.tag.clone())).unwrap_or_default()
    }
}

/// The strip list: its source, its table and what it last read.
#[derive(Debug)]
pub struct StripsView {
    pub source: StripsSource,
    pub table: Table<DeviceId>,
    built: Option<(u64, u64)>,
    /// The strips to pick once the list has them; the first is the one shown until then.
    wanted: Vec<DeviceId>,
    /// The strip shown last frame (its change moves Properties to the strip).
    shown: Option<DeviceId>,
}

impl Default for StripsView {
    fn default() -> Self {
        let mut table = Table::new("ecad.terminal_strips.list", tr!("generated.terminal_strips"));
        table.empty = tr!("reports.panel.no_terminal_strips_yet");
        Self { source: StripsSource { cols: columns(), ..StripsSource::default() }, table, built: None, wanted: Vec::new(), shown: None }
    }
}

impl StripsView {
    /// Pick `strips`, now or once the list has them; with none, the list shows its first.
    pub fn pick(&mut self, strips: Vec<DeviceId>) {
        self.table.selection.set([]);
        self.wanted = strips;
        self.pick_wanted();
    }

    fn pick_wanted(&mut self) {
        if !self.wanted.is_empty() && self.wanted.iter().all(|c| self.source.rows.contains_key(c)) {
            let wanted = std::mem::take(&mut self.wanted);
            self.table.reveal(&wanted);
            // Also those a filter hides: their terminals are shown.
            self.table.selection.set(wanted);
        }
    }

    /// Bring the list up to date with the models.
    pub fn sync(&mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels) {
        let key = (serial, o.build_id);
        if self.built == Some(key) {
            return;
        }
        self.built = Some(key);
        let shown = o.strips.sorted();
        self.source.keys = shown.iter().map(|s| s.component).collect();
        let book = ecad_model::document::book::Book::of(doc);
        self.source.rows = shown.iter().map(|s| (s.component, StripRow::of(s, doc, book))).collect();
        self.source.checks.copied();
        self.table.update(&self.source, Changed::All);
        self.wanted.retain(|c| doc.devices().contains_key(c));
        self.pick_wanted();
    }

    /// The selected strip, or the first when none is.
    pub fn selected(&self) -> Option<DeviceId> {
        let wanted = self.wanted.first().copied();
        wanted
            .or_else(|| self.table.selection.cursor())
            .or_else(|| self.table.selection.keys().iter().next().copied())
            .or_else(|| self.source.keys.first().copied())
    }

    /// The strips picked, in the order shown: the one its table is of when no more are.
    pub fn picked(&self) -> Vec<DeviceId> {
        let one = self.selected();
        let many = self.source.keys.iter().copied().filter(|k| self.table.selection.contains(*k)).collect::<Vec<_>>();
        if one.is_some_and(|c| many.contains(&c)) { many } else { one.into_iter().collect() }
    }

    /// Draw the list. Returns whether the person picked another strip this frame, and the plan page
    /// to show when its go-to was clicked.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) -> (bool, Option<ecad_model::PageId>) {
        let mut go = None;
        for e in self.table.show(ui, &self.source) {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::GoTo { key, .. } => go = self.source.rows.get(&key).and_then(|r| r.plan.as_ref().map(|(_, pg)| *pg)),
                _ => {}
            }
        }
        let now = self.selected();
        let picked = now != self.shown && self.shown.is_some();
        self.shown = now;
        (picked, go)
    }
}

/// Strip `c`'s terminal plan page: its own plan page, else the book's terminal plan.
fn plan_page(doc: &ecad_model::Document, c: DeviceId) -> Option<ecad_model::PageId> {
    let own = doc.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::TerminalStrip { strip } if strip == c)).map(|(k, _)| *k);
    own.or_else(|| {
        doc.pages()
            .iter()
            .find(|(_, p)| matches!(p.kind, ecad_model::PageKind::Generated(g) if g == ecad_model::GenKind::TerminalBlocks))
            .map(|(k, _)| *k)
    })
}

/// Properties for strip `c` as a group: its name and words, a go-to to its plan page, its own fields
/// (edited as the device it is: tag, description, location, function) and what it holds.
pub(crate) fn detail(t: &crate::shell::app::App, c: DeviceId) -> Option<crate::workspace::detail::Detail> {
    use crate::workspace::detail::{Detail, Go, Section, read};
    let r = t.dialogs.reports.as_ref()?.strip_list.source.rows.get(&c)?.clone();
    // A strip is a grouping, as a PLC node is: its head, Identity and what it holds. Each terminal in it
    // is the thing with a part and a symbol.
    let device = t.panel.devices.source.row(c).map(|d| &d.entry);
    let symbols = device.map(|e| e.symbols.as_slice()).unwrap_or_default();
    let place = symbols.first().map(|s| s.place.clone());
    let subtitle = crate::workspace::detail::kind_line(tr!("prompt.terminal_strips.interact.terminal_blocks.terminal_strip"), &[&r.description]);
    // The go-to names the place it goes to: where it is drawn, else its terminal plan.
    let go = match &place {
        Some(p) => Some((p.clone(), Go::Symbols(symbols.iter().map(|s| s.rep).collect()))),
        None => r.plan.as_ref().map(|(n, pg)| (n.clone(), Go::Place(*pg, ecad_model::Pt::default()))),
    };
    Some(Detail {
        title: r.tag.clone(),
        subtitle,
        go,
        about: vec![ecad_electrical::checks::About::Device(c)],
        editor: true,
        group: true,
        sections: vec![Section {
            title: tr!("terminal_strips.strips.holds"),
            props: vec![
                read(tr!("properties.positions"), r.positions.to_string()),
                read(tr!("terminal_strips.strips.levels"), r.levels.to_string()),
                read(tr!("terminal_strips.strips.jumper_bars"), r.jumper_bars.to_string()),
                read(tr!("reports.panel.accessories"), r.accessories.to_string()),
                read(tr!("reports.headers.spare"), r.spare.to_string()),
            ],
            ..Section::default()
        }],
        ..Detail::default()
    })
}
